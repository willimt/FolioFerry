use super::{Api, OwnedHandle, PdfDocument, Raw, SearchRect, links::project, page_point};
use crate::i18n::tr;
use std::{ffi::CStr, ptr};

const TEXT_SUBTYPE: i32 = 1;
const OWNER_KEY: &CStr = c"PaperSailNoteVersion";
const LEGACY_OWNER_KEY: &CStr = c"FolioFerryNoteVersion";
pub(crate) const MAX_NOTE_UNITS: usize = 32_768;

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq)]
pub(crate) struct Note {
    pub page: usize,
    pub x: f32,
    pub y: f32,
    pub text: String,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq)]
pub(crate) struct NoteTextEdit {
    pub page: usize,
    pub index: usize,
    pub text: String,
}

#[derive(Clone, Debug)]
pub(crate) struct EmbeddedNote {
    pub index: usize,
    pub rect: SearchRect,
    pub text: String,
    pub editable: bool,
}

impl Note {
    /// Fractions of the displayed crop box, including its intrinsic rotation.
    pub fn rect(&self, (width, height): (f64, f64)) -> SearchRect {
        let side = 18_f64.min(width).min(height);
        let w = (side / width) as f32;
        let h = (side / height) as f32;
        let left = self.x.clamp(0., 1. - w);
        let top = self.y.clamp(0., 1. - h);
        SearchRect {
            left,
            top,
            right: left + w,
            bottom: top + h,
        }
    }
}

pub(super) fn string_value(api: &Api, annot: Raw, key: &CStr, max_units: usize) -> Option<String> {
    let bytes = unsafe { (api.FPDFAnnot_GetStringValue)(annot, key.as_ptr(), ptr::null_mut(), 0) };
    if bytes < 2 || bytes % 2 != 0 || bytes as usize / 2 > max_units + 1 {
        return None;
    }
    let mut buffer = vec![0u16; bytes as usize / 2];
    let written =
        unsafe { (api.FPDFAnnot_GetStringValue)(annot, key.as_ptr(), buffer.as_mut_ptr(), bytes) };
    if written != bytes || buffer.pop() != Some(0) {
        return None;
    }
    Some(String::from_utf16_lossy(&buffer))
}

fn write_contents(api: &Api, annot: Raw, text: &str) -> Result<(), String> {
    if text.trim().is_empty() || text.contains('\0') {
        return Err(tr("便签正文不能为空或包含空字符").into());
    }
    if text.encode_utf16().count() > MAX_NOTE_UNITS {
        return Err(tr("便签正文过长").into());
    }
    let wide: Vec<_> = text.encode_utf16().chain(Some(0)).collect();
    // FolioFerry checks its owner key before allowing changes to Contents.
    let ok = unsafe {
        (api.FPDFAnnot_SetStringValue)(annot, c"Contents".as_ptr(), wide.as_ptr()) != 0
            && [OWNER_KEY, LEGACY_OWNER_KEY].into_iter().all(|key| {
                (api.FPDFAnnot_SetStringValue)(annot, key.as_ptr(), [49u16, 0].as_ptr()) != 0
            })
    };
    if !ok {
        return Err(tr("无法保存便签正文").into());
    }
    Ok(())
}

fn editable(api: &Api, annot: Raw, flags: i32) -> bool {
    // ReadOnly, Locked or LockedContents must each prevent editing.
    flags & (64 | 128 | 512) == 0
        && [OWNER_KEY, LEGACY_OWNER_KEY, c"PaperRippleNoteVersion"]
            .into_iter()
            .any(|key| string_value(api, annot, key, 1).as_deref() == Some("1"))
}

impl PdfDocument {
    pub(super) fn page_notes(&self, page: Raw) -> Vec<EmbeddedNote> {
        let api = &self.runtime.api;
        let can_annotate = self.can_annotate();
        let count = unsafe { (api.FPDFPage_GetAnnotCount)(page) };
        (0..count)
            .filter_map(|index| {
                let raw = unsafe { (api.FPDFPage_GetAnnot)(page, index) };
                if raw.is_null() {
                    return None;
                }
                let annot = OwnedHandle {
                    raw,
                    close: api.FPDFPage_CloseAnnot,
                };
                if unsafe { (api.FPDFAnnot_GetSubtype)(annot.raw) } != TEXT_SUBTYPE {
                    return None;
                }
                let flags = unsafe { (api.FPDFAnnot_GetFlags)(annot.raw) };
                if flags & (2 | 32) != 0 {
                    return None;
                }
                let mut bounds = [0.; 4];
                if unsafe { (api.FPDFAnnot_GetRect)(annot.raw, &mut bounds) } == 0 {
                    return None;
                }
                let [x1, y1, x2, y2] = bounds;
                let (x1, y1, x2, y2) = (x1.min(x2), y1.max(y2), x1.max(x2), y1.min(y2));
                // PDFium draws NoRotate annotations upright around their PDF top-left.
                let (x2, y2) = if flags & 16 != 0 {
                    let (dx, dy) = (x2 - x1, y2 - y1);
                    match unsafe { (api.FPDFPage_GetRotation)(page) } {
                        1 => (x1 - dy, y1 + dx),
                        2 => (x1 - dx, y1 - dy),
                        3 => (x1 + dy, y1 - dx),
                        _ => (x2, y2),
                    }
                } else {
                    (x2, y2)
                };
                let [dx1, dy1] = project(api, page, x1, y1)?;
                let [dx2, dy2] = project(api, page, x2, y2)?;
                let rect = SearchRect {
                    left: dx1.min(dx2).max(0.),
                    top: dy1.min(dy2).max(0.),
                    right: dx1.max(dx2).min(1.),
                    bottom: dy1.max(dy2).min(1.),
                };
                if rect.left >= rect.right || rect.top >= rect.bottom {
                    return None;
                }
                // Third-party comments can be longer than the editor's input limit.
                let text = string_value(api, annot.raw, c"Contents", 512 * 1024);
                let editable = text.is_some() && can_annotate && editable(api, annot.raw, flags);
                Some(EmbeddedNote {
                    index: index as usize,
                    rect,
                    editable,
                    text: text.unwrap_or_else(|| tr("此便签正文过长或无法读取。").into()),
                })
            })
            .collect()
    }
}

pub(super) fn update_note(api: &Api, page: Raw, edit: &NoteTextEdit) -> Result<(), String> {
    let index = i32::try_from(edit.index).map_err(|_| tr("便签索引无效"))?;
    let raw = unsafe { (api.FPDFPage_GetAnnot)(page, index) };
    if raw.is_null() {
        return Err(tr("原便签已不存在").into());
    }
    let annot = OwnedHandle {
        raw,
        close: api.FPDFPage_CloseAnnot,
    };
    let flags = unsafe { (api.FPDFAnnot_GetFlags)(annot.raw) };
    if unsafe { (api.FPDFAnnot_GetSubtype)(annot.raw) } != TEXT_SUBTYPE
        || flags & (2 | 32) != 0
        || !editable(api, annot.raw, flags)
    {
        return Err(tr("此便签为只读").into());
    }
    write_contents(api, annot.raw, &edit.text)
}

pub(super) fn write_note(
    api: &Api,
    page: Raw,
    size: (f64, f64),
    note: &Note,
) -> Result<(), String> {
    if !(0.0..=1.0).contains(&note.x) || !(0.0..=1.0).contains(&note.y) {
        return Err(tr("便签坐标无效").into());
    }
    let rect = note.rect(size);
    let (x, y) = page_point(api, page, rect.left.into(), rect.top.into())?;
    let (right_x, right_y) = page_point(api, page, rect.right.into(), rect.top.into())?;
    let (down_x, down_y) = page_point(api, page, rect.left.into(), rect.bottom.into())?;
    let (a, b, c, d) = (right_x - x, right_y - y, down_x - x, down_y - y);
    let (end_x, end_y) = (x + a + c, y + b + d);
    let bounds = [
        x.min(end_x) as f32,
        y.max(end_y) as f32,
        x.max(end_x) as f32,
        y.min(end_y) as f32,
    ];
    let raw = unsafe { (api.FPDFPage_CreateAnnot)(page, TEXT_SUBTYPE) };
    if raw.is_null() {
        return Err(tr("无法创建便签批注").into());
    }
    let annot = OwnedHandle {
        raw,
        close: api.FPDFPage_CloseAnnot,
    };
    write_contents(api, annot.raw, &note.text)?;
    // Draw the folded paper in a unit square oriented the same way as the
    // display, even on a page with a rotated crop box.
    let appearance = format!(
        "q {a:.6} {b:.6} {c:.6} {d:.6} {x:.6} {y:.6} cm\n\
        0.98 0.84 0.43 rg 0.44 0.31 0.13 RG 0.055 w 1 j\n\
        0.06 0.06 m 0.68 0.06 l 0.94 0.32 l 0.94 0.94 l 0.06 0.94 l h B\n\
        0.68 0.06 m 0.68 0.32 l 0.94 0.32 l S\n\
        0.23 0.50 m 0.77 0.50 l 0.23 0.69 m 0.65 0.69 l S Q"
    );
    let wide: Vec<_> = appearance.encode_utf16().chain(Some(0)).collect();
    let ok = unsafe {
        (api.FPDFAnnot_SetFlags)(annot.raw, 4) != 0
            && (api.FPDFAnnot_SetRect)(annot.raw, &bounds) != 0
            && (api.FPDFAnnot_SetColor)(annot.raw, 0, 250, 214, 110, 255) != 0
            && (api.FPDFAnnot_SetAP)(annot.raw, 0, wide.as_ptr()) != 0
    };
    if !ok {
        return Err(tr("无法写入便签批注外观").into());
    }
    Ok(())
}

#[cfg(test)]
pub(super) fn set_test_string(api: &Api, annot: Raw, key: &CStr, text: &str) {
    let wide: Vec<_> = text.encode_utf16().chain(Some(0)).collect();
    assert_ne!(
        unsafe { (api.FPDFAnnot_SetStringValue)(annot, key.as_ptr(), wide.as_ptr()) },
        0
    );
}

#[cfg(test)]
pub(super) fn check_export(engine: &super::PdfEngine, doc: &PdfDocument, source: &std::path::Path) {
    let dir = tempfile::tempdir().unwrap();
    let first = dir.path().join("带便签.pdf");
    let second = dir.path().join("修改后的便签.pdf");
    let original = std::fs::read(source).unwrap();
    let existing = doc.render(0, 240).unwrap().notes;
    assert_eq!(
        existing.iter().map(|n| n.text.as_str()).collect::<Vec<_>>(),
        ["Original comment", "Locked"]
    );
    assert!(existing.iter().all(|n| !n.editable));
    let rotated = doc.render(1, 400).unwrap();
    let upright = rotated
        .notes
        .iter()
        .find(|n| n.text == "Always upright")
        .unwrap();
    assert!(
        upright.editable,
        "Notes created by the previous brand stay editable"
    );
    let cx = ((upright.rect.left + upright.rect.right) * 0.5 * rotated.width as f32) as usize;
    let cy = ((upright.rect.top + upright.rect.bottom) * 0.5 * rotated.height as f32) as usize;
    assert_eq!(
        &rotated.bgra[(cy * rotated.width as usize + cx) * 4..][..3],
        &[255, 0, 255]
    );
    for n in &existing {
        let edit = NoteTextEdit {
            page: 0,
            index: n.index,
            text: "禁止修改".into(),
        };
        assert!(
            doc.export_annotations(&first, &[], &[], &[edit], std::iter::once(doc))
                .is_err()
        );
        assert!(!first.exists());
    }
    let notes = vec![
        Note {
            page: 0,
            x: 0.71,
            y: 0.17,
            text: "工况 A：水位 2.8 米\n复核 🚀".into(),
        },
        Note {
            page: 1,
            x: 1.,
            y: 1.,
            text: "旋转页".into(),
        },
    ];
    let marks = [super::highlights::Highlight {
        style: Default::default(),
        color: [140, 210, 160],
        pages: vec![(
            1,
            vec![SearchRect {
                left: 0.1,
                top: 0.2,
                right: 0.3,
                bottom: 0.3,
            }],
        )],
    }];
    doc.export_annotations(&first, &marks, &notes, &[], std::iter::once(doc))
        .unwrap();
    let annotated = engine.open(&first, None).unwrap();
    let mut edits = Vec::new();
    for note in &notes {
        let raster = annotated.render(note.page, 400).unwrap();
        let saved = raster.notes.iter().find(|n| n.text == note.text).unwrap();
        assert!(saved.editable);
        let expected = note.rect(annotated.page_size(note.page).unwrap());
        for (actual, target) in [
            (saved.rect.left, expected.left),
            (saved.rect.top, expected.top),
            (saved.rect.right, expected.right),
            (saved.rect.bottom, expected.bottom),
        ] {
            assert!((actual - target).abs() < 0.0001, "{actual} != {target}");
        }
        let x = ((expected.left * 0.6 + expected.right * 0.4) * raster.width as f32) as usize;
        let y = ((expected.top * 0.6 + expected.bottom * 0.4) * raster.height as f32) as usize;
        let pixel = &raster.bgra[(y * raster.width as usize + x) * 4..][..3];
        assert!(
            pixel[0] < 160 && pixel[1] > 160 && pixel[2] > 200,
            "Missing note icon: {pixel:?}"
        );
        edits.push(NoteTextEdit {
            page: note.page,
            index: saved.index,
            text: format!("已处理\n{}", note.text),
        });
    }
    annotated
        .export_annotations(&second, &[], &[], &edits, std::iter::once(&annotated))
        .unwrap();
    let revised = engine.open(&second, None).unwrap();
    for edit in &edits {
        let before = annotated.render(edit.page, 240).unwrap();
        let after = revised.render(edit.page, 240).unwrap();
        assert_eq!(before.bgra, after.bgra);
        assert_eq!(before.notes.len(), after.notes.len());
        let found = after.notes.iter().find(|n| n.index == edit.index).unwrap();
        assert_eq!(found.text, edit.text);
    }
    let api = &revised.runtime.api;
    let old_copy = dir.path().join("folioferry-notes.pdf");
    for edit in &edits {
        let page = revised.page(edit.page).unwrap();
        let annot = OwnedHandle {
            raw: unsafe { (api.FPDFPage_GetAnnot)(page.raw, edit.index as i32) },
            close: api.FPDFPage_CloseAnnot,
        };
        assert!(!annot.raw.is_null());
        // The old editor requires its own owner key and writes standard Contents.
        for key in [c"PaperSailNoteVersion", c"FolioFerryNoteVersion"] {
            assert_eq!(string_value(api, annot.raw, key, 1).as_deref(), Some("1"));
        }
        set_test_string(api, annot.raw, c"Contents", "Revised by FolioFerry");
    }
    super::highlights::save_document(
        api,
        revised.handle.raw,
        &mut std::fs::File::create(&old_copy).unwrap(),
        true,
    )
    .unwrap();
    let reopened = engine.open(&old_copy, None).unwrap();
    for edit in &edits {
        let raster = reopened.render(edit.page, 240).unwrap();
        let note = raster.notes.iter().find(|n| n.index == edit.index).unwrap();
        assert!(note.editable);
        assert_eq!(note.text, "Revised by FolioFerry");
    }
    assert_eq!(std::fs::read(source).unwrap(), original);
}
