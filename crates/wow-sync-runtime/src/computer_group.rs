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

/// Where this computer's settings come from after its game folder changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsSourceChoice {
    /// Apply the group's settings here; this folder's own are kept as recovery copies. The
    /// default and the recommended choice.
    KeepGroupSettings,
    /// Push this folder's saved settings to the group, once, as an explicit choice.
    PushThisFolder,
}

/// A choice the owner must make before this computer shares settings again.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SettingsSourcePending {
    pub since_unix_ms: u64,
    /// The game folder that was switched to.
    pub folder: PathBuf,
}

impl SliceService {
    /// Set when the settings master changed its game folder: until `resolve_settings_source`,
    /// this computer neither captures, publishes nor applies saved settings.
    pub fn settings_source_pending(&self) -> Option<SettingsSourcePending> {
        let le = self.read_enrollment().ok().flatten()?;
        let s = crate::settings_cycle::load_source(&self.state, &le.group_id)?;
        s.push_once.is_none().then(|| SettingsSourcePending {
            since_unix_ms: s.since_unix_ms,
            folder: PathBuf::from(s.folder),
        })
    }

    /// Records the owner's choice. `KeepGroupSettings` makes the next pass apply the group's
    /// settings here (recovery copies kept) in a fresh epoch; `PushThisFolder` lets the next pass
    /// publish this folder's settings once. Nothing happens until that pass.
    pub fn resolve_settings_source(
        &mut self,
        choice: SettingsSourceChoice,
    ) -> Result<String, ServiceError> {
        let le = self.read_enrollment()?.ok_or(ServiceError::NotEnrolled)?;
        let gid = le.group_id.clone();
        let Some(mut s) = crate::settings_cycle::load_source(&self.state, &gid) else {
            return Err(ServiceError::Refused(
                "there is no settings choice waiting".into(),
            ));
        };
        if s.push_once.is_some() {
            return Err(ServiceError::Refused(
                "the settings choice was already made".into(),
            ));
        }
        match choice {
            SettingsSourceChoice::PushThisFolder => {
                s.push_once = Some(true);
                crate::settings_cycle::save_source(&self.state, &gid, &s).map_err(local)?;
                Ok("This folder's settings will be shared with the group on the next sync.".into())
            }
            SettingsSourceChoice::KeepGroupSettings => {
                let mut l = crate::settings_cycle::load_local(&self.state, &gid);
                let mut req = crate::settings_cycle::load_use_shared(&self.state, &gid);
                for u in &mut l.units {
                    u.authority_since = None;
                    if !req.contains(&u.unit) {
                        req.push(u.unit.clone());
                    }
                }
                crate::settings_cycle::save_use_shared(&self.state, &gid, &req).map_err(local)?;
                crate::settings_cycle::save_local(&self.state, &gid, &l).map_err(local)?;
                crate::settings_cycle::clear_source(&self.state, &gid).map_err(local)?;
                Ok("The group's settings will be applied here on the next sync; this folder's are kept as recovery copies.".into())
            }
        }
    }

    /// True when this computer decides settings for some add-on of the group.
    fn holds_settings_authority(&self, le: &LocalEnrollment, me: &LocalComputer) -> bool {
        use wow_sync_core::settings::policy_heads;
        let derived = derive(&self.plane.ledger, &le.group_id, &self.plane.members);
        let is_me = |c: &Option<ComputerId>, e: &Option<EnrollmentId>| {
            c.as_ref() == Some(&me.computer_id) && e.as_ref() == Some(&le.enrollment_id)
        };
        policy_heads(&self.plane.ledger, &derived).iter().any(|p| {
            p.master.as_ref().is_some_and(|m| {
                m.computer_id == me.computer_id && m.enrollment_id == le.enrollment_id
            }) || p
                .rules
                .iter()
                .any(|r| is_me(&r.computer_id, &r.enrollment_id))
        })
    }

    /// What this computer is set up with. Reads only; the provider may be unreachable, in which
    /// case the member list is empty.
    pub fn computer_info(&self) -> Result<ComputerInfo, ServiceError> {
        let le = self.read_enrollment()?.ok_or(ServiceError::NotEnrolled)?;
        let me = self.read_computer()?.ok_or(ServiceError::NotEnrolled)?;
        let mut info = ComputerInfo {
            wow_folder: self.cfg.install_root.clone(),
            variant_folder: self.cfg.variant_folder.clone(),
            variant_label: le.product.clone(),
            provider_folder: self.cfg.shared_root.clone(),
            group_id: le.group_id.to_string(),
            group_name: le.group_id.to_string(),
            computer_id: me.computer_id.to_string(),
            computer_name: me.display_name.clone(),
            members: Vec::new(),
        };
        let Ok(Some(p)) = provider_if_present(&self.cfg.shared_root) else {
            return Ok(info);
        };
        if let Some(g) = read_group(&p, &le.group_id) {
            info.group_name = g.display_name;
            info.variant_label = g.variant_label;
        }
        let derived = derive(&self.plane.ledger, &le.group_id, &self.plane.members);
        let mut members = Vec::new();
        for c in member_ids(&p, &le.group_id) {
            let rec = read_member(&p, &le.group_id, &c);
            let this = c == me.computer_id;
            let retired = rec.as_ref().is_some_and(|r| {
                r.retired == Some(true) || derived.barrier.retired(&r.enrollment_id) == Retired::Yes
            });
            members.push(MemberInfo {
                computer_id: c.to_string(),
                name: rec.map(|r| r.display_name).unwrap_or_else(|| c.to_string()),
                last_seen_unix_ms: last_published(&p, &le.group_id, &c),
                this_computer: this,
                retired,
            });
        }
        if !members.iter().any(|m| m.this_computer) {
            members.push(MemberInfo {
                computer_id: me.computer_id.to_string(),
                name: me.display_name.clone(),
                last_seen_unix_ms: None,
                this_computer: true,
                retired: false,
            });
        }
        members.sort_by(|a, b| {
            (!a.this_computer, a.name.to_lowercase())
                .cmp(&(!b.this_computer, b.name.to_lowercase()))
        });
        info.members = members;
        Ok(info)
    }

    /// The groups in `folder`; nothing is created or written.
    pub fn list_groups(&self, folder: &Path) -> Vec<GroupListing> {
        let current = self.read_enrollment().ok().flatten().map(|e| e.group_id);
        list_groups_in(folder, current.as_ref())
    }

    /// Whether `req` names a game folder of the enrolled variant. Reads only.
    pub fn check_wow_folder(&self, req: &WowFolderChange) -> WowFolderCheck {
        let Ok(Some(le)) = self.read_enrollment() else {
            return WowFolderCheck::Refused {
                reason: ServiceError::NotEnrolled.to_string(),
            };
        };
        match self.probe_wow_folder(req) {
            Ok((verdict, assessment)) => classify_wow_folder(&verdict, &assessment, &le),
            Err(reason) => WowFolderCheck::Refused { reason },
        }
    }

    /// Judges `req` as a separate view of the same computer; nothing is written.
    fn probe_wow_folder(
        &self,
        req: &WowFolderChange,
    ) -> Result<(VariantVerdict, LayoutAssessment), String> {
        let mut cfg = self.cfg.clone();
        cfg.install_root = req.install_root.clone();
        cfg.variant_folder = req.variant_folder.clone();
        let (idle, _) = crate::activity::ScriptedActivity::new(Activity::NotRunning);
        let probe = SliceService::with_activity(cfg, Box::new(idle)).map_err(|e| e.to_string())?;
        probe
            .judge(false)
            .map(|(v, a, _, _)| (v, a))
            .map_err(|e| e.to_string())
    }

    fn require_game_closed(&mut self) -> Result<(), ServiceError> {
        match self.activity.observe(&self.variant_dir()) {
            Activity::NotRunning => Ok(()),
            _ => Err(ServiceError::Refused(WOW_RUNNING.into())),
        }
    }

    /// Points this computer at another game folder of the same variant. The group, history and
    /// retirement standing stay; no add-on is moved or deleted. Returns the new configuration.
    pub fn change_wow_folder(
        &mut self,
        req: &WowFolderChange,
    ) -> Result<ServiceConfig, ServiceError> {
        self.require_game_closed()?;
        let mut le = self.read_enrollment()?.ok_or(ServiceError::NotEnrolled)?;
        let (verdict, assessment) = self.probe_wow_folder(req).map_err(ServiceError::Refused)?;
        let needs_guided = match classify_wow_folder(&verdict, &assessment, &le) {
            WowFolderCheck::Usable {
                needs_guided_confirmation,
                ..
            } => needs_guided_confirmation,
            WowFolderCheck::DifferentVariant { reason, .. }
            | WowFolderCheck::Refused { reason } => return Err(ServiceError::Refused(reason)),
        };
        if needs_guided {
            let guided = GuidedConfirmation {
                identity: req.identity_confirmed,
                scope: req.scope_confirmed,
                digest: req.digest.unwrap_or(Sha256([0; 32])),
            };
            let confirmed = reconfirm_variant(&verdict, &assessment, &guided, &le.validation)
                .map_err(|r| ServiceError::Refused(refuse_text(&r).0))?;
            Self::check_consent(ConsentAction::Reconfirm, &verdict, &assessment, &guided)?;
            le.validation = confirmed.validation().clone();
        }
        let target = req.install_root.join(&req.variant_folder);
        if !matches!(self.activity.observe(&target), Activity::NotRunning) {
            return Err(ServiceError::Refused(WOW_RUNNING.into()));
        }
        le.install_root = req.install_root.to_string_lossy().into_owned();
        let master_here = match self.read_computer() {
            Ok(Some(me)) => {
                crate::settings_cycle::load_local(&self.state, &le.group_id).consent
                    && self.holds_settings_authority(&le, &me)
            }
            _ => false,
        };
        // The block comes first: a failure after it only holds settings back.
        if master_here {
            let pending = crate::settings_cycle::SourceState {
                since_unix_ms: now_unix_ms() as u64,
                folder: req.install_root.to_string_lossy().into_owned(),
                push_once: None,
            };
            crate::settings_cycle::save_source(&self.state, &le.group_id, &pending)
                .map_err(local)?;
        }
        self.state
            .write_atomic("enrollment.json", &encode(&le))
            .map_err(local)?;
        self.cfg.install_root = req.install_root.clone();
        *self.last_scan.lock().unwrap_or_else(|e| e.into_inner()) = None;
        self.tree_cache.clear();
        let _ = self.state.append_audit("changed the game folder");
        crate::control::log_activity(
            &self.state,
            "wow-folder-changed",
            None,
            &format!("Game folder changed to {}", req.install_root.display()),
        );
        Ok(self.cfg.clone())
    }

    /// Whether this computer's group is in `folder`. Reads only.
    pub fn check_provider_folder(&self, folder: &Path) -> ProviderFolderCheck {
        let Ok(Some(le)) = self.read_enrollment() else {
            return ProviderFolderCheck::Problem {
                reason: ServiceError::NotEnrolled.to_string(),
            };
        };
        let Ok(Some(me)) = self.read_computer() else {
            return ProviderFolderCheck::Problem {
                reason: ServiceError::NotEnrolled.to_string(),
            };
        };
        let p = match provider_if_present(folder) {
            Err(reason) => return ProviderFolderCheck::Problem { reason },
            Ok(None) => {
                return ProviderFolderCheck::GroupMissing { others: Vec::new() };
            }
            Ok(Some(p)) => p,
        };
        let Some(g) = read_group(&p, &le.group_id) else {
            return ProviderFolderCheck::GroupMissing {
                others: list_groups_in(folder, None),
            };
        };
        if g.product != le.product {
            return ProviderFolderCheck::Problem {
                reason: "that group is for a different game version".into(),
            };
        }
        match read_member(&p, &le.group_id, &me.computer_id) {
            Some(m) if m.enrollment_id == le.enrollment_id => ProviderFolderCheck::SameGroup {
                members: member_ids(&p, &le.group_id).len(),
            },
            _ => ProviderFolderCheck::NotAMember,
        }
    }

    /// Carries on in the same group found in `folder`. Never creates a group. Returns the new
    /// configuration.
    pub fn change_provider_folder(&mut self, folder: &Path) -> Result<ServiceConfig, ServiceError> {
        match self.check_provider_folder(folder) {
            ProviderFolderCheck::SameGroup { .. } => {}
            ProviderFolderCheck::GroupMissing { .. } => {
                return Err(ServiceError::Refused(
                    "This computer's group is not in that folder. Nothing was changed.".into(),
                ))
            }
            ProviderFolderCheck::NotAMember => {
                return Err(ServiceError::Refused(
                    "The group is there, but this computer is not part of it. Nothing was changed."
                        .into(),
                ))
            }
            ProviderFolderCheck::Problem { reason } => return Err(ServiceError::Refused(reason)),
        }
        let mut le = self.read_enrollment()?.ok_or(ServiceError::NotEnrolled)?;
        let me = self.read_computer()?.ok_or(ServiceError::NotEnrolled)?;
        let p = ProviderRoot::open_or_create(folder).map_err(prov)?;
        // A state file this enrollment already published there must never be overwritten.
        let newest = p
            .list(&layout::state_dir(&le.group_id, &me.computer_id))
            .map_err(prov)?
            .iter()
            .filter_map(|e| layout::parse_state_name(&e.name))
            .filter(|(e, _)| *e == le.enrollment_id)
            .map(|(_, seq)| seq)
            .max();
        if let Some(n) = newest {
            le.next_seq = le.next_seq.max(n + 1);
        }
        le.shared_root = folder.to_string_lossy().into_owned();
        self.state
            .write_atomic("enrollment.json", &encode(&le))
            .map_err(local)?;
        self.cfg.shared_root = folder.to_path_buf();
        self.tree_cache.clear();
        self.seen_locally.clear();
        self.seen_seq.clear();
        let _ = self.state.append_audit("changed the Dropbox folder");
        crate::control::log_activity(
            &self.state,
            "provider-folder-changed",
            None,
            &format!("Dropbox folder changed to {}", folder.display()),
        );
        Ok(self.cfg.clone())
    }

    /// Leaves this group (a normal retirement) and enrolls into `req.target`, which must be in
    /// the current provider folder. Nothing changes if the target cannot be joined.
    pub fn switch_group(&mut self, req: &SwitchRequest) -> Result<GroupId, ServiceError> {
        self.require_game_closed()?;
        let le = self.read_enrollment()?.ok_or(ServiceError::NotEnrolled)?;
        let me = self.read_computer()?.ok_or(ServiceError::NotEnrolled)?;
        if req.target == le.group_id {
            return Err(ServiceError::Refused(
                "That is already this computer's group.".into(),
            ));
        }
        // Everything that can refuse the join is checked before anything is left.
        let provider = self.open_provider()?;
        let target = provider
            .read(&layout::group_record(&req.target), SMALL)
            .map_err(|_| ServiceError::Refused("That group is not in this Dropbox folder.".into()))
            .and_then(|b| {
                decode::<GroupRecord>(&b, SMALL as usize)
                    .map_err(|e| ServiceError::Provider(format!("group record: {e}")))
            })?;
        let (verdict, assessment, _s, _st) = self.judge(false)?;
        let guided = GuidedConfirmation {
            identity: req.identity_confirmed,
            scope: req.scope_confirmed,
            digest: req.digest.unwrap_or(Sha256([0; 32])),
        };
        let confirmed = confirm_enrolled(&verdict, &assessment, &le.validation)
            .or_else(|_| confirm_variant(&verdict, &assessment, Some(&guided)))
            .map_err(|r| ServiceError::Refused(refuse_text(&r).0))?;
        check_join(&confirmed, &target.product)
            .map_err(|e| ServiceError::Refused(e.to_string()))?;
        Self::check_consent(ConsentAction::Enroll, &verdict, &assessment, &guided)?;

        let own = EnrollmentRef {
            computer_id: me.computer_id.clone(),
            enrollment_id: le.enrollment_id.clone(),
        };
        match self.command(Command::Retire { subject: own }) {
            Ok(_) => {}
            Err(CommandError::NotAllowed) => {
                // Only a computer that already left may go on; anything else stays put.
                let w = self.observe_for_command(true)?;
                if w.standing != OwnStanding::Retired {
                    return Err(ServiceError::Refused(
                        "This computer could not leave its group right now. Nothing was changed."
                            .into(),
                    ));
                }
            }
            Err(e) => {
                return Err(ServiceError::Refused(format!(
                    "could not leave the group: {e:?}"
                )))
            }
        }
        self.archive_group_records(&le.group_id)?;
        self.state.remove("enrollment.json").map_err(local)?;
        self.plane = Plane::load(&self.state);
        self.tree_cache.clear();
        self.seen_locally.clear();
        self.seen_seq.clear();
        self.applied_here.clear();
        let _ = self
            .state
            .append_audit(&format!("left group {} to switch groups", le.group_id));
        crate::control::log_activity(
            &self.state,
            "group-left",
            None,
            &format!("Left group {}", le.group_id),
        );
        let joined = self.enroll(&EnrollRequest {
            join: JoinChoice::Existing(req.target.clone()),
            identity_confirmed: req.identity_confirmed,
            scope_confirmed: req.scope_confirmed,
            digest: req.digest,
            display_name: me.display_name,
        })?;
        crate::control::log_activity(
            &self.state,
            "group-joined",
            None,
            &format!("Joined group {joined}"),
        );
        Ok(joined)
    }

    /// Sets aside what the left group taught this computer, so the next group starts clean and
    /// nothing is deleted. History, the audit log and recovery copies stay where they are.
    fn archive_group_records(&self, left: &GroupId) -> Result<(), ServiceError> {
        let dir = self.state.path().to_path_buf();
        let names: Vec<String> = std::fs::read_dir(&dir)
            .map_err(|e| ServiceError::Local(e.to_string()))?
            .filter_map(|e| e.ok())
            .filter_map(|e| e.file_name().into_string().ok())
            .filter(|n| {
                n == "admission.json" || n == "pending-report.json" || n.starts_with("authority-")
            })
            .collect();
        for n in names {
            std::fs::rename(dir.join(&n), dir.join(format!("left-{left}-{n}")))
                .map_err(|e| ServiceError::Local(format!("{n}: {e}")))?;
        }
        Ok(())
    }
}

const WOW_RUNNING: &str =
    "WoW is running. Close the game first: this change would touch game files.";

fn provider_if_present(folder: &Path) -> Result<Option<ProviderRoot>, String> {
    if !folder.is_dir() {
        return Err("That folder does not exist.".into());
    }
    if !folder.join("WoWSync").is_dir() {
        return Ok(None);
    }
    ProviderRoot::open_or_create(folder)
        .map(Some)
        .map_err(|e| e.to_string())
}

fn read_group(p: &ProviderRoot, g: &GroupId) -> Option<GroupRecord> {
    let bytes = p.read(&layout::group_record(g), SMALL).ok()?;
    decode::<GroupRecord>(&bytes, SMALL as usize).ok()
}

fn read_member(p: &ProviderRoot, g: &GroupId, c: &ComputerId) -> Option<MemberRecord> {
    let bytes = p.read(&layout::member_record(g, c), SMALL).ok()?;
    decode::<MemberRecord>(&bytes, SMALL as usize).ok()
}

fn member_ids(p: &ProviderRoot, g: &GroupId) -> Vec<ComputerId> {
    p.list(&layout::members_dir(g))
        .map(|l| {
            l.into_iter()
                .filter(|e| e.is_dir)
                .filter_map(|e| ComputerId::parse(&e.name).ok())
                .collect()
        })
        .unwrap_or_default()
}

fn last_published(p: &ProviderRoot, g: &GroupId, c: &ComputerId) -> Option<i64> {
    p.list(&layout::state_dir(g, c))
        .ok()?
        .iter()
        .filter(|e| !e.is_dir && layout::parse_state_name(&e.name).is_some())
        .map(|e| (e.mtime_ns / 1_000_000) as i64)
        .max()
}

fn list_groups_in(folder: &Path, current: Option<&GroupId>) -> Vec<GroupListing> {
    let Ok(Some(p)) = provider_if_present(folder) else {
        return Vec::new();
    };
    let Ok(entries) = p.list("groups") else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for e in entries.into_iter().filter(|e| e.is_dir) {
        let Ok(id) = GroupId::parse(&e.name) else {
            continue;
        };
        let Some(g) = read_group(&p, &id) else {
            continue;
        };
        let members = member_ids(&p, &id)
            .iter()
            .filter(|c| read_member(&p, &id, c).is_some_and(|m| m.retired != Some(true)))
            .count();
        out.push(GroupListing {
            current: current == Some(&id),
            id,
            name: g.display_name,
            product: g.product,
            variant_label: g.variant_label,
            members,
        });
    }
    out.sort_by(|a, b| {
        (a.name.to_lowercase(), a.id.to_string()).cmp(&(b.name.to_lowercase(), b.id.to_string()))
    });
    out
}

fn classify_wow_folder(
    verdict: &VariantVerdict,
    assessment: &LayoutAssessment,
    le: &LocalEnrollment,
) -> WowFolderCheck {
    let (id, unfamiliar) = match verdict {
        VariantVerdict::Refused(r) => {
            return WowFolderCheck::Refused {
                reason: refuse_text(r).0,
            }
        }
        VariantVerdict::Recognized(i) => (i, false),
        VariantVerdict::Unfamiliar(i) => (i, true),
    };
    if le.product != id.product.as_str() || le.variant_folder != id.folder {
        return WowFolderCheck::DifferentVariant {
            variant_label: id.display_label(),
            reason: format!(
                "That is {}, not the game version this group syncs. Switch group to use it.",
                id.display_label()
            ),
        };
    }
    let LayoutAssessment::Supported {
        eligible,
        blocked,
        digest,
        ..
    } = assessment
    else {
        let LayoutAssessment::Unsupported(r) = assessment else {
            unreachable!()
        };
        return WowFolderCheck::Refused {
            reason: layout_text(r).0,
        };
    };
    let stale = match confirm_enrolled(verdict, assessment, &le.validation) {
        Ok(_) => false,
        Err(RefuseReason::StaleConfirmation | RefuseReason::ConfirmationRequired) => true,
        Err(r) => {
            return WowFolderCheck::Refused {
                reason: refuse_text(&r).0,
            }
        }
    };
    WowFolderCheck::Usable {
        variant_label: id.display_label(),
        // A client the app does not recognise is always confirmed again at its new location.
        needs_guided_confirmation: unfamiliar || stale,
        digest: Some(*digest),
        eligible: eligible.len(),
        blocked: blocked.len(),
    }
}
