//! Setting up and changing this computer's place in a group. Nothing here copies game files.
//!
//! Opening `Setup` on a state folder written by v0.4 reads the old `enrollment.json` and
//! `computer.json` and writes the v2 configuration beside them (they are never deleted), so an
//! upgraded computer keeps its group without setup.

use crate::error::Result;
use crate::state::Config;
use crate::variant::GuidedConfirmation;
use std::path::{Path, PathBuf};

/// What a person is told about one game version before it takes part.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VariantPreview {
    /// The folder name, for example `_forever_`.
    pub folder: String,
    pub product: String,
    /// For example "World of Warcraft: Forever (wowf)" or "Unfamiliar game version (xyz)".
    pub label: String,
    pub build_version: Option<String>,
    /// A version the app knows. An unfamiliar one needs `GuidedConfirmation`.
    pub recognized: bool,
    /// Why this folder cannot take part, in plain words.
    pub refused: Option<String>,
    /// Pass back in `GuidedConfirmation::digest`.
    pub digest: String,
    /// What will be synced and what will not (shown before confirming).
    pub disclosures: Vec<String>,
    pub addon_folders: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GroupChoice {
    /// Create a group with this display name (a numbered name if it exists).
    New { name: String },
    /// Join an existing group, by its folder name from `list_groups`.
    Join { group: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnrollRequest {
    pub dropbox: PathBuf,
    /// The folder holding `.build.info`.
    pub install_root: PathBuf,
    /// The version folder, for example `_forever_`.
    pub folder: String,
    pub group: GroupChoice,
    pub computer_name: String,
    /// Required for an unfamiliar version.
    pub confirmation: Option<GuidedConfirmation>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VariantInfo {
    pub folder: String,
    pub product: String,
    pub label: String,
    pub install_root: PathBuf,
    pub guided: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComputerInfo {
    pub name: String,
    pub key: String,
    pub group: String,
    pub dropbox: PathBuf,
    pub variants: Vec<VariantInfo>,
    pub retention_addons: usize,
    pub retention_settings: usize,
    /// v0.4 data still sits in the shared folder (offer `remove_v04_data`).
    pub v04_data_present: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupListing {
    /// The folder name; pass to `GroupChoice::Join`.
    pub group: String,
    pub computers: Vec<String>,
    /// Product codes with data in this group.
    pub products: Vec<String>,
    /// Computers removed from the group.
    pub removed: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FolderCheck {
    pub ok: bool,
    /// Plain words, for the Settings page.
    pub message: String,
}

pub struct Setup {
    _private: (),
}

impl Setup {
    /// Opens the state folder and migrates v0.4 state when found (R-10).
    pub fn open(_state_dir: &Path) -> Result<Setup> {
        todo!()
    }

    /// The configuration, if this computer is set up.
    pub fn config(&self) -> Option<Config> {
        todo!()
    }

    pub fn computer_info(&self) -> Option<ComputerInfo> {
        todo!()
    }

    /// Candidate Dropbox folders (Dropbox's own record first).
    pub fn find_dropbox() -> Vec<PathBuf> {
        todo!()
    }

    /// Read-only search for game installs.
    pub fn discover_wow() -> crate::discover::Discovery {
        todo!()
    }

    /// Validates a version folder (read-only) and says what confirming it would involve.
    pub fn preview_variant(_install_root: &Path, _folder: &str) -> VariantPreview {
        todo!()
    }

    /// Groups already in a shared folder.
    pub fn list_groups(_dropbox: &Path) -> Vec<GroupListing> {
        todo!()
    }

    /// Creates or joins a group and records this computer. The first version of a computer;
    /// `add_variant` adds more. Fails on a name already used in the group, a product that
    /// differs from the group's, or a missing confirmation for an unfamiliar version.
    pub fn enroll(&self, _req: EnrollRequest) -> Result<ComputerInfo> {
        todo!()
    }

    /// Adds another game version of the same installation to this computer.
    pub fn add_variant(
        &self,
        _install_root: &Path,
        _folder: &str,
        _confirmation: Option<GuidedConfirmation>,
    ) -> Result<ComputerInfo> {
        todo!()
    }

    pub fn check_wow_folder(&self, _variant: &str, _chosen: &Path) -> FolderCheck {
        todo!()
    }

    /// Points a version at its moved install. Must be the same product and folder.
    pub fn change_wow_folder(&self, _variant: &str, _chosen: &Path) -> Result<()> {
        todo!()
    }

    pub fn check_dropbox_folder(&self, _chosen: &Path) -> FolderCheck {
        todo!()
    }

    /// Points at a moved shared folder. The group must exist there.
    pub fn change_dropbox_folder(&self, _chosen: &Path) -> Result<()> {
        todo!()
    }

    /// Leaves the current group (its data stays) and joins or creates another. Local bases are
    /// cleared; the new group's current state is applied with a local backup.
    pub fn switch_group(&self, _choice: GroupChoice) -> Result<ComputerInfo> {
        todo!()
    }

    /// Removes a computer (by name) from the group: its history stays, it can no longer publish
    /// or apply. Removing this computer also clears its local setup.
    pub fn remove_computer(&self, _name: &str) -> Result<()> {
        todo!()
    }

    /// Deletes the v0.4 data in the shared folder, after checking it is v0.4 data.
    pub fn remove_v04_data(&self) -> Result<()> {
        todo!()
    }
}
