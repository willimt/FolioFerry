use super::{Field, FieldValue};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd, serde::Deserialize, serde::Serialize)]
pub(crate) enum FieldKey {
    Name(String),
    Widget(usize, i32),
}
impl FieldKey {
    pub(crate) fn new(page: usize, field: &Field) -> Self {
        if field.name.is_empty() {
            Self::Widget(page, field.index)
        } else {
            Self::Name(field.name.clone())
        }
    }
}

#[derive(Clone, PartialEq, serde::Deserialize, serde::Serialize)]
pub(crate) struct FormEdit {
    key: FieldKey,
    page: usize,
    index: i32,
    value: FieldValue,
    option: String,
}

#[derive(Default, Clone, PartialEq)]
pub(crate) struct FormEdits {
    pub(crate) logical: BTreeMap<FieldKey, FormEdit>,
    // v1 drafts contain widget addresses only. Resolve these the first time the
    // user opens a form panel, before allowing any new edits.
    pub(crate) legacy: Vec<(usize, i32, String)>,
}

impl FormEdits {
    pub(crate) fn is_empty(&self) -> bool {
        self.logical.is_empty() && self.legacy.is_empty()
    }
    pub(crate) fn restore(
        count: usize,
        legacy: Vec<(usize, i32, String)>,
        edits: Vec<FormEdit>,
    ) -> Self {
        let valid = |p: usize, i: i32, v: &str| {
            p < count && i >= 0 && v.len() <= 262_140 && !v.contains('\0')
        };
        Self {
            legacy: legacy
                .into_iter()
                .filter(|(p, i, v)| valid(*p, *i, v))
                .collect(),
            logical: edits
                .into_iter()
                .filter(|e| valid(e.page, e.index, e.value.text()))
                .map(|e| (e.key.clone(), e))
                .collect(),
        }
    }
    pub(crate) fn value<'a>(&'a self, page: usize, field: &'a Field) -> &'a str {
        let Some(edit) = self.logical.get(&FieldKey::new(page, field)) else {
            return field
                .selected_choice
                .and_then(|index| field.choices.get(index))
                .map_or(field.value.as_str(), String::as_str);
        };
        if matches!(field.kind, 2 | 3) && !edit.value.text().is_empty() {
            let shared_option = (field.kind == 2 || field.radio_unison)
                && !field.option.is_empty()
                && edit.option == field.option;
            if (edit.page, edit.index) != (page, field.index) && !shared_option {
                return "";
            }
        }
        edit.value.text()
    }
    pub(crate) fn selected_choice(&self, page: usize, field: &Field) -> Option<usize> {
        self.logical
            .get(&FieldKey::new(page, field))
            .map_or(field.selected_choice, |edit| edit.value.choice_index(field))
    }
    pub(crate) fn change(&mut self, page: usize, field: &Field, value: FieldValue) {
        let key = FieldKey::new(page, field);
        let original = if matches!(field.kind, 4 | 5) {
            let choice = value.choice_index(field);
            choice.is_some() && choice == field.selected_choice
        } else {
            if self.value(page, field) == value.text() {
                return;
            }
            value.text() == field.value
        };
        if original {
            self.logical.remove(&key);
        } else {
            self.logical.insert(
                key.clone(),
                FormEdit {
                    key,
                    page,
                    index: field.index,
                    value,
                    option: field.option.clone(),
                },
            );
        }
    }
    pub(crate) fn migrate(&mut self, pages: &[(usize, Vec<Field>)]) {
        // Old files had no timestamps. Preserve their original save order, and
        // give any explicitly named edits from a newer draft precedence.
        let mut migrated = Self::default();
        for (page, index, value) in std::mem::take(&mut self.legacy) {
            let field = pages
                .iter()
                .find(|(p, _)| *p == page)
                .and_then(|(_, fields)| fields.iter().find(|f| f.index == index));
            if let Some(field) = field {
                if field.kind != 3 || !value.is_empty() {
                    migrated.change(page, field, value.into());
                }
            } else {
                self.legacy.push((page, index, value));
            }
        }
        migrated.logical.append(&mut self.logical);
        self.logical = migrated.logical;
    }
    pub(crate) fn updates(&self) -> BTreeMap<usize, Vec<(i32, FieldValue)>> {
        let mut updates = BTreeMap::<_, Vec<_>>::new();
        for (page, index, value) in &self.legacy {
            updates
                .entry(*page)
                .or_default()
                .push((*index, value.clone().into()));
        }
        for e in self.logical.values() {
            updates
                .entry(e.page)
                .or_default()
                .push((e.index, e.value.clone()));
        }
        updates
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn field(index: i32, kind: i32, value: &str, option: &str) -> Field {
        Field {
            index,
            kind,
            multiline: false,
            value: value.into(),
            option: option.into(),
            radio_unison: false,
            name: "shared".into(),
            caption: String::new(),
            choices: vec![],
            selected_choice: None,
            readonly: false,
        }
    }

    #[test]
    fn last_edit_to_shared_field_wins_across_pages_and_draft_restore() {
        let first = field(2, 6, "", "");
        let second = field(1, 6, "", "");
        let mut changes = FormEdits::restore(2, vec![(1, 1, "legacy".into())], vec![]);
        changes.migrate(&[(1, vec![second.clone()])]);
        assert_eq!(changes.value(0, &first), "legacy");
        changes.change(1, &second, "older".into());
        changes.change(0, &first, "latest".into());
        assert_eq!(changes.value(1, &second), "latest");
        let restored = FormEdits::restore(2, vec![], changes.logical.into_values().collect());
        assert_eq!(
            restored.updates(),
            [(0, vec![(2, "latest".into())])].into_iter().collect()
        );
    }

    #[test]
    fn cross_page_radio_edits_clear_previous_selection_and_allow_reset() {
        let first = field(0, 3, "", "A");
        let second = field(2, 3, "✓", "B");
        let mut changes = FormEdits::default();
        changes.change(0, &first, "✓".into());
        assert_eq!(changes.value(1, &second), "");
        changes.change(1, &second, "✓".into());
        assert_eq!(changes.value(0, &first), "");
        assert!(changes.is_empty());
    }

    #[test]
    fn choice_draft_reads_old_labels_and_can_revert_to_original_index() {
        let mut choice = field(0, 4, "export-1", "");
        choice.choices = vec!["同名".into(), "同名".into(), "唯一".into()];
        choice.selected_choice = Some(0);
        let old = r#"{"key":{"Name":"shared"},"page":0,"index":0,"value":"唯一","option":""}"#;
        let mut draft = FormEdits::restore(1, vec![], vec![serde_json::from_str(old).unwrap()]);
        assert_eq!(draft.selected_choice(0, &choice), Some(2));
        draft.change(
            0,
            &choice,
            FieldValue::Choice {
                index: 1,
                label: "同名".into(),
            },
        );
        assert_eq!(draft.selected_choice(0, &choice), Some(1));
        draft.change(
            0,
            &choice,
            FieldValue::Choice {
                index: 0,
                label: "同名".into(),
            },
        );
        assert!(draft.is_empty());
        assert_eq!(draft.value(0, &choice), "同名");
        assert_eq!(draft.selected_choice(0, &choice), Some(0));
        // An ambiguous old label must not silently pick the first option.
        assert_eq!(FieldValue::from("同名").choice_index(&choice), None);
    }
}
