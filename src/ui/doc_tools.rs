use super::*;
pub(super) use crate::pdf::doc_tools::forms::edits::FormEdit;
use crate::pdf::doc_tools::forms::{
    FieldValue,
    edits::{FieldKey, FormEdits},
};
use crate::reader::Tool;
use crate::{
    find_input::FindInput,
    pdf::doc_tools::{Job, Outcome, forms::Field, page_range},
};
use std::path::Path;

#[derive(Default)]
pub(super) struct DocumentTools {
    visible: bool,
    busy: bool,
    task: Option<Task<()>>,
    pub(super) export: Option<Rc<()>>,
    panel: Panel,
    range: Option<Entity<FindInput>>,
    rotation: i32,
    append: Vec<PathBuf>,
    actual: bool,
    hide_annots: bool,
    edits: FormEdits,
    saved: FormEdits,
    fields: Vec<FieldRow>,
    field_page: usize,
    active_field: Option<(i32, AnyWindowHandle)>,
    text: String,
    status: String,
}
struct FieldRow {
    field: Field,
    input: Entity<FindInput>,
}
#[derive(Default, PartialEq)]
enum Panel {
    #[default]
    Actions,
    Organize,
    Forms,
    Ocr,
}
#[derive(Clone, Copy)]
enum Save {
    Image,
    Organize,
    Searchable,
}

fn working_directory() -> Result<tempfile::TempDir, String> {
    // A portable installation can run under a Windows profile with a stale TEMP.
    // Keep working copies in a unique, automatically removed profile directory.
    let profile = crate::preferences::data_dir().and_then(|p| {
        std::fs::create_dir_all(&p).map_err(|e| e.to_string())?;
        tempfile::Builder::new()
            .prefix("working-")
            .tempdir_in(p)
            .map_err(|e| e.to_string())
    });
    profile.or_else(|profile_error| {
        tempfile::tempdir().map_err(|e| format!("无法创建工作副本目录：{profile_error}；{e}"))
    })
}
#[link(name = "user32")]
unsafe extern "system" {
    fn GetActiveWindow() -> *mut std::ffi::c_void;
}

impl Reader {
    pub(super) fn cancel_document_tool(&mut self, cx: &mut Context<Self>) {
        self.tools.task = None;
        self.tools.export = None;
        self.tools.busy = false;
        self.tools.status = "已取消操作".into();
        self.message = self.tools.status.clone();
        cx.notify();
    }

    pub(super) fn forms_dirty(&self) -> bool {
        self.tools.edits != self.tools.saved
    }
    pub(super) fn has_form_changes(&self) -> bool {
        !self.tools.edits.is_empty()
    }
    pub(super) fn mark_forms_saved(&mut self) {
        self.tools.saved = self.tools.edits.clone();
    }
    pub(super) fn form_draft_snapshot(&self) -> (Vec<(usize, i32, String)>, Vec<FormEdit>) {
        (
            self.tools.edits.legacy.clone(),
            self.tools.edits.logical.values().cloned().collect(),
        )
    }
    pub(super) fn restore_form_draft(
        &mut self,
        legacy: Vec<(usize, i32, String)>,
        changes: Vec<FormEdit>,
    ) {
        self.tools.edits = FormEdits::restore(self.count, legacy, changes);
        self.tools.saved = FormEdits::default();
        self.tools.fields.clear();
    }

    fn form_input(&self, field: &Field, cx: &mut Context<Self>) -> Entity<FindInput> {
        let page = self.tools.field_page;
        let index = field.index;
        let text = self.tools.edits.value(page, field).to_owned();
        let input = cx.new(|cx| FindInput::note(text, cx));
        cx.subscribe(
            &input,
            move |r, input, _: &crate::find_input::QueryChanged, cx| {
                if r.tools.field_page == page
                    && let Some(row) = r
                        .tools
                        .fields
                        .iter()
                        .position(|f| f.field.index == index && f.input == input)
                {
                    let value = input.read(cx).value().to_owned();
                    r.edit_field(row, value.into(), cx);
                }
            },
        )
        .detach();
        input
    }
    fn edit_field(&mut self, row: usize, value: FieldValue, cx: &mut Context<Self>) {
        if self.saving_annotations() {
            return;
        }
        let page = self.tools.field_page;
        let field = &self.tools.fields[row].field;
        let key = FieldKey::new(page, field);
        self.tools.edits.change(page, field, value);
        for i in 0..self.tools.fields.len() {
            let other = &self.tools.fields[i];
            if FieldKey::new(page, &other.field) == key
                && other.input.read(cx).value() != self.tools.edits.value(page, &other.field)
            {
                self.tools.fields[i].input = self.form_input(&other.field, cx);
            }
        }
        cx.emit(TabRequest::AnnotationsChanged(self.annotations_dirty()));
        self.queue_draft(cx);
        cx.notify();
    }
    pub(super) fn export_with_forms(
        &self,
        path: PathBuf,
        highlights: Vec<crate::pdf::highlights::Highlight>,
        notes: Vec<crate::pdf::notes::Note>,
        edits: Vec<crate::pdf::notes::NoteTextEdit>,
        graphics: Vec<crate::pdf::graphics::Graphic>,
        cx: &mut Context<Self>,
    ) -> futures_channel::oneshot::Receiver<Result<(), String>> {
        if !self.has_form_changes() {
            return self.worker.export_markup(
                self.document_id,
                path,
                highlights,
                notes,
                edits,
                graphics,
            );
        }
        let (tx, rx) = futures_channel::oneshot::channel();
        let tmp = match working_directory() {
            Ok(d) => d,
            Err(e) => {
                let _ = tx.send(Err(e.to_string()));
                return rx;
            }
        };
        let staged = tmp.path().join("annotated.pdf");
        let pending = self.worker.export_markup(
            self.document_id,
            staged.clone(),
            highlights,
            notes,
            edits,
            graphics,
        );
        let updates = self.tools.edits.updates();
        cx.spawn(async move |this, cx| {
            let _tmp = tmp;
            let result = async {
                pending.await.map_err(|_| "文档已关闭".to_owned())??;
                let task = this
                    .update(cx, |r, _| {
                        r.worker.document_tool(
                            r.document_id,
                            Some(staged),
                            Job::Fill { updates, path },
                        )
                    })
                    .map_err(|e| e.to_string())?;
                task.await.map_err(|_| "文档工具已停止".to_owned())??;
                Ok(())
            }
            .await;
            let _ = tx.send(result);
        })
        .detach();
        rx
    }
    pub(super) fn open_doc_tools(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.count == 0 || self.saving_annotations() {
            return;
        }
        self.tools.visible = true;
        self.tools.panel = Panel::Actions;
        self.tools.status.clear();
        w.focus(&self.focus);
        cx.notify();
    }
    fn close_doc_tools(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.tools.visible = false;
        w.focus(&self.focus);
        cx.notify();
    }
    pub(super) fn doc_tools_key(
        &mut self,
        event: &KeyDownEvent,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let k = &event.keystroke;
        if !self.tools.visible {
            return false;
        }
        if k.key == "escape" && !k.modifiers.control {
            self.close_doc_tools(w, cx);
            cx.stop_propagation();
            return true;
        }
        // The text controls receive native character/IME input. Keep navigation
        // shortcuts from flipping the underlying PDF while the tool has focus.
        !k.modifiers.control || !matches!(k.key.as_str(), "tab" | "w" | "o" | "s")
    }
    pub(super) fn export_page_image(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.tool_save_picker(Save::Image, window, cx)
    }
    pub(super) fn ocr_page(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        if self.count == 0 || self.tools.busy {
            return;
        }
        self.tools.visible = true;
        self.tools.panel = Panel::Ocr;
        self.tools.text.clear();
        self.run_tool(Tool::Recognize(self.page), false, cx);
    }
    pub(super) fn print_document(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        if self.count == 0 || self.tools.busy {
            return;
        }
        let title = self
            .path
            .as_ref()
            .and_then(|p| p.file_name())
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "PaperRipple".into());
        self.run_tool(
            Job::Print {
                actual_size: self.tools.actual,
                annotations: !self.tools.hide_annots,
                title,
                owner: unsafe { GetActiveWindow() } as usize,
            },
            true,
            cx,
        );
    }
    fn organize(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.tools.visible = true;
        self.tools.panel = Panel::Organize;
        self.tools.status.clear();
        if self.tools.range.is_none() {
            self.tools.range = Some(cx.new(|cx| FindInput::note(format!("1-{}", self.count), cx)));
        }
        cx.notify();
    }
    fn forms(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.show_form_fields(self.page, None, w, cx);
    }
    pub(super) fn open_form_widget(
        &mut self,
        page: usize,
        index: i32,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.show_form_fields(page, Some(index), w, cx);
    }
    fn show_form_fields(
        &mut self,
        page: usize,
        index: Option<i32>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.tools.busy || self.saving_annotations() {
            return;
        }
        self.tools.active_field = index.map(|i| (i, w.window_handle()));
        self.tools.panel = Panel::Forms;
        self.tools.visible = true;
        if self.tools.fields.is_empty() || self.tools.field_page != page {
            self.tools.field_page = page;
            self.tools.fields.clear();
            let mut legacy_pages: Vec<_> = self.tools.edits.legacy.iter().map(|v| v.0).collect();
            legacy_pages.extend(self.tools.saved.legacy.iter().map(|v| v.0));
            legacy_pages.sort_unstable();
            legacy_pages.dedup();
            self.run_tool(Job::Fields { page, legacy_pages }, false, cx);
        } else {
            if let Some(focus) = self.clicked_field_focus(cx) {
                w.focus(&focus);
            }
            cx.notify();
        }
    }
    fn clicked_field_focus(&self, cx: &App) -> Option<FocusHandle> {
        let (i, _) = self.tools.active_field?;
        self.tools
            .fields
            .iter()
            .find(|r| r.field.index == i && r.field.kind == 6 && !r.field.readonly)
            .map(|r| r.input.focus_handle(cx))
    }
    fn pick_append(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        let picker = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: Some("追加 PDF".into()),
        });
        cx.spawn(async move |this, cx| {
            let result = picker.await;
            let _ = this.update(cx, |r, cx| {
                match result {
                    Ok(Ok(Some(files))) => r.tools.append.extend(files),
                    Ok(Ok(None)) => {}
                    _ => r.tools.status = "未能打开文件选择器".into(),
                }
                cx.notify();
            });
        })
        .detach();
    }
    fn split_pages(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(range) = self.tools.range.as_ref() else {
            return;
        };
        let pages = match page_range(range.read(cx).value(), self.count) {
            Ok(p) => p,
            Err(e) => {
                self.tools.status = e;
                cx.notify();
                return;
            }
        };
        let name = format!(
            "{}-拆分",
            self.path
                .as_ref()
                .and_then(|p| p.file_stem())
                .unwrap_or_default()
                .to_string_lossy()
        );
        window.focus(&self.focus);
        let picker = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("选择新建拆分子目录的位置".into()),
        });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(folders))) = picker.await
                && let Some(parent) = folders.first()
            {
                let _ = this.update(cx, |r, cx| {
                    r.run_tool(
                        Job::Split {
                            pages,
                            folder: parent.join(name),
                        },
                        true,
                        cx,
                    )
                });
            }
        })
        .detach();
    }
    fn tool_save_picker(&mut self, kind: Save, window: &mut Window, cx: &mut Context<Self>) {
        if self.tools.busy || self.count == 0 {
            return;
        }
        let Some(src) = self.path.as_ref() else {
            return;
        };
        let suffix = match kind {
            Save::Image => format!("-第{}页.png", self.page + 1),
            Save::Organize => "-整理.pdf".into(),
            Save::Searchable => "-可搜索.pdf".into(),
        };
        let name = format!(
            "{}{suffix}",
            src.file_stem().unwrap_or_default().to_string_lossy()
        );
        // The tool button leaves the focus tree when the export starts.
        window.focus(&self.focus);
        let picker = cx.prompt_for_new_path(src.parent().unwrap_or(Path::new(".")), Some(&name));
        self.tools.busy = true;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = picker.await;
            let _ = this.update(cx, |r, cx| {
                r.tools.busy = false;
                let ext = if matches!(kind, Save::Image) {
                    "png"
                } else {
                    "pdf"
                };
                let path = match result {
                    Ok(Ok(Some(p))) => p,
                    Ok(Ok(None)) => {
                        cx.notify();
                        return;
                    }
                    _ => {
                        r.tools.status = "无法打开保存对话框".into();
                        cx.notify();
                        return;
                    }
                };
                let job = (|| {
                    let mut path = path;
                    if path.extension().is_none() {
                        path.set_extension(ext);
                        if path.exists() {
                            return Err("补全扩展名后目标文件已存在，请在对话框中选择完整文件名。"
                                .to_owned());
                        }
                    }
                    if !path
                        .extension()
                        .is_some_and(|s| s.eq_ignore_ascii_case(ext))
                    {
                        return Err(format!("请选择 .{ext} 文件名"));
                    }
                    Ok(match kind {
                        Save::Image => Tool::Document(Job::Image { page: r.page, path }),
                        Save::Searchable => Tool::Searchable(path),
                        Save::Organize => Tool::Document(Job::Assemble {
                            pages: page_range(
                                r.tools.range.as_ref().ok_or("缺少页码")?.read(cx).value(),
                                r.count,
                            )?,
                            rotation: r.tools.rotation,
                            append: r.tools.append.clone(),
                            path,
                        }),
                    })
                })();
                match job {
                    Ok(j) => r.run_tool(j, true, cx),
                    Err(e) => {
                        r.tools.status = e.clone();
                        r.message = e;
                        cx.notify();
                    }
                }
            });
        })
        .detach();
    }
    pub(super) fn run_tool(&mut self, job: impl Into<Tool>, copy: bool, cx: &mut Context<Self>) {
        let job = job.into();
        if self.tools.busy || self.saving_annotations() {
            return;
        }
        let needs_snapshot = copy
            && (matches!(
                job,
                Tool::Document(Job::Assemble { .. }) | Tool::Searchable(_)
            ) || self.annotations.has_annotations()
                || self.note_draft_dirty()
                || self.has_form_changes());
        let dir = if needs_snapshot {
            match working_directory() {
                Ok(d) => Some(d),
                Err(e) => {
                    self.message = e.to_string();
                    cx.notify();
                    return;
                }
            }
        } else {
            None
        };
        let path = dir.as_ref().map(|d| d.path().join("working.pdf"));
        let snapshot = path.clone().map(|p| self.export_working_copy(p, cx));
        self.tools.export = matches!(
            job,
            Tool::Searchable(_)
                | Tool::Document(
                    Job::Image { .. } | Job::Split { .. } | Job::Assemble { .. } | Job::Fill { .. }
                )
        )
        .then(|| Rc::new(()));
        self.tools.busy = true;
        self.tools.status = "正在处理…".into();
        self.message = self.tools.status.clone();
        cx.notify();
        self.tools.task = Some(cx.spawn(async move |this, cx| {
            let _dir = dir;
            let outcome = async {
                if let Some(snapshot) = snapshot {
                    snapshot.await.map_err(|_| "文档已关闭".to_owned())??;
                }
                let task = this
                    .update(cx, |r, _| r.worker.document_tool(r.document_id, path, job))
                    .map_err(|e| e.to_string())?;
                task.await.map_err(|_| "文档工具已停止".to_owned())?
            }
            .await;
            let _ = this.update(cx, |r, cx| {
                r.tools.busy = false;
                r.tools.task = None;
                r.tools.export = None;
                match outcome {
                    Ok(Outcome::Done(s)) => {
                        r.tools.status = s;
                    }
                    Ok(Outcome::Fields {
                        current: fields,
                        legacy,
                    }) => {
                        r.tools.edits.migrate(&legacy);
                        r.tools.saved.migrate(&legacy);
                        r.tools.status = if fields.is_empty() {
                            "本页没有可填写的标准表单字段。".into()
                        } else {
                            String::new()
                        };
                        r.tools.fields = fields
                            .into_iter()
                            .map(|field| FieldRow {
                                input: r.form_input(&field, cx),
                                field,
                            })
                            .collect();
                        if r.tools.visible
                            && r.tools.panel == Panel::Forms
                            && r.workspace
                                .upgrade()
                                .is_some_and(|ws| ws.read(cx).is_active_tab(cx.entity_id()))
                            && let Some((_, win)) = r.tools.active_field
                            && let Some(focus) = r.clicked_field_focus(cx)
                        {
                            cx.defer(move |cx| {
                                let _ = win.update(cx, |_, w, _| w.focus(&focus));
                            });
                        }
                    }
                    Ok(Outcome::Clipboard(bytes)) => {
                        cx.write_to_clipboard(ClipboardItem::new_image(&gpui::Image::from_bytes(
                            ImageFormat::Png,
                            bytes,
                        )));
                        r.tools.status = "区域截图已复制。".into();
                    }
                    Ok(Outcome::Text(s)) => {
                        r.tools.status = if s.is_empty() {
                            "本页未识别到文字。".into()
                        } else {
                            String::new()
                        };
                        r.tools.text = s;
                    }
                    Err(e) => {
                        r.tools.status = e;
                    }
                }
                r.message = r.tools.status.clone();
                cx.notify();
            });
        }));
    }

    pub(super) fn doc_tools_panel(
        &self,
        c: Colors,
        window: &Window,
        cx: &Context<Self>,
    ) -> Option<Div> {
        if !self.tools.visible {
            return None;
        }
        let max_width = if self.tools.panel == Panel::Actions {
            308.
        } else {
            452.
        };
        let width = (f32::from(window.viewport_size().width) - 30.).clamp(220., max_width);
        let button = |id, label, f: fn(&mut Self, &mut Window, &mut Context<Self>)| {
            self.button(id, label, c, false, f, cx).justify_start()
        };
        let mut body = div()
            .id("tools-scroll")
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap_2()
            .py_2()
            .max_h(px(
                (f32::from(window.viewport_size().height) - 195.).max(140.)
            ));
        let back = button("tools-back", "返回工具", Self::open_doc_tools);
        if self.tools.busy || self.saving_annotations() {
            body = body.child("正在处理…");
            if self.tools.task.is_some() {
                body = body.child(button(
                    "cancel-document-tool",
                    "取消操作",
                    |r, _, cx| r.cancel_document_tool(cx),
                ));
            }
        } else {
            match self.tools.panel {
                Panel::Actions => {
                    body = body
                        .gap(px(2.))
                        .child(button("tool-properties", "文档属性", |r, w, cx| {
                            r.close_doc_tools(w, cx);
                            r.show_properties(w, cx);
                        }))
                        .child(button("tool-print", "打印…", Self::print_document))
                        .child(
                            div()
                                .flex()
                                .gap_1()
                                .child(self.button(
                                    "print-scale",
                                    if self.tools.actual {
                                        "原始尺寸  ⌄"
                                    } else {
                                        "适合纸张  ⌄"
                                    },
                                    c,
                                    false,
                                    |r, _, cx| {
                                        r.tools.actual = !r.tools.actual;
                                        cx.notify();
                                    },
                                    cx,
                                ))
                                .child(self.button(
                                    "print-annots",
                                    if self.tools.hide_annots {
                                        "□  打印批注"
                                    } else {
                                        "✓  打印批注"
                                    },
                                    c,
                                    !self.tools.hide_annots,
                                    |r, _, cx| {
                                        r.tools.hide_annots = !r.tools.hide_annots;
                                        cx.notify();
                                    },
                                    cx,
                                )),
                        )
                        .child(button(
                            "tool-image",
                            "当前页导出为 PNG…",
                            Self::export_page_image,
                        ))
                        .child(button(
                            "tool-organize",
                            "提取、重排、旋转与合并…",
                            Self::organize,
                        ))
                        .child(button("tool-form", "填写本页表单…", Self::forms))
                        .child(button("tool-ocr", "识别本页文字", Self::ocr_page))
                        .child(button(
                            "tool-searchable",
                            "扫描文档另存为可搜索 PDF…",
                            |r, w, cx| r.tool_save_picker(Save::Searchable, w, cx),
                        ));
                }
                Panel::Organize => {
                    body = body.child("输出页序").child(
                        div()
                            .text_xs()
                            .text_color(c.muted)
                            .child("用逗号分隔页码或范围，如 3,1-2,6-4。省略的页将从副本中移除。"),
                    );
                    if let Some(input) = &self.tools.range {
                        body = body.child(
                            div()
                                .h(px(45.))
                                .border_1()
                                .border_color(c.line)
                                .child(input.clone()),
                        );
                    }
                    body = body.child(self.button(
                        "page-rotate",
                        ["保持方向", "顺时针 90°", "旋转 180°", "逆时针 90°"]
                            [self.tools.rotation as usize],
                        c,
                        false,
                        |r, _, cx| {
                            r.tools.rotation = (r.tools.rotation + 1) % 4;
                            cx.notify();
                        },
                        cx,
                    ));
                    body = body.child(button("page-append", "追加其他 PDF…", Self::pick_append));
                    for p in &self.tools.append {
                        body = body.child(
                            div().text_xs().child(
                                p.file_name()
                                    .unwrap_or_default()
                                    .to_string_lossy()
                                    .into_owned(),
                            ),
                        );
                    }
                    if !self.tools.append.is_empty() {
                        body =
                            body.child(button("clear-append", "清空追加列表", |r, _, cx| {
                                r.tools.append.clear();
                                cx.notify();
                            }));
                    }
                    body = body
                        .child(div().text_xs().text_color(c.muted).child(
                            "提取与重排生成按页复制的新 PDF；文档级目录、附件等不随页面复制。",
                        ))
                        .child(button(
                            "save-organize",
                            "保存整理副本…",
                            |r, w, cx| r.tool_save_picker(Save::Organize, w, cx),
                        ))
                        .child(button(
                            "split-per-page",
                            "逐页拆分到目录…",
                            Self::split_pages,
                        ))
                        .child(back);
                }
                Panel::Ocr => {
                    body = body.child(div().text_sm().child(self.tools.text.clone()));
                    if !self.tools.text.is_empty() {
                        body = body.child(button("copy-ocr", "复制识别文字", |r, _, cx| {
                            cx.write_to_clipboard(ClipboardItem::new_string(r.tools.text.clone()));
                        }));
                    }
                    body = body.child(back);
                }
                Panel::Forms => {
                    body = body.child(format!("第 {} 页表单", self.tools.field_page + 1));
                    for (idx, row) in self.tools.fields.iter().enumerate() {
                        let f = &row.field;
                        if self.tools.active_field.is_some_and(|(i, _)| i != f.index) {
                            continue;
                        }
                        let name = if f.caption.is_empty() {
                            format!("字段 {}", idx + 1)
                        } else {
                            f.caption.clone()
                        };
                        body = body.child(div().text_xs().text_color(c.muted).child(name));
                        if f.readonly {
                            body = body.child(row.input.read(cx).value().to_owned());
                            continue;
                        }
                        let index = idx;
                        if matches!(f.kind, 2 | 3 | 4 | 5) {
                            let value = row.input.read(cx).value();
                            let choices = if f.kind == 3 {
                                vec!["✓".into()]
                            } else if f.kind == 2 {
                                vec!["✓".into(), String::new()]
                            } else {
                                f.choices.clone()
                            };
                            let mut opts = div().flex().flex_wrap().gap_1();
                            let indexed = matches!(f.kind, 4 | 5);
                            let selected_choice =
                                self.tools.edits.selected_choice(self.tools.field_page, f);
                            for (j, choice) in choices.into_iter().enumerate() {
                                let selected = if indexed {
                                    selected_choice == Some(j)
                                } else {
                                    value == choice
                                };
                                let label = if choice.is_empty() {
                                    "未选".to_owned()
                                } else {
                                    choice.clone()
                                };
                                opts = opts.child(
                                    div()
                                        .id(("form-option", (idx as u64) << 32 | j as u64))
                                        .px_2()
                                        .py_1()
                                        .rounded_sm()
                                        .border_1()
                                        .border_color(if selected { c.accent } else { c.line })
                                        .cursor_pointer()
                                        .child(label)
                                        .on_click(cx.listener(move |r, _, _, cx| {
                                            let value = if indexed {
                                                FieldValue::Choice {
                                                    index: j,
                                                    label: choice.clone(),
                                                }
                                            } else {
                                                FieldValue::Text(choice.clone())
                                            };
                                            r.edit_field(index, value, cx);
                                        })),
                                );
                            }
                            body = body.child(opts);
                        } else {
                            body = body.child(
                                div()
                                    .h(px(50.))
                                    .border_1()
                                    .border_color(c.line)
                                    .p_1()
                                    .child(row.input.clone()),
                            );
                        }
                    }
                    if !self.tools.fields.is_empty() {
                        body = body
                            .child(button("save-form", "保存填写副本…", |r, w, cx| {
                                r.save_annotations(w, cx);
                            }))
                            .child(button(
                                "discard-form",
                                if self.tools.active_field.is_some() {
                                    "还原此字段"
                                } else {
                                    "还原本页字段"
                                },
                                |r, w, cx| {
                                    if r.saving_annotations() {
                                        return;
                                    }
                                    let page = r.tools.field_page;
                                    let field = r.tools.active_field.map(|(i, _)| i);
                                    for row in &r.tools.fields {
                                        if field.is_none_or(|id| id == row.field.index) {
                                            r.tools
                                                .edits
                                                .logical
                                                .remove(&FieldKey::new(page, &row.field));
                                        }
                                    }
                                    r.tools.fields.clear();
                                    cx.emit(TabRequest::AnnotationsChanged(r.annotations_dirty()));
                                    r.queue_draft(cx);
                                    r.show_form_fields(page, field, w, cx);
                                },
                            ));
                    }
                    if self.tools.active_field.is_some() {
                        body = body.child(button(
                            "all-form-fields",
                            "查看本页所有字段",
                            |r, _, cx| {
                                r.tools.active_field = None;
                                cx.notify();
                            },
                        ));
                    }
                    body = body.child(back);
                }
            }
        }
        let status = if self.tools.busy {
            ""
        } else {
            &self.tools.status
        };
        Some(
            div()
                .absolute()
                .top(px(76.))
                .right(px(10.))
                .w(px(width))
                .p_3()
                .bg(c.panel)
                .border_1()
                .border_color(c.line)
                .rounded_md()
                .shadow_lg()
                .occlude()
                .flex()
                .flex_col()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .child(div().flex_1().child("文档工具"))
                        .child(button("close-doc-tools", "关闭", Self::close_doc_tools)),
                )
                .child(body)
                .child(div().text_xs().text_color(c.muted).child(status.to_owned())),
        )
    }
}
