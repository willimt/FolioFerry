use super::*;
use crate::dictionary::{Dictionary, FALLBACK_BYTES, PACK_BYTES, PACK_WORDS};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use std::time::{Duration, Instant};

#[derive(Default)]
enum PackStatus {
    #[default]
    Off,
    Loading,
    Downloading {
        received: usize,
        total: usize,
    },
    Ready,
    Failed(String),
}

#[derive(Default)]
enum CustomStatus {
    #[default]
    Unloaded,
    Loading,
    Ready,
    Importing,
}

#[derive(Default)]
pub(crate) struct LookupState {
    pub(crate) dictionary: Dictionary,
    status: PackStatus,
    // Keep the token until the worker returns, even if lookup was toggled off.
    pending: Option<Arc<AtomicBool>>,
    custom: CustomStatus,
    custom_message: String,
}

impl Drop for LookupState {
    fn drop(&mut self) {
        if let Some(cancel) = &self.pending {
            cancel.store(true, Ordering::Release);
        }
    }
}

impl LookupState {
    pub(crate) fn enabled(&self) -> bool {
        !matches!(self.status, PackStatus::Off)
    }

    pub(crate) fn missing_word_hint(&self) -> &'static str {
        match self.status {
            PackStatus::Loading => tr("正在读取本地词库…"),
            PackStatus::Downloading { received, total } if received == total => {
                tr("正在校验并安装英汉词库…")
            }
            PackStatus::Downloading { .. } => tr("正在下载英汉词库…"),
            PackStatus::Failed(_) => tr("英汉词库尚未就绪，可在「词典与查词」设置中重试。"),
            _ => tr("本地词典暂无释义"),
        }
    }

    pub(crate) fn set_enabled(&mut self, enabled: bool, cx: &mut Context<Self>) {
        if enabled == self.enabled() {
            return;
        }
        if enabled {
            self.load_custom(cx);
            self.status = PackStatus::Loading;
            self.start(cx);
        } else {
            if let Some(cancel) = &self.pending {
                cancel.store(true, Ordering::Release);
            }
            self.dictionary.set_general(None);
            self.status = PackStatus::Off;
        }
        cx.notify();
    }

    fn start(&mut self, cx: &mut Context<Self>) {
        if !self.enabled() || self.pending.is_some() {
            return;
        }
        let cancel = Arc::new(AtomicBool::new(false));
        self.pending = Some(cancel.clone());
        self.status = PackStatus::Loading;
        cx.notify();
        let (progress, updates) = async_channel::unbounded();
        let token = cancel.clone();
        cx.spawn(async move |this, cx| {
            while let Ok((received, total)) = updates.recv().await {
                if token.load(Ordering::Acquire) {
                    break;
                }
                let _ = this.update(cx, |state, cx| {
                    if state
                        .pending
                        .as_ref()
                        .is_some_and(|pending| Arc::ptr_eq(pending, &token))
                    {
                        state.status = PackStatus::Downloading { received, total };
                        cx.notify();
                    }
                });
            }
        })
        .detach();
        cx.spawn(async move |this, cx| {
            let result = async {
                let flag = cancel.clone();
                let cached = cx
                    .background_executor()
                    .spawn(async move { Dictionary::load_local_general(&flag) })
                    .await?;
                if let Some(pack) = cached {
                    return Ok(pack);
                }
                let download = this
                    .update(cx, |state, cx| {
                        if cancel.load(Ordering::Acquire) || !state.enabled() {
                            return false;
                        }
                        state.status = PackStatus::Downloading {
                            received: 0,
                            total: PACK_BYTES,
                        };
                        cx.notify();
                        true
                    })
                    .unwrap_or(false);
                if !download {
                    return Err(tr("已取消词库下载").to_owned());
                }
                let flag = cancel.clone();
                cx.background_executor()
                    .spawn(async move {
                        let mut last = Instant::now();
                        Dictionary::download_general(&flag, |received, total| {
                            if received == 0
                                || received == total
                                || last.elapsed() >= Duration::from_millis(500)
                            {
                                let _ = progress.try_send((received, total));
                                last = Instant::now();
                            }
                        })
                    })
                    .await
            }
            .await;
            let _ = this.update(cx, |state, cx| {
                state.pending = None;
                if cancel.load(Ordering::Acquire) {
                    // If re-enabled while stopping, start one fresh cache check.
                    if state.enabled() {
                        state.start(cx);
                    }
                    return;
                }
                match result {
                    Ok(pack) => {
                        state.dictionary.set_general(Some(pack));
                        state.status = PackStatus::Ready;
                    }
                    Err(error) => state.status = PackStatus::Failed(error),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn custom_unloaded(&self) -> bool {
        matches!(self.custom, CustomStatus::Unloaded)
    }

    pub(super) fn load_custom(&mut self, cx: &mut Context<Self>) {
        if !self.custom_unloaded() {
            return;
        }
        self.custom = CustomStatus::Loading;
        cx.spawn(async |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async { Dictionary::load() })
                .await;
            let _ = this.update(cx, |state, cx| {
                state.custom = CustomStatus::Ready;
                match result {
                    Ok(dictionary) => state.dictionary.replace_custom(dictionary),
                    Err(error) => state.custom_message = error,
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn import_custom(&mut self, cx: &mut Context<Self>) {
        if !matches!(self.custom, CustomStatus::Ready) {
            return;
        }
        self.custom = CustomStatus::Importing;
        self.custom_message.clear();
        cx.notify();
        let selection = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(tr("导入 UTF-8 词表").into()),
        });
        cx.spawn(async move |this, cx| {
            let outcome: Result<Option<Dictionary>, String> = async {
                let paths = selection
                    .await
                    .map_err(|e| e.to_string())?
                    .map_err(|e| e.to_string())?;
                let Some(path) = paths.and_then(|mut p| p.pop()) else {
                    return Ok(None);
                };
                cx.background_executor()
                    .spawn(async move {
                        let mut dictionary = Dictionary::default();
                        dictionary.import_tsv(&path)?;
                        Ok(Some(dictionary))
                    })
                    .await
            }
            .await;
            let _ = this.update(cx, |state, cx| {
                state.custom = CustomStatus::Ready;
                match outcome {
                    Ok(Some(dictionary)) => state.dictionary.replace_custom(dictionary),
                    Err(error) => state.custom_message = error,
                    Ok(None) => (),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn remove_custom(&mut self, cx: &mut Context<Self>) {
        if matches!(self.custom, CustomStatus::Ready) {
            self.custom_message = self.dictionary.remove_custom().err().unwrap_or_default();
            cx.notify();
        }
    }
}

pub(super) fn section(colors: Colors, reader: &Reader, cx: &Context<Reader>) -> Div {
    let state = reader.dictionary.read(cx);
    let enabled = state.enabled();
    let pack_hint = match &state.status {
        PackStatus::Off => crate::tr_format!(
            "{PACK_WORDS} 个词条。开启查词时载入随附词库，缺少时从 GitHub 下载。",
            "{PACK_WORDS} entries. Enabling lookup loads the bundled dictionary, or downloads it from GitHub if needed."
        ),
        PackStatus::Loading => tr("正在加载本地词库…").into(),
        PackStatus::Downloading { received, total } if received == total => {
            tr("下载完成，正在校验并安装词库…").into()
        }
        PackStatus::Downloading { received, total } => {
            let source = if *total == FALLBACK_BYTES {
                tr("ECDICT 原仓库")
            } else {
                tr("页渡 · FolioFerry 仓库")
            };
            crate::tr_format!(
                "正在从 {source} 下载（{:.2} / {:.2} MiB）",
                "Downloading from {source} ({:.2} / {:.2} MiB)",
                *received as f64 / 1_048_576.,
                *total as f64 / 1_048_576.
            )
        }
        PackStatus::Ready => crate::tr_format!(
            "词库已就绪，可离线查询 {} 个词条。",
            "Ready for offline lookup with {} entries.",
            state.dictionary.general_len()
        ),
        PackStatus::Failed(message) => {
            crate::tr_format!("词库未就绪：{message}", "Dictionary unavailable: {message}")
        }
    };
    let pack = row_with_detail(colors, "ECDICT 英汉词库", pack_hint).when(
        matches!(state.status, PackStatus::Failed(_)),
        |r| {
            r.child(button("重试", false, colors, cx, |r, cx| {
                r.dictionary.update(cx, |state, cx| state.start(cx))
            }))
        },
    );
    let panel = div()
        .flex()
        .flex_col()
        .child(section_label("划词与词条", colors))
        .child(toggle(
            colors,
            "双击英文单词查词",
            "在单词旁显示中文释义。",
            enabled,
            true,
            cx,
            |p, on| p.lookup_enabled = on,
        ))
        .child(toggle(
            colors,
            "匹配单词原形",
            "例如将 sediments 还原为 sediment。",
            reader.prefs.match_lemma,
            enabled,
            cx,
            |p, on| p.match_lemma = on,
        ))
        .child(toggle(
            colors,
            "显示音标",
            "在含有发音信息的词条旁显示音标。",
            reader.prefs.show_phonetic,
            enabled,
            cx,
            |p, on| p.show_phonetic = on,
        ));
    let custom_hint = match state.custom {
        CustomStatus::Loading => tr("正在读取自定义词表…").into(),
        CustomStatus::Importing => tr("正在导入自定义词表…").into(),
        _ if !state.custom_message.is_empty() => state.custom_message.clone(),
        _ => crate::tr_format!(
            "已导入 {} 个词条。支持 UTF-8 TSV，列为英文单词、中文释义及可选音标。",
            "{} entries imported. Use a UTF-8 TSV with the English word, Chinese definition and optional phonetic symbols.",
            state.dictionary.custom_len()
        ),
    };
    let custom = row_with_detail(colors, "自定义词表", custom_hint).when(
        matches!(state.custom, CustomStatus::Ready),
        |r| {
            r.child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_2()
                    .child(button("导入词表", false, colors, cx, |r, cx| {
                        r.dictionary.update(cx, |state, cx| state.import_custom(cx))
                    }))
                    .when(state.dictionary.custom_len() > 0, |d| {
                        d.child(button(
                            "移除自定义词表",
                            false,
                            colors,
                            cx,
                            |r, cx| r.dictionary.update(cx, |state, cx| state.remove_custom(cx)),
                        ))
                    }),
            )
        },
    );
    panel
        .child(section_label("本地词库", colors))
        .child(pack)
        .child(custom)
}
