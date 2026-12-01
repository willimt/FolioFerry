use super::{Api, PdfDocument, Raw, links::LinkTarget};
use crate::i18n::tr;
use std::{collections::HashSet, ptr};

pub(crate) struct OutlineEntry {
    pub title: String,
    pub depth: usize,
    pub open: bool,
    pub uri: Option<String>,
    pub target: Option<LinkTarget>,
}

pub(crate) struct Outline {
    pub entries: Vec<OutlineEntry>,
    pub truncated: bool,
}

impl PdfDocument {
    pub(crate) fn outline(&self) -> Outline {
        self.read_outline(Some(8192))
    }

    pub(super) fn read_outline(&self, limit: Option<usize>) -> Outline {
        let api = &self.runtime.api;
        let doc = self.handle.raw;
        // Bookmark and destination handles are borrowed from the live document.
        // PDFium leaves detection of circular sibling and child references to the caller.
        let first = unsafe { (api.FPDFBookmark_GetFirstChild)(doc, ptr::null_mut()) };
        let mut pending = vec![(first, 0)];
        let mut seen = HashSet::new();
        let mut entries = Vec::new();
        let mut truncated = false;
        while let Some((node, depth)) = pending.pop() {
            if node.is_null() || !seen.insert(node) {
                continue;
            }
            if limit == Some(entries.len()) {
                truncated = true;
                break;
            }
            let (target, uri) = self.bookmark_target(node);
            entries.push(OutlineEntry {
                title: bookmark_title(api, node),
                depth,
                open: unsafe { (api.FPDFBookmark_GetCount)(node) } >= 0,
                uri,
                target,
            });
            unsafe {
                pending.push(((api.FPDFBookmark_GetNextSibling)(doc, node), depth));
                pending.push(((api.FPDFBookmark_GetFirstChild)(doc, node), depth + 1));
            }
        }
        Outline { entries, truncated }
    }

    fn bookmark_target(&self, node: Raw) -> (Option<LinkTarget>, Option<String>) {
        let api = &self.runtime.api;
        let doc = self.handle.raw;
        unsafe {
            let action = (api.FPDFBookmark_GetAction)(node);
            let dest = if action.is_null() {
                (api.FPDFBookmark_GetDest)(doc, node)
            } else {
                match (api.FPDFAction_GetType)(action) {
                    1 => (api.FPDFAction_GetDest)(doc, action),
                    3 => return (None, self.web_action(action)),
                    _ => return (None, None),
                }
            };
            (self.destination_target(dest), None)
        }
    }
}

fn bookmark_title(api: &Api, node: Raw) -> String {
    let bytes = unsafe { (api.FPDFBookmark_GetTitle)(node, ptr::null_mut(), 0) };
    if (2..=8192).contains(&bytes) && bytes % 2 == 0 {
        let mut utf16 = vec![0u16; (bytes / 2) as usize];
        let read = unsafe { (api.FPDFBookmark_GetTitle)(node, utf16.as_mut_ptr().cast(), bytes) };
        if read == bytes {
            let end = utf16.iter().position(|c| *c == 0).unwrap_or(utf16.len());
            let title = String::from_utf16_lossy(&utf16[..end]);
            let title = title.trim();
            if !title.is_empty() {
                return title.to_owned();
            }
        }
    }
    tr("无标题").into()
}
