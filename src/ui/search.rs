use super::{Colors, Reader};
use crate::{
    find_input::{FindInput, QueryChanged},
    pdf::SearchHit,
};
use gpui::{prelude::*, *};
use std::time::{Duration, Instant};
mod results;

pub(super) const BAR_HEIGHT: f32 = 42.;
pub(super) const RESULTS_WIDTH: f32 = 264.;
const MAX_HITS: usize = 5000;

pub(super) struct SearchState {
    pub(super) input: Entity<FindInput>,
    pub(super) visible: bool,
    pub(super) hits: Vec<(usize, SearchHit)>,
    pub(super) results_open: bool,
    results_scroll: UniformListScrollHandle,
    selected: usize,
    generation: u64,
    scanned: usize,
    skipped: usize,
    limited: bool,
    running: bool,
    error: Option<String>,
    task: Option<Task<()>>,
}

impl SearchState {
    pub(super) fn new(cx: &mut Context<Reader>) -> Self {
        let input = cx.new(FindInput::new);
        cx.subscribe(&input, |reader, _, _: &QueryChanged, cx| {
            if reader.search.visible {
                reader.start_search(cx);
            }
        })
        .detach();
        Self {
            input,
            visible: false,
            hits: Vec::new(),
            results_open: false,
            results_scroll: UniformListScrollHandle::new(),
            selected: 0,
            generation: 0,
            scanned: 0,
            skipped: 0,
            limited: false,
            running: false,
            error: None,
            task: None,
        }
    }

    fn reset(&mut self) {
        self.task = None;
        self.generation += 1;
        self.hits.clear();
        self.selected = 0;
        self.results_scroll = UniformListScrollHandle::new();
        self.scanned = 0;
        self.skipped = 0;
        self.limited = false;
        self.running = false;
        self.error = None;
    }

    fn status(&self, count: usize) -> String {
        if let Some(error) = &self.error {
            return error.clone();
        }
        let mut text = if self.hits.is_empty() {
            if self.running {
                format!("正在查找  {} / {} 页", self.scanned, count)
            } else if self.scanned > 0 {
                "未找到匹配项".to_owned()
            } else {
                String::new()
            }
        } else {
            let suffix = if self.limited { "+" } else { "" };
            let mut hits = format!("{} / {}{suffix}", self.selected + 1, self.hits.len());
            if self.running {
                hits.push_str(" · 查找中");
            }
            hits
        };
        if self.skipped > 0 {
            text.push_str(&format!(" · {} 页未查找", self.skipped));
        }
        text
    }
}

impl Reader {
    pub(super) fn show_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.opening || self.count == 0 {
            return;
        }
        self.recent_open = false;
        self.cancel_page_interaction();
        if !self.search.visible {
            self.search.visible = true;
            self.start_search(cx);
        }
        window.focus(&self.search.input.focus_handle(cx));
        self.search
            .input
            .update(cx, |input, cx| input.select_all(cx));
        cx.notify();
    }

    pub(super) fn dismiss_search(&mut self, cx: &mut Context<Self>) {
        self.search.visible = false;
        self.search.results_open = false;
        self.search.reset();
        self.search
            .input
            .update(cx, |input, cx| input.finish_composition(cx));
    }

    pub(super) fn close_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.dismiss_search(cx);
        window.focus(&self.focus);
        cx.notify();
    }

    fn start_search(&mut self, cx: &mut Context<Self>) {
        self.search.reset();
        let query = self.search.input.read(cx).value().to_owned();
        cx.notify();
        if query.trim().is_empty() || self.count == 0 {
            return;
        }
        if query.contains('\0') {
            self.search.error = Some("查找文字包含无效字符".to_owned());
            return;
        }

        self.search.running = true;
        let document = self.document_id;
        let generation = self.search.generation;
        let pages = self.count;
        let pause = cx.background_executor().timer(Duration::from_millis(180));
        self.search.task = Some(cx.spawn(async move |reader, cx| {
            pause.await;
            let mut last_refresh = Instant::now();
            for page in 0..pages {
                // Queue at most one page so scrolling or selecting text can still reach PDFium.
                let Ok(Some(reply)) = reader.update(cx, |r, _| {
                    (r.document_id == document && r.search.generation == generation).then(|| {
                        r.worker.search_page(
                            document,
                            page,
                            query.clone(),
                            MAX_HITS - r.search.hits.len(),
                        )
                    })
                }) else {
                    return;
                };
                let result = reply.await;
                let keep_searching = reader.update(cx, |r, cx| {
                    if r.document_id != document || r.search.generation != generation {
                        return false;
                    }
                    let first_new = r.search.hits.len();
                    match result {
                        Ok(Ok(matches)) => {
                            r.search.limited |= matches.truncated;
                            r.search
                                .hits
                                .extend(matches.hits.into_iter().map(|hit| (page, hit)));
                        }
                        Ok(Err(_)) => r.search.skipped += 1,
                        Err(_) => r.search.error = Some("PDF 工作线程已停止".into()),
                    }
                    r.search.scanned = page + 1;
                    let first_match = first_new == 0 && !r.search.hits.is_empty();
                    if first_match {
                        r.reveal_search_hit(cx);
                    }
                    let done = r.search.scanned == pages
                        || r.search.error.is_some()
                        || (r.search.hits.len() == MAX_HITS && r.search.limited);
                    r.search.running = !done;
                    if first_match || done || last_refresh.elapsed() >= Duration::from_millis(70) {
                        last_refresh = Instant::now();
                        cx.notify();
                    }
                    !done
                });
                if !keep_searching.unwrap_or(false) {
                    break;
                }
            }
        }));
    }

    pub(super) fn step_search(&mut self, backwards: bool, cx: &mut Context<Self>) {
        let count = self.search.hits.len();
        if count == 0 {
            return;
        }
        self.search.selected = if backwards {
            self.search.selected.checked_sub(1).unwrap_or(count - 1)
        } else {
            (self.search.selected + 1) % count
        };
        self.reveal_search_hit(cx);
        cx.notify();
    }

    fn reveal_search_hit(&mut self, cx: &mut Context<Self>) {
        let Some(&(page, ref hit)) = self.search.hits.get(self.search.selected) else {
            return;
        };
        let Some(rect) = hit.rects.first().copied() else {
            return;
        };
        let Some(sheet) = self.layout.sheets.get(page) else {
            return;
        };
        let Some(mut position) = self.current_position() else {
            return;
        };
        let y = (sheet.top + rect.top * sheet.height - self.viewport_height * 0.32)
            .clamp(0., (self.layout.height - self.viewport_height).max(0.));
        (position.page, position.y) = if self.view_mode == super::viewport::ViewMode::Single {
            (
                page,
                ((rect.top * sheet.height - self.viewport_height * 0.32 + 22.)
                    / (sheet.height + 16.))
                    .clamp(0., 1.),
            )
        } else {
            self.layout.anchor(y)
        };
        let pan = sheet.screen_left(self.viewport_width, 0.) + rect.left * sheet.width
            - self.viewport_width * 0.25;
        position.x = self.layout.destination_x(*sheet, self.viewport_width, pan);
        self.cancel_page_interaction();
        self.pending_position = Some(position);
        self.outline.clicked = None;
        self.navigation_target = Some(page);
        self.pages_scroll
            .scroll_to_item(page, ScrollStrategy::Center);
        if self.search.results_open {
            self.search
                .results_scroll
                .scroll_to_item(self.search.selected, ScrollStrategy::Center);
        }
        cx.notify();
    }

    pub(super) fn search_bar(&self, c: Colors, cx: &Context<Self>) -> Div {
        let enabled = !self.search.hits.is_empty();
        div()
            .h(px(BAR_HEIGHT))
            .flex_none()
            .px_4()
            .gap_2()
            .flex()
            .items_center()
            .bg(c.panel)
            .border_b_1()
            .border_color(c.line)
            .child(
                div()
                    .h(px(28.))
                    .w(px(250.))
                    .min_w(px(60.))
                    .px_2()
                    .bg(c.paper)
                    .border_1()
                    .border_color(c.line)
                    .rounded_md()
                    .text_sm()
                    .child(self.search.input.clone()),
            )
            .child(
                div()
                    .flex_1()
                    .truncate()
                    .text_xs()
                    .text_color(c.muted)
                    .child(self.search.status(self.count)),
            )
            .child(self.button(
                "find-results",
                "结果列表",
                c,
                self.search.results_open,
                |r, _, cx| {
                    r.search.results_open = !r.search.results_open;
                    if r.search.results_open && !r.search.hits.is_empty() {
                        r.search
                            .results_scroll
                            .scroll_to_item(r.search.selected, ScrollStrategy::Center);
                    }
                    cx.notify();
                },
                cx,
            ))
            .child(
                self.button(
                    "find-prev",
                    "上一处",
                    c,
                    false,
                    |r, _, cx| r.step_search(true, cx),
                    cx,
                )
                .when(!enabled, |d| d.opacity(0.45)),
            )
            .child(
                self.button(
                    "find-next",
                    "下一处",
                    c,
                    false,
                    |r, _, cx| r.step_search(false, cx),
                    cx,
                )
                .when(!enabled, |d| d.opacity(0.45)),
            )
            .child(self.button(
                "find-close",
                "关闭",
                c,
                false,
                |r, w, cx| r.close_search(w, cx),
                cx,
            ))
    }

    pub(super) fn highlight_layer(&self, page: usize, cx: &Context<Self>) -> AnyElement {
        let reader = cx.entity();
        canvas(
            |_, _, _| (),
            move |bounds, (), window, cx| {
                let search = &reader.read(cx).search;
                let first = search.hits.partition_point(|(index, _)| *index < page);
                for (offset, (_, hit)) in search.hits[first..]
                    .iter()
                    .take_while(|(index, _)| *index == page)
                    .enumerate()
                {
                    let active = first + offset == search.selected;
                    for rect in &hit.rects {
                        let area = Bounds::from_corners(
                            point(
                                bounds.left() + bounds.size.width * rect.left,
                                bounds.top() + bounds.size.height * rect.top,
                            ),
                            point(
                                bounds.left() + bounds.size.width * rect.right,
                                bounds.top() + bounds.size.height * rect.bottom,
                            ),
                        );
                        if active {
                            window.paint_quad(quad(
                                area,
                                px(1.),
                                rgba(0xf39a257a),
                                px(1.),
                                rgb(0xb36616),
                                BorderStyle::Solid,
                            ));
                        } else {
                            window.paint_quad(fill(area, rgba(0xf7d44b66)));
                        }
                    }
                }
            },
        )
        .absolute()
        .inset_0()
        .size_full()
        .into_any_element()
    }
}
