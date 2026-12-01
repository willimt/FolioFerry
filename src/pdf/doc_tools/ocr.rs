use super::*;
use crate::i18n::tr;
use windows::{
    Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap},
    Media::Ocr::OcrEngine,
    Storage::Streams::DataWriter,
    Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize},
};
struct Apartment;
impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe { RoUninitialize() }
    }
}
#[derive(Default)]
pub(crate) struct Recognized {
    pub text: String,
    words: Vec<(String, [f64; 4])>,
}

/// Created, used and destroyed on the OCR coordinator thread.
pub(crate) struct Recognizer {
    engine: OcrEngine,
    pub limit: u32,
    _apartment: Apartment,
}
impl Recognizer {
    pub fn new() -> Result<Self, String> {
        unsafe { RoInitialize(RO_INIT_MULTITHREADED) }.map_err(|e| e.to_string())?;
        let apartment = Apartment;
        let engine = OcrEngine::TryCreateFromUserProfileLanguages()
            .map_err(|e| crate::tr_format!("Windows OCR 不可用，请在系统语言设置中安装识别语言：{e}", "Windows OCR is unavailable. Install an OCR language in Windows language settings: {e}"))?;
        let limit = OcrEngine::MaxImageDimension()
            .map_err(|e| e.to_string())?
            .min(3200);
        Ok(Self {
            engine,
            limit,
            _apartment: apartment,
        })
    }
    pub fn recognize(&self, bitmap: RenderedPage) -> Result<Recognized, String> {
        let recognize = || -> windows::core::Result<Recognized> {
            let writer = DataWriter::new()?;
            writer.WriteBytes(&bitmap.bgra)?;
            let pixels = SoftwareBitmap::CreateCopyFromBuffer(
                &writer.DetachBuffer()?,
                BitmapPixelFormat::Bgra8,
                bitmap.width as i32,
                bitmap.height as i32,
            )?;
            let result = self.engine.RecognizeAsync(&pixels)?.get()?;
            let mut words = vec![];
            let mut text = Vec::new();
            let lines = result.Lines()?;
            for i in 0..lines.Size()? {
                let line = lines.GetAt(i)?;
                text.push(line.Text()?.to_string_lossy());
                let items = line.Words()?;
                for j in 0..items.Size()? {
                    let word = items.GetAt(j)?;
                    let r = word.BoundingRect()?;
                    let (w, h) = (bitmap.width as f64, bitmap.height as f64);
                    words.push((
                        word.Text()?.to_string_lossy(),
                        [
                            f64::from(r.X) / w,
                            f64::from(r.Y) / h,
                            f64::from(r.X + r.Width) / w,
                            f64::from(r.Y + r.Height) / h,
                        ],
                    ));
                }
            }
            Ok(Recognized {
                text: text.join("\n"),
                words,
            })
        };
        recognize()
            .map_err(|e| crate::tr_format!("系统 OCR 识别失败：{e}", "Windows OCR failed: {e}"))
    }
}
fn load_font(doc: &PdfDocument, cjk: bool) -> Result<OwnedHandle, String> {
    let fonts = std::env::var_os("SystemRoot")
        .map(PathBuf::from)
        .ok_or(tr("找不到 Windows 字体目录"))?
        .join("Fonts");
    let path = fonts.join(if cjk { "Deng.ttf" } else { "arial.ttf" });
    let bytes = std::fs::read(&path).map_err(|e| {
        crate::tr_format!(
            "需要可嵌入的 Windows 字体 {}：{e}",
            "An embeddable Windows font is required ({}): {e}",
            path.display()
        )
    })?;
    let api = &doc.runtime.api;
    let raw = unsafe {
        (api.FPDFText_LoadFont)(doc.handle.raw, bytes.as_ptr(), bytes.len() as u32, 2, 1)
    };
    if raw.is_null() {
        return Err(tr("无法嵌入 OCR 文字层字体").into());
    }
    Ok(OwnedHandle {
        raw,
        close: api.FPDFFont_Close,
    })
}
pub(crate) fn page_bitmap(
    doc: &PdfDocument,
    snapshot: Option<&Path>,
    page: usize,
    limit: u32,
) -> Result<RenderedPage, String> {
    let copy = snapshot
        .map(|p| {
            PdfEngine(doc.runtime.clone())
                .open(p, doc.password.as_ref().and_then(|p| p.to_str().ok()))
        })
        .transpose()?;
    let doc = copy.as_ref().unwrap_or(doc);
    doc.permission(16, tr("文档权限不允许 OCR 文字提取"))?;
    doc.render(page, doc.safe_bitmap_width(page, limit)?)
}

// A Form XObject may wrap one or more image XObjects. Bound recursion for
// deeply nested forms and conservatively inspect such pages with OCR.
fn has_image(api: &Api, container: Raw, depth: usize) -> bool {
    if depth >= 24 {
        return true;
    }
    let (count, object) = if depth == 0 {
        (api.FPDFPage_CountObjects, api.FPDFPage_GetObject)
    } else {
        (api.FPDFFormObj_CountObjects, api.FPDFFormObj_GetObject)
    };
    (0..unsafe { count(container) }).any(|i| {
        let obj = unsafe { object(container, i) };
        match unsafe { (api.FPDFPageObj_GetType)(obj) } {
            3 => true,
            5 => has_image(api, obj, depth + 1),
            _ => false,
        }
    })
}

pub(crate) struct Export {
    // Close cached font handles before releasing the owning document.
    fonts: [Option<OwnedHandle>; 2],
    doc: PdfDocument,
    target: OutputTarget,
    added: usize,
}

impl Export {
    pub fn begin<'a>(
        source: &PdfDocument,
        snapshot: &Path,
        path: &Path,
        open: impl Iterator<Item = &'a PdfDocument>,
    ) -> Result<Self, String> {
        let doc = PdfEngine(source.runtime.clone()).open(
            snapshot,
            source.password.as_ref().and_then(|p| p.to_str().ok()),
        )?;
        doc.permission(8, tr("文档权限不允许添加文字层"))?;
        doc.permission(16, tr("文档权限不允许 OCR 文字提取"))?;
        let target = OutputTarget::new(path, &open_handles(open)?)?;
        Ok(Self {
            fonts: [None, None],
            doc,
            target,
            added: 0,
        })
    }
    pub fn pages(&self) -> usize {
        self.doc.count
    }

    pub fn bitmap(&self, i: usize, limit: u32) -> Result<Option<RenderedPage>, String> {
        let doc = &self.doc;
        let api = &doc.runtime.api;
        let pg = doc.page(i)?;
        let text = doc.text_page(&pg)?;
        let count = unsafe { (api.FPDFText_CountChars)(text.raw) };
        if count < 0 {
            return Err(tr("无法读取已有文字层").into());
        }
        if count > 0 && !has_image(api, pg.raw, 0) {
            return Ok(None);
        }
        let mut bitmap = doc.render(i, doc.safe_bitmap_width(i, limit)?)?;
        // Mask each existing glyph on the OCR input only. Both axes use PDFium's
        // crop/rotation transform; unrelated raster text on the same line survives.
        for index in 0..count {
            let (mut left, mut right, mut bottom, mut top) = (0., 0., 0., 0.);
            if unsafe {
                (api.FPDFText_GetCharBox)(
                    text.raw,
                    index,
                    &mut left,
                    &mut right,
                    &mut bottom,
                    &mut top,
                )
            } == 0
            {
                continue;
            }
            let project = |x: f64, y: f64| {
                let (mut dx, mut dy) = (0, 0);
                (unsafe {
                    (api.FPDF_PageToDevice)(
                        pg.raw,
                        0,
                        0,
                        bitmap.width as i32,
                        bitmap.height as i32,
                        0,
                        x,
                        y,
                        &mut dx,
                        &mut dy,
                    )
                } != 0)
                    .then_some((dx, dy))
            };
            if right <= left || top <= bottom {
                continue;
            }
            let (Some((x0, y0)), Some((x1, y1))) = (project(left, top), project(right, bottom))
            else {
                continue;
            };
            let x0c = x0.min(x1).saturating_sub(1).clamp(0, bitmap.width as i32) as usize;
            let x1c = x0.max(x1).saturating_add(2).clamp(0, bitmap.width as i32) as usize;
            let y0c = y0.min(y1).saturating_sub(1).clamp(0, bitmap.height as i32) as usize;
            let y1c = y0.max(y1).saturating_add(2).clamp(0, bitmap.height as i32) as usize;
            for y in y0c..y1c {
                let row = y * bitmap.width as usize;
                bitmap.bgra[(row + x0c) * 4..(row + x1c) * 4].fill(255);
            }
        }
        Ok(Some(bitmap))
    }

    pub fn apply(&mut self, i: usize, recognized: Recognized) -> Result<(), String> {
        let doc = &self.doc;
        let api = &doc.runtime.api;
        let pg = doc.page(i)?;
        let before = self.added;
        for (text, [l, t, r, b]) in recognized.words {
            let cjk = text.chars().any(|c| {
                matches!(c as u32,
                0x2e80..=0x9fff | 0xac00..=0xd7ff | 0xf900..=0xfaff |
                0xff00..=0xffef | 0x20000..=0x323af)
            });
            let slot = usize::from(cjk);
            if self.fonts[slot].is_none() {
                self.fonts[slot] = Some(load_font(doc, slot == 1)?);
            }
            let font = self.fonts[slot].as_ref().unwrap();
            let raw = unsafe { (api.FPDFPageObj_CreateTextObj)(doc.handle.raw, font.raw, 10.) };
            if raw.is_null() {
                return Err(tr("无法创建文字对象").into());
            }
            let object = OwnedHandle {
                raw,
                close: api.FPDFPageObj_Destroy,
            };
            let wide: Vec<u16> = text.encode_utf16().chain(Some(0)).collect();
            let (mut x1, mut y1, mut x2, mut y2) = (0., 0., 0., 0.);
            unsafe {
                if (api.FPDFText_SetText)(raw, wide.as_ptr()) == 0
                    || (api.FPDFTextObj_SetTextRenderMode)(raw, 3) == 0
                    || (api.FPDFPageObj_GetBounds)(raw, &mut x1, &mut y1, &mut x2, &mut y2) == 0
                {
                    return Err(tr("无法添加可搜索文字").into());
                }
            }
            if x2 <= x1 || y2 <= y1 {
                continue;
            }
            let (x, y) = page_point(api, pg.raw, l, b)?;
            let (right, ry) = page_point(api, pg.raw, r, b)?;
            let (tx, top) = page_point(api, pg.raw, l, t)?;
            let (a, bb, c, d) = (
                (right - x) / f64::from(x2 - x1),
                (ry - y) / f64::from(x2 - x1),
                (tx - x) / f64::from(y2 - y1),
                (top - y) / f64::from(y2 - y1),
            );
            unsafe {
                (api.FPDFPageObj_Transform)(
                    raw,
                    a,
                    bb,
                    c,
                    d,
                    x - a * f64::from(x1) - c * f64::from(y1),
                    y - bb * f64::from(x1) - d * f64::from(y1),
                );
            }
            std::mem::forget(object);
            if unsafe { (api.FPDFPage_InsertObject)(pg.raw, raw) } == 0 {
                return Err(tr("无法添加 OCR 文字层").into());
            }
            self.added += 1;
        }
        if before != self.added && unsafe { (api.FPDFPage_GenerateContent)(pg.raw) } == 0 {
            return Err(tr("无法生成 PDF 内容").into());
        }
        Ok(())
    }
    pub fn finish<'a>(
        self,
        open: impl Iterator<Item = &'a PdfDocument>,
        canceled: impl Fn() -> bool,
    ) -> Result<Outcome, String> {
        if self.added == 0 {
            return Err(tr("没有需要添加或能够识别的扫描文字。").into());
        }
        self.target.check_open(&open_handles(open)?)?;
        self.target.write(&canceled, &mut |file| {
            highlights::save_document(&self.doc.runtime.api, self.doc.handle.raw, file, true)
        })
    }
}

#[cfg(test)]
pub(super) fn check_mixed_pages(engine: &PdfEngine, fixture: &Path) {
    let dir = tempfile::tempdir().unwrap();
    let original = engine.open(fixture, None).unwrap();
    let mixed = dir.path().join("with-footer.pdf");
    let mut setup = Export::begin(&original, fixture, &mixed, std::iter::once(&original)).unwrap();
    setup
        .apply(
            0,
            Recognized {
                text: String::new(),
                words: vec![("native".into(), [0.1, 0.1, 0.2, 0.15])],
            },
        )
        .unwrap();
    setup
        .apply(
            1,
            Recognized {
                text: String::new(),
                words: vec![("572".into(), [0.45, 0.92, 0.52, 0.96])],
            },
        )
        .unwrap();
    // Make the synthetic footer visible so the recognition input really has to mask it.
    {
        let pg = setup.doc.page(1).unwrap();
        let api = &setup.doc.runtime.api;
        let last = unsafe { (api.FPDFPage_CountObjects)(pg.raw) } - 1;
        let obj = unsafe { (api.FPDFPage_GetObject)(pg.raw, last) };
        assert_ne!(unsafe { (api.FPDFTextObj_SetTextRenderMode)(obj, 0) }, 0);
        assert_ne!(unsafe { (api.FPDFPage_GenerateContent)(pg.raw) }, 0);
    }
    setup.finish(std::iter::once(&original), || false).unwrap();
    let source = engine.open(&mixed, None).unwrap();
    let dest = dir.path().join("searchable.pdf");
    let mut export = Export::begin(&source, &mixed, &dest, std::iter::once(&source)).unwrap();
    assert!(export.bitmap(0, 1200).unwrap().is_none());
    let bitmap = export
        .bitmap(1, 1200)
        .unwrap()
        .expect("must recognize a scanned body with footer");
    assert_eq!(source.search_page(1, "572", 4).unwrap().hits.len(), 1);
    let clean = original.render(1, bitmap.width).unwrap();
    let original_footer = source.render(1, bitmap.width).unwrap();
    assert!(original_footer.bgra != clean.bgra);
    assert!(
        bitmap.bgra == clean.bgra,
        "only the vector footer should be removed from OCR input"
    );
    if std::env::var_os("PAPERRIPPLE_TEST_OCR").is_some() {
        let recognizer = Recognizer::new().unwrap();
        let result = recognizer
            .recognize(export.bitmap(1, recognizer.limit).unwrap().unwrap())
            .unwrap();
        assert!(
            result.text.to_lowercase().contains("river"),
            "{}",
            result.text
        );
        export.apply(1, result).unwrap();
        export.finish(std::iter::once(&source), || false).unwrap();
        let output = engine.open(&dest, None).unwrap();
        assert!(!output.search_page(1, "river", 8).unwrap().hits.is_empty());
        assert_eq!(output.search_page(1, "572", 4).unwrap().hits.len(), 1);
        assert!(output.render(1, bitmap.width).unwrap().bgra == original_footer.bgra);
    }
}
