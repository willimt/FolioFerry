use super::{Colors, Reader};
use crate::i18n::tr;
use crate::ui::reference::ReferenceTarget;
use gpui::{prelude::*, *};

impl Reader {
    pub(in crate::ui) fn search_results(
        &self,
        c: Colors,
        width: f32,
        overlay: bool,
        cx: &Context<Self>,
    ) -> Div {
        let header = div()
            .flex()
            .items_center()
            .justify_between()
            .h(px(36.))
            .flex_none()
            .px_2()
            .border_b_1()
            .border_color(c.line)
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_size(gpui::rems(12. / 16.))
                    .child(tr("查找结果")),
            )
            .child(self.header_button(
                ("hide-find-results", "\u{e76b}", tr("收起查找结果")),
                None,
                false,
                c,
                |r, _, cx| {
                    r.search.results_open = false;
                    cx.notify();
                },
                cx,
            ));
        let panel = div()
            .w(px(width))
            .h_full()
            .flex_none()
            .flex()
            .flex_col()
            .bg(c.panel)
            .border_r_1()
            .border_color(c.line)
            .px(px(5.))
            .when(overlay, |d| {
                d.absolute().left_0().top_0().shadow_md().occlude()
            })
            .child(header);
        if self.search.hits.is_empty() {
            let status = self.search.status(self.count);
            let label = if status.is_empty() {
                tr("输入关键词后显示结果").to_string()
            } else {
                status
            };
            return panel.child(div().p_2().text_sm().text_color(c.muted).child(label));
        }
        let list = uniform_list(
            "find-result-list",
            self.search.hits.len(),
            cx.processor(move |r, range: std::ops::Range<usize>, _, cx| {
                range
                    .filter_map(|i| {
                        let (page, hit) = r.search.hits.get(i)?;
                        let selected = r.search.selected == i;
                        let target = ReferenceTarget::SearchHit {
                            generation: r.search.generation,
                            index: i,
                        };
                        Some(
                            div()
                                .id(("find-result", i))
                                .w_full()
                                .min_w_0()
                                .h(px(50.))
                                .flex()
                                .items_center()
                                .px_2()
                                .gap_1()
                                .rounded_sm()
                                .cursor_pointer()
                                .when(selected, |row| row.bg(c.selection_background(0.13)))
                                .hover(move |row| row.bg(c.canvas))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .flex()
                                        .flex_col()
                                        .gap_1()
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(if selected {
                                                    c.accent
                                                } else {
                                                    c.muted
                                                })
                                                .child(crate::tr_format!(
                                                    "第 {} 页",
                                                    "Page {}",
                                                    page + 1
                                                )),
                                        )
                                        .child(
                                            div()
                                                .w_full()
                                                .truncate()
                                                .text_sm()
                                                .text_color(c.ink)
                                                .child(hit.excerpt.clone()),
                                        ),
                                )
                                .child(r.reference_target_button(
                                    ("find-reference", i),
                                    target,
                                    c,
                                    cx,
                                ))
                                .on_mouse_down(
                                    MouseButton::Right,
                                    cx.listener(move |r, e: &MouseDownEvent, w, cx| {
                                        r.reference_target_menu(target, e.position, w, cx)
                                    }),
                                )
                                .on_click(cx.listener(move |r, _, w, cx| {
                                    r.search.selected = i;
                                    if w.viewport_size().width < px(820.) {
                                        r.search.results_open = false;
                                        r.pages_open = false;
                                    }
                                    r.reveal_search_hit(cx);
                                })),
                        )
                    })
                    .collect()
            }),
        )
        .track_scroll(self.search.results_scroll.clone())
        .w_full()
        .flex_1()
        .min_h_0();
        panel.child(list)
    }
}
