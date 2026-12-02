use super::*;
#[derive(Default, Clone)]
pub(crate) struct Properties {
    pub title: String,
    pub author: String,
    pub subject: String,
    pub creator: String,
    pub producer: String,
    pub version: String,
    pub bytes: usize,
    pub permissions: u32,
    pub encrypted: bool,
}
fn wide(mut get: impl FnMut(*mut c_void, u32) -> u32) -> String {
    let len = get(ptr::null_mut(), 0);
    if !(2..=131072).contains(&len) || !len.is_multiple_of(2) {
        return String::new();
    }
    let mut buf = vec![0u16; len as usize / 2];
    if get(buf.as_mut_ptr().cast(), len) != len {
        return String::new();
    }
    if buf.last() == Some(&0) {
        buf.pop();
    }
    String::from_utf16_lossy(&buf)
}
impl PdfDocument {
    pub(crate) fn properties(&self) -> Properties {
        use std::ffi::CStr;
        let api = &self.runtime.api;
        let meta = |k: &CStr| {
            wide(|p, len| unsafe { (api.FPDF_GetMetaText)(self.handle.raw, k.as_ptr(), p, len) })
        };
        let mut v = 0;
        let known = unsafe { (api.FPDF_GetFileVersion)(self.handle.raw, &mut v) } != 0;
        Properties {
            title: meta(c"Title"),
            author: meta(c"Author"),
            subject: meta(c"Subject"),
            creator: meta(c"Creator"),
            producer: meta(c"Producer"),
            version: if known {
                format!("{}.{}", v / 10, v % 10)
            } else {
                "—".into()
            },
            bytes: self._memory.len,
            permissions: unsafe { (api.FPDF_GetDocPermissions)(self.handle.raw) },
            encrypted: unsafe { (api.FPDF_GetSecurityHandlerRevision)(self.handle.raw) } >= 0,
        }
    }
    pub(crate) fn page_label(&self, page: usize) -> String {
        wide(|p, len| unsafe {
            (self.runtime.api.FPDF_GetPageLabel)(self.handle.raw, page as i32, p, len)
        })
    }
}
