//! The running service: one handle the app starts, asks for status, sends commands to and stops.
//!
//! Commands block until done and run on the caller's thread; call them from a worker thread, not
//! the window thread. `status` never blocks on a running operation.

use crate::desc::Kind;
use crate::error::Result;
use crate::gate::WowGate;
use crate::status::*;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

pub struct ServiceOptions {
    /// The app's local state folder (holds `snap-config.json`; the v0.4 files stay untouched).
    pub state_dir: PathBuf,
    /// One human-readable line per real action.
    pub log: LogSink,
    /// Real work only; a quiet check emits nothing.
    pub progress: ProgressSink,
    /// `None` looks at the real processes.
    pub gate: Option<Arc<dyn WowGate>>,
    /// How often cheap checks run (default 5 s).
    pub poll_interval: Duration,
    /// How often add-on and settings folders are compared with their base (default 60 s).
    pub idle_interval: Duration,
    /// `--dev`: log the duration of each quiet check. Off in normal runs.
    pub dev_timing: bool,
}

impl ServiceOptions {
    pub fn new(state_dir: PathBuf, log: LogSink, progress: ProgressSink) -> Self {
        ServiceOptions {
            state_dir,
            log,
            progress,
            gate: None,
            poll_interval: Duration::from_secs(5),
            idle_interval: Duration::from_secs(60),
            dev_timing: false,
        }
    }
}

use crate::engine::{Engine, Hub};
use crate::error::SnapError;
use crate::gate::SystemGate;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, TryLockError};
use std::thread::JoinHandle;
use std::time::Instant;

/// A lock whose holder panicked is still usable: the engine is reopened from disk after a panic.
fn lk<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

const PANIC_TEXT: &str =
    "Background work stopped unexpectedly and was restarted from the saved setup.";

struct Shared {
    engine: Mutex<Engine>,
    hub: Arc<Hub>,
    wake: (Mutex<bool>, std::sync::Condvar),
    quit: AtomicBool,
}

pub struct Service {
    shared: Arc<Shared>,
    worker: Option<JoinHandle<()>>,
}

impl Service {
    /// Starts the background checks. Works (and reports `enrolled: false`) before setup.
    pub fn start(opts: ServiceOptions) -> Result<Service> {
        let hub = Hub::new(opts.log, opts.progress);
        hub.dev_timing.store(opts.dev_timing, Ordering::Relaxed);
        let gate: Arc<dyn WowGate> = opts.gate.unwrap_or_else(|| Arc::new(SystemGate));
        let clock: Arc<dyn Fn() -> i64 + Send + Sync> =
            Arc::new(wow_sync_adapters::sysinfo::now_unix_ms);
        let mut engine = Engine::open(&opts.state_dir, hub.clone(), gate, clock)?;
        engine.idle_ms = opts.idle_interval.as_millis() as i64;
        let shared = Arc::new(Shared {
            engine: Mutex::new(engine),
            hub,
            wake: (Mutex::new(true), std::sync::Condvar::new()),
            quit: AtomicBool::new(false),
        });
        let s2 = shared.clone();
        let poll = opts.poll_interval;
        let worker = std::thread::Builder::new()
            .name("wow-sync-snap".into())
            .spawn(move || loop {
                {
                    let (m, cv) = &s2.wake;
                    let mut woke = lk(m);
                    if !*woke && !s2.quit.load(Ordering::Relaxed) {
                        woke = cv
                            .wait_timeout(woke, poll)
                            .unwrap_or_else(|e| e.into_inner())
                            .0;
                    }
                    *woke = false;
                }
                if s2.quit.load(Ordering::Relaxed) {
                    return;
                }
                let mut e = match s2.engine.try_lock() {
                    Ok(e) => e,
                    Err(TryLockError::Poisoned(p)) => p.into_inner(),
                    Err(TryLockError::WouldBlock) => continue,
                };
                if catch_unwind(AssertUnwindSafe(|| e.tick())).is_err() {
                    Self::recover(&s2, &mut e);
                }
            })
            .map_err(|e| SnapError::Refused(format!("Could not start the background work: {e}")))?;
        Ok(Service {
            shared,
            worker: Some(worker),
        })
    }

    /// After a panic: drop whatever the failed work left and read everything from disk again.
    fn recover(shared: &Shared, e: &mut Engine) {
        (shared.hub.log)(PANIC_TEXT);
        shared.hub.cancel.store(false, Ordering::Relaxed);
        *lk(&shared.hub.running) = None;
        let _ = catch_unwind(AssertUnwindSafe(|| e.reload()));
    }

    fn with<T>(&self, f: impl FnOnce(&mut Engine) -> Result<T>) -> Result<T> {
        if self.shared.hub.stopping.load(Ordering::Relaxed) {
            return Err(SnapError::Cancelled);
        }
        let mut e = lk(&self.shared.engine);
        let r = match catch_unwind(AssertUnwindSafe(|| f(&mut e))) {
            Ok(r) => r,
            Err(_) => {
                Self::recover(&self.shared, &mut e);
                Err(SnapError::Refused(PANIC_TEXT.into()))
            }
        };
        drop(e);
        self.poke();
        r
    }

    fn poke(&self) {
        let (m, cv) = &self.shared.wake;
        *lk(m) = true;
        cv.notify_all();
    }

    /// Cheap and never blocked by running work.
    pub fn status(&self) -> StatusSnapshot {
        lk(&self.shared.hub.status).clone()
    }

    /// Re-reads the configuration after `Setup` changed it.
    pub fn reload(&self) -> Result<()> {
        self.with(|e| e.reload())
    }

    /// Asks for a check soon; does not wait.
    pub fn check_now(&self) {
        // The engine lock may be held by a running operation; the worker marks it when free.
        match self.shared.engine.try_lock() {
            Ok(mut e) => e.check_now(),
            Err(TryLockError::Poisoned(p)) => p.into_inner().check_now(),
            Err(TryLockError::WouldBlock) => {}
        }
        self.poke();
    }

    /// Asks the running operation to stop at its next safe point (not during a folder swap).
    pub fn cancel(&self) {
        self.shared.hub.cancel.store(true, Ordering::Relaxed);
    }

    /// Quit was confirmed: stop the running work at its next file or chunk and start no more.
    /// `resume` undoes it if the person keeps the program running.
    pub fn request_stop(&self) {
        self.shared.hub.stopping.store(true, Ordering::Relaxed);
        self.shared.hub.cancel.store(true, Ordering::Relaxed);
    }

    pub fn resume(&self) {
        self.shared.hub.stopping.store(false, Ordering::Relaxed);
        self.shared.hub.cancel.store(false, Ordering::Relaxed);
        self.poke();
    }

    /// Saves this computer's add-ons (and settings) as the group's new state. Game must be closed.
    pub fn save_addons(&self, variant: &str) -> Result<SaveReport> {
        self.with(|e| e.save_addons(variant))
    }

    pub fn resolve_settings_conflict(&self, variant: &str, keep: Keep) -> Result<()> {
        self.with(|e| e.resolve_settings_conflict(variant, keep))
    }

    pub fn share_settings_as_is(&self, variant: &str) -> Result<()> {
        self.with(|e| e.share_settings_as_is(variant))
    }

    pub fn resolve_unsaved_addons(&self, variant: &str, choice: UnsavedChoice) -> Result<()> {
        self.with(|e| e.resolve_unsaved_addons(variant, choice))
    }

    /// Makes the group's state equal to the chosen settings snapshot (and its linked add-ons).
    pub fn restore(&self, variant: &str, settings_snapshot_id: &str) -> Result<()> {
        self.with(|e| e.restore(variant, settings_snapshot_id))
    }

    /// Undoes the group's newest restore by restoring what was current before it.
    pub fn undo_restore(&self, variant: &str) -> Result<()> {
        self.with(|e| e.undo_restore(variant))
    }

    /// Swaps this computer's newest replaced state back in. The undone group state is not
    /// applied again until a newer one arrives or `apply_current` is called.
    pub fn undo_last_sync(&self, variant: &str) -> Result<()> {
        self.with(|e| e.undo_last_sync(variant))
    }

    /// Applies the group's current state now, even one that was undone.
    pub fn apply_current(&self, variant: &str) -> Result<()> {
        self.with(|e| e.apply_current(variant))
    }

    /// Minimum 1 for each; `SnapError::RetentionTooLow` otherwise.
    pub fn set_retention(&self, addons: usize, settings: usize) -> Result<()> {
        self.with(|e| e.set_retention(addons, settings))
    }

    pub fn history(&self, variant: &str, kind: Kind) -> Result<Vec<HistoryEntry>> {
        self.with(|e| e.history(variant, kind))
    }

    /// Deletes the v0.4 data folder in the shared folder. Only on an explicit request.
    pub fn remove_v04_data(&self) -> Result<()> {
        let dropbox = self.with(|e| Ok(e.cfg()?.dropbox.clone()))?;
        crate::setup::remove_v04_data_at(&dropbox)
    }

    /// Stops the background work. Returns quickly when idle; otherwise waits up to `timeout`
    /// for the running operation and says what it was waiting for.
    pub fn stop(mut self, timeout: Duration) -> StopReport {
        let t0 = Instant::now();
        self.shared.hub.stopping.store(true, Ordering::Relaxed);
        self.shared.hub.cancel.store(true, Ordering::Relaxed);
        self.shared.quit.store(true, Ordering::Relaxed);
        self.poke();
        let Some(w) = self.worker.take() else {
            return StopReport {
                waited_ms: 0,
                finished: true,
                waiting_for: None,
            };
        };
        loop {
            let done = w.is_finished() && self.shared.engine.try_lock().is_ok();
            if done {
                let _ = w.join();
                return StopReport {
                    waited_ms: t0.elapsed().as_millis() as u64,
                    finished: true,
                    waiting_for: None,
                };
            }
            if t0.elapsed() >= timeout {
                return StopReport {
                    waited_ms: t0.elapsed().as_millis() as u64,
                    finished: false,
                    waiting_for: lk(&self.shared.hub.running).clone(),
                };
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wow_sync_adapters::testkit::TempDir;

    #[test]
    fn looking_things_up_never_waits_for_or_interrupts_a_running_pass() {
        let t = TempDir::new();
        let o = ServiceOptions::new(t.path().join("state"), Arc::new(|_| {}), Arc::new(|_| {}));
        let svc = Service::start(o).unwrap();
        let running = lk(&svc.shared.engine);
        let t0 = Instant::now();
        let _ = svc.status();
        svc.check_now();
        assert!(
            t0.elapsed() < Duration::from_secs(2),
            "lookups returned while work held the engine"
        );
        assert!(
            !svc.shared.hub.cancel.load(Ordering::Relaxed),
            "a lookup does not ask the running work to stop"
        );
        drop(running);
        svc.stop(Duration::from_secs(2));
    }

    #[test]
    fn a_panic_in_a_command_is_reported_and_the_service_keeps_working() {
        let t = TempDir::new();
        let lines = Arc::new(Mutex::new(Vec::<String>::new()));
        let l2 = lines.clone();
        let mut o = ServiceOptions::new(
            t.path().join("state"),
            Arc::new(move |s| lk(&l2).push(s.to_string())),
            Arc::new(|_| {}),
        );
        o.poll_interval = Duration::from_millis(20);
        let svc = Service::start(o).unwrap();
        let hook = std::panic::take_hook();
        std::panic::set_hook(Box::new(|_| {}));
        let r: Result<()> = svc.with(|_| panic!("boom"));
        std::panic::set_hook(hook);
        assert!(
            matches!(r, Err(SnapError::Refused(ref m)) if m == PANIC_TEXT),
            "{r:?}"
        );
        assert!(lk(&lines).iter().any(|l| l == PANIC_TEXT));
        assert!(
            svc.with(|e| Ok(e.status().enrolled)).is_ok(),
            "the engine was reopened and answers again"
        );
        assert!(!lk(&lines)
            .iter()
            .any(|l| l.contains(':') && l.contains('\\')));
        svc.stop(Duration::from_secs(2));
    }
}
