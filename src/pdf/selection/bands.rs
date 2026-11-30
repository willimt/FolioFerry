use super::{Api, PageBounds, SearchRect};
use crate::pdf::Raw;

pub(super) struct Run {
    bounds: PageBounds,
    pub ink: SearchRect,
    font_box: Option<PageBounds>,
    vertical: bool,
}

impl Run {
    pub fn new(bounds: PageBounds, ink: SearchRect) -> Self {
        Self {
            bounds,
            ink,
            font_box: None,
            vertical: false,
        }
    }

    pub fn contains_glyph(&self, [l, r, b, t]: [f64; 4]) -> bool {
        let (x, y) = (((l + r) * 0.5) as f32, ((b + t) * 0.5) as f32);
        let bounds = self.bounds;
        (bounds.left..=bounds.right).contains(&x) && (bounds.bottom..=bounds.top).contains(&y)
    }

    pub fn sample_font(&mut self, api: &Api, text: Raw, index: i32) {
        let angle = unsafe { (api.FPDFText_GetCharAngle)(text, index) };
        self.vertical = angle >= 0.0 && angle.sin().abs() > angle.cos().abs();
        let mut font = PageBounds::default();
        if unsafe { (api.FPDFText_GetLooseCharBox)(text, index, &mut font) } != 0
            && [font.left, font.right, font.top, font.bottom]
                .iter()
                .all(|v| v.is_finite())
            && font.right > font.left
            && font.top > font.bottom
        {
            self.font_box = Some(font);
        }
    }

    pub fn padded_bounds<'a>(&self, neighbors: impl Iterator<Item = &'a Run>) -> PageBounds {
        let ink = self.bounds;
        let font = self.font_box.unwrap_or(ink);
        let (start, end, font_start, font_end) = if self.vertical {
            (ink.left, ink.right, font.left, font.right)
        } else {
            (ink.bottom, ink.top, font.bottom, font.top)
        };
        // Work in PDF points before applying the page rotation and zoom.
        // Use the font's line box for short letters and punctuation, while
        // bounding the influence of fonts with unusually tall reported metrics.
        let thickness = end - start;
        let breathing_room = (thickness * 0.13).clamp(0.35, 2.5);
        let limit = ((font_end - font_start) * 0.65).clamp(breathing_room, 7.0);
        let below = (start - font_start).clamp(breathing_room, limit);
        let above = (font_end - end).clamp(breathing_room, limit);
        let cap = ((end - start + below + above) * 0.055).clamp(0.2, 1.1);
        let (left, right, bottom, top) = if self.vertical {
            (below, above, cap, cap)
        } else {
            (cap, cap, below, above)
        };
        let mut band = PageBounds {
            left: ink.left - left,
            right: ink.right + right,
            bottom: ink.bottom - bottom,
            top: ink.top + top,
        };
        // Share the available gap with the adjacent run so two translucent
        // bands cannot form a dark seam between words or tightly spaced lines.
        for other in neighbors.map(|r| r.bounds) {
            if ink.bottom < other.top && other.bottom < ink.top {
                if other.left >= ink.right {
                    band.right = band.right.min(ink.right + (other.left - ink.right) * 0.4);
                } else if other.right <= ink.left {
                    band.left = band.left.max(ink.left - (ink.left - other.right) * 0.4);
                }
            }
            if ink.left < other.right && other.left < ink.right {
                if other.bottom >= ink.top {
                    band.top = band.top.min(ink.top + (other.bottom - ink.top) * 0.4);
                } else if other.top <= ink.bottom {
                    band.bottom = band.bottom.max(ink.bottom - (ink.bottom - other.top) * 0.4);
                }
            }
        }
        band
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(left: f32, bottom: f32, right: f32, top: f32) -> Run {
        let bounds = PageBounds {
            left,
            bottom,
            right,
            top,
        };
        // 100 x 100 pt upright page.
        let ink = SearchRect {
            left: left / 100.,
            top: 1. - top / 100.,
            right: right / 100.,
            bottom: 1. - bottom / 100.,
        };
        Run::new(bounds, ink)
    }

    #[test]
    fn dense_lines_and_touching_runs_keep_their_boundaries() {
        let bottom = run(10., 23., 48., 32.);
        let top = run(10., 32.5, 50., 44.);
        let adjoining = run(48., 23., 65., 32.);
        let band = bottom.padded_bounds([&top, &adjoining].into_iter());
        let top_band = top.padded_bounds(std::iter::once(&bottom));
        let adjoining_band = adjoining.padded_bounds(std::iter::once(&bottom));
        assert!(band.top < top_band.bottom);
        assert_eq!(band.right, adjoining_band.left);
        assert_eq!(band.right, bottom.bounds.right);
        assert!(band.left < bottom.bounds.left && band.bottom < bottom.bounds.bottom);
    }

    #[test]
    fn punctuation_uses_the_font_line_box_with_bounded_padding() {
        let mut punctuation = run(25., 29., 26., 30.);
        let fallback = punctuation.padded_bounds(std::iter::empty());
        punctuation.font_box = Some(run(24., 27., 28., 38.).bounds);
        let fitted = punctuation.padded_bounds(std::iter::empty());
        assert!(fitted.top > fallback.top && fitted.bottom < fallback.bottom);
        punctuation.font_box = Some(PageBounds {
            top: 5_000.,
            bottom: -5_000.,
            ..punctuation.bounds
        });
        let oversized = punctuation.padded_bounds(std::iter::empty());
        assert!(oversized.top - oversized.bottom < 24.);
    }
}
