use super::*;
use crate::i18n::tr;
use same_file::Handle;
use std::io;
use tempfile::NamedTempFile;
pub(crate) mod forms;
pub(crate) mod ocr;
mod outlines;
mod print;
use outlines::{OutputOutline, SourceOutline};

pub(crate) enum Job {
    Region {
        page: usize,
        bounds: [f64; 4],
    },
    Split {
        pages: Vec<usize>,
        folder: PathBuf,
    },
    Print {
        actual_size: bool,
        annotations: bool,
        title: String,
        owner: usize,
    },
    Image {
        page: usize,
        path: PathBuf,
    },
    Assemble {
        pages: Vec<usize>,
        rotation: i32,
        append: Vec<PathBuf>,
        path: PathBuf,
    },
    Fields {
        page: usize,
        legacy_pages: Vec<usize>,
    },
    Fill {
        updates: std::collections::BTreeMap<usize, Vec<(i32, forms::FieldValue)>>,
        path: PathBuf,
    },
}
pub(crate) enum Outcome {
    Clipboard(Vec<u8>),
    Done(String),
    Fields {
        current: Vec<forms::Field>,
        legacy: Vec<(usize, Vec<forms::Field>)>,
    },
    Text(String),
}

pub(crate) fn page_range(text: &str, count: usize) -> Result<Vec<usize>, String> {
    if count == 0 {
        return Err(tr("文档没有页面").into());
    }
    let parse = |s: &str| {
        s.trim()
            .parse::<usize>()
            .ok()
            .filter(|n| (1..=count).contains(n))
            .ok_or_else(|| {
                crate::tr_format!(
                    "页码应介于 1 和 {count} 之间",
                    "Enter a page number between 1 and {count}"
                )
            })
    };
    let mut result = Vec::new();
    for item in text.split([',', '，']) {
        if let Some((a, b)) = item.split_once('-') {
            let (a, b) = (parse(a)?, parse(b)?);
            if result.len() + a.abs_diff(b) + 1 > 100_000 {
                return Err(tr("页码范围过大").into());
            }
            if a <= b {
                result.extend((a..=b).map(|p| p - 1));
            } else {
                result.extend((b..=a).rev().map(|p| p - 1));
            }
        } else {
            result.push(parse(item)? - 1);
        }
        if result.len() > 100_000 {
            return Err(tr("页码范围过大").into());
        }
    }
    Ok(result)
}
fn existing(path: &Path) -> Result<Option<Handle>, String> {
    match Handle::from_path(path) {
        Ok(h) => Ok(Some(h)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.to_string()),
    }
}

fn open_handles<'a>(
    open: impl Iterator<Item = &'a PdfDocument>,
) -> Result<Vec<(PathBuf, Handle)>, String> {
    let mut protected = Vec::new();
    for d in open {
        let handle = d
            ._memory
            ._file
            .try_clone()
            .and_then(Handle::from_file)
            .map_err(|e| e.to_string())?;
        protected.push((d.path.clone(), handle));
    }
    Ok(protected)
}

struct OutputTarget {
    path: PathBuf,
    old: Option<Handle>,
}
impl OutputTarget {
    fn new(path: &Path, protected: &[(PathBuf, Handle)]) -> Result<Self, String> {
        let target = Self {
            path: path.to_owned(),
            old: existing(path)?,
        };
        target.check_open(protected)?;
        Ok(target)
    }
    fn check_open(&self, protected: &[(PathBuf, Handle)]) -> Result<(), String> {
        for (p, handle) in protected {
            if crate::session::same_path(p, &self.path) || self.old.as_ref() == Some(handle) {
                return Err(tr("输出文件与打开的文档或合并源文件相同，请选择新名称。").into());
            }
        }
        Ok(())
    }
    fn write(
        self,
        canceled: &impl Fn() -> bool,
        write: &mut dyn FnMut(&mut File) -> Result<(), String>,
    ) -> Result<Outcome, String> {
        let path = self.path.as_path();
        let old = self.old;
        let mut temp = NamedTempFile::new_in(path.parent().ok_or(tr("输出路径无效"))?)
            .map_err(|e| e.to_string())?;
        write(temp.as_file_mut())?;
        temp.as_file_mut().sync_all().map_err(|e| e.to_string())?;
        if canceled() {
            return Err(tr("操作已取消").into());
        }
        if existing(path)? != old {
            return Err(tr("输出目标已变化，请重新选择文件").into());
        }
        let replace = old.is_some();
        drop(old);
        if replace {
            temp.persist(path)
        } else {
            temp.persist_noclobber(path)
        }
        .map_err(|e| crate::tr_format!("保存失败：{}", "Could not save: {}", e.error))?;
        Ok(Outcome::Done(crate::tr_format!(
            "已保存：{}",
            "Saved to {}",
            path.display()
        )))
    }
}

impl PdfDocument {
    fn permission(&self, mask: u32, message: &str) -> Result<(), String> {
        if unsafe { (self.runtime.api.FPDF_GetDocPermissions)(self.handle.raw) } & mask == 0 {
            Err(message.into())
        } else {
            Ok(())
        }
    }
    fn safe_bitmap_width(&self, page: usize, long_edge: u32) -> Result<u32, String> {
        let (w, h) = self.page_size(page)?;
        Ok((long_edge as f64 * (w / h).min(1.)).round().max(1.) as u32)
    }

    pub(crate) fn run_document_tool<'a>(
        &self,
        snapshot: Option<&Path>,
        job: Job,
        open: impl Iterator<Item = &'a PdfDocument>,
        canceled: impl Fn() -> bool,
    ) -> Result<Outcome, String> {
        let engine = PdfEngine(self.runtime.clone());
        let source = snapshot
            .map(|p| engine.open(p, self.password.as_ref().and_then(|p| p.to_str().ok())))
            .transpose()?;
        let doc = source.as_ref().unwrap_or(self);
        let api = &doc.runtime.api;
        let mut protected = open_handles(open)?;
        if let Job::Assemble { append, .. } = &job {
            for p in append {
                protected.push((p.clone(), Handle::from_path(p).map_err(|e| e.to_string())?));
            }
        }
        let output = |path: &Path,
                      write: &mut dyn FnMut(&mut File) -> Result<(), String>|
         -> Result<Outcome, String> {
            OutputTarget::new(path, &protected)?.write(&canceled, write)
        };
        match job {
            Job::Split { pages, folder } => {
                doc.permission(8 | 1024, tr("文档权限禁止拆分页面"))?;
                if unsafe { (api.FPDF_GetSecurityHandlerRevision)(doc.handle.raw) } >= 0
                    || unsafe { (api.FPDF_GetFormType)(doc.handle.raw) } != 0
                {
                    return Err(tr("此文档包含加密或交互表单，逐页拆分会破坏相关数据。").into());
                }
                if pages.is_empty() || pages.iter().any(|&p| p >= doc.count) {
                    return Err(tr("拆分页码无效").into());
                }
                if folder.try_exists().map_err(|e| e.to_string())? {
                    return Err(tr("输出目录已存在，请选择其他目录。").into());
                }
                let dir = tempfile::tempdir_in(folder.parent().ok_or(tr("输出目录无效"))?)
                    .map_err(|e| e.to_string())?;
                let source_outline = SourceOutline::read(doc);
                for (order, &page) in pages.iter().enumerate() {
                    if canceled() {
                        return Err(tr("已取消拆分").into());
                    }
                    let raw = unsafe { (api.FPDF_CreateNewDocument)() };
                    if raw.is_null() {
                        return Err(tr("无法创建拆分副本").into());
                    }
                    let out = OwnedHandle {
                        raw,
                        close: api.FPDF_CloseDocument,
                    };
                    if unsafe {
                        (api.FPDF_ImportPagesByIndex)(out.raw, doc.handle.raw, &(page as i32), 1, 0)
                    } == 0
                    {
                        return Err(tr("无法提取页面").into());
                    }
                    let name = crate::tr_format!(
                        "{:04}-第{}页.pdf",
                        "{:04}-page-{}.pdf",
                        order + 1,
                        page + 1
                    );
                    let mut file = File::options()
                        .create_new(true)
                        .read(true)
                        .write(true)
                        .open(dir.path().join(name))
                        .map_err(|e| e.to_string())?;
                    let mut outline = OutputOutline::default();
                    outline.append(&source_outline, [page], 0);
                    outline.save(api, out.raw, &mut file)?;
                    file.sync_all().map_err(|e| e.to_string())?;
                }
                std::fs::rename(dir.path(), &folder).map_err(|e| e.to_string())?;
                Ok(Outcome::Done(crate::tr_format!(
                    "已拆分 {} 页至 {}",
                    "Pages extracted: {}. Destination: {}",
                    pages.len(),
                    folder.display()
                )))
            }
            Job::Print {
                actual_size,
                annotations,
                title,
                owner,
            } => {
                doc.permission(4, tr("文档权限不允许打印"))?;
                print::print(doc, &title, actual_size, annotations, owner, &canceled)
                    .map(Outcome::Done)
            }
            Job::Region { page, bounds } => {
                doc.permission(16, tr("文档权限不允许复制页面图片"))?;
                let image = doc.render(page, doc.safe_bitmap_width(page, 3200)?)?;
                let [x0, y0, x1, y1] = bounds;
                if !bounds
                    .iter()
                    .all(|v| v.is_finite() && (0.0..=1.0).contains(v))
                    || x0 >= x1
                    || y0 >= y1
                {
                    return Err(tr("请在同一页拖出截图区域").into());
                }
                let left = (x0 * f64::from(image.width)).floor() as u32;
                let right = (x1 * f64::from(image.width)).ceil() as u32;
                let top = (y0 * f64::from(image.height)).floor() as u32;
                let bottom = (y1 * f64::from(image.height)).ceil() as u32;
                let mut rgba = Vec::with_capacity(((right - left) * (bottom - top) * 4) as usize);
                for row in top..bottom {
                    let start = ((row * image.width + left) * 4) as usize;
                    let end = ((row * image.width + right) * 4) as usize;
                    for p in image.bgra[start..end].chunks_exact(4) {
                        rgba.extend_from_slice(&[p[2], p[1], p[0], p[3]]);
                    }
                }
                use image::ImageEncoder;
                let mut bytes = Vec::new();
                image::codecs::png::PngEncoder::new(&mut bytes)
                    .write_image(
                        &rgba,
                        right - left,
                        bottom - top,
                        image::ExtendedColorType::Rgba8,
                    )
                    .map_err(|e| e.to_string())?;
                Ok(Outcome::Clipboard(bytes))
            }
            Job::Image { page, path } => {
                doc.permission(16, tr("文档权限不允许导出页面图片"))?;
                output(&path, &mut |file| {
                    let image = doc.render(page, doc.safe_bitmap_width(page, 3200)?)?;
                    let mut rgba = image.bgra;
                    for p in rgba.chunks_exact_mut(4) {
                        p.swap(0, 2);
                    }
                    use image::ImageEncoder;
                    image::codecs::png::PngEncoder::new(file)
                        .write_image(
                            &rgba,
                            image.width,
                            image.height,
                            image::ExtendedColorType::Rgba8,
                        )
                        .map_err(|e| e.to_string())
                })
            }
            Job::Assemble {
                pages,
                rotation,
                append,
                path,
            } => {
                doc.permission(8 | 1024, tr("文档权限不允许整理页面"))?;
                if pages.is_empty() || pages.iter().any(|&p| p >= doc.count) {
                    return Err(tr("页码范围无效").into());
                }
                let rotate = |raw: Raw, index: usize| {
                    let pg = unsafe { (api.FPDF_LoadPage)(raw, index as i32) };
                    if pg.is_null() {
                        return Err(tr("无法旋转页面").to_string());
                    }
                    let pg = OwnedHandle {
                        raw: pg,
                        close: api.FPDF_ClosePage,
                    };
                    unsafe {
                        (api.FPDFPage_SetRotation)(
                            pg.raw,
                            ((api.FPDFPage_GetRotation)(pg.raw) + rotation).rem_euclid(4),
                        );
                    }
                    Ok(())
                };
                output(&path, &mut |file| {
                    // Identity order can preserve all catalog objects and encryption.
                    if append.is_empty()
                        && pages.iter().copied().eq(0..doc.count)
                        && source.is_some()
                    {
                        if rotation != 0 {
                            for &p in &pages {
                                rotate(doc.handle.raw, p)?;
                            }
                        }
                        return highlights::save_document(api, doc.handle.raw, file, true);
                    }
                    let raw = unsafe { (api.FPDF_CreateNewDocument)() };
                    if raw.is_null() {
                        return Err(tr("无法创建目标文档").into());
                    }
                    let dest = OwnedHandle {
                        raw,
                        close: api.FPDF_CloseDocument,
                    };
                    let import = |src: &Self,
                                  indices: Option<&[i32]>,
                                  pos: usize|
                     -> Result<(), String> {
                        src.permission(8 | 1024, tr("源文件权限禁止整理页面"))?;
                        if unsafe { (api.FPDF_GetSecurityHandlerRevision)(src.handle.raw) } >= 0 {
                            return Err(tr("此操作将重建文档，不能保留源文件的加密设置。").into());
                        }
                        if unsafe { (api.FPDF_GetFormType)(src.handle.raw) } != 0 {
                            return Err(
                                tr("此文档带交互表单，页面重排或合并可能破坏字段关系。").into()
                            );
                        }
                        let (ids, n) = indices
                            .map(|x| (x.as_ptr(), x.len()))
                            .unwrap_or((ptr::null(), 0));
                        if unsafe {
                            (api.FPDF_ImportPagesByIndex)(
                                dest.raw,
                                src.handle.raw,
                                ids,
                                n as u32,
                                pos as i32,
                            )
                        } == 0
                        {
                            return Err(tr("无法导入 PDF 页面").into());
                        }
                        Ok(())
                    };
                    let ids: Vec<i32> = pages.iter().map(|&p| p as i32).collect();
                    import(doc, Some(&ids), 0)?;
                    let mut outline = OutputOutline::default();
                    outline.append(&SourceOutline::read(doc), pages.iter().copied(), 0);
                    if rotation != 0 {
                        for i in 0..pages.len() {
                            rotate(dest.raw, i)?;
                        }
                    }
                    let mut count = pages.len();
                    for path in &append {
                        if canceled() {
                            return Err(tr("已取消").into());
                        }
                        let other = engine.open(path, None)?;
                        import(&other, None, count)?;
                        outline.append(&SourceOutline::read(&other), 0..other.count, count);
                        count += other.count;
                    }
                    outline.save(api, dest.raw, file)
                })
            }
            Job::Fields { page, legacy_pages } => {
                let current = forms::fields(doc, page)?;
                let mut legacy = Vec::new();
                for old_page in legacy_pages {
                    let fields = if page == old_page {
                        current.clone()
                    } else {
                        forms::fields(doc, old_page)?
                    };
                    legacy.push((old_page, fields));
                }
                Ok(Outcome::Fields { current, legacy })
            }
            Job::Fill { updates, path } => {
                if source.is_none() {
                    return Err(tr("缺少独立工作副本").into());
                }
                doc.permission(256 | 32, tr("文档权限不允许填写表单"))?;
                output(&path, &mut |file| {
                    for (&page, values) in &updates {
                        forms::fill(doc, page, values)?;
                    }
                    highlights::save_document(api, doc.handle.raw, file, true)
                })
            }
        }
    }
}

#[cfg(test)]
pub(super) fn check_workflows(engine: &PdfEngine, source: &PdfDocument) {
    forms::check_duplicate_choice_labels(engine);
    let tmp = tempfile::tempdir().unwrap();
    let run = |d: &PdfDocument, s: Option<&Path>, job: Job| {
        d.run_document_tool(s, job, std::iter::once(d), || false)
    };
    let out = tmp.path().join("pages.pdf");
    let pages = vec![1, 0, 0];
    run(
        source,
        None,
        Job::Assemble {
            pages,
            rotation: 1,
            append: vec![source.path.clone()],
            path: out.clone(),
        },
    )
    .unwrap();
    let assembled = engine.open(&out, None).unwrap();
    assert_eq!(assembled.count, 5);
    outlines::check_reordered_outline(&assembled);
    let split = tmp.path().join("single-pages");
    run(
        &assembled,
        None,
        Job::Split {
            pages: vec![2, 0],
            folder: split.clone(),
        },
    )
    .unwrap();
    let extracted = engine.open(&split.join("0002-第1页.pdf"), None).unwrap();
    outlines::check_extracted_outline(&extracted);
    assert_eq!(
        engine
            .open(&split.join("0001-第3页.pdf"), None)
            .unwrap()
            .count,
        1
    );
    assert_eq!(
        engine
            .open(&split.join("0002-第1页.pdf"), None)
            .unwrap()
            .page_size(0)
            .unwrap(),
        assembled.page_size(0).unwrap()
    );
    assert!(
        run(
            &assembled,
            None,
            Job::Split {
                pages: vec![0],
                folder: split
            }
        )
        .is_err()
    );
    let (w, h) = source.page_size(1).unwrap();
    assert_eq!(assembled.page_size(0).unwrap(), (h, w));
    let png = tmp.path().join("page.png");
    run(
        &assembled,
        None,
        Job::Image {
            page: 0,
            path: png.clone(),
        },
    )
    .unwrap();
    assert_eq!(&std::fs::read(png).unwrap()[..8], b"\x89PNG\r\n\x1a\n");
    let cropped = run(
        &assembled,
        None,
        Job::Region {
            page: 0,
            bounds: [0.25, 0.25, 0.75, 0.75],
        },
    )
    .unwrap();
    let Outcome::Clipboard(bytes) = cropped else {
        panic!("region image expected")
    };
    let region = image::load_from_memory(&bytes).unwrap();
    assert_eq!(region.width().max(region.height()), 1600);
    let fixture = include_bytes!("fixtures/document-tools.pdf");
    let src = tmp.path().join("form.pdf");
    std::fs::write(&src, fixture).unwrap();
    let d = engine.open(&src, None).unwrap();
    let fields = forms::fields(&d, 0).unwrap();
    assert_eq!(fields.len(), 5);
    let updates = fields
        .iter()
        .filter_map(|f| match f.name.as_str() {
            "Name" => Some((f.index, "测量 / River".into())),
            "Accept" => Some((f.index, "✓".into())),
            "Region" => Some((f.index, "East".into())),
            "Group" if f.value.is_empty() => Some((f.index, "✓".into())),
            _ => None,
        })
        .collect();
    let copy = tmp.path().join("filled.pdf");
    run(
        &d,
        Some(&src),
        Job::Fill {
            updates: [(0, updates)].into_iter().collect(),
            path: copy.clone(),
        },
    )
    .unwrap();
    let filled = engine.open(&copy, None).unwrap();
    let after = forms::fields(&filled, 0).unwrap();
    assert_eq!(after[0].value, "测量 / River");
    assert_eq!(after[1].value, "✓");
    assert_eq!(after[2].value, "East");
    assert!(after[3].value.is_empty() && after[4].value == "✓");
    assert_ne!(
        d.render(0, 600).unwrap().bgra,
        filled.render(0, 600).unwrap().bgra
    );
    assert_eq!(std::fs::read(&src).unwrap(), fixture);
    let shared_path = tmp.path().join("shared.pdf");
    std::fs::write(&shared_path, include_bytes!("fixtures/shared-form.pdf")).unwrap();
    let shared = engine.open(&shared_path, None).unwrap();
    let first = forms::fields(&shared, 0).unwrap().remove(0);
    let second = forms::fields(&shared, 1).unwrap().remove(0);
    assert_eq!(first.name, "SharedName");
    assert_eq!(second.name, first.name);
    let mut edits = forms::edits::FormEdits::default();
    edits.change(1, &second, "earlier".into());
    assert_eq!(edits.value(0, &first), "earlier");
    edits.change(0, &first, "final value".into());
    let saved = tmp.path().join("shared-filled.pdf");
    run(
        &shared,
        Some(&shared_path),
        Job::Fill {
            updates: edits.updates(),
            path: saved.clone(),
        },
    )
    .unwrap();
    let reopened = engine.open(&saved, None).unwrap();
    for page in 0..2 {
        assert_eq!(
            forms::fields(&reopened, page).unwrap()[0].value,
            "final value"
        );
        assert!(forms::fields(&shared, page).unwrap()[0].value.is_empty());
    }
    if std::env::var_os("PAPERRIPPLE_TEST_PRINT").is_some() {
        let output = tmp.path().join("virtual-printer.pdf");
        print::check_virtual(&filled, &output);
        let printed = engine.open(&output, None).unwrap();
        assert_eq!(printed.count, 1);
        let bits = printed.render(0, 700).unwrap();
        assert!(
            bits.bgra
                .chunks_exact(4)
                .filter(|p| p[0] < 100 && p[1] < 100 && p[2] < 100)
                .count()
                > 100
        );
    }
    ocr::check_mixed_pages(engine, &src);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ranges_preserve_order_duplicates_and_validate_every_page() {
        assert_eq!(page_range("3-1, 2，4", 4).unwrap(), [2, 1, 0, 1, 3]);
        assert!(page_range("1-5", 4).is_err());
        assert!(page_range("0", 4).is_err());
    }
}
