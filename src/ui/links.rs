use super::*;
use crate::i18n::tr;
use crate::pdf::links::{LinkLocation, LinkTarget};

#[derive(Clone, Copy, PartialEq)]
pub(super) struct LinkOrigin {
    position: ReadingPosition,
    chapter: Option<usize>,
}

pub(super) enum LinkPane {
    Document { chapter: Option<usize> },
    Reference,
}

pub(super) fn page_point(bounds: Bounds<Pixels>, point: Point<Pixels>) -> Option<(f32, f32)> {
    if !bounds.contains(&point) || bounds.size.width <= px(0.) || bounds.size.height <= px(0.) {
        return None;
    }
    Some((
        f32::from(point.x - bounds.left()) / f32::from(bounds.size.width),
        f32::from(point.y - bounds.top()) / f32::from(bounds.size.height),
    ))
}

pub(super) fn hit(links: &[PageLink], x: f32, y: f32) -> Option<&PageLink> {
    links.iter().rev().find(|link| link.contains(x, y))
}

pub(super) fn cursor_layer(links: Rc<[PageLink]>) -> impl IntoElement {
    canvas(
        |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
        move |bounds, hitbox, window, _| {
            let on_link = move |point| {
                page_point(bounds, point).is_some_and(|(x, y)| hit(&links, x, y).is_some())
            };
            let pointer = on_link(window.mouse_position());
            if pointer {
                window.set_cursor_style(CursorStyle::PointingHand, &hitbox);
            }
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, _| {
                if phase == DispatchPhase::Bubble
                    && hitbox.is_hovered(window)
                    && pointer != on_link(event.position)
                {
                    window.refresh();
                }
            });
        },
    )
    .absolute()
    .inset_0()
    .size_full()
}

impl Reader {
    fn link_origin(&self) -> Option<LinkOrigin> {
        Some(LinkOrigin {
            position: self.current_position()?,
            chapter: self.outline.clicked,
        })
    }

    pub(super) fn follow_link(
        &mut self,
        target: LinkTarget,
        pane: LinkPane,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(origin) = self.link_origin() else {
            return;
        };
        self.cancel_page_interaction();
        window.focus(&self.focus);
        let id = self.document_id;
        let generation = self.interaction_generation;
        let answer = self.worker.resolve_link(id, target);
        self.page_interaction_task = Some(cx.spawn_in(window, async move |this, cx| {
            let answer = answer
                .await
                .unwrap_or_else(|_| Err(tr("PDF 工作线程已停止。").into()));
            let _ = this.update_in(cx, |r, w, cx| {
                if r.document_id != id || r.interaction_generation != generation || r.opening {
                    return;
                }
                r.page_interaction_task = None;
                match (answer, pane) {
                    (Ok(location), LinkPane::Reference) => {
                        r.show_reference_location(location, Vec::new(), w, cx);
                    }
                    (Ok(location), LinkPane::Document { chapter }) => {
                        if let Some(position) = r.link_position(location) {
                            let destination = LinkOrigin { position, chapter };
                            if origin != destination {
                                r.link_forward.clear();
                                if r.link_history.back() != Some(&origin) {
                                    if r.link_history.len() == 64 {
                                        r.link_history.pop_front();
                                    }
                                    r.link_history.push_back(origin);
                                }
                            }
                            r.set_link_position(destination);
                        }
                    }
                    (Err(error), _) => r.message = error,
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    fn link_position(&self, location: LinkLocation) -> Option<ReadingPosition> {
        let mut position = self.current_position()?;
        let sheet = self.layout.sheets.get(location.page)?;
        let y = self.layout.offset(location.page, 0.)
            + location.y.unwrap_or(0.).clamp(0., 1.) * sheet.height;
        let anchor = if self.view_mode == viewport::ViewMode::Single {
            (
                location.page,
                location.y.unwrap_or(0.).clamp(0., 1.) * sheet.height / (sheet.height + 16.),
            )
        } else {
            self.layout
                .anchor(y.min((self.layout.height - self.viewport_height).max(0.)))
        };
        position.set_anchor(location.page, anchor);
        if let Some(x) = location.x.or_else(|| {
            matches!(
                self.view_mode,
                viewport::ViewMode::Facing | viewport::ViewMode::Cover
            )
            .then_some(0.)
        }) {
            position.x = self.layout.destination_x(
                *sheet,
                self.viewport_width,
                sheet.left + x * sheet.width,
            );
        }
        Some(position)
    }

    fn set_link_position(&mut self, destination: LinkOrigin) {
        let LinkOrigin { position, chapter } = destination;
        self.zoom = position.zoom_mode(self.prefs.default_zoom);
        self.view_mode = position.view_mode.unwrap_or(self.view_mode);
        self.fit_page = position.fit_page;
        self.pending_position = Some(position);
        self.page = position.page;
        self.outline.clicked = chapter;
        self.navigation_target = Some(position.page);
        self.pages_scroll
            .scroll_to_item(position.page, ScrollStrategy::Center);
    }

    pub(super) fn step_link_history(
        &mut self,
        forward: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.opening {
            return;
        }
        let Some(current) = self.link_origin() else {
            return;
        };
        let target = if forward {
            self.link_forward.pop()
        } else {
            self.link_history.pop_back()
        };
        let Some(target) = target else { return };
        if forward {
            self.link_history.push_back(current);
        } else {
            self.link_forward.push(current);
        }
        self.cancel_page_interaction();
        window.focus(&self.focus);
        self.set_link_position(target);
        cx.notify();
    }
}
