//! Telling the window how far a download has come.

use super::*;
use std::{
    sync::atomic::{AtomicUsize, Ordering},
    time::{Duration, Instant},
};

/// Set in the app. The command-line tool has no window, so there nothing is reported.
static APP: OnceLock<tauri::AppHandle> = OnceLock::new();

const INTERVAL: Duration = Duration::from_millis(100);

#[derive(Clone, Serialize)]
struct ProgressEvent {
    /// "download" counts bytes, "extract" counts files, and "inspect" counts skills.
    phase: &'static str,
    done: u64,
    /// GitHub often does not say how large an archive is.
    total: Option<u64>,
}

pub(crate) fn report_progress_to(app: tauri::AppHandle) {
    let _ = APP.set(app);
}

pub(crate) struct Progress {
    phase: &'static str,
    total: Option<u64>,
    sent: Option<Instant>,
}

impl Progress {
    pub(crate) fn new(phase: &'static str, total: Option<u64>) -> Self {
        let mut progress = Self {
            phase,
            total,
            sent: None,
        };
        progress.report(0);
        progress
    }

    /// Sends at most ten events a second, except for the last one.
    pub(crate) fn report(&mut self, done: u64) {
        let finished = self.total == Some(done);
        if !finished && self.sent.is_some_and(|sent| sent.elapsed() < INTERVAL) {
            return;
        }
        self.sent = Some(Instant::now());
        if let Some(app) = APP.get() {
            let event = ProgressEvent {
                phase: self.phase,
                done,
                total: self.total,
            };
            let _ = app.emit("uasm://download-progress", event);
        }
    }
}

/// Runs `work` on every item with several threads and returns the results in order. Virus
/// scanners make each small file slow to open, so one thread mostly waits.
pub(crate) fn in_parallel<Item: Sync, Output: Send>(
    phase: &'static str,
    items: &[Item],
    work: impl Fn(&Item) -> Result<Output, String> + Sync,
) -> Result<Vec<Output>, String> {
    let threads = std::thread::available_parallelism()
        .map_or(1, |count| count.get().min(8))
        .min(items.len());
    let next = AtomicUsize::new(0);
    let progress = Mutex::new((0, Progress::new(phase, Some(items.len() as u64))));
    let run = || {
        let mut results = Vec::new();
        loop {
            let index = next.fetch_add(1, Ordering::Relaxed);
            let Some(item) = items.get(index) else {
                return Ok(results);
            };
            let result = work(item).inspect_err(|_| {
                // The other threads have nothing left to do either.
                next.store(items.len(), Ordering::Relaxed);
            })?;
            results.push((index, result));
            let mut progress = progress.lock().unwrap_or_else(|error| error.into_inner());
            progress.0 += 1;
            let done = progress.0;
            progress.1.report(done);
        }
    };
    let mut results = std::thread::scope(|scope| {
        let workers = (0..threads).map(|_| scope.spawn(run)).collect::<Vec<_>>();
        workers
            .into_iter()
            .map(|worker| {
                worker
                    .join()
                    .unwrap_or_else(|_| Err("A worker thread stopped unexpectedly".into()))
            })
            .collect::<Result<Vec<_>, String>>()
    })?
    .into_iter()
    .flatten()
    .collect::<Vec<_>>();
    results.sort_by_key(|(index, _)| *index);
    Ok(results.into_iter().map(|(_, result)| result).collect())
}
