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
        }
    }
}

pub struct Service {
    _private: (),
}

impl Service {
    /// Starts the background checks. Works (and reports `enrolled: false`) before setup.
    pub fn start(_opts: ServiceOptions) -> Result<Service> {
        todo!()
    }

    /// Cheap and never blocked by running work.
    pub fn status(&self) -> StatusSnapshot {
        todo!()
    }

    /// Re-reads the configuration after `Setup` changed it.
    pub fn reload(&self) -> Result<()> {
        todo!()
    }

    /// Asks for a check soon; does not wait.
    pub fn check_now(&self) {
        todo!()
    }

    /// Asks the running operation to stop at its next safe point (not during a folder swap).
    pub fn cancel(&self) {
        todo!()
    }

    /// Saves this computer's add-ons (and settings) as the group's new state. Game must be closed.
    pub fn save_addons(&self, _variant: &str) -> Result<SaveReport> {
        todo!()
    }

    pub fn resolve_settings_conflict(&self, _variant: &str, _keep: Keep) -> Result<()> {
        todo!()
    }

    pub fn resolve_unsaved_addons(&self, _variant: &str, _choice: UnsavedChoice) -> Result<()> {
        todo!()
    }

    /// Makes the group's state equal to the chosen settings snapshot (and its linked add-ons).
    pub fn restore(&self, _variant: &str, _settings_snapshot_id: &str) -> Result<()> {
        todo!()
    }

    /// Undoes the group's newest restore by restoring what was current before it.
    pub fn undo_restore(&self, _variant: &str) -> Result<()> {
        todo!()
    }

    /// Swaps this computer's newest replaced state back in. The undone group state is not
    /// applied again until a newer one arrives or `apply_current` is called.
    pub fn undo_last_sync(&self, _variant: &str) -> Result<()> {
        todo!()
    }

    /// Applies the group's current state now, even one that was undone.
    pub fn apply_current(&self, _variant: &str) -> Result<()> {
        todo!()
    }

    /// Minimum 1 for each; `SnapError::RetentionTooLow` otherwise.
    pub fn set_retention(&self, _addons: usize, _settings: usize) -> Result<()> {
        todo!()
    }

    pub fn history(&self, _variant: &str, _kind: Kind) -> Result<Vec<HistoryEntry>> {
        todo!()
    }

    /// Deletes the v0.4 data folder in the shared folder. Only on an explicit request.
    pub fn remove_v04_data(&self) -> Result<()> {
        todo!()
    }

    /// Stops the background work. Returns quickly when idle; otherwise waits up to `timeout`
    /// for the running operation and says what it was waiting for.
    pub fn stop(self, _timeout: Duration) -> StopReport {
        todo!()
    }
}
