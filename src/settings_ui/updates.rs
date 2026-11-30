use super::*;
use crate::{find_input::FindInput, update};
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
    message: String,
    staged_version: Option<String>,
    feed: String,
    automatic: bool,
    last_check: u64,
    timer: Option<gpui::Task<()>>,
}
struct Center(Entity<State>);
impl Global for Center {}

pub(super) fn is_composing(window: &Window, cx: &App) -> bool {
    let input = cx.global::<Center>().0.read(cx).url.read(cx);
    input.focus_handle(cx).is_focused(window) && input.is_composing()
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
    let state = cx.new(|cx| State {
        url: cx.new(|cx| FindInput::field(feed.clone(), "HTTPS 更新清单地址", false, cx)),
        next: None,
        busy: false,
        message: String::new(),
        staged_version: None,
        feed,
        automatic: prefs.auto_check_updates,
        last_check,
        timer: None,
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
        self.next = None;
        if let Err(e) = update::feed_url(&value) {
            self.message = e;
            cx.notify();
            return;
        }
        if save && let Err(e) = Preferences::update(|p| p.update_feed = value.clone()) {
            self.message = e;
            cx.notify();
            return;
        }
        self.feed = value.clone();
        self.timer = None;
        let checked_at = now();
        self.last_check = checked_at;
        let current = self
            .staged_version
            .clone()
            .unwrap_or_else(|| env!("CARGO_PKG_VERSION").to_owned());
        self.busy = true;
        self.message = "正在检查版本…".into();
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
                        s.message = format!("可安装 {}", release.version());
                        s.next = Some(release);
                    }
                    Ok(None) => {
                        s.message = s.staged_version.as_ref().map_or_else(
                            || "当前已是最新版本。".into(),
                            |version| format!("已准备 {version}，下次启动时生效。"),
                        )
                    }
                    Err(e) => s.message = format!("无法检查更新：{e}。可更改更新源或稍后重试。"),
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
            self.next = None;
            self.message = "请先检查新地址的版本。".into();
            cx.notify();
            return;
        }
        let Some(release) = self.next.take() else {
            return;
        };
        self.timer = None;
        self.busy = true;
        self.message = "正在校验本机文件并下载差异分块…".into();
        cx.notify();
        cx.spawn(async move |state, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
                    update::install(release, exe.parent().ok_or("无法定位程序目录")?)
                })
                .await;
            let _ = state.update(cx, |s, cx| {
                s.busy = false;
                s.message = match result {
                    Ok((version, n)) => {
                        s.staged_version = Some(version.clone());
                        format!(
                            "已准备 {version}，实际下载 {:.2} MiB。下次启动时生效。",
                            n as f64 / 1048576.
                        )
                    }
                    Err(e) => format!("安装失败：{e}。当前版本仍可使用。"),
                };
                s.schedule(cx);
                cx.notify();
            });
        })
        .detach();
    }
}
pub(super) fn section(c: Colors, auto_check: bool, cx: &Context<Reader>) -> Div {
    let center = cx.global::<Center>().0.clone();
    let s = center.read(cx);
    let mut box_ = div()
        .flex()
        .flex_col()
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
                .text_size(px(14.))
                .font_weight(FontWeight::MEDIUM)
                .child("更新清单地址"),
        )
        .child(
            div()
                .px_2()
                .border_1()
                .rounded(px(4.))
                .border_color(rgb(c.line))
                .text_size(px(13.))
                .child(s.url.clone()),
        );
    let check = center.clone();
    let mut actions = div().flex().flex_wrap().items_center().gap_2().py_2();
    if !s.busy {
        actions = actions.child(button("检查更新", false, c, cx, move |_, cx| {
            check.update(cx, |s, cx| s.check(true, cx))
        }));
        if s.next.is_some() {
            let apply = center.clone();
            actions = actions.child(button("安装增量更新", true, c, cx, move |_, cx| {
                apply.update(cx, |s, cx| s.install(cx))
            }));
        }
    }
    box_ = box_.child(actions);
    if !s.message.is_empty() {
        box_ = box_.child(
            div()
                .text_sm()
                .text_color(rgb(c.muted))
                .child(s.message.clone()),
        );
    }
    let path = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("licenses")))
        .unwrap_or_else(|| PathBuf::from("licenses"));
    box_.child(
        row(c, "第三方许可", "PDFium、Rust 依赖与词典数据的来源和授权。").child(button(
            "查看许可",
            false,
            c,
            cx,
            move |_, cx| cx.open_with_system(&path),
        )),
    )
}
