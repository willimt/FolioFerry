use super::*;

impl Reader {
    pub(in crate::ui) fn save_original(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.tools.export.is_some() {
            self.message = "请在当前导出完成后保存到原文件。".into();
            cx.notify();
            return;
        }
        if self.saving_annotations() || !self.apply_note_draft(cx) || !self.has_edits_to_save() {
            return;
        }
        let Some(source) = self.path.clone() else {
            return;
        };
        let prompt = w.prompt(
            PromptLevel::Warning,
            "保存到原文件？",
            Some(&format!("将批注和表单修改写入 {}。", source.display())),
            &[
                PromptButton::ok("保存到原文件"),
                PromptButton::cancel("取消"),
            ],
            cx,
        );
        self.annotations.saving = true;
        self.next_id += 1;
        let next_id = self.next_id;
        cx.notify();
        cx.spawn_in(w, async move |this, cx| {
            let result: Result<Option<_>, String> = async {
                if prompt.await.ok() != Some(0) {
                    return Ok(None);
                }
                let dir = tempfile::Builder::new()
                    .prefix(".paperripple-save-")
                    .tempdir_in(source.parent().ok_or("原文件路径无效")?)
                    .map_err(|e| format!("无法在原文件目录创建工作副本：{e}"))?;
                let stage = dir.path().join("new.pdf");
                let export = this
                    .update(cx, |r, cx| {
                        let (marks, notes, edits) = r.annotations.snapshot();
                        r.export_with_forms(
                            stage,
                            marks,
                            notes,
                            edits,
                            r.annotations.graphics().cloned().collect(),
                            cx,
                        )
                    })
                    .map_err(|e| e.to_string())?;
                export.await.map_err(|_| "PDF 工作线程已停止")??;
                let replace = this
                    .update(cx, |r, _| {
                        r.worker.commit_original(r.document_id, next_id, dir)
                    })
                    .map_err(|e| e.to_string())?;
                replace.await.map_err(|_| "PDF 工作线程已停止")?.map(Some)
            }
            .await;
            let _ = this.update_in(cx, |r, w, cx| {
                r.annotations.saving = false;
                match result {
                    Ok(Some((key, properties))) => {
                        let cleanup = r.clear_markup_draft();
                        r.document_id = next_id;
                        r.properties = properties;
                        r.reset_images(Some(w), cx);
                        r.release_thumbnails(w, cx);
                        r.cancel_page_interaction();
                        r.annotations = Default::default();
                        r.notes = Default::default();
                        r.tools = Default::default();
                        r.selection = Default::default();
                        r.dismiss_search(cx);
                        r.restore_markup_draft(key, cx);
                        r.message = cleanup.map_or_else(
                            |e| format!("已保存到原文件。{e}"),
                            |_| "已保存到原文件。".into(),
                        );
                        cx.emit(TabRequest::AnnotationsChanged(false));
                    }
                    Ok(None) => {}
                    Err(e) => r.message = format!("保存失败：{e}"),
                }
                cx.notify();
            });
        })
        .detach();
    }
}
