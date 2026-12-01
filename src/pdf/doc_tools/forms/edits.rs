use super::FieldValue;
use std::collections::BTreeMap;

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd, serde::Deserialize, serde::Serialize)]
pub(crate) enum FieldKey {
    Name(String),
    Widget(usize, i32),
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
    // v1 drafts store widget addresses rather than logical field names.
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
    pub(crate) fn updates(&self) -> Vec<(usize, Vec<(i32, FieldValue)>)> {
        // Widgets on different pages may share a field. Apply legacy edits in
        // their saved order, then named edits so newer drafts take precedence.
        let legacy = self
            .legacy
            .iter()
            .map(|(p, i, v)| (*p, *i, v.clone().into()));
        let named = self
            .logical
            .values()
            .map(|e| (e.page, e.index, e.value.clone()));
        let mut pages: Vec<(usize, Vec<_>)> = Vec::new();
        for (page, index, value) in legacy.chain(named) {
            match pages.last_mut() {
                Some((last_page, changes)) if *last_page == page => changes.push((index, value)),
                _ => pages.push((page, vec![(index, value)])),
            }
        }
        pages
    }
}
