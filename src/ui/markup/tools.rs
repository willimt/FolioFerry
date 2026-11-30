use super::*;
use std::{fs, io::Cursor};

impl Reader {
    pub(in crate::ui) fn markup_panel(
        &self,
        c: Colors,
        w: &Window,
        cx: &Context<Self>,
    ) -> Option<Div> {
        if !self.markup.panel {
            return None;
        }
        let top = header::HEIGHT + self.tab_height() + 6.;
        let mut body = div().flex().flex_col().gap_2().p_3().child(
            div()
                .flex()
                .items_center()
                .child(div().flex_1().text_sm().child(if self.markup.summary {
                    "批注列表"
                } else {
                    "批注工具"
                }))
                .child(self.button(
                    "close-ink-panel",
                    "关闭",
                    c,
                    false,
                    |r, _, cx| r.toggle_markup(cx),
                    cx,
                )),
        );
        if self.markup.summary {
            let rows = self.summary_rows();
            let mut filters = div().flex().gap_1();
            for (i, label) in ["全部", "标记", "便签", "图文"].into_iter().enumerate() {
                filters = filters.child(self.button(
                    ["sum-all", "sum-marks", "sum-notes", "sum-graphics"][i],
                    label,
                    c,
                    self.markup.filter == i as u8,
                    move |r, _, cx| {
                        r.markup.filter = i as u8;
                        r.markup.summary_page = 0;
                        cx.notify()
                    },
                    cx,
                ));
            }
            body = body.child(filters);
            let mut list = div().flex().flex_col();
            let pages = rows.len().div_ceil(64);
            let index = self.markup.summary_page.min(pages.saturating_sub(1));
            if pages > 1 {
                let mut navigation = div().flex().items_center().gap_2();
                if index > 0 {
                    navigation = navigation.child(self.button(
                        "summary-prev",
                        "上一组",
                        c,
                        false,
                        move |r, _, cx| {
                            r.markup.summary_page = index - 1;
                            cx.notify()
                        },
                        cx,
                    ));
                }
                navigation = navigation.child(format!("{} / {}", index + 1, pages));
                if index + 1 < pages {
                    navigation = navigation.child(self.button(
                        "summary-next",
                        "下一组",
                        c,
                        false,
                        move |r, _, cx| {
                            r.markup.summary_page = index + 1;
                            cx.notify()
                        },
                        cx,
                    ));
                }
                body = body.child(navigation);
            }
            for (i, (page, text)) in rows.iter().enumerate().skip(index * 64).take(64) {
                let page = *page;
                list = list.child(
                    div()
                        .id(("summary-item", i))
                        .py_1()
                        .text_sm()
                        .truncate()
                        .cursor_pointer()
                        .hover(move |s| s.bg(c.canvas))
                        .child(format!("{}    {}", page + 1, text))
                        .on_click(cx.listener(move |r, _, _, cx| r.go_to(page, cx))),
                );
            }
            if self.markup.loading {
                body = body.child(div().text_xs().child(format!(
                    "正在读取批注  {} / {}",
                    self.markup.scanned, self.count
                )));
            }
            body = body
                .child(if rows.is_empty() {
                    div().text_sm().child("没有匹配的批注。")
                } else {
                    list
                })
                .child(self.button(
                    "summary-save",
                    "导出摘要",
                    c,
                    false,
                    |r, _, cx| r.export_summary(cx),
                    cx,
                ))
                .child(self.button(
                    "summary-back",
                    "返回工具",
                    c,
                    false,
                    |r, _, cx| {
                        r.markup.summary = false;
                        cx.notify()
                    },
                    cx,
                ));
        } else {
            if self.can_annotate {
                let mut shapes = div().flex().flex_wrap().gap_1();
                for (id, kind) in [
                    ("draw-ink", Kind::Ink),
                    ("draw-rect", Kind::Rectangle),
                    ("draw-ellipse", Kind::Ellipse),
                    ("draw-arrow", Kind::Arrow),
                ] {
                    shapes = shapes.child(self.button(
                        id,
                        kind.label(),
                        c,
                        self.markup.mode == Some(kind),
                        move |r, w, cx| r.select_draw(kind, w, cx),
                        cx,
                    ));
                }
                body = body.child(shapes);
                if self.has_selection() {
                    let mut row = div().flex().gap_1();
                    for (id, label, style) in [
                        ("line-highlight", "高亮", TextStyle::Highlight),
                        ("line-underline", "下划线", TextStyle::Underline),
                        ("line-strike", "删除线", TextStyle::Strike),
                    ] {
                        row = row.child(self.button(
                            id,
                            label,
                            c,
                            false,
                            move |r, _, cx| {
                                r.markup.text_style = style;
                                r.mark_selection(cx);
                                r.markup.panel = false;
                                cx.notify()
                            },
                            cx,
                        ));
                    }
                    body = body.child(row);
                }
                let mut colors = div().flex().gap_2().items_center();
                for (i, [r, g, b]) in INKS.into_iter().enumerate() {
                    colors = colors.child(
                        div()
                            .id(("ink-color", i))
                            .size(px(20.))
                            .rounded_full()
                            .border_2()
                            .border_color(if self.prefs.pen_color == i {
                                c.accent
                            } else {
                                c.panel
                            })
                            .bg(rgb(u32::from_be_bytes([0, r, g, b])))
                            .cursor_pointer()
                            .on_click(cx.listener(move |r, _, _, cx| {
                                r.set_preference(cx, |p| p.pen_color = i)
                            })),
                    );
                }
                body = body.child(colors.child(self.button(
                    "line-weight",
                    if self.prefs.thick_pen {
                        "粗线"
                    } else {
                        "细线"
                    },
                    c,
                    false,
                    |r, _, cx| r.set_preference(cx, |p| p.thick_pen = !p.thick_pen),
                    cx,
                )));
                let row = div()
                    .flex()
                    .flex_wrap()
                    .gap_1()
                    .child(self.button(
                        "draw-sign",
                        "手写签名",
                        c,
                        self.markup.pad,
                        |r, _, cx| {
                            r.markup.pad = !r.markup.pad;
                            r.markup.text_input = None;
                            cx.notify()
                        },
                        cx,
                    ))
                    .child(self.button(
                        "import-sign",
                        "图片签名",
                        c,
                        false,
                        |r, w, cx| r.import_stamp(w, cx),
                        cx,
                    ))
                    .child(self.button(
                        "free-text",
                        "文本框",
                        c,
                        self.markup.text_input.is_some(),
                        |r, w, cx| {
                            let i = cx.new(|cx| FindInput::note(String::new(), cx));
                            w.focus(&i.focus_handle(cx));
                            r.markup.text_input = Some(i);
                            r.markup.pad = false;
                            cx.notify()
                        },
                        cx,
                    ));
                body = body.child(row);
                if self.markup.pad {
                    body = body.child(self.signature_pad(cx)).child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_1()
                            .child(self.button(
                                "sign-place",
                                "放到页面",
                                c,
                                true,
                                |r, w, cx| r.use_signature(w, cx),
                                cx,
                            ))
                            .child(self.button(
                                "sign-store",
                                "存为常用",
                                c,
                                false,
                                |r, _, cx| r.store_signature(cx),
                                cx,
                            ))
                            .child(self.button(
                                "sign-clear",
                                "清空",
                                c,
                                false,
                                |r, _, cx| {
                                    r.markup.sample.clear();
                                    cx.notify()
                                },
                                cx,
                            ))
                            .child(self.button(
                                "sign-load",
                                "使用常用",
                                c,
                                false,
                                |r, w, cx| r.load_signature(w, cx),
                                cx,
                            ))
                            .child(self.button(
                                "sign-forget",
                                "删除常用",
                                c,
                                false,
                                |r, _, cx| r.remove_signature(cx),
                                cx,
                            )),
                    );
                }
                if let Some(input) = &self.markup.text_input {
                    body = body
                        .child(
                            div()
                                .h(px(84.))
                                .border_1()
                                .border_color(c.line)
                                .child(input.clone()),
                        )
                        .child(self.button(
                            "place-text",
                            "放置文本",
                            c,
                            true,
                            |r, w, cx| r.prepare_text(w, cx),
                            cx,
                        ));
                }
            }
            body = body.child(self.button(
                "show-annotations",
                "批注列表",
                c,
                false,
                |r, _, cx| {
                    r.markup.summary = true;
                    r.load_summary(cx);
                    cx.notify()
                },
                cx,
            ));
        }
        Some(
            div()
                .absolute()
                .right(px(8.))
                .top(px(top))
                .w(px(304.))
                .border_1()
                .border_color(c.line)
                .rounded_md()
                .shadow_md()
                .bg(c.panel)
                .occlude()
                .child(
                    div()
                        .id("markup-scroll")
                        .max_h((w.viewport_size().height - px(top + 44.)).max(px(96.)))
                        .overflow_y_scroll()
                        .child(body),
                ),
        )
    }
    pub(crate) fn signature_pad(&self, cx: &Context<Self>) -> Stateful<Div> {
        let area = self.markup.pad_bounds.clone();
        let reader = cx.entity();
        div()
            .id("signature-pad")
            .w_full()
            .max_w(px(440.))
            .h(px(98.))
            .rounded_sm()
            .border_1()
            .border_color(rgb(0xb8bdc4))
            .bg(white())
            .cursor(CursorStyle::Crosshair)
            .child(
                canvas(
                    move |b, _, _| area.set(b),
                    move |b, _, w, cx| {
                        let r = reader.read(cx);
                        paint_paths(
                            &r.markup.sample,
                            b,
                            r.ink_color(),
                            if r.prefs.thick_pen { 2.8 } else { 1.4 },
                            false,
                            w,
                        );
                    },
                )
                .size_full(),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|r, e: &MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                    r.markup.drawing_pad = true;
                    let p = r.pad_vertex(e.position);
                    r.markup.sample.push(vec![p]);
                    cx.notify()
                }),
            )
            .on_mouse_move(cx.listener(|r, e: &MouseMoveEvent, _, cx| {
                if r.markup.drawing_pad {
                    if e.pressed_button == Some(MouseButton::Left) {
                        r.markup_move(e.position, cx);
                    } else {
                        r.markup.drawing_pad = false;
                    }
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|r, e: &MouseUpEvent, _, cx| {
                    if r.markup.drawing_pad {
                        r.markup_up(e.position, cx);
                        cx.stop_propagation();
                    }
                }),
            )
    }
    fn signature_data(&self) -> Result<TemplateData, String> {
        let b = self.markup.pad_bounds.get();
        let dims = [f32::from(b.size.width), f32::from(b.size.height)];
        let mut strokes = self.markup.sample.clone();
        strokes.retain(|s| s.len() > 1);
        for path in &mut strokes {
            for v in path {
                v[0] *= dims[0];
                v[1] *= dims[1];
            }
        }
        normalize(strokes).ok_or_else(|| "请先在签名框内书写。".into())
    }
    pub(crate) fn has_saved_signature(&self) -> bool {
        signature_path(self.prefs.signature_slot).is_ok_and(|p| p.is_file())
    }
    pub(crate) fn clear_signature_pad(&mut self, cx: &mut Context<Self>) {
        self.markup.sample.clear();
        cx.notify();
    }
    pub(crate) fn store_signature(&mut self, cx: &mut Context<Self>) {
        let result = self.signature_data().and_then(|data| {
            let path = signature_path(self.prefs.signature_slot)?;
            fs::create_dir_all(path.parent().unwrap()).map_err(|e| e.to_string())?;
            crate::preferences::write_atomic(
                &path,
                &serde_json::to_vec(&data).map_err(|e| e.to_string())?,
            )
            .map_err(|e| e.to_string())
        });
        self.message = result
            .err()
            .unwrap_or_else(|| "常用签名已保存到本机。".into());
        cx.notify();
    }
    pub(crate) fn remove_signature(&mut self, cx: &mut Context<Self>) {
        let result =
            signature_path(self.prefs.signature_slot).and_then(|p| match fs::remove_file(p) {
                Ok(()) => Ok(()),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
                Err(e) => Err(e.to_string()),
            });
        self.markup.sample.clear();
        self.message = result.err().unwrap_or_else(|| "已移除常用签名。".into());
        cx.notify();
    }
    pub(crate) fn preview_signature(&mut self, cx: &mut Context<Self>) {
        self.markup.sample.clear();
        if let Ok(data) = self.read_signature() {
            let b = self.markup.pad_bounds.get();
            let aspect = (f32::from(b.size.width) / f32::from(b.size.height).max(1.)).max(1.);
            let w = (data.aspect / aspect).min(1.) * 0.8;
            let h = (aspect / data.aspect).min(1.) * 0.8;
            self.markup.sample = data
                .paths
                .into_iter()
                .map(|path| {
                    path.into_iter()
                        .map(|[x, y]| [(1. - w) * 0.5 + w * x, (1. - h) * 0.5 + h * y])
                        .collect()
                })
                .collect();
        }
        cx.notify();
    }
    fn use_signature(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let data = match self.signature_data() {
            Ok(d) => d,
            Err(e) => {
                self.message = e;
                cx.notify();
                return;
            }
        };
        self.markup.template = Some(Template {
            data,
            picture: None,
            caption: None,
        });
        self.select_draw(Kind::Signature, w, cx);
    }
    fn read_signature(&self) -> Result<TemplateData, String> {
        let bytes = fs::read(signature_path(self.prefs.signature_slot)?)
            .map_err(|_| "尚未保存常用签名。".to_owned())?;
        match serde_json::from_slice::<TemplateData>(&bytes) {
            Ok(data)
                if data.aspect.is_finite()
                    && data.aspect > 0.
                    && data.paths.iter().any(|p| p.len() > 1)
                    && data
                        .paths
                        .iter()
                        .flatten()
                        .flatten()
                        .all(|n| (0.0..=1.).contains(n)) =>
            {
                Ok(data)
            }
            _ => Err("签名数据损坏。".into()),
        }
    }
    fn load_signature(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        match self.read_signature() {
            Ok(data) => {
                self.markup.template = Some(Template {
                    data,
                    picture: None,
                    caption: None,
                });
                self.select_draw(Kind::Signature, w, cx);
            }
            Err(e) => {
                self.message = e;
                cx.notify();
            }
        }
    }
    fn import_stamp(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let picked = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("选择 PNG 或 JPEG 签名图像".into()),
        });
        cx.spawn_in(w, async move |this, cx| {
            let Some(path) = picked
                .await
                .ok()
                .and_then(Result::ok)
                .flatten()
                .and_then(|p| p.into_iter().next())
            else {
                return;
            };
            let result = cx
                .background_executor()
                .spawn(async move { load_picture(path) })
                .await;
            let _ = this.update_in(cx, |r, w, cx| match result {
                Ok(pic) => {
                    let pic = Arc::new(pic);
                    r.markup.images.insert(
                        Arc::as_ptr(&pic) as usize,
                        Arc::new(gpui::Image::from_bytes(ImageFormat::Png, pic.png.clone())),
                    );
                    let data = TemplateData {
                        paths: vec![vec![[0., 0.], [1., 1.]]],
                        aspect: pic.width as f32 / pic.height as f32,
                    };
                    r.markup.template = Some(Template {
                        data,
                        picture: Some(pic),
                        caption: None,
                    });
                    r.select_draw(Kind::Stamp, w, cx);
                }
                Err(e) => {
                    r.message = e;
                    cx.notify()
                }
            });
        })
        .detach();
    }
    fn prepare_text(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let text = self
            .markup
            .text_input
            .as_ref()
            .unwrap()
            .read(cx)
            .value()
            .trim()
            .to_owned();
        match lettering::outline(&text) {
            Ok(data) => {
                self.markup.template = Some(Template {
                    data,
                    picture: None,
                    caption: Some(text),
                });
                self.select_draw(Kind::Text, w, cx)
            }
            Err(e) => {
                self.message = e;
                cx.notify()
            }
        }
    }
}
impl Reader {
    fn load_summary(&mut self, cx: &mut Context<Self>) {
        if self.markup.loading || self.markup.scanned == self.count {
            return;
        }
        self.markup.loading = true;
        let id = self.document_id;
        cx.spawn(async move |this, cx| {
            loop {
                let Ok(Some(rx)) = this.update(cx, |r, _| {
                    (r.document_id == id
                        && r.markup.panel
                        && r.markup.summary
                        && r.markup.scanned < r.count)
                        .then(|| r.worker.annotation_listing(id, r.markup.scanned))
                }) else {
                    break;
                };
                let res = rx.await;
                if this
                    .update(cx, |r, cx| {
                        if r.document_id != id {
                            return;
                        }
                        if let Ok(Ok(rows)) = res {
                            r.markup.original_rows.extend(rows);
                        }
                        r.markup.scanned += 1;
                        if r.markup.scanned % 32 == 0 {
                            cx.notify();
                        }
                    })
                    .is_err()
                {
                    return;
                }
            }
            let _ = this.update(cx, |r, cx| {
                r.markup.loading = false;
                cx.notify()
            });
        })
        .detach();
    }
    fn summary_rows(&self) -> Vec<(usize, String)> {
        let mut rows = vec![];
        let mut add = |page: usize, label: &str, text: &str| {
            let group = match label {
                "高亮" | "下划线" | "删除线" | "波浪线" => 1,
                "便签" => 2,
                _ => 3,
            };
            if self.markup.filter == 0 || group == self.markup.filter {
                rows.push((
                    page,
                    if text.is_empty() || text == label {
                        label.to_owned()
                    } else {
                        format!("{label}  {text}")
                    },
                ));
            }
        };
        for entry in &self.markup.original_rows {
            add(
                entry.page,
                entry.label,
                self.annotations
                    .embedded_text(entry.page, entry.index)
                    .unwrap_or(&entry.text),
            );
        }
        let (marks, notes, _) = self.annotations.snapshot();
        for mark in marks {
            for (page, _) in mark.pages {
                add(
                    page,
                    match mark.style {
                        TextStyle::Highlight => "高亮",
                        TextStyle::Underline => "下划线",
                        TextStyle::Strike => "删除线",
                    },
                    "",
                );
            }
        }
        for note in notes {
            add(note.page, "便签", &note.text);
        }
        for g in self.annotations.graphics() {
            add(g.page, g.kind.label(), g.caption.as_deref().unwrap_or(""));
        }
        rows.sort_by_key(|(page, _)| *page);
        rows
    }
    fn export_summary(&mut self, cx: &mut Context<Self>) {
        if self.markup.scanned != self.count {
            self.message = "请等批注列表读取完成。".into();
            cx.notify();
            return;
        }
        let Some(source) = self.path.as_ref() else {
            return;
        };
        let suggested = format!(
            "{}-批注.txt",
            source.file_stem().unwrap_or_default().to_string_lossy()
        );
        let rx = cx.prompt_for_new_path(
            source.parent().unwrap_or(std::path::Path::new(".")),
            Some(&suggested),
        );
        let mut out = format!(
            "{}\r\n\r\n",
            source.file_name().unwrap_or_default().to_string_lossy()
        );
        for (page, row) in self.summary_rows() {
            out.push_str(&format!("第 {} 页    {row}\r\n", page + 1));
        }
        cx.spawn(async move |this, cx| {
            let Some(path) = rx.await.ok().and_then(Result::ok).flatten() else {
                return;
            };
            let result = if path
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("txt"))
            {
                crate::preferences::write_atomic(&path, out.as_bytes())
                    .map(|_| "批注摘要已保存。".to_owned())
                    .unwrap_or_else(|e| e.to_string())
            } else {
                "请选择 .txt 文件名。".into()
            };
            let _ = this.update(cx, |r, cx| {
                r.message = result;
                cx.notify()
            });
        })
        .detach();
    }
}
pub(super) fn normalize(paths: Vec<Vec<Vertex>>) -> Option<TemplateData> {
    let (mut l, mut t, mut r, mut b) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for [x, y] in paths.iter().flatten() {
        l = l.min(*x);
        r = r.max(*x);
        t = t.min(*y);
        b = b.max(*y);
    }
    if l > r || t > b {
        return None;
    }
    let w = (r - l).max(1.);
    let h = (b - t).max(1.);
    Some(TemplateData {
        aspect: w / h,
        paths: paths
            .into_iter()
            .map(|p| {
                p.into_iter()
                    .map(|[x, y]| [(x - l) / w, (y - t) / h])
                    .collect()
            })
            .collect(),
    })
}
fn signature_path(slot: usize) -> Result<PathBuf, String> {
    Ok(crate::preferences::data_dir()?.join(crate::preferences::SIGNATURE_FILES[slot.min(2)]))
}
fn load_picture(path: PathBuf) -> Result<Picture, String> {
    if fs::metadata(&path).map_err(|e| e.to_string())?.len() > 24 * 1024 * 1024 {
        return Err("签名图像不能超过 24 MiB。".into());
    }
    let data = fs::read(path).map_err(|e| e.to_string())?;
    let mut reader = image::ImageReader::new(Cursor::new(data))
        .with_guessed_format()
        .map_err(|e| e.to_string())?;
    if !matches!(
        reader.format(),
        Some(image::ImageFormat::Png | image::ImageFormat::Jpeg)
    ) {
        return Err("请选择 PNG 或 JPEG 图像。".into());
    }
    let mut limit = image::Limits::default();
    limit.max_image_width = Some(8192);
    limit.max_image_height = Some(8192);
    limit.max_alloc = Some(128 * 1024 * 1024);
    reader.limits(limit);
    let img = reader.decode().map_err(|e| e.to_string())?;
    let img = if img.width().max(img.height()) > 2048 {
        img.thumbnail(2048, 2048)
    } else {
        img
    };
    let mut png = Cursor::new(Vec::new());
    img.write_to(&mut png, image::ImageFormat::Png)
        .map_err(|e| e.to_string())?;
    Ok(Picture::from_image(img, png.into_inner()))
}
