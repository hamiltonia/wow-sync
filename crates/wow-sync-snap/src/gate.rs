//! Is the game running? Applying or publishing game files is blocked unless it is shown to be
//! closed; "cannot tell" counts as running.

use std::path::Path;
use wow_sync_adapters::winproc::{observe_variant, ProcessActivity};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WowState {
    Closed,
    Running,
    /// Could not be determined; treated like `Running`.
    Unknown(String),
}

pub trait WowGate: Send + Sync {
    /// The state for the game version in `variant_dir`.
    fn state(&self, variant_dir: &Path) -> WowState;
}

/// Looks at the real processes of this computer (Windows). Elsewhere it reports `Unknown`.
#[derive(Debug, Default, Clone, Copy)]
pub struct SystemGate;

impl WowGate for SystemGate {
    fn state(&self, variant_dir: &Path) -> WowState {
        match observe_variant(variant_dir).0 {
            ProcessActivity::NotRunning => WowState::Closed,
            ProcessActivity::Running { .. } => WowState::Running,
            ProcessActivity::Unknown(r) => WowState::Unknown(r),
        }
    }
}

impl WowState {
    pub fn closed(&self) -> bool {
        *self == WowState::Closed
    }
}
