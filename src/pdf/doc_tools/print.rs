use super::PdfDocument;
use crate::i18n::tr;
use windows::{
    Win32::{
        Foundation::{GlobalFree, HWND},
        Graphics::Gdi::*,
        Storage::Xps::*,
        UI::Controls::Dialogs::*,
    },
    core::{HSTRING, PCWSTR},
};

struct PrintDialog(PRINTDLGW);
impl Drop for PrintDialog {
    fn drop(&mut self) {
        unsafe {
            if !self.0.hDC.is_invalid() {
                let _ = DeleteDC(self.0.hDC);
            }
            if !self.0.hDevMode.is_invalid() {
                let _ = GlobalFree(Some(self.0.hDevMode));
            }
            if !self.0.hDevNames.is_invalid() {
                let _ = GlobalFree(Some(self.0.hDevNames));
            }
        }
    }
}

pub(crate) struct PreparedPrint {
    dialog: PrintDialog,
    pages: std::ops::Range<usize>,
}

// PrintDialog owns unique GDI and global-memory handles returned by PrintDlgW and is
// moved exclusively to the PDF worker thread without concurrent access.
unsafe impl Send for PreparedPrint {}

pub(crate) fn choose_print(
    page_count: usize,
    owner: usize,
) -> Result<Option<PreparedPrint>, String> {
    if page_count > u16::MAX as usize {
        return Err(tr("系统打印对话框最多处理 65535 页，请先提取需要的页面。").into());
    }
    let mut dialog = PrintDialog(PRINTDLGW {
        lStructSize: std::mem::size_of::<PRINTDLGW>() as u32,
        hwndOwner: HWND(owner as _),
        Flags: PD_RETURNDC | PD_NOSELECTION | PD_USEDEVMODECOPIESANDCOLLATE | PD_HIDEPRINTTOFILE,
        nCopies: 1,
        nMinPage: 1,
        nFromPage: 1,
        nMaxPage: page_count as u16,
        nToPage: page_count as u16,
        ..Default::default()
    });
    if !unsafe { PrintDlgW(&mut dialog.0) }.as_bool() {
        let err = unsafe { CommDlgExtendedError() }.0;
        return if err == 0 {
            Ok(None)
        } else {
            Err(crate::tr_format!(
                "无法打开系统打印对话框（{err}）",
                "Could not open the system print dialog ({err})"
            ))
        };
    }
    let (first, last) = if (dialog.0.Flags & PD_PAGENUMS) == PD_PAGENUMS {
        (
            dialog.0.nFromPage.max(1) as usize - 1,
            usize::from(dialog.0.nToPage).min(page_count),
        )
    } else {
        (0, page_count)
    };
    Ok(Some(PreparedPrint {
        dialog,
        pages: first..last,
    }))
}

pub(super) fn print_prepared(
    doc: &PdfDocument,
    prepared: PreparedPrint,
    title: &str,
    actual: bool,
    annotations: bool,
    canceled: &impl Fn() -> bool,
) -> Result<String, String> {
    let dc = prepared.dialog.0.hDC;
    let name = HSTRING::from(title);
    let info = DOCINFOW {
        cbSize: std::mem::size_of::<DOCINFOW>() as i32,
        lpszDocName: PCWSTR(name.as_ptr()),
        ..Default::default()
    };
    spool(
        doc,
        dc,
        &info,
        prepared.pages,
        actual,
        annotations,
        canceled,
    )
}

fn spool(
    doc: &PdfDocument,
    dc: HDC,
    info: &DOCINFOW,
    pages: std::ops::Range<usize>,
    actual: bool,
    annotations: bool,
    canceled: &impl Fn() -> bool,
) -> Result<String, String> {
    let count = pages.len();
    if count == 0 {
        return Err(tr("打印页码范围无效").into());
    }
    if unsafe { StartDocW(dc, info) } <= 0 {
        return Err(tr("无法启动打印任务，或已取消输出。").into());
    }
    let caps = |index| unsafe { GetDeviceCaps(Some(dc), index) };
    let (aw, ah) = (caps(HORZRES), caps(VERTRES));
    let dpi = (caps(LOGPIXELSX) as f64, caps(LOGPIXELSY) as f64);
    let quality = if unsafe { (doc.runtime.api.FPDF_GetDocPermissions)(doc.handle.raw) } & 2048 == 0
    {
        150.
    } else {
        300.
    };
    let result = (|| {
        for i in pages {
            if canceled() {
                return Err(tr("已取消打印任务").to_owned());
            }
            let (w, h) = doc.page_size(i)?;
            let (pw, ph) = (w * dpi.0 / 72., h * dpi.1 / 72.);
            let scale = if actual {
                1.
            } else {
                (f64::from(aw) / pw).min(f64::from(ah) / ph)
            };
            let (dw, dh) = (
                (pw * scale).round().max(1.) as i32,
                (ph * scale).round().max(1.) as i32,
            );
            let width = doc
                .safe_bitmap_width(i, 4096)?
                .min((w * quality / 72.).ceil().max(1.) as u32);
            let img = doc.render_with_flags(i, width, 0x800 | i32::from(annotations))?;
            let bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: img.width as i32,
                    biHeight: -(img.height as i32),
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            unsafe {
                if StartPage(dc) <= 0 {
                    return Err(tr("打印机无法开始新页面").into());
                }
                SetStretchBltMode(dc, HALFTONE);
                let lines = StretchDIBits(
                    dc,
                    (aw - dw) / 2,
                    (ah - dh) / 2,
                    dw,
                    dh,
                    0,
                    0,
                    img.width as i32,
                    img.height as i32,
                    Some(img.bgra.as_ptr().cast()),
                    &bmi,
                    DIB_RGB_COLORS,
                    SRCCOPY,
                );
                if lines <= 0 || EndPage(dc) <= 0 {
                    return Err(crate::tr_format!(
                        "打印第 {} 页失败",
                        "Could not print page {}",
                        i + 1
                    ));
                }
            }
        }
        if unsafe { EndDoc(dc) } <= 0 {
            return Err(tr("打印任务提交失败").into());
        }
        Ok(crate::tr_format!(
            "{count} 页已发送到打印机",
            "Pages sent to printer: {count}"
        ))
    })();
    if result.is_err() {
        unsafe {
            AbortDoc(dc);
        }
    }
    result
}

#[cfg(test)]
pub(super) fn check_virtual(doc: &PdfDocument, file: &std::path::Path) {
    use windows::core::w;
    // Always target the built-in PDF driver by name and supply its output file.
    let dc = unsafe {
        CreateDCW(
            w!("WINSPOOL"),
            w!("Microsoft Print to PDF"),
            PCWSTR::null(),
            None,
        )
    };
    assert!(!dc.is_invalid(), "Microsoft Print to PDF is unavailable");
    let _cleanup = PrintDialog(PRINTDLGW {
        hDC: dc,
        ..Default::default()
    });
    let path = HSTRING::from(file.as_os_str());
    let info = DOCINFOW {
        cbSize: std::mem::size_of::<DOCINFOW>() as i32,
        lpszDocName: w!("PaperSail QA"),
        lpszOutput: PCWSTR(path.as_ptr()),
        ..Default::default()
    };
    spool(doc, dc, &info, 1..2, false, true, &|| false).unwrap();
}
