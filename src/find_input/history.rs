use std::{collections::VecDeque, ops::Range};

const MAX_BYTES: usize = 2 * 1024 * 1024;

type Selection = (usize, usize);

struct Edit {
    start: usize,
    removed: String,
    inserted: String,
    before: Selection,
    after: Selection,
}

struct Composition {
    range: Range<usize>,
    original: Option<String>,
    before: Selection,
}

impl Edit {
    fn bytes(&self) -> usize {
        self.removed.len() + self.inserted.len()
    }
}

#[derive(Default)]
pub(super) struct TextHistory {
    edits: VecDeque<Edit>,
    cursor: usize,
    bytes: usize,
    composition: Option<Composition>,
}

impl TextHistory {
    pub(super) fn track_composition(
        &mut self,
        text: &str,
        change: Range<usize>,
        inserted: usize,
        before: Selection,
    ) {
        let draft = self.composition.get_or_insert_with(|| Composition {
            range: change.start..change.start,
            original: Some(String::new()),
            before,
        });
        let Some(original) = &mut draft.original else {
            return;
        };
        // Windows IMEs can extend or move the marked range between updates.
        // Keep only the affected span and absorb newly covered characters.
        let start = change.start.min(draft.range.start);
        let end = change.end.max(draft.range.end);
        let left = &text[start..draft.range.start];
        let right = &text[draft.range.end..end];
        let new_end = end - change.len() + inserted;
        if original.len() + left.len() + right.len() + (new_end - start) > MAX_BYTES {
            draft.original = None;
        } else {
            original.insert_str(0, left);
            original.push_str(right);
        }
        draft.range = start..new_end;
    }

    pub(super) fn composing(&self) -> bool {
        self.composition.is_some()
    }

    pub(super) fn commit_composition(&mut self, text: &str, after: Selection) {
        let Some(draft) = self.composition.take() else {
            return;
        };
        if let Some(original) = draft.original {
            self.record(
                draft.range.start,
                &original,
                &text[draft.range],
                draft.before,
                after,
            );
        } else {
            *self = Self::default();
        }
    }

    pub(super) fn record(
        &mut self,
        start: usize,
        removed: &str,
        inserted: &str,
        before: Selection,
        after: Selection,
    ) {
        const MAX_EDITS: usize = 128;
        if removed == inserted {
            return;
        }
        while self.edits.len() > self.cursor {
            self.bytes -= self.edits.pop_back().unwrap().bytes();
        }
        let bytes = removed.len() + inserted.len();
        while !self.edits.is_empty()
            && (self.bytes + bytes > MAX_BYTES || self.edits.len() >= MAX_EDITS)
        {
            self.bytes -= self.edits.pop_front().unwrap().bytes();
        }
        if bytes <= MAX_BYTES {
            self.edits.push_back(Edit {
                start,
                removed: removed.to_owned(),
                inserted: inserted.to_owned(),
                before,
                after,
            });
            self.bytes += bytes;
        }
        self.cursor = self.edits.len();
    }

    pub(super) fn step(&mut self, text: &mut String, redo: bool) -> Option<Selection> {
        let index = if redo {
            self.cursor
        } else {
            self.cursor.checked_sub(1)?
        };
        let edit = self.edits.get(index)?;
        let (old, new, selection) = if redo {
            (&edit.removed, &edit.inserted, edit.after)
        } else {
            (&edit.inserted, &edit.removed, edit.before)
        };
        text.replace_range(edit.start..edit.start + old.len(), new);
        self.cursor = index + usize::from(redo);
        Some(selection)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn composition_undo_restores_a_reversed_utf8_selection_and_redo_branches() {
        let mut h = TextHistory::default();
        h.track_composition("一old页", 3..6, 3, (6, 3));
        h.track_composition("一pin页", 3..6, 6, (6, 6));
        let mut text = String::from("一拼音页");
        h.commit_composition(&text, (9, 9));
        assert_eq!(h.step(&mut text, false), Some((6, 3)));
        assert_eq!(text, "一old页");
        assert_eq!(h.step(&mut text, true), Some((9, 9)));
        assert_eq!(text, "一拼音页");
        h.step(&mut text, false);
        h.record(3, "old", "新", (6, 3), (6, 6));
        text.replace_range(3..6, "新");
        assert_eq!(h.step(&mut text, true), None);
        h.step(&mut text, false);
        assert_eq!(text, "一old页");
    }

    #[test]
    fn composing_at_the_end_of_a_long_field_only_keeps_the_edited_span() {
        let mut h = TextHistory::default();
        let mut text = "a".repeat(MAX_BYTES + 100);
        let base = text.len();
        text.push_str("bcd");
        h.track_composition(&text, base + 1..base + 2, 1, (base + 1, base + 2));
        text.replace_range(base + 1..base + 2, "x");
        h.track_composition(&text, base..base + 3, 3, (base + 2, base + 2));
        text.replace_range(base..base + 3, "界");
        assert_eq!(
            h.composition.as_ref().unwrap().original.as_deref(),
            Some("bcd")
        );
        h.commit_composition(&text, (base + 3, base + 3));
        h.step(&mut text, false);
        assert_eq!(&text[base..], "bcd");
        h.step(&mut text, true);
        assert_eq!(&text[base..], "界");
    }
}
