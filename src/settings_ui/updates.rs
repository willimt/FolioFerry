use super::*;
use crate::{
    find_input::{FindInput, QueryChanged},
    update,
};
use gpui::{App, AppContext, Entity, Focusable, Global};
use std::{
    fs,
    path::PathBuf,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

struct State {
    url: Entity<FindInput>,
    next: Option<update::Release>,
    busy: bool,
    status: UpdateStatus,
    input_error: Option<InputError>,
    staged_version: Option<String>,
    feed: String,
    automatic: bool,
    last_check: u64,
    timer: Option<gpui::Task<()>>,
}
struct Center(Entity<State>);
impl Global for Center {}

enum InputError {
    InvalidUrl,
    Save(String),
    Unchecked,
}

enum UpdateStatus {
    Idle,
    Checking,
    Available(String),
    Current,
    Prepared(String, Option<u64>),
    CheckFailed(String),
    Installing,
    InstallFailed(String),
}

impl UpdateStatus {
    fn label(&self) -> String {
        match self {
            Self::Idle => String::new(),
            Self::Checking => tr("正在检查版本…").into(),
            Self::Available(version) => {
                crate::tr_format!("可安装 {version}", "Version {version} is available.")
            }
            Self::Current => tr("当前已是最新版本。").into(),
            Self::Prepared(version, None) => crate::tr_format!(
                "已准备 {version}，下次启动时生效。",
                "Version {version} is ready. Restart FolioFerry to apply it."
            ),
            Self::Prepared(version, Some(bytes)) => crate::tr_format!(
                "已准备 {version}，实际下载 {:.2} MiB。下次启动时生效。",
                "Version {version} is ready ({:.2} MiB downloaded). Restart FolioFerry to apply it.",
                *bytes as f64 / 1_048_576.
            ),
            Self::CheckFailed(error) => crate::tr_format!(
                "无法检查更新：{error}。可更改更新源或稍后重试。",
                "Could not check for updates: {error}. Check the URL or try again later."
            ),
            Self::Installing => tr("正在校验本机文件并下载差异分块…").into(),
            Self::InstallFailed(error) => crate::tr_format!(
                "安装失败：{error}。当前版本仍可使用。",
                "Could not install the update: {error}. The current version is still available."
            ),
        }
    }
}

pub(super) fn is_composing(window: &Window, cx: &App) -> bool {
    let input = cx.global::<Center>().0.read(cx).url.read(cx);
    input.focus_handle(cx).is_focused(window) && input.is_composing()
}

pub(super) fn check_from_input(window: &Window, cx: &mut App) -> bool {
    let state = cx.global::<Center>().0.clone();
    if !state.read(cx).url.focus_handle(cx).is_focused(window) {
        return false;
    }
    state.update(cx, |s, cx| s.check(true, cx));
    true
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
pub(crate) fn init(cx: &mut App) {
    let prefs = Preferences::load().unwrap_or_default();
    let feed = prefs.update_feed.clone();
    let last_check = data_dir()
        .ok()
        .and_then(|dir| fs::read_to_string(dir.join("last-update-check")).ok())
        .and_then(|text| text.trim().parse::<u64>().ok())
        .unwrap_or(0)
        .min(now());
    let state = cx.new(|cx: &mut Context<State>| {
        let url = cx.new(|cx| FindInput::field(feed.clone(), "HTTPS 更新清单地址", false, cx));
        cx.subscribe(&url, |state, _, _: &QueryChanged, cx| {
            state.input_error = None;
            cx.notify();
        })
        .detach();
        State {
            url,
            next: None,
            busy: false,
            status: UpdateStatus::Idle,
            input_error: None,
            staged_version: None,
            feed,
            automatic: prefs.auto_check_updates,
            last_check,
            timer: None,
        }
    });
    cx.set_global(Center(state.clone()));
    state.update(cx, |s, cx| s.schedule(cx));
}

fn next_check_delay(last: u64, current: u64) -> Duration {
    const DAY: u64 = 24 * 60 * 60;
    Duration::from_secs(DAY.saturating_sub(current.saturating_sub(last)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn periodic_check_waits_only_for_the_remaining_interval() {
        let last = 200_000;
        assert_eq!(next_check_delay(last, last), Duration::from_secs(86_400));
        assert_eq!(
            next_check_delay(last, last + 86_397),
            Duration::from_secs(3)
        );
        assert_eq!(next_check_delay(last, last + 90_000), Duration::ZERO);
        assert_eq!(next_check_delay(0, last), Duration::ZERO);
    }
}

pub(super) fn set_automatic(enabled: bool, cx: &mut App) {
    let state = cx.global::<Center>().0.clone();
    state.update(cx, |s, cx| {
        if s.automatic != enabled {
            s.automatic = enabled;
            s.schedule(cx);
        }
    });
}
pub(crate) fn observe(cx: &mut Context<Reader>) {
    let entity = cx.global::<Center>().0.clone();
    cx.observe(&entity, |_, _, cx| cx.notify()).detach();
}
impl State {
    fn schedule(&mut self, cx: &mut Context<Self>) {
        self.timer = None;
        if self.automatic && !self.busy {
            let delay = cx
                .background_executor()
                .timer(next_check_delay(self.last_check, now()));
            self.timer = Some(cx.spawn(async move |this, cx| {
                delay.await;
                let _ = this.update(cx, |s, cx| {
                    if s.automatic {
                        s.check(false, cx);
                    }
                });
            }));
        }
    }

    fn check(&mut self, save: bool, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let value = if save {
            self.url.read(cx).value().trim().to_owned()
        } else {
            self.feed.clone()
        };
        if let Err(e) = update::feed_url(&value) {
            if save {
                self.input_error = Some(InputError::InvalidUrl);
            } else {
                self.status = UpdateStatus::CheckFailed(e);
            }
            cx.notify();
            return;
        }
        if save && let Err(e) = Preferences::update(|p| p.update_feed = value.clone()) {
            self.input_error = Some(InputError::Save(e));
            cx.notify();
            return;
        }
        self.input_error = None;
        self.next = None;
        self.feed = value.clone();
        self.timer = None;
        let checked_at = now();
        self.last_check = checked_at;
        let current = self
            .staged_version
            .clone()
            .unwrap_or_else(|| env!("CARGO_PKG_VERSION").to_owned());
        self.busy = true;
        self.status = UpdateStatus::Checking;
        cx.notify();
        cx.spawn(async move |state, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    if let Ok(dir) = data_dir() {
                        let _ = crate::preferences::write_atomic(
                            &dir.join("last-update-check"),
                            checked_at.to_string().as_bytes(),
                        );
                    }
                    update::check(&value, &current)
                })
                .await;
            let _ = state.update(cx, |s, cx| {
                s.busy = false;
                match result {
                    Ok(Some(release)) => {
                        s.status = UpdateStatus::Available(release.version().to_string());
                        s.next = Some(release);
                    }
                    Ok(None) => {
                        s.status = s
                            .staged_version
                            .as_ref()
                            .map_or(UpdateStatus::Current, |v| {
                                UpdateStatus::Prepared(v.clone(), None)
                            })
                    }
                    Err(e) => s.status = UpdateStatus::CheckFailed(e),
                }
                s.schedule(cx);
                cx.notify();
            });
        })
        .detach();
    }
    fn install(&mut self, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        if self.url.read(cx).value().trim() != self.feed {
            self.input_error = Some(InputError::Unchecked);
            cx.notify();
            return;
        }
        let Some(release) = self.next.take() else {
            return;
        };
        self.timer = None;
        self.busy = true;
        self.status = UpdateStatus::Installing;
        cx.notify();
        cx.spawn(async move |state, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
                    update::install(release, exe.parent().ok_or(tr("无法定位程序目录"))?)
                })
                .await;
            let _ = state.update(cx, |s, cx| {
                s.busy = false;
                s.status = match result {
                    Ok((version, n)) => {
                        s.staged_version = Some(version.clone());
                        UpdateStatus::Prepared(version, Some(n))
                    }
                    Err(e) => UpdateStatus::InstallFailed(e),
                };
                s.schedule(cx);
                cx.notify();
            });
        })
        .detach();
    }
}
pub(super) fn section(c: Colors, auto_check: bool, window: &Window, cx: &Context<Reader>) -> Div {
    let center = cx.global::<Center>().0.clone();
    let s = center.read(cx);
    let edited = s.url.read(cx).value().trim() != s.feed;
    let input_focused = s.url.focus_handle(cx).is_focused(window);
    let mut section = div()
        .w_full()
        .flex_none()
        .flex()
        .flex_col()
        .child(section_label("版本更新", c))
        .child(toggle(
            c,
            "自动检查更新",
            "每 24 小时检查一次，有新版本时可在此下载安装。",
            auto_check,
            true,
            cx,
            |p, on| p.auto_check_updates = on,
        ))
        .child(
            div()
                .pt_3()
                .pb_1()
                .text_size(gpui::rems(13. / 16.))
                .font_weight(FontWeight::MEDIUM)
                .child(tr("更新清单地址")),
        )
        .child(
            div()
                .px_2()
                .py(px(2.))
                .bg(rgb(c.panel))
                .border_1()
                .rounded(px(4.))
                .border_color(rgb(if input_focused { c.accent } else { c.line }))
                .text_size(gpui::rems(13. / 16.))
                .child(s.url.clone()),
        );
    let check = center.clone();
    if !s.busy {
        let mut actions = div()
            .w_full()
            .flex_none()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(8.))
            .pt(px(9.))
            .child(
                button_style("检查更新", false, c).on_click(move |_, window, cx| {
                    window.focus(&check.read(cx).url.focus_handle(cx));
                    check.update(cx, |s, cx| s.check(true, cx));
                }),
            );
        if s.next.is_some() && !edited {
            let apply = center.clone();
            actions = actions.child(button_style("安装增量更新", true, c).on_click(
                move |_, window, cx| {
                    window.focus(&apply.read(cx).url.focus_handle(cx));
                    apply.update(cx, |s, cx| s.install(cx));
                },
            ));
        }
        section = section.child(actions);
    }
    let validation = match &s.input_error {
        Some(InputError::InvalidUrl) => update::feed_url(s.url.read(cx).value()).err(),
        Some(InputError::Save(error)) => Some(error.clone()),
        Some(InputError::Unchecked) => Some(tr("请先检查新地址的版本。").to_owned()),
        None => None,
    };
    let message = validation.unwrap_or_else(|| {
        if edited && s.busy {
            tr("正在处理上一个更新源，完成后可检查新地址。").into()
        } else if edited {
            tr("点击「检查更新」验证并保存此地址。").into()
        } else {
            s.status.label()
        }
    });
    if !message.is_empty() {
        section = section.child(
            div()
                .pt(px(6.))
                .w_full()
                .flex_none()
                .min_w_0()
                .text_size(gpui::rems(12. / 16.))
                .text_color(rgb(c.muted))
                .child(message),
        );
    }
    section
}

pub(super) fn licenses(c: Colors, cx: &Context<Reader>) -> Div {
    let path = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("licenses")))
        .unwrap_or_else(|| PathBuf::from("licenses"));
    row(c, "第三方许可", "PDFium、Rust 依赖与词典数据的来源和授权。").child(button(
        "查看许可",
        false,
        c,
        cx,
        move |_, cx| cx.open_with_system(&path),
    ))
}
