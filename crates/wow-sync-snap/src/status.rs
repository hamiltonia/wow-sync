//! What the app shows and what it can ask for: plain data types, cheap to clone and compare.

use crate::desc::{Kind, Role};
use std::sync::Arc;

/// Something a person sees in a list: one snapshot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapshotInfo {
    pub id: String,
    pub kind: Kind,
    pub computer_name: String,
    pub created_unix_ms: i64,
    pub size: u64,
    pub files: u64,
    pub role: Role,
}

/// A question only a person can answer. While one is pending nothing is overwritten.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Prompt {
    /// The group saved new add-ons while this computer has add-on changes it has not saved.
    /// Answer with `resolve_unsaved_addons`.
    UnsavedAddons { shared: SnapshotInfo },
    /// This computer and the group both changed settings. This computer's copy is already
    /// kept in the group's history. Answer with `resolve_settings_conflict`.
    SettingsConflict {
        theirs: SnapshotInfo,
        mine: SnapshotInfo,
    },
}

/// This computer's settings look lost rather than changed on purpose. Nothing is shared
/// automatically; a person chooses `Service::apply_current` or `Service::share_settings_as_is`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SettingsLost {
    /// Files this computer last synced.
    pub was: u64,
    /// Files in the live settings now.
    pub now: u64,
    /// Files in the group's current settings.
    pub group: u64,
}

impl SettingsLost {
    /// How many files sharing the settings as they are takes away from every computer.
    pub fn removed(&self) -> u64 {
        self.group.saturating_sub(self.now)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Keep {
    /// Publish this computer's settings as the group's.
    Mine,
    /// Take the group's settings (this computer's are kept in a local backup).
    Theirs,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnsavedChoice {
    /// Replace this computer's add-ons with the group's (a local backup is kept).
    UseShared,
    /// Save this computer's add-ons as the group's new state.
    SaveMine,
}

/// What real work is going on for a variant right now.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Activity {
    #[default]
    Idle,
    Publishing,
    Verifying,
    Downloading,
    Extracting,
    Swapping,
}

/// One row for each computer in the group.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComputerRow {
    pub name: String,
    pub is_this: bool,
    /// When the computer last wrote its status (0 = never seen).
    pub last_seen_unix_ms: i64,
    /// Not seen for a long while: shown as "last seen", never as current.
    pub stale: bool,
    pub addons_base: Option<String>,
    pub settings_base: Option<String>,
    /// `true` when it has the group's current add-ons and settings, as far as it reported.
    pub up_to_date: Option<bool>,
    /// Its own words: "Up to date", "Waiting for WoW to close", "Has unsaved add-on changes"...
    pub state: String,
}

/// Everything about one game version.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VariantStatus {
    /// The folder name, for example `_forever_`. Pass it to commands.
    pub variant: String,
    pub label: String,
    pub product: String,
    /// One line for the main window.
    pub headline: String,
    pub current_addons: Option<SnapshotInfo>,
    pub current_settings: Option<SnapshotInfo>,
    /// The snapshot this computer last applied or published.
    pub base_addons: Option<String>,
    pub base_settings: Option<String>,
    /// "Add-ons changed here — not saved."
    pub addons_changed_here: bool,
    pub settings_changed_here: bool,
    pub prompt: Option<Prompt>,
    pub waiting_for_wow: bool,
    /// A snapshot is arriving or incomplete in the shared folder.
    pub waiting_for_dropbox: bool,
    /// The group has no add-ons snapshot yet: nothing is applied or published.
    pub no_snapshot_yet: bool,
    pub activity: Activity,
    pub last_error: Option<String>,
    /// Something needs a person before settings can be shared or applied automatically, for
    /// example a missing or emptied settings folder. Nothing is overwritten while it stands.
    pub problem: Option<String>,
    /// Set with `problem` when the settings look lost: the two explicit ways out.
    pub settings_lost: Option<SettingsLost>,
    /// For example "Your save of 12:03 was replaced by Laptop's save 2 minutes later."
    pub superseded: Vec<String>,
    pub warnings: Vec<String>,
    pub can_undo_sync: bool,
    pub can_undo_restore: bool,
    /// The shared data needs a newer app.
    pub needs_app_update: bool,
    pub computers: Vec<ComputerRow>,
}

/// Cheap to read at any time. `generation` only increases when something a person sees changes,
/// so a quiet check never causes a redraw.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct StatusSnapshot {
    pub generation: u64,
    pub enrolled: bool,
    pub computer_name: String,
    pub group: String,
    pub variants: Vec<VariantStatus>,
    /// This computer was removed from the group: it neither publishes nor applies until it is
    /// set up again.
    pub removed_from_group: bool,
    /// Set when this computer has an earlier version's setup that could not be carried over.
    pub upgrade_problem: Option<String>,
}

impl StatusSnapshot {
    pub fn variant(&self, folder: &str) -> Option<&VariantStatus> {
        self.variants.iter().find(|v| v.variant == folder)
    }
}

/// One snapshot in the history list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryEntry {
    pub info: SnapshotInfo,
    /// Settings: the add-ons snapshot they were taken with.
    pub linked_addons: Option<String>,
    /// The linked add-ons snapshot, named like any other, when it is still kept.
    pub linked_info: Option<SnapshotInfo>,
    pub restore_of: Option<String>,
    /// Why this is still kept when it is not among the newest within the kept number.
    pub kept_reason: Option<String>,
    /// Add-ons kept because retained settings link to them.
    pub protected_by_link: bool,
    /// A conflict copy waiting for a choice (kept, never pruned).
    pub conflict: bool,
    pub is_current: bool,
    /// This computer applied or published it last.
    pub is_base: bool,
    /// Can be passed to `restore` (settings entries with their linked add-ons present).
    pub restorable: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Publishing,
    Verifying,
    Downloading,
    Extracting,
    Swapping,
}

/// Real work only. A total is 0 when unknown; the file counts are 0 for steps that only read
/// one archive (checking it).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProgressEvent {
    pub variant: String,
    pub kind: Kind,
    pub phase: Phase,
    pub files_done: u64,
    pub files_total: u64,
    pub done: u64,
    pub total: u64,
}

pub type LogSink = Arc<dyn Fn(&str) + Send + Sync>;
pub type ProgressSink = Arc<dyn Fn(&ProgressEvent) + Send + Sync>;

/// The result of a save, for a confirmation line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaveReport {
    pub addons_id: String,
    pub settings_id: Option<String>,
    pub folders: u64,
    pub files: u64,
    pub bytes: u64,
    pub archive_size: u64,
}

/// What `Service::stop` found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StopReport {
    pub waited_ms: u64,
    /// Everything ended inside the time limit.
    pub finished: bool,
    /// When not finished, what was still running, in plain words.
    pub waiting_for: Option<String>,
}
