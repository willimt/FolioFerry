use crate::{
    find_input::FindInput,
    i18n::{Language, set_language, tr},
    preferences::{Appearance, HighlightColor, Palette, Preferences, data_dir},
    session::Session,
    ui::Reader,
};
use gpui::{
    AnyElement, Context, Div, Entity, Focusable, FontWeight, PathPromptOptions, PromptButton,
    PromptLevel, SharedString, Stateful, Window, WindowAppearance, div, prelude::*, px, rgb,
};
pub(crate) mod corners;
pub(crate) mod lookup;
mod shortcuts;
mod theme;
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

const SHORTCUTS_SECTION: usize = 5;
pub(crate) const UPDATES_SECTION: usize = 6;

const CATEGORIES: [SettingsCategory; 7] = [
    SettingsCategory {
        label: "外观",
        icon: "\u{e771}",
        keywords: "字体 字号 font family text size 界面语言 简体中文 英文 英语 工作区配色 自定义主题 编辑颜色 界面底色 强调色 恢复默认颜色 zed 雾蓝 暖墨 明暗模式 跟随系统 浅色 深色 appearance theme custom palette edit background surface accent reset colors colour rgb hex interface language english simplified chinese workspace colors mist blue warm ink color mode system light dark",
    },
    SettingsCategory {
        label: "阅读",
        icon: "\u{e736}",
        keywords: "新文档 页面显示 默认页面布局 连续滚动 单页 双页含封面 默认缩放 75% 100% 125% 150% 增强文字对比度 正文 字体 小字 清晰度 细笔画 模糊 继续阅读 记住阅读位置 启动时恢复标签 恢复上次的文档标签 reading new documents page display default page layout continuous scroll single page two pages with cover default zoom enhance text contrast sharpness legibility small fonts resume reading remember reading position restore tabs on startup",
    },
    SettingsCategory {
        label: "批注与手写签名",
        icon: "\u{e70f}",
        keywords: "默认高亮颜色 黄色 绿色 粉色 画笔颜色 墨黑 朱红 靛蓝 松绿 画笔线宽 细线 粗线 常用手写签名 签名位置 签名一 签名二 签名三 清空画板 保存签名 载入签名 删除签名 annotations handwritten signatures markup tools default highlight color pen ink vermilion indigo pine stroke width thin thick yellow green pink signature slot clear pad save load delete",
    },
    SettingsCategory {
        label: "词典与查词",
        icon: "\u{e82d}",
        keywords: "双击英文单词查词 右键查词 短语 术语 单词翻译 中文释义 sumatra 英汉词典 汉语词典 内置词库 重试 匹配单词原形 显示音标 自定义词表 导入词表 移除自定义词表 tsv dictionary local dictionaries word lookup phrase term right-click ctrl+shift+d look up words on double-click english–chinese definition download retry match base forms show phonetic symbols custom word list import remove",
    },
    SettingsCategory {
        label: "文件与隐私",
        icon: "\u{e72e}",
        keywords: "最近打开 清除阅读记录 默认 pdf 应用 打开方式 设置默认应用 本机数据目录 打开目录 离线阅读 历史 files privacy reading history recent files clear storage system set default pdf app data folder open folder offline reading",
    },
    shortcuts::CATEGORY,
    SettingsCategory {
        label: "更新与关于",
        icon: "\u{e946}",
        keywords: "页渡 folioferry 版本更新 github 仓库 打开仓库 版权 willimt 自动检查更新 更新清单地址 安装增量更新 第三方许可 查看许可 updates about software updates check for updates automatically manifest url install update github repository copyright project open repository third-party licenses view licenses",
    },
];

fn matching_categories(
    query: &str,
) -> impl Iterator<Item = (usize, &'static SettingsCategory)> + '_ {
    CATEGORIES
        .iter()
        .enumerate()
        .filter(move |(index, category)| {
            category.matches(query) || (*index == SHORTCUTS_SECTION && shortcuts::has_match(query))
        })
}

#[derive(Clone, Copy)]
struct Colors {
    paper: u32,
    panel: u32,
    text: u32,
    muted: u32,
    line: u32,
    selected: u32,
    accent: u32,
    on_accent: u32,
    dark: bool,
    compact: bool,
}

impl Colors {
    fn new(prefs: &Preferences, window: &Window) -> Self {
        let dark = prefs.uses_dark(matches!(
            window.appearance(),
            WindowAppearance::Dark | WindowAppearance::VibrantDark
        ));
        let palette = prefs.palette.resolve(&prefs.custom_theme, dark);
        Self {
            paper: palette.paper,
            panel: palette.panel,
            text: palette.ink,
            muted: palette.muted,
            line: palette.line,
            selected: palette.selected,
            accent: palette.accent,
            on_accent: palette.on_accent,
            dark,
            compact: window.viewport_size().width
                < px(if prefs.language.is_english() {
                    800.
                } else {
                    680.
                }),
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
        .h(px(27.))
        .px(px(10.))
        .rounded(px(4.))
        .cursor_pointer()
        .text_size(gpui::rems(12. / 16.))
        .border_1()
        .border_color(rgb(if selected { colors.accent } else { colors.line }))
        .bg(rgb(if selected {
            colors.selected
        } else {
            colors.paper
        }))
        .text_color(rgb(colors.text))
        .hover(move |style| {
            style
                .bg(rgb(colors.selected))
                .border_color(rgb(colors.muted))
        })
        .focus(move |style| style.border_color(rgb(colors.accent)))
        .child(tr(label))
}

fn choice_group(colors: Colors) -> Div {
    div()
        .min_w_0()
        .flex()
        .flex_wrap()
        .gap(px(1.))
        .p(px(2.))
        .border_1()
        .border_color(rgb(colors.line))
        .rounded(px(5.))
        .bg(rgb(colors.panel))
}

fn choice_style(label: &'static str, selected: bool, colors: Colors) -> Stateful<Div> {
    button_style(label, selected, colors)
        .h(px(23.))
        .px(px(7.))
        .bg(rgb(if selected { colors.paper } else { colors.panel }))
        .border_color(rgb(if selected { colors.line } else { colors.panel }))
        .text_color(rgb(if selected { colors.text } else { colors.muted }))
        .hover(move |s| s.bg(rgb(colors.selected)).border_color(rgb(colors.line)))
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

fn color_choice(
    label: &'static str,
    selected: bool,
    [r, g, b]: [u8; 3],
    colors: Colors,
) -> Stateful<Div> {
    choice_style(label, selected, colors).gap(px(5.)).child(
        div()
            .size(px(9.))
            .rounded_full()
            .border_1()
            .border_color(rgb(colors.line))
            .bg(rgb(u32::from_be_bytes([0, r, g, b]))),
    )
}

fn row(colors: Colors, title: &'static str, hint: &'static str) -> Div {
    row_with_detail(colors, title, tr(hint))
}

fn row_with_detail(colors: Colors, title: &'static str, hint: impl Into<SharedString>) -> Div {
    let hint = hint.into();
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_between()
        .gap(px(16.))
        .when(colors.compact, |d| d.flex_col().items_start().gap(px(7.)))
        .py(px(11.))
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
                        .text_size(gpui::rems(13. / 16.))
                        .font_weight(FontWeight::MEDIUM)
                        .child(tr(title)),
                )
                .when(!hint.is_empty(), |d| {
                    d.child(
                        div()
                            .text_size(gpui::rems(12. / 16.))
                            .text_color(rgb(colors.muted))
                            .child(hint),
                    )
                }),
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
) -> Stateful<Div> {
    let track = div()
        .w(px(30.))
        .h(px(16.))
        .flex_none()
        .rounded_full()
        .px(px(2.))
        .flex()
        .items_center()
        .when(checked, |d| d.justify_end())
        .bg(rgb(if checked { colors.accent } else { colors.line }))
        .child(div().size(px(12.)).rounded_full().bg(rgb(if checked {
            colors.on_accent
        } else {
            colors.muted
        })));
    row(
        Colors {
            compact: false,
            ..colors
        },
        title,
        hint,
    )
    .id(title)
    .child(track)
    .when(enabled, |d| {
        d.tab_index(0)
            .cursor_pointer()
            .hover(move |s| s.bg(rgb(colors.panel)))
            .focus(move |s| s.border_color(rgb(colors.accent)))
            .on_click(cx.listener(move |reader, _, _, cx| {
                reader.set_preference(cx, |p| change(p, !checked));
            }))
    })
    .when(!enabled, |d| d.opacity(0.55))
}

fn section_label(label: &'static str, colors: Colors) -> Div {
    div()
        .pt(px(18.))
        .pb(px(2.))
        .text_size(gpui::rems(11. / 16.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(colors.muted))
        .child(tr(label))
}

fn palette_preview(
    palette: Palette,
    label: &'static str,
    prefs: &Preferences,
    colors: Colors,
    cx: &Context<Reader>,
) -> Stateful<Div> {
    let selected = prefs.palette == palette;
    let preview = palette.resolve(&prefs.custom_theme, colors.dark);
    let (paper, sidebar, surface, ink, line, accent) = (
        preview.paper,
        preview.panel,
        preview.canvas,
        preview.ink,
        preview.line,
        preview.accent,
    );
    let sample = div()
        .h(px(55.))
        .w_full()
        .overflow_hidden()
        .flex()
        .flex_col()
        .border_b_1()
        .border_color(rgb(colors.line))
        .child(
            div()
                .h(px(9.))
                .flex_none()
                .bg(rgb(sidebar))
                .border_b_1()
                .border_color(rgb(line)),
        )
        .child(
            div()
                .flex()
                .flex_1()
                .bg(rgb(surface))
                .child(
                    div()
                        .w(px(22.))
                        .h_full()
                        .bg(rgb(sidebar))
                        .border_r_1()
                        .border_color(rgb(line))
                        .child(
                            div()
                                .mt(px(7.))
                                .mx(px(4.))
                                .h(px(3.))
                                .rounded_sm()
                                .bg(rgb(accent)),
                        ),
                )
                .child(
                    div().flex_1().flex().justify_center().pt(px(6.)).child(
                        div()
                            .w(px(44.))
                            .h_full()
                            .bg(rgb(paper))
                            .border_1()
                            .border_color(rgb(line))
                            .p(px(5.))
                            .child(div().h(px(3.)).w(px(19.)).bg(rgb(ink)))
                            .child(div().mt(px(4.)).h(px(2.)).bg(rgb(line)))
                            .child(div().mt(px(3.)).h(px(2.)).bg(rgb(line))),
                    ),
                ),
        );
    div()
        .id(label)
        .tab_index(0)
        .min_w_0()
        .flex_1()
        .rounded(px(5.))
        .overflow_hidden()
        .border_1()
        .border_color(rgb(if selected { colors.accent } else { colors.line }))
        .bg(rgb(if selected {
            colors.selected
        } else {
            colors.paper
        }))
        .cursor_pointer()
        .hover(move |s| s.border_color(rgb(colors.accent)))
        .focus(move |s| s.bg(rgb(colors.selected)).border_color(rgb(colors.accent)))
        .on_click(
            cx.listener(move |reader, _, _, cx| reader.set_preference(cx, |p| p.palette = palette)),
        )
        .child(sample)
        .child(
            div()
                .h(px(25.))
                .px(px(8.))
                .flex()
                .items_center()
                .justify_between()
                .text_size(gpui::rems(12. / 16.))
                .child(tr(label))
                .when(selected, |d| {
                    d.child(settings_icon("\u{e73e}", colors.accent))
                }),
        )
}

impl Reader {
    pub(crate) fn refresh_shared_data(&mut self, cx: &mut Context<Self>) {
        match Session::load() {
            Ok(latest) => self.session = latest,
            Err(error) => self.message = error,
        }
        match Preferences::load() {
            Ok(latest) => {
                set_language(latest.language);
                updates::set_automatic(latest.auto_check_updates, cx);
                self.apply_preferences(latest, cx);
            }
            Err(error) => self.message = error,
        }
        cx.notify();
    }

    fn choose_ui_font(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let dialog = crate::typography::pick(
            w,
            cx,
            &self.prefs,
            self.prefs.ui_font.clone(),
            self.prefs.ui_font_size,
            (crate::typography::UI_MIN, crate::typography::UI_MAX),
        );
        cx.spawn_in(w, async move |this, cx| {
            let choice = dialog.await;
            let _ = this.update(cx, |r, cx| match choice {
                Ok(Some((family, size))) => r.set_preference(cx, |p| {
                    p.ui_font = family;
                    p.ui_font_size = size;
                }),
                Err(e) => {
                    r.message = e;
                    cx.notify();
                }
                Ok(None) => {}
            });
        })
        .detach();
    }

    fn clear_history(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let answer = window.prompt(
            PromptLevel::Warning,
            tr("清除阅读记录？"),
            Some(tr("清除最近文件、阅读位置和启动恢复记录。当前标签可继续阅读，重新打开文件后才会再次记录。")),
            &[
                PromptButton::Cancel(tr("取消").into()),
                PromptButton::Ok(tr("清除").into()),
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
                set_language(next.language);
                updates::set_automatic(next.auto_check_updates, cx);
                self.apply_preferences(next, cx);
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
        shortcut_scroll: &gpui::ScrollHandle,
    ) -> Div {
        let colors = Colors::new(&self.prefs, window);
        let query = filter.read(cx).value().trim().to_lowercase();
        let matches: Vec<_> = matching_categories(&query).collect();
        let current = matches
            .iter()
            .find(|(i, _)| *i == self.settings_tab)
            .or(matches.first())
            .map(|(i, _)| *i);
        let search_focus = filter.focus_handle(cx);
        let click_focus = search_focus.clone();
        let clear_filter = filter.clone();
        let search = div()
            .id("settings-search")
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
            .text_size(gpui::rems(13. / 16.))
            .on_click(move |_, window, _| window.focus(&click_focus))
            .child(settings_icon("\u{e721}", colors.muted))
            .child(div().flex_1().min_w_0().child(filter.clone()))
            .when(!filter.read(cx).value().is_empty(), |d| {
                d.child(
                    div()
                        .id("clear-settings-filter")
                        .tab_index(0)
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
        for (index, category) in matches {
            if query.is_empty() && matches!(index, 0 | 4) {
                let group = if index == 0 { "偏好设置" } else { "应用" };
                sections = sections.child(
                    div()
                        .flex_none()
                        .px(px(9.))
                        .pt(px(if index == 0 { 2. } else { 16. }))
                        .pb(px(4.))
                        .text_size(gpui::rems(11. / 16.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(colors.muted))
                        .child(tr(group)),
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
                    .text_size(gpui::rems(13. / 16.))
                    .cursor_pointer()
                    .when(selected, |d| {
                        d.bg(rgb(colors.selected)).font_weight(FontWeight::SEMIBOLD)
                    })
                    .hover(move |style| style.bg(rgb(colors.selected)))
                    .focus(move |style| style.border_color(rgb(colors.accent)))
                    .on_click(cx.listener(move |reader, _, _, cx| {
                        if reader.settings_tab != index {
                            reader.message.clear();
                        }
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
                    .child(div().truncate().child(tr(category.label))),
            );
        }
        let nav = div()
            .flex_none()
            .min_h_0()
            .flex()
            .flex_col()
            .gap(px(12.))
            .px(px(8.))
            .py(px(10.))
            .w(px(if colors.compact {
                150.
            } else if self.prefs.language.is_english() {
                204.
            } else {
                184.
            }))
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
                let pad = px(if colors.compact { 16. } else { 26. });
                div()
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .h(px(47.))
                            .flex_none()
                            .flex()
                            .items_center()
                            .px(pad)
                            .border_b_1()
                            .border_color(rgb(colors.line))
                            .child(
                                div()
                                    .max_w(px(760.))
                                    .mx_auto()
                                    .w_full()
                                    .flex()
                                    .items_center()
                                    .gap(px(9.))
                                    .child(settings_icon(CATEGORIES[index].icon, colors.muted))
                                    .child(
                                        div()
                                            .text_size(gpui::rems(16. / 16.))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .child(tr(CATEGORIES[index].label)),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .id(("settings-scroll", index))
                            .flex_1()
                            .min_w_0()
                            .min_h_0()
                            .overflow_y_scroll()
                            .when(index == SHORTCUTS_SECTION, |d| {
                                d.track_scroll(shortcut_scroll)
                            })
                            .px(pad)
                            .pb(px(28.))
                            .child(if index == SHORTCUTS_SECTION {
                                shortcuts::page(&query, self.prefs.language, colors)
                            } else {
                                self.settings_content(index, colors, window, cx)
                            }),
                    )
                    .into_any_element()
            }
            None => div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .text_size(gpui::rems(14. / 16.))
                .text_color(rgb(colors.muted))
                .child(tr("没有找到匹配的设置"))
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
            .when(current == Some(SHORTCUTS_SECTION), |body| {
                let scroll = shortcut_scroll.clone();
                let search_focus = filter.focus_handle(cx);
                body.on_key_down(move |event: &gpui::KeyDownEvent, window, cx| {
                    if search_focus.is_focused(window) || event.keystroke.modifiers.modified() {
                        return;
                    }
                    let offset = scroll.offset();
                    let bottom = -scroll.max_offset().height;
                    let line = px(34.);
                    let page = (scroll.bounds().size.height - line).max(line);
                    let y = match event.keystroke.key.as_str() {
                        "up" => offset.y + line,
                        "down" => offset.y - line,
                        "pageup" => offset.y + page,
                        "pagedown" => offset.y - page,
                        "home" => px(0.),
                        "end" => bottom,
                        _ => return,
                    };
                    scroll.set_offset(gpui::point(offset.x, y.clamp(bottom, px(0.))));
                    window.refresh();
                    window.prevent_default();
                    cx.stop_propagation();
                })
            })
            .child(nav)
            .child(body)
    }

    fn settings_content(
        &self,
        current: usize,
        colors: Colors,
        window: &Window,
        cx: &Context<Self>,
    ) -> Div {
        let mut content = div().max_w(px(760.)).mx_auto().w_full().flex().flex_col();
        match current {
            0 => {
                let mut languages = choice_group(colors);
                for (label, language) in [("简体中文", Language::ZhCn), ("English", Language::En)]
                {
                    languages = languages.child(choice(
                        label,
                        self.prefs.language == language,
                        colors,
                        cx,
                        move |r, cx| r.set_preference(cx, |p| p.language = language),
                    ));
                }
                let columns = if window.viewport_size().width < px(650.) {
                    2
                } else {
                    4
                };
                let presets = [
                    ("Zed", Palette::Zed),
                    ("雾蓝", Palette::Fresh),
                    ("暖墨", Palette::Ink),
                    ("自定义", Palette::Custom),
                ];
                let palettes = div()
                    .flex()
                    .flex_col()
                    .flex_none()
                    .gap(px(7.))
                    .pt(px(9.))
                    .pb(px(12.))
                    .children(presets.chunks(columns).map(|group| {
                        div()
                            .flex()
                            .flex_none()
                            .w_full()
                            .h(px(82.))
                            .gap(px(7.))
                            .children(group.iter().map(|&(name, palette)| {
                                palette_preview(palette, name, &self.prefs, colors, cx)
                            }))
                    }));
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
                    .child(section_label("工作区配色", colors))
                    .child(palettes)
                    .when(self.prefs.palette == Palette::Custom, |d| {
                        d.child(theme::editor(&self.prefs.custom_theme, colors, cx))
                    })
                    .child(row(colors, "明暗模式", "PDF 页面保留文档原色。").child(modes))
                    .child(row(colors, "界面语言", "").child(languages))
                    .child(
                        row_with_detail(
                            colors,
                            "界面字体",
                            format!("{} · {} pt", self.prefs.ui_font, self.prefs.ui_font_size),
                        )
                        .child(
                            button_style("选择字体和字号", false, colors)
                                .on_click(cx.listener(|r, _, w, cx| r.choose_ui_font(w, cx))),
                        ),
                    );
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
                content = content.child(section_label("页面显示", colors)).child(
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
                        "增强文字对比度",
                        "让深色小字的细笔画更容易辨认。",
                        self.prefs.enhance_text,
                        true,
                        cx,
                        |p, value| p.enhance_text = value,
                    ))
                    .child(section_label("继续阅读", colors))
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
                        "启动时恢复标签",
                        "重新打开上次的文档，并选中离开时的标签。",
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
                    choices = choices.child(
                        color_choice(
                            label,
                            color == self.prefs.highlight_color,
                            color.rgb(),
                            colors,
                        )
                        .on_click(cx.listener(move |reader, _, _, cx| {
                            reader.set_preference(cx, |p| p.highlight_color = color);
                        })),
                    );
                }
                content = content.child(section_label("标记工具", colors)).child(
                    row(colors, "默认高亮颜色", "用于下一次添加的文字高亮。").child(choices),
                );
                let mut pens = choice_group(colors);
                for (i, label) in ["墨黑", "朱红", "靛蓝", "松绿"].into_iter().enumerate() {
                    pens = pens.child(
                        color_choice(
                            label,
                            self.prefs.pen_color == i,
                            crate::ui::markup::INKS[i],
                            colors,
                        )
                        .on_click(cx.listener(move |reader, _, _, cx| {
                            reader.set_preference(cx, |p| p.pen_color = i)
                        })),
                    );
                }
                let mut weights = choice_group(colors);
                for (label, thick) in [("细线", false), ("粗线", true)] {
                    weights = weights.child(
                        choice_style(label, self.prefs.thick_pen == thick, colors)
                            .gap(px(5.))
                            .child(
                                div()
                                    .w(px(12.))
                                    .h(px(if thick { 3. } else { 1. }))
                                    .rounded_full()
                                    .bg(rgb(colors.text)),
                            )
                            .on_click(cx.listener(move |reader, _, _, cx| {
                                reader.set_preference(cx, |p| p.thick_pen = thick)
                            })),
                    );
                }
                let mut slots = choice_group(colors);
                for (i, label) in ["签名一", "签名二", "签名三"].into_iter().enumerate() {
                    slots = slots.child(choice(
                        label,
                        self.prefs.signature_slot == i,
                        colors,
                        cx,
                        move |r, cx| {
                            if r.prefs.signature_slot == i {
                                return;
                            }
                            r.set_preference(cx, |p| p.signature_slot = i);
                            if r.prefs.signature_slot == i {
                                r.preview_signature(cx);
                            }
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
                    .child(button("保存签名", true, colors, cx, |r, cx| {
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
                    .child(section_label("手写签名", colors))
                    .child(
                        row(colors, "签名位置", "选择一个签名位，在画板上书写并保存。")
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
                content = content
                    .child(section_label("阅读历史", colors))
                    .child(history);
                if self.session.recent.is_empty() {
                    content = content.child(
                        div()
                            .py_3()
                            .text_sm()
                            .text_color(rgb(colors.muted))
                            .child(tr("暂无阅读记录")),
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
                    let page = file.position.map(|p| {
                        crate::tr_format!("第 {} 页", "Page {}", p.page.saturating_add(1))
                    });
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
                            .child(settings_icon("\u{e8a5}", colors.muted))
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
                    .child(section_label("本机存储与系统", colors))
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
                                    "ms-settings:defaultapps?registeredAppUser=FolioFerry",
                                ),
                                Err(e) => {
                                    r.message = crate::tr_format!(
                                        "无法注册 PDF 打开方式：{e}",
                                        "Could not register FolioFerry for PDFs: {e}"
                                    );
                                    cx.notify();
                                }
                            },
                        )),
                    )
                    .child(row_with_detail(colors, "本机数据目录", path).child(button(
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
                    .child(
                        div()
                            .py(px(16.))
                            .border_b_1()
                            .border_color(rgb(colors.line))
                            .flex()
                            .items_center()
                            .gap(px(12.))
                            .child(
                                div()
                                    .size(px(40.))
                                    .rounded(px(7.))
                                    .bg(rgb(colors.selected))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .child(gpui::img(self.icon.clone()).size(px(27.))),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .child(
                                        div()
                                            .text_size(gpui::rems(16. / 16.))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .child(tr("页渡 · FolioFerry")),
                                    )
                                    .child(
                                        div()
                                            .text_size(gpui::rems(12. / 16.))
                                            .text_color(rgb(colors.muted))
                                            .child(tr("Windows PDF 阅读器 · © 2026 willimt")),
                                    ),
                            )
                            .child(
                                div()
                                    .text_size(gpui::rems(12. / 16.))
                                    .text_color(rgb(colors.muted))
                                    .child(concat!("v", env!("CARGO_PKG_VERSION"))),
                            ),
                    )
                    .child(updates::section(
                        colors,
                        self.prefs.auto_check_updates,
                        window,
                        cx,
                    ))
                    .child(section_label("项目信息", colors))
                    .child(
                        row(colors, "GitHub 仓库", "页渡 · FolioFerry").child(button(
                            "打开仓库",
                            false,
                            colors,
                            cx,
                            |_, cx| cx.open_url(env!("CARGO_PKG_REPOSITORY")),
                        )),
                    )
                    .child(updates::licenses(colors, cx));
            }
        }
        if matches!(current, 0..=3) {
            content = content.child(div().mt_5().flex().justify_end().child(button(
                "恢复本页默认设置",
                false,
                colors,
                cx,
                move |r, cx| {
                    let previous_slot = r.prefs.signature_slot;
                    r.set_preference(cx, |p| {
                        let defaults = Preferences::default();
                        match current {
                            0 => {
                                p.language = defaults.language;
                                p.ui_font = defaults.ui_font;
                                p.ui_font_size = defaults.ui_font_size;
                                p.palette = defaults.palette;
                                p.appearance = defaults.appearance;
                            }
                            1 => {
                                p.default_zoom = defaults.default_zoom;
                                p.default_view = defaults.default_view;
                                p.enhance_text = defaults.enhance_text;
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
                    if current == 2 && r.prefs.signature_slot != previous_slot {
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

#[cfg(test)]
mod tests {
    use super::{SHORTCUTS_SECTION, UPDATES_SECTION, matching_categories};

    #[test]
    fn visible_setting_names_find_their_category() {
        for (index, query) in [
            (0, "工作区配色"),
            (0, "english"),
            (0, "界面语言"),
            (1, "restore tabs"),
            (2, "save signature"),
            (3, "import word list"),
            (4, "default pdf app"),
            (SHORTCUTS_SECTION, "keyboard shortcuts"),
            (SHORTCUTS_SECTION, "ctrl+shift+t"),
            (UPDATES_SECTION, "view licenses"),
            (1, "双页含封面"),
            (1, "125%"),
            (1, "启动时恢复标签"),
            (2, "签名位置"),
            (2, "保存签名"),
            (3, "导入词表"),
            (4, "默认 pdf 应用"),
            (SHORTCUTS_SECTION, "快捷键"),
            (SHORTCUTS_SECTION, "截图 ctrl+s"),
            (UPDATES_SECTION, "查看许可"),
        ] {
            assert!(
                matching_categories(query).any(|(category, _)| category == index),
                "missing settings search result for {query}"
            );
        }
    }
}
