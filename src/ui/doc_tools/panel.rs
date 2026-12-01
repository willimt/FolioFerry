use super::*;
use crate::i18n::tr;

impl Reader {
    fn document_button(
        &self,
        id: &'static str,
        label: &'static str,
        c: Colors,
        f: fn(&mut Self, &mut Window, &mut Context<Self>),
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        self.button(
            id,
            label,
            c,
            false,
            move |r, w, cx| {
                w.focus(&r.focus);
                f(r, w, cx);
            },
            cx,
        )
        .justify_start()
        .flex_none()
    }

    fn document_action(
        &self,
        (id, glyph, title, detail): (&'static str, &'static str, &'static str, &'static str),
        c: Colors,
        invoke: fn(&mut Self, &mut Window, &mut Context<Self>),
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        div()
            .id(id)
            .tab_index(0)
            .flex_none()
            .h(px(31.))
            .px(px(8.))
            .flex()
            .items_center()
            .gap(px(10.))
            .rounded_sm()
            .focus(move |d| d.bg(c.selection_background(0.14)))
            .hover(move |d| d.bg(c.canvas))
            .cursor_pointer()
            .child(
                div()
                    .font_family("Segoe MDL2 Assets")
                    .text_size(px(13.))
                    .text_color(c.muted)
                    .child(glyph),
            )
            .child(div().flex_1().child(title))
            .child(div().text_size(px(11.)).text_color(c.muted).child(detail))
            .on_click(cx.listener(move |r, _, w, cx| {
                // Subpages replace the clicked row; keep a live keyboard target.
                w.focus(&r.focus);
                invoke(r, w, cx);
            }))
    }

    fn document_actions(
        &self,
        mut body: Stateful<Div>,
        c: Colors,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let action = |id, glyph, title, detail, invoke| {
            self.document_action((id, glyph, title, detail), c, invoke, cx)
        };
        let divider = || div().flex_none().mx(px(7.)).my(px(3.)).h(px(1.)).bg(c.line);
        body = body
            .child(action(
                "tool-properties",
                "\u{e946}",
                tr("文档属性"),
                "›",
                Self::show_properties,
            ))
            .child(action(
                "tool-organize",
                "\u{e8b7}",
                tr("整理页面"),
                "›",
                Self::organize,
            ))
            .child(action(
                "tool-form",
                "\u{e70f}",
                tr("填写本页表单"),
                "›",
                Self::forms,
            ))
            .child(divider())
            .child(action(
                "tool-ocr",
                "\u{e8d2}",
                tr("识别本页文字"),
                "OCR",
                Self::ocr_page,
            ))
            .child(action(
                "tool-searchable",
                "\u{e8a5}",
                tr("导出可搜索 PDF…"),
                "",
                |r, w, cx| r.tool_save_picker(Save::Searchable, w, cx),
            ))
            .child(action(
                "tool-image",
                "\u{eb9f}",
                tr("导出当前页图片…"),
                "PNG",
                Self::export_page_image,
            ))
            .child(action(
                "tool-capture",
                "\u{e722}",
                tr("复制页面区域"),
                "",
                |r, w, cx| {
                    r.close_doc_tools(w, cx);
                    r.start_crop(w, cx);
                },
            ))
            .child(divider())
            .child(action(
                "tool-print",
                "\u{e749}",
                tr("打印"),
                "›",
                |r, _, cx| {
                    r.tools.panel = Panel::Print;
                    cx.notify();
                },
            ));
        body
    }

    fn organize_page(
        &self,
        mut body: Stateful<Div>,
        c: Colors,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let button = |id, label, f| self.document_button(id, label, c, f, cx);
        body = body
            .child(tr("输出页序"))
            .child(div().text_xs().text_color(c.muted).child(tr(
                "用逗号分隔页码或范围，如 3,1-2,6-4。省略的页将从副本中移除。",
            )));
        if let Some(input) = &self.tools.range {
            body = body.child(
                div()
                    .h(px(30.))
                    .px_2()
                    .rounded_sm()
                    .bg(c.panel)
                    .border_1()
                    .border_color(c.line)
                    .child(input.clone()),
            );
        }
        let mut rotation = div().flex().flex_wrap().gap_1();
        for (n, (id, label)) in [
            ("rotate-0", tr("原方向")),
            ("rotate-90", "90°"),
            ("rotate-180", "180°"),
            ("rotate-270", "270°"),
        ]
        .into_iter()
        .enumerate()
        {
            rotation = rotation.child(self.button(
                id,
                label,
                c,
                self.tools.rotation == n as i32,
                move |r, _, cx| {
                    r.tools.rotation = n as i32;
                    cx.notify();
                },
                cx,
            ));
        }
        body = body
            .child(div().text_xs().text_color(c.muted).child(tr("顺时针旋转")))
            .child(rotation);
        body = body.child(button(
            "page-append",
            tr("追加其他 PDF…"),
            Self::pick_append,
        ));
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
            body = body.child(button(
                "clear-append",
                tr("清空追加列表"),
                |r, _, cx| {
                    r.tools.append.clear();
                    cx.notify();
                },
            ));
        }
        body = body
            .child(
                div()
                    .text_xs()
                    .text_color(c.muted)
                    .child(tr("整理结果另存为 PDF 副本。")),
            )
            .child(button(
                "save-organize",
                tr("保存整理副本…"),
                |r, w, cx| r.tool_save_picker(Save::Organize, w, cx),
            ))
            .child(button(
                "split-per-page",
                tr("逐页拆分到目录…"),
                Self::split_pages,
            ));
        body
    }

    fn form_page(
        &self,
        mut body: Stateful<Div>,
        c: Colors,
        window: &Window,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let button = |id, label, f| self.document_button(id, label, c, f, cx);
        body = body.child(crate::tr_format!(
            "第 {} 页表单",
            "Page {} fields",
            self.tools.field_page + 1
        ));
        for (idx, row) in self.tools.fields.iter().enumerate() {
            let f = &row.field;
            if self.tools.active_field.is_some_and(|(i, _)| i != f.index) {
                continue;
            }
            let name = if f.caption.is_empty() {
                crate::tr_format!("字段 {}", "Field {}", idx + 1)
            } else {
                f.caption.clone()
            };
            if matches!(f.kind, 2 | 3) {
                let selected = !row.input.read(cx).value().is_empty();
                let radio = f.kind == 3;
                let glyph = match (radio, selected) {
                    (true, true) => "\u{eccb}",
                    (true, false) => "\u{ecca}",
                    (false, true) => "\u{e73d}",
                    (false, false) => "\u{e739}",
                };
                body = body.child(
                    div()
                        .id(("form-toggle", idx))
                        .h(px(26.))
                        .flex_none()
                        .px_1()
                        .flex()
                        .items_center()
                        .gap_2()
                        .rounded_sm()
                        .child(
                            div()
                                .font_family("Segoe MDL2 Assets")
                                .text_size(px(15.))
                                .text_color(if selected { c.accent } else { c.muted })
                                .child(glyph),
                        )
                        .child(name)
                        .when(f.readonly, |d| {
                            d.opacity(0.65)
                                .child(div().text_xs().text_color(c.muted).child(tr("只读")))
                        })
                        .when(!f.readonly, |d| {
                            d.tab_index(0)
                                .cursor_pointer()
                                .hover(move |s| s.bg(c.canvas))
                                .focus(move |s| s.bg(c.canvas))
                                .on_click(cx.listener(move |r, _, _, cx| {
                                    let value = if radio || !selected { "✓" } else { "" };
                                    r.edit_field(idx, FieldValue::Text(value.into()), cx);
                                }))
                        }),
                );
                continue;
            }
            body = body.child(
                div()
                    .flex()
                    .gap_2()
                    .text_xs()
                    .text_color(c.muted)
                    .child(name)
                    .when(f.readonly, |d| d.child(tr("只读"))),
            );
            if f.readonly {
                body = body.child(row.input.read(cx).value().to_owned());
                continue;
            }
            if matches!(f.kind, 4 | 5) {
                let mut opts = div().flex().flex_wrap().gap_1();
                let selected_choice = self.tools.edits.selected_choice(self.tools.field_page, f);
                for (j, choice) in f.choices.iter().cloned().enumerate() {
                    let selected = selected_choice == Some(j);
                    let label = if choice.is_empty() {
                        tr("空值").to_owned()
                    } else {
                        choice.clone()
                    };
                    opts = opts.child(
                        div()
                            .id(("form-option", (idx as u64) << 32 | j as u64))
                            .tab_index(0)
                            .px_2()
                            .py_1()
                            .rounded_sm()
                            .border_1()
                            .border_color(if selected { c.accent } else { c.line })
                            .when(selected, |d| {
                                d.text_color(c.accent).bg(c.selection_background(0.10))
                            })
                            .hover(move |d| d.bg(c.canvas))
                            .focus(move |d| d.border_color(c.accent))
                            .cursor_pointer()
                            .child(label)
                            .on_click(cx.listener(move |r, _, _, cx| {
                                r.edit_field(
                                    idx,
                                    FieldValue::Choice {
                                        index: j,
                                        label: choice.clone(),
                                    },
                                    cx,
                                );
                            })),
                    );
                }
                body = body.child(opts);
            } else {
                body = body.child(
                    div()
                        .flex_none()
                        .h(px(if f.multiline { 50. } else { 36. }))
                        .rounded_sm()
                        .bg(c.panel)
                        .border_1()
                        .border_color(if row.input.focus_handle(cx).is_focused(window) {
                            c.accent
                        } else {
                            c.line
                        })
                        .p_1()
                        .child(row.input.clone()),
                );
            }
        }
        if !self.tools.fields.is_empty() {
            body = body
                .child(button(
                    "save-form",
                    tr("保存填写副本…"),
                    |r, w, cx| {
                        r.save_annotations(w, cx);
                    },
                ))
                .child(button(
                    "discard-form",
                    if self.tools.active_field.is_some() {
                        tr("还原此字段")
                    } else {
                        tr("还原本页字段")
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
                tr("查看本页所有字段"),
                |r, _, cx| {
                    r.tools.active_field = None;
                    cx.notify();
                },
            ));
        }
        body
    }

    fn print_page(&self, mut body: Stateful<Div>, c: Colors, cx: &Context<Self>) -> Stateful<Div> {
        let mut scale = div().flex().gap_1();
        for (id, label, actual) in [
            ("print-fit", tr("适合纸张"), false),
            ("print-actual", tr("原始尺寸"), true),
        ] {
            scale = scale.child(self.button(
                id,
                label,
                c,
                self.tools.actual == actual,
                move |r, _, cx| {
                    r.tools.actual = actual;
                    cx.notify();
                },
                cx,
            ));
        }
        body = body
            .child(div().text_xs().text_color(c.muted).child(tr("页面缩放")))
            .child(scale)
            .child(
                self.button(
                    "print-annots",
                    if self.tools.hide_annots {
                        tr("□   打印批注")
                    } else {
                        tr("✓   打印批注")
                    },
                    c,
                    !self.tools.hide_annots,
                    |r, _, cx| {
                        r.tools.hide_annots = !r.tools.hide_annots;
                        cx.notify();
                    },
                    cx,
                )
                .justify_start(),
            )
            .child(self.button(
                "show-printer",
                tr("选择打印机…"),
                c,
                true,
                Self::print_document,
                cx,
            ));
        body
    }

    pub(in crate::ui) fn doc_tools_panel(
        &self,
        c: Colors,
        window: &Window,
        cx: &Context<Self>,
    ) -> Option<Div> {
        if !self.tools.visible {
            return None;
        }
        let at_root = self.tools.panel == Panel::Actions;
        let bounds = window.viewport_size();
        let width = (f32::from(bounds.width) - 16.)
            .min(if at_root { 268. } else { 386. })
            .max(1.);
        let anchor = self.tools_anchor.get();
        let left = if self.focus_mode || anchor.size.width == px(0.) {
            f32::from(bounds.width) - width - 8.
        } else {
            f32::from(anchor.right()) - width
        }
        .clamp(8., (f32::from(bounds.width) - width - 8.).max(8.));
        let top = if self.focus_mode {
            8.
        } else {
            f32::from(anchor.bottom()).max(header::HEIGHT) + 4.
        };
        let button = |id, label, f| self.document_button(id, label, c, f, cx);
        let mut body = div()
            .id("tools-scroll")
            .overflow_y_scroll()
            .min_h_0()
            .flex()
            .flex_col()
            .gap(px(if at_root { 1. } else { 8. }))
            .p(px(if at_root { 5. } else { 12. }))
            .max_h(px((f32::from(bounds.height) - top - 112.).max(72.)));
        if self.tools.busy || self.saving_annotations() {
            body = body.child(tr("正在处理…"));
            if self.tools.task.is_some() {
                body = body.child(button(
                    "cancel-document-tool",
                    tr("取消操作"),
                    |r, _, cx| r.cancel_document_tool(cx),
                ));
            }
        } else {
            match self.tools.panel {
                Panel::Actions => {
                    body = self.document_actions(body, c, cx);
                }
                Panel::Properties => {
                    body = body.child(self.property_rows(c)).child(button(
                        "copy-document-path",
                        tr("复制文件路径"),
                        |r, _, cx| {
                            if let Some(path) = &r.path {
                                cx.write_to_clipboard(ClipboardItem::new_string(
                                    path.display().to_string(),
                                ));
                                r.tools.status = tr("已复制文件路径").into();
                                cx.notify();
                            }
                        },
                    ));
                }
                Panel::Print => {
                    body = self.print_page(body, c, cx);
                }
                Panel::Organize => {
                    body = self.organize_page(body, c, cx);
                }
                Panel::Ocr => {
                    body = body.child(div().text_sm().child(self.tools.text.clone()));
                    if !self.tools.text.is_empty() {
                        body =
                            body.child(button("copy-ocr", tr("复制识别文字"), |r, _, cx| {
                                cx.write_to_clipboard(ClipboardItem::new_string(
                                    r.tools.text.clone(),
                                ));
                            }));
                    }
                }
                Panel::Forms => {
                    body = self.form_page(body, c, window, cx);
                }
            }
        }
        let status = if self.tools.busy {
            ""
        } else {
            &self.tools.status
        };
        let title = match self.tools.panel {
            Panel::Actions => tr("文档工具"),
            Panel::Organize => tr("整理页面"),
            Panel::Forms => tr("填写表单"),
            Panel::Properties => tr("文档属性"),
            Panel::Print => tr("打印"),
            Panel::Ocr => tr("文字识别"),
        };
        Some(
            c.popup()
                .absolute()
                .top(px(top))
                .left(px(left))
                .w(px(width))
                .text_size(px(13.))
                .text_color(c.ink)
                .shadow_lg()
                .occlude()
                .flex()
                .flex_col()
                .on_mouse_down_out(cx.listener(|r, e: &MouseDownEvent, w, cx| {
                    if r.focus_mode || !r.tools_anchor.get().contains(&e.position) {
                        r.close_doc_tools(w, cx);
                    }
                }))
                .child(
                    div()
                        .h(px(38.))
                        .flex_none()
                        .px_2()
                        .flex()
                        .items_center()
                        .gap_1()
                        .border_b_1()
                        .border_color(c.line)
                        .when(!at_root && !self.tools.busy, |d| {
                            d.child(self.header_button(
                                ("tools-back", "\u{e72b}", tr("返回文档工具")),
                                None,
                                false,
                                c,
                                Self::open_doc_tools,
                                cx,
                            ))
                        })
                        .child(
                            div()
                                .pl_1()
                                .flex_1()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(title),
                        )
                        .child(self.header_button(
                            ("close-doc-tools", "\u{e711}", tr("关闭（Esc）")),
                            None,
                            false,
                            c,
                            Self::close_doc_tools,
                            cx,
                        )),
                )
                .child(body)
                .when(!status.is_empty(), |d| {
                    d.child(
                        div()
                            .px_3()
                            .py_2()
                            .border_t_1()
                            .border_color(c.line)
                            .text_xs()
                            .text_color(c.muted)
                            .child(status.to_owned()),
                    )
                }),
        )
    }
}
