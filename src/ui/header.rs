use super::{Colors, Reader, tabs::HeaderTip, window_chrome};
use gpui::{prelude::*, *};

pub(super) const HEIGHT: f32 = 34.;

impl Reader {
    fn header_control(
        &self,
        id: &'static str,
        tip: impl Into<String>,
        active: bool,
        c: Colors,
        click: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let tip = tip.into();
        div()
            .id(id)
            .h(px(26.))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .rounded_sm()
            .border_1()
            .border_color(transparent_black())
            .text_color(if active { c.accent } else { c.muted })
            .when(active, |d| {
                d.bg(c.accent.opacity(0.12))
                    .border_color(c.accent.opacity(0.4))
            })
            .tab_index(0)
            .focus(move |d| d.border_color(c.accent))
            .hover(move |d| {
                if active {
                    d.bg(c.accent.opacity(0.18))
                } else {
                    d.bg(c.canvas)
                }
            })
            .cursor_pointer()
            .tooltip(move |_, cx| cx.new(|_| HeaderTip(tip.clone(), c)).into())
            .on_click(cx.listener(move |r, _, w, cx| click(r, w, cx)))
    }

    pub(super) fn header_button(
        &self,
        (id, glyph, tip): (&'static str, &'static str, impl Into<String>),
        label: Option<&'static str>,
        active: bool,
        c: Colors,
        click: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        self.header_control(id, tip, active, c, click, cx)
            .gap(px(5.))
            .when(label.is_none(), |d| d.w(px(30.)))
            .when(label.is_some(), |d| d.px(px(6.)))
            .child(
                div()
                    .font_family("Segoe MDL2 Assets")
                    .text_size(px(13.))
                    .child(glyph),
            )
            .when_some(label, |d, text| {
                d.child(div().text_size(px(12.)).whitespace_nowrap().child(text))
            })
    }

    pub(super) fn zoom_control(&self, c: Colors, cx: &Context<Self>) -> Div {
        let step = |id, glyph, tip, delta| {
            self.header_control(
                id,
                tip,
                false,
                c,
                move |r, w, cx| r.resize_page(delta, w, cx),
                cx,
            )
            .w(px(25.))
            .h(px(24.))
            .font_family("Segoe MDL2 Assets")
            .text_size(px(10.))
            .child(SharedString::new_static(glyph))
        };
        div()
            .flex()
            .items_center()
            .flex_none()
            .rounded_md()
            .border_1()
            .border_color(c.line)
            .bg(c.paper)
            .child(step("minus", "\u{e738}", "缩小（Ctrl+−）", -25))
            .child(
                self.header_control(
                    "zoom-percent",
                    "恢复 100%（Ctrl+0）",
                    false,
                    c,
                    |r, _, cx| r.reset_zoom(cx),
                    cx,
                )
                .w(px(44.))
                .h(px(24.))
                .font_family("Segoe UI")
                .text_size(px(12.))
                .text_color(c.ink)
                .child(format!("{}%", self.percent())),
            )
            .child(step("plus", "\u{e710}", "放大（Ctrl+＋）", 25))
    }

    pub(super) fn file_tools_width(&self, window: &Window) -> f32 {
        let width = f32::from(window.viewport_size().width);
        if width >= 820. && (self.pages_open || self.search.results_open) {
            width - self.reading_width(window)
        } else if width >= 820. {
            90.
        } else {
            78.
        }
    }

    pub(super) fn file_tools(&self, c: Colors, width: f32, cx: &Context<Self>) -> Div {
        let labels = false;
        let mut tools = div()
            .flex()
            .flex_none()
            .h_full()
            .items_center()
            .pl(px(8.))
            .gap_1()
            .when(self.document_tab, |d| {
                d.w(px(width)).border_r_1().border_color(c.line)
            })
            .when(width >= 160. && self.document_tab, |d| {
                d.child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_size(px(12.))
                        .text_color(c.muted)
                        .child("文档导航"),
                )
            })
            .child(self.header_button(
                ("open", "\u{e8e5}", "打开 PDF（Ctrl+O）"),
                labels.then_some("打开 PDF"),
                false,
                c,
                |r, w, cx| r.pick(w, cx),
                cx,
            ));
        if !self.session.recent.is_empty() {
            let anchor = self.recent_anchor.clone();
            tools = tools.child(
                div()
                    .on_children_prepainted(move |bounds, _, _| {
                        if let Some(bounds) = bounds.first() {
                            anchor.set(*bounds);
                        }
                    })
                    .child(self.header_button(
                        ("recent", "\u{e81c}", "最近打开的文档"),
                        labels.then_some("最近"),
                        self.recent_open,
                        c,
                        |r, _, cx| {
                            r.cancel_page_interaction();
                            if !r.recent_open {
                                r.refresh_shared_data(cx);
                            }
                            r.recent_open = !r.recent_open && !r.session.recent.is_empty();
                            cx.notify();
                        },
                        cx,
                    )),
            );
        }
        tools
    }

    pub(super) fn title_bar(&self, c: Colors, window: &Window, cx: &Context<Self>) -> Div {
        let width = f32::from(window.viewport_size().width);
        let drag = window_chrome::drag_region()
            .pl(px(12.))
            .overflow_hidden()
            .child(img(self.icon.clone()).size(px(15.)).flex_none());
        let mut actions = div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(2.))
            .pr(px(8.));
        if !self.document_tab {
            actions = actions.child(self.file_tools(c, if width >= 660. { 164. } else { 82. }, cx));
        }
        if self.count > 0 {
            actions = actions
                .child(self.header_button(
                    ("annotation-tools", "\u{e70f}", "批注工具与签名"),
                    None,
                    false,
                    c,
                    |r, _, cx| r.toggle_markup(cx),
                    cx,
                ))
                .child(self.header_button(
                    ("add-note", "\u{e70b}", "添加便签（Ctrl+Shift+N）"),
                    None,
                    self.notes.placing,
                    c,
                    Self::toggle_note_tool,
                    cx,
                ))
                .child(self.header_button(
                    ("find", "\u{e721}", "查找（Ctrl+F）"),
                    None,
                    self.search.visible,
                    c,
                    |r, w, cx| r.show_search(w, cx),
                    cx,
                ))
                .child(self.header_button(
                    ("doc-tools", "\u{e8b7}", "文档工具与属性"),
                    None,
                    false,
                    c,
                    Self::open_doc_tools,
                    cx,
                ));
        }
        actions = actions.child(self.header_button(
            ("settings", "\u{e713}", "设置（Ctrl+,）"),
            None,
            false,
            c,
            |r, _, cx| r.open_settings(None, cx),
            cx,
        ));
        div()
            .w_full()
            .h(px(HEIGHT))
            .flex()
            .flex_none()
            .items_center()
            .bg(if window.is_window_active() {
                c.chrome
            } else {
                c.panel
            })
            .border_b_1()
            .border_color(c.line)
            .child(
                self.header_button(
                    ("workspace-menu", "\u{e700}", "命令面板（Ctrl+Shift+P）"),
                    None,
                    self.palette.open,
                    c,
                    Self::open_palette,
                    cx,
                )
                .ml(px(5.)),
            )
            .child(drag)
            .child(actions)
            .child(window_chrome::caption_controls(c, window, cx))
    }
}
