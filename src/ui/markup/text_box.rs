use super::*;
use crate::find_input::QueryChanged;
use crate::pdf::graphics::TextLayout;

pub(super) struct PageTextEditor {
    pub(super) id: Option<TextBoxId>,
    page: usize,
    original: Option<Graphic>,
    initial: TextLayout,
    layout: TextLayout,
    color: [u8; 3],
    input: Entity<FindInput>,
    shaper: Arc<WindowTextSystem>,
    dirty: bool,
    drag: Option<(Vertex, TextLayout)>,
    _changes: Subscription,
}

fn ink_bounds(g: &Graphic) -> Option<[f32; 4]> {
    let mut vertices = g.paths.iter().flatten();
    let &[x, y] = vertices.next()?;
    Some(vertices.fold([x, y, x, y], |[l, t, r, b], &[x, y]| {
        [l.min(x), t.min(y), r.max(x), b.max(y)]
    }))
}

fn translated(mut layout: TextLayout, dx: f32, dy: f32) -> TextLayout {
    let [l, t, r, b] = layout.bounds;
    let dx = dx.clamp(-l, (1. - r).max(-l));
    let dy = dy.clamp(-t, (1. - b).max(-t));
    layout.bounds = [l + dx, t + dy, r + dx, b + dy];
    layout
}

#[cfg(test)]
mod tests {
    use super::{layout_at, translated};

    #[test]
    fn placing_near_the_right_edge_uses_the_remaining_width() {
        let layout = layout_at([0.91, 0.45], 600., 800.);
        assert!((layout.bounds[0] - 0.91).abs() < 1e-6);
        assert!((layout.bounds[2] - 1.).abs() < 1e-6);
        assert_eq!(layout.bounds[1], 0.45);
    }

    #[test]
    fn dragging_beyond_the_sheet_preserves_size_and_type() {
        let initial = layout_at([0.42, 0.25], 600., 800.);
        let moved = translated(initial.clone(), -2., 2.);
        let [l, t, r, b] = moved.bounds;
        assert_eq!(l, 0.);
        assert!((b - 1.).abs() < 1e-6);
        assert!((r - l - (initial.bounds[2] - initial.bounds[0])).abs() < 1e-6);
        assert!((b - t - (initial.bounds[3] - initial.bounds[1])).abs() < 1e-6);
        assert_eq!(initial.font_size, moved.font_size);
    }
}

fn layout_at([x, y]: Vertex, w: f32, h: f32) -> TextLayout {
    let font_size = 12_f32.min(h / 4.).min(w / 3.);
    let width = (160. / w).min((1. - x).max(3. * font_size / w)).min(1.);
    let height = (font_size * lettering::LINE_SPACING / h).min(1.);
    let l = x.clamp(0., 1. - width);
    let t = y.clamp(0., 1. - height);
    TextLayout {
        bounds: [l, t, (l + width).min(1.), (t + height).min(1.)],
        font_size,
        family: crate::pdf::graphics::DEFAULT_TEXT_FAMILY.into(),
    }
}

fn existing_layout(graphic: &Graphic, w: f32, h: f32) -> Option<TextLayout> {
    if let Some(layout) = graphic.text_layout.clone() {
        return Some(layout);
    }
    // Older versions stored glyph outlines without the editable frame or type size.
    let bounds = ink_bounds(graphic)?;
    let rows = graphic.caption.as_deref()?.lines().count().max(1) as f32;
    let font_size = ((bounds[3] - bounds[1]) * h / (1.4 * rows - 0.4)).clamp(3., 144.);
    Some(TextLayout {
        bounds: [
            bounds[0],
            bounds[1],
            bounds[2].max((bounds[0] + 30. / w).min(1.)),
            bounds[3],
        ],
        font_size,
        family: crate::pdf::graphics::DEFAULT_TEXT_FAMILY.into(),
    })
}

impl PageTextEditor {
    fn caption(&self) -> &str {
        self.original
            .as_ref()
            .and_then(|g| g.caption.as_deref())
            .unwrap_or("")
    }

    fn graphic(&self, size: (f64, f64), cx: &App) -> Result<Option<Graphic>, String> {
        let text = self.input.read(cx).value();
        if text.trim().is_empty() {
            return if self.id.is_some() {
                Err(tr("文本框请输入 1 到 256 个字符。").into())
            } else {
                Ok(None)
            };
        }
        let [l, t, r, b] = self.layout.bounds;
        if text == self.caption()
            && self.layout.family == self.initial.family
            && self.layout.font_size == self.initial.font_size
            && let Some(mut g) = self.original.clone()
        {
            // Keep the original glyph shapes and line breaks during a pure move.
            let dx = l - self.initial.bounds[0];
            let dy = t - self.initial.bounds[1];
            for pt in g.paths.iter_mut().flatten() {
                pt[0] = (pt[0] + dx).clamp(0., 1.);
                pt[1] = (pt[1] + dy).clamp(0., 1.);
            }
            g.text_layout = Some(self.layout.clone());
            return Ok(Some(g));
        }
        let (w, h) = (size.0 as f32, size.1 as f32);
        let lines = lettering::layout(
            text,
            &self.layout.family,
            self.layout.font_size,
            (r - l) * w,
            &self.shaper,
        )?;
        let height = lettering::height(&lines, self.layout.font_size);
        let mut paths = lettering::outline(&lines, &self.layout.family, self.layout.font_size)?;
        let mut layout = self.layout.clone();
        let needed = (height / h).max(b - t);
        if needed > 1. {
            return Err(tr("文字超出页面，请移动文本框或缩短内容。").into());
        }
        let top = t.min(1. - needed);
        layout.bounds = [l, top, r, (top + needed).min(1.)];
        for pt in paths.iter_mut().flatten() {
            pt[0] = (l + pt[0] / w).clamp(0., 1.);
            pt[1] = (top + pt[1] / h).clamp(0., 1.);
        }
        Ok(Some(Graphic {
            page: self.page,
            kind: Kind::Text,
            weight: 1.,
            color: self.color,
            image: None,
            paths,
            caption: Some(text.to_owned()),
            text_layout: Some(layout),
            source_index: self.original.as_ref().and_then(|g| g.source_index),
        }))
    }
}

impl Reader {
    pub(in crate::ui) fn select_text_box_tool(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.select_draw(Kind::Text, w, cx);
    }
    pub(in crate::ui) fn text_box_open(&self) -> bool {
        self.markup.text_editor.is_some()
    }
    pub(in crate::ui) fn text_box_dirty(&self) -> bool {
        self.markup.text_editor.as_ref().is_some_and(|e| e.dirty)
    }
    pub(in crate::ui) fn text_box_focus(&self, cx: &App) -> Option<FocusHandle> {
        Some(self.markup.text_editor.as_ref()?.input.focus_handle(cx))
    }
    pub(in crate::ui) fn recovery_text_box(
        &self,
        cx: &App,
    ) -> Option<(Option<TextBoxId>, Graphic)> {
        let e = self.markup.text_editor.as_ref().filter(|e| e.dirty)?;
        Some((e.id, e.graphic(*self.sizes.get(e.page)?, cx).ok()??))
    }
    pub(in crate::ui) fn commit_text_box(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(e) = self.markup.text_editor.as_ref() else {
            return true;
        };
        e.input.update(cx, |i, cx| i.finish_composition(cx));
        let dirty = e.layout != e.initial || e.input.read(cx).value() != e.caption();
        if dirty {
            match e.graphic(self.sizes[e.page], cx) {
                Ok(Some(g)) => {
                    self.annotations.set_text_box(e.id, g);
                }
                Ok(None) => {}
                Err(message) => {
                    self.message = message;
                    cx.notify();
                    return false;
                }
            }
        }
        self.markup.text_editor = None;
        if dirty {
            self.notify_annotation_change(cx);
        } else {
            cx.notify();
        }
        true
    }

    pub(super) fn text_box_key(
        &mut self,
        e: &KeyDownEvent,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let editor = self.markup.text_editor.as_ref().unwrap();
        let focused = editor.input.focus_handle(cx).is_focused(w);
        if focused && editor.input.read(cx).is_composing() {
            return true;
        }
        let key = &e.keystroke;
        match (key.modifiers.control, key.key.as_str()) {
            (false, "escape") => {
                self.markup.text_editor = None;
                self.notify_annotation_change(cx);
            }
            (true, "enter") => {
                if !self.commit_text_box(cx) {
                    return true;
                }
            }
            (true, "s" | "w" | "tab" | "o" | "," | "p") => return false,
            _ => return focused && key.key != "tab",
        }
        w.focus(&self.focus);
        w.prevent_default();
        cx.stop_propagation();
        cx.notify();
        true
    }

    fn hit_text_box(&self, page: usize, point: Vertex) -> Option<(TextBoxId, Graphic)> {
        let slot = self.layout.sheets[page];
        let inside = |[l, t, r, b]: [f32; 4]| {
            point[0] >= l - 3. / slot.width
                && point[0] <= r + 3. / slot.width
                && point[1] >= t - 3. / slot.height
                && point[1] <= b + 3. / slot.height
        };
        let hit = |g: &Graphic| {
            g.text_layout
                .as_ref()
                .is_none_or(|layout| inside(layout.bounds))
                && ink_bounds(g).is_some_and(inside)
        };
        self.annotations
            .text_boxes_on_page(page)
            .rev()
            .find(|(_, g)| hit(g))
            .map(|(id, g)| (id, g.clone()))
            .or_else(|| {
                self.cache
                    .get(&page)?
                    .text_boxes
                    .iter()
                    .rev()
                    .find_map(|g| {
                        let id = TextBoxId::Embedded {
                            page,
                            index: g.source_index?,
                        };
                        (self.annotations.text_box(id).is_none() && hit(g)).then(|| (id, g.clone()))
                    })
            })
    }

    pub(super) fn text_box_down(
        &mut self,
        e: &MouseDownEvent,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if !self.commit_text_box(cx) {
            cx.stop_propagation();
            return true;
        }
        let mode = self.markup.mode;
        if !self.can_annotate
            || self.saving_annotations()
            || self.notes.placing
            || mode.is_some_and(|k| k != Kind::Text)
        {
            return false;
        }
        let Some(p) = self.text_point(e.position, false) else {
            return false;
        };
        if !self.cache.contains_key(&p.page) {
            return false;
        }
        let pt = [p.x as f32, p.y as f32];
        let existing = self.hit_text_box(p.page, pt);
        if existing.is_none() && mode != Some(Kind::Text) {
            return false;
        }
        if !self.prepare_tool_panel(cx) {
            cx.stop_propagation();
            return true;
        }
        let (pw, ph) = self.sizes[p.page];
        let (id, original) = existing.map_or((None, None), |(id, g)| (Some(id), Some(g)));
        let initial = original
            .as_ref()
            .and_then(|g| existing_layout(g, pw as f32, ph as f32))
            .unwrap_or_else(|| layout_at(pt, pw as f32, ph as f32));
        let caption = original
            .as_ref()
            .and_then(|g| g.caption.clone())
            .unwrap_or_default();
        let color = original
            .as_ref()
            .map_or_else(|| self.ink_color(), |g| g.color);
        self.dismiss_doc_tools();
        self.selection = Default::default();
        let click = id.map(|_| e.position);
        let input = cx.new(|cx| FindInput::page_text(caption, click, cx));
        let changes = cx.subscribe(&input, |r, input, _: &QueryChanged, cx| {
            if let Some(e) = &mut r.markup.text_editor
                && e.input == input
            {
                e.dirty = e.initial != e.layout || input.read(cx).value() != e.caption();
                r.notify_annotation_change(cx);
            }
        });
        w.focus(&input.focus_handle(cx));
        self.markup.text_editor = Some(PageTextEditor {
            id,
            original,
            input,
            page: p.page,
            initial: initial.clone(),
            layout: initial,
            color,
            dirty: false,
            drag: None,
            _changes: changes,
            shaper: w.text_system().clone(),
        });
        cx.stop_propagation();
        cx.notify();
        true
    }

    pub(super) fn drag_text_box(&mut self, pos: Point<Pixels>, cx: &mut Context<Self>) -> bool {
        let Some(editor) = &self.markup.text_editor else {
            return false;
        };
        let Some((start, original)) = editor.drag.as_ref() else {
            return false;
        };
        let Some(pt) = self.clamped_page_point(editor.page, pos) else {
            return true;
        };
        let layout = translated(original.clone(), pt[0] - start[0], pt[1] - start[1]);
        let e = self.markup.text_editor.as_mut().unwrap();
        e.layout = layout;
        e.dirty = e.layout != e.initial || e.input.read(cx).value() != e.caption();
        cx.notify();
        true
    }
    pub(super) fn end_text_box_drag(&mut self, cx: &mut Context<Self>) {
        if let Some(e) = &mut self.markup.text_editor
            && e.drag.take().is_some()
        {
            self.notify_annotation_change(cx);
        }
    }
    pub(super) fn page_text_editor(
        &self,
        page: usize,
        c: Colors,
        cx: &Context<Self>,
    ) -> Option<Stateful<Div>> {
        let e = self
            .markup
            .text_editor
            .as_ref()
            .filter(|e| e.page == page)?;
        let [l, t, r, b] = e.layout.bounds;
        let slot = self.layout.sheets[page];
        let scale = slot.width / self.sizes[page].0 as f32;
        let font_px = e.layout.font_size * scale;
        let toolbar_h = 28_f32.min(slot.height);
        let gap = 4.;
        let page_width = self.sizes[page].0 as f32;
        let content_width = (r - l) * page_width;
        let width = (content_width * scale + 2.).min(slot.width);
        let left = (l * slot.width).min(slot.width - width);
        let value = e.input.read(cx).value();
        let line_h = font_px * lettering::LINE_SPACING;
        let height = if value.is_empty() {
            line_h
        } else {
            lettering::layout(
                value,
                &e.layout.family,
                e.layout.font_size,
                content_width,
                &e.shaper,
            )
            .map_or(line_h * 8., |lines| {
                lettering::height(&lines, e.layout.font_size) * scale
            })
        };
        let text_height = ((b - t) * slot.height)
            .max(height)
            .clamp(line_h, line_h * 8.)
            + 2.;
        let text_height = text_height.min((slot.height - toolbar_h - gap).max(1.));
        let text_top = (t * slot.height).min((slot.height - text_height).max(0.));
        // Add breathing room outside the PDF text bounds so the caret and line breaks
        // stay at the same page coordinates when editing ends.
        let inset_l = left.min(6.);
        let inset_r = (slot.width - left - width).clamp(0., 6.);
        let inset_t = text_top.min(4.);
        let inset_b = (slot.height - text_top - text_height).clamp(0., 4.);
        let body_left = left - inset_l;
        let body_top = text_top - inset_t;
        let body_width = width + inset_l + inset_r;
        let body_height = text_height + inset_t + inset_b;
        let toolbar_w = 84_f32.min(slot.width);
        let toolbar_left = body_left.min(slot.width - toolbar_w);
        let toolbar_top = if body_top >= toolbar_h + gap {
            body_top - toolbar_h - gap
        } else {
            (body_top + body_height + gap).min(slot.height - toolbar_h)
        };
        let top = body_top.min(toolbar_top);
        let handle = div()
            .id("move-inline-text-box")
            .w(px(toolbar_w * 0.27))
            .h_full()
            .rounded(px(3.))
            .hover(|d| d.bg(c.muted.opacity(0.10)))
            .flex()
            .items_center()
            .justify_center()
            .cursor(if e.drag.is_some() {
                CursorStyle::ClosedHand
            } else {
                CursorStyle::OpenHand
            })
            .tooltip(move |_, cx| {
                cx.new(|_| tabs::HeaderTip(tr("拖动移动文本框").into(), c))
                    .into()
            })
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |s, event: &MouseDownEvent, w, cx| {
                    if let Some(p) = s.clamped_page_point(page, event.position)
                        && let Some(ed) = &mut s.markup.text_editor
                    {
                        ed.drag = Some((p, ed.layout.clone()));
                        w.focus(&ed.input.focus_handle(cx));
                        cx.stop_propagation();
                        cx.notify();
                    }
                }),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .children((0..3).map(|_| {
                        div()
                            .flex()
                            .gap(px(2.))
                            .children((0..2).map(|_| div().size(px(2.)).rounded_full().bg(c.muted)))
                    })),
            );
        let bar = div()
            .absolute()
            .left_0()
            .top(px(toolbar_top - top))
            .w(px(toolbar_w))
            .h(px(toolbar_h))
            .flex()
            .items_center()
            .justify_between()
            .px(px(2.))
            .bg(c.paper)
            .rounded(px(6.))
            .shadow_sm()
            .border_1()
            .border_color(c.line)
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(handle)
            .child(
                self.header_button(
                    ("inline-font", "\u{e8d2}", tr("字体和字号")),
                    None,
                    false,
                    c,
                    Self::choose_text_font,
                    cx,
                )
                .h(px(22.))
                .w(px(toolbar_w * 0.30)),
            )
            .child(
                self.header_button(
                    (
                        "commit-inline-text",
                        "\u{e73e}",
                        tr("保存文本框（Ctrl+Enter）"),
                    ),
                    None,
                    false,
                    c,
                    |s, w, cx| {
                        if s.commit_text_box(cx) {
                            w.focus(&s.focus);
                        }
                    },
                    cx,
                )
                .bg(c.selection_background(0.12))
                .text_color(c.accent)
                .h(px(22.))
                .w(px(toolbar_w * 0.30)),
            );
        let [red, green, blue] = e.color;
        let ink = rgb((u32::from(red) << 16) | (u32::from(green) << 8) | u32::from(blue));
        let body = div()
            .absolute()
            .left(px(body_left - toolbar_left))
            .top(px(body_top - top))
            .w(px(body_width))
            .h(px(body_height))
            .pl(px(inset_l))
            .pr(px(inset_r))
            .pt(px(inset_t))
            .pb(px(inset_b))
            .rounded(px(4.))
            .overflow_hidden()
            .border_1()
            .border_color(c.accent.opacity(0.6))
            .bg(white())
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .font_family(e.layout.family.clone())
            .text_size(px(font_px))
            .text_color(if value.is_empty() { rgb(0x626b77) } else { ink })
            .child(e.input.clone());
        let identity = e.input.entity_id();
        let finish =
            move |s: &mut Self, _: &MouseDownEvent, w: &mut Window, cx: &mut Context<Self>| {
                if let Some(ed) = &s.markup.text_editor
                    && ed.input.entity_id() == identity
                    && ed.drag.is_none()
                {
                    let was_focused = ed.input.focus_handle(cx).is_focused(w);
                    if s.commit_text_box(cx) {
                        if was_focused {
                            w.focus(&s.focus);
                        }
                    } else if let Some(focus) = s.text_box_focus(cx) {
                        w.focus(&focus);
                        cx.stop_propagation();
                    }
                }
            };
        Some(
            div()
                .id(("inline-text-editor", page))
                .absolute()
                .left(px(toolbar_left))
                .top(px(top))
                .w(px(toolbar_w.max(body_left - toolbar_left + body_width)))
                .h(px(
                    (body_top + body_height).max(toolbar_top + toolbar_h) - top
                ))
                .on_mouse_down(MouseButton::Left, cx.listener(finish))
                .on_mouse_down_out(cx.listener(finish))
                .child(body)
                .child(bar),
        )
    }
}
impl Reader {
    pub(super) fn choose_text_font(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let Some(e) = self.markup.text_editor.as_ref() else {
            return;
        };
        let identity = e.input.entity_id();
        let dialog = crate::typography::pick(
            w,
            cx,
            &self.prefs,
            e.layout.family.clone(),
            e.layout.font_size,
            (4, 144),
        );
        cx.spawn_in(w, async move |this, cx| {
            let choice = dialog.await;
            let _ = this.update_in(cx, |r, w, cx| {
                let Some(e) = r
                    .markup
                    .text_editor
                    .as_mut()
                    .filter(|e| e.input.entity_id() == identity)
                else {
                    return;
                };
                w.focus(&e.input.focus_handle(cx));
                match choice {
                    Ok(Some((family, size))) => {
                        e.layout.family = family;
                        e.layout.font_size = size;
                        e.dirty = e.initial != e.layout || e.input.read(cx).value() != e.caption();
                        r.notify_annotation_change(cx);
                    }
                    Err(err) => {
                        r.message = err;
                        cx.notify();
                    }
                    Ok(None) => {}
                }
            });
        })
        .detach();
    }
}
