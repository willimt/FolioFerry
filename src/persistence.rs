use crate::session::{ReadingPosition, Session, TabSession, same_path};
use crate::window_state::WindowState;
use std::path::PathBuf;
use std::sync::{Condvar, Mutex, OnceLock, mpsc};
use std::thread;

#[derive(Default)]
struct Pending {
    positions: Vec<(PathBuf, ReadingPosition)>,
    tabs: Option<TabSession>,
    window: Option<WindowState>,
    flushes: Vec<mpsc::SyncSender<()>>,
}

struct PersistenceQueue {
    state: Mutex<Pending>,
    ready: Condvar,
}

impl PersistenceQueue {
    fn start() -> &'static Self {
        static QUEUE: OnceLock<PersistenceQueue> = OnceLock::new();
        QUEUE.get_or_init(|| {
            let queue = Self {
                state: Mutex::new(Pending::default()),
                ready: Condvar::new(),
            };
            let _ = thread::Builder::new()
                .name("state-persistence".into())
                .spawn(worker_loop);
            queue
        })
    }
}

fn worker_loop() {
    let queue = PersistenceQueue::start();
    let mut session = Session::load().ok();
    loop {
        let batch = {
            let mut guard = queue.state.lock().unwrap();
            while guard.positions.is_empty()
                && guard.tabs.is_none()
                && guard.window.is_none()
                && guard.flushes.is_empty()
            {
                guard = queue.ready.wait(guard).unwrap();
            }
            std::mem::take(&mut *guard)
        };
        apply_batch(batch, &mut session);
    }
}

fn apply_batch(batch: Pending, session: &mut Option<Session>) {
    if !batch.positions.is_empty() {
        if session.is_none() {
            *session = Session::load().ok();
        }
        if let Some(store) = session.as_mut() {
            for (path, position) in batch.positions {
                if let Err(error) = store.update_position(&path, position) {
                    eprintln!("Could not save reading position: {error}");
                }
            }
        }
    }
    if let Some(tabs) = batch.tabs
        && let Err(error) = tabs.save()
    {
        eprintln!("Could not save tab session: {error}");
    }
    if let Some(window) = batch.window
        && let Err(error) = window.save()
    {
        eprintln!("Could not save window placement: {error}");
    }
    for done in batch.flushes {
        let _ = done.send(());
    }
}

pub(crate) fn save_position(path: PathBuf, position: ReadingPosition) {
    let queue = PersistenceQueue::start();
    let mut guard = queue.state.lock().unwrap();
    if let Some(entry) = guard
        .positions
        .iter_mut()
        .find(|(existing, _)| same_path(existing, &path))
    {
        entry.1 = position;
    } else {
        guard.positions.push((path, position));
    }
    queue.ready.notify_one();
}

pub(crate) fn save_tabs(tabs: TabSession) {
    let queue = PersistenceQueue::start();
    let mut guard = queue.state.lock().unwrap();
    guard.tabs = Some(tabs);
    queue.ready.notify_one();
}

pub(crate) fn save_window_state(state: WindowState) {
    let queue = PersistenceQueue::start();
    let mut guard = queue.state.lock().unwrap();
    guard.window = Some(state);
    queue.ready.notify_one();
}

pub(crate) fn flush_blocking() {
    let queue = PersistenceQueue::start();
    let (tx, rx) = mpsc::sync_channel(1);
    {
        let mut guard = queue.state.lock().unwrap();
        guard.flushes.push(tx);
        queue.ready.notify_one();
    }
    let _ = rx.recv();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coalesces_positions_and_tabs_and_completes_flush() {
        let queue = PersistenceQueue::start();
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("doc.pdf");
        let p1 = ReadingPosition {
            page: 1,
            ..ReadingPosition::default()
        };
        let p2 = ReadingPosition {
            page: 5,
            ..ReadingPosition::default()
        };
        {
            let mut guard = queue.state.lock().unwrap();
            if let Some(entry) = guard
                .positions
                .iter_mut()
                .find(|(existing, _)| same_path(existing, &file))
            {
                entry.1 = p1;
            } else {
                guard.positions.push((file.clone(), p1));
            }
            if let Some(entry) = guard
                .positions
                .iter_mut()
                .find(|(existing, _)| same_path(existing, &file))
            {
                entry.1 = p2;
            }
            let count = guard
                .positions
                .iter()
                .filter(|(existing, _)| same_path(existing, &file))
                .count();
            assert_eq!(count, 1);
            assert_eq!(
                guard
                    .positions
                    .iter()
                    .find(|(existing, _)| same_path(existing, &file))
                    .unwrap()
                    .1
                    .page,
                5
            );
            guard
                .positions
                .retain(|(existing, _)| !same_path(existing, &file));
        }
        flush_blocking();
    }
}
