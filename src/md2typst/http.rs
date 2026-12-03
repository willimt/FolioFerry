use std::io::Write;
use std::sync::atomic::{AtomicBool, Ordering};

pub struct HttpRequestOptions<'a> {
    pub user_agent: &'a str,
    pub accept: Option<&'a str>,
    pub max_bytes: u64,
    pub timeouts_ms: (i32, i32, i32, i32),
    pub bypass_proxy_for_loopback: bool,
}

#[cfg(windows)]
pub fn download_to_writer(
    raw_url: &str,
    opts: &HttpRequestOptions<'_>,
    cancel: &AtomicBool,
    on_progress: &(dyn Fn(u64, Option<u64>) + Send + Sync),
    writer: &mut dyn Write,
) -> Result<(), String> {
    use windows::Win32::Networking::WinHttp::*;

    let parsed = url::Url::parse(raw_url).map_err(|e| e.to_string())?;
    if !matches!(parsed.scheme(), "http" | "https") {
        return Err(crate::tr_format!(
            "不支持的协议: {}",
            "Unsupported protocol: {}",
            parsed.scheme()
        ));
    }

    let is_loopback = opts.bypass_proxy_for_loopback
        && parsed
            .host_str()
            .map(|h| {
                let clean = h.trim_matches(['[', ']']);
                clean.eq_ignore_ascii_case("localhost") || clean == "127.0.0.1" || clean == "::1"
            })
            .unwrap_or(false);

    if is_loopback {
        return download_winhttp_once(
            &parsed,
            opts,
            WINHTTP_ACCESS_TYPE_NO_PROXY,
            cancel,
            on_progress,
            writer,
        )
        .map_err(|(e, _)| e);
    }

    match download_winhttp_once(
        &parsed,
        opts,
        WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
        cancel,
        on_progress,
        writer,
    ) {
        Ok(()) => Ok(()),
        Err((_, true)) if !cancel.load(Ordering::Relaxed) => download_winhttp_once(
            &parsed,
            opts,
            WINHTTP_ACCESS_TYPE_NO_PROXY,
            cancel,
            on_progress,
            writer,
        )
        .map_err(|(e, _)| e),
        Err((e, _)) => Err(e),
    }
}

#[cfg(not(windows))]
pub fn download_to_writer(
    _raw_url: &str,
    _opts: &HttpRequestOptions<'_>,
    _cancel: &AtomicBool,
    _on_progress: &(dyn Fn(u64, Option<u64>) + Send + Sync),
    _writer: &mut dyn Write,
) -> Result<(), String> {
    Err(crate::tr_format!(
        "当前仅支持在 Windows 上使用 WinHTTP 下载。",
        "WinHTTP downloads are only supported on Windows."
    ))
}

#[cfg(windows)]
fn download_winhttp_once(
    url: &url::Url,
    opts: &HttpRequestOptions<'_>,
    access_type: windows::Win32::Networking::WinHttp::WINHTTP_ACCESS_TYPE,
    cancel: &AtomicBool,
    on_progress: &(dyn Fn(u64, Option<u64>) + Send + Sync),
    writer: &mut dyn Write,
) -> Result<(), (String, bool)> {
    use std::ffi::c_void;
    use std::ptr;
    use windows::Win32::Networking::WinHttp::*;
    use windows::core::{Error, HRESULT, HSTRING, PCWSTR, w};

    struct HandleGuard(*mut c_void);
    impl Drop for HandleGuard {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe {
                    let _ = WinHttpCloseHandle(self.0);
                }
            }
        }
    }

    let retry_code = |err: &Error| -> bool {
        [
            ERROR_WINHTTP_CANNOT_CONNECT,
            ERROR_WINHTTP_CONNECTION_ERROR,
            ERROR_WINHTTP_TIMEOUT,
            ERROR_WINHTTP_NAME_NOT_RESOLVED,
            ERROR_WINHTTP_AUTODETECTION_FAILED,
            ERROR_WINHTTP_AUTO_PROXY_SERVICE_ERROR,
            ERROR_WINHTTP_BAD_AUTO_PROXY_SCRIPT,
            ERROR_WINHTTP_UNABLE_TO_DOWNLOAD_SCRIPT,
        ]
        .into_iter()
        .any(|c| err.code() == HRESULT::from_win32(c))
    };
    let map_err = |e: Error| -> (String, bool) { (e.to_string(), retry_code(&e)) };

    if cancel.load(Ordering::Relaxed) {
        return Err((
            crate::tr_format!("已取消下载。", "Download cancelled."),
            false,
        ));
    }

    unsafe {
        let ua = HSTRING::from(opts.user_agent);
        let session = HandleGuard(WinHttpOpen(
            &ua,
            access_type,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        ));
        if session.0.is_null() {
            return Err(map_err(Error::from_win32()));
        }
        let (resolve_ms, connect_ms, send_ms, receive_ms) = opts.timeouts_ms;
        WinHttpSetTimeouts(session.0, resolve_ms, connect_ms, send_ms, receive_ms)
            .map_err(map_err)?;

        let host = url
            .host_str()
            .ok_or_else(|| {
                (
                    crate::tr_format!("下载地址缺少主机名。", "Download URL is missing a host."),
                    false,
                )
            })?
            .trim_matches(['[', ']']);
        let port = url.port_or_known_default().ok_or_else(|| {
            (
                crate::tr_format!("下载地址端口无效。", "Download URL has an invalid port."),
                false,
            )
        })?;
        let conn = HandleGuard(WinHttpConnect(session.0, &HSTRING::from(host), port, 0));
        if conn.0.is_null() {
            return Err(map_err(Error::from_win32()));
        }

        let path = &url[url::Position::BeforePath..url::Position::AfterQuery];
        let flags = if url.scheme() == "https" {
            WINHTTP_FLAG_SECURE
        } else {
            WINHTTP_OPEN_REQUEST_FLAGS::default()
        };
        let req = HandleGuard(WinHttpOpenRequest(
            conn.0,
            w!("GET"),
            &HSTRING::from(path),
            PCWSTR::null(),
            PCWSTR::null(),
            ptr::null(),
            flags,
        ));
        if req.0.is_null() {
            return Err(map_err(Error::from_win32()));
        }

        let policy = WINHTTP_OPTION_REDIRECT_POLICY_DISALLOW_HTTPS_TO_HTTP.to_ne_bytes();
        WinHttpSetOption(Some(req.0), WINHTTP_OPTION_REDIRECT_POLICY, Some(&policy))
            .map_err(map_err)?;

        if let Some(accept_hdr) = opts.accept {
            let hdr_wide: Vec<u16> = accept_hdr.encode_utf16().chain(Some(0)).collect();
            let _ = WinHttpAddRequestHeaders(
                req.0,
                &hdr_wide[..hdr_wide.len() - 1],
                WINHTTP_ADDREQ_FLAG_ADD | WINHTTP_ADDREQ_FLAG_REPLACE,
            );
        }

        WinHttpSendRequest(req.0, None, None, 0, 0, 0).map_err(map_err)?;
        WinHttpReceiveResponse(req.0, ptr::null_mut()).map_err(map_err)?;

        let mut status = 0u32;
        let mut status_len = 4u32;
        WinHttpQueryHeaders(
            req.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some((&mut status as *mut u32).cast()),
            &mut status_len,
            ptr::null_mut(),
        )
        .map_err(map_err)?;
        if status != 200 {
            return Err((format!("HTTP {status}"), false));
        }

        let mut content_len = 0u64;
        let mut cl_len = 8u32;
        let total = if WinHttpQueryHeaders(
            req.0,
            WINHTTP_QUERY_CONTENT_LENGTH | WINHTTP_QUERY_FLAG_NUMBER64,
            PCWSTR::null(),
            Some((&mut content_len as *mut u64).cast()),
            &mut cl_len,
            ptr::null_mut(),
        )
        .is_ok()
            && content_len > 0
        {
            Some(content_len)
        } else {
            None
        };

        let mut received = 0u64;
        let mut buf = [0u8; 32768];
        on_progress(0, total);
        loop {
            if cancel.load(Ordering::Relaxed) {
                return Err((
                    crate::tr_format!("已取消下载。", "Download cancelled."),
                    false,
                ));
            }
            let mut read = 0u32;
            WinHttpReadData(req.0, buf.as_mut_ptr().cast(), buf.len() as u32, &mut read)
                .map_err(map_err)?;
            if read == 0 {
                break;
            }
            received += read as u64;
            if received > opts.max_bytes {
                return Err((
                    crate::tr_format!(
                        "下载文件超出大小限制。",
                        "Downloaded file exceeds the size limit."
                    ),
                    false,
                ));
            }
            writer
                .write_all(&buf[..read as usize])
                .map_err(|e| (e.to_string(), false))?;
            on_progress(received, total);
        }
        writer.flush().map_err(|e| (e.to_string(), false))?;
        Ok(())
    }
}
