use super::{Colors, Reader, tabs::HeaderTip, window_chrome};
use crate::i18n::tr;
use gpui::{prelude::*, *};
use std::{cell::Cell, rc::Rc};

pub(super) const HEIGHT: f32 = 34.;

pub(super) fn symbol(glyph: &'static str, size: f32, color: Hsla) -> Div {
    div()
        .flex_none()
        .font_family("Segoe MDL2 Assets")
        .text_size(px(size))
        .text_color(color)
        .child(glyph)
}

fn anchored_button(bounds: Rc<Cell<Bounds<Pixels>>>, button: Stateful<Div>) -> Div {
    div()
        .flex_none()
        .on_children_prepainted(move |children, _, _| {
            if let Some(rect) = children.first() {
                bounds.set(*rect);
            }
        })
        .child(button)
}

pub(super) fn divider(c: Colors) -> Div {
    div().flex_none().w(px(1.)).h(px(14.)).mx(px(3.)).bg(c.line)
}

impl Reader {
    pub(super) fn header_control(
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
            .rounded(px(4.))
            .border_1()
            .border_color(transparent_black())
            .text_color(if active { c.accent } else { c.muted })
            .when(active, |d| d.bg(c.selection_background(0.13)))
            .tab_index(0)
            .focus(move |d| d.border_color(c.accent))
            .hover(move |d| {
                if active {
                    d.bg(c.selection_background(0.18))
                } else {
                    d.bg(c.muted.opacity(0.12)).text_color(c.ink)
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
                d.child(
                    div()
                        .text_size(gpui::rems(12. / 16.))
                        .whitespace_nowrap()
                        .child(text),
                )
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
            .child(step("minus", "\u{e738}", tr("缩小（Ctrl+−）"), -25))
            .child(
                self.header_control(
                    "zoom-percent",
                    tr("恢复 100%（Ctrl+0）"),
                    false,
                    c,
                    |r, _, cx| r.reset_zoom(cx),
                    cx,
                )
                .w(px(44.))
                .h(px(24.))
                .text_size(gpui::rems(12. / 16.))
                .text_color(c.ink)
                .child(format!("{}%", self.percent())),
            )
            .child(step("plus", "\u{e710}", tr("放大（Ctrl+＋）"), 25))
    }

    pub(super) fn file_tools_width(&self, window: &Window) -> f32 {
        let width = f32::from(window.viewport_size().width);
        if width >= 820. && (self.pages_open || self.search.results_open) {
            self.sidebar_width(window)
        } else if width >= 820. {
            90.
        } else {
            78.
        }
    }

    pub(super) fn file_tools(&self, c: Colors, width: f32, cx: &Context<Self>) -> Div {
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
                        .text_size(gpui::rems(12. / 16.))
                        .text_color(c.muted)
                        .child(tr("文档导航")),
                )
            })
            .child(self.header_button(
                ("open", "\u{e8e5}", tr("打开 PDF（Ctrl+O）")),
                None,
                false,
                c,
                |r, w, cx| r.pick(w, cx),
                cx,
            ));
        if !self.session.recent.is_empty() {
            tools = tools.child(anchored_button(
                self.recent_anchor.clone(),
                self.header_button(
                    ("recent", "\u{e81c}", tr("最近打开的文档")),
                    None,
                    self.recent_open,
                    c,
                    Self::toggle_recent,
                    cx,
                ),
            ));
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
                .child(anchored_button(
                    self.reading_mode_anchor.clone(),
                    self.header_button(
                        ("reading-modes", "\u{e8f1}", tr("阅读模式")),
                        (width >= 660.).then_some(tr("阅读模式")),
                        self.reading_mode_cursor.is_some(),
                        c,
                        Self::toggle_reading_modes,
                        cx,
                    ),
                ))
                .child(self.header_button(
                    (
                        "pin-reference",
                        "\u{e718}",
                        if self.reference.is_some() {
                            tr("关闭参考页")
                        } else {
                            tr("固定当前页为参考页")
                        },
                    ),
                    (width >= 1080.).then_some(tr("参考页")),
                    self.reference.is_some(),
                    c,
                    Self::toggle_reference,
                    cx,
                ))
                .child(anchored_button(
                    self.markup_anchor.clone(),
                    self.header_button(
                        ("annotation-tools", "\u{e70f}", tr("批注工具与签名")),
                        (width >= 920.).then_some(tr("批注")),
                        self.markup_active(),
                        c,
                        |r, _, cx| r.toggle_markup(cx),
                        cx,
                    ),
                ))
                .child(self.header_button(
                    ("add-note", "\u{e70b}", tr("添加便签（Ctrl+Shift+N）")),
                    None,
                    self.notes.placing,
                    c,
                    Self::toggle_note_tool,
                    cx,
                ))
                .child(self.header_button(
                    ("find", "\u{e721}", tr("查找（Ctrl+F）")),
                    None,
                    self.search.visible,
                    c,
                    |r, w, cx| {
                        if r.search.visible {
                            r.close_search(w, cx);
                        } else {
                            r.show_search(w, cx);
                        }
                    },
                    cx,
                ))
                .child(anchored_button(
                    self.tools_anchor.clone(),
                    self.header_button(
                        ("doc-tools", "\u{e8b7}", tr("文档工具与属性")),
                        None,
                        self.doc_tools_visible(),
                        c,
                        Self::toggle_doc_tools,
                        cx,
                    ),
                ))
                .child(divider(c));
        }
        actions = actions.child(self.header_button(
            ("settings", "\u{e713}", tr("设置（Ctrl+,）")),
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
                anchored_button(
                    self.palette_anchor.clone(),
                    self.header_button(
                        ("workspace-menu", "\u{e700}", tr("命令面板（Ctrl+Shift+P）")),
                        None,
                        self.palette.open,
                        c,
                        Self::open_palette,
                        cx,
                    ),
                )
                .ml(px(5.)),
            )
            .child(drag)
            .child(actions)
            .child(window_chrome::caption_controls(c, window, cx))
    }
}
