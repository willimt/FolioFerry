use super::*;
use crate::pdf::{
    SearchRect,
    links::{LinkLocation, LinkTarget},
};

const MARGIN: f32 = 12.;
const TOOLBAR_ROW: f32 = 30.;

#[derive(Clone, Copy)]
pub(super) enum ReferenceTarget {
    Link(LinkTarget),
    SearchHit { generation: u64, index: usize },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct ReferenceSnapshot {
    page: usize,
    zoom: Zoom,
    offset: Point<Pixels>,
    destination: Option<LinkLocation>,
}

pub(super) struct ReferencePage {
    pub(super) page: usize,
    zoom: Zoom,
    scroll: ScrollHandle,
    pub(super) tiles: tiles::TileCache,
    destination: Option<LinkLocation>,
    hit_rects: Vec<SearchRect>,
}

/// Use the same geometry to place the sheet and request its visible native-resolution tiles.
struct Geometry {
    viewport: Size<f32>,
    extent: Size<f32>,
    sheet: Size<f32>,
    left: f32,
    view: Viewport,
    compact: bool,
}

impl Geometry {
    fn new(pane_width: f32, height: f32, scale: f32, zoom: Zoom, page: (f64, f64)) -> Self {
        let width = (pane_width - 1.).max(1.); // divider
        let compact = width < 396.;
        let toolbar_height = if compact {
            2. * TOOLBAR_ROW
        } else {
            TOOLBAR_ROW
        };
        let view = Viewport {
            zoom,
            available_width: (width - 2. * MARGIN).max(1.),
            scale,
        };
        let (w, h) = view.display_size(page);
        let viewport = size(width, (height - toolbar_height - 1.).max(1.));
        Self {
            viewport,
            extent: size(
                (w + 2. * MARGIN).max(width),
                (h + 2. * MARGIN).max(viewport.height),
            ),
            sheet: size(w, h),
            left: ((width - w) / 2.).max(MARGIN),
            view,
            compact,
        }
    }

    fn clamp_offset(&self, offset: Point<Pixels>) -> Point<Pixels> {
        point(
            px(f32::from(offset.x).clamp(self.viewport.width - self.extent.width, 0.)),
            px(f32::from(offset.y).clamp(self.viewport.height - self.extent.height, 0.)),
        )
    }

    fn destination_offset(&self, location: LinkLocation) -> Point<Pixels> {
        // Leave context above and to the left of the referenced text.
        let x = location.x.map_or(0., |x| {
            self.left + x * self.sheet.width - self.viewport.width * 0.20
        });
        let y = location.y.map_or(0., |y| {
            MARGIN + y * self.sheet.height - self.viewport.height * 0.18
        });
        self.clamp_offset(point(px(-x), px(-y)))
    }
}

impl Reader {
    pub(super) fn reference_snapshot(&self) -> Option<ReferenceSnapshot> {
        self.reference.as_ref().map(|r| ReferenceSnapshot {
            page: r.page,
            zoom: r.zoom,
            offset: r.scroll.offset(),
            destination: r.destination,
        })
    }

    pub(super) fn restore_reference(&mut self, snapshot: Option<ReferenceSnapshot>) {
        self.reference = snapshot.filter(|_| self.count > 0).map(|snapshot| {
            let scroll = ScrollHandle::new();
            scroll.set_offset(snapshot.offset);
            ReferencePage {
                page: snapshot.page.min(self.count - 1),
                zoom: snapshot.zoom,
                scroll,
                tiles: Default::default(),
                destination: snapshot.destination,
                hit_rects: Vec::new(),
            }
        });
    }

    pub(super) fn open_reference_target(
        &mut self,
        target: ReferenceTarget,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.count == 0 || self.opening || !self.prepare_tool_panel(cx) {
            return;
        }
        self.dismiss_doc_tools();
        w.focus(&self.focus);
        match target {
            ReferenceTarget::Link(target) => {
                self.follow_link(target, links::LinkPane::Reference, w, cx)
            }
            ReferenceTarget::SearchHit { generation, index } => {
                if self.search.generation != generation {
                    return;
                }
                let Some((page, hit)) = self.search.hits.get(index) else {
                    return;
                };
                let Some(rect) = hit.rects.first() else {
                    return;
                };
                let location = LinkLocation {
                    page: *page,
                    x: Some(rect.left),
                    y: Some(rect.top),
                };
                self.show_reference_location(location, hit.rects.clone(), w, cx);
            }
        }
    }

    pub(super) fn show_reference_location(
        &mut self,
        location: LinkLocation,
        hit_rects: Vec<SearchRect>,
        w: &Window,
        cx: &mut Context<Self>,
    ) {
        if location.page >= self.count {
            return;
        }
        if w.viewport_size().width < px(820.) {
            self.pages_open = false;
            self.search.results_open = false;
        }
        if self.reference.is_none() {
            self.wheel_anchor = None;
            self.pending_position = self.current_position();
            self.navigation_target = self.pending_position.map(|p| p.page);
            self.restore_reference(Some(ReferenceSnapshot {
                page: location.page,
                zoom: Zoom::FitWidth {
                    previous_percent: 100,
                },
                offset: Point::default(),
                destination: None,
            }));
        }
        let reference = self.reference.as_mut().unwrap();
        reference.page = location.page;
        reference.destination = Some(location);
        reference.hit_rects = hit_rects;
        cx.notify();
    }

    pub(super) fn reference_target_button(
        &self,
        id: (&'static str, usize),
        target: ReferenceTarget,
        c: Colors,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        div()
            .id(id)
            .size(px(24.))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .tab_index(0)
            .rounded_sm()
            .cursor_pointer()
            .hover(move |d| d.bg(c.selection_background(0.15)))
            .focus(move |d| d.bg(c.selection_background(0.15)))
            .tooltip(move |_, cx| {
                cx.new(|_| tabs::HeaderTip(tr("在参考页打开").into(), c))
                    .into()
            })
            .child(header::symbol("\u{e718}", 12., c.muted))
            .on_click(cx.listener(move |r, _, w, cx| {
                cx.stop_propagation();
                r.open_reference_target(target, w, cx);
            }))
    }

    pub(super) fn toggle_reference(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.count == 0 || self.opening || !self.prepare_tool_panel(cx) {
            return;
        }
        self.dismiss_doc_tools();
        self.palette.open = false;
        self.wheel_anchor = None;
        self.pending_position = self.current_position();
        self.navigation_target = Some(self.page);
        if let Some(mut reference) = self.reference.take() {
            reference.tiles.clear(Some(w), cx);
        } else {
            self.restore_reference(Some(ReferenceSnapshot {
                page: self.page,
                zoom: Zoom::FitWidth {
                    previous_percent: 100,
                },
                offset: Point::default(),
                destination: None,
            }));
        }
        w.focus(&self.focus);
        cx.notify();
    }

    pub(super) fn reference_width(&self, window: &Window) -> f32 {
        if self.reference.is_some() {
            (self.document_area_width(window) / 2.).floor()
        } else {
            0.
        }
    }

    fn reference_geometry(&self, reference: &ReferencePage, window: &Window) -> Geometry {
        Geometry::new(
            self.reference_width(window),
            self.viewport_height,
            window.scale_factor(),
            reference.zoom,
            self.sizes[reference.page],
        )
    }

    pub(super) fn prepare_reference(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(reference) = &self.reference else {
            return;
        };
        let g = self.reference_geometry(reference, window);
        // While the pane still shows the requested destination, keep that text
        // visible across sidebars, window resizes and late page measurements.
        let offset = if let Some(location) = reference.destination {
            g.destination_offset(location)
        } else {
            g.clamp_offset(reference.scroll.offset())
        };
        reference.scroll.set_offset(offset);
        let mut visible = Vec::new();
        tiles::visible_tiles(
            reference.page,
            g.view.device_size(self.sizes[reference.page]),
            g.sheet,
            point(g.left + f32::from(offset.x), MARGIN + f32::from(offset.y)),
            g.viewport,
            &mut visible,
        );
        self.request_visible_tiles(tiles::Pane::Reference, visible, window, cx);
    }

    fn step_reference(&mut self, step: isize, cx: &mut Context<Self>) {
        let Some(r) = &mut self.reference else { return };
        let page = r.page.saturating_add_signed(step).min(self.count - 1);
        if page != r.page {
            r.page = page;
            r.destination = None;
            r.hit_rects.clear();
            r.scroll.set_offset(Point::default());
            cx.notify();
        }
    }

    fn zoom_reference(&mut self, delta: i16, window: &Window, cx: &mut Context<Self>) {
        let Some(r) = &self.reference else { return };
        let before = self.reference_geometry(r, window);
        let page = self.sizes[r.page];
        let zoom = if delta == 0 {
            r.zoom.toggle_fit_width()
        } else {
            let Some(zoom) = viewport::step_zoom(before.view.percent(page), delta) else {
                return;
            };
            zoom
        };
        if zoom == r.zoom {
            return;
        }
        let old = r.scroll.offset();
        let next_view = Viewport {
            zoom,
            ..before.view
        };
        let (w, h) = next_view.display_size(page);
        // Preserve the reading line and the horizontal center of the pane.
        let x = (before.viewport.width * 0.5 - before.left - f32::from(old.x)) / before.sheet.width;
        let y = ((-f32::from(old.y) - MARGIN) / before.sheet.height).max(0.);
        let left = ((before.viewport.width - w) / 2.).max(MARGIN);
        let r = self.reference.as_mut().unwrap();
        r.destination = None;
        r.zoom = zoom;
        r.scroll.set_offset(point(
            px(before.viewport.width * 0.5 - left - x * w),
            if y > 0. { px(-MARGIN - y * h) } else { px(0.) },
        ));
        cx.notify();
    }

    pub(super) fn reference_panel(
        &self,
        reference: &ReferencePage,
        c: Colors,
        window: &Window,
        cx: &Context<Self>,
    ) -> Div {
        let g = self.reference_geometry(reference, window);
        let nav_button = |id, glyph, tip, step, enabled: bool| {
            self.header_button(
                (id, glyph, tip),
                None,
                false,
                c,
                move |r, _, cx| r.step_reference(step, cx),
                cx,
            )
            .w(px(24.))
            .when(!enabled, |d| d.opacity(0.35).cursor_default())
        };
        let nav = div()
            .flex()
            .items_center()
            .child(nav_button(
                "reference-prev",
                "\u{e76b}",
                tr("上一页"),
                -1,
                reference.page > 0,
            ))
            .child(
                div()
                    .text_size(rems(12. / 16.))
                    .whitespace_nowrap()
                    .child(format!("{} / {}", reference.page + 1, self.count)),
            )
            .child(nav_button(
                "reference-next",
                "\u{e76c}",
                tr("下一页"),
                1,
                reference.page + 1 < self.count,
            ));
        let zoom_button = |id, glyph, tip, delta| {
            self.header_button(
                (id, glyph, tip),
                None,
                delta == 0 && reference.zoom.is_fit_width(),
                c,
                move |r, w, cx| r.zoom_reference(delta, w, cx),
                cx,
            )
            .w(px(25.))
        };
        let zoom = div()
            .flex()
            .items_center()
            .child(zoom_button(
                "reference-zoom-out",
                "\u{e738}",
                tr("缩小"),
                -25,
            ))
            .child(
                div()
                    .text_size(rems(12. / 16.))
                    .child(format!("{}%", g.view.percent(self.sizes[reference.page]))),
            )
            .child(zoom_button("reference-zoom-in", "\u{e710}", tr("放大"), 25))
            .child(zoom_button("reference-fit", "\u{e9a9}", tr("适合宽度"), 0));
        let close = self
            .header_button(
                ("reference-close", "\u{e711}", tr("关闭参考页")),
                None,
                false,
                c,
                Self::toggle_reference,
                cx,
            )
            .w(px(24.));
        let row = || {
            div()
                .h(px(TOOLBAR_ROW))
                .w_full()
                .px(px(3.))
                .flex_none()
                .flex()
                .items_center()
                .justify_between()
        };
        let title = div()
            .text_size(rems(12. / 16.))
            .text_color(c.muted)
            .truncate()
            .child(tr("参考页"));
        let header = div()
            .flex_none()
            .bg(c.panel)
            .border_b_1()
            .border_color(c.line);
        let header = if g.compact {
            header
                .child(row().child(title).child(nav).child(close))
                .child(row().justify_end().child(zoom))
        } else {
            header.child(row().child(title).child(nav).child(zoom).child(close))
        };
        let sheet = div()
            .absolute()
            .left(px(g.left))
            .top(px(MARGIN))
            .w(px(g.sheet.width))
            .h(px(g.sheet.height))
            .bg(rgb(0xffffff))
            .shadow_sm()
            .when_some(reference.tiles.empty_label(), |d, label| {
                d.child(div().px_2().py_1().text_color(rgb(0x777777)).child(label))
            })
            .when_some(reference.tiles.layer(reference.page), |d, layer| {
                d.child(layer)
            })
            .when(!reference.hit_rects.is_empty(), |d| {
                let reader = cx.entity();
                d.child(
                    canvas(
                        |_, _, _| (),
                        move |bounds, (), window, cx| {
                            if let Some(reference) = &reader.read(cx).reference {
                                for rect in &reference.hit_rects {
                                    search::paint_hit(bounds, *rect, true, window);
                                }
                            }
                        },
                    )
                    .absolute()
                    .inset_0()
                    .size_full(),
                )
            });
        let scroll = div()
            .id("reference-scroll")
            .flex_1()
            .min_h_0()
            .overflow_scroll()
            .track_scroll(&reference.scroll)
            .on_scroll_wheel(cx.listener(|r, _, _, _| {
                if let Some(reference) = &mut r.reference {
                    reference.destination = None;
                }
            }))
            .child(
                div()
                    .relative()
                    .flex_none()
                    .w(px(g.extent.width))
                    .h(px(g.extent.height))
                    .child(sheet),
            );
        div()
            .w(px(self.reference_width(window)))
            .min_h_0()
            .flex_none()
            .flex()
            .flex_col()
            .overflow_hidden()
            .border_l_1()
            .border_color(c.line)
            .bg(c.canvas)
            .child(header)
            .child(scroll)
    }
}

#[cfg(test)]
mod tests {
    use super::{Geometry, LinkLocation, MARGIN, Point, Zoom, point, px};

    #[test]
    fn reference_destinations_use_the_target_sheet_and_keep_the_match_visible() {
        let target = LinkLocation {
            page: 3,
            x: Some(0.45),
            y: Some(0.65),
        };
        for width in [320., 720.] {
            let g = Geometry::new(width, 620., 2., Zoom::Percent(200), (600., 1300.));
            let offset = g.destination_offset(target);
            let x = g.left + 0.45 * g.sheet.width + f32::from(offset.x);
            let y = MARGIN + 0.65 * g.sheet.height + f32::from(offset.y);
            assert!((x - g.viewport.width * 0.20).abs() < 0.01);
            assert!((y - g.viewport.height * 0.18).abs() < 0.01);
            assert_eq!(
                g.destination_offset(LinkLocation {
                    page: 3,
                    x: None,
                    y: None
                }),
                Point::default()
            );
        }
    }

    #[test]
    fn reference_page_fits_inside_its_own_divider_and_margins() {
        let fit = Zoom::FitWidth {
            previous_percent: 100,
        };
        for width in [160., 320., 397., 720.] {
            let g = Geometry::new(width, 600., 1.5, fit, (612., 792.));
            assert_eq!(g.sheet.width + 2. * MARGIN + 1., width);
            assert_eq!(g.left, MARGIN);
            assert_eq!(g.extent.width, g.viewport.width);
            assert_eq!(g.clamp_offset(point(px(-300.), px(0.))).x, px(0.));
        }
    }

    #[test]
    fn zoomed_reference_clamps_restored_scroll_to_the_new_page_edges() {
        let g = Geometry::new(320., 600., 1.25, Zoom::Percent(400), (612., 792.));
        let offset = g.clamp_offset(point(px(-80_000.), px(-80_000.)));
        assert_eq!(f32::from(offset.x) + g.extent.width, g.viewport.width);
        assert_eq!(f32::from(offset.y) + g.extent.height, g.viewport.height);
        assert_eq!(g.clamp_offset(point(px(20.), px(30.))), Point::default());
    }
}
