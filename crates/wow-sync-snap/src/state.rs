//! Local state: this computer's configuration and, per game version, what it last applied or
//! published (the base) and its local backups. Lives in the app's state folder, beside (never
//! replacing) the v0.4 files.

use crate::desc::Kind;
use crate::error::{io_at, Result, SnapError};
use crate::util::{read_bounded, write_atomic};
use crate::variant::VariantValidation;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const CONFIG_FILE: &str = "snap-config.json";
pub const CONFIG_SCHEMA: u32 = 1;
pub const DEFAULT_RETENTION_ADDONS: usize = 3;
pub const DEFAULT_RETENTION_SETTINGS: usize = 5;
const STATE_LIMIT: u64 = 4 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VariantConfig {
    /// The folder name, for example `_forever_`; identifies the version in commands.
    pub folder: String,
    pub product: String,
    pub label: String,
    /// The folder holding `.build.info` and the version folder.
    pub install_root: PathBuf,
    pub validation: VariantValidation,
}

impl VariantConfig {
    pub fn dir(&self) -> PathBuf {
        self.install_root.join(&self.folder)
    }
    pub fn addons_dir(&self) -> PathBuf {
        self.dir().join("Interface").join("AddOns")
    }
    pub fn settings_dir(&self) -> PathBuf {
        self.dir().join("WTF").join("Account")
    }
    pub fn work_dir(&self) -> PathBuf {
        self.dir().join(".wowsync")
    }
    pub fn live_dir(&self, kind: Kind) -> PathBuf {
        match kind {
            Kind::Addons => self.addons_dir(),
            Kind::Settings => self.settings_dir(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Config {
    pub schema: u32,
    pub dropbox: PathBuf,
    /// The group's folder name under `<Dropbox>\WoW Sync\`.
    pub group: String,
    pub computer_id: String,
    pub computer_name: String,
    /// Lowercase letters and digits; part of every snapshot id.
    pub computer_key: String,
    pub enrolled_unix_ms: i64,
    pub retention_addons: usize,
    pub retention_settings: usize,
    pub variants: Vec<VariantConfig>,
}

impl Config {
    pub fn group_dir(&self) -> PathBuf {
        crate::layout::group_dir(&self.dropbox, &self.group)
    }
    pub fn variant(&self, folder: &str) -> Option<&VariantConfig> {
        self.variants
            .iter()
            .find(|v| v.folder.eq_ignore_ascii_case(folder))
    }
}

pub fn load_config(state_dir: &Path) -> Result<Option<Config>> {
    let p = state_dir.join(CONFIG_FILE);
    match read_bounded(&p, STATE_LIMIT)? {
        None => Ok(None),
        Some(b) => serde_json::from_slice(&b)
            .map(Some)
            .map_err(|e| SnapError::Corrupt(format!("{}: {e}", p.display()))),
    }
}

pub fn save_config(state_dir: &Path, c: &Config) -> Result<()> {
    std::fs::create_dir_all(state_dir).map_err(|e| io_at(state_dir, &e))?;
    let b = serde_json::to_vec_pretty(c).expect("config serializes");
    write_atomic(&state_dir.join(CONFIG_FILE), &b)
}

/// What this computer last applied or published for one kind.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BaseRef {
    pub id: String,
    /// The archive that snapshot refers to, kept so a pruned description is still comparable.
    pub archive: String,
}

/// A replaced state kept locally (R-09): `<variant>\.wowsync\backups\<op>-<kind>`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Backup {
    /// Groups the add-ons and settings replaced in one operation.
    pub op: String,
    pub kind: Kind,
    pub unix_ms: i64,
    /// What the base was before the operation, restored by an undo.
    pub prev_base: Option<BaseRef>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConflictState {
    /// The group's settings snapshot this computer's settings conflict with.
    pub theirs: String,
    /// This computer's copy, published as a conflict snapshot.
    pub mine: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct VState {
    pub addons_base: Option<BaseRef>,
    pub settings_base: Option<BaseRef>,
    /// Newest last.
    pub backups: Vec<Backup>,
    /// After an undo: the add-ons archive and settings snapshot not to apply again.
    pub declined_addons: Option<String>,
    pub declined_settings: Option<String>,
    pub conflict: Option<ConflictState>,
    /// This computer's last add-ons save (for "replaced by a later save").
    pub last_saved: Option<String>,
    /// When this computer last saved, shared or applied a snapshot (0 = never).
    #[serde(default)]
    pub last_sync_unix_ms: i64,
}

pub fn vstate_path(state_dir: &Path, folder: &str) -> PathBuf {
    state_dir.join(format!("snap-{}.json", file_safe(folder)))
}

pub fn manifest_path(state_dir: &Path, folder: &str, kind: Kind) -> PathBuf {
    state_dir.join(format!(
        "snap-{}-{}.manifest",
        file_safe(folder),
        kind.dir()
    ))
}

pub fn backup_manifest_path(state_dir: &Path, folder: &str, op: &str, kind: Kind) -> PathBuf {
    state_dir.join(format!(
        "snap-{}-bk-{op}-{}.manifest",
        file_safe(folder),
        kind.dir()
    ))
}

pub fn expected_manifest_path(state_dir: &Path, folder: &str, op: &str, kind: Kind) -> PathBuf {
    state_dir.join(format!(
        "snap-{}-exp-{op}-{}.manifest",
        file_safe(folder),
        kind.dir()
    ))
}

pub fn file_safe(s: &str) -> String {
    s.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

/// One folder replaced by a swap: `live` is moved to `displaced`, then `source` is moved to
/// `live`. Undoing it puts `live` back at `source` and `displaced` back at `live`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SwapEntry {
    pub kind: Kind,
    pub live: PathBuf,
    pub displaced: PathBuf,
    pub source: PathBuf,
    /// The live folder existed before the swap.
    pub had_live: bool,
    /// Where the base manifest was before the swap, and the copy kept of it.
    pub live_manifest: PathBuf,
    pub saved_manifest: PathBuf,
    /// An apply: what the new live folder looks like once swapped in, so recovery can tell it
    /// from a folder somebody created or changed after a crash.
    #[serde(default)]
    pub expected_manifest: Option<PathBuf>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SwapTarget {
    pub kind: Kind,
    pub id: String,
    pub archive: String,
}

/// Written before the first rename of a swap and removed when the swap is recorded, so a crash
/// in between is finished or rolled back at the next start (A-22).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SwapJournal {
    pub op: String,
    /// An undo of a swap (the displaced folders become backups) rather than an apply.
    pub undo: bool,
    pub entries: Vec<SwapEntry>,
    /// An apply: the bases it will record.
    pub targets: Vec<SwapTarget>,
}

pub fn swap_journal_path(state_dir: &Path, folder: &str) -> PathBuf {
    state_dir.join(format!("snap-{}-swap.json", file_safe(folder)))
}

pub fn load_swap_journal(state_dir: &Path, folder: &str) -> Result<Option<SwapJournal>> {
    let p = swap_journal_path(state_dir, folder);
    match read_bounded(&p, STATE_LIMIT)? {
        None => Ok(None),
        Some(b) => serde_json::from_slice(&b)
            .map(Some)
            .map_err(|e| SnapError::Corrupt(format!("{}: {e}", p.display()))),
    }
}

pub fn save_swap_journal(state_dir: &Path, folder: &str, j: &SwapJournal) -> Result<()> {
    let b = serde_json::to_vec_pretty(j).map_err(|e| SnapError::Io(e.to_string()))?;
    write_atomic(&swap_journal_path(state_dir, folder), &b)
}

pub fn remove_swap_journal(state_dir: &Path, folder: &str) {
    let _ = std::fs::remove_file(swap_journal_path(state_dir, folder));
}

pub fn load_vstate(state_dir: &Path, folder: &str) -> Result<VState> {
    let p = vstate_path(state_dir, folder);
    match read_bounded(&p, STATE_LIMIT)? {
        None => Ok(VState::default()),
        Some(b) => serde_json::from_slice(&b)
            .map_err(|e| SnapError::Corrupt(format!("{}: {e}", p.display()))),
    }
}

pub fn save_vstate(state_dir: &Path, folder: &str, s: &VState) -> Result<()> {
    let b = serde_json::to_vec_pretty(s).expect("state serializes");
    write_atomic(&vstate_path(state_dir, folder), &b)
}
