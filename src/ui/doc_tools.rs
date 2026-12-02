use super::*;
use crate::i18n::tr;
pub(super) use crate::pdf::doc_tools::forms::edits::FormEdit;
use crate::{
    find_input::FindInput,
    pdf::doc_tools::{Job, forms::edits::FormEdits, page_range},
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
    pub(super) status: String,
}
#[derive(Default, PartialEq)]
enum Panel {
    #[default]
    Actions,
    Properties,
    Print,
    Organize,
}

pub(super) fn working_directory() -> Result<tempfile::TempDir, String> {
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
        let mark_edits = self.annotations.mark_edits();
        if !self.has_form_changes() {
            return self.worker.export_markup(
                self.document_id,
                path,
                crate::reader::MarkupBatch {
                    highlights,
                    notes,
                    edits,
                    graphics,
                    mark_edits,
                },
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
        let mut updates = self.tools.edits.updates();
        // The staged PDF has already removed these /Annots entries when the
        // form worker resolves its widget indices.
        let mut removed = std::collections::BTreeMap::<usize, Vec<usize>>::new();
        for change in &mark_edits {
            if change.color.is_none() {
                removed.entry(change.page).or_default().push(change.index);
            }
        }
        for indices in removed.values_mut() {
            indices.sort_unstable();
        }
        for (page, widgets) in &mut updates {
            if let Some(indices) = removed.get(page) {
                for (index, _) in widgets {
                    *index -= indices.partition_point(|&i| i < *index as usize) as i32;
                }
            }
        }
        let pending = self.worker.export_markup(
            self.document_id,
            staged.clone(),
            crate::reader::MarkupBatch {
                highlights,
                notes,
                edits,
                graphics,
                mark_edits,
            },
        );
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
        if (self.saving_annotations() && (self.note_draft_dirty() || self.text_box_dirty()))
            || !self.apply_annotation_drafts(cx)
        {
            return false;
        }
        self.notes = Default::default();
        self.recent_open = false;
        self.markup.close_panel();
        self.stop_drawing();
        self.end_snapshot();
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
    pub(super) fn print_document(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        if !self.can_start_document_tool(cx) {
            return;
        }
        let count = self.count;
        let actual_size = self.tools.actual;
        let annotations = !self.tools.hide_annots;
        let title = self
            .path
            .as_ref()
            .and_then(|p| p.file_name())
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "PaperSail".into());
        let owner = unsafe { GetActiveWindow() } as usize;
        let (tx, rx) = futures_channel::oneshot::channel();
        self.tools.busy = true;
        self.tools.status = tr("选择打印机…").into();
        self.message = self.tools.status.clone();
        cx.notify();
        std::thread::spawn(move || {
            let _ = tx.send(crate::pdf::doc_tools::print::choose_print(count, owner));
        });
        self.tools.task = Some(cx.spawn(async move |this, cx| {
            let choice = rx.await;
            let _ = this.update(cx, |r, cx| {
                r.tools.busy = false;
                r.tools.task = None;
                match choice {
                    Ok(Ok(Some(prepared))) => r.run_tool(
                        Job::Print {
                            actual_size,
                            annotations,
                            title,
                            prepared,
                        },
                        cx,
                    ),
                    Ok(Ok(None)) => {
                        r.tools.status = tr("已取消打印").into();
                        r.message = r.tools.status.clone();
                        cx.notify();
                    }
                    Ok(Err(error)) => r.tool_error(error, cx),
                    Err(_) => r.tool_error(tr("文档工具已停止").into(), cx),
                }
            });
        }));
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
    fn save_organized_copy(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.can_start_document_tool(cx) {
            return;
        }
        let Some(src) = self.path.as_ref() else {
            return;
        };
        let Some(range) = &self.tools.range else {
            return;
        };
        let pages = match page_range(range.read(cx).value(), self.count) {
            Ok(pages) => pages,
            Err(error) => {
                self.tools.status = error;
                window.focus(&range.focus_handle(cx));
                cx.notify();
                return;
            }
        };
        let rotation = self.tools.rotation;
        let append = self.tools.append.clone();
        let name = format!(
            "{}{}",
            src.file_stem().unwrap_or_default().to_string_lossy(),
            tr("-整理.pdf")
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
                let ext = "pdf";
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
                    Ok(Job::Assemble {
                        pages,
                        rotation,
                        append,
                        path,
                    })
                })();
                match job {
                    Ok(j) => r.run_tool(j, cx),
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
    fn can_start_document_tool(&mut self, cx: &mut Context<Self>) -> bool {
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
    fn run_tool(&mut self, job: Job, cx: &mut Context<Self>) {
        if !self.can_start_document_tool(cx) || !self.apply_annotation_drafts(cx) {
            return;
        }
        let needs_snapshot = matches!(job, Job::Assemble { .. })
            || self.annotations.has_annotations()
            || self.has_form_changes();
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
        self.tools.export =
            matches!(job, Job::Split { .. } | Job::Assemble { .. }).then(|| Rc::new(()));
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
                r.tools.task = None;
                r.tools.export = None;
                r.tools.status = match outcome {
                    Ok(message) | Err(message) => message,
                };
                r.message = r.tools.status.clone();
                cx.notify();
            });
        }));
    }
}
