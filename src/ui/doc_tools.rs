use super::*;
use crate::i18n::tr;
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

mod panel;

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
    loading_fields: bool,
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
    Properties,
    Print,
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
        tempfile::tempdir().map_err(|e| {
            crate::tr_format!(
                "无法创建工作副本目录：{profile_error}；{e}",
                "Could not create a working folder: {profile_error}; {e}"
            )
        })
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
        self.tools.loading_fields = false;
        self.tools.status = tr("已取消操作").into();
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
        let input = cx.new(|cx| {
            if field.multiline {
                FindInput::multiline(text, "", cx)
            } else {
                FindInput::field(text, "", false, cx)
            }
        });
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
                pending.await.map_err(|_| tr("文档已关闭").to_owned())??;
                let task = this
                    .update(cx, |r, _| {
                        r.worker.document_tool(
                            r.document_id,
                            Some(staged),
                            Job::Fill { updates, path },
                        )
                    })
                    .map_err(|e| e.to_string())?;
                task.await.map_err(|_| tr("文档工具已停止").to_owned())??;
                Ok(())
            }
            .await;
            let _ = tx.send(result);
        })
        .detach();
        rx
    }
    pub(super) fn prepare_tool_panel(&mut self, cx: &mut Context<Self>) -> bool {
        if (self.saving_annotations() && self.note_draft_dirty()) || !self.apply_note_draft(cx) {
            return false;
        }
        self.notes = Default::default();
        self.recent_open = false;
        self.markup.close_panel();
        self.stop_drawing();
        self.cancel_page_interaction();
        true
    }
    pub(super) fn open_doc_tools(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.count == 0 || !self.prepare_tool_panel(cx) {
            return;
        }
        if !self.tools.busy {
            self.tools.panel = Panel::Actions;
            self.tools.status.clear();
        }
        self.tools.visible = true;
        w.focus(&self.focus);
        cx.notify();
    }
    pub(super) fn doc_tools_visible(&self) -> bool {
        self.tools.visible
    }
    pub(super) fn toggle_doc_tools(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.tools.visible {
            self.close_doc_tools(w, cx);
        } else {
            self.open_doc_tools(w, cx);
        }
    }
    pub(super) fn dismiss_doc_tools(&mut self) {
        self.tools.visible = false;
        self.tools.active_field = None;
        if self.tools.loading_fields {
            self.tools.task = None;
            self.tools.loading_fields = false;
            self.tools.busy = false;
            if self.message == self.tools.status {
                self.message.clear();
            }
            self.tools.status.clear();
        }
    }
    pub(super) fn show_properties(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.path.is_some() && !self.tools.busy {
            self.open_doc_tools(w, cx);
            self.tools.panel = Panel::Properties;
        }
    }
    fn close_doc_tools(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.dismiss_doc_tools();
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
            if self
                .tools
                .range
                .as_ref()
                .is_some_and(|i| i.focus_handle(cx).is_focused(w) && i.read(cx).is_composing())
                || self.tools.fields.iter().any(|row| {
                    row.input.focus_handle(cx).is_focused(w) && row.input.read(cx).is_composing()
                })
            {
                return true;
            }
            self.close_doc_tools(w, cx);
            cx.stop_propagation();
            return true;
        }
        if k.key == "tab" && !k.modifiers.control {
            if k.modifiers.shift {
                w.focus_prev();
            } else {
                w.focus_next();
            }
            w.prevent_default();
            cx.stop_propagation();
            return true;
        }
        if k.modifiers.control && k.modifiers.shift && k.key == "p" {
            self.open_palette(w, cx);
            cx.stop_propagation();
            return true;
        }
        if k.modifiers.control && !k.modifiers.shift && k.key == "f" {
            self.show_search(w, cx);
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
        if !self.can_start_document_tool(cx) || !self.prepare_tool_panel(cx) {
            return;
        }
        self.tools.visible = true;
        self.tools.panel = Panel::Ocr;
        self.tools.text.clear();
        self.run_tool(Tool::Recognize(self.page), false, cx);
    }
    pub(super) fn print_document(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        if !self.can_start_document_tool(cx) {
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
    fn organize(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.tools.visible = true;
        self.tools.panel = Panel::Organize;
        self.tools.status.clear();
        if self.tools.range.is_none() {
            self.tools.range = Some(cx.new(|cx| {
                FindInput::field(format!("1-{}", self.count), "例如 3,1-2,6-4", false, cx)
            }));
        }
        if let Some(input) = &self.tools.range {
            w.focus(&input.focus_handle(cx));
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
        if (self.tools.busy && !self.tools.loading_fields)
            || self.saving_annotations()
            || !self.prepare_tool_panel(cx)
        {
            return;
        }
        w.focus(&self.focus);
        self.tools.active_field = index.map(|i| (i, w.window_handle()));
        self.tools.panel = Panel::Forms;
        self.tools.visible = true;
        if self.tools.loading_fields {
            if self.tools.field_page == page {
                cx.notify();
                return;
            }
            self.tools.task = None;
            self.tools.busy = false;
        }
        self.tools.status.clear();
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
            prompt: Some(tr("追加 PDF").into()),
        });
        cx.spawn(async move |this, cx| {
            let result = picker.await;
            let _ = this.update(cx, |r, cx| {
                match result {
                    Ok(Ok(Some(files))) => {
                        r.tools.append.extend(files);
                        r.tools.status.clear();
                    }
                    Ok(Ok(None)) => {}
                    _ => r.tool_error(tr("无法打开追加文件对话框").into(), cx),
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
                window.focus(&range.focus_handle(cx));
                cx.notify();
                return;
            }
        };
        let name = crate::tr_format!(
            "{}-拆分",
            "{}-split",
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
            prompt: Some(tr("选择新建拆分子目录的位置").into()),
        });
        cx.spawn(async move |this, cx| {
            let result = picker.await;
            let _ = this.update(cx, |r, cx| match result {
                Ok(Ok(Some(folders))) => {
                    if let Some(parent) = folders.first() {
                        r.run_tool(
                            Job::Split {
                                pages,
                                folder: parent.join(name),
                            },
                            true,
                            cx,
                        );
                    }
                }
                Ok(Ok(None)) => {}
                _ => r.tool_error(tr("无法打开拆分目录选择对话框").into(), cx),
            });
        })
        .detach();
    }
    fn tool_save_picker(&mut self, kind: Save, window: &mut Window, cx: &mut Context<Self>) {
        if !self.can_start_document_tool(cx) {
            return;
        }
        let Some(src) = self.path.as_ref() else {
            return;
        };
        let page = self.page;
        let mut pages = Vec::new();
        let mut append = Vec::new();
        let rotation = self.tools.rotation;
        if matches!(kind, Save::Organize) {
            let Some(range) = &self.tools.range else {
                return;
            };
            pages = match page_range(range.read(cx).value(), self.count) {
                Ok(pages) => pages,
                Err(error) => {
                    self.tools.status = error;
                    window.focus(&range.focus_handle(cx));
                    cx.notify();
                    return;
                }
            };
            append.clone_from(&self.tools.append);
        }
        let suffix = match kind {
            Save::Image => crate::tr_format!("-第{}页.png", "-page-{}.png", page + 1),
            Save::Organize => tr("-整理.pdf").into(),
            Save::Searchable => tr("-可搜索.pdf").into(),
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
                        r.tool_error(tr("无法打开保存对话框").into(), cx);
                        return;
                    }
                };
                let job = (|| {
                    let mut path = path;
                    if path.extension().is_none() {
                        path.set_extension(ext);
                        if path.exists() {
                            return Err(tr(
                                "补全扩展名后目标文件已存在，请在对话框中选择完整文件名。",
                            )
                            .to_owned());
                        }
                    }
                    if !path
                        .extension()
                        .is_some_and(|s| s.eq_ignore_ascii_case(ext))
                    {
                        return Err(crate::tr_format!(
                            "请选择 .{ext} 文件名",
                            "Use a file name ending in .{ext}"
                        ));
                    }
                    Ok(match kind {
                        Save::Image => Tool::Document(Job::Image { page, path }),
                        Save::Searchable => Tool::Searchable(path),
                        Save::Organize => Tool::Document(Job::Assemble {
                            pages,
                            rotation,
                            append,
                            path,
                        }),
                    })
                })();
                match job {
                    Ok(j) => r.run_tool(j, true, cx),
                    Err(e) => r.tool_error(e, cx),
                }
            });
        })
        .detach();
    }
    fn tool_error(&mut self, message: String, cx: &mut Context<Self>) {
        self.tools.status.clone_from(&message);
        self.message = message;
        cx.notify();
    }
    pub(super) fn can_start_document_tool(&mut self, cx: &mut Context<Self>) -> bool {
        if self.saving_annotations() {
            self.message = tr("正在保存文档，请稍后再试。").into();
        } else if self.tools.busy {
            self.message = tr("请等待当前文档操作完成。").into();
        } else {
            return self.count > 0;
        }
        cx.notify();
        false
    }
    pub(super) fn run_tool(&mut self, job: impl Into<Tool>, copy: bool, cx: &mut Context<Self>) {
        let job = job.into();
        if !self.can_start_document_tool(cx) {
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
                    self.tool_error(e, cx);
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
        self.tools.loading_fields = matches!(job, Tool::Document(Job::Fields { .. }));
        self.tools.busy = true;
        self.tools.status = tr("正在处理…").into();
        self.message = self.tools.status.clone();
        cx.notify();
        self.tools.task = Some(cx.spawn(async move |this, cx| {
            let _dir = dir;
            let outcome = async {
                if let Some(snapshot) = snapshot {
                    snapshot.await.map_err(|_| tr("文档已关闭").to_owned())??;
                }
                let task = this
                    .update(cx, |r, _| r.worker.document_tool(r.document_id, path, job))
                    .map_err(|e| e.to_string())?;
                task.await.map_err(|_| tr("文档工具已停止").to_owned())?
            }
            .await;
            let _ = this.update(cx, |r, cx| {
                r.tools.busy = false;
                r.tools.loading_fields = false;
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
                            tr("本页没有可填写的标准表单字段。").into()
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
                        r.tools.status = tr("区域截图已复制。").into();
                    }
                    Ok(Outcome::Text(s)) => {
                        r.tools.status = if s.is_empty() {
                            tr("本页未识别到文字。").into()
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
}
