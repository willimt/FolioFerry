use crate::{
    find_input::FindInput,
    preferences::{Appearance, HighlightColor, Palette, Preferences, data_dir},
    session::Session,
    ui::Reader,
};
use gpui::{
    AnyElement, Context, Div, Entity, Focusable, FontWeight, PathPromptOptions, PromptButton,
    PromptLevel, SharedString, Stateful, Window, WindowAppearance, div, prelude::*, px, rgb,
};
pub(crate) mod lookup;
pub(crate) mod updates;
pub(crate) mod window;

struct SettingsCategory {
    label: &'static str,
    icon: &'static str,
    keywords: &'static str,
}

impl SettingsCategory {
    fn matches(&self, query: &str) -> bool {
        query
            .split_whitespace()
            .all(|word| self.label.contains(word) || self.keywords.contains(word))
    }
}

const CATEGORIES: [SettingsCategory; 6] = [
    SettingsCategory {
        label: "外观",
        icon: "\u{e771}",
        keywords: "配色 主题 zed 雾蓝 暖墨 明暗模式 跟随系统 浅色 深色 appearance theme",
    },
    SettingsCategory {
        label: "阅读",
        icon: "\u{e736}",
        keywords: "默认页面布局 连续滚动 单页 双页 封面 默认缩放 记住阅读位置 启动时恢复上次的文档标签 zoom reading",
    },
    SettingsCategory {
        label: "批注与手写签名",
        icon: "\u{e70f}",
        keywords: "默认高亮颜色 黄色 绿色 粉色 画笔颜色 墨黑 朱红 靛蓝 松绿 画笔线宽 细线 粗线 常用手写签名 画板 highlight signature",
    },
    SettingsCategory {
        label: "词典与查词",
        icon: "\u{e82d}",
        keywords: "双击英文单词查词 单词翻译 中文释义 ecdict 英汉词库 下载 匹配单词原形 显示音标 自定义词表 导入 tsv dictionary",
    },
    SettingsCategory {
        label: "文件与隐私",
        icon: "\u{e72e}",
        keywords: "最近打开 清除阅读记录 默认 pdf 打开方式 默认应用 本机数据目录 离线阅读 历史 history privacy",
    },
    SettingsCategory {
        label: "更新与关于",
        icon: "\u{e946}",
        keywords: "paperripple 版本 github 仓库 版权 willimt 自动检查更新 更新清单地址 安装增量更新 第三方许可 update about",
    },
];

#[derive(Clone, Copy)]
struct Colors {
    paper: u32,
    panel: u32,
    text: u32,
    muted: u32,
    line: u32,
    selected: u32,
    accent: u32,
    compact: bool,
}

impl Colors {
    fn new(prefs: &Preferences, window: &Window) -> Self {
        let dark = prefs.uses_dark(matches!(
            window.appearance(),
            WindowAppearance::Dark | WindowAppearance::VibrantDark
        ));
        let [paper, panel, _, text, muted, line, accent] =
            crate::ui::workspace_palette(prefs.palette, dark);
        let selected = match (prefs.palette, dark) {
            (Palette::Zed, false) => 0xdfdfe0,
            (Palette::Zed, true) => 0x454a56,
            (Palette::Fresh, false) => 0xe1e9f1,
            (Palette::Fresh, true) => 0x304052,
            (Palette::Ink, false) => 0xefe4d4,
            (Palette::Ink, true) => 0x41352c,
        };
        Self {
            paper,
            panel,
            text,
            muted,
            line,
            selected,
            accent,
            compact: window.viewport_size().width < px(680.),
        }
    }
}

fn button(
    label: &'static str,
    selected: bool,
    colors: Colors,
    cx: &Context<Reader>,
    action: impl Fn(&mut Reader, &mut Context<Reader>) + 'static,
) -> AnyElement {
    button_style(label, selected, colors)
        .on_click(cx.listener(move |reader, _, _, cx| action(reader, cx)))
        .into_any_element()
}

fn button_style(label: &'static str, selected: bool, colors: Colors) -> Stateful<Div> {
    div()
        .id(label)
        .tab_index(0)
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .h(px(28.))
        .px(px(9.))
        .rounded(px(4.))
        .cursor_pointer()
        .text_size(px(13.))
        .border_1()
        .border_color(rgb(if selected { colors.accent } else { colors.line }))
        .bg(rgb(if selected {
            colors.selected
        } else {
            colors.paper
        }))
        .hover(move |style| style.bg(rgb(colors.selected)))
        .focus(move |style| style.border_color(rgb(colors.accent)))
        .child(label)
}

fn choice_group(colors: Colors) -> Div {
    div()
        .min_w_0()
        .flex()
        .flex_wrap()
        .gap(px(2.))
        .p(px(2.))
        .rounded(px(5.))
        .bg(rgb(colors.panel))
}

fn choice_style(label: &'static str, selected: bool, colors: Colors) -> Stateful<Div> {
    button_style(label, selected, colors)
        .h(px(25.))
        .px(px(7.))
        .bg(rgb(if selected { colors.paper } else { colors.panel }))
        .border_color(rgb(if selected { colors.line } else { colors.panel }))
        .text_color(rgb(if selected { colors.text } else { colors.muted }))
        .when(selected, |d| d.font_weight(FontWeight::SEMIBOLD))
}

fn choice(
    label: &'static str,
    selected: bool,
    colors: Colors,
    cx: &Context<Reader>,
    action: impl Fn(&mut Reader, &mut Context<Reader>) + 'static,
) -> AnyElement {
    choice_style(label, selected, colors)
        .on_click(cx.listener(move |reader, _, _, cx| action(reader, cx)))
        .into_any_element()
}

fn row(colors: Colors, title: &'static str, hint: impl Into<SharedString>) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_between()
        .gap_3()
        .when(colors.compact, |d| d.flex_col().items_start().gap_2())
        .py(px(13.))
        .border_b_1()
        .border_color(rgb(colors.line))
        .child(
            div()
                .when(!colors.compact, |d| d.flex_1())
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(3.))
                .child(
                    div()
                        .text_size(px(14.))
                        .font_weight(FontWeight::MEDIUM)
                        .child(title),
                )
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(rgb(colors.muted))
                        .child(hint.into()),
                ),
        )
}

fn toggle(
    colors: Colors,
    title: &'static str,
    hint: &'static str,
    checked: bool,
    enabled: bool,
    cx: &Context<Reader>,
    change: fn(&mut Preferences, bool),
) -> Div {
    let track = div()
        .id(title)
        .w(px(36.))
        .h(px(20.))
        .flex_none()
        .rounded_full()
        .px(px(3.))
        .flex()
        .items_center()
        .when(checked, |d| d.justify_end())
        .bg(rgb(if checked { colors.accent } else { colors.line }))
        .when(enabled, |d| {
            d.tab_index(0)
                .focus(move |s| s.border_2().border_color(rgb(colors.text)))
                .cursor_pointer()
                .on_click(cx.listener(move |reader, _, _, cx| {
                    reader.set_preference(cx, |p| change(p, !checked));
                }))
        })
        .when(!enabled, |d| d.opacity(0.42))
        .child(
            div()
                .w(px(14.))
                .h(px(14.))
                .rounded_full()
                .bg(rgb(if checked { colors.paper } else { colors.muted })),
        );
    row(
        Colors {
            compact: false,
            ..colors
        },
        title,
        hint,
    )
    .child(track)
}

impl Reader {
    pub(crate) fn refresh_shared_data(&mut self, cx: &mut Context<Self>) {
        match Session::load() {
            Ok(latest) => self.session = latest,
            Err(error) => self.message = error,
        }
        match Preferences::load() {
            Ok(latest) => {
                updates::set_automatic(latest.auto_check_updates, cx);
                self.dictionary
                    .update(cx, |state, cx| state.set_enabled(latest.lookup_enabled, cx));
                self.prefs = latest;
            }
            Err(error) => self.message = error,
        }
        cx.notify();
    }

    fn clear_history(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let answer = window.prompt(
            PromptLevel::Warning,
            "清除阅读记录？",
            Some("清除最近文件、阅读位置和启动恢复记录。当前标签可继续阅读，重新打开文件后才会再次记录。"),
            &[
                PromptButton::Cancel("取消".into()),
                PromptButton::Ok("清除".into()),
            ],
            cx,
        );
        cx.spawn(async move |this, cx| {
            if let Ok(1) = answer.await {
                let _ = this.update(cx, |reader, cx| reader.request_history_clear(cx));
            }
        })
        .detach();
    }

    pub(crate) fn set_preference(
        &mut self,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut Preferences),
    ) {
        match Preferences::update(change) {
            Ok(next) => {
                updates::set_automatic(next.auto_check_updates, cx);
                self.dictionary
                    .update(cx, |state, cx| state.set_enabled(next.lookup_enabled, cx));
                self.prefs = next;
                self.message.clear();
                self.notify_settings_changed(cx);
            }
            Err(error) => self.message = error,
        }
        cx.notify();
    }

    pub(crate) fn settings_view(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        filter: &Entity<FindInput>,
    ) -> Div {
        let colors = Colors::new(&self.prefs, window);
        let query = filter.read(cx).value().trim().to_lowercase();
        let current = Some(self.settings_tab)
            .filter(|&i| CATEGORIES.get(i).is_some_and(|c| c.matches(&query)))
            .or_else(|| CATEGORIES.iter().position(|c| c.matches(&query)));
        let search_focus = filter.focus_handle(cx);
        let clear_filter = filter.clone();
        let search = div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(6.))
            .h(px(30.))
            .px(px(7.))
            .rounded(px(5.))
            .bg(rgb(colors.paper))
            .border_1()
            .border_color(rgb(colors.line))
            .when(search_focus.is_focused(window), |d| {
                d.border_color(rgb(colors.accent))
            })
            .text_size(px(13.))
            .child(settings_icon("\u{e721}", colors.muted))
            .child(div().flex_1().min_w_0().child(filter.clone()))
            .when(!query.is_empty(), |d| {
                d.child(
                    div()
                        .id("clear-settings-filter")
                        .cursor_pointer()
                        .rounded_sm()
                        .px_1()
                        .hover(move |s| s.bg(rgb(colors.selected)))
                        .on_click(cx.listener(move |_, _, window, cx| {
                            clear_filter.update(cx, |input, cx| input.clear(cx));
                            window.focus(&search_focus);
                        }))
                        .child(settings_icon("\u{e711}", colors.muted)),
                )
            });
        let mut sections = div()
            .id("settings-categories")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(px(2.));
        for (index, category) in CATEGORIES
            .iter()
            .enumerate()
            .filter(|(_, c)| c.matches(&query))
        {
            if query.is_empty() && matches!(index, 0 | 4) {
                let group = if index == 0 { "偏好设置" } else { "应用" };
                sections = sections.child(
                    div()
                        .flex_none()
                        .px(px(9.))
                        .pt(px(if index == 0 { 2. } else { 16. }))
                        .pb(px(4.))
                        .text_size(px(11.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(colors.muted))
                        .child(group),
                );
            }
            let selected = current == Some(index);
            sections = sections.child(
                div()
                    .id(("settings-tab", index))
                    .tab_index(0)
                    .flex_none()
                    .flex()
                    .items_center()
                    .h(px(30.))
                    .gap(px(8.))
                    .px(px(8.))
                    .rounded(px(4.))
                    .border_1()
                    .border_color(gpui::transparent_black())
                    .text_size(px(13.))
                    .cursor_pointer()
                    .when(selected, |d| {
                        d.bg(rgb(colors.selected)).font_weight(FontWeight::SEMIBOLD)
                    })
                    .hover(move |style| style.bg(rgb(colors.selected)))
                    .focus(move |style| style.border_color(rgb(colors.accent)))
                    .on_click(cx.listener(move |reader, _, _, cx| {
                        reader.settings_tab = index;
                        cx.notify();
                    }))
                    .child(settings_icon(
                        category.icon,
                        if selected {
                            colors.accent
                        } else {
                            colors.muted
                        },
                    ))
                    .child(div().truncate().child(category.label)),
            );
        }
        let nav = div()
            .flex_none()
            .min_h_0()
            .flex()
            .flex_col()
            .gap(px(14.))
            .p(px(10.))
            .w(px(if colors.compact { 154. } else { 196. }))
            .bg(rgb(colors.panel))
            .border_r_1()
            .border_color(rgb(colors.line))
            .child(search)
            .child(sections);
        let body = match current {
            Some(index) => {
                if index == 3 && self.dictionary.read(cx).custom_unloaded() {
                    self.dictionary
                        .update(cx, |state, cx| state.load_custom(cx));
                }
                div()
                    .id(("settings-scroll", index))
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .h_full()
                    .overflow_y_scroll()
                    .px(px(if colors.compact { 18. } else { 30. }))
                    .pt(px(if colors.compact { 16. } else { 24. }))
                    .pb(px(28.))
                    .child(self.settings_content(index, colors, cx))
                    .into_any_element()
            }
            None => div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(14.))
                .text_color(rgb(colors.muted))
                .child("没有找到匹配的设置")
                .into_any_element(),
        };
        div()
            .flex()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .overflow_hidden()
            .text_color(rgb(colors.text))
            .bg(rgb(colors.paper))
            .child(nav)
            .child(body)
    }

    fn settings_content(&self, current: usize, colors: Colors, cx: &Context<Self>) -> Div {
        let mut content = div().max_w(px(740.)).w_full().flex().flex_col().child(
            div()
                .pb(px(14.))
                .border_b_1()
                .border_color(rgb(colors.line))
                .text_size(px(22.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(CATEGORIES[current].label),
        );
        match current {
            0 => {
                let mut palettes = choice_group(colors);
                for (name, palette) in [
                    ("Zed", Palette::Zed),
                    ("雾蓝", Palette::Fresh),
                    ("暖墨", Palette::Ink),
                ] {
                    palettes = palettes.child(choice(
                        name,
                        self.prefs.palette == palette,
                        colors,
                        cx,
                        move |r, cx| r.set_preference(cx, |p| p.palette = palette),
                    ));
                }
                let mut modes = choice_group(colors);
                for (name, appearance) in [
                    ("跟随系统", Appearance::System),
                    ("浅色", Appearance::Light),
                    ("深色", Appearance::Dark),
                ] {
                    modes = modes.child(choice(
                        name,
                        self.prefs.appearance == appearance,
                        colors,
                        cx,
                        move |r, cx| r.set_preference(cx, |p| p.appearance = appearance),
                    ));
                }
                content = content
                    .child(row(colors, "配色", "用于导航、工具栏和设置页。").child(palettes))
                    .child(row(colors, "明暗模式", "PDF 页面保留文档原色。").child(modes));
            }
            1 => {
                use crate::preferences::ViewMode::*;
                let mut views = choice_group(colors);
                for (label, mode) in [
                    ("连续滚动", Continuous),
                    ("单页", Single),
                    ("双页", Facing),
                    ("双页含封面", Cover),
                ] {
                    views = views.child(choice(
                        label,
                        self.prefs.default_view == mode,
                        colors,
                        cx,
                        move |r, cx| r.set_preference(cx, |p| p.default_view = mode),
                    ));
                }
                content = content.child(
                    row(colors, "默认页面布局", "未记录阅读位置的文档采用此布局。").child(views),
                );
                let mut choices = choice_group(colors);
                for (label, value) in [("75%", 75), ("100%", 100), ("125%", 125), ("150%", 150)] {
                    choices = choices.child(choice(
                        label,
                        self.prefs.default_zoom == value,
                        colors,
                        cx,
                        move |r, cx| r.set_preference(cx, |p| p.default_zoom = value),
                    ));
                }
                content = content
                    .child(
                        row(colors, "默认缩放", "应用于没有已保存阅读位置的文档。").child(choices),
                    )
                    .child(toggle(
                        colors,
                        "记住阅读位置",
                        "再次打开同一份 PDF 时，恢复页内位置和缩放。",
                        self.prefs.remember_position,
                        true,
                        cx,
                        |p, value| p.remember_position = value,
                    ))
                    .child(toggle(
                        colors,
                        "启动时恢复上次的文档标签",
                        "直接启动阅读器时，恢复上次打开的标签，并选中离开时的文档。",
                        self.prefs.restore_on_startup,
                        true,
                        cx,
                        |p, value| p.restore_on_startup = value,
                    ));
            }
            2 => {
                let mut choices = choice_group(colors);
                for (label, color) in [
                    ("黄色", HighlightColor::Yellow),
                    ("绿色", HighlightColor::Green),
                    ("粉色", HighlightColor::Pink),
                ] {
                    let [r, g, b] = color.rgb();
                    choices = choices.child(
                        choice_style(label, color == self.prefs.highlight_color, colors)
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .size(px(10.))
                                    .rounded_full()
                                    .bg(rgb(u32::from_be_bytes([0, r, g, b]))),
                            )
                            .on_click(cx.listener(move |reader, _, _, cx| {
                                reader.set_preference(cx, |p| p.highlight_color = color);
                            })),
                    );
                }
                content = content.child(
                    row(colors, "默认高亮颜色", "用于下一次添加的文字高亮。").child(choices),
                );
                let mut pens = choice_group(colors);
                for (i, label) in ["墨黑", "朱红", "靛蓝", "松绿"].into_iter().enumerate() {
                    pens = pens.child(choice(
                        label,
                        self.prefs.pen_color == i,
                        colors,
                        cx,
                        move |r, cx| r.set_preference(cx, |p| p.pen_color = i),
                    ));
                }
                let mut weights = choice_group(colors);
                for (label, thick) in [("细线", false), ("粗线", true)] {
                    weights = weights.child(choice(
                        label,
                        self.prefs.thick_pen == thick,
                        colors,
                        cx,
                        move |r, cx| r.set_preference(cx, |p| p.thick_pen = thick),
                    ));
                }
                let mut slots = choice_group(colors);
                for (i, label) in ["签名一", "签名二", "签名三"].into_iter().enumerate() {
                    slots = slots.child(choice(
                        label,
                        self.prefs.signature_slot == i,
                        colors,
                        cx,
                        move |r, cx| {
                            r.set_preference(cx, |p| p.signature_slot = i);
                            r.preview_signature(cx)
                        },
                    ));
                }
                let mut actions = div()
                    .flex()
                    .flex_wrap()
                    .gap_2()
                    .child(button("清空画板", false, colors, cx, |r, cx| {
                        r.clear_signature_pad(cx)
                    }))
                    .child(button("保存签名", false, colors, cx, |r, cx| {
                        r.store_signature(cx)
                    }));
                if self.has_saved_signature() {
                    actions = actions
                        .child(button("载入签名", false, colors, cx, |r, cx| {
                            r.preview_signature(cx)
                        }))
                        .child(button("删除签名", false, colors, cx, |r, cx| {
                            r.remove_signature(cx)
                        }));
                }
                content = content
                    .child(row(colors, "画笔颜色", "用于笔迹、图形和文字标记线。").child(pens))
                    .child(row(colors, "画笔线宽", "用于笔迹和图形边框。").child(weights))
                    .child(
                        row(
                            colors,
                            "常用手写签名",
                            "选择一个签名位，在画板上书写并保存。",
                        )
                        .child(slots),
                    )
                    .child(div().pt_3().child(self.signature_pad(cx)))
                    .child(div().mt_2().child(actions));
            }
            3 => {
                content = content.child(lookup::section(colors, self, cx));
            }
            4 => {
                let history = row(colors, "最近打开", "在本机保留最近打开的 20 份 PDF。").child(
                    button_style("清除阅读记录", false, colors).on_click(
                        cx.listener(|reader, _, window, cx| reader.clear_history(window, cx)),
                    ),
                );
                content = content.child(history);
                if self.session.recent.is_empty() {
                    content = content.child(
                        div()
                            .py_3()
                            .text_sm()
                            .text_color(rgb(colors.muted))
                            .child("暂无阅读记录"),
                    );
                }
                for (i, file) in self.session.recent.iter().enumerate() {
                    let path = file.path.clone();
                    let name = path
                        .file_name()
                        .unwrap_or(path.as_os_str())
                        .to_string_lossy()
                        .into_owned();
                    let full_path = path.display().to_string();
                    let page = file
                        .position
                        .map(|p| format!("第 {} 页", p.page.saturating_add(1)));
                    content = content.child(
                        div()
                            .id(("settings-recent", i))
                            .tab_index(0)
                            .px_2()
                            .py_2()
                            .rounded_md()
                            .cursor_pointer()
                            .flex()
                            .gap_3()
                            .items_center()
                            .hover(move |s| s.bg(rgb(colors.selected)))
                            .focus(move |s| s.border_1().border_color(rgb(colors.accent)))
                            .on_click(cx.listener(move |reader, _, window, cx| {
                                reader.open_from_settings(path.clone(), window, cx)
                            }))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .flex_col()
                                    .child(div().truncate().text_sm().child(name))
                                    .child(
                                        div()
                                            .truncate()
                                            .text_xs()
                                            .text_color(rgb(colors.muted))
                                            .child(full_path),
                                    ),
                            )
                            .when_some(page, |d, page| {
                                d.child(
                                    div()
                                        .flex_none()
                                        .text_xs()
                                        .text_color(rgb(colors.muted))
                                        .child(page),
                                )
                            }),
                    );
                }
                let path = data_dir()
                    .map(|p| p.display().to_string())
                    .unwrap_or_default();
                content = content
                    .child(
                        row(
                            colors,
                            "默认 PDF 应用",
                            "在 Windows 的默认应用设置中选择打开 PDF 的程序。",
                        )
                        .child(button(
                            "设置默认应用",
                            false,
                            colors,
                            cx,
                            |r, cx| match crate::association::register() {
                                Ok(()) => cx.open_url(
                                    "ms-settings:defaultapps?registeredAppUser=PaperRipple",
                                ),
                                Err(e) => {
                                    r.message = format!("无法注册 PDF 打开方式：{e}");
                                    cx.notify();
                                }
                            },
                        )),
                    )
                    .child(row(colors, "本机数据目录", path).child(button(
                        "打开目录",
                        false,
                        colors,
                        cx,
                        |reader, cx| {
                            let result = data_dir().and_then(|path| {
                                std::fs::create_dir_all(&path).map_err(|e| e.to_string())?;
                                cx.open_with_system(&path);
                                Ok(())
                            });
                            if let Err(error) = result {
                                reader.message = error;
                                cx.notify();
                            }
                        },
                    )))
                    .child(row(colors, "离线阅读", "文档渲染和英文查词在本机完成。"));
            }
            _ => {
                content = content
                    .child(row(
                        colors,
                        "PaperRipple",
                        concat!(
                            "Windows PDF 阅读器 · ",
                            env!("CARGO_PKG_VERSION"),
                            "\n© 2026 willimt"
                        ),
                    ))
                    .child(
                        row(colors, "GitHub 仓库", env!("CARGO_PKG_REPOSITORY")).child(button(
                            "打开仓库",
                            false,
                            colors,
                            cx,
                            |_, cx| cx.open_url(env!("CARGO_PKG_REPOSITORY")),
                        )),
                    )
                    .child(updates::section(colors, self.prefs.auto_check_updates, cx))
            }
        }
        if matches!(current, 0..=3) {
            content = content.child(div().mt_5().flex().justify_end().child(button(
                "恢复本页默认设置",
                false,
                colors,
                cx,
                move |r, cx| {
                    r.set_preference(cx, |p| {
                        let defaults = Preferences::default();
                        match current {
                            0 => {
                                p.palette = defaults.palette;
                                p.appearance = defaults.appearance;
                            }
                            1 => {
                                p.default_zoom = defaults.default_zoom;
                                p.default_view = defaults.default_view;
                                p.remember_position = defaults.remember_position;
                                p.restore_on_startup = defaults.restore_on_startup;
                            }
                            2 => {
                                p.highlight_color = defaults.highlight_color;
                                p.pen_color = defaults.pen_color;
                                p.thick_pen = defaults.thick_pen;
                                p.signature_slot = defaults.signature_slot;
                            }
                            3 => {
                                p.lookup_enabled = defaults.lookup_enabled;
                                p.match_lemma = defaults.match_lemma;
                                p.show_phonetic = defaults.show_phonetic;
                            }
                            _ => {}
                        }
                    });
                    if current == 2 {
                        r.preview_signature(cx);
                    }
                },
            )));
        }
        if !self.message.is_empty() {
            content = content.child(
                div()
                    .pt_4()
                    .text_sm()
                    .text_color(rgb(colors.muted))
                    .child(self.message.clone()),
            );
        }
        content
    }
}

fn settings_icon(glyph: &'static str, color: u32) -> Div {
    div()
        .flex_none()
        .font_family("Segoe MDL2 Assets")
        .font_weight(FontWeight::NORMAL)
        .text_size(px(13.))
        .text_color(rgb(color))
        .child(glyph)
}
