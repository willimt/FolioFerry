use crate::i18n::tr;
pub(crate) mod edits;
use super::*;
#[derive(Clone, Debug)]
pub(crate) struct Field {
    pub index: i32,
    pub name: String,
    pub caption: String,
    pub option: String,
    pub radio_unison: bool,
    pub kind: i32,
    pub multiline: bool,
    pub value: String,
    pub choices: Vec<String>,
    pub selected_choice: Option<usize>,
    pub readonly: bool,
}

// Older drafts stored the option's label as a plain string.
#[derive(Clone, Debug, PartialEq, serde::Deserialize, serde::Serialize)]
#[serde(untagged)]
pub(crate) enum FieldValue {
    Text(String),
    Choice { index: usize, label: String },
}

impl From<String> for FieldValue {
    fn from(text: String) -> Self {
        Self::Text(text)
    }
}

impl From<&str> for FieldValue {
    fn from(text: &str) -> Self {
        Self::Text(text.into())
    }
}

impl FieldValue {
    pub(crate) fn text(&self) -> &str {
        match self {
            Self::Text(value) => value,
            Self::Choice { label, .. } => label,
        }
    }

    fn choice_index(&self, field: &Field) -> Option<usize> {
        match self {
            Self::Choice { index, label } => field
                .choices
                .get(*index)
                .filter(|s| *s == label)
                .map(|_| *index),
            Self::Text(label) => {
                let mut matches = field
                    .choices
                    .iter()
                    .enumerate()
                    .filter(|(_, s)| *s == label);
                let (index, _) = matches.next()?;
                matches.next().is_none().then_some(index)
            }
        }
    }
}
/// Stable FPDF_FORMFILLINFO v1 through m_pJsPlatform, followed by client state.
/// Slots are function or data pointers on Windows x64. JavaScript is disabled.
#[repr(C)]
pub(in crate::pdf) struct FormInfo {
    version: i32,
    slots: [usize; 16],
    page: Raw,
    index: i32,
}
unsafe extern "C" fn get_page(info: *const FormInfo, _doc: Raw, id: i32) -> Raw {
    let info = unsafe { &*info };
    if id == info.index {
        info.page
    } else {
        ptr::null_mut()
    }
}
unsafe extern "C" fn current(info: *const FormInfo, _doc: Raw) -> Raw {
    unsafe { (*info).page }
}
struct FormPage<'a> {
    api: &'a Api,
    raw: Raw,
    page: Raw,
    _callbacks: Box<FormInfo>,
}
impl Drop for FormPage<'_> {
    fn drop(&mut self) {
        unsafe {
            (self.api.FORM_OnBeforeClosePage)(self.page, self.raw);
            (self.api.FPDFDOC_ExitFormFillEnvironment)(self.raw);
        }
    }
}
impl<'a> FormPage<'a> {
    fn open(doc: &'a PdfDocument, page: Raw, index: i32) -> Option<Self> {
        let api = &doc.runtime.api;
        let mut info = Box::new(FormInfo {
            version: 1,
            slots: [0; 16],
            page,
            index,
        });
        info.slots[8] = get_page as *const () as usize;
        info.slots[9] = current as *const () as usize;
        let raw = unsafe { (api.FPDFDOC_InitFormFillEnvironment)(doc.handle.raw, &mut *info) };
        if raw.is_null() {
            return None;
        }
        unsafe {
            (api.FORM_OnAfterLoadPage)(page, raw);
        }
        Some(Self {
            api,
            raw,
            page,
            _callbacks: info,
        })
    }
}
pub(in crate::pdf) fn draw(
    doc: &PdfDocument,
    page: Raw,
    index: usize,
    bmp: Raw,
    area: RasterRegion,
    flags: i32,
    collect_fields: bool,
) -> Vec<links::PageLink> {
    let api = &doc.runtime.api;
    if unsafe { (api.FPDF_GetFormType)(doc.handle.raw) } != 1 {
        return vec![];
    }
    let Some(env) = FormPage::open(doc, page, index as i32) else {
        return vec![];
    };
    unsafe {
        (api.FPDF_FFLDraw)(
            env.raw,
            bmp,
            page,
            -(area.x as i32),
            -(area.y as i32),
            area.page_width as i32,
            area.page_height as i32,
            0,
            flags,
        );
    }
    if !collect_fields {
        return vec![];
    }
    (0..unsafe { (api.FPDFPage_GetAnnotCount)(page) })
        .filter_map(|i| {
            let raw = unsafe { (api.FPDFPage_GetAnnot)(page, i) };
            if raw.is_null() {
                return None;
            }
            let a = OwnedHandle {
                raw,
                close: api.FPDFPage_CloseAnnot,
            };
            let mut rect = [0.; 4];
            unsafe {
                if (api.FPDFAnnot_GetSubtype)(a.raw) != 20
                    || (api.FPDFAnnot_GetFlags)(a.raw) & (1 | 2 | 32) != 0
                    || !(2..=6).contains(&(api.FPDFAnnot_GetFormFieldType)(env.raw, a.raw))
                    || (api.FPDFAnnot_GetRect)(a.raw, &mut rect) == 0
                {
                    return None;
                }
            }
            let [l, t, r, b] = rect;
            let [x0, y0] = links::project(api, page, l, t)?;
            let [x1, y1] = links::project(api, page, r, b)?;
            let region = links::LinkRegion::from_points([[x0, y0], [x1, y0], [x1, y1], [x0, y1]])?;
            Some(links::PageLink {
                regions: vec![region],
                target: links::LinkAction::FormField(i),
            })
        })
        .collect()
}
fn read_string(f: impl Fn(*mut u16, u32) -> u32) -> String {
    let bytes = f(ptr::null_mut(), 0);
    if bytes < 2 || bytes > 2 * 1024 * 1024 {
        return String::new();
    }
    let mut buf = vec![0u16; (bytes / 2) as usize];
    if f(buf.as_mut_ptr(), bytes) != bytes {
        return String::new();
    }
    if buf.last() == Some(&0) {
        buf.pop();
    }
    String::from_utf16_lossy(&buf)
}
fn get_field(env: &FormPage<'_>, ann: Raw, index: i32) -> Option<Field> {
    let api = env.api;
    let kind = unsafe { (api.FPDFAnnot_GetFormFieldType)(env.raw, ann) };
    if !(2..=6).contains(&kind) {
        return None;
    }
    let flags = unsafe { (api.FPDFAnnot_GetFormFieldFlags)(env.raw, ann) };
    let name = read_string(|p, n| unsafe { (api.FPDFAnnot_GetFormFieldName)(env.raw, ann, p, n) });
    let readonly = flags & 1 != 0 || flags & (1 << 13) != 0 || flags & (1 << 21) != 0;
    let choices: Vec<String> = if matches!(kind, 4 | 5) {
        (0..unsafe { (api.FPDFAnnot_GetOptionCount)(env.raw, ann) }.clamp(0, 8192))
            .map(|i| {
                read_string(|p, n| unsafe { (api.FPDFAnnot_GetOptionLabel)(env.raw, ann, i, p, n) })
            })
            .collect()
    } else {
        vec![]
    };
    let selected_choice = (0..choices.len())
        .find(|&i| unsafe { (api.FPDFAnnot_IsOptionSelected)(env.raw, ann, i as i32) != 0 });
    let value = match kind {
        2 | 3 => {
            if unsafe { (api.FPDFAnnot_IsChecked)(env.raw, ann) } != 0 {
                "✓".into()
            } else {
                "".into()
            }
        }
        _ if flags & (1 << 13) != 0 => "••••".into(),
        _ => read_string(|p, n| unsafe { (api.FPDFAnnot_GetFormFieldValue)(env.raw, ann, p, n) }),
    };
    let option = if matches!(kind, 2 | 3) {
        read_string(|p, n| unsafe { (api.FPDFAnnot_GetFormFieldExportValue)(env.raw, ann, p, n) })
    } else {
        String::new()
    };
    let caption = if kind != 3 || option.is_empty() {
        name.clone()
    } else {
        format!("{name} · {option}")
    };
    Some(Field {
        index,
        name,
        caption,
        option,
        radio_unison: flags & (1 << 25) != 0,
        kind,
        multiline: kind == 6 && flags & (1 << 12) != 0,
        value,
        choices,
        selected_choice,
        readonly,
    })
}
pub(super) fn fields(doc: &PdfDocument, index: usize) -> Result<Vec<Field>, String> {
    let pg = doc.page(index)?;
    let api = &doc.runtime.api;
    if unsafe { (api.FPDF_GetFormType)(doc.handle.raw) } != 1 {
        return Ok(vec![]);
    }
    let env = FormPage::open(doc, pg.raw, index as i32).ok_or(tr("表单不可用"))?;
    let may_fill = unsafe { (api.FPDF_GetDocPermissions)(doc.handle.raw) } & (256 | 32) != 0;
    let mut fields = Vec::new();
    for i in 0..unsafe { (api.FPDFPage_GetAnnotCount)(pg.raw) } {
        let raw = unsafe { (api.FPDFPage_GetAnnot)(pg.raw, i) };
        if raw.is_null() {
            continue;
        }
        let a = OwnedHandle {
            raw,
            close: api.FPDFPage_CloseAnnot,
        };
        if unsafe { (api.FPDFAnnot_GetSubtype)(a.raw) } == 20
            && let Some(mut f) = get_field(&env, a.raw, i)
        {
            f.readonly |= !may_fill;
            fields.push(f);
        }
    }
    Ok(fields)
}
pub(super) fn fill(
    doc: &PdfDocument,
    index: usize,
    updates: &[(i32, FieldValue)],
) -> Result<(), String> {
    let pg = doc.page(index)?;
    let api = &doc.runtime.api;
    let env = FormPage::open(doc, pg.raw, index as i32).ok_or(tr("表单不可用"))?;
    for (i, value) in updates {
        let raw = unsafe { (api.FPDFPage_GetAnnot)(pg.raw, *i) };
        if raw.is_null() {
            return Err(tr("表单字段不存在").into());
        }
        let a = OwnedHandle {
            raw,
            close: api.FPDFPage_CloseAnnot,
        };
        let f = get_field(&env, a.raw, *i)
            .filter(|f| !f.readonly)
            .ok_or(tr("表单字段只读或类型不支持"))?;
        let text = value.text();
        let choice = if matches!(f.kind, 4 | 5) {
            Some(value.choice_index(&f).ok_or_else(|| {
                crate::tr_format!(
                    "请重新选择字段 {} 的选项",
                    "Select an option again for field {}",
                    f.name
                )
            })?)
        } else {
            None
        };
        if text.encode_utf16().count() > 65535 || text.contains('\0') {
            return Err(tr("字段值无效或过长").into());
        }
        if choice.is_some() && choice == f.selected_choice
            || choice.is_none() && (f.value == text || (f.kind == 3 && text.is_empty()))
        {
            continue;
        }
        unsafe {
            if (api.FORM_SetFocusedAnnot)(env.raw, a.raw) == 0 {
                return Err(crate::tr_format!(
                    "无法激活字段 {}",
                    "Could not activate field {}",
                    f.name
                ));
            }
            match f.kind {
                2 | 3 => {
                    if (api.FORM_OnChar)(env.raw, pg.raw, 32, 0) == 0 {
                        return Err(tr("无法设置选项").into());
                    }
                }
                4 | 5 if let Some(choice) = choice => {
                    if (api.FORM_SetIndexSelected)(env.raw, pg.raw, choice as i32, 1) == 0 {
                        return Err(tr("无法设置表单选项").into());
                    }
                }
                6 => {
                    (api.FORM_SelectAllText)(env.raw, pg.raw);
                    let wide: Vec<u16> = text.encode_utf16().chain(Some(0)).collect();
                    (api.FORM_ReplaceSelection)(env.raw, pg.raw, wide.as_ptr());
                }
                _ => return Err(tr("请选择列表中的选项").into()),
            }
            (api.FORM_ForceToKillFocus)(env.raw);
        }
        let after = get_field(&env, a.raw, *i).ok_or(tr("无法读取更新后的字段"))?;
        if choice.is_some() && after.selected_choice != choice
            || matches!(f.kind, 2 | 3 | 6)
                && after.value.replace("\r\n", "\n").replace('\r', "\n")
                    != text.replace("\r\n", "\n").replace('\r', "\n")
        {
            return Err(crate::tr_format!(
                "字段 {} 未接受新值",
                "Field {} did not accept the new value",
                f.name
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
pub(super) fn check_duplicate_choice_labels(engine: &PdfEngine) {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("duplicate.pdf");
    let output = dir.path().join("filled.pdf");
    std::fs::write(&source, include_bytes!("../fixtures/duplicate-choice.pdf")).unwrap();
    let doc = engine.open(&source, None).unwrap();
    let original = fields(&doc, 0).unwrap();
    assert_eq!(original.len(), 2);
    let mut edits = edits::FormEdits::default();
    for field in &original {
        assert_eq!(field.choices, ["Other", "Other"]);
        assert_eq!(field.selected_choice, Some(0));
        assert_eq!(field.value, "A");
        edits.change(
            0,
            field,
            FieldValue::Choice {
                index: 1,
                label: "Other".into(),
            },
        );
        assert_eq!(edits.selected_choice(0, field), Some(1));
    }
    let draft = serde_json::to_vec(&edits.logical.into_values().collect::<Vec<_>>()).unwrap();
    let restored =
        edits::FormEdits::restore(1, Vec::new(), serde_json::from_slice(&draft).unwrap());
    doc.run_document_tool(
        Some(&source),
        Job::Fill {
            updates: restored.updates(),
            path: output.clone(),
        },
        std::iter::once(&doc),
        || false,
    )
    .unwrap();
    let filled = engine.open(&output, None).unwrap();
    for field in fields(&filled, 0).unwrap() {
        assert_eq!(field.selected_choice, Some(1), "{}", field.name);
        assert_eq!(field.value, "B", "{}", field.name);
    }
}
