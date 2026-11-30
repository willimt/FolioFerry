use super::*;
use crate::find_input::{FindInput, QueryChanged};
use viewport::ViewMode;

#[derive(Clone, Copy)]
enum Command {
    Open,
    Recent,
    Settings,
    Updates,
    Find,
    Navigation,
    Focus,
    Actual,
    FitWidth,
    FitPage,
    Continuous,
    Single,
    Facing,
    Cover,
    Bookmark,
    Bookmarks,
    Note,
    Markup,
    Tools,
    Print,
    Image,
    Ocr,
    Save,
    SaveOriginal,
    Undo,
    Redo,
    Properties,
    Capture,
    Define,
    Jump(usize),
}
use Command::*;

pub(super) struct CommandPalette {
    input: Entity<FindInput>,
    pub open: bool,
    selected: usize,
    scroll: UniformListScrollHandle,
}

impl CommandPalette {
    pub fn new(cx: &mut Context<Reader>) -> Self {
        let input = cx.new(|cx| FindInput::with_hint("搜索命令或输入页码…", cx));
        cx.subscribe(&input, |r, _, _: &QueryChanged, cx| {
            r.palette.selected = 0;
            r.palette.scroll.scroll_to_item(0, ScrollStrategy::Top);
            cx.notify();
        })
        .detach();
        Self {
            input,
            open: false,
            selected: 0,
            scroll: UniformListScrollHandle::new(),
        }
    }
}

#[derive(Clone)]
struct Item(Command, &'static str, String, &'static str);
impl Reader {
    fn commands(&self, cx: &App) -> Vec<Item> {
        let query = self.palette.input.read(cx).value().trim().to_lowercase();
        let mut rows = Vec::new();
        if let Ok(n) = query.parse::<usize>()
            && n >= 1
            && n <= self.count
        {
            rows.push(Item(Jump(n - 1), "导航", format!("跳到第 {n} 页"), "Enter"));
        }
        let entries = [
            (Open, "文件", "打开 PDF…", "Ctrl+O"),
            (Recent, "文件", "最近打开", ""),
            (Settings, "工作区", "设置", "Ctrl+,"),
            (Updates, "工作区", "更新与关于", ""),
            (Navigation, "工作区", "切换导航侧栏", "F12"),
            (Focus, "工作区", "专注阅读", "F11"),
            (Find, "导航", "查找文字", "Ctrl+F"),
            (Bookmarks, "导航", "显示个人书签", ""),
            (Bookmark, "导航", "添加或移除本页书签", "Ctrl+D"),
            (Continuous, "视图", "连续滚动", ""),
            (Single, "视图", "单页浏览", ""),
            (Facing, "视图", "双页并排", ""),
            (Cover, "视图", "双页并排 · 单独显示封面", ""),
            (FitPage, "视图", "适合整页", ""),
            (FitWidth, "视图", "适合宽度", ""),
            (Actual, "视图", "实际大小 100%", "Ctrl+0"),
            (Markup, "批注", "批注工具与签名", ""),
            (Note, "批注", "添加便签", "Ctrl+Shift+N"),
            (Undo, "批注", "撤销修改", "Ctrl+Z"),
            (Redo, "批注", "重做修改", "Ctrl+Y"),
            (Save, "文件", "保存批注副本…", "Ctrl+S"),
            (SaveOriginal, "文件", "保存到原文件…", ""),
            (Print, "文件", "打印…", "Ctrl+P"),
            (Tools, "文档", "页面与表单工具", ""),
            (Properties, "文档", "文档属性", ""),
            (Image, "文档", "导出页面图片…", ""),
            (Capture, "文档", "复制区域截图", ""),
            (Define, "阅读", "查询选中单词", "Ctrl+Shift+D"),
            (Ocr, "文档", "文字识别 OCR", ""),
        ];
        for (cmd, group, label, key) in entries {
            if matches!(cmd, Define) && (!self.prefs.lookup_enabled || !self.has_selection()) {
                continue;
            }
            if self.count == 0 && !matches!(cmd, Open | Recent | Settings | Updates) {
                continue;
            }
            if !self.can_annotate && matches!(cmd, Note | Markup) {
                continue;
            }
            if matches!(cmd, Recent) && self.session.recent.is_empty() {
                continue;
            }
            if matches!(cmd, SaveOriginal) && !self.has_edits_to_save() {
                continue;
            }
            let haystack = format!("{group} {label} {key}").to_lowercase();
            if query.split_whitespace().all(|q| haystack.contains(q)) {
                rows.push(Item(cmd, group, label.into(), key));
            }
        }
        rows
    }

    pub(super) fn open_palette(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.recent_open = false;
        self.palette.open = true;
        self.palette.input.update(cx, |s, cx| s.clear(cx));
        w.focus(&self.palette.input.focus_handle(cx));
        cx.notify();
    }

    fn run_command(&mut self, cmd: Command, w: &mut Window, cx: &mut Context<Self>) {
        self.palette.open = false;
        w.focus(&self.focus);
        cx.notify();
        match cmd {
            Open => self.pick(w, cx),
            Recent => {
                self.recent_open = true;
                self.refresh_shared_data(cx);
            }
            Settings => self.open_settings(None, cx),
            Updates => self.open_settings(Some(5), cx),
            Find => self.show_search(w, cx),
            Navigation => self.toggle_pages(w, cx),
            Focus => self.toggle_focus(w, cx),
            Continuous | Single | Facing | Cover => {
                self.pending_position = self.current_position();
                self.wheel_anchor = None;
                self.view_mode = match cmd {
                    Single => ViewMode::Single,
                    Facing => ViewMode::Facing,
                    Cover => ViewMode::Cover,
                    _ => ViewMode::Continuous,
                };
                self.navigation_target = Some(self.page);
            }
            Actual => self.reset_zoom(cx),
            FitWidth => {
                self.fit_page = false;
                self.set_zoom(
                    Zoom::FitWidth {
                        previous_percent: self.zoom.manual_percent(),
                    },
                    cx,
                );
            }
            FitPage => {
                self.fit_page = true;
                self.set_zoom(
                    Zoom::FitWidth {
                        previous_percent: self.zoom.manual_percent(),
                    },
                    cx,
                );
            }
            Bookmark => self.toggle_bookmark(cx),
            Bookmarks => self.show_bookmarks(cx),
            Note => self.toggle_note_tool(w, cx),
            Properties => self.show_properties(w, cx),
            Capture => self.start_crop(w, cx),
            Define => self.define_selection(cx),
            Markup => self.toggle_markup(cx),
            Tools => self.open_doc_tools(w, cx),
            Print => self.print_document(w, cx),
            Image => self.export_page_image(w, cx),
            Ocr => self.ocr_page(w, cx),
            Save => {
                self.save_annotations(w, cx);
            }
            SaveOriginal => self.save_original(w, cx),
            Undo => self.step_annotation_history(false, cx),
            Redo => self.step_annotation_history(true, cx),
            Jump(n) => self.go_to(n, cx),
        }
    }

    pub(super) fn toggle_focus(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.count == 0 {
            return;
        }
        self.pending_position = self.current_position();
        self.focus_mode = !self.focus_mode;
        if self.focus_mode != w.is_fullscreen() {
            w.toggle_fullscreen();
        }
        w.focus(&self.focus);
        cx.notify();
    }

    pub(super) fn palette_key(
        &mut self,
        e: &KeyDownEvent,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let k = &e.keystroke;
        if self.palette.open {
            if self.palette.input.read(cx).is_composing() {
                return true;
            }
            let rows = self.commands(cx);
            let len = rows.len();
            match k.key.as_str() {
                "enter" => {
                    if let Some(row) = rows.get(self.palette.selected) {
                        self.run_command(row.0, w, cx);
                    }
                }
                "escape" => {
                    self.palette.open = false;
                    w.focus(&self.focus);
                }
                "up" if len > 0 => self.palette.selected = (self.palette.selected + len - 1) % len,
                "down" if len > 0 => self.palette.selected = (self.palette.selected + 1) % len,
                _ => return true,
            }
            self.palette
                .scroll
                .scroll_to_item(self.palette.selected, ScrollStrategy::Center);
        } else if k.modifiers.control && k.modifiers.shift && k.key == "p" {
            self.open_palette(w, cx);
        } else if !self.note_draft_dirty() && !k.modifiers.alt && !k.modifiers.platform {
            match (k.modifiers.control, k.key.as_str()) {
                (false, "f11") if !e.is_held => self.toggle_focus(w, cx),
                (false, "escape") if self.focus_mode => self.toggle_focus(w, cx),
                (true, "g") if self.count > 0 && !self.focus_mode => self.edit_page_number(w, cx),
                (true, "g") => self.open_palette(w, cx),
                (true, "d")
                    if k.modifiers.shift && self.prefs.lookup_enabled && self.has_selection() =>
                {
                    self.define_selection(cx)
                }
                (true, "p") if !k.modifiers.shift => self.print_document(w, cx),
                (true, "d") if !k.modifiers.shift => self.toggle_bookmark(cx),
                _ => return false,
            }
        } else {
            return false;
        }
        w.prevent_default();
        cx.stop_propagation();
        cx.notify();
        true
    }

    pub(super) fn palette_panel(&self, c: Colors, w: &Window, cx: &Context<Self>) -> Div {
        let rows = self.commands(cx);
        let count = rows.len();
        let top = if self.focus_mode { 30. } else { 46. };
        let height = (f32::from(w.viewport_size().height) - top - 80.).clamp(55., 350.);
        let list = uniform_list(
            "command-rows",
            count,
            cx.processor(move |r, range: Range<usize>, _, cx| {
                range
                    .map(|i| {
                        let Item(cmd, group, label, key) = rows[i].clone();
                        let selected = r.palette.selected == i;
                        div()
                            .id(("command-row", i))
                            .w_full()
                            .h(px(31.))
                            .px_2()
                            .rounded_sm()
                            .flex()
                            .gap_2()
                            .items_center()
                            .when(selected, |s| s.bg(c.accent.opacity(0.15)))
                            .hover(move |s| s.bg(c.accent.opacity(0.1)))
                            .cursor_pointer()
                            .child(div().text_size(px(12.)).text_color(c.muted).child(group))
                            .child(div().flex_1().text_size(px(13.)).child(label))
                            .child(div().text_size(px(11.)).text_color(c.muted).child(key))
                            .on_click(cx.listener(move |r, _, w, cx| r.run_command(cmd, w, cx)))
                    })
                    .collect()
            }),
        )
        .w_full()
        .track_scroll(self.palette.scroll.clone())
        .h(px((count as f32 * 31.).min(height)));
        div()
            .absolute()
            .inset_0()
            .flex()
            .justify_center()
            .items_start()
            .pt(px(top))
            .occlude()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|r, _, w, cx| {
                    r.palette.open = false;
                    w.focus(&r.focus);
                    cx.notify();
                }),
            )
            .child(
                div()
                    .id("command-palette")
                    .occlude()
                    .w(px((f32::from(w.viewport_size().width) - 40.).min(560.)))
                    .flex()
                    .flex_col()
                    .border_1()
                    .border_color(c.line)
                    .bg(c.paper)
                    .rounded_md()
                    .shadow_lg()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .px_3()
                            .py_2()
                            .border_b_1()
                            .border_color(c.line)
                            .child(
                                div()
                                    .font_family("Segoe MDL2 Assets")
                                    .text_color(c.muted)
                                    .child("\u{e721}"),
                            )
                            .child(div().flex_1().child(self.palette.input.clone())),
                    )
                    .child(div().p_1().child(list))
                    .when(count == 0, |d| {
                        d.child(
                            div()
                                .px_3()
                                .py_2()
                                .text_sm()
                                .text_color(c.muted)
                                .child("没有匹配的命令"),
                        )
                    }),
            )
    }
}
