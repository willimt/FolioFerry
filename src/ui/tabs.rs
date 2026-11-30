use super::{Colors, Reader};
use crate::{
    reader::PdfService,
    session::{TabSession, same_path},
    settings_ui::{lookup::LookupState, window::SettingsWindow},
};
use gpui::{prelude::*, *};
use std::{
    cell::Cell,
    path::{Path, PathBuf},
    rc::Rc,
};

mod actions;
mod closing;
mod context_menu;
use context_menu::TabMenu;

pub(super) const BAR_HEIGHT: f32 = 34.;
const TAB_WIDTH: f32 = 170.;
const TAB_CLOSE_WIDTH: f32 = 22.;

fn evict_previews(
    mut pages: Vec<(usize, usize)>,
    visible: &std::ops::Range<usize>,
    anchor: usize,
    remaining: &mut usize,
) -> impl Iterator<Item = usize> {
    pages.sort_unstable_by_key(|(page, _)| (page.abs_diff(anchor), *page));
    pages.into_iter().filter_map(move |(page, bytes)| {
        if visible.contains(&page) && bytes <= *remaining {
            *remaining -= bytes;
            None
        } else {
            Some(page)
        }
    })
}

#[cfg(test)]
mod cache_tests {
    #[test]
    fn parked_tabs_share_one_budget_and_prefer_the_last_visible_page() {
        let mut budget = 64;
        let first: Vec<_> =
            super::evict_previews(vec![(3, 12), (1, 32), (2, 40)], &(2..4), 2, &mut budget)
                .collect();
        assert_eq!(first, vec![1]);
        let second: Vec<_> =
            super::evict_previews(vec![(10, 16), (11, 12)], &(10..12), 10, &mut budget).collect();
        assert_eq!(second, vec![10]);
        assert_eq!(budget, 0);
    }
}

pub(super) enum TabRequest {
    Open(Vec<PathBuf>),
    OpenFromSettings(PathBuf),
    Settings(Option<usize>),
    PreferencesChanged,
    ContinueOpening,
    ClearHistory,
    Cycle(bool),
    Close,
    Opened,
    AnnotationsChanged(bool),
    Failed(String),
}
impl EventEmitter<TabRequest> for Reader {}

impl Reader {
    pub(crate) fn request_history_clear(&self, cx: &mut Context<Self>) {
        cx.emit(TabRequest::ClearHistory);
    }

    pub(crate) fn open_from_settings(
        &mut self,
        path: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        cx.emit(TabRequest::OpenFromSettings(path));
        window.remove_window();
    }
}

struct DocumentTab {
    path: PathBuf,
    identity: PathBuf,
    reader: Entity<Reader>,
    // Restored paths already belong to the last session while PDFium reopens them.
    in_session: bool,
    pending_open: bool,
    dirty: bool,
    opened_from: Option<EntityId>,
}

pub(crate) struct Workspace {
    service: PdfService,
    dictionary: Entity<LookupState>,
    sidebar_width: Rc<Cell<Option<u16>>>,
    welcome: Entity<Reader>,
    settings: Option<WindowHandle<SettingsWindow>>,
    tabs: Vec<DocumentTab>,
    standby: Vec<gpui::EntityId>,
    active: usize,
    restoring_recent: bool,
    confirming_close: bool,
    tab_menu: Option<TabMenu>,
}

impl Workspace {
    pub fn new(paths: Vec<PathBuf>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let service = PdfService::start();
        let mut error = None;
        let dictionary = cx.new(|_| LookupState::default());
        let sidebar_width = Rc::new(Cell::new(None));
        let welcome = Self::make_reader(
            &service,
            dictionary.clone(),
            sidebar_width.clone(),
            None,
            window,
            cx,
        );
        let lookup_enabled = welcome.read(cx).prefs.lookup_enabled;
        dictionary.update(cx, |state, cx| state.set_enabled(lookup_enabled, cx));
        let mut this = Self {
            service,
            dictionary,
            sidebar_width,
            welcome,
            settings: None,
            tabs: Vec::new(),
            standby: Vec::new(),
            active: 0,
            restoring_recent: false,
            confirming_close: false,
            tab_menu: None,
        };
        window.focus(&this.welcome.read(cx).focus);
        let workspace = cx.weak_entity();
        window.on_window_should_close(cx, move |window, cx| {
            workspace
                .update(cx, |ws, cx| ws.request_close(None, window, cx))
                .unwrap_or(true)
        });
        cx.on_app_quit(|ws, cx| {
            ws.flush_all(cx);
            async {}
        })
        .detach();
        cx.observe_window_activation(window, |ws, window, cx| {
            if window.is_window_active() {
                ws.current().update(cx, |r, cx| r.refresh_shared_data(cx));
            } else {
                ws.dismiss_tab_menu(window, cx);
            }
        })
        .detach();
        if !paths.is_empty() {
            this.open_paths(paths, window, cx);
        } else if this.welcome.read(cx).prefs.restore_on_startup {
            match TabSession::load() {
                Ok(Some(snapshot)) => {
                    let usable: Vec<_> = snapshot
                        .paths
                        .iter()
                        .enumerate()
                        .filter(|(_, p)| p.is_file())
                        .collect();
                    let active = usable
                        .iter()
                        .min_by_key(|(i, _)| i.abs_diff(snapshot.active))
                        .map(|(_, p)| (*p).clone());
                    this.open_batch(
                        usable.into_iter().map(|(_, p)| p.clone()).collect(),
                        active.as_deref(),
                        true,
                        window,
                        cx,
                    );
                    if this.tabs.is_empty() && !snapshot.paths.is_empty() {
                        this.save_tabs(cx);
                    }
                }
                Ok(None) => {
                    if let Some(path) = this.welcome.read(cx).session.reopen_path() {
                        this.restoring_recent = true;
                        this.open_paths(vec![path], window, cx);
                    }
                }
                Err(e) => error = Some(e),
            }
        }
        if let Some(message) = error {
            this.report(message, cx);
        }
        this
    }

    fn make_reader(
        service: &PdfService,
        dictionary: Entity<LookupState>,
        sidebar_width: Rc<Cell<Option<u16>>>,
        defaults: Option<&Entity<Reader>>,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Entity<Reader> {
        let workspace = cx.weak_entity();
        let worker = service.new_tab();
        let reader = cx.new(|cx| {
            Reader::new(
                workspace,
                worker,
                dictionary,
                sidebar_width,
                defaults,
                window,
                cx,
            )
        });
        cx.subscribe_in(&reader, window, Self::on_request).detach();
        reader
    }

    fn current(&self) -> &Entity<Reader> {
        self.tabs
            .get(self.active)
            .map(|tab| &tab.reader)
            .unwrap_or(&self.welcome)
    }

    pub(super) fn open_document_paths(&self) -> Vec<PathBuf> {
        self.tabs.iter().map(|tab| tab.path.clone()).collect()
    }

    pub(super) fn is_active_tab(&self, id: EntityId) -> bool {
        self.current().entity_id() == id
    }

    fn report(&self, message: String, cx: &mut Context<Self>) {
        self.current().update(cx, |r, cx| {
            r.message = message;
            cx.notify();
        });
    }

    fn flush_all(&self, cx: &mut Context<Self>) {
        for tab in &self.tabs {
            tab.reader.update(cx, |r, _| r.flush_position());
        }
    }

    fn save_tabs(&self, cx: &mut Context<Self>) {
        let snapshot = TabSession::from_open_tabs(
            self.tabs.iter().map(|tab| (&tab.path, tab.in_session)),
            self.active,
        );
        if let Err(e) = snapshot.save() {
            self.report(e, cx);
        }
    }

    pub fn open_paths(&mut self, paths: Vec<PathBuf>, window: &mut Window, cx: &mut Context<Self>) {
        self.open_batch(paths, None, false, window, cx);
    }

    fn open_batch(
        &mut self,
        paths: Vec<PathBuf>,
        preferred: Option<&Path>,
        from_session: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let previous = self.current().clone();
        let mut selected = None;
        for path in paths {
            let path = std::path::absolute(&path).unwrap_or(path);
            let identity = path.canonicalize().unwrap_or_else(|_| path.clone());
            let index = if let Some(existing) = self
                .tabs
                .iter()
                .position(|tab| same_path(&tab.identity, &identity))
            {
                let tab = &mut self.tabs[existing];
                if !from_session && !tab.reader.read(cx).remember_open_file {
                    tab.in_session = tab.reader.update(cx, |r, cx| {
                        r.remember_open_file = true;
                        r.last_saved_position = None;
                        if let Some(open) = &r.path {
                            if let Err(error) = r.session.opened(open) {
                                r.message = error;
                                cx.notify();
                            }
                            return true;
                        }
                        false
                    });
                }
                existing
            } else {
                let reader = Self::make_reader(
                    &self.service,
                    self.dictionary.clone(),
                    self.sidebar_width.clone(),
                    Some(&previous),
                    window,
                    cx,
                );
                self.tabs.push(DocumentTab {
                    path: path.clone(),
                    identity,
                    reader,
                    in_session: from_session,
                    pending_open: true,
                    dirty: false,
                    opened_from: Some(previous.entity_id()),
                });
                self.tabs.len() - 1
            };
            if selected.is_none() || preferred.is_some_and(|p| same_path(p, &path)) {
                selected = Some(index);
            }
        }
        if let Some(index) = selected {
            self.active = index;
            if self.current() != &previous {
                self.park(&previous, window, cx);
            }
            self.focus_current(window, cx);
            if self.tabs[index].in_session {
                self.save_tabs(cx);
            }
        }
    }

    fn park(&mut self, reader: &Entity<Reader>, window: &mut Window, cx: &mut Context<Self>) {
        let active = self.current().entity_id();
        self.standby
            .retain(|id| *id != reader.entity_id() && *id != active);
        self.standby.push(reader.entity_id());
        Self::suspend(reader, window, cx);
        let mut budget = 64 * 1024 * 1024;
        for id in self.standby.iter().rev() {
            if let Some(tab) = self.tabs.iter().find(|tab| tab.reader.entity_id() == *id) {
                tab.reader.update(cx, |r, cx| {
                    // Hold only visible previews, preferring the reading anchor.
                    let pages = r
                        .cache
                        .iter()
                        .map(|(&i, raster)| (i, raster.bytes))
                        .collect();
                    for i in evict_previews(pages, &r.visible, r.page, &mut budget) {
                        if let Some(old) = r.cache.remove(&i) {
                            cx.drop_image(old.image, Some(window));
                        }
                    }
                });
            }
        }
        self.standby.retain(|id| {
            self.tabs
                .iter()
                .any(|t| t.reader.entity_id() == *id && !t.reader.read(cx).cache.is_empty())
        });
    }

    fn suspend(reader: &Entity<Reader>, window: &mut Window, cx: &mut Context<Self>) {
        reader.update(cx, |r, cx| {
            if r.focus_mode {
                r.focus_mode = false;
                if window.is_fullscreen() {
                    window.toggle_fullscreen();
                }
            }
            r.flush_position();
            r.pending_position = r.current_position();
            r.recent_open = false;
            r.cancel_page_interaction();
            r.generation += 1;
            r.render_task = None;
            r.failed.clear();
            r.tiles.clear(Some(window), cx);
            r.page_sizes.task = None;
            r.release_thumbnails(window, cx);
        });
    }

    fn focus_current(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.tab_menu = None;
        if let Some(tab) = self.tabs.get_mut(self.active) {
            self.standby.retain(|id| *id != tab.reader.entity_id());
            Self::start_pending(tab, cx);
        }
        let title = self
            .tabs
            .get(self.active)
            .and_then(|tab| tab.path.file_name())
            .map(|s| format!("{} · PaperRipple", s.to_string_lossy()))
            .unwrap_or_else(|| "PaperRipple".into());
        window.set_window_title(&title);
        self.current().update(cx, |r, cx| {
            r.refresh_shared_data(cx);
            r.restore_tab_focus(window, cx);
        });
        self.open_next_background(cx);
        cx.notify();
    }

    fn start_pending(tab: &mut DocumentTab, cx: &mut Context<Self>) {
        if std::mem::take(&mut tab.pending_open) {
            tab.reader
                .update(cx, |r, cx| r.start_open(tab.path.clone(), cx));
        }
    }

    fn open_next_background(&mut self, cx: &mut Context<Self>) {
        let active = self.current().read(cx);
        if active.cache.is_empty() && active.failed.is_empty() && active.unlock.is_none() {
            return;
        }
        if self.tabs.iter().any(|t| t.reader.read(cx).opening) {
            return;
        }
        if let Some(tab) = self.tabs.iter_mut().find(|tab| tab.pending_open) {
            Self::start_pending(tab, cx);
        }
    }

    fn activate(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        if index >= self.tabs.len() || index == self.active {
            return;
        }
        let previous = self.current().clone();
        self.active = index;
        self.park(&previous, window, cx);
        self.focus_current(window, cx);
        self.save_tabs(cx);
    }

    fn cycle(&mut self, back: bool, window: &mut Window, cx: &mut Context<Self>) {
        let count = self.tabs.len();
        if count > 1 {
            self.activate(
                (self.active + if back { count - 1 } else { 1 }) % count,
                window,
                cx,
            );
        }
    }

    fn close_tab(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(tab) = self.tabs.get(index) {
            self.request_close(Some(tab.reader.entity_id()), window, cx);
        }
    }

    fn remove_tab(
        &mut self,
        index: usize,
        fallback: Option<EntityId>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(tab) = self.tabs.get(index) {
            self.remove_tabs(&[tab.reader.entity_id()].into(), fallback, window, cx);
        }
    }

    fn on_request(
        &mut self,
        reader: &Entity<Reader>,
        request: &TabRequest,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match request {
            TabRequest::ContinueOpening => self.open_next_background(cx),
            TabRequest::ClearHistory => {
                let session = self.welcome.update(cx, |r, cx| {
                    let result = r.session.clear();
                    r.message = match &result {
                        Ok(()) => "已清除阅读记录。".into(),
                        Err(error) => error.clone(),
                    };
                    cx.notify();
                    result.map(|()| r.session.clone())
                });
                if let Ok(clean) = session {
                    self.restoring_recent = false;
                    for tab in &mut self.tabs {
                        tab.in_session = false;
                        tab.reader.update(cx, |r, cx| {
                            r.remember_open_file = false;
                            r.save_task = None;
                            r.session = clean.clone();
                            cx.notify();
                        });
                    }
                }
            }
            TabRequest::Open(paths) => self.open_paths(paths.clone(), window, cx),
            TabRequest::OpenFromSettings(path) => {
                self.open_paths(vec![path.clone()], window, cx);
                window.activate_window();
            }
            TabRequest::Settings(section) => {
                if let Some(handle) = self.settings
                    && handle
                        .update(cx, |view, popup, cx| view.reveal(*section, popup, cx))
                        .is_ok()
                {
                    return;
                }
                match SettingsWindow::open(self.welcome.clone(), *section, window, cx) {
                    Ok(handle) => self.settings = Some(handle),
                    Err(error) => self.report(format!("无法打开设置窗口：{error}"), cx),
                }
            }
            TabRequest::PreferencesChanged => {
                let prefs = reader.read(cx).prefs.clone();
                for other in
                    std::iter::once(&self.welcome).chain(self.tabs.iter().map(|t| &t.reader))
                {
                    if other != reader {
                        other.update(cx, |r, cx| {
                            r.prefs = prefs.clone();
                            cx.notify();
                        });
                    }
                }
            }
            TabRequest::Close => {
                self.request_close(Some(reader.entity_id()), window, cx);
            }
            TabRequest::AnnotationsChanged(dirty) => {
                if let Some(tab) = self.tabs.iter_mut().find(|tab| &tab.reader == reader) {
                    tab.dirty = *dirty;
                    cx.notify();
                }
            }
            TabRequest::Cycle(back) => self.cycle(*back, window, cx),
            TabRequest::Opened => {
                if let Some(tab) = self.tabs.iter_mut().find(|tab| &tab.reader == reader) {
                    tab.in_session = reader.read(cx).remember_open_file;
                    tab.opened_from = None;
                    self.restoring_recent = false;
                    self.save_tabs(cx);
                }
                self.open_next_background(cx);
            }
            TabRequest::Failed(error) => {
                if let Some(index) = self.tabs.iter().position(|tab| &tab.reader == reader) {
                    let path = self.tabs[index].path.clone();
                    self.remove_tab(index, self.tabs[index].opened_from, window, cx);
                    if self.restoring_recent {
                        let next = self.welcome.update(cx, |r, _| {
                            r.session.skip_auto(&path).ok()?;
                            r.session.reopen_path()
                        });
                        if let Some(next) = next {
                            self.open_paths(vec![next], window, cx);
                            return;
                        }
                        self.restoring_recent = false;
                    }
                    self.report(format!("无法打开 {}：{error}", path.display()), cx);
                }
            }
        }
    }
}

impl Render for Workspace {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("workspace")
            .size_full()
            .relative()
            .on_drop(cx.listener(|ws, files: &ExternalPaths, w, cx| {
                ws.open_paths(files.paths().to_vec(), w, cx)
            }))
            .child(self.current().clone())
            .children(self.render_tab_menu(cx))
    }
}

pub(super) struct HeaderTip(pub(super) String, pub(super) Colors);
impl Render for HeaderTip {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .px_2()
            .py_1()
            .rounded_sm()
            .shadow_sm()
            .bg(self.1.paper)
            .text_color(self.1.ink)
            .text_sm()
            .max_w(px(520.))
            .child(self.0.clone())
    }
}

impl Workspace {
    pub(super) fn tab_bar(
        &self,
        handle: WeakEntity<Self>,
        c: Colors,
        window: &Window,
        tools_width: f32,
        tools: Div,
    ) -> Div {
        let width = f32::from(window.viewport_size().width) - tools_width;
        let tab_width = if self.tabs.len() == 1 {
            216.
        } else {
            TAB_WIDTH
        };
        let fits = |available: f32| (available / tab_width).floor().max(1.) as usize;
        let overflow = self.tabs.len() > fits(width);
        let capacity = fits(if overflow { width - 56. } else { width });
        let first = (self.active + 1).saturating_sub(capacity);
        let mut bar = div()
            .h(px(BAR_HEIGHT))
            .flex()
            .items_center()
            .flex_none()
            .border_b_1()
            .border_color(c.line)
            .bg(c.panel)
            .child(tools);
        let mut wrapper = window
            .text_system()
            .line_wrapper(font("Microsoft YaHei UI"), px(12.));
        // Reserve the button, 12/4 px padding, 4 px gap and the right divider.
        for (index, tab) in self.tabs.iter().enumerate().skip(first).take(capacity) {
            let name_width =
                px(tab_width - TAB_CLOSE_WIDTH - 40. - if tab.dirty { 10. } else { 0. });
            let active = index == self.active;
            let name = tab
                .path
                .file_name()
                .unwrap_or(tab.path.as_os_str())
                .to_string_lossy()
                .into_owned();
            let full_path = if tab.dirty {
                format!("{} · 有未保存的批注", tab.path.display())
            } else {
                tab.path.display().to_string()
            };
            let suffix = match tab.path.extension().and_then(|s| s.to_str()) {
                Some(ext) if ext.eq_ignore_ascii_case("pdf") => format!("….{ext}"),
                _ => "…".to_owned(),
            };
            let label = wrapper.truncate_line(name.into(), name_width, &suffix, &mut Vec::new());
            let select = handle.clone();
            let close = handle.clone();
            let menu = handle.clone();
            let target = tab.reader.entity_id();
            let id = target.as_u64();
            let menu_target = self
                .tab_menu
                .as_ref()
                .is_some_and(|menu| menu.target == target);
            bar = bar.child(
                div()
                    .id(("tab", id))
                    .w(px(tab_width))
                    .h_full()
                    .flex_none()
                    .flex()
                    .items_center()
                    .pl(px(12.))
                    .pr(px(4.))
                    .gap(px(4.))
                    .relative()
                    .border_r_1()
                    .border_color(c.line)
                    .text_color(if active { c.ink } else { c.muted })
                    .when(active, |d| d.bg(c.paper))
                    .when(!active && menu_target, |d| d.bg(c.canvas))
                    .when(!active, |d| d.hover(move |d| d.bg(c.canvas)))
                    .cursor_pointer()
                    .on_mouse_down(MouseButton::Right, move |event, window, cx| {
                        window.prevent_default();
                        cx.stop_propagation();
                        let _ = menu.update(cx, |ws, cx| {
                            ws.open_tab_menu(target, event.position, c, window, cx)
                        });
                    })
                    .on_click(move |_, window, cx| {
                        let _ = select.update(cx, |ws, cx| ws.activate(index, window, cx));
                    })
                    .child(
                        div()
                            .font_family("Segoe MDL2 Assets")
                            .text_size(px(12.))
                            .text_color(c.muted)
                            .child("\u{e8a5}"),
                    )
                    .child(
                        div()
                            .id(("tab-name", id))
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_size(px(12.))
                            .tooltip(move |_, cx| {
                                cx.new(|_| HeaderTip(full_path.clone(), c)).into()
                            })
                            .child(label),
                    )
                    .when(tab.dirty, |d| {
                        d.child(div().size(px(6.)).flex_none().rounded_full().bg(c.accent))
                    })
                    .child(
                        div()
                            .id(("tab-close", id))
                            .size(px(TAB_CLOSE_WIDTH))
                            .flex_none()
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded_sm()
                            .text_color(c.muted)
                            .hover(move |d| d.bg(c.canvas).text_color(c.ink))
                            .cursor_pointer()
                            .on_click(move |_, window, cx| {
                                cx.stop_propagation();
                                let _ = close.update(cx, |ws, cx| ws.close_tab(index, window, cx));
                            })
                            .child("×"),
                    )
                    .when(active, |d| {
                        d.child(
                            div()
                                .absolute()
                                .bottom_0()
                                .left_0()
                                .right_0()
                                .h(px(1.))
                                .bg(c.accent.opacity(0.8)),
                        )
                    }),
            );
        }
        if overflow {
            bar = bar.child(div().flex_1());
            for (back, label) in [(true, "‹"), (false, "›")] {
                let owner = handle.clone();
                bar = bar.child(
                    div()
                        .id(if back { "previous-tab" } else { "next-tab" })
                        .w(px(28.))
                        .h_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor_pointer()
                        .text_color(c.muted)
                        .hover(move |d| d.bg(c.canvas))
                        .on_click(move |_, w, cx| {
                            let _ = owner.update(cx, |ws, cx| ws.cycle(back, w, cx));
                        })
                        .child(label),
                );
            }
        }
        bar
    }
}
