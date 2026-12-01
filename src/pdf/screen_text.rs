use super::{Api, GetProcAddress, Module, OwnedHandle, RasterRegion, Raw};
use std::ffi::c_int;

// These inspection and activation APIs are optional for user-supplied PDFium DLLs.
pub(super) struct TextApi {
    is_active: unsafe extern "system" fn(Raw, *mut c_int) -> c_int,
    set_active: unsafe extern "system" fn(Raw, c_int) -> c_int,
    render_mode: unsafe extern "system" fn(Raw) -> c_int,
    transparent: unsafe extern "system" fn(Raw) -> c_int,
    fill: unsafe extern "system" fn(Raw, *mut u32, *mut u32, *mut u32, *mut u32) -> c_int,
}

impl TextApi {
    pub(super) fn load(module: &Module) -> Option<Self> {
        macro_rules! bind {
            ($name:literal) => {{
                let address = unsafe { GetProcAddress(module.0.as_ptr(), $name.as_ptr()) };
                if address.is_null() {
                    return None;
                }
                unsafe { std::mem::transmute::<Raw, _>(address) }
            }};
        }
        Some(Self {
            is_active: bind!(c"FPDFPageObj_GetIsActive"),
            set_active: bind!(c"FPDFPageObj_SetIsActive"),
            render_mode: bind!(c"FPDFTextObj_GetTextRenderMode"),
            transparent: bind!(c"FPDFPageObj_HasTransparency"),
            fill: bind!(c"FPDFPageObj_GetFillColor"),
        })
    }

    pub(super) fn enhance(
        &self,
        api: &Api,
        page: Raw,
        area: RasterRegion,
        pixels: &mut [u8],
        draw: impl FnOnce(Raw),
    ) {
        // Bound extra memory per worker. A normal page at 200% display DPI fits
        // comfortably, and zoomed-in views already use 1024px tiles.
        if pixels.len() > 64 * 1024 * 1024 {
            return;
        }
        let mut text = Candidates::default();
        if !text.collect(self, api, page, 0) || text.objects.is_empty() {
            return;
        }
        let mut backdrop = Vec::new();
        if backdrop.try_reserve_exact(pixels.len()).is_err() {
            return;
        }
        backdrop.resize(pixels.len(), 255u8);
        let bitmap = unsafe {
            (api.FPDFBitmap_CreateEx)(
                area.width as i32,
                area.height as i32,
                4,
                backdrop.as_mut_ptr().cast(),
                (area.width * 4) as i32,
            )
        };
        if bitmap.is_null() {
            return;
        }
        let bitmap = OwnedHandle {
            raw: bitmap,
            close: api.FPDFBitmap_Destroy,
        };
        // Both passes use the same page, transforms, order and clip. Comparing
        // with the actual backdrop isolates visible ink even under other objects.
        let mut hidden = HiddenText {
            api: self,
            objects: text.objects,
            count: 0,
        };
        for &object in &hidden.objects {
            if unsafe { (self.set_active)(object, 0) } == 0 {
                return;
            }
            hidden.count += 1;
        }
        draw(bitmap.raw);
        drop(hidden);
        drop(bitmap);
        strengthen_coverage(pixels, &backdrop, text.lightest_ink);
    }
}

#[derive(Default)]
struct Candidates {
    objects: Vec<Raw>,
    visited: usize,
    lightest_ink: u8,
}

impl Candidates {
    fn collect(&mut self, text: &TextApi, api: &Api, parent: Raw, depth: usize) -> bool {
        let (count, get) = if depth == 0 {
            (api.FPDFPage_CountObjects, api.FPDFPage_GetObject)
        } else {
            (api.FPDFFormObj_CountObjects, api.FPDFFormObj_GetObject)
        };
        let count = unsafe { count(parent) };
        if depth > 8 || count < 0 || count as usize > 4096 - self.visited {
            return false;
        }
        self.visited += count as usize;
        for index in 0..count {
            let object = unsafe { get(parent, index) };
            if object.is_null() {
                continue;
            }
            let kind = unsafe { (api.FPDFPageObj_GetType)(object) };
            if kind != 1 && kind != 5 {
                continue;
            } // text or Form XObject
            let mut active = 0;
            if unsafe { (text.is_active)(object, &mut active) } == 0
                || active == 0
                || unsafe { (text.transparent)(object) } != 0
            {
                continue;
            }
            if kind == 5 {
                if !self.collect(text, api, object, depth + 1) {
                    return false;
                }
                continue;
            }
            // Fill only. Preserve invisible OCR, stroked text, and text that
            // participates in the clipping path for later painting.
            if unsafe { (text.render_mode)(object) } != 0 {
                continue;
            }
            let (mut r, mut g, mut b, mut a) = (0, 0, 0, 0);
            if unsafe { (text.fill)(object, &mut r, &mut g, &mut b, &mut a) } != 0
                && r == g
                && g == b
                && r <= 64
                && a == 255
            {
                self.objects.push(object);
                self.lightest_ink = self.lightest_ink.max(r as u8);
            }
        }
        true
    }
}

struct HiddenText<'a> {
    api: &'a TextApi,
    objects: Vec<Raw>,
    count: usize,
}

impl Drop for HiddenText<'_> {
    fn drop(&mut self) {
        for &object in self.objects[..self.count].iter().rev() {
            unsafe {
                (self.api.set_active)(object, 1);
            }
        }
    }
}

fn strengthen_coverage(pixels: &mut [u8], backdrop: &[u8], ink_floor: u8) {
    for (p, b) in pixels.chunks_exact_mut(4).zip(backdrop.chunks_exact(4)) {
        if p == b
            || p[3] != 255
            || b[3] != 255
            || p[0] != p[1]
            || p[1] != p[2]
            || b[0] != b[1]
            || b[1] != b[2]
            || b[0] <= p[0]
            || p[0] <= ink_floor
        {
            continue;
        }
        // A coverage curve with fixed ink and background endpoints. It changes
        // only the sampled edge itself, with no neighbour reads or halos.
        let coverage = u32::from(b[0] - p[0]);
        let room = u32::from(p[0] - ink_floor);
        let gain = (3 * coverage * room + 637) / 1275;
        let shade = p[0] - gain as u8;
        p[..3].fill(shade);
    }
}

#[cfg(test)]
pub(super) fn check_rendering(doc: &super::PdfDocument) {
    let source = std::fs::read(&doc.path).unwrap();
    for (page, size) in [(0, (439, 220)), (1, (220, 439))] {
        let native = doc.render_for_screen(page, size, false, &[]).unwrap();
        let enhanced = doc.render_for_screen(page, size, true, &[]).unwrap();
        assert!(
            native
                .bgra
                .iter()
                .zip(&enhanced.bgra)
                .filter(|(a, b)| a != b)
                .count()
                > 60
        );
        let restored = doc.render_for_screen(page, size, false, &[]).unwrap();
        assert_eq!(native.bgra, restored.bgra);
        let region = RasterRegion {
            page_width: size.0,
            page_height: size.1,
            x: 41,
            y: 71,
            width: 130,
            height: 99,
        };
        let tile = doc.render_tile(page, region, true, &[]).unwrap();
        let mut different = 0;
        for (row, line) in tile.chunks_exact(region.width as usize * 4).enumerate() {
            let start = ((region.y as usize + row) * size.0 as usize + region.x as usize) * 4;
            different += line
                .iter()
                .zip(&enhanced.bgra[start..])
                .filter(|(a, b)| a.abs_diff(**b) > 3)
                .count();
        }
        assert!(different < tile.len() / 1000);
    }
    assert_eq!(source, std::fs::read(&doc.path).unwrap());
}

#[cfg(test)]
mod tests {
    use super::strengthen_coverage;
    #[test]
    fn strengthens_only_dark_neutral_ink_edges_and_keeps_the_authored_tones() {
        for (pixel, background, expected) in [
            ([120, 120, 120, 255], [255; 4], [92, 92, 92, 255]),
            ([255; 4], [255; 4], [255; 4]),
            ([32, 32, 32, 255], [255; 4], [32, 32, 32, 255]),
            ([200, 200, 200, 255], [0, 0, 0, 255], [200, 200, 200, 255]),
            ([82, 92, 102, 255], [255; 4], [82, 92, 102, 255]),
            (
                [118, 118, 118, 255],
                [175, 195, 215, 255],
                [118, 118, 118, 255],
            ),
            (
                [121, 121, 121, 255],
                [121, 121, 121, 255],
                [121, 121, 121, 255],
            ),
        ] {
            let mut result = pixel;
            strengthen_coverage(&mut result, &background, 32);
            assert_eq!(result, expected);
        }
    }
}
