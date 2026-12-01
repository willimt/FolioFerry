use super::*;
use crate::i18n::tr;
use crate::pdf::doc_tools::{
    Job, Outcome,
    ocr::{self, Export, Recognizer},
};
use std::sync::atomic::{AtomicU64, Ordering};

pub(crate) enum Tool {
    Document(Job),
    Recognize(usize),
    Searchable(PathBuf),
}
impl From<Job> for Tool {
    fn from(job: Job) -> Self {
        Self::Document(job)
    }
}

pub(super) type Exports = HashMap<u64, Export>;
pub(super) type Step = Box<dyn FnOnce(&Documents, &mut Exports) + Send>;

// The coordinator owns only message channels, pixels and recognized words.
// Every PDFium call is a separate FIFO task on the existing PDF worker.
struct Client {
    tx: mpsc::Sender<(u64, Command)>,
    tab: u64,
    id: u64,
    key: u64,
}

impl Client {
    fn post(
        &self,
        step: impl FnOnce(&Documents, &mut Exports) + Send + 'static,
    ) -> Result<(), String> {
        self.tx
            .send((self.tab, Command::OcrStep(Box::new(step))))
            .map_err(|_| tr("PDF 工作线程已停止").to_owned())
    }

    fn call<T: Send + 'static>(
        &self,
        f: impl FnOnce(&PdfDocument, &Documents, &mut Exports) -> Result<T, String> + Send + 'static,
    ) -> Result<T, String> {
        let (tx, rx) = mpsc::channel();
        let (tab, id) = (self.tab, self.id);
        self.post(move |docs, exports| {
            let result = current(docs, tab, id).and_then(|doc| f(doc, docs, exports));
            let _ = tx.send(result);
        })?;
        rx.recv().map_err(|_| tr("PDF 工作线程已停止").to_owned())?
    }

    fn export_step<T: Send + 'static>(
        &self,
        f: impl FnOnce(&mut Export) -> Result<T, String> + Send + 'static,
    ) -> Result<T, String> {
        let key = self.key;
        self.call(move |_, _, exports| f(exports.get_mut(&key).ok_or(tr("OCR 任务已关闭"))?))
    }

    fn prepare(
        &self,
        snapshot: Option<PathBuf>,
        output: PathBuf,
        limit: u32,
        recognize: impl Fn(RenderedPage) -> Result<ocr::Recognized, String>,
        reply: &Reply<Outcome>,
    ) -> Result<(), String> {
        let key = self.key;
        let count = self.call(move |doc, docs, exports| {
            let export = Export::begin(
                doc,
                snapshot.as_deref().ok_or(tr("缺少独立工作副本"))?,
                &output,
                docs.values().map(|(_, d)| d),
            )?;
            let count = export.pages();
            exports.insert(key, export);
            Ok(count)
        })?;
        for page in 0..count {
            if reply.is_canceled() {
                return Err(tr("已取消 OCR").into());
            }
            if let Some(bitmap) = self.export_step(move |s| s.bitmap(page, limit))? {
                if reply.is_canceled() {
                    return Err(tr("已取消 OCR").into());
                }
                let result = recognize(bitmap)?;
                if reply.is_canceled() {
                    return Err(tr("已取消 OCR").into());
                }
                self.export_step(move |s| s.apply(page, result))?;
            }
        }
        Ok(())
    }

    fn finish(&self, reply: Reply<Outcome>) {
        let (key, tab, id) = (self.key, self.tab, self.id);
        let _ = self.post(move |docs, exports| {
            if reply.is_canceled() {
                return;
            }
            let result = current(docs, tab, id).and_then(|_| {
                exports
                    .remove(&key)
                    .ok_or(tr("OCR 任务已关闭"))?
                    .finish(docs.values().map(|(_, d)| d), || reply.is_canceled())
            });
            let _ = reply.send(result);
        });
    }
}
impl Drop for Client {
    fn drop(&mut self) {
        let key = self.key;
        let _ = self.post(move |_, exports| {
            exports.remove(&key);
        });
    }
}

fn current(docs: &Documents, tab: u64, id: u64) -> Result<&PdfDocument, String> {
    docs.get(&tab)
        .filter(|(opened, _)| *opened == id)
        .map(|(_, doc)| doc)
        .ok_or_else(|| tr("文档已切换").into())
}

pub(super) fn start(
    worker: &PdfWorker,
    id: u64,
    snapshot: Option<PathBuf>,
    tool: Tool,
) -> Receiver<Result<Outcome, String>> {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let client = Client {
        tx: worker.tx.clone(),
        tab: worker.tab,
        id,
        key: NEXT.fetch_add(1, Ordering::Relaxed),
    };
    let (reply, rx) = oneshot::channel();
    let _ = thread::Builder::new()
        .name("PaperRipple OCR".into())
        .spawn(move || {
            if reply.is_canceled() {
                return;
            }
            let result = Recognizer::new().and_then(|engine| {
                let limit = engine.limit;
                match tool {
                    Tool::Recognize(page) => {
                        let bitmap = client.call(move |doc, _, _| {
                            ocr::page_bitmap(doc, snapshot.as_deref(), page, limit)
                        })?;
                        if reply.is_canceled() {
                            return Err(tr("已取消 OCR").into());
                        }
                        engine
                            .recognize(bitmap)
                            .map(|r| Some(Outcome::Text(r.text)))
                    }
                    Tool::Searchable(path) => client
                        .prepare(
                            snapshot,
                            path,
                            limit,
                            |bitmap| engine.recognize(bitmap),
                            &reply,
                        )
                        .map(|_| None),
                    Tool::Document(_) => unreachable!(),
                }
            });
            match result {
                Ok(None) => client.finish(reply),
                Ok(Some(outcome)) => {
                    let _ = reply.send(Ok(outcome));
                }
                Err(error) => {
                    let _ = reply.send(Err(error));
                }
            }
        });
    rx
}

#[cfg(test)]
pub(super) fn check_interleaving(
    owner: &PdfWorker,
    other: &PdfWorker,
    scanned: PathBuf,
    destination: PathBuf,
) {
    use std::time::Duration;
    let client = Client {
        tx: owner.tx.clone(),
        tab: owner.tab,
        id: 1,
        key: u64::MAX,
    };
    let (reply, cancel) = oneshot::channel();
    let (ready, entered_ocr) = mpsc::channel();
    let (release, resume_ocr) = mpsc::channel();
    let path = destination.clone();
    let job = thread::spawn(move || {
        client.prepare(
            Some(scanned),
            path,
            600,
            |_| {
                ready.send(()).unwrap();
                resume_ocr.recv_timeout(Duration::from_secs(15)).unwrap();
                Ok(ocr::Recognized::default())
            },
            &reply,
        )
    });
    entered_ocr
        .recv_timeout(Duration::from_secs(10))
        .expect("expected an OCR bitmap");
    // A real PDF render and search must both answer while recognition is waiting.
    let render = super::tests::receive(other.render(
        1,
        0,
        Viewport {
            zoom: Zoom::Percent(100),
            available_width: 640.,
            scale: 1.,
        },
        true,
    ))
    .unwrap();
    assert!(render.bitmap.width > 0);
    let hits = super::tests::receive(other.search_page(1, 0, "currents".into(), 4)).unwrap();
    assert_eq!(hits.hits.len(), 1);
    drop(cancel);
    release.send(()).unwrap();
    assert!(job.join().unwrap().unwrap_err().contains("取消"));
    assert!(!destination.exists());
}
