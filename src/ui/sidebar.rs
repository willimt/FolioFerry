use super::{Colors, Reader, search::RESULTS_WIDTH};
use gpui::{prelude::*, *};

pub(super) struct Resize {
    initial_width: f32,
    pointer_offset: f32,
    width: f32,
}

fn bounded_width(desired: f32, window_width: f32) -> f32 {
    // Keep part of the document accessible even when the sidebar floats over it.
    let document_space = if window_width < 820. { 72. } else { 320. };
    let maximum = (window_width - document_space).max(1.);
    desired.clamp(216_f32.min(maximum), maximum)
}

impl Reader {
    pub(super) fn sidebar_width(&self, window: &Window) -> f32 {
        let desired = self
            .sidebar_drag
            .as_ref()
            .map(|drag| drag.width)
            .or(self
                .workspace_sidebar_width
                .get()
                .or(self.prefs.sidebar_width)
                .map(f32::from))
            .unwrap_or(if self.search.results_open {
                RESULTS_WIDTH
            } else {
                224.
            });
        bounded_width(desired, f32::from(window.viewport_size().width))
    }

    pub(super) fn sidebar_divider(
        &self,
        c: Colors,
        width: f32,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        div()
            .id("sidebar-divider")
            .absolute()
            .top_0()
            .bottom_0()
            .left(px(width - 4.))
            .w(px(8.))
            .occlude()
            .cursor(CursorStyle::ResizeLeftRight)
            .group("sidebar-divider")
            .flex()
            .justify_center()
            .child(
                div()
                    .w(px(2.))
                    .h_full()
                    .when(self.sidebar_drag.is_some(), |d| d.bg(c.accent))
                    .group_hover("sidebar-divider", |d| d.bg(c.accent)),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |r, e: &MouseDownEvent, w, cx| {
                    r.cancel_page_interaction();
                    r.sidebar_drag = Some(Resize {
                        initial_width: width,
                        pointer_offset: f32::from(e.position.x) - width,
                        width,
                    });
                    w.prevent_default();
                    cx.stop_propagation();
                    cx.notify();
                }),
            )
    }

    pub(super) fn resize_sidebar(
        &mut self,
        pointer_x: Pixels,
        window: &Window,
        finished: bool,
        cx: &mut Context<Self>,
    ) {
        let Some(drag) = self.sidebar_drag.as_mut() else {
            return;
        };
        let width = bounded_width(
            f32::from(pointer_x) - drag.pointer_offset,
            f32::from(window.viewport_size().width),
        )
        .round();
        if finished {
            let changed = width != drag.initial_width.round();
            self.sidebar_drag = None;
            if changed {
                self.workspace_sidebar_width.set(Some(width as u16));
                self.set_preference(cx, |p| p.sidebar_width = Some(width as u16));
            }
            cx.notify();
        } else if drag.width != width {
            drag.width = width;
            cx.notify();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::bounded_width;

    #[test]
    fn wide_sidebar_leaves_room_for_document_and_overlay_can_be_dismissed() {
        assert_eq!(bounded_width(411., 1080.), 411.);
        assert_eq!(bounded_width(10., 1080.), 216.);
        assert_eq!(bounded_width(800., 820.), 500.);
        assert_eq!(bounded_width(800., 550.), 478.);
        assert_eq!(bounded_width(800., 1280.), 800.);
    }
}
