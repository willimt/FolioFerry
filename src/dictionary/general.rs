use super::{Dictionary, Entry, EntrySource};
use crate::i18n::tr;
use crate::{preferences::data_dir, update::http::Client};
use flate2::read::GzDecoder;
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io::{self, BufReader, Read, Seek, Write},
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
};
use tempfile::NamedTempFile;
use url::Url;

mod csv;
mod release;
use release::*;

pub(crate) const PACK_BYTES: usize = GZIP_SIZE;
pub(crate) const FALLBACK_BYTES: usize = CSV_SIZE;
pub(crate) const PACK_WORDS: usize = WORD_COUNT + PHRASE_COUNT;

const CACHE_NAME: &str = "ecdict-en-zh-v1.tsv";
const BUNDLED_PATH: &str = "dictionaries/ecdict-en-zh-v1.tsv.gz";
const PROJECT_URL: &str = "https://raw.githubusercontent.com/willimt/FolioFerry/main/assets/dictionary/ecdict-en-zh-v1.tsv.gz";
const UPSTREAM_URL: &str = "https://raw.githubusercontent.com/skywind3000/ECDICT/39cfb9672c0906b63569e0453c2e6abfb9ab182a/ecdict.csv";

pub(crate) struct GeneralPack {
    words: WordIndex,
    phrases: WordIndex,
}

impl GeneralPack {
    pub(super) fn from_text(text: String, cancel: &AtomicBool) -> Result<Self, String> {
        let words = WordIndex::from_text(text, cancel)?;
        let phrases = include_bytes!("../../assets/dictionary/ecdict-phrases-en-zh-v1.tsv.gz");
        let bytes = read_verified(
            GzDecoder::new(phrases.as_slice()),
            PHRASE_BYTES,
            PHRASE_HASH,
            cancel,
        )?
        .ok_or(tr("词库排序或内容无效"))?;
        let text = String::from_utf8(bytes).map_err(|_| tr("词库不是 UTF-8 编码"))?;
        let phrases = WordIndex::from_text(text, cancel)?;
        if phrases.offsets.len() != PHRASE_COUNT {
            return Err(tr("词库条目数不匹配").into());
        }
        Ok(Self { words, phrases })
    }

    pub(super) fn len(&self) -> usize {
        self.words.offsets.len() + self.phrases.offsets.len()
    }

    pub(super) fn lookup(&self, key: &str) -> Option<Entry> {
        if key.contains(' ') {
            self.phrases.lookup(key)
        } else {
            self.words.lookup(key)
        }
    }
}

/// Store UTF-8 once. Binary search uses one offset per headword.
struct WordIndex {
    text: String,
    offsets: Vec<u32>,
}

impl WordIndex {
    fn from_text(text: String, cancel: &AtomicBool) -> Result<Self, String> {
        let mut offsets = Vec::new();
        let mut offset = 0;
        let mut previous = "";
        for (i, line) in text.split_inclusive('\n').enumerate() {
            if i % 4096 == 0 {
                check_cancel(cancel)?;
            }
            let (key, rest) = line.split_once('\t').ok_or(tr("词库缺少词头"))?;
            let (meaning, _) = rest.split_once('\t').ok_or(tr("词库条目不完整"))?;
            if key <= previous || meaning.is_empty() || !line.ends_with('\n') {
                return Err(tr("词库排序或内容无效").into());
            }
            offsets.push(u32::try_from(offset).map_err(|_| tr("词库太大"))?);
            offset += line.len();
            previous = key;
        }
        Ok(Self { text, offsets })
    }

    fn lookup(&self, key: &str) -> Option<Entry> {
        let i = self
            .offsets
            .binary_search_by(|&offset| {
                self.text[offset as usize..]
                    .split_once('\t')
                    .unwrap()
                    .0
                    .cmp(key)
            })
            .ok()?;
        let end = self
            .offsets
            .get(i + 1)
            .map_or(self.text.len(), |&offset| offset as usize);
        let row = &self.text[self.offsets[i] as usize..end - 1];
        let mut fields = row.splitn(3, '\t');
        Some(Entry {
            headword: fields.next()?.into(),
            definition: fields.next()?.into(),
            phonetic: fields.next()?.into(),
            source: EntrySource::General,
        })
    }
}

fn check_cancel(cancel: &AtomicBool) -> Result<(), String> {
    if cancel.load(Ordering::Acquire) {
        Err(tr("词库加载已取消").into())
    } else {
        Ok(())
    }
}

/// None means an incomplete or stale payload, which can be repaired by downloading again.
fn read_verified(
    mut reader: impl Read,
    size: usize,
    hash: &str,
    cancel: &AtomicBool,
) -> Result<Option<Vec<u8>>, String> {
    let mut bytes = Vec::with_capacity(size);
    let mut digest = Sha256::new();
    let mut buf = [0; 64 * 1024];
    loop {
        check_cancel(cancel)?;
        let n = reader.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        if bytes.len() + n > size {
            return Ok(None);
        }
        digest.update(&buf[..n]);
        bytes.extend_from_slice(&buf[..n]);
    }
    Ok((bytes.len() == size && format!("{:x}", digest.finalize()) == hash).then_some(bytes))
}

fn decode(bytes: Vec<u8>, cancel: &AtomicBool) -> Result<GeneralPack, String> {
    let text = String::from_utf8(bytes).map_err(|_| tr("词库不是 UTF-8 编码"))?;
    let pack = GeneralPack::from_text(text, cancel)?;
    if pack.len() != PACK_WORDS {
        return Err(tr("词库条目数不匹配").into());
    }
    Ok(pack)
}

fn verified_file(
    path: &Path,
    size: usize,
    hash: &str,
    cancel: &AtomicBool,
) -> Result<Option<Vec<u8>>, String> {
    check_cancel(cancel)?;
    let file = match File::open(path) {
        Ok(file) => file,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => {
            return Err(crate::tr_format!(
                "无法读取已安装词库：{e}",
                "Could not read the installed dictionary: {e}"
            ));
        }
    };
    if file.metadata().map_err(|e| e.to_string())?.len() != size as u64 {
        return Ok(None);
    }
    read_verified(file, size, hash, cancel)
}

fn cached_at(path: &Path, cancel: &AtomicBool) -> Result<Option<GeneralPack>, String> {
    verified_file(path, TSV_SIZE, TSV_HASH, cancel)?
        .map(|bytes| decode(bytes, cancel))
        .transpose()
}

fn local_at(
    data: Option<&Path>,
    binary_dir: Option<&Path>,
    cancel: &AtomicBool,
) -> Result<Option<GeneralPack>, String> {
    if let Some(data) = data
        && let Ok(Some(pack)) = cached_at(&data.join(CACHE_NAME), cancel)
    {
        return Ok(Some(pack));
    }
    check_cancel(cancel)?;
    let Some(binary_dir) = binary_dir else {
        return Ok(None);
    };
    let path = crate::update::install_root(binary_dir).join(BUNDLED_PATH);
    let Ok(Some(archive)) = verified_file(&path, GZIP_SIZE, GZIP_HASH, cancel) else {
        // A missing, unreadable or damaged local pack can be repaired online.
        check_cancel(cancel)?;
        return Ok(None);
    };
    // Keep the portable pack usable with a read-only drive or profile.
    decode(unpack(archive.as_slice(), cancel)?, cancel).map(Some)
}

fn download(
    dir: &Path,
    address: &str,
    size: usize,
    hash: &str,
    cancel: &AtomicBool,
    progress: &mut impl FnMut(usize, usize),
) -> Result<NamedTempFile, String> {
    check_cancel(cancel)?;
    progress(0, size);
    let url = Url::parse(address).map_err(|e| e.to_string())?;
    let mut file = NamedTempFile::new_in(dir).map_err(|e| e.to_string())?;
    let mut received = 0;
    let mut digest = Sha256::new();
    Client::new(&url)?.get_chunks(&url, size, |chunk| {
        check_cancel(cancel)?;
        file.write_all(chunk).map_err(|e| e.to_string())?;
        received += chunk.len();
        digest.update(chunk);
        progress(received, size);
        Ok(())
    })?;
    if received != size || format!("{:x}", digest.finalize()) != hash {
        return Err(tr("下载的词库大小或 SHA-256 校验失败").into());
    }
    file.rewind().map_err(|e| e.to_string())?;
    Ok(file)
}

fn compact_download(
    dir: &Path,
    cancel: &AtomicBool,
    progress: &mut impl FnMut(usize, usize),
) -> Result<Vec<u8>, String> {
    let file = download(dir, PROJECT_URL, GZIP_SIZE, GZIP_HASH, cancel, progress)?;
    unpack(file, cancel)
}

fn unpack(archive: impl Read, cancel: &AtomicBool) -> Result<Vec<u8>, String> {
    read_verified(GzDecoder::new(archive), TSV_SIZE, TSV_HASH, cancel)?
        .ok_or_else(|| tr("解压后词库校验失败").into())
}

fn convert_upstream(reader: impl io::BufRead, cancel: &AtomicBool) -> Result<Vec<u8>, String> {
    let bytes = csv::convert(reader, cancel)?;
    if bytes.len() != TSV_SIZE || format!("{:x}", Sha256::digest(&bytes)) != TSV_HASH {
        return Err(tr("上游词库转换结果校验失败").into());
    }
    Ok(bytes)
}

fn install_at(dir: &Path, bytes: Vec<u8>, cancel: &AtomicBool) -> Result<GeneralPack, String> {
    let pack = decode(bytes, cancel)?;
    let mut staged = NamedTempFile::new_in(dir).map_err(|e| e.to_string())?;
    for chunk in pack.words.text.as_bytes().chunks(256 * 1024) {
        check_cancel(cancel)?;
        staged.write_all(chunk).map_err(|e| e.to_string())?;
    }
    staged.as_file().sync_all().map_err(|e| e.to_string())?;
    check_cancel(cancel)?;
    staged.persist(dir.join(CACHE_NAME)).map_err(|e| {
        crate::tr_format!("无法安装词库：{e}", "Could not install the dictionary: {e}")
    })?;
    Ok(pack)
}

impl Dictionary {
    pub fn load_local_general(cancel: &AtomicBool) -> Result<Option<GeneralPack>, String> {
        let data = data_dir().ok();
        let exe = std::env::current_exe().ok();
        local_at(
            data.as_deref(),
            exe.as_deref().and_then(Path::parent),
            cancel,
        )
    }

    pub fn download_general(
        cancel: &AtomicBool,
        mut progress: impl FnMut(usize, usize),
    ) -> Result<GeneralPack, String> {
        check_cancel(cancel)?;
        let dir = data_dir()?;
        fs::create_dir_all(&dir).map_err(|e| {
            crate::tr_format!(
                "无法创建词库目录：{e}",
                "Could not create the dictionary folder: {e}"
            )
        })?;
        let bytes = match compact_download(&dir, cancel, &mut progress) {
            Ok(bytes) => bytes,
            Err(project_error) => {
                check_cancel(cancel)?;
                let file = download(
                    &dir,
                    UPSTREAM_URL,
                    CSV_SIZE,
                    CSV_HASH,
                    cancel,
                    &mut progress,
                )
                .map_err(|e| {
                    crate::tr_format!(
                        "项目词包：{project_error}。ECDICT 数据源：{e}",
                        "Project dictionary: {project_error}. ECDICT source: {e}"
                    )
                })?;
                convert_upstream(BufReader::new(file), cancel)?
            }
        };
        install_at(&dir, bytes, cancel)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    const FIXTURE_PACK: &str = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/dictionary/ecdict-en-zh-v1.tsv.gz"
    );

    #[test]
    fn versioned_portable_reader_uses_bundled_pack_without_a_writable_profile() {
        let portable = tempfile::tempdir().unwrap();
        let root = portable.path();
        fs::write(root.join("FolioFerry.portable"), []).unwrap();
        let binary_dir = root.join("FolioFerryVersions").join("a".repeat(64));
        fs::create_dir_all(&binary_dir).unwrap();
        let archive = root.join(BUNDLED_PATH);
        fs::create_dir_all(archive.parent().unwrap()).unwrap();
        fs::copy(FIXTURE_PACK, &archive).unwrap();

        let profile = root.join("unavailable-profile");
        fs::write(&profile, b"not a directory").unwrap();
        let pack = local_at(Some(&profile), Some(&binary_dir), &AtomicBool::new(false))
            .unwrap()
            .unwrap();
        assert_eq!(pack.len(), PACK_WORDS);
        assert!(pack.lookup("microcontroller").is_some());
        assert_eq!(fs::read(profile).unwrap(), b"not a directory");
        assert!(!binary_dir.join(CACHE_NAME).exists());
    }

    #[test]
    fn corrupt_or_missing_portable_archive_allows_download_but_cancel_stops_loading() {
        let portable = tempfile::tempdir().unwrap();
        let dir = Some(portable.path());
        let cancel = AtomicBool::new(false);
        assert!(local_at(None, dir, &cancel).unwrap().is_none());

        let archive = portable.path().join(BUNDLED_PATH);
        fs::create_dir_all(archive.parent().unwrap()).unwrap();
        fs::copy(FIXTURE_PACK, &archive).unwrap();
        let pack = local_at(None, dir, &cancel).unwrap().unwrap();
        assert!(pack.lookup("photolithography").is_some());
        drop(pack);
        // Preserve the declared size and damage the payload, exercising its digest check.
        File::options()
            .write(true)
            .open(archive)
            .unwrap()
            .write_all(b"bad")
            .unwrap();
        assert!(local_at(None, dir, &cancel).unwrap().is_none());
        cancel.store(true, Ordering::Release);
        assert!(local_at(None, dir, &cancel).is_err());
    }

    #[test]
    fn http_download_reports_received_bytes_and_rejects_the_wrong_digest() {
        use std::{io::BufRead, net::TcpListener, thread, time::Duration};
        let socket = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/dictionary", socket.local_addr().unwrap());
        let bytes = vec![0x5a; 70_000];
        let size = bytes.len();
        let hash = format!("{:x}", Sha256::digest(&bytes));
        let server = thread::spawn(move || {
            for _ in 0..2 {
                let (mut stream, _) = socket.accept().unwrap();
                stream
                    .set_read_timeout(Some(Duration::from_secs(3)))
                    .unwrap();
                for line in BufReader::new(&stream).lines() {
                    if line.unwrap().is_empty() {
                        break;
                    }
                }
                write!(
                    stream,
                    "HTTP/1.1 200 OK\r\nContent-Length: {size}\r\nConnection: close\r\n\r\n"
                )
                .unwrap();
                stream.write_all(&bytes).unwrap();
            }
        });
        let dir = tempfile::tempdir().unwrap();
        let cancel = AtomicBool::new(false);
        let mut updates = Vec::new();
        let file = download(
            dir.path(),
            &url,
            size,
            &hash,
            &cancel,
            &mut |received, total| {
                updates.push((received, total));
            },
        )
        .unwrap();
        assert_eq!(updates.first(), Some(&(0, size)));
        assert_eq!(updates.last(), Some(&(size, size)));
        assert!(updates.len() >= 4); // WinHTTP reads at most 32 KiB per chunk.
        assert!(
            updates
                .windows(2)
                .all(|w| w[0].0 < w[1].0 && w[1].1 == size)
        );
        drop(file);
        assert!(download(dir.path(), &url, size, "invalid", &cancel, &mut |_, _| {}).is_err());
        server.join().unwrap();
        assert_eq!(dir.path().read_dir().unwrap().count(), 0);
    }

    #[test]
    fn upstream_conversion_preserves_quotes_and_prefers_first_translation() {
        let csv = concat!(
            "word,phonetic,definition,translation,pos\n",
            "river,,en,河流,\n",
            "River,,en,河,\n",
            "\"can't\",kan,,\"不能,也\\n不能\"\"做\"\"\",\n",
            "bad word,,,短语,\n",
            "alpha,,en,\"字母\n甲\",\n"
        );
        let bytes = csv::convert(Cursor::new(csv), &AtomicBool::new(false)).unwrap();
        assert_eq!(
            String::from_utf8(bytes).unwrap(),
            "alpha\t字母 甲\t\ncan't\t不能,也；不能\"做\"\tkan\nriver\t河流\t\n"
        );
    }

    #[test]
    fn damaged_or_canceled_download_is_rejected() {
        let payload = b"hello";
        let hash = format!("{:x}", Sha256::digest(payload));
        let cancel = AtomicBool::new(false);
        assert!(
            read_verified(&payload[..], 5, &hash, &cancel)
                .unwrap()
                .is_some()
        );
        assert!(
            read_verified(&payload[..4], 5, &hash, &cancel)
                .unwrap()
                .is_none()
        );
        assert!(
            read_verified(&payload[..], 3, &hash, &cancel)
                .unwrap()
                .is_none()
        );
        assert!(
            read_verified(&b"HELLO"[..], 5, &hash, &cancel)
                .unwrap()
                .is_none()
        );
        cancel.store(true, Ordering::Release);
        assert!(read_verified(&payload[..], 5, &hash, &cancel).is_err());
    }

    #[test]
    fn cached_dictionary_works_offline_after_atomic_install() {
        let dir = tempfile::tempdir().unwrap();
        let cancel = AtomicBool::new(false);
        let path = dir.path().join(CACHE_NAME);
        assert!(cached_at(&path, &cancel).unwrap().is_none());
        fs::write(&path, "incomplete file").unwrap();
        assert!(cached_at(&path, &cancel).unwrap().is_none());
        let pack_file = File::open(FIXTURE_PACK).unwrap();
        let bytes = read_verified(GzDecoder::new(pack_file), TSV_SIZE, TSV_HASH, &cancel)
            .unwrap()
            .unwrap();
        if let Some(source) = std::env::var_os("FOLIOFERRY_TEST_DICTIONARY_SOURCE") {
            let upstream = BufReader::new(File::open(source).unwrap());
            assert_eq!(convert_upstream(upstream, &cancel).unwrap(), bytes);
        }
        let installed = install_at(dir.path(), bytes, &cancel).unwrap();
        assert_eq!(installed.len(), PACK_WORDS);
        drop(installed);
        let cached = local_at(Some(dir.path()), None, &cancel).unwrap().unwrap();
        assert!(
            cached
                .lookup("giraffe")
                .unwrap()
                .definition
                .contains("长颈鹿")
        );
        assert!(cached.lookup("microcontroller").is_some());
    }
}
