use super::*;
use crate::preferences::{data_dir, lock_data_file, write_atomic};
use serde::{Deserialize, Serialize};

#[derive(Default)]
pub(super) struct Library {
    marks: Vec<ReadingPosition>,
    thumbnails: HashMap<usize, Arc<RenderImage>>,
    failed: HashSet<usize>,
    request: Option<(usize, Task<()>)>,
}

#[derive(Default, Serialize, Deserialize)]
struct Entry {
    path: PathBuf,
    marks: Vec<ReadingPosition>,
}

fn records(path: &std::path::Path) -> Result<Vec<Entry>, String> {
    match std::fs::read(path) {
        Ok(bytes) => serde_json::from_slice(&bytes).map_err(|e| format!("无法读取书签：{e}")),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(vec![]),
        Err(e) => Err(e.to_string()),
    }
}

impl Reader {
    pub(super) fn show_bookmarks(&mut self, cx: &mut Context<Self>) {
        let Some(path) = self.path.as_ref() else {
            return;
        };
        match data_dir().and_then(|dir| records(&dir.join("bookmarks.json"))) {
            Ok(entries) => {
                self.library.marks = entries
                    .into_iter()
                    .find(|v| crate::session::same_path(&v.path, path))
                    .map(|v| v.marks)
                    .unwrap_or_default()
            }
            Err(e) => {
                self.message = e;
                cx.notify();
                return;
            }
        }
        self.pages_open = true;
        self.outline.tab = outline_panel::NavigationTab::Bookmarks;
        self.search.results_open = false;
        cx.notify();
    }

    pub(super) fn toggle_bookmark(&mut self, cx: &mut Context<Self>) {
        let (Some(path), Some(pos)) = (self.path.as_ref(), self.current_position()) else {
            return;
        };
        let outcome = (|| {
            let dir = data_dir()?;
            let _guard = lock_data_file(&dir.join("bookmarks.lock")).map_err(|e| e.to_string())?;
            let file = dir.join("bookmarks.json");
            let mut entries = records(&file)?;
            let idx = entries
                .iter()
                .position(|v| crate::session::same_path(&v.path, path))
                .unwrap_or_else(|| {
                    entries.push(Entry {
                        path: path.clone(),
                        marks: Vec::new(),
                    });
                    entries.len() - 1
                });
            let marks = &mut entries[idx].marks;
            let removed = marks.iter().position(|p| p.page == pos.page);
            if let Some(idx) = removed {
                marks.remove(idx);
            } else {
                marks.push(pos);
                marks.sort_by_key(|p| p.page);
            }
            let bytes = serde_json::to_vec(&entries).map_err(|e| e.to_string())?;
            write_atomic(&file, &bytes).map_err(|e| e.to_string())?;
            Ok::<_, String>(if removed.is_some() {
                "已移除本页书签"
            } else {
                "已收藏当前阅读位置"
            })
        })();
        self.message = outcome.map(str::to_owned).unwrap_or_else(|e| e);
        self.show_bookmarks(cx);
    }

    pub(super) fn bookmark_list(&self, c: Colors, cx: &Context<Self>) -> AnyElement {
        if self.library.marks.is_empty() {
            return div()
                .p_2()
                .text_sm()
                .text_color(c.muted)
                .child("按 Ctrl+D 收藏当前阅读位置")
                .into_any_element();
        }
        uniform_list(
            "bookmarks",
            self.library.marks.len(),
            cx.processor(move |r, range: Range<usize>, _, cx| {
                range
                    .map(|i| {
                        let p = r.library.marks[i];
                        div()
                            .id(("bookmark", i))
                            .flex()
                            .h(px(31.))
                            .gap_2()
                            .items_center()
                            .px_2()
                            .rounded_sm()
                            .cursor_pointer()
                            .hover(move |s| s.bg(c.canvas))
                            .child(
                                div()
                                    .font_family("Segoe MDL2 Assets")
                                    .text_color(c.accent)
                                    .child("\u{e8a4}"),
                            )
                            .child(format!("第 {} 页", p.page + 1))
                            .on_click(cx.listener(move |r, _, w, cx| {
                                r.go_to(p.page, cx);
                                r.view_mode = p.view_mode.unwrap_or(r.view_mode);
                                r.fit_page = p.fit_page;
                                r.zoom = p.zoom_mode(r.prefs.default_zoom);
                                r.pending_position = Some(p);
                                if w.viewport_size().width < px(820.) {
                                    r.pages_open = false;
                                }
                                cx.notify();
                            }))
                    })
                    .collect()
            }),
        )
        .flex_1()
        .min_h_0()
        .into_any_element()
    }

    pub(super) fn preview_list(&self, c: Colors, cx: &Context<Self>) -> AnyElement {
        uniform_list(
            "thumbnails",
            self.count,
            cx.processor(move |r, range: Range<usize>, w, cx| {
                r.prepare_thumbnails(range.clone(), w, cx);
                range
                    .map(|i| {
                        let active = r.page == i;
                        let mut tile = div()
                            .flex()
                            .items_center()
                            .justify_center()
                            .w(px(103.))
                            .h(px(116.));
                        if let Some(img_ref) = r.library.thumbnails.get(&i) {
                            let (pw, ph) = r.sizes[i];
                            let scale = (98. / pw).min(110. / ph);
                            tile = tile.child(
                                img(img_ref.clone())
                                    .w(px((pw * scale) as f32))
                                    .h(px((ph * scale) as f32))
                                    .shadow_sm(),
                            );
                        } else {
                            tile = tile.child(
                                div()
                                    .w(px(70.))
                                    .h(px(96.))
                                    .bg(rgb(0xfdfdfd))
                                    .border_1()
                                    .border_color(c.line),
                            );
                        }
                        div()
                            .id(("page-tile", i))
                            .h(px(148.))
                            .w_full()
                            .flex()
                            .flex_col()
                            .items_center()
                            .justify_center()
                            .gap(px(3.))
                            .rounded_md()
                            .when(active, |s| s.bg(c.accent.opacity(0.12)))
                            .cursor_pointer()
                            .hover(move |s| s.bg(c.accent.opacity(0.09)))
                            .child(tile)
                            .child(
                                div()
                                    .text_size(px(11.))
                                    .text_color(if active { c.accent } else { c.muted })
                                    .child(format!("第 {} 页", i + 1)),
                            )
                            .on_click(cx.listener(move |r, _, w, cx| {
                                if w.viewport_size().width < px(820.) {
                                    r.pages_open = false;
                                }
                                r.go_to(i, cx);
                            }))
                    })
                    .collect()
            }),
        )
        .track_scroll(self.pages_scroll.clone())
        .flex_1()
        .min_h_0()
        .into_any_element()
    }

    pub(super) fn release_thumbnails(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.library.request = None;
        for (_, image) in self.library.thumbnails.drain() {
            cx.drop_image(image, Some(w));
        }
    }

    fn prepare_thumbnails(&mut self, range: Range<usize>, window: &Window, cx: &mut Context<Self>) {
        let keep = range.start.saturating_sub(8)..range.end.saturating_add(8);
        // GPUI also requests item zero to measure every list, regardless of scroll position.
        if range != (0..1) {
            self.library.thumbnails.retain(|i, image| {
                if *i == 0 || keep.contains(i) {
                    true
                } else {
                    cx.drop_image(image.clone(), None);
                    false
                }
            });
        }
        if self.library.request.is_some() {
            return;
        }
        let Some(i) = range
            .into_iter()
            .find(|i| !self.library.thumbnails.contains_key(i) && !self.library.failed.contains(i))
        else {
            return;
        };
        let (w, h) = self.sizes[i];
        let view = Viewport {
            zoom: Zoom::FitWidth {
                previous_percent: 100,
            },
            available_width: (98.0f64.min(110. * w / h)) as f32,
            scale: window.scale_factor(),
        };
        let doc = self.document_id;
        let answer = self.worker.render(doc, i, view);
        self.library.request = Some((
            i,
            cx.spawn(async move |reader, cx| {
                let value = answer
                    .await
                    .ok()
                    .and_then(Result::ok)
                    .and_then(|p| Raster::new(p).ok());
                let _ = reader.update(cx, |r, cx| {
                    if r.document_id != doc {
                        return;
                    }
                    r.library.request = None;
                    if let Some(raster) = value {
                        r.library.thumbnails.insert(i, raster.image);
                    } else {
                        r.library.failed.insert(i);
                    }
                    cx.notify();
                });
            }),
        ));
    }
}
