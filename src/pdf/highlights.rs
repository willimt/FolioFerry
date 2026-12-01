use super::notes::{self, Note, NoteTextEdit};
use super::{Api, OwnedHandle, PdfDocument, Raw, SearchRect, page_point};
use crate::i18n::tr;
use same_file::Handle;
use std::ffi::{c_int, c_void};
use std::fmt::Write as _;
use std::fs::File;
use std::io::{self, Write as _};
use std::path::Path;
use std::ptr;
use tempfile::NamedTempFile;

pub(crate) const HIGHLIGHT_ALPHA: u8 = 80;

#[derive(serde::Serialize, serde::Deserialize, Debug, Clone, PartialEq)]
pub(crate) struct Highlight {
    pub style: TextStyle,
    pub pages: Vec<(usize, Vec<SearchRect>)>,
    pub color: [u8; 3],
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, Default, PartialEq)]
pub(crate) enum TextStyle {
    #[default]
    Highlight,
    Underline,
    Strike,
}

// FPDF_FILEWRITE is the first two members. PDFium calls WriteBlock synchronously
// and borrows this structure only for the duration of FPDF_SaveAsCopy().
#[repr(C)]
pub(super) struct PdfWriter<'a> {
    version: c_int,
    write_block: unsafe extern "C" fn(*mut Self, *const c_void, u32) -> c_int,
    file: &'a mut File,
    error: Option<io::Error>,
}

unsafe extern "C" fn write_block(
    writer: *mut PdfWriter<'_>,
    bytes: *const c_void,
    len: u32,
) -> c_int {
    if len == 0 {
        return 1;
    }
    let writer = unsafe { &mut *writer };
    if writer.error.is_some() || bytes.is_null() {
        return 0;
    }
    let bytes = unsafe { std::slice::from_raw_parts(bytes.cast::<u8>(), len as usize) };
    match writer.file.write_all(bytes) {
        Ok(()) => 1,
        Err(e) => {
            writer.error = Some(e);
            0
        }
    }
}

pub(super) fn save_document(
    api: &Api,
    document: Raw,
    file: &mut File,
    incremental: bool,
) -> Result<(), String> {
    let mut writer = PdfWriter {
        version: 1,
        write_block,
        file,
        error: None,
    };
    let ok = unsafe { (api.FPDF_SaveAsCopy)(document, &mut writer, u32::from(incremental)) };
    if let Some(error) = writer.error {
        return Err(crate::tr_format!(
            "写入 PDF 失败：{error}",
            "Could not write the PDF: {error}"
        ));
    }
    if ok == 0 {
        return Err(tr("无法写入 PDF 副本").into());
    }
    Ok(())
}

fn destination(path: &Path) -> Result<Option<Handle>, String> {
    match Handle::from_path(path) {
        Ok(file) => Ok(Some(file)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(crate::tr_format!(
            "无法检查目标文件：{e}",
            "Could not inspect the destination file: {e}"
        )),
    }
}

impl PdfDocument {
    #[cfg(test)]
    pub(crate) fn export_annotations<'a>(
        &self,
        path: &Path,
        highlights: &[Highlight],
        notes: &[Note],
        edits: &[NoteTextEdit],
        open_documents: impl Iterator<Item = &'a PdfDocument>,
    ) -> Result<(), String> {
        self.export_markup(path, highlights, notes, edits, &[], open_documents)
    }
    pub(crate) fn export_markup<'a>(
        &self,
        path: &Path,
        highlights: &[Highlight],
        notes: &[Note],
        edits: &[NoteTextEdit],
        graphics: &[super::graphics::Graphic],
        open_documents: impl Iterator<Item = &'a PdfDocument>,
    ) -> Result<(), String> {
        let path = std::path::absolute(path).map_err(|e| e.to_string())?;
        let original_target = destination(&path)?;
        for doc in open_documents {
            if crate::session::same_path(&path, &doc.path) {
                return Err(tr("请选择其他文件名，当前打开的 PDF 不能被覆盖").into());
            }
            if let Some(target) = &original_target {
                let source = doc
                    ._memory
                    ._file
                    .try_clone()
                    .and_then(Handle::from_file)
                    .map_err(|e| {
                        crate::tr_format!(
                            "无法检查源文件：{e}",
                            "Could not inspect the source file: {e}"
                        )
                    })?;
                if source == *target {
                    return Err(tr("目标与已打开的 PDF 指向同一文件，请选择其他文件名").into());
                }
            }
        }
        let parent = path.parent().ok_or(tr("目标文件路径无效"))?;
        let mut staged = NamedTempFile::new_in(parent).map_err(|e| {
            crate::tr_format!(
                "无法创建临时文件：{e}",
                "Could not create a temporary file: {e}"
            )
        })?;
        if highlights.is_empty() && notes.is_empty() && edits.is_empty() && graphics.is_empty() {
            let source = unsafe {
                std::slice::from_raw_parts(
                    self._memory.start.as_ptr().cast::<u8>(),
                    self._memory.len,
                )
            };
            staged.write_all(source).map_err(|e| {
                crate::tr_format!("写入 PDF 失败：{e}", "Could not write the PDF: {e}")
            })?;
        } else {
            if !self.can_annotate() {
                return Err(tr("此 PDF 的权限禁止添加批注").into());
            }
            self.write_annotation_copy(staged.as_file_mut(), highlights, notes, edits, graphics)?;
        }
        staged
            .as_file()
            .sync_all()
            .map_err(|e| crate::tr_format!("写入 PDF 失败：{e}", "Could not write the PDF: {e}"))?;
        if original_target != destination(&path)? {
            return Err(tr("保存期间目标文件已变化，请重新选择文件名").into());
        }
        let overwrite = original_target.is_some();
        drop(original_target);
        let result = if overwrite {
            staged.persist(&path)
        } else {
            staged.persist_noclobber(&path)
        };
        result.map(|_| ()).map_err(|e| {
            crate::tr_format!(
                "无法保存到 {}：{}",
                "Could not save to {}: {}",
                path.display(),
                e.error
            )
        })
    }

    fn write_annotation_copy(
        &self,
        file: &mut File,
        highlights: &[Highlight],
        notes: &[Note],
        edits: &[NoteTextEdit],
        graphics: &[super::graphics::Graphic],
    ) -> Result<(), String> {
        let api = &self.runtime.api;
        // The source might already have been renamed. Use the retained immutable
        // mapping, exactly as read by the live tab, and a separate PDFium document.
        let raw = unsafe {
            (api.FPDF_LoadMemDocument64)(
                self._memory.start.as_ptr(),
                self._memory.len,
                self.password.as_ref().map_or(ptr::null(), |s| s.as_ptr()),
            )
        };
        if raw.is_null() {
            return Err(tr("无法创建用于另存的 PDF 副本").into());
        }
        let copy = OwnedHandle {
            raw,
            close: api.FPDF_CloseDocument,
        };
        let page = |index: usize| {
            if index >= self.count {
                return Err(tr("批注页码超出范围").to_owned());
            }
            let raw = unsafe { (api.FPDF_LoadPage)(copy.raw, index as i32) };
            if raw.is_null() {
                return Err(crate::tr_format!(
                    "无法加载批注所在的第 {} 页",
                    "Could not load page {} for annotation",
                    index + 1
                ));
            }
            Ok(OwnedHandle {
                raw,
                close: api.FPDF_ClosePage,
            })
        };
        // Source indices refer to the original /Annots array on each page.
        for edit in edits {
            let target = page(edit.page)?;
            notes::update_note(api, target.raw, edit)?;
        }
        for highlight in highlights {
            if highlight.pages.is_empty() {
                return Err(tr("高亮缺少页面").into());
            }
            for (index, rects) in &highlight.pages {
                let page = page(*index)?;
                write_annotation(api, page.raw, rects, highlight.color, highlight.style)?;
            }
        }
        for note in notes {
            let target = page(note.page)?;
            notes::write_note(api, target.raw, self.page_size(note.page)?, note)?;
        }
        for mark in graphics {
            let target = page(mark.page)?;
            super::graphics::write(api, copy.raw, target.raw, mark)?;
        }
        let mut writer = PdfWriter {
            version: 1,
            write_block,
            file,
            error: None,
        };
        // FPDF_INCREMENTAL retains the source revision and its security handler.
        let saved = unsafe { (api.FPDF_SaveAsCopy)(copy.raw, &mut writer, 1) };
        if let Some(e) = writer.error {
            return Err(crate::tr_format!(
                "写入 PDF 失败：{e}",
                "Could not write the PDF: {e}"
            ));
        }
        if saved == 0 {
            return Err(tr("PDF 引擎未能保存批注").into());
        }
        Ok(())
    }
}

fn write_annotation(
    api: &Api,
    page: Raw,
    rects: &[SearchRect],
    color: [u8; 3],
    style: TextStyle,
) -> Result<(), String> {
    if rects.is_empty() {
        return Err(tr("高亮缺少选区").into());
    }
    let subtype = match style {
        TextStyle::Highlight => 9,
        TextStyle::Underline => 10,
        TextStyle::Strike => 12,
    };
    let raw = unsafe { (api.FPDFPage_CreateAnnot)(page, subtype) };
    if raw.is_null() {
        return Err(tr("无法创建高亮批注").into());
    }
    let annot = OwnedHandle {
        raw,
        close: api.FPDFPage_CloseAnnot,
    };
    let [r, g, b] = color.map(|v| f32::from(v) / 255.);
    let mut appearance = format!("q /GS gs {r:.5} {g:.5} {b:.5} rg\n");
    let mut bounds = [f32::MAX, f32::MIN, f32::MIN, f32::MAX];
    for rect in rects {
        if !(0.0 <= rect.left
            && rect.left < rect.right
            && rect.right <= 1.0
            && 0.0 <= rect.top
            && rect.top < rect.bottom
            && rect.bottom <= 1.0)
        {
            return Err(tr("高亮选区坐标无效").into());
        }
        let (x1, y1) = page_point(api, page, rect.left.into(), rect.top.into())?;
        let (x2, y2) = page_point(api, page, rect.right.into(), rect.bottom.into())?;
        let (left, top, right, bottom) = (
            x1.min(x2) as f32,
            y1.max(y2) as f32,
            x1.max(x2) as f32,
            y1.min(y2) as f32,
        );
        if left >= right || bottom >= top {
            return Err(tr("高亮选区面积为零").into());
        }
        bounds = [
            bounds[0].min(left),
            bounds[1].max(top),
            bounds[2].max(right),
            bounds[3].min(bottom),
        ];
        // Acrobat/PDFium text markup uses a Z, with the top edge first, in PDF user space.
        let quad = [left, top, right, top, left, bottom, right, bottom];
        if unsafe { (api.FPDFAnnot_AppendAttachmentPoints)(annot.raw, &quad) } == 0 {
            return Err(tr("无法保存高亮四边形").into());
        }
        if style != TextStyle::Highlight {
            let y = if style == TextStyle::Underline {
                rect.bottom - (rect.bottom - rect.top) * 0.07
            } else {
                (rect.bottom + rect.top) / 2.
            };
            let (ax, ay) = page_point(api, page, rect.left.into(), y.into())?;
            let (bx, by) = page_point(api, page, rect.right.into(), y.into())?;
            writeln!(
                appearance,
                "{r:.5} {g:.5} {b:.5} RG 0.85 w {ax:.5} {ay:.5} m {bx:.5} {by:.5} l S"
            )
            .unwrap();
        } else {
            writeln!(
                appearance,
                "{left:.5} {bottom:.5} {:.5} {:.5} re",
                right - left,
                top - bottom
            )
            .unwrap();
        }
    }
    appearance.push_str("f Q");
    let wide: Vec<u16> = appearance.encode_utf16().chain(Some(0)).collect();
    let [r, g, b] = color.map(u32::from);
    // SetAP uses the final Rect for its BBox and creates the /GS opacity resource from /CA.
    let ok = unsafe {
        (api.FPDFAnnot_SetFlags)(annot.raw, 4) != 0 // FPDF_ANNOT_FLAG_PRINT
            && (api.FPDFAnnot_SetRect)(annot.raw, &bounds) != 0
            && (api.FPDFAnnot_SetColor)(annot.raw, 0, r, g, b, if style==TextStyle::Highlight {u32::from(HIGHLIGHT_ALPHA)}else{255}) != 0
            && (api.FPDFAnnot_SetAP)(annot.raw, 0, wide.as_ptr()) != 0
    };
    if !ok {
        return Err(tr("无法写入高亮批注外观").into());
    }
    Ok(())
}

#[cfg(test)]
pub(super) fn check_export(engine: &super::PdfEngine, doc: &PdfDocument, source: &Path) {
    let dir = tempfile::tempdir().unwrap();
    let output = dir.path().join("批注.pdf");
    let alias = dir.path().join("source-alias.pdf");
    std::fs::hard_link(source, &alias).unwrap();
    let original = std::fs::read(source).unwrap();
    doc.export_annotations(&output, &[], &[], &[], std::iter::once(doc))
        .unwrap();
    assert_eq!(std::fs::read(&output).unwrap(), original);
    let pages = [(0, "sediment basin"), (1, "River River")].map(|(page, query)| {
        let mut hits = doc.search_page(page, query, 8, || false).unwrap().hits;
        (page, hits.remove(0).rects)
    });
    let highlight = Highlight {
        style: Default::default(),
        pages: pages.into(),
        color: [255, 195, 70],
    };
    let marks = std::slice::from_ref(&highlight);
    for target in [source, &alias] {
        assert!(
            doc.export_annotations(target, marks, &[], &[], std::iter::once(doc))
                .is_err()
        );
    }
    doc.export_annotations(&output, marks, &[], &[], std::iter::once(doc))
        .unwrap();
    let first_copy = std::fs::read(&output).unwrap();
    let invalid = Highlight {
        style: Default::default(),
        pages: vec![(12, vec![])],
        color: highlight.color,
    };
    assert!(
        doc.export_annotations(&output, &[invalid], &[], &[], std::iter::once(doc))
            .is_err()
    );
    assert_eq!(std::fs::read(&output).unwrap(), first_copy);
    // Repeat export over an approved destination, starting from the original revision each time.
    doc.export_annotations(&output, marks, &[], &[], std::iter::once(doc))
        .unwrap();
    let saved = engine.open(&output, None).unwrap();
    super::links::check_fixture_links(&saved);
    assert_eq!(saved.outline().entries.len(), doc.outline().entries.len());
    let read_only = engine.open(source, None).unwrap();
    for (page_index, rects) in &highlight.pages {
        let clean = read_only.render(*page_index, 400).unwrap();
        assert_eq!(doc.render(*page_index, 400).unwrap().bgra, clean.bgra);
        let marked = saved.render(*page_index, 400).unwrap();
        let mut changed_by_rect = vec![0; rects.len()];
        let mut outside = 0;
        for (i, (a, b)) in clean
            .bgra
            .chunks_exact(4)
            .zip(marked.bgra.chunks_exact(4))
            .enumerate()
        {
            if a == b {
                continue;
            }
            let x = (i % clean.width as usize) as f32 + 0.5;
            let y = (i / clean.width as usize) as f32 + 0.5;
            let found = rects.iter().position(|rect| {
                let (w, h) = (clean.width as f32, clean.height as f32);
                x >= rect.left * w - 1.
                    && x <= rect.right * w + 1.
                    && y >= rect.top * h - 1.
                    && y <= rect.bottom * h + 1.
            });
            if let Some(index) = found {
                if a[0] == 255 && b[2] > b[1] && b[1] > b[0] && b[0] > 90 {
                    changed_by_rect[index] += 1;
                }
            } else {
                outside += 1;
            }
        }
        assert!(
            changed_by_rect.iter().all(|n| *n > 15),
            "page {page_index}: {changed_by_rect:?}"
        );
        assert_eq!(outside, 0, "appearance leaked beyond text bounds");
    }
    drop(saved);
    // Two independent operations on the same page must both survive reloading its handle.
    let margin = Highlight {
        style: Default::default(),
        pages: vec![(
            0,
            vec![SearchRect {
                left: 0.85,
                top: 0.85,
                right: 0.95,
                bottom: 0.95,
            }],
        )],
        color: [30, 200, 100],
    };
    doc.export_annotations(
        &output,
        &[highlight, margin],
        &[],
        &[],
        std::iter::once(doc),
    )
    .unwrap();
    let two = engine.open(&output, None).unwrap();
    let combined = two.render(0, 200).unwrap();
    let offset = (90 * 200 + 180) * 4;
    let pixel = &combined.bgra[offset..offset + 4];
    assert!(pixel[1] > pixel[0] && pixel[0] > pixel[2]);
    // The earlier amber operation is still present alongside the green operation.
    assert!(
        combined
            .bgra
            .chunks_exact(4)
            .any(|p| p[2] > p[1] && p[1] > p[0])
    );
    drop(two);
    doc.export_annotations(&output, &[], &[], &[], std::iter::once(doc))
        .unwrap();
    assert_eq!(std::fs::read(&output).unwrap(), original);
    assert_eq!(std::fs::read(source).unwrap(), original);

    // One AES-128 blank page with distinct reader/owner passwords and
    // annotation permission cleared. Reopening the saved revision verifies
    // that both the password and the permission dictionary survived.
    let encrypted = dir.path().join("protected.pdf");
    std::fs::write(
        &encrypted,
        include_bytes!("fixtures/highlight-permissions.pdf"),
    )
    .unwrap();
    let restricted = engine.open(&encrypted, Some("reader")).unwrap();
    let owner = engine.open(&encrypted, Some("owner")).unwrap();
    let mark = Highlight {
        style: Default::default(),
        pages: vec![(
            0,
            vec![SearchRect {
                left: 0.1,
                top: 0.2,
                right: 0.6,
                bottom: 0.3,
            }],
        )],
        color: [255, 195, 70],
    };
    let target = dir.path().join("annotated-protected.pdf");
    let marks = std::slice::from_ref(&mark);
    let notes = [Note {
        page: 0,
        x: 0.72,
        y: 0.65,
        text: "加密测试".into(),
    }];
    let denied =
        restricted.export_annotations(&target, marks, &notes, &[], std::iter::once(&restricted));
    assert!(denied.unwrap_err().contains("权限") && !target.exists());
    owner
        .export_annotations(&target, marks, &notes, &[], std::iter::once(&owner))
        .unwrap();
    assert!(engine.open(&target, None).is_err());
    let restricted_copy = engine.open(&target, Some("reader")).unwrap();
    assert!(!restricted_copy.can_annotate());
    let rendered = restricted_copy.render(0, 100).unwrap();
    assert_eq!(rendered.notes.len(), 1);
    assert_eq!(rendered.notes[0].text, notes[0].text);
    assert!(!rendered.notes[0].editable);
    let pixel = &rendered.bgra[(25 * 100 + 35) * 4..][..4];
    assert!(pixel[0] < pixel[1] && pixel[1] < pixel[2]);
    let writable_copy = engine.open(&target, Some("owner")).unwrap();
    assert!(writable_copy.render(0, 100).unwrap().notes[0].editable);
}
