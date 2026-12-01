use crate::pdf::{
    highlights::Highlight,
    notes::{Note, NoteTextEdit},
};
use std::collections::{BTreeMap, HashMap};

#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub(super) enum Edit {
    Graphic(crate::pdf::graphics::Graphic),
    Highlight(Highlight),
    Note {
        id: u64,
        before: Option<Note>,
        after: Option<Note>,
    },
    EmbeddedText {
        key: (usize, usize),
        before: Option<String>,
        after: Option<String>,
    },
}

struct PageMark {
    edit: usize,
    page_in_edit: usize,
}

pub(in crate::ui) struct AnnotationEditor {
    history: Vec<Edit>,
    cursor: usize,
    saved_cursor: Option<usize>,
    saved_empty: bool,
    by_page: HashMap<usize, Vec<PageMark>>,
    graphics_by_page: HashMap<usize, Vec<usize>>,
    highlight_count: usize,
    notes: BTreeMap<(usize, u64), Note>,
    embedded_text: BTreeMap<(usize, usize), String>,
    next_note_id: u64,
    pub(super) last_copy: Option<std::path::PathBuf>,
    pub(super) saving: bool,
}

impl Default for AnnotationEditor {
    fn default() -> Self {
        Self {
            history: Vec::new(),
            cursor: 0,
            saved_cursor: Some(0),
            saved_empty: true,
            by_page: HashMap::new(),
            graphics_by_page: HashMap::new(),
            highlight_count: 0,
            notes: BTreeMap::new(),
            embedded_text: BTreeMap::new(),
            next_note_id: 0,
            last_copy: None,
            saving: false,
        }
    }
}

impl AnnotationEditor {
    pub(in crate::ui) fn graphics_on_page(
        &self,
        page: usize,
    ) -> impl Iterator<Item = &crate::pdf::graphics::Graphic> {
        let indices = self
            .graphics_by_page
            .get(&page)
            .map_or(&[][..], Vec::as_slice);
        indices[..indices.partition_point(|&i| i < self.cursor)]
            .iter()
            .map(|&i| match &self.history[i] {
                Edit::Graphic(g) => g,
                _ => unreachable!("graphic page index"),
            })
    }
    pub(super) fn recovery_edits(&self) -> Vec<Edit> {
        self.history[..self.cursor].to_vec()
    }
    pub(super) fn restore_edits(&mut self, history: Vec<Edit>) {
        for edit in history {
            if let Edit::Note { id, .. } = &edit {
                self.next_note_id = self.next_note_id.max(id.saturating_add(1));
            }
            self.push(edit);
        }
        // Recovered operations are relative to the original PDF on disk.
        self.saved_cursor = Some(0);
        self.saved_empty = true;
    }
    pub(in crate::ui) fn graphics(&self) -> impl Iterator<Item = &crate::pdf::graphics::Graphic> {
        self.history[..self.cursor].iter().filter_map(|e| {
            if let Edit::Graphic(g) = e {
                Some(g)
            } else {
                None
            }
        })
    }
    pub(in crate::ui) fn add_graphic(&mut self, g: crate::pdf::graphics::Graphic) {
        self.push(Edit::Graphic(g));
    }
    pub(in crate::ui) fn has_annotations(&self) -> bool {
        self.highlight_count > 0 || !self.notes.is_empty() || !self.embedded_text.is_empty()
    }

    pub(super) fn dirty(&self) -> bool {
        self.saved_cursor != Some(self.cursor) && (self.has_annotations() || !self.saved_empty)
    }

    pub(super) fn mark_saved(&mut self) {
        self.saved_cursor = Some(self.cursor);
        self.saved_empty = !self.has_annotations();
    }

    pub(super) fn can_undo(&self) -> bool {
        self.cursor > 0
    }

    pub(super) fn can_redo(&self) -> bool {
        self.cursor < self.history.len()
    }

    fn page_marks(&self, page: usize) -> &[PageMark] {
        let Some(entries) = self.by_page.get(&page) else {
            return &[];
        };
        &entries[..entries.partition_point(|entry| entry.edit < self.cursor)]
    }

    pub(in crate::ui) fn page_has_marks(&self, page: usize) -> bool {
        !self.page_marks(page).is_empty()
    }

    pub(super) fn highlights_on_page(
        &self,
        page: usize,
    ) -> impl Iterator<Item = (&Highlight, usize)> {
        self.page_marks(page).iter().map(|entry| {
            let Edit::Highlight(mark) = &self.history[entry.edit] else {
                unreachable!("highlight page index")
            };
            (mark, entry.page_in_edit)
        })
    }

    pub(in crate::ui) fn notes_on_page(&self, page: usize) -> impl Iterator<Item = (u64, &Note)> {
        self.notes
            .range((page, 0)..=(page, u64::MAX))
            .map(|(&(_, id), note)| (id, note))
    }

    pub(in crate::ui) fn embedded_text(&self, page: usize, index: usize) -> Option<&str> {
        self.embedded_text.get(&(page, index)).map(String::as_str)
    }

    pub(in crate::ui) fn notes(&self) -> impl Iterator<Item = &Note> {
        self.notes.values()
    }

    pub(in crate::ui) fn highlights(&self) -> impl Iterator<Item = &Highlight> {
        self.history[..self.cursor]
            .iter()
            .filter_map(|edit| match edit {
                Edit::Highlight(mark) => Some(mark),
                _ => None,
            })
    }

    pub(in crate::ui) fn snapshot(&self) -> (Vec<Highlight>, Vec<Note>, Vec<NoteTextEdit>) {
        let highlights = self.highlights().cloned().collect();
        let edits = self
            .embedded_text
            .iter()
            .map(|(&(page, index), text)| NoteTextEdit {
                page,
                index,
                text: text.clone(),
            })
            .collect();
        (highlights, self.notes.values().cloned().collect(), edits)
    }

    pub(super) fn add_highlight(&mut self, highlight: Highlight) {
        self.push(Edit::Highlight(highlight));
    }

    pub(super) fn change_note(&mut self, id: Option<u64>, after: Option<Note>) {
        let (id, before) = match id {
            Some(id) => {
                let Some((_, note)) = self.notes.iter().find(|((_, key), _)| *key == id) else {
                    return;
                };
                (id, Some(note.clone()))
            }
            None => {
                let id = self.next_note_id;
                self.next_note_id += 1;
                (id, None)
            }
        };
        if before != after {
            self.push(Edit::Note { id, before, after });
        }
    }

    pub(super) fn change_embedded_note(
        &mut self,
        page: usize,
        index: usize,
        original: &str,
        text: String,
    ) {
        let key = (page, index);
        let before = self.embedded_text.get(&key).cloned();
        let after = (text != original).then_some(text);
        if before != after {
            self.push(Edit::EmbeddedText { key, before, after });
        }
    }

    fn push(&mut self, edit: Edit) {
        if self.can_redo() {
            if self.saved_cursor.is_some_and(|saved| saved > self.cursor) {
                self.saved_cursor = None;
            }
            self.history.truncate(self.cursor);
            self.graphics_by_page.retain(|_, entries| {
                entries.truncate(entries.partition_point(|i| *i < self.cursor));
                !entries.is_empty()
            });
            self.by_page.retain(|_, entries| {
                entries.truncate(entries.partition_point(|entry| entry.edit < self.cursor));
                !entries.is_empty()
            });
        }
        if let Edit::Highlight(mark) = &edit {
            for (index, (page, _)) in mark.pages.iter().enumerate() {
                self.by_page.entry(*page).or_default().push(PageMark {
                    edit: self.cursor,
                    page_in_edit: index,
                });
            }
        }
        if let Edit::Graphic(g) = &edit {
            self.graphics_by_page
                .entry(g.page)
                .or_default()
                .push(self.cursor);
        }
        self.history.push(edit);
        self.step(true);
    }

    pub(super) fn step(&mut self, redo: bool) -> bool {
        let index = if redo {
            if !self.can_redo() {
                return false;
            }
            self.cursor += 1;
            self.cursor - 1
        } else {
            if !self.can_undo() {
                return false;
            }
            self.cursor -= 1;
            self.cursor
        };
        match &self.history[index] {
            Edit::Highlight(_) | Edit::Graphic(_) => {
                if redo {
                    self.highlight_count += 1;
                } else {
                    self.highlight_count -= 1;
                }
            }
            Edit::Note { id, before, after } => {
                let (old, new) = if redo {
                    (before, after)
                } else {
                    (after, before)
                };
                if let Some(note) = old {
                    self.notes.remove(&(note.page, *id));
                }
                if let Some(note) = new {
                    self.notes.insert((note.page, *id), note.clone());
                }
            }
            Edit::EmbeddedText { key, before, after } => {
                if let Some(text) = if redo { after } else { before } {
                    self.embedded_text.insert(*key, text.clone());
                } else {
                    self.embedded_text.remove(key);
                }
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mark(pages: &[usize]) -> Highlight {
        Highlight {
            style: Default::default(),
            pages: pages.iter().map(|&page| (page, vec![])).collect(),
            color: [255, 220, 64],
        }
    }

    fn note(page: usize, text: &str) -> Note {
        Note {
            page,
            x: 0.3,
            y: 0.4,
            text: text.into(),
        }
    }

    #[test]
    fn undo_then_branch_preserves_the_active_highlight_page_index() {
        let mut editor = AnnotationEditor::default();
        editor.add_highlight(mark(&[1, 3]));
        editor.mark_saved();
        editor.step(false);
        assert!(editor.dirty() && !editor.page_has_marks(3));
        editor.step(true);
        assert!(!editor.dirty());
        assert_eq!(editor.highlights_on_page(3).next().unwrap().1, 1);
        editor.step(false);
        editor.add_highlight(mark(&[5]));
        assert!(editor.dirty() && editor.page_has_marks(5));
        assert!(!editor.page_has_marks(1) && !editor.can_redo());
    }

    #[test]
    fn mixed_history_exports_only_live_annotations_and_restores_note_text() {
        let mut editor = AnnotationEditor::default();
        editor.change_note(None, Some(note(1, "先核对水位")));
        let (id, _) = editor.notes_on_page(1).next().unwrap();
        editor.change_note(Some(id), None);
        assert!(!editor.has_annotations() && !editor.dirty());
        editor.step(false);
        editor.add_highlight(mark(&[0, 1]));
        editor.mark_saved();
        editor.change_note(Some(id), Some(note(1, "已经核对 ✓")));
        editor.change_note(Some(id), None);
        assert_eq!(editor.snapshot().0, [mark(&[0, 1])]);
        assert!(editor.snapshot().1.is_empty());
        editor.step(false);
        assert_eq!(editor.snapshot().1, [note(1, "已经核对 ✓")]);
        editor.step(false);
        assert!(!editor.dirty());
        editor.step(false);
        assert!(editor.dirty() && !editor.page_has_marks(0));
        editor.change_note(None, Some(note(2, "下一页")));
        assert!(!editor.can_redo());
        assert!(editor.snapshot().0.is_empty());
        assert_eq!(
            editor.snapshot().1,
            [note(1, "先核对水位"), note(2, "下一页")]
        );
        assert_ne!(id, editor.notes_on_page(2).next().unwrap().0);
    }

    #[test]
    fn revising_an_embedded_note_keeps_its_identity_and_can_restore_the_original() {
        let mut editor = AnnotationEditor::default();
        editor.change_embedded_note(2, 4, "初版", "修订一".into());
        editor.mark_saved();
        editor.change_embedded_note(2, 4, "初版", "修订二".into());
        assert_eq!(editor.snapshot().2.len(), 1);
        assert_eq!(editor.embedded_text(2, 4), Some("修订二"));
        editor.step(false);
        assert!(!editor.dirty());
        editor.change_embedded_note(2, 4, "初版", "初版".into());
        assert!(editor.snapshot().2.is_empty() && editor.dirty());
        editor.step(false);
        assert_eq!(editor.embedded_text(2, 4), Some("修订一"));
    }
}
