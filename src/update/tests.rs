use super::*;
use std::{
    io::{BufRead, BufReader},
    net::TcpListener,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::Duration,
};

struct Feed {
    url: String,
    replies: Arc<Mutex<HashMap<String, Vec<u8>>>>,
    stop: Arc<AtomicBool>,
    worker: Option<thread::JoinHandle<()>>,
}
impl Feed {
    fn local() -> Self {
        let socket = TcpListener::bind("127.0.0.1:0").unwrap();
        socket.set_nonblocking(true).unwrap();
        let url = format!("http://{}/manifest.json", socket.local_addr().unwrap());
        let replies = Arc::new(Mutex::new(HashMap::<String, Vec<u8>>::new()));
        let stop = Arc::new(AtomicBool::new(false));
        let (table, done) = (replies.clone(), stop.clone());
        let worker = thread::spawn(move || {
            while !done.load(Ordering::Relaxed) {
                let Ok((mut stream, _)) = socket.accept() else {
                    thread::sleep(Duration::from_millis(2));
                    continue;
                };
                stream.set_nonblocking(false).unwrap();
                stream
                    .set_read_timeout(Some(Duration::from_secs(2)))
                    .unwrap();
                let mut line = String::new();
                let mut reader = BufReader::new(&stream);
                if reader.read_line(&mut line).is_err() {
                    continue;
                }
                let body = line
                    .split_whitespace()
                    .nth(1)
                    .and_then(|p| table.lock().unwrap().get(p).cloned());
                while !line.trim().is_empty() {
                    line.clear();
                    if reader.read_line(&mut line).unwrap_or(0) == 0 {
                        break;
                    }
                }
                let (code, data) = match body {
                    Some(data) => (200, data),
                    None => (404, vec![]),
                };
                let _ = write!(
                    stream,
                    "HTTP/1.1 {code} Response\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    data.len()
                );
                let _ = stream.write_all(&data);
            }
        });
        Self {
            url,
            replies,
            stop,
            worker: Some(worker),
        }
    }
    fn publish(
        &self,
        layout: &ReleaseLayout,
        version: &str,
        files: &[(String, Vec<u8>)],
        format: u32,
    ) {
        let mut table = self.replies.lock().unwrap();
        table.clear();
        let files = files
            .iter()
            .map(|(path, bytes)| {
                let blocks = bytes
                    .chunks(BLOCK)
                    .map(|b| {
                        let digest = hash(b);
                        if format == 2 {
                            let mut encoder = flate2::write::GzEncoder::new(
                                Vec::new(),
                                flate2::Compression::fast(),
                            );
                            encoder.write_all(b).unwrap();
                            table.insert(format!("/blocks/{digest}.gz"), encoder.finish().unwrap());
                        } else {
                            table.insert(format!("/blocks/{digest}"), b.to_vec());
                        }
                        digest
                    })
                    .collect();
                ReleaseFile {
                    path: path.clone(),
                    size: bytes.len() as u64,
                    sha256: hash(bytes),
                    blocks,
                }
            })
            .collect();
        let m = Manifest {
            format,
            product: layout.product.into(),
            target: "windows-x64".into(),
            version: version.into(),
            block_size: BLOCK,
            files,
        };
        table.insert("/manifest.json".into(), serde_json::to_vec(&m).unwrap());
    }
}
impl Drop for Feed {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        self.worker.take().unwrap().join().unwrap();
    }
}

#[test]
fn reinstall_repairs_cached_metadata_and_payloads() {
    let root = tempfile::tempdir().unwrap();
    let root = root.path();
    fs::write(root.join("FolioFerry.portable"), []).unwrap();
    let feed = Feed::local();
    let files = vec![
        ("FolioFerry.exe".into(), vec![12; BLOCK + 3]),
        ("pdfium.dll".into(), vec![33; 150]),
        ("vcruntime140.dll".into(), vec![41; 80]),
        ("FolioFerry.portable".into(), vec![]),
    ];
    feed.publish(&CURRENT, "1.1.0", &files, 1);
    let release = || check(&feed.url, "1.0.0").unwrap().unwrap();
    install(release(), root).unwrap();
    let (dir, _) = active_version(root).unwrap();
    let manifest = dir.join("release.json");
    fs::write(&manifest, b"{").unwrap();
    assert!(active_version(root).is_err());
    assert_eq!(install(release(), root).unwrap().1, 0);
    let (_, m) = active_version(root).unwrap();
    verify(&dir, &m).unwrap();

    let dll = dir.join("pdfium.dll");
    fs::remove_file(&dll).unwrap();
    let key = format!("/blocks/{}", hash(&files[1].1));
    feed.replies.lock().unwrap().remove(&key);
    assert!(install(release(), root).is_err());
    assert_eq!(fs::read(dir.join("FolioFerry.exe")).unwrap(), files[0].1);
    assert!(!dll.exists());
    feed.publish(&CURRENT, "1.1.0", &files, 1);
    assert_eq!(install(release(), root).unwrap().1, files[1].1.len() as u64);
    let (restored, m) = active_version(root).unwrap();
    assert_eq!(restored, dir);
    verify(&restored, &m).unwrap();
}

#[test]
fn http_update_reuses_blocks_and_bad_download_keeps_the_working_release() {
    let root = tempfile::tempdir().unwrap();
    let feed = Feed::local();
    let mut files = vec![
        ("FolioFerry.exe".into(), vec![42; BLOCK + 128]),
        ("pdfium.dll".into(), vec![55; BLOCK]),
        ("vcruntime140.dll".into(), vec![13; 500]),
        ("FolioFerry.portable".into(), vec![]),
    ];
    for (path, b) in &files {
        fs::write(root.path().join(path), b).unwrap();
    }
    files[0].1[BLOCK] = 43;
    feed.publish(&CURRENT, "1.1.0", &files, 1);
    assert!(check(&feed.url, "1.1.0").unwrap().is_none());
    let release = check(&feed.url, "1.0.0").unwrap().unwrap();
    let stale = check(&feed.url, "1.0.0").unwrap().unwrap();
    let (_, downloaded) = install(release, root.path()).unwrap();
    assert_eq!(downloaded, 128);
    let (dir, m) = active_version(root.path()).unwrap();
    verify(&dir, &m).unwrap();
    assert_eq!(install_root(&dir), root.path());
    assert_eq!(fs::read(dir.join("FolioFerry.exe")).unwrap(), files[0].1);
    files[1].1[0] = 56;
    feed.publish(&CURRENT, "1.2.0", &files, 2);
    feed.replies
        .lock()
        .unwrap()
        .insert(format!("/blocks/{}.gz", hash(&files[1].1)), vec![0; BLOCK]);
    assert!(install(check(&feed.url, "1.1.0").unwrap().unwrap(), &dir).is_err());
    let (still_active, m) = active_version(root.path()).unwrap();
    assert_eq!(dir, still_active);
    verify(&dir, &m).unwrap();
    feed.publish(&CURRENT, "1.2.0", &files, 2);
    let (_, delta) = install(check(&feed.url, "1.1.0").unwrap().unwrap(), &dir).unwrap();
    assert!(delta > 0 && delta < BLOCK as u64 / 10);
    let (upgraded, m) = active_version(root.path()).unwrap();
    verify(&upgraded, &m).unwrap();
    assert_eq!(install(stale, root.path()).unwrap(), ("1.2.0".into(), 0));
    assert_eq!(active_version(root.path()).unwrap().0, upgraded);
    assert_eq!(
        fs::read(root.path().join("FolioFerry.exe")).unwrap()[BLOCK],
        42
    );
    for bad in [
        "../FolioFerry.exe",
        "licenses/../evil.dll",
        "licenses/CON.txt",
        "licenses/file:other",
        "FolioFerryData/preferences.json",
    ] {
        assert!(!allowed_path(bad, &CURRENT));
    }
    assert!(feed_url("http://example.com/update.json").is_err());
}

#[test]
fn an_old_launcher_keeps_receiving_compatible_updates_until_reinstalled() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let feed = Feed::local();
    let legacy_files = [
        (LEGACY.executable.into(), vec![17; 128]),
        (LEGACY.marker.into(), vec![]),
        ("pdfium.dll".into(), vec![12; 128]),
        ("vcruntime140.dll".into(), vec![4; 12]),
    ];
    fs::write(root.join(LEGACY.marker), []).unwrap();
    feed.publish(&LEGACY, "1.4.0", &legacy_files, 2);
    let release = || check(&feed.url, "1.3.3").unwrap().unwrap();
    install(release(), root).unwrap();
    let (active, manifest) = active_version(root).unwrap();
    assert!(active.starts_with(root.join(LEGACY.store)));
    assert_eq!(manifest.product, LEGACY.product);
    assert_eq!(install_root(&active), root);
    assert_eq!(launcher_at(root).unwrap(), root.join(LEGACY.executable));
    verify(&active, &manifest).unwrap();

    fs::write(root.join(CURRENT.marker), []).unwrap();
    assert_eq!(launcher_at(root).unwrap(), root.join(CURRENT.executable));
    assert!(install(release(), root).is_err());
    assert!(!root.join(CURRENT.store).exists());
}
