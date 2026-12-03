use super::http::{HttpRequestOptions, download_to_writer};
use super::parser::RemoteImageRef;
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

const MAX_REMOTE_IMAGE_BYTES: u64 = 20 * 1024 * 1024;
const MAX_DOWNLOAD_WORKERS: usize = 4;

#[derive(Clone, Debug, Default)]
pub struct RemoteImagesOutput {
    pub downloaded: HashMap<String, String>,
    pub warnings: Vec<String>,
}

pub fn sniff_image_ext(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Some("png");
    }
    if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        return Some("jpg");
    }
    if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        return Some("gif");
    }
    if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        return Some("webp");
    }

    let no_bom = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
    let prefix = &no_bom[..no_bom.len().min(512)];
    if let Ok(text) = std::str::from_utf8(prefix) {
        let lower = text.trim_start().to_ascii_lowercase();
        if lower.starts_with("<svg")
            || ((lower.starts_with("<?xml")
                || lower.starts_with("<!--")
                || lower.starts_with("<!doctype svg"))
                && lower.contains("<svg"))
        {
            return Some("svg");
        }
    }
    None
}

pub fn short_sha256_hex10(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut hex = String::with_capacity(10);
    for b in &digest[..5] {
        use std::fmt::Write as _;
        let _ = write!(hex, "{b:02x}");
    }
    hex
}

fn sanitize_url_stem(raw_url: &str) -> String {
    let base = raw_url
        .split(['?', '#'])
        .next()
        .unwrap_or("")
        .trim_end_matches('/');
    let segment = base.rsplit('/').next().unwrap_or("");
    let stem = segment.rsplit_once('.').map(|(s, _)| s).unwrap_or(segment);
    stem.chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-'))
        .take(24)
        .collect()
}

pub fn deterministic_remote_name(raw_url: &str, ext: &str) -> String {
    let hash10 = short_sha256_hex10(raw_url.as_bytes());
    let stem = sanitize_url_stem(raw_url);
    if stem.is_empty() {
        format!("remote-{hash10}.{ext}")
    } else {
        format!("remote-{stem}-{hash10}.{ext}")
    }
}

pub fn fetch_remote_images(
    refs: &[RemoteImageRef],
    assets_abs_dir: &Path,
    cancel: &AtomicBool,
) -> RemoteImagesOutput {
    let mut seen = HashSet::new();
    let mut unique_urls = Vec::new();
    for r in refs {
        if seen.insert(r.url.clone()) {
            unique_urls.push(r.url.clone());
        }
    }
    if unique_urls.is_empty() {
        return RemoteImagesOutput::default();
    }

    if let Err(e) = fs::create_dir_all(assets_abs_dir) {
        return RemoteImagesOutput {
            downloaded: HashMap::new(),
            warnings: vec![crate::tr_format!(
                "创建远程图片缓存目录失败: {}",
                "Failed to create remote image cache directory: {}",
                e
            )],
        };
    }

    let next_idx = AtomicUsize::new(0);
    let downloaded = Mutex::new(HashMap::<String, String>::new());
    let warnings = Mutex::new(Vec::<String>::new());
    let worker_count = unique_urls.len().clamp(1, MAX_DOWNLOAD_WORKERS);

    std::thread::scope(|scope| {
        for _ in 0..worker_count {
            scope.spawn(|| {
                loop {
                    if cancel.load(Ordering::Relaxed) {
                        break;
                    }
                    let idx = next_idx.fetch_add(1, Ordering::Relaxed);
                    let Some(url) = unique_urls.get(idx) else {
                        break;
                    };
                    match fetch_bytes(url, cancel) {
                        Ok(bytes) => match sniff_image_ext(&bytes) {
                            Some(ext) => {
                                let file_name = deterministic_remote_name(url, ext);
                                let dest = assets_abs_dir.join(&file_name);
                                match fs::write(&dest, &bytes) {
                                    Ok(()) => {
                                        downloaded
                                            .lock()
                                            .unwrap_or_else(|e| e.into_inner())
                                            .insert(url.clone(), file_name);
                                    }
                                    Err(e) => {
                                        warnings
                                            .lock()
                                            .unwrap_or_else(|e| e.into_inner())
                                            .push(crate::tr_format!(
                                                "保存远程图片失败（{}），已降级为链接: {}",
                                                "Failed to save remote image ({}), fell back to link: {}",
                                                e,
                                                url
                                            ));
                                    }
                                }
                            }
                            None => {
                                warnings
                                    .lock()
                                    .unwrap_or_else(|e| e.into_inner())
                                    .push(crate::tr_format!(
                                        "远程图片下载成功但不是 Typst 支持的图片格式，已降级为链接: {}",
                                        "Remote resource is not a Typst-supported image format, fell back to link: {}",
                                        url
                                    ));
                            }
                        },
                        Err(err) => {
                            if !cancel.load(Ordering::Relaxed) {
                                warnings
                                    .lock()
                                    .unwrap_or_else(|e| e.into_inner())
                                    .push(crate::tr_format!(
                                        "下载远程图片失败（{}），已降级为链接: {}",
                                        "Failed to download remote image ({}), fell back to link: {}",
                                        err,
                                        url
                                    ));
                            }
                        }
                    }
                }
            });
        }
    });

    RemoteImagesOutput {
        downloaded: downloaded.into_inner().unwrap_or_default(),
        warnings: warnings.into_inner().unwrap_or_default(),
    }
}

fn fetch_bytes(raw_url: &str, cancel: &AtomicBool) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    let opts = HttpRequestOptions {
        user_agent: "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36",
        accept: Some(
            "Accept: image/webp,image/png,image/jpeg,image/gif,image/svg+xml,image/*,*/*;q=0.8\r\n",
        ),
        max_bytes: MAX_REMOTE_IMAGE_BYTES,
        timeouts_ms: (8000, 10000, 10000, 20000),
        bypass_proxy_for_loopback: true,
    };
    download_to_writer(raw_url, &opts, cancel, &|_, _| {}, &mut bytes)?;
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;

    #[test]
    fn sniffs_supported_image_formats_and_rejects_html() {
        assert_eq!(
            sniff_image_ext(b"\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR"),
            Some("png")
        );
        assert_eq!(sniff_image_ext(&[0xFF, 0xD8, 0xFF, 0xE0]), Some("jpg"));
        assert_eq!(sniff_image_ext(b"GIF89a\x01\x00"), Some("gif"));
        assert_eq!(sniff_image_ext(b"RIFF\x10\x00\x00\x00WEBP"), Some("webp"));
        assert_eq!(
            sniff_image_ext(b"\xef\xbb\xbf<svg xmlns=\"http://www.w3.org/2000/svg\"/>"),
            Some("svg")
        );
        assert_eq!(
            sniff_image_ext(b"<?xml version=\"1.0\"?><svg viewBox=\"0 0 10 10\"/>"),
            Some("svg")
        );
        assert_eq!(sniff_image_ext(b"<!DOCTYPE html><html>login</html>"), None);
    }

    #[test]
    fn downloads_loopback_images_dedups_and_reuses_deterministic_names() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let png_bytes: Vec<u8> = vec![
            0x89, b'P', b'N', b'G', b'\r', b'\n', 0x1A, b'\n', 0x00, 0x00, 0x00, 0x0D, b'I', b'H',
            b'D', b'R',
        ];
        let png_clone = png_bytes.clone();

        let server = std::thread::spawn(move || {
            for _ in 0..3 {
                let Ok((mut stream, _)) = listener.accept() else {
                    break;
                };
                let mut req_buf = [0u8; 2048];
                let n = stream.read(&mut req_buf).unwrap_or(0);
                let req = String::from_utf8_lossy(&req_buf[..n]);
                let first_line = req.lines().next().unwrap_or("");
                if first_line.contains("/img-no-ext") {
                    let header = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: image/png\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        png_clone.len()
                    );
                    let _ = stream.write_all(header.as_bytes());
                    let _ = stream.write_all(&png_clone);
                } else {
                    let body = b"<html><body>Please login</body></html>";
                    let header = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        body.len()
                    );
                    let _ = stream.write_all(header.as_bytes());
                    let _ = stream.write_all(body);
                }
            }
        });

        let ok_url = format!("http://{addr}/img-no-ext?token=1");
        let html_url = format!("http://{addr}/login.png");
        let refs = vec![
            RemoteImageRef {
                id: "rimg-1".into(),
                url: ok_url.clone(),
                alt: "ok".into(),
                is_block: true,
                width_px: None,
                link_url: None,
            },
            RemoteImageRef {
                id: "rimg-2".into(),
                url: ok_url.clone(),
                alt: "dup".into(),
                is_block: true,
                width_px: None,
                link_url: None,
            },
            RemoteImageRef {
                id: "rimg-3".into(),
                url: html_url.clone(),
                alt: "bad".into(),
                is_block: true,
                width_px: None,
                link_url: None,
            },
        ];

        let tmp = tempfile::tempdir().unwrap();
        let cancel = AtomicBool::new(false);
        let out1 = fetch_remote_images(&refs, tmp.path(), &cancel);
        let saved1 = out1
            .downloaded
            .get(&ok_url)
            .expect("should save PNG")
            .clone();
        assert!(saved1.ends_with(".png"), "saved file: {saved1}");
        assert_eq!(fs::read(tmp.path().join(&saved1)).unwrap(), png_bytes);
        assert!(!out1.downloaded.contains_key(&html_url));
        assert_eq!(out1.warnings.len(), 1);

        // Second conversion into the same directory reuses the exact filename without creating -1 copies.
        let out2 = fetch_remote_images(&refs[..1], tmp.path(), &cancel);
        let _ = server.join();
        let saved2 = out2.downloaded.get(&ok_url).expect("should save PNG again");
        assert_eq!(&saved1, saved2);
        let count = fs::read_dir(tmp.path()).unwrap().count();
        assert_eq!(count, 1, "expected 1 deterministic file in cache dir");
    }
}
