use crate::i18n::tr;
use std::{ffi::c_void, ptr};
use url::Url;
use windows::{
    Win32::Networking::WinHttp::*,
    core::{HSTRING, PCWSTR, w},
};

struct Internet(*mut c_void);

impl Internet {
    fn new(raw: *mut c_void) -> Result<Self, String> {
        if raw.is_null() {
            Err(std::io::Error::last_os_error().to_string())
        } else {
            Ok(Self(raw))
        }
    }
}
impl Drop for Internet {
    fn drop(&mut self) {
        unsafe {
            let _ = WinHttpCloseHandle(self.0);
        }
    }
}

pub(crate) struct Client {
    connection: Internet,
    _session: Internet,
    secure: bool,
}

impl Client {
    pub(crate) fn new(url: &Url) -> Result<Self, String> {
        unsafe {
            let session = Internet::new(WinHttpOpen(
                w!("PaperRipple"),
                WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
                PCWSTR::null(),
                PCWSTR::null(),
                0,
            ))?;
            WinHttpSetTimeouts(session.0, 8000, 12000, 12000, 20000).map_err(|e| e.to_string())?;
            let host = url
                .host_str()
                .ok_or(tr("更新源缺少主机名"))?
                .trim_matches(['[', ']']);
            let connection = Internet::new(WinHttpConnect(
                session.0,
                &HSTRING::from(host),
                url.port_or_known_default().ok_or(tr("无效的更新端口"))?,
                0,
            ))?;
            Ok(Self {
                connection,
                _session: session,
                secure: url.scheme() == "https",
            })
        }
    }

    pub(super) fn get(&self, url: &Url, limit: usize) -> Result<Vec<u8>, String> {
        let mut out = Vec::new();
        self.get_chunks(url, limit, |chunk| {
            out.extend_from_slice(chunk);
            Ok(())
        })?;
        Ok(out)
    }

    pub(crate) fn get_chunks(
        &self,
        url: &Url,
        limit: usize,
        mut consume: impl FnMut(&[u8]) -> Result<(), String>,
    ) -> Result<(), String> {
        let path = &url[url::Position::BeforePath..url::Position::AfterQuery];
        unsafe {
            let flags = if self.secure {
                WINHTTP_FLAG_SECURE
            } else {
                WINHTTP_OPEN_REQUEST_FLAGS::default()
            };
            let request = Internet::new(WinHttpOpenRequest(
                self.connection.0,
                w!("GET"),
                &HSTRING::from(path),
                PCWSTR::null(),
                PCWSTR::null(),
                ptr::null(),
                flags,
            ))?;
            WinHttpSetOption(
                Some(request.0),
                WINHTTP_OPTION_REDIRECT_POLICY,
                Some(&WINHTTP_OPTION_REDIRECT_POLICY_NEVER.to_ne_bytes()),
            )
            .map_err(|e| e.to_string())?;
            WinHttpSendRequest(request.0, None, None, 0, 0, 0).map_err(|e| e.to_string())?;
            WinHttpReceiveResponse(request.0, ptr::null_mut()).map_err(|e| e.to_string())?;
            let mut status = 0u32;
            let mut size = 4u32;
            WinHttpQueryHeaders(
                request.0,
                WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
                PCWSTR::null(),
                Some((&mut status as *mut u32).cast()),
                &mut size,
                ptr::null_mut(),
            )
            .map_err(|e| e.to_string())?;
            if status == 404 {
                return Err(tr("仓库尚未提供请求的文件（HTTP 404）").into());
            }
            if status != 200 {
                return Err(crate::tr_format!(
                    "下载服务器返回 HTTP {status}",
                    "Download server returned HTTP {status}"
                ));
            }
            let mut received = 0;
            let mut buf = [0u8; 32768];
            loop {
                let mut read = 0;
                WinHttpReadData(
                    request.0,
                    buf.as_mut_ptr().cast(),
                    buf.len() as u32,
                    &mut read,
                )
                .map_err(|e| e.to_string())?;
                if read == 0 {
                    return Ok(());
                }
                received += read as usize;
                if received > limit {
                    return Err(tr("下载超过声明的大小").into());
                }
                consume(&buf[..read as usize])?;
            }
        }
    }
}
