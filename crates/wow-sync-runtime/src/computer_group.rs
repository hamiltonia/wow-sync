//! Computer and group operations (D-34 Q12-2): what this computer is set up with, and the
//! changes that can be made later without setting up again. A submodule of `service` so it
//! can use the service's private state.
//!
//! Rules kept here: the game variant is a safety boundary (a different variant is never a plain
//! folder change); a group is never created by changing the Dropbox folder; leaving a group is a
//! normal retirement, and joining another is guided enrollment. No add-on or saved setting is
//! moved or deleted by any of these.

use super::*;

/// One computer in this group.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemberInfo {
    pub computer_id: String,
    pub name: String,
    /// The newest published state of this computer, if it has published one.
    pub last_seen_unix_ms: Option<i64>,
    pub this_computer: bool,
    pub retired: bool,
}

/// What this computer is set up with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComputerInfo {
    pub wow_folder: PathBuf,
    pub variant_folder: String,
    /// The game variant in words, such as "WoW Classic (Forever)".
    pub variant_label: String,
    pub provider_folder: PathBuf,
    pub group_id: String,
    pub group_name: String,
    pub computer_id: String,
    pub computer_name: String,
    pub members: Vec<MemberInfo>,
}

/// A group found in a provider folder (read-only listing).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupListing {
    pub id: GroupId,
    pub name: String,
    pub product: String,
    pub variant_label: String,
    /// Computers that have joined and not retired.
    pub members: usize,
    /// This computer's current group.
    pub current: bool,
}

/// The answer to "may this computer use that game folder?".
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WowFolderCheck {
    /// Same game variant as the one enrolled; the group stays.
    Usable {
        variant_label: String,
        /// Guided confirmation is needed first (an unfamiliar client).
        needs_guided_confirmation: bool,
        digest: Option<Sha256>,
        eligible: usize,
        blocked: usize,
    },
    /// A different game variant or product. Changing to it is not a folder change: set up
    /// again (switch group) instead.
    DifferentVariant {
        variant_label: String,
        reason: String,
    },
    /// The setup checks refused it.
    Refused { reason: String },
}

/// The answer to "is this computer's group in that provider folder?".
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProviderFolderCheck {
    /// The same group is there and this computer is a member of it.
    SameGroup { members: usize },
    /// The group is not there. `others` lists the groups that are.
    GroupMissing { others: Vec<GroupListing> },
    /// The group is there but this computer is not a member of it.
    NotAMember,
    /// The folder cannot be read.
    Problem { reason: String },
}

/// The changes `change_wow_folder` needs besides the path.
#[derive(Debug, Clone)]
pub struct WowFolderChange {
    pub install_root: PathBuf,
    pub variant_folder: String,
    pub identity_confirmed: bool,
    pub scope_confirmed: bool,
    pub digest: Option<Sha256>,
}

/// Leave this group and join another one in the same provider folder.
#[derive(Debug, Clone)]
pub struct SwitchRequest {
    pub target: GroupId,
    pub identity_confirmed: bool,
    pub scope_confirmed: bool,
    pub digest: Option<Sha256>,
}

impl SliceService {
    /// What this computer is set up with. Reads only; the provider may be unreachable, in which
    /// case the member list is empty.
    pub fn computer_info(&self) -> Result<ComputerInfo, ServiceError> {
        Err(ServiceError::Refused("not available yet".into()))
    }

    /// The groups in `folder`; nothing is created or written.
    pub fn list_groups(&self, _folder: &Path) -> Vec<GroupListing> {
        Vec::new()
    }

    /// Whether `req` names a game folder of the enrolled variant. Reads only.
    pub fn check_wow_folder(&self, _req: &WowFolderChange) -> WowFolderCheck {
        WowFolderCheck::Refused {
            reason: "not available yet".into(),
        }
    }

    /// Points this computer at another game folder of the same variant. The group, history and
    /// retirement standing stay; no add-on is moved or deleted. Returns the new configuration.
    pub fn change_wow_folder(
        &mut self,
        _req: &WowFolderChange,
    ) -> Result<ServiceConfig, ServiceError> {
        Err(ServiceError::Refused("not available yet".into()))
    }

    /// Whether this computer's group is in `folder`. Reads only.
    pub fn check_provider_folder(&self, _folder: &Path) -> ProviderFolderCheck {
        ProviderFolderCheck::Problem {
            reason: "not available yet".into(),
        }
    }

    /// Carries on in the same group found in `folder`. Never creates a group. Returns the new
    /// configuration.
    pub fn change_provider_folder(
        &mut self,
        _folder: &Path,
    ) -> Result<ServiceConfig, ServiceError> {
        Err(ServiceError::Refused("not available yet".into()))
    }

    /// Leaves this group (a normal retirement) and enrolls into `req.target`, which must be in
    /// the current provider folder. Nothing changes if the target cannot be joined.
    pub fn switch_group(&mut self, _req: &SwitchRequest) -> Result<GroupId, ServiceError> {
        Err(ServiceError::Refused("not available yet".into()))
    }
}
