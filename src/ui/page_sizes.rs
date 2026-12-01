use super::*;

const CHUNK: usize = 128;

#[derive(Default)]
pub(super) struct PageSizeLoader {
    measured: Vec<bool>,
    first_missing: usize,
    pending_layout: std::collections::BTreeSet<usize>,
    pub(super) task: Option<Task<()>>,
}

impl PageSizeLoader {
    pub(super) fn new(count: usize, initial: Range<usize>) -> Self {
        let mut this = Self {
            measured: vec![false; count.div_ceil(CHUNK)],
            ..Self::default()
        };
        for chunk in initial.start / CHUNK..initial.end.div_ceil(CHUNK) {
            let start = chunk * CHUNK;
            if initial.start <= start && initial.end >= (start + CHUNK).min(count) {
                this.finish(chunk);
            }
        }
        this
    }

    fn next_range(
        &self,
        count: usize,
        visible: Range<usize>,
        reference: Option<usize>,
    ) -> Option<Range<usize>> {
        if self.first_missing >= self.measured.len() {
            return None;
        }
        let chunk = (visible.start / CHUNK..visible.end.div_ceil(CHUNK))
            .chain(reference.map(|page| page / CHUNK))
            .find(|&i| !self.measured[i])
            .unwrap_or(self.first_missing);
        let start = chunk * CHUNK;
        Some(start..(start + CHUNK).min(count))
    }

    fn finish(&mut self, chunk: usize) {
        self.measured[chunk] = true;
        while self.measured.get(self.first_missing) == Some(&true) {
            self.first_missing += 1;
        }
    }

    pub(super) fn needs_layout(&self, visible: Range<usize>) -> bool {
        !visible.is_empty()
            && self
                .pending_layout
                .range(visible.start / CHUNK..visible.end.div_ceil(CHUNK))
                .next()
                .is_some()
    }

    pub(super) fn layout_applied(&mut self) {
        self.pending_layout.clear();
    }
}

impl Reader {
    pub(super) fn measure_page_sizes(&mut self, cx: &mut Context<Self>) {
        // Let the visible preview reach the screen before spending worker time
        // scanning the rest of the document. Inactive tabs do no scanning.
        if self.page_sizes.task.is_some() || (self.cache.is_empty() && self.failed.is_empty()) {
            return;
        }
        let Some(range) = self.page_sizes.next_range(
            self.count,
            self.visible.clone(),
            self.reference.as_ref().map(|r| r.page),
        ) else {
            return;
        };
        let document = self.document_id;
        let request = self.worker.measure(document, range.clone());
        self.page_sizes.task = Some(cx.spawn(async move |this, cx| {
            let result = request.await;
            let _ = this.update(cx, |r, cx| {
                r.page_sizes.task = None;
                if r.document_id != document {
                    cx.notify();
                    return;
                }
                let chunk = range.start / CHUNK;
                r.page_sizes.finish(chunk);
                if let Ok(Ok(measured)) = result {
                    let anchor = r.current_position();
                    for (i, size) in range.zip(measured) {
                        if let Some(size) = size
                            && size != r.sizes[i]
                        {
                            r.sizes[i] = size;
                            if r.layout.mode == viewport::ViewMode::Single
                                && let Some((view, fit_height)) = r.layout_view
                            {
                                if i == r.layout.single {
                                    r.pending_position = anchor;
                                }
                                r.layout.measure_single(
                                    i,
                                    size,
                                    view,
                                    fit_height,
                                    r.viewport_width,
                                );
                            } else {
                                r.page_sizes.pending_layout.insert(chunk);
                            }
                        }
                    }
                }
                // Off-screen changes accumulate until needed or the scan ends.
                if r.page_sizes.first_missing == r.page_sizes.measured.len()
                    && !r.page_sizes.pending_layout.is_empty()
                {
                    r.layout_dirty = true;
                }
                cx.notify();
            });
        }));
    }
}

#[cfg(test)]
mod tests {
    use super::PageSizeLoader;
    #[test]
    fn measure_visible_chunks_before_scanning_offscreen_pages() {
        let mut loader = PageSizeLoader::new(300, 0..3);
        assert_eq!(loader.next_range(300, 295..299, Some(140)), Some(256..300));
        loader.finish(2);
        assert_eq!(loader.next_range(300, 295..299, Some(140)), Some(128..256));
        assert_eq!(loader.next_range(300, 295..299, None), Some(0..128));
        loader.finish(0);
        assert_eq!(loader.next_range(300, 2..3, None), Some(128..256));
        loader.finish(1);
        assert_eq!(loader.next_range(300, 140..145, None), None);
        assert_eq!(PageSizeLoader::new(3, 0..3).next_range(3, 0..1, None), None);
    }
}
