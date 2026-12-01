use crate::i18n::tr;
pub(crate) mod http;
#[cfg(test)]
mod tests;

use semver::Version;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::{HashMap, HashSet},
    fs::{self, File},
    io::{Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    process::Command,
};
use url::Url;

const BLOCK: usize = 256 * 1024;
const MANIFEST_LIMIT: usize = 2 * 1024 * 1024;
struct ReleaseLayout {
    product: &'static str,
    executable: &'static str,
    marker: &'static str,
    store: &'static str,
    feed: &'static str,
}

const CURRENT: ReleaseLayout = ReleaseLayout {
    product: "FolioFerry",
    executable: "FolioFerry.exe",
    marker: "FolioFerry.portable",
    store: "FolioFerryVersions",
    feed: "https://raw.githubusercontent.com/willimt/FolioFerry/updates/folioferry.json",
};
// Existing root launchers validate the original product, filenames and version store.
const LEGACY: ReleaseLayout = ReleaseLayout {
    product: "PaperRipple",
    executable: "PaperRipple.exe",
    marker: "PaperRipple.portable",
    store: "PaperRippleVersions",
    feed: "https://raw.githubusercontent.com/willimt/FolioFerry/updates/manifest.json",
};

fn installed_layout(root: &Path) -> Option<&'static ReleaseLayout> {
    [&CURRENT, &LEGACY]
        .into_iter()
        .find(|layout| root.join(layout.marker).is_file())
}

pub(crate) fn launcher_at(root: &Path) -> Option<PathBuf> {
    Some(root.join(installed_layout(root)?.executable))
}

pub(crate) fn default_feed() -> &'static str {
    std::env::current_exe()
        .ok()
        .and_then(|exe| installed_layout(install_root(exe.parent()?)))
        .unwrap_or(&CURRENT)
        .feed
}

pub(crate) fn is_official_feed(feed: &str) -> bool {
    feed == LEGACY.feed
        || feed == CURRENT.feed
        || matches!(
            feed,
            "https://raw.githubusercontent.com/willimt/PaperRipple/updates/manifest.json"
                | "https://raw.githubusercontent.com/willimt/PaperRipple/updates/folioferry.json"
        )
}

#[derive(Deserialize, Serialize)]
struct ReleaseFile {
    path: String,
    size: u64,
    sha256: String,
    blocks: Vec<String>,
}
#[derive(Deserialize, Serialize)]
struct Manifest {
    format: u32,
    product: String,
    target: String,
    version: String,
    block_size: usize,
    files: Vec<ReleaseFile>,
}
pub(crate) struct Release {
    source: Url,
    manifest: Manifest,
    bytes: Vec<u8>,
}
impl Release {
    pub fn version(&self) -> &str {
        &self.manifest.version
    }
}

fn valid_hash(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|b| b.is_ascii_digit() || matches!(b, b'a'..=b'f'))
}
fn hash(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
fn file_hash(path: &Path) -> Result<String, String> {
    let mut file = File::open(path).map_err(|e| e.to_string())?;
    let mut digest = Sha256::new();
    std::io::copy(&mut file, &mut digest).map_err(|e| e.to_string())?;
    Ok(format!("{:x}", digest.finalize()))
}

pub fn feed_url(input: &str) -> Result<Url, String> {
    let url = Url::parse(input.trim()).map_err(|_| tr("请输入完整的 HTTPS 清单地址"))?;
    let loopback = url
        .host_str()
        .is_some_and(|s| matches!(s, "localhost" | "127.0.0.1" | "[::1]"));
    if !(url.scheme() == "https" || (url.scheme() == "http" && loopback))
        || url.host().is_none()
        || !url.username().is_empty()
        || url.password().is_some()
        || url.fragment().is_some()
    {
        return Err(tr("更新源须使用 HTTPS，本机回环地址也可使用 HTTP。").into());
    }
    Ok(url)
}
fn allowed_path(path: &str, layout: &ReleaseLayout) -> bool {
    if path == layout.executable
        || path == layout.marker
        || matches!(path, "pdfium.dll" | "vcruntime140.dll")
    {
        return true;
    }
    path.starts_with("licenses/")
        && path.len() < 240
        && path.split('/').all(|part| {
            let name = part.split('.').next().unwrap_or("").to_ascii_uppercase();
            !part.is_empty()
                && !part.starts_with('.')
                && !part.ends_with('.')
                && part
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
                && !matches!(name.as_str(), "CON" | "NUL" | "PRN" | "AUX")
                && !(name.len() == 4
                    && (name.starts_with("COM") || name.starts_with("LPT"))
                    && name.as_bytes()[3].is_ascii_digit())
        })
}
fn parse(bytes: &[u8]) -> Result<Manifest, String> {
    let m: Manifest = serde_json::from_slice(bytes).map_err(|e| {
        crate::tr_format!(
            "无法读取更新清单：{e}",
            "Could not read the update manifest: {e}"
        )
    })?;
    let layout = [&CURRENT, &LEGACY]
        .into_iter()
        .find(|l| l.product == m.product)
        .ok_or(tr("更新清单与此版本不兼容"))?;
    if !matches!(m.format, 1 | 2)
        || m.target != "windows-x64"
        || m.block_size != BLOCK
        || m.files.len() > 2048
    {
        return Err(tr("更新清单与此版本不兼容").into());
    }
    Version::parse(&m.version).map_err(|_| tr("版本号无效"))?;
    let mut seen = HashSet::new();
    let mut total = 0u64;
    for f in &m.files {
        total = total.checked_add(f.size).ok_or(tr("发布文件过大"))?;
        if total > 1024 * 1024 * 1024
            || !allowed_path(&f.path, layout)
            || !seen.insert(f.path.to_ascii_lowercase())
            || !valid_hash(&f.sha256)
            || f.blocks.len() as u64 != f.size.div_ceil(BLOCK as u64)
            || !f.blocks.iter().all(|b| valid_hash(b))
        {
            return Err(tr("更新文件路径、大小或校验信息无效").into());
        }
    }
    if ![
        layout.executable,
        "pdfium.dll",
        "vcruntime140.dll",
        layout.marker,
    ]
    .iter()
    .all(|s| seen.contains(&s.to_ascii_lowercase()))
    {
        return Err(tr("更新缺少必需文件").into());
    }
    Ok(m)
}
pub fn check(feed: &str, current: &str) -> Result<Option<Release>, String> {
    let source = feed_url(feed)?;
    let bytes = http::Client::new(&source)?.get(&source, MANIFEST_LIMIT)?;
    let manifest = parse(&bytes)?;
    if Version::parse(&manifest.version).unwrap()
        <= Version::parse(current).map_err(|e| e.to_string())?
    {
        return Ok(None);
    }
    Ok(Some(Release {
        source,
        manifest,
        bytes,
    }))
}

pub(crate) fn install_root(binary_dir: &Path) -> &Path {
    if binary_dir
        .file_name()
        .and_then(|s| s.to_str())
        .is_some_and(valid_hash)
        && let Some(store) = binary_dir.parent()
        && let Some(root) = store.parent()
        && [&CURRENT, &LEGACY].into_iter().any(|layout| {
            store.file_name().is_some_and(|s| s == layout.store)
                && root.join(layout.marker).is_file()
        })
    {
        return root;
    }
    binary_dir
}

fn read_block(file: &mut File, offset: u64, length: usize) -> std::io::Result<Vec<u8>> {
    file.seek(SeekFrom::Start(offset))?;
    let mut bytes = vec![0; length];
    file.read_exact(&mut bytes)?;
    Ok(bytes)
}

fn verify(dir: &Path, m: &Manifest) -> Result<(), String> {
    for f in &m.files {
        let p = dir.join(&f.path);
        if fs::metadata(&p).map_err(|e| e.to_string())?.len() != f.size
            || file_hash(&p)? != f.sha256
        {
            return Err(crate::tr_format!(
                "文件校验失败：{}",
                "File verification failed: {}",
                f.path
            ));
        }
    }
    Ok(())
}

// Publish only a fully reconstructed release. Keep any damaged directory
// in place until staging succeeds, and restore it if the final rename fails.
fn publish_rebuilt(stage: &Path, destination: &Path) -> Result<(), String> {
    if !destination.try_exists().map_err(|e| e.to_string())? {
        return fs::rename(stage, destination).map_err(|e| e.to_string());
    }
    let backup = tempfile::tempdir_in(destination.parent().unwrap()).map_err(|e| e.to_string())?;
    let old = backup.path().join("previous");
    fs::rename(destination, &old).map_err(|e| {
        crate::tr_format!(
            "无法替换损坏的更新目录：{e}",
            "Could not replace the damaged update folder: {e}"
        )
    })?;
    if let Err(error) = fs::rename(stage, destination) {
        if let Err(restore) = fs::rename(&old, destination) {
            return Err(crate::tr_format!(
                "更新目录修复失败：{error}；还原失败：{restore}。旧目录保存在 {}",
                "Could not repair the update folder: {error}. Restore also failed: {restore}. The previous folder is at {}",
                backup.keep().display()
            ));
        }
        return Err(crate::tr_format!(
            "更新目录修复失败：{error}",
            "Could not repair the update folder: {error}"
        ));
    }
    Ok(())
}

/// Prepare a complete immutable version alongside the running program. Only the
/// final pointer swap affects the next launch. PDF and profile files are outside this store.
pub fn install(release: Release, running: &Path) -> Result<(String, u64), String> {
    let root = install_root(running);
    let layout = installed_layout(root).ok_or(tr("请从应用目录运行更新。"))?;
    if release.manifest.product != layout.product {
        return Err(tr("更新清单与此版本不兼容").into());
    }
    let store = root.join(layout.store);
    fs::create_dir_all(&store).map_err(|e| {
        crate::tr_format!(
            "无法写入应用目录：{e}",
            "Could not write to the application folder: {e}"
        )
    })?;
    let lock = File::options()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(store.join("install.lock"))
        .map_err(|e| e.to_string())?;
    lock.try_lock().map_err(|_| tr("另一个窗口正在准备更新"))?;
    // A second process can check an older feed while a newer release is staged.
    if let Ok((path, active)) = active_version(root)
        && Version::parse(&active.version).unwrap() > Version::parse(release.version()).unwrap()
    {
        verify(&path, &active)?;
        return Ok((active.version, 0));
    }
    let revision = hash(&release.bytes);
    let version_dir = store.join(&revision);
    let mut downloaded = 0u64;
    if !version_dir.is_dir() || verify(&version_dir, &release.manifest).is_err() {
        let stage = tempfile::tempdir_in(&store).map_err(|e| e.to_string())?;
        let needed: HashSet<&str> = release
            .manifest
            .files
            .iter()
            .flat_map(|f| f.blocks.iter().map(String::as_str))
            .collect();
        let mut local = HashMap::<String, (PathBuf, u64, usize)>::new();
        let mut buf = vec![0; BLOCK];
        let sources = std::iter::once(running).chain(
            (version_dir.is_dir() && version_dir != running).then_some(version_dir.as_path()),
        );
        for path in sources.flat_map(|dir| {
            release
                .manifest
                .files
                .iter()
                .map(move |f| dir.join(&f.path))
        }) {
            let Ok(mut source) = File::open(&path) else {
                continue;
            };
            let Ok(metadata) = source.metadata() else {
                continue;
            };
            let len = metadata.len();
            if len > 1024 * 1024 * 1024 {
                continue;
            }
            let mut offset = 0;
            while offset < len {
                let n = (len - offset).min(BLOCK as u64) as usize;
                if source.read_exact(&mut buf[..n]).is_err() {
                    break;
                }
                let key = hash(&buf[..n]);
                if needed.contains(key.as_str()) {
                    local
                        .entry(key)
                        .or_insert_with(|| (path.clone(), offset, n));
                }
                offset += n as u64;
            }
        }
        let client = http::Client::new(&release.source)?;
        for f in &release.manifest.files {
            let dest = stage.path().join(&f.path);
            fs::create_dir_all(dest.parent().unwrap()).map_err(|e| e.to_string())?;
            let mut out = File::create(&dest).map_err(|e| e.to_string())?;
            let mut digest = Sha256::new();
            for (i, key) in f.blocks.iter().enumerate() {
                let offset = (i * BLOCK) as u64;
                let len = (f.size - offset).min(BLOCK as u64) as usize;
                let existing = local
                    .get(key)
                    .filter(|(_, _, n)| *n == len)
                    .and_then(|(p, pos, n)| {
                        File::open(p)
                            .and_then(|mut file| read_block(&mut file, *pos, *n))
                            .ok()
                    })
                    .filter(|b| hash(b) == *key);
                let bytes = if let Some(b) = existing {
                    b
                } else {
                    let compressed = release.manifest.format == 2;
                    let extension = if compressed { ".gz" } else { "" };
                    let url = release
                        .source
                        .join(&format!("blocks/{key}{extension}"))
                        .map_err(|e| e.to_string())?;
                    let wire = client.get(&url, if compressed { len + 1024 } else { len })?;
                    downloaded += wire.len() as u64;
                    let b = if compressed {
                        let mut bytes = Vec::with_capacity(len);
                        flate2::read::GzDecoder::new(wire.as_slice())
                            .take(len as u64 + 1)
                            .read_to_end(&mut bytes)
                            .map_err(|e| {
                                crate::tr_format!(
                                    "更新分块解压失败：{e}",
                                    "Could not decompress an update block: {e}"
                                )
                            })?;
                        bytes
                    } else {
                        wire
                    };
                    if b.len() != len || hash(&b) != *key {
                        return Err(tr("更新分块校验失败，请稍后重试。").into());
                    }
                    b
                };
                digest.update(&bytes);
                out.write_all(&bytes).map_err(|e| e.to_string())?;
                local
                    .entry(key.clone())
                    .or_insert_with(|| (dest.clone(), offset, len));
            }
            if format!("{:x}", digest.finalize()) != f.sha256 {
                return Err(crate::tr_format!(
                    "文件摘要不匹配：{}",
                    "File checksum mismatch: {}",
                    f.path
                ));
            }
            out.sync_all().map_err(|e| e.to_string())?;
        }
        crate::preferences::write_atomic(&stage.path().join("release.json"), &release.bytes)
            .map_err(|e| e.to_string())?;
        publish_rebuilt(stage.path(), &version_dir)?;
    } else if file_hash(&version_dir.join("release.json")).as_deref() != Ok(revision.as_str()) {
        // The payload already matches. Restore missing or damaged metadata
        // without replacing binaries that might be in use.
        crate::preferences::write_atomic(&version_dir.join("release.json"), &release.bytes)
            .map_err(|e| e.to_string())?;
    }
    crate::preferences::write_atomic(&store.join("active"), revision.as_bytes())
        .map_err(|e| e.to_string())?;
    Ok((release.manifest.version, downloaded))
}

fn active_version(root: &Path) -> Result<(PathBuf, Manifest), String> {
    let layout = installed_layout(root).ok_or(tr("请从应用目录运行更新。"))?;
    let store = root.join(layout.store);
    let read_limited = |path, limit: usize| -> Result<Vec<u8>, String> {
        let mut bytes = Vec::new();
        File::open(path)
            .and_then(|file| file.take(limit as u64 + 1).read_to_end(&mut bytes))
            .map_err(|e| e.to_string())?;
        if bytes.len() > limit {
            return Err(tr("无效的更新记录").into());
        }
        Ok(bytes)
    };
    let rev = String::from_utf8(read_limited(store.join("active"), 64)?)
        .map_err(|_| tr("无效的更新记录").to_owned())?;
    if !valid_hash(&rev) {
        return Err(tr("无效的更新记录").into());
    }
    let path = store.join(&rev);
    let bytes = read_limited(path.join("release.json"), MANIFEST_LIMIT)?;
    if hash(&bytes) != rev {
        return Err(tr("本地更新清单校验失败").into());
    }
    let manifest = parse(&bytes)?;
    if manifest.product != layout.product {
        return Err(tr("更新清单与此版本不兼容").into());
    }
    Ok((path, manifest))
}

pub fn launch_active() -> bool {
    let Ok(exe) = std::env::current_exe() else {
        return false;
    };
    let Some(root) = exe.parent() else {
        return false;
    };
    if root != install_root(root) {
        return false;
    }
    let Some(layout) = installed_layout(root) else {
        return false;
    };
    let Ok((path, m)) = active_version(root) else {
        return false;
    };
    if Version::parse(&m.version).unwrap() <= Version::parse(env!("CARGO_PKG_VERSION")).unwrap()
        || verify(&path, &m).is_err()
    {
        return false;
    }
    Command::new(path.join(layout.executable))
        .args(std::env::args_os().skip(1))
        .spawn()
        .is_ok()
}
