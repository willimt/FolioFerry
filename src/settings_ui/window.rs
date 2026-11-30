use crate::{
    find_input::{FindInput, QueryChanged},
    ui::Reader,
};
use gpui::{prelude::*, *};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows::Win32::{
    Foundation::{GetLastError, HWND, SetLastError, WIN32_ERROR},
    UI::WindowsAndMessaging::{
        GWL_EXSTYLE, GWLP_HWNDPARENT, GetWindowLongW, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE,
        SWP_NOOWNERZORDER, SWP_NOSIZE, SWP_NOZORDER, SetWindowLongPtrW, SetWindowPos,
        WINDOW_LONG_PTR_INDEX, WS_EX_APPWINDOW,
    },
};

fn native_handle(window: &Window) -> Result<HWND> {
    let handle = HasWindowHandle::window_handle(window)
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    match handle.as_raw() {
        RawWindowHandle::Win32(win) => Ok(HWND(win.hwnd.get() as *mut _)),
        _ => Err(std::io::Error::other("无法获取 Windows 窗口句柄").into()),
    }
}

fn set_window_value(hwnd: HWND, index: WINDOW_LONG_PTR_INDEX, value: isize) -> Result<()> {
    // A zero previous value is valid for a window with no previous owner.
    unsafe {
        SetLastError(WIN32_ERROR(0));
        if SetWindowLongPtrW(hwnd, index, value as _) == 0 {
            let error = GetLastError();
            if error.0 != 0 {
                return Err(std::io::Error::from_raw_os_error(error.0 as i32).into());
            }
        }
    }
    Ok(())
}

fn attach_to_owner(window: &Window, owner: HWND) -> Result<()> {
    let hwnd = native_handle(window)?;
    set_window_value(hwnd, GWLP_HWNDPARENT, owner.0 as isize)?;
    // GPUI gives floating windows WS_EX_APPWINDOW. An owned window without
    // that bit shares its owner's taskbar button and keeps its normal frame.
    let style = unsafe { GetWindowLongW(hwnd, GWL_EXSTYLE) } as u32;
    set_window_value(hwnd, GWL_EXSTYLE, (style & !WS_EX_APPWINDOW.0) as isize)?;
    unsafe {
        SetWindowPos(
            hwnd,
            None,
            0,
            0,
            0,
            0,
            SWP_FRAMECHANGED
                | SWP_NOACTIVATE
                | SWP_NOMOVE
                | SWP_NOOWNERZORDER
                | SWP_NOSIZE
                | SWP_NOZORDER,
        )?;
    }
    Ok(())
}

pub(crate) struct SettingsWindow {
    reader: Entity<Reader>,
    filter: Entity<FindInput>,
    owner: AnyWindowHandle,
    focus: FocusHandle,
    _subscriptions: Vec<Subscription>,
}

impl SettingsWindow {
    pub(crate) fn open(
        reader: Entity<Reader>,
        section: Option<usize>,
        owner: &Window,
        cx: &mut App,
    ) -> Result<WindowHandle<Self>> {
        let display = owner.display(cx);
        let available = display.as_ref().map_or(owner.bounds(), |d| d.bounds());
        let width = px(880.).min(available.size.width);
        let height = px(620.).min(available.size.height);
        let center = owner.bounds().center();
        let origin = point(
            (center.x - width * 0.5).clamp(available.left(), available.right() - width),
            (center.y - height * 0.5).clamp(available.top(), available.bottom() - height),
        );
        let options = WindowOptions {
            kind: WindowKind::Floating,
            show: false,
            focus: false,
            display_id: display.map(|d| d.id()),
            window_bounds: Some(WindowBounds::Windowed(Bounds::new(
                origin,
                size(width, height),
            ))),
            window_min_size: Some(size(px(520.).min(width), px(360.).min(height))),
            titlebar: Some(TitlebarOptions {
                title: Some("PaperRipple 设置".into()),
                appears_transparent: true,
                ..Default::default()
            }),
            ..Default::default()
        };
        let native_owner = native_handle(owner)?;
        let owner = owner.window_handle();
        let handle = cx.open_window(options, move |window, cx| {
            window.on_window_should_close(cx, move |_, cx| {
                cx.defer(move |cx| {
                    let _ = owner.update(cx, |_, w, _| w.activate_window());
                });
                true
            });
            cx.new(|cx: &mut Context<Self>| {
                let filter = cx.new(|cx| FindInput::with_hint("搜索设置", cx));
                let subscriptions = vec![
                    cx.observe(&reader, |_, _, cx| cx.notify()),
                    cx.subscribe(&filter, |_, _, _: &QueryChanged, cx| cx.notify()),
                    cx.observe_window_appearance(window, |_, _, cx| cx.notify()),
                    cx.observe_window_activation(window, |this, w, cx| {
                        if w.is_window_active() {
                            this.reader.update(cx, |r, cx| r.refresh_shared_data(cx));
                        }
                        cx.notify();
                    }),
                ];
                Self {
                    reader,
                    filter,
                    owner,
                    focus: cx.focus_handle(),
                    _subscriptions: subscriptions,
                }
            })
        })?;
        handle.update(cx, |this, window, cx| {
            if let Err(error) = attach_to_owner(window, native_owner) {
                window.remove_window();
                return Err(error);
            }
            this.reveal(section, window, cx);
            Ok(())
        })??;
        Ok(handle)
    }

    pub(crate) fn reveal(
        &mut self,
        section: Option<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.reader.update(cx, |r, cx| {
            if let Some(section) = section {
                r.settings_tab = section;
            }
            r.refresh_shared_data(cx);
        });
        if section.is_some() && !self.filter.read(cx).value().is_empty() {
            self.filter.update(cx, |f, cx| f.clear(cx));
        }
        window.activate_window();
        window.focus(&self.filter.focus_handle(cx));
        cx.notify();
    }

    fn key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let key = &event.keystroke;
        let m = key.modifiers;
        if m.alt
            || m.platform
            || self.filter.read(cx).is_composing()
            || super::updates::is_composing(window, cx)
        {
            return;
        }
        match (m.control, m.shift, key.key.as_str()) {
            (false, false, "escape") if !self.filter.read(cx).value().is_empty() => {
                self.filter.update(cx, |field, cx| field.clear(cx));
                window.focus(&self.filter.focus_handle(cx));
            }
            (false, false, "escape") | (true, false, "w") => {
                if !event.is_held {
                    window.remove_window();
                    let owner = self.owner;
                    App::defer(cx, move |cx| {
                        let _ = owner.update(cx, |_, w, _| w.activate_window());
                    });
                }
            }
            (true, false, "f" | ",") => {
                window.focus(&self.filter.focus_handle(cx));
                self.filter.update(cx, |field, cx| field.select_all(cx));
            }
            (false, false, "tab") => window.focus_next(),
            (false, true, "tab") => window.focus_prev(),
            _ => return,
        }
        window.prevent_default();
        cx.stop_propagation();
    }
}

impl Render for SettingsWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (titlebar, body) = self.reader.update(cx, |r, cx| {
            (
                r.settings_titlebar(window, cx),
                r.settings_view(window, cx, &self.filter),
            )
        });
        div()
            .id("settings-window")
            .tab_group()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key))
            .font_family("Segoe UI")
            .size_full()
            .flex()
            .flex_col()
            .overflow_hidden()
            .child(titlebar)
            .child(body)
    }
}
