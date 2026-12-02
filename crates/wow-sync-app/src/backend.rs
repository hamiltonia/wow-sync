//! The app's side of the engine: one `Service`, commands on worker threads, and a mailbox for
//! their results. The window thread never blocks on the engine: `status()` is a cheap read and
//! every command runs on its own thread.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};
use wow_sync_snap::{
    ComputerInfo, FolderCheck, GroupListing, HistoryEntry, Kind, ProgressEvent, Service,
    ServiceOptions, Setup, SnapError, StatusSnapshot, StopReport, VariantPreview,
};

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// What a finished command hands back besides its words.
#[derive(Debug, Clone)]
pub enum Payload {
    Note(String),
    History {
        variant: String,
        addons: Vec<HistoryEntry>,
        settings: Vec<HistoryEntry>,
    },
    Discovery {
        installs: Vec<(PathBuf, String)>,
        dropbox: Vec<PathBuf>,
    },
    Preview {
        root: PathBuf,
        preview: VariantPreview,
    },
    Groups {
        dropbox: PathBuf,
        groups: Vec<GroupListing>,
    },
    WowCheck {
        variant: String,
        path: PathBuf,
        check: FolderCheck,
    },
    DropboxCheck {
        path: PathBuf,
        check: FolderCheck,
    },
    Enrolled(ComputerInfo),
}

#[derive(Debug, Clone)]
pub struct Outcome {
    pub label: String,
    pub result: Result<Payload, String>,
}

struct ProgressCell {
    latest: Option<(ProgressEvent, Instant)>,
}

pub struct Backend {
    service: Arc<Service>,
    state_dir: PathBuf,
    progress: Arc<Mutex<ProgressCell>>,
    progress_ver: Arc<AtomicU64>,
    inbox: Arc<Mutex<Vec<Outcome>>>,
    pending: Arc<AtomicUsize>,
}

impl Backend {
    pub fn start(
        state_dir: &Path,
        dev: bool,
        log: impl Fn(&str) + Send + Sync + 'static,
    ) -> Result<Backend, SnapError> {
        let progress = Arc::new(Mutex::new(ProgressCell { latest: None }));
        let progress_ver = Arc::new(AtomicU64::new(0));
        let (p2, v2) = (progress.clone(), progress_ver.clone());
        let mut opts = ServiceOptions::new(
            state_dir.to_path_buf(),
            Arc::new(move |s| log(s)),
            Arc::new(move |e| {
                lock(&p2).latest = Some((e.clone(), Instant::now()));
                v2.fetch_add(1, Ordering::Relaxed);
            }),
        );
        opts.dev_timing = dev;
        Ok(Backend {
            service: Arc::new(Service::start(opts)?),
            state_dir: state_dir.to_path_buf(),
            progress,
            progress_ver,
            inbox: Arc::new(Mutex::new(Vec::new())),
            pending: Arc::new(AtomicUsize::new(0)),
        })
    }

    pub fn status(&self) -> StatusSnapshot {
        self.service.status()
    }

    /// The newest progress report, if it is recent enough to describe work still going.
    pub fn progress(&self) -> Option<ProgressEvent> {
        lock(&self.progress)
            .latest
            .as_ref()
            .filter(|(_, at)| at.elapsed() < Duration::from_secs(30))
            .map(|(e, _)| e.clone())
    }

    pub fn progress_version(&self) -> u64 {
        self.progress_ver.load(Ordering::Relaxed)
    }

    /// Commands on their way; the window disables the buttons that would overlap them.
    pub fn pending(&self) -> usize {
        self.pending.load(Ordering::SeqCst)
    }

    pub fn state_dir(&self) -> &Path {
        &self.state_dir
    }

    pub fn setup(&self) -> Result<Setup, SnapError> {
        Setup::open(&self.state_dir)
    }

    pub fn take_outcomes(&self) -> Vec<Outcome> {
        std::mem::take(&mut *lock(&self.inbox))
    }

    /// Runs `f` off the window thread and mails its result.
    pub fn run<F>(&self, label: &str, f: F)
    where
        F: FnOnce(&Service, &Path) -> Result<Payload, SnapError> + Send + 'static,
    {
        self.pending.fetch_add(1, Ordering::SeqCst);
        let (svc, dir, inbox, pending) = (
            self.service.clone(),
            self.state_dir.clone(),
            self.inbox.clone(),
            self.pending.clone(),
        );
        let label = label.to_string();
        std::thread::spawn(move || {
            // A panicking command still reports and frees its buttons.
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(&svc, &dir)))
                .unwrap_or_else(|_| {
                    Err(SnapError::Refused(
                        "That did not finish: something went wrong inside WoW Sync.".into(),
                    ))
                })
                .map_err(|e| e.to_string());
            lock(&inbox).push(Outcome { label, result });
            pending.fetch_sub(1, Ordering::SeqCst);
        });
    }

    pub fn cancel(&self) {
        self.service.request_stop();
    }

    pub fn resume(&self) {
        self.service.resume();
    }

    pub fn check_now(&self) {
        self.service.check_now();
    }

    pub fn reload(&self) -> Result<(), SnapError> {
        self.service.reload()
    }

    /// Ends the engine within `timeout`. Cancels running work first; if a worker thread still
    /// holds the service afterwards the process exit ends it.
    pub fn stop(self, timeout: Duration) -> StopReport {
        self.service.cancel();
        let t0 = Instant::now();
        while self.pending() > 0 && t0.elapsed() < timeout {
            std::thread::sleep(Duration::from_millis(50));
        }
        match Arc::try_unwrap(self.service) {
            Ok(s) => s.stop(timeout.saturating_sub(t0.elapsed())),
            Err(_) => StopReport {
                waited_ms: t0.elapsed().as_millis() as u64,
                finished: false,
                waiting_for: Some("a command that was still running".into()),
            },
        }
    }
}

pub fn history_both(svc: &Service, variant: &str) -> Result<Payload, SnapError> {
    Ok(Payload::History {
        variant: variant.to_string(),
        addons: svc.history(variant, Kind::Addons)?,
        settings: svc.history(variant, Kind::Settings)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use wow_sync_adapters::testkit::TempDir;

    #[test]
    fn a_command_that_panics_reports_an_error_and_frees_the_buttons() {
        let t = TempDir::new();
        let be = Backend::start(&t.path().join("state"), false, |_| {}).unwrap();
        let hook = std::panic::take_hook();
        std::panic::set_hook(Box::new(|_| {}));
        be.run("Probe", |_, _| panic!("boom"));
        let t0 = Instant::now();
        while be.pending() > 0 && t0.elapsed() < Duration::from_secs(5) {
            std::thread::sleep(Duration::from_millis(10));
        }
        std::panic::set_hook(hook);
        assert_eq!(be.pending(), 0, "the buttons are free again");
        let out = be.take_outcomes();
        assert_eq!(out.len(), 1);
        let err = out[0].result.as_ref().unwrap_err();
        assert!(!err.contains("boom"), "{err}");
        let _ = be.stop(Duration::from_secs(2));
    }
}
