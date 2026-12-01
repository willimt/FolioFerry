use crate::pdf::snapshot::Snapshot;
use std::{io, mem, ptr};
use windows::{
    Win32::{
        Foundation::{GlobalFree, HANDLE, HGLOBAL, HWND},
        System::{
            DataExchange::{
                CloseClipboard, EmptyClipboard, OpenClipboard, RegisterClipboardFormatW,
                SetClipboardData,
            },
            Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock},
            Ole::CF_DIB,
        },
    },
    core::w,
};

pub(super) fn dib(image: &Snapshot, ppm: u32) -> Vec<u8> {
    // CF_DIB expects a BITMAPINFOHEADER followed by bottom-up, DWORD-aligned rows.
    let mut out = Vec::with_capacity(40 + image.bgra.len());
    for field in [40, image.width, image.height] {
        out.extend_from_slice(&field.to_le_bytes());
    }
    out.extend_from_slice(&1u16.to_le_bytes()); // planes
    out.extend_from_slice(&32u16.to_le_bytes()); // bits per pixel
    for field in [0, image.bgra.len() as u32, ppm, ppm, 0, 0] {
        out.extend_from_slice(&field.to_le_bytes());
    }
    for row in image.bgra.rchunks_exact(image.width as usize * 4) {
        out.extend_from_slice(row);
    }
    out
}

struct Block(HGLOBAL);

impl Block {
    fn new(bytes: &[u8]) -> windows::core::Result<Self> {
        unsafe {
            let block = Self(GlobalAlloc(GMEM_MOVEABLE, bytes.len())?);
            let ptr = GlobalLock(block.0);
            if ptr.is_null() {
                return Err(windows::core::Error::from_win32());
            }
            ptr::copy_nonoverlapping(bytes.as_ptr(), ptr.cast(), bytes.len());
            let _ = GlobalUnlock(block.0);
            Ok(block)
        }
    }

    fn publish(self, format: u32) -> windows::core::Result<()> {
        unsafe {
            SetClipboardData(format, Some(HANDLE(self.0.0)))?;
        }
        mem::forget(self); // The clipboard owns this HGLOBAL after SetClipboardData succeeds.
        Ok(())
    }
}

impl Drop for Block {
    fn drop(&mut self) {
        unsafe {
            let _ = GlobalFree(Some(self.0));
        }
    }
}

pub(super) fn publish(owner: HWND, dib: &[u8], png: &[u8]) -> io::Result<()> {
    let format = unsafe { RegisterClipboardFormatW(w!("PNG")) };
    if format == 0 {
        return Err(io::Error::last_os_error());
    }
    // Allocate everything first. A failed allocation must leave the previous clipboard intact.
    let dib = Block::new(dib)?;
    let png = Block::new(png)?;
    unsafe {
        OpenClipboard(Some(owner))
            .map_err(|_| io::Error::other(crate::i18n::tr("剪贴板正被占用，请重试。")))?;
        let result = EmptyClipboard()
            .and_then(|()| dib.publish(u32::from(CF_DIB.0)))
            .and_then(|()| png.publish(format));
        let close = CloseClipboard();
        result.and(close)?;
    }
    Ok(())
}
