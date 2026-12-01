use crate::reader::{Viewport, Zoom};
use gpui::{Point, Size, point};
use std::ops::Range;

const EDGE: f32 = 22.;
const GAP: f32 = 16.;

// Scroll faster as the drag approaches or passes the viewport edge.
pub(super) fn selection_scroll_step(cursor: Point<f32>, viewport: Size<f32>) -> Point<f32> {
    fn axis(position: f32, extent: f32) -> f32 {
        let band = 32_f32.min(extent / 2.);
        if band <= 0. {
            return 0.;
        }
        let start = (1. - position / band).clamp(0., 1.);
        let end = (1. - (extent - position) / band).clamp(0., 1.);
        22. * (end * end - start * start)
    }
    point(
        axis(cursor.x, viewport.width),
        axis(cursor.y, viewport.height),
    )
}

// Carry sub-percentage input between high-resolution wheel events.
pub(super) fn wheel_percent(base: u16, delta: f32, remainder: &mut f32) -> u16 {
    if (base >= Zoom::MAX_PERCENT && delta > 0.) || (base <= Zoom::MIN_PERCENT && delta < 0.) {
        *remainder = 0.;
        return base;
    }
    let target = (f32::from(base) + *remainder + delta)
        .clamp(f32::from(Zoom::MIN_PERCENT), f32::from(Zoom::MAX_PERCENT));
    let percent = target.round();
    *remainder = target - percent;
    percent as u16
}

pub(super) use crate::preferences::ViewMode;

pub(super) fn step_zoom(base: u16, step: i16) -> Option<Zoom> {
    let mut remainder = 0.;
    let percent = wheel_percent(base, f32::from(step), &mut remainder);
    (percent != base).then_some(Zoom::Percent(percent))
}

/// Page Up/Down moves to the first page of the neighboring spread.
pub(super) fn adjacent_spread(
    mode: ViewMode,
    page: usize,
    count: usize,
    forward: bool,
) -> Option<usize> {
    if page >= count {
        return None;
    }
    let (first, pages) = match mode {
        ViewMode::Facing => (page - page % 2, 2),
        ViewMode::Cover if page > 0 => (page - (page - 1) % 2, 2),
        _ => (page, 1),
    };
    if forward {
        first.checked_add(pages).filter(|&next| next < count)
    } else {
        (first > 0).then(|| first.saturating_sub(pages))
    }
}

#[derive(Clone, Copy)]
pub(super) struct Sheet {
    pub row_width: f32,
    pub row_height: f32,
    pub left: f32,
    pub top: f32,
    pub width: f32,
    pub height: f32,
}

impl Sheet {
    fn new(size: (f64, f64), mut view: Viewport, fit_height: Option<f32>, top: f32) -> Self {
        if let Some(height) = fit_height {
            view.available_width = view.available_width.min(height * (size.0 / size.1) as f32);
        }
        let (width, height) = view.display_size(size);
        Self {
            row_width: width,
            row_height: height,
            left: 0.,
            top,
            width,
            height,
        }
    }
    fn max_pan(self, viewport_width: f32) -> f32 {
        (self.row_width + 2. * EDGE - viewport_width).max(0.)
    }

    // Narrow sheets stop panning at their own right edge in a mixed-width document.
    pub fn screen_left(self, viewport_width: f32, pan: f32) -> f32 {
        self.left + ((viewport_width - self.row_width) / 2.).max(EDGE)
            - pan.clamp(0., self.max_pan(viewport_width))
    }

    // The left-hand reading line can land in a different column after reflow.
    pub fn reading_x(self, width: f32, pan: f32) -> f32 {
        ((EDGE - self.screen_left(width, pan)) / self.width).clamp(0., 1.)
    }

    pub fn pan_for_reading_x(self, width: f32, fraction: f32) -> f32 {
        self.screen_left(width, 0.) - EDGE + fraction * self.width
    }
}

pub(super) struct WheelAnchor {
    pub page: usize,
    cursor: Point<f32>,
    page_fraction: Point<f32>,
}

#[derive(Default)]
pub(super) struct Layout {
    pub mode: ViewMode,
    pub single: usize,
    pub sheets: Vec<Sheet>,
    pub height: f32,
    pub width: f32,
}

impl Layout {
    #[cfg(test)]
    pub fn new(sizes: &[(f64, f64)], view: Viewport, viewport_width: f32) -> Self {
        Self::for_mode(sizes, view, viewport_width, ViewMode::Continuous, 0)
    }
    #[cfg(test)]
    pub fn for_mode(
        sizes: &[(f64, f64)],
        view: Viewport,
        viewport_width: f32,
        mode: ViewMode,
        single: usize,
    ) -> Self {
        Self::build(sizes, view, viewport_width, mode, single, None)
    }

    pub(super) fn build(
        sizes: &[(f64, f64)],
        view: Viewport,
        viewport_width: f32,
        mode: ViewMode,
        single: usize,
        fit_height: Option<f32>,
    ) -> Self {
        let mut top = EDGE;
        let mut width = viewport_width;
        let mut sheets: Vec<_> = sizes
            .iter()
            .map(|size| {
                let sheet = Sheet::new(*size, view, fit_height, top);
                top += sheet.height + GAP;
                width = width.max(sheet.width + 2. * EDGE);
                sheet
            })
            .collect();
        if matches!(mode, ViewMode::Facing | ViewMode::Cover) {
            top = EDGE;
            let mut start = 0;
            while start < sheets.len() {
                let n = if mode == ViewMode::Cover && start == 0 {
                    1
                } else {
                    2.min(sheets.len() - start)
                };
                let group = &mut sheets[start..start + n];
                let group_width = group.iter().map(|s| s.width).sum::<f32>() + GAP * (n - 1) as f32;
                let group_height = group.iter().map(|s| s.height).fold(0., f32::max);
                let mut left = 0.;
                for s in group {
                    s.top = top;
                    s.left = left;
                    s.row_width = group_width;
                    s.row_height = group_height;
                    left += s.width + GAP;
                }
                width = width.max(group_width + EDGE * 2.);
                top += group_height + GAP;
                start += n;
            }
        } else if mode == ViewMode::Single && !sheets.is_empty() {
            for s in &mut sheets {
                s.top = EDGE;
            }
            top = EDGE + sheets[single].height + GAP;
            width = viewport_width.max(sheets[single].width + EDGE * 2.);
        }
        Self {
            sheets,
            mode,
            single,
            height: top - GAP + EDGE,
            width,
        }
    }

    pub fn select_single(&mut self, index: usize, viewport_width: f32) {
        let sheet = self.sheets[index];
        self.single = index;
        self.width = viewport_width.max(sheet.width + 2. * EDGE);
        self.height = sheet.height + 2. * EDGE;
    }

    pub fn visible(&self, y: f32, height: f32) -> Range<usize> {
        if self.mode == ViewMode::Single {
            return self.single..self.single + 1;
        }
        let first = self.sheets.partition_point(|p| p.top + p.row_height <= y);
        let end = self.sheets.partition_point(|p| p.top < y + height);
        first..end.max(first)
    }
    pub fn measure_single(
        &mut self,
        index: usize,
        size: (f64, f64),
        view: Viewport,
        fit_height: Option<f32>,
        width: f32,
    ) {
        self.sheets[index] = Sheet::new(size, view, fit_height, EDGE);
        if index == self.single {
            self.select_single(index, width);
        }
    }

    /// A saved pan is relative to the scroll extent after switching to the destination.
    pub fn destination_x(&self, sheet: Sheet, viewport_width: f32, pan: f32) -> f32 {
        let row_extent = sheet.max_pan(viewport_width);
        let scroll_extent = if self.mode == ViewMode::Single {
            row_extent
        } else {
            (self.width - viewport_width).max(0.)
        };
        if scroll_extent > 0. {
            pan.clamp(0., row_extent) / scroll_extent
        } else {
            0.
        }
    }

    /// The anchor must start on paper. A moving endpoint snaps to the nearer
    /// sheet in a gutter and can reach the first/last page from outside it.
    pub fn selection_point(
        &self,
        cursor: Point<f32>,
        pan: Point<f32>,
        width: f32,
        clamp_to_sheet: bool,
    ) -> Option<(usize, f32, f32)> {
        let y = cursor.y + pan.y;
        let index = if self.mode == ViewMode::Single {
            self.single
        } else {
            let last = self.sheets.len().checked_sub(1)?;
            let row = self
                .sheets
                .partition_point(|s| s.top + s.row_height + GAP / 2. < y);
            // Below the last spread, both sheets are still possible drag endpoints.
            let first = if row > last && self.sheets[last].left > 0. {
                last - 1
            } else {
                row.min(last)
            };
            if self.sheets.get(first + 1).is_some_and(|s| {
                s.top == self.sheets[first].top
                    && cursor.x >= s.screen_left(width, pan.x) - GAP / 2.
            }) {
                first + 1
            } else {
                first
            }
        };
        let sheet = self.sheets.get(index)?;
        let x = (cursor.x - sheet.screen_left(width, pan.x)) / sheet.width;
        let y = (y - sheet.top) / sheet.height;
        if !clamp_to_sheet && (!(0.0..=1.0).contains(&x) || !(0.0..=1.0).contains(&y)) {
            return None;
        }
        Some((index, x.clamp(0., 1.), y.clamp(0., 1.)))
    }

    pub fn wheel_anchor(&self, cursor: Point<f32>, pan: Point<f32>, width: f32) -> WheelAnchor {
        let y = cursor.y + pan.y;
        let page = self
            .selection_point(cursor, pan, width, true)
            .expect("wheel on loaded page")
            .0;
        let sheet = self.sheets[page];
        WheelAnchor {
            page,
            cursor,
            page_fraction: point(
                (cursor.x - sheet.screen_left(width, pan.x)) / sheet.width,
                (y - sheet.top) / sheet.height,
            ),
        }
    }

    pub fn pan_for_anchor(&self, anchor: &WheelAnchor, viewport: Size<f32>) -> Point<f32> {
        let sheet = self.sheets[anchor.page];
        let x = sheet.screen_left(viewport.width, 0.) + anchor.page_fraction.x * sheet.width;
        let y = sheet.top + anchor.page_fraction.y * sheet.height;
        point(
            (x - anchor.cursor.x).clamp(0., sheet.max_pan(viewport.width)),
            (y - anchor.cursor.y).clamp(0., (self.height - viewport.height).max(0.)),
        )
    }

    // Use a reading line one margin below the viewport edge. Counting the gap
    // with its preceding sheet also round-trips positions between two pages.
    pub fn anchor(&self, y: f32) -> (usize, f32) {
        let line = y + EDGE;
        let mut i = self
            .sheets
            .partition_point(|p| p.top <= line)
            .saturating_sub(1);
        if self.mode == ViewMode::Single {
            i = self.single;
        } else if self.sheets[i].left > 0. {
            i -= 1;
        }
        let sheet = self.sheets[i];
        (
            i,
            ((line - sheet.top) / (sheet.row_height + GAP)).clamp(0., 1.),
        )
    }

    pub fn offset(&self, i: usize, fraction: f32) -> f32 {
        let sheet = self.sheets[i.min(self.sheets.len() - 1)];
        sheet.top - EDGE + fraction * (sheet.row_height + GAP)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::size;

    #[test]
    fn page_keys_turn_one_spread_from_either_sheet() {
        use ViewMode::*;
        assert_eq!(adjacent_spread(Single, 2, 5, true), Some(3));
        assert_eq!(adjacent_spread(Continuous, 2, 5, false), Some(1));
        for page in [0, 1] {
            assert_eq!(adjacent_spread(Facing, page, 3, true), Some(2));
            assert_eq!(adjacent_spread(Facing, page, 3, false), None);
        }
        assert_eq!(adjacent_spread(Facing, 2, 3, true), None);
        assert_eq!(adjacent_spread(Cover, 0, 5, true), Some(1));
        for page in [1, 2] {
            assert_eq!(adjacent_spread(Cover, page, 5, false), Some(0));
            assert_eq!(adjacent_spread(Cover, page, 5, true), Some(3));
        }
        assert_eq!(adjacent_spread(Cover, 4, 5, true), None);
        assert_eq!(adjacent_spread(Cover, 3, 4, false), Some(1));
        assert_eq!(adjacent_spread(Cover, 0, 1, true), None);
    }

    #[test]
    fn switching_to_a_wide_spread_keeps_the_reading_line_on_the_right_page() {
        let view = Viewport {
            zoom: Zoom::Percent(100),
            available_width: 640.,
            scale: 1.,
        };
        let sizes = [(600., 800.); 2];
        let single = Layout::for_mode(&sizes, view, 640., ViewMode::Single, 1);
        let facing = Layout::for_mode(&sizes, view, 640., ViewMode::Facing, 1);
        let x = single.sheets[1].reading_x(640., 96.);
        let right = facing.sheets[1];
        let fraction = facing.destination_x(right, 640., right.pan_for_reading_x(640., x));
        let pan = fraction * (facing.width - 640.);
        assert!((right.reading_x(640., pan) - x).abs() < 0.0001);
        assert!(right.screen_left(640., pan) < EDGE);
    }

    fn layout(zoom: Zoom) -> Layout {
        Layout::new(
            &[(300., 400.), (550., 280.), (480., 720.)],
            Viewport {
                zoom,
                available_width: 660.,
                scale: 2.,
            },
            720.,
        )
    }

    #[test]
    fn facing_spreads_handle_different_heights_and_single_cover() {
        let sizes = [(300., 400.), (200., 250.), (220., 350.)];
        let view = Viewport {
            zoom: Zoom::Percent(75),
            available_width: 700.,
            scale: 1.,
        };
        let l = Layout::for_mode(&sizes, view, 800., ViewMode::Facing, 0);
        assert_eq!(l.visible(250., 20.), 0..2);
        let right = l.sheets[1];
        let cursor = point(right.screen_left(800., 0.) + 30., right.top + 30.);
        assert_eq!(
            l.selection_point(cursor, point(0., 0.), 800., false)
                .unwrap()
                .0,
            1
        );
        assert_eq!(l.wheel_anchor(cursor, point(0., 0.), 800.).page, 1);
        let cover = Layout::for_mode(&sizes, view, 800., ViewMode::Cover, 0);
        assert_eq!(cover.visible(22., 80.), 0..1);
        assert_eq!(cover.visible(cover.sheets[1].top, 110.), 1..3);
        for page in [1, 2] {
            let sheet = cover.sheets[page];
            let below = point(
                sheet.screen_left(800., 0.) + sheet.width / 2.,
                cover.height + 30.,
            );
            assert_eq!(
                cover.selection_point(below, point(0., 0.), 800., true),
                Some((page, 0.5, 1.))
            );
            assert!(
                cover
                    .selection_point(below, point(0., 0.), 800., false)
                    .is_none()
            );
        }
        let one = Layout::for_mode(&sizes, view, 800., ViewMode::Single, 2);
        assert_eq!(one.visible(0., 800.), 2..3);
        assert_eq!(one.anchor(0.).0, 2);
    }

    #[test]
    fn adjacent_sheets_share_a_viewport_at_a_page_break() {
        let pages = layout(Zoom::Percent(100));
        let second = pages.sheets[1];
        assert_eq!(pages.visible(second.top - 50., 120.), 0..2);
        assert_eq!(pages.visible(second.top, 100.), 1..2);
        assert_eq!(pages.visible(pages.height + 1., 100.), 3..3);
    }

    #[test]
    fn single_page_horizontal_destinations_use_the_new_pages_scroll_extent() {
        let sizes = [(240., 500.), (2000., 500.)];
        let width = 1080.;
        let view = Viewport {
            available_width: width,
            zoom: Zoom::Percent(100),
            scale: 1.,
        };
        let before = Layout::for_mode(&sizes, view, width, ViewMode::Single, 0);
        let after = Layout::for_mode(&sizes, view, width, ViewMode::Single, 1);
        let sheet = before.sheets[1];
        let desired = sheet.screen_left(width, 0.) + 0.925 * sheet.width - width / 4.;
        let fraction = before.destination_x(sheet, width, desired);
        let on_screen =
            sheet.screen_left(width, fraction * (after.width - width)) + sheet.width * 0.925;
        assert!((0. ..width).contains(&on_screen));
        assert_eq!(after.destination_x(before.sheets[0], width, desired), 0.);
    }

    #[test]
    fn single_fit_page_changes_bounds_without_reallocating_mixed_page_geometry() {
        let sizes = [(200., 800.), (800., 200.), (500., 500.)];
        let view = Viewport {
            zoom: Zoom::FitWidth {
                previous_percent: 100,
            },
            available_width: 600.,
            scale: 1.,
        };
        let mut layout = Layout::build(&sizes, view, 644., ViewMode::Single, 0, Some(400.));
        let geometry = layout.sheets.as_ptr();
        assert_eq!(layout.sheets[0].height, 400.);
        assert_eq!(layout.sheets[1].width, 600.);
        layout.select_single(1, 644.);
        assert_eq!(layout.visible(0., 444.), 1..2);
        assert_eq!(layout.height, 150. + 2. * EDGE);
        assert_eq!(layout.sheets.as_ptr(), geometry);
    }

    #[test]
    fn selection_respects_mixed_widths_and_snaps_only_the_drag_endpoint() {
        let pages = layout(Zoom::Percent(150));
        let pan = point(150., 100.);
        let cursor = point(210., pages.sheets[1].top - pan.y + 12.);
        let (index, x, y) = pages.selection_point(cursor, pan, 720., false).unwrap();
        assert_eq!(index, 1);
        let sheet = pages.sheets[1];
        assert!((sheet.screen_left(720., pan.x) + x * sheet.width - cursor.x).abs() < 0.01);
        assert!((sheet.top + y * sheet.height - pan.y - cursor.y).abs() < 0.01);
        let gap = point(220., cursor.y - 15.);
        assert!(pages.selection_point(gap, pan, 720., false).is_none());
        assert_eq!(pages.selection_point(gap, pan, 720., true).unwrap().0, 1);
        assert_eq!(
            pages.selection_point(point(900., pages.height + 30.), pan, 720., true),
            Some((2, 1., 1.))
        );
        assert_eq!(
            selection_scroll_step(point(-8., 190.), size(720., 500.)),
            point(-22., 0.)
        );
        assert_eq!(
            selection_scroll_step(point(155., 492.), size(720., 500.)).y,
            12.375
        );
    }

    #[test]
    fn wheel_zoom_keeps_the_point_on_the_page_under_the_cursor() {
        let before = layout(Zoom::Percent(140));
        let after = layout(Zoom::Percent(190));
        let viewport = size(720., 450.);
        let cursor = point(395., 146.);
        let pan = point(92., before.sheets[1].top + 50.);
        let anchor = before.wheel_anchor(cursor, pan, viewport.width);
        let moved = after.pan_for_anchor(&anchor, viewport);
        let check = after.wheel_anchor(cursor, moved, viewport.width);
        assert_eq!(check.page, 1);
        assert!((check.page_fraction.x - anchor.page_fraction.x).abs() < 0.0001);
        assert!((check.page_fraction.y - anchor.page_fraction.y).abs() < 0.0001);
        assert_eq!(before.sheets[0].screen_left(viewport.width, pan.x), 80.);
    }

    #[test]
    fn fine_wheel_events_accumulate_and_reverse_at_the_limits() {
        let mut percent = 100;
        let mut remainder = 0.;
        for _ in 0..20 {
            percent = wheel_percent(percent, 0.125, &mut remainder);
        }
        assert_eq!(percent, 103);
        assert_eq!(wheel_percent(399, 10., &mut remainder), 400);
        assert_eq!(wheel_percent(400, 3., &mut remainder), 400);
        assert_eq!(wheel_percent(400, -1., &mut remainder), 399);
        assert_eq!(wheel_percent(25, -3., &mut remainder), 25);
        assert_eq!(step_zoom(17, -25), None);
        assert_eq!(step_zoom(17, 25), Some(Zoom::Percent(42)));
        assert_eq!(step_zoom(460, 25), None);
        assert_eq!(step_zoom(460, -25), Some(Zoom::Percent(400)));
    }

    #[test]
    fn reading_anchor_round_trips_inside_pages_and_gaps_after_relayout() {
        let original = layout(Zoom::Percent(100));
        let resized = layout(Zoom::Percent(100).toggle_fit_width());
        for i in 0..original.sheets.len() {
            for fraction in [0., 0.21, 0.74, 0.995] {
                let y = original.offset(i, fraction);
                let (page, saved) = original.anchor(y);
                assert_eq!(page, i);
                assert!((saved - fraction).abs() < 0.0001);
                let (new_page, new_fraction) = resized.anchor(resized.offset(page, saved));
                assert_eq!(new_page, i);
                assert!((new_fraction - saved).abs() < 0.0001);
            }
        }
        assert_eq!(resized.offset(usize::MAX, 0.), resized.offset(2, 0.));
    }
}
