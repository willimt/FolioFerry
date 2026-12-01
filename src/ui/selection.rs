use super::*;
use crate::i18n::tr;
use crate::pdf::selection::{SelectionQuery, TextPoint, TextSelection};

#[derive(Clone, Copy)]
struct SelectionPress {
    anchor: TextPoint,
    start: Point<Pixels>,
    cursor: Point<Pixels>,
    dragging: bool,
}

#[derive(Default)]
pub(super) struct Selection {
    press: Option<SelectionPress>,
    pub(super) desired: Option<SelectionQuery>,
    pub(super) result: Option<TextSelection>,
    pub(super) error: Option<String>,
    task: Option<Task<()>>,
    copy_requested: bool,
    mark_requested: Option<crate::pdf::highlights::TextStyle>,
    pub(super) lookup_at: Option<Point<Pixels>>,
}

impl Selection {
    pub(super) fn end_gesture(&mut self) {
        self.press = None;
        self.lookup_at = None;
        self.copy_requested = false;
        self.mark_requested = None;
    }
}

impl Reader {
    pub(super) fn mark_selection(&mut self, cx: &mut Context<Self>) {
        self.mark_selection_with(crate::pdf::highlights::TextStyle::Highlight, cx);
    }

    pub(super) fn mark_selection_with(
        &mut self,
        style: crate::pdf::highlights::TextStyle,
        cx: &mut Context<Self>,
    ) {
        if self.saving_annotations() {
            return;
        }
        if self.selection.task.is_some() {
            self.selection.mark_requested = Some(style);
            return;
        }
        let Some(selected) = self.selection.result.as_ref() else {
            return;
        };
        if selected.pages.is_empty() {
            return;
        }
        if !selected.can_annotate {
            self.selection.error = Some(tr("此 PDF 的权限限制了添加批注。").to_owned());
            cx.notify();
            return;
        }
        let selected = self.selection.result.take().unwrap();
        self.selection = Selection::default();
        self.definition = None;
        self.add_highlight(selected.pages, style, cx);
    }

    pub(super) fn has_selection(&self) -> bool {
        self.selection
            .result
            .as_ref()
            .is_some_and(|s| !s.text.is_empty())
    }

    pub(super) fn copy_selection(&mut self, cx: &mut Context<Self>) {
        // A key press immediately after mouse-up must copy the final extent.
        if self.selection.task.is_some() {
            self.selection.copy_requested = true;
        } else if let Some(value) = &self.selection.result {
            if !value.can_copy && !value.text.is_empty() {
                self.selection.error = Some(tr("此 PDF 的权限限制了文字复制。").into());
                cx.notify();
            } else if !value.text.is_empty() {
                cx.write_to_clipboard(ClipboardItem::new_string(value.text.clone()));
            }
        }
    }

    pub(super) fn text_point(&self, position: Point<Pixels>, clamp: bool) -> Option<TextPoint> {
        let bounds = self.scroll.bounds();
        if !clamp && !bounds.contains(&position) {
            return None;
        }
        let cursor = position - bounds.origin;
        let pan = self.scroll.offset();
        let (page, x, y) = self.layout.selection_point(
            cursor.map(f32::from),
            pan.map(|p| -f32::from(p)),
            self.viewport_width,
            clamp,
        )?;
        Some(TextPoint {
            page,
            x: x.into(),
            y: y.into(),
        })
    }

    pub(super) fn selection_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.opening || self.layout.sheets.is_empty() {
            return;
        }
        if self.crop.active {
            if let Some(p) = self.text_point(event.position, false) {
                self.crop.start = Some(p);
                self.crop.end = Some(p);
            }
            window.focus(&self.focus);
            cx.stop_propagation();
            cx.notify();
            return;
        }
        if self.markup_down(event, window, cx) {
            return;
        }
        if self.notes.placing {
            if let Some(p) = self.text_point(event.position, false) {
                self.place_note(p, window, cx);
            }
            cx.stop_propagation();
            return;
        }
        self.cancel_page_interaction();
        self.selection = Selection::default();
        self.selection.press =
            self.text_point(event.position, false)
                .map(|anchor| SelectionPress {
                    anchor,
                    start: event.position,
                    cursor: event.position,
                    dragging: false,
                });
        window.focus(&self.focus);
        cx.notify();
    }

    fn drag_to(&mut self, position: Point<Pixels>, cx: &mut Context<Self>) {
        let Some(press) = &mut self.selection.press else {
            return;
        };
        press.cursor = position;
        if !press.dragging
            && (position.x - press.start.x)
                .abs()
                .max((position.y - press.start.y).abs())
                < px(4.)
        {
            return;
        }
        press.dragging = true;
        let anchor = press.anchor;
        if let Some(focus) = self.text_point(position, true) {
            self.request_selection(SelectionQuery::Range { anchor, focus }, cx);
        }
    }

    fn selection_up(&mut self, event: &MouseUpEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.selection.press.is_none() || event.button != MouseButton::Left {
            return;
        }
        self.drag_to(event.position, cx);
        let press = self.selection.press.take().unwrap();
        if press.dragging {
            cx.stop_propagation();
            return;
        }
        let Some(end) = self
            .text_point(event.position, false)
            .filter(|p| p.page == press.anchor.page)
        else {
            return;
        };
        let link = self
            .cache
            .get(&end.page)
            .and_then(|r| links::hit(&r.links, end.x as f32, end.y as f32))
            .filter(|link| link.contains(press.anchor.x as f32, press.anchor.y as f32));
        if let Some(link) = link {
            if event.click_count == 1 {
                match link.target.clone() {
                    crate::pdf::links::LinkAction::Internal(target) => {
                        self.follow_link(target, None, window, cx)
                    }
                    crate::pdf::links::LinkAction::Web(url) => cx.open_url(&url),
                    crate::pdf::links::LinkAction::FormField(index) => {
                        self.open_form_widget(end.page, index, window, cx);
                    }
                }
            }
        } else if event.click_count == 2 {
            self.selection.lookup_at = self.prefs.lookup_enabled.then_some(event.position);
            self.request_selection(SelectionQuery::Word(end), cx);
        }
    }

    // Windows captures the mouse on button-down. Listen at window scope so the
    // same drag can cross page, sidebar and window edges before button-up.
    pub(super) fn selection_mouse_capture(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let on_move = cx.listener(|r, event: &MouseMoveEvent, w, cx| {
            if r.sidebar_drag.is_some() {
                if event.pressed_button == Some(MouseButton::Left) {
                    r.resize_sidebar(event.position.x, w, false, cx);
                } else {
                    // A lost native capture must not carry a drag into the next click.
                    r.sidebar_drag = None;
                    cx.notify();
                }
                cx.stop_propagation();
                return;
            }
            if event.pressed_button == Some(MouseButton::Left) {
                if r.crop.active {
                    r.move_crop(event.position, cx);
                    return;
                }
                if r.markup_move(event.position, cx) {
                    return;
                }
                r.drag_to(event.position, cx);
            } else {
                r.selection.press = None;
                r.cancel_interrupted_stroke(cx);
            }
        });
        let on_up = cx.listener(|r, event: &MouseUpEvent, w, cx| {
            if event.button == MouseButton::Left && r.sidebar_drag.is_some() {
                r.resize_sidebar(event.position.x, w, true, cx);
                cx.stop_propagation();
                return;
            }
            if event.button == MouseButton::Left && r.crop.active && r.crop.start.is_some() {
                r.finish_crop(event.position, cx);
                cx.stop_propagation();
                return;
            }
            if event.button == MouseButton::Left && r.markup_up(event.position, cx) {
                cx.stop_propagation();
                return;
            }
            r.selection_up(event, w, cx);
        });
        canvas(
            |_, _, _| (),
            move |_, _, window, _| {
                window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                    if phase == DispatchPhase::Capture {
                        on_move(event, window, cx);
                    }
                });
                window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
                    if phase == DispatchPhase::Capture {
                        on_up(event, window, cx);
                    }
                });
            },
        )
        .absolute()
        .inset_0()
    }

    pub(super) fn scroll_selection(&mut self, window: &Window, cx: &mut Context<Self>) {
        let Some(press) = self.selection.press.filter(|p| p.dragging) else {
            return;
        };
        let cursor = (press.cursor - self.scroll.bounds().origin).map(f32::from);
        let step = viewport::selection_scroll_step(
            cursor,
            size(self.viewport_width, self.viewport_height),
        );
        let old = self.scroll.offset();
        let next = point(
            px((f32::from(old.x) - step.x)
                .clamp(-(self.layout.width - self.viewport_width).max(0.), 0.)),
            px((f32::from(old.y) - step.y)
                .clamp(-(self.layout.height - self.viewport_height).max(0.), 0.)),
        );
        if next != old {
            self.scroll.set_offset(next);
            self.drag_to(press.cursor, cx);
            window.request_animation_frame();
        }
    }

    fn request_selection(&mut self, query: SelectionQuery, cx: &mut Context<Self>) {
        if self.selection.desired == Some(query) {
            return;
        }
        self.selection.desired = Some(query);
        if self.selection.task.is_none() {
            self.load_selection(query, cx);
        }
        cx.notify();
    }

    fn load_selection(&mut self, query: SelectionQuery, cx: &mut Context<Self>) {
        let answer = self.worker.select_text(self.document_id, query);
        self.selection.task = Some(cx.spawn(async move |this, cx| {
            let result = answer
                .await
                .unwrap_or_else(|_| Err(tr("文字选区工作线程已停止。").into()));
            let _ = this.update(cx, |r, cx| {
                r.selection.task = None;
                let Some(desired) = r.selection.desired else {
                    return;
                };
                if desired != query {
                    // Keep at most one request in the PDF worker's queue. An
                    // intermediate preview remains useful while dragging.
                    if r.selection.press.is_some()
                        && let Ok(value) = result
                    {
                        r.selection.result = Some(value);
                    }
                    r.load_selection(desired, cx);
                } else {
                    match result {
                        Ok(value) => {
                            r.selection.error = None;
                            if let (Some(anchor), Some(word)) = (
                                r.selection.lookup_at.take(),
                                value.dictionary_word.as_deref(),
                            ) && r.prefs.lookup_enabled
                            {
                                r.define_word(word, anchor, cx);
                            }
                            r.selection.result = Some(value);
                            if std::mem::take(&mut r.selection.copy_requested) {
                                r.copy_selection(cx);
                            }
                            if let Some(style) = r.selection.mark_requested.take() {
                                r.mark_selection_with(style, cx);
                            }
                        }
                        Err(error) => {
                            r.selection.result = None;
                            r.selection.copy_requested = false;
                            r.selection.mark_requested = None;
                            r.selection.lookup_at = None;
                            r.selection.error = Some(error);
                        }
                    }
                }
                cx.notify();
            });
        }));
    }

    pub(super) fn define_word(&mut self, word: &str, anchor: Point<Pixels>, cx: &Context<Self>) {
        let state = self.dictionary.read(cx);
        if !state.enabled() {
            return;
        }
        let entry = state.dictionary.lookup(word, self.prefs.match_lemma);
        self.definition = Some(Definition {
            query: word.into(),
            word: entry
                .as_ref()
                .map(|e| e.headword.clone())
                .unwrap_or_else(|| word.into()),
            phonetic: entry
                .as_ref()
                .filter(|_| self.prefs.show_phonetic)
                .map(|e| e.phonetic.clone())
                .unwrap_or_default(),
            meaning: entry
                .map(|e| e.definition)
                .unwrap_or_else(|| state.missing_word_hint().into()),
            anchor,
        });
    }
    pub(super) fn define_selection(&mut self, cx: &mut Context<Self>) {
        if let Some(selection) = &self.selection.result {
            let word = selection
                .dictionary_word
                .as_deref()
                .unwrap_or(selection.text.trim())
                .to_owned();
            if word.len() <= 128
                && word.chars().any(|c| c.is_ascii_alphabetic())
                && !word.contains(char::is_whitespace)
            {
                self.define_word(&word, self.scroll.bounds().center(), cx);
            } else {
                self.message = tr("请选中一个英文单词。").into();
            }
            cx.notify();
        }
    }

    pub(super) fn selection_layer(
        &self,
        page: usize,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let reader = cx.entity();
        canvas(
            |_, _, _| (),
            move |bounds, _, window, cx| {
                let Some(result) = &reader.read(cx).selection.result else {
                    return;
                };
                let Ok(i) = result.pages.binary_search_by_key(&page, |(page, _)| *page) else {
                    return;
                };
                for run in &result.pages[i].1 {
                    let rect = run.band;
                    let origin = point(
                        bounds.left() + bounds.size.width * rect.left,
                        bounds.top() + bounds.size.height * rect.top,
                    );
                    let end = point(
                        bounds.left() + bounds.size.width * rect.right,
                        bounds.top() + bounds.size.height * rect.bottom,
                    );
                    window.paint_quad(fill(Bounds::from_corners(origin, end), rgba(0x4189d65c)));
                }
            },
        )
        .absolute()
        .inset_0()
        .size_full()
    }
}
