use super::*;
use crate::pdf::RasterRegion;

const TILE: u32 = 1024;

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
struct Tile {
    page: usize,
    area: RasterRegion,
}

/// Map the intersection with the viewport into the page's physical pixel grid.
fn visible_tiles(
    page: usize,
    device: (u32, u32),
    sheet: viewport::Sheet,
    origin: Point<f32>,
    viewport: Size<f32>,
    out: &mut Vec<Tile>,
) {
    let (w, h) = device;
    fn range(start: f32, end: f32, extent: f32, pixels: u32) -> Range<u32> {
        let start = start.clamp(0., extent);
        let end = end.clamp(0., extent);
        if end <= start {
            return 0..0;
        }
        let factor = f64::from(pixels) / f64::from(extent);
        let a = (f64::from(start) * factor).floor() as u32;
        let b = ((f64::from(end) * factor).ceil() as u32).min(pixels);
        a / TILE..b.div_ceil(TILE)
    }
    let xs = range(-origin.x, viewport.width - origin.x, sheet.width, w);
    let ys = range(-origin.y, viewport.height - origin.y, sheet.height, h);
    for row in ys {
        for col in xs.clone() {
            let (x, y) = (col * TILE, row * TILE);
            out.push(Tile {
                page,
                area: RasterRegion {
                    page_width: w,
                    page_height: h,
                    x,
                    y,
                    width: TILE.min(w - x),
                    height: TILE.min(h - y),
                },
            });
        }
    }
}

#[derive(Default)]
pub(super) struct TileCache {
    images: HashMap<Tile, Arc<RenderImage>>,
    failed: HashSet<Tile>,
    pending: Option<(Tile, Task<()>)>,
}

impl TileCache {
    pub fn clear(&mut self, mut window: Option<&mut Window>, cx: &mut Context<Reader>) {
        self.pending = None;
        self.failed.clear();
        for (_, img) in self.images.drain() {
            cx.drop_image(img, window.as_deref_mut());
        }
    }

    pub fn layer(&self, page: usize) -> Option<impl IntoElement + use<>> {
        let tiles: Vec<_> = self
            .images
            .iter()
            .filter(|(tile, _)| tile.page == page)
            .map(|(tile, image)| (tile.area, image.clone()))
            .collect();
        if tiles.is_empty() {
            return None;
        }
        Some(
            canvas(
                |_, _, _| (),
                move |bounds, _, window, _| {
                    let scale = window.scale_factor();
                    let origin = bounds.origin.map(|v| (f32::from(v) * scale).floor());
                    for (area, image) in tiles {
                        // GPUI floors sprite origins and ceils sizes. Pick values inside those
                        // device-pixel cells so rounding at fractional Windows DPI cannot open a seam.
                        let left = px((origin.x + area.x as f32 + 0.25) / scale);
                        let top = px((origin.y + area.y as f32 + 0.25) / scale);
                        let width = px((area.width as f32 - 0.25) / scale);
                        let height = px((area.height as f32 - 0.25) / scale);
                        let _ = window.paint_image(
                            Bounds::new(point(left, top), size(width, height)),
                            Default::default(),
                            image,
                            0,
                            false,
                        );
                    }
                },
            )
            .absolute()
            .inset_0()
            .size_full(),
        )
    }
}

impl Reader {
    pub(super) fn prepare_tiles(
        &mut self,
        view: Viewport,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let offset = self.scroll.offset();
        let pan =
            (-f32::from(offset.x)).clamp(0., (self.layout.width - self.viewport_width).max(0.));
        let y =
            (-f32::from(offset.y)).clamp(0., (self.layout.height - self.viewport_height).max(0.));
        let mut visible = Vec::new();
        for i in self.visible.clone() {
            let size_pt = self.sizes[i];
            if view.needs_tiles(size_pt) {
                let sheet = self.layout.sheets[i];
                let origin = point(sheet.screen_left(self.viewport_width, pan), sheet.top - y);
                visible_tiles(
                    i,
                    view.device_size(size_pt),
                    sheet,
                    origin,
                    size(self.viewport_width, self.viewport_height),
                    &mut visible,
                );
            }
        }
        self.tiles.images.retain(|tile, image| {
            if visible.contains(tile) {
                return true;
            }
            cx.drop_image(image.clone(), Some(window));
            false
        });
        self.tiles.failed.retain(|tile| visible.contains(tile));
        if let Some((tile, _)) = &self.tiles.pending
            && visible.contains(tile)
        {
            return;
        }
        self.tiles.pending = None;
        let Some(tile) = visible
            .into_iter()
            .find(|t| !self.tiles.images.contains_key(t) && !self.tiles.failed.contains(t))
        else {
            return;
        };
        let reply = self
            .worker
            .render_tile(self.document_id, tile.page, tile.area);
        let task = cx.spawn(async move |this, cx| {
            let result = reply
                .await
                .unwrap_or_else(|_| Err("PDF 工作线程已停止。".into()))
                .and_then(|bytes| Raster::make_image(tile.area.width, tile.area.height, bytes));
            let _ = this.update(cx, |r, cx| {
                r.tiles.pending = None;
                match result {
                    Ok(img) => {
                        r.tiles.images.insert(tile, img);
                    }
                    Err(e) => {
                        r.tiles.failed.insert(tile);
                        r.message = format!("高清区域渲染失败：{e}");
                    }
                }
                cx.notify();
            });
        });
        self.tiles.pending = Some((tile, task));
    }
}

#[cfg(test)]
mod tests {
    use super::{Layout, TILE, Viewport, Zoom, point, size, visible_tiles};

    #[test]
    fn only_visible_device_tiles_are_requested_at_400_percent() {
        let view = Viewport {
            zoom: Zoom::Percent(400),
            available_width: 900.,
            scale: 2.,
        };
        let a4 = (595., 842.);
        let layout = Layout::new(&[a4], view, 900.);
        let sheet = layout.sheets[0];
        let device = view.device_size(a4);
        assert!(view.needs_tiles(a4));
        assert_eq!(device, (6347, 8981));
        let mut visible = Vec::new();
        visible_tiles(
            0,
            device,
            sheet,
            point(-2000., -3000.),
            size(900., 640.),
            &mut visible,
        );
        assert_eq!(visible.len(), 9);
        assert!(visible.iter().all(|t| t.area.width <= TILE
            && t.area.height <= TILE
            && t.area.x >= 3 * TILE
            && t.area.y >= 5 * TILE));
        visible.clear();
        visible_tiles(
            0,
            device,
            sheet,
            point(905., 0.),
            size(900., 640.),
            &mut visible,
        );
        assert!(visible.is_empty());
        visible_tiles(
            0,
            device,
            sheet,
            point(1. - sheet.width, 1. - sheet.height),
            size(900., 640.),
            &mut visible,
        );
        let last = visible[0].area;
        assert_eq!((last.x + last.width, last.y + last.height), device);
        assert!(
            !Viewport {
                scale: 1.,
                zoom: Zoom::Percent(100),
                ..view
            }
            .needs_tiles(a4)
        );
    }
}
