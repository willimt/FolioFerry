use super::*;
use crate::i18n::tr;
use crate::preferences::{data_dir, lock_data_file, write_atomic};
use serde::{Deserialize, Serialize};

#[derive(Default)]
pub(super) struct Library {
    marks: Vec<ReadingPosition>,
    thumbnails: HashMap<usize, Thumbnail>,
    failed: HashMap<usize, (u32, u32)>,
    request: Option<(usize, Task<()>)>,
}

struct Thumbnail {
    requested_size: (u32, u32),
    image: Arc<RenderImage>,
}

fn thumbnail_view((width, height): (f64, f64), scale: f32) -> Viewport {
    Viewport {
        zoom: Zoom::FitWidth {
            previous_percent: 100,
        },
        available_width: 98.0_f64.min(110. * width / height) as f32,
        scale,
    }
}

#[derive(Default, Serialize, Deserialize)]
struct Entry {
    path: PathBuf,
    marks: Vec<ReadingPosition>,
}

fn records(path: &std::path::Path) -> Result<Vec<Entry>, String> {
    match std::fs::read(path) {
        Ok(bytes) => serde_json::from_slice(&bytes)
            .map_err(|e| crate::tr_format!("无法读取书签：{e}", "Could not read bookmarks: {e}")),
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
                    .unwrap_or_default();
                self.library.marks.retain(|mark| mark.page < self.count);
                for mark in &mut self.library.marks {
                    *mark = mark.normalized();
                }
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
            entries.retain(|entry| !entry.marks.is_empty());
            let bytes = serde_json::to_vec(&entries).map_err(|e| e.to_string())?;
            write_atomic(&file, &bytes).map_err(|e| e.to_string())?;
            Ok::<_, String>(if removed.is_some() {
                tr("已移除本页书签")
            } else {
                tr("已收藏当前阅读位置")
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
                .child(tr("按 Ctrl+D 收藏当前阅读位置"))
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
                            .h(px(29.))
                            .gap_2()
                            .items_center()
                            .px_2()
                            .rounded_sm()
                            .cursor_pointer()
                            .tab_index(0)
                            .when(p.page == r.page, |s| s.bg(c.selection_background(0.14)))
                            .hover(move |s| s.bg(c.muted.opacity(0.10)))
                            .focus(move |s| s.bg(c.selection_background(0.15)))
                            .child(
                                div()
                                    .font_family("Segoe MDL2 Assets")
                                    .text_color(c.accent)
                                    .child("\u{e8a4}"),
                            )
                            .child(crate::tr_format!("第 {} 页", "Page {}", p.page + 1))
                            .on_click(cx.listener(move |r, _, w, cx| {
                                r.go_to(p.page, cx);
                                r.view_mode = p.view_mode.unwrap_or(r.view_mode);
                                r.fit_page = p.fit_page;
                                r.zoom = p.zoom_mode(r.prefs.default_zoom);
                                r.pending_position = Some(p);
                                if w.viewport_size().width < px(820.) {
                                    r.pages_open = false;
                                    w.focus(&r.focus);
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
                        if let Some(thumbnail) = r.library.thumbnails.get(&i) {
                            let page_size = r.sizes[i];
                            let (width, height) =
                                thumbnail_view(page_size, w.scale_factor()).display_size(page_size);
                            tile =
                                tile.child(div().w(px(width)).h(px(height)).shadow_sm().child(
                                    raster_layer(thumbnail.image.clone(), size(width, height)),
                                ));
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
                            .tab_index(0)
                            .h(px(148.))
                            .w_full()
                            .flex()
                            .flex_col()
                            .items_center()
                            .justify_center()
                            .gap(px(3.))
                            .rounded_md()
                            .when(active, |s| s.bg(c.selection_background(0.12)))
                            .cursor_pointer()
                            .hover(move |s| s.bg(c.selection_background(0.09)))
                            .focus(move |s| s.bg(c.selection_background(0.15)))
                            .child(tile)
                            .child(
                                div()
                                    .text_size(gpui::rems(11. / 16.))
                                    .text_color(if active { c.accent } else { c.muted })
                                    .child(crate::tr_format!("第 {} 页", "Page {}", i + 1)),
                            )
                            .on_click(cx.listener(move |r, _, w, cx| {
                                if w.viewport_size().width < px(820.) {
                                    r.pages_open = false;
                                    w.focus(&r.focus);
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
        self.library.failed.clear();
        if !self.library.thumbnails.is_empty() {
            for (_, thumbnail) in self.library.thumbnails.drain() {
                cx.drop_image(thumbnail.image, Some(w));
            }
        }
    }

    fn prepare_thumbnails(
        &mut self,
        range: Range<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let keep = range.start.saturating_sub(8)..range.end.saturating_add(8);
        // GPUI also requests item zero to measure every list, regardless of scroll position.
        if range != (0..1) {
            self.library.thumbnails.retain(|i, thumbnail| {
                if *i == 0 || keep.contains(i) {
                    true
                } else {
                    cx.drop_image(thumbnail.image.clone(), Some(window));
                    false
                }
            });
        }
        if self.library.request.is_some() {
            return;
        }
        let Some((i, view, requested_size)) = range.into_iter().find_map(|i| {
            let page_size = self.sizes[i];
            let view = thumbnail_view(page_size, window.scale_factor());
            let target = view.raster_size(page_size);
            let cached = self.library.thumbnails.get(&i).map(|t| &t.requested_size);
            (cached != Some(&target) && self.library.failed.get(&i) != Some(&target))
                .then_some((i, view, target))
        }) else {
            return;
        };
        let doc = self.document_id;
        let answer = self.worker.render_thumbnail(doc, i, view);
        self.library.request = Some((
            i,
            cx.spawn(async move |reader, cx| {
                let value = answer
                    .await
                    .ok()
                    .and_then(Result::ok)
                    .and_then(|p| Raster::new(p, Vec::new()).ok());
                let _ = reader.update(cx, |r, cx| {
                    if r.document_id != doc {
                        return;
                    }
                    r.library.request = None;
                    if let Some(raster) = value {
                        r.library.failed.remove(&i);
                        let thumbnail = Thumbnail {
                            requested_size,
                            image: raster.image,
                        };
                        if let Some(old) = r.library.thumbnails.insert(i, thumbnail) {
                            cx.drop_image(old.image, None);
                        }
                    } else {
                        r.library.failed.insert(i, requested_size);
                    }
                    cx.notify();
                });
            }),
        ));
    }
}
