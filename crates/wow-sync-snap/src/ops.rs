//! Commands: save, resolve, restore, undo, apply, retention, history, pruning.

use crate::desc::{Kind, Role, SnapshotDesc};
use crate::engine::{info_of, top_folder_count, Engine, Meta};
use crate::error::{io_at, Result, SnapError};
use crate::state::{self, BaseRef, VariantConfig};
use crate::status::*;
use crate::store::{Listed, Listing};
use crate::util::human_bytes;
use std::collections::HashSet;
use std::sync::atomic::Ordering;

fn pair(l: &Listing) -> (Option<Listed>, Option<Listed>) {
    let (a, s) = l.current();
    (a.cloned(), s.cloned())
}

impl Engine {
    pub fn save_addons(&mut self, folder: &str) -> Result<SaveReport> {
        let vc = self.vcfg(folder)?;
        self.operation("Saving add-ons", folder, |e| e.save_inner(&vc))
    }

    /// A conflict only stands while the group's current settings are the ones it was about.
    /// When a newer state has replaced them (for example another computer saved), the conflict
    /// is over: it is cleared and this computer's kept-aside copy stays in the history.
    pub(crate) fn reconcile_conflict(&mut self, vc: &VariantConfig, l: &Listing) -> Result<()> {
        let mut st = self.vstate(&vc.folder);
        let Some(c) = st.conflict.clone() else {
            return Ok(());
        };
        if l.newer_format || l.arriving {
            return Ok(());
        }
        let (cur_a, cur_s) = pair(l);
        if cur_a.is_none() {
            return Ok(());
        }
        // With no complete group settings there is nothing to choose between, and nothing the
        // person could answer: the conflict is over and this computer's copy stays in History.
        let mine_listed = l.find(Kind::Settings, &c.mine).is_some();
        if let Some(cur_s) = &cur_s {
            if cur_s.desc.id == c.theirs && mine_listed {
                return Ok(());
            }
        }
        st.conflict = None;
        self.set_vstate(&vc.folder, st)?;
        if mine_listed {
            self.mark_resolved(vc, &c.mine)?;
        }
        self.log("The settings conflict was overtaken by a newer group state; this computer's copy stays in the history");
        Ok(())
    }

    fn refuse_if_conflict(&mut self, vc: &VariantConfig, l: &Listing) -> Result<()> {
        self.reconcile_conflict(vc, l)?;
        if self.vstate(&vc.folder).conflict.is_some() {
            return Err(SnapError::NeedsChoice(
                crate::messages::CONFLICT_FIRST.into(),
            ));
        }
        Ok(())
    }

    fn save_inner(&mut self, vc: &VariantConfig) -> Result<SaveReport> {
        let l = self.list(vc)?;
        self.require_ready(vc, &l)?;
        self.recover_swaps(vc)?;
        self.refuse_if_conflict(vc, &l)?;
        self.settle_settings_before_save(vc, &l)?;
        let l = self.list(vc)?;
        let (cur_a, _) = pair(&l);
        let vs = self.vstate(&vc.folder);
        let (a_changed, ma) = self.changed(vc, Kind::Addons)?;
        if let Some(a) = &cur_a {
            let same = vs
                .addons_base
                .as_ref()
                .is_some_and(|b| b.archive == a.desc.archive);
            if same && !a_changed {
                return Err(SnapError::Refused(
                    "Nothing to save: the add-ons here are the same as the group's.".into(),
                ));
            }
        }
        let (s_dirty, ms) = self.changed(vc, Kind::Settings)?;
        if s_dirty {
            if let Some(lost) = self.settings_lost(vc, &l, &ms) {
                self.report_settings_lost(&vc.folder, lost);
                return Err(SnapError::NeedsChoice(
                    crate::messages::LOST_SAVE_REFUSED.into(),
                ));
            }
        }
        let base_snapshot: Option<SnapshotDesc> = vs
            .settings_base
            .as_ref()
            .and_then(|b| l.find(Kind::Settings, &b.id))
            .filter(|x| x.complete)
            .map(|x| x.desc.clone());
        let reuse: Option<SnapshotDesc> = if s_dirty { None } else { base_snapshot };

        let a_id = self.next_id(&l)?;
        let s_id = self.next_id(&l)?;
        let store = self.store(vc)?;
        // The archive is written beside the shared folder before anything is published; the
        // compressed size is not known yet, so half the raw size is the working estimate.
        let raw = ma.bytes() + if reuse.is_none() { ms.bytes() } else { 0 };
        self.require_space(&store.kind_dir(Kind::Addons), raw / 2, "saving add-ons")?;
        let s_info = if reuse.is_none() {
            Some(self.stage(vc, Kind::Settings, &s_id, &ms)?)
        } else {
            None
        };
        let a_info = match self.stage(vc, Kind::Addons, &a_id, &ma) {
            Ok(i) => i,
            Err(e) => {
                let _ = std::fs::remove_file(store.tmp_archive_path(Kind::Settings, &s_id));
                return Err(e);
            }
        };
        let a_desc = self.commit(vc, Kind::Addons, &a_id, &a_info, Meta::normal())?;
        let meta_s = Meta {
            parent: vs.settings_base.as_ref().map(|b| b.id.clone()),
            addons: Some(a_id.clone()),
            ..Meta::normal()
        };
        let s_desc = match (&s_info, &reuse) {
            (Some(i), _) => self.commit(vc, Kind::Settings, &s_id, i, meta_s)?,
            (None, Some(r)) => {
                let l2 = self.list(vc)?;
                self.publish_ref(vc, &l2, r, meta_s)?
            }
            (None, None) => unreachable!("settings were reused or staged"),
        };
        self.set_base(
            vc,
            Kind::Addons,
            Some(BaseRef {
                id: a_id.clone(),
                archive: a_id.clone(),
            }),
            Some(&ma),
        )?;
        self.set_base(
            vc,
            Kind::Settings,
            Some(BaseRef {
                id: s_desc.id.clone(),
                archive: s_desc.archive.clone(),
            }),
            Some(&ms),
        )?;
        let mut st = self.vstate(&vc.folder);
        st.last_saved = Some(a_id.clone());
        st.declined_addons = None;
        st.declined_settings = None;
        self.set_vstate(&vc.folder, st)?;
        self.log(format!(
            "Saved add-ons: {} folders, {} → {}",
            top_folder_count(&ma),
            human_bytes(a_desc.bytes),
            self.name_of(&a_desc)
        ));
        self.log(format!(
            "Saved settings with it → {}",
            self.name_of(&s_desc)
        ));
        self.prune(vc);
        Ok(SaveReport {
            addons_id: a_id,
            settings_id: Some(s_desc.id),
            folders: top_folder_count(&ma),
            files: a_desc.files,
            bytes: a_desc.bytes,
            archive_size: a_desc.size,
        })
    }

    /// Before a save: take the group's newer settings (same add-ons), or stop at a conflict.
    fn settle_settings_before_save(&mut self, vc: &VariantConfig, l: &Listing) -> Result<()> {
        let (a, s) = pair(l);
        let (Some(a), Some(s)) = (a, s) else {
            return Ok(());
        };
        let vs = self.vstate(&vc.folder);
        let a_same = vs
            .addons_base
            .as_ref()
            .is_some_and(|b| b.archive == a.desc.archive);
        let s_new = vs
            .settings_base
            .as_ref()
            .is_none_or(|b| b.archive != s.desc.archive);
        if !(a_same && s_new) {
            return Ok(());
        }
        let (dirty, m) = self.changed(vc, Kind::Settings)?;
        if dirty && m.files() > 0 && vs.settings_base.is_some() {
            self.record_settings_conflict(vc, l, &a, &s, &m)?;
            return Err(SnapError::NeedsChoice(crate::messages::KEEP_FIRST.into()));
        }
        self.apply(vc, l, None, Some(&s), false)
    }

    pub fn resolve_unsaved_addons(&mut self, folder: &str, choice: UnsavedChoice) -> Result<()> {
        match choice {
            UnsavedChoice::SaveMine => self.save_addons(folder).map(|_| ()),
            UnsavedChoice::UseShared => self.apply_current(folder),
        }
    }

    /// Applies the group's current state now (clears an undo's "do not apply again").
    pub fn apply_current(&mut self, folder: &str) -> Result<()> {
        let vc = self.vcfg(folder)?;
        self.operation("Applying the group's state", folder, |e| {
            let l = e.list(&vc)?;
            e.require_ready(&vc, &l)?;
            let mut st = e.vstate(&vc.folder);
            st.declined_addons = None;
            st.declined_settings = None;
            e.set_vstate(&vc.folder, st)?;
            e.apply_current_state(&vc, &l, true, true)
        })
    }

    /// Applies what differs from the base. `explicit` also re-applies over local changes.
    pub(crate) fn apply_current_state(
        &mut self,
        vc: &VariantConfig,
        l: &Listing,
        explicit: bool,
        preserve: bool,
    ) -> Result<()> {
        let (cur_a, cur_s) = pair(l);
        let Some(a) = cur_a else {
            return Ok(());
        };
        let vs = self.vstate(&vc.folder);
        let a_diff = vs
            .addons_base
            .as_ref()
            .is_none_or(|b| b.archive != a.desc.archive);
        let need_a = a_diff || (explicit && self.changed(vc, Kind::Addons)?.0);
        let mut need_s = match &cur_s {
            None => false,
            Some(s) => {
                let diff = vs
                    .settings_base
                    .as_ref()
                    .is_none_or(|b| b.archive != s.desc.archive);
                diff || (explicit && self.changed(vc, Kind::Settings)?.0)
            }
        };
        // Never replace settings that exist here with an empty snapshot unasked (F2).
        if need_s && !explicit {
            if let Some(s) = &cur_s {
                if s.desc.files == 0 && self.walk(vc, Kind::Settings)?.files() > 0 {
                    need_s = false;
                    self.vm_problem(&vc.folder, crate::messages::GROUP_SETTINGS_EMPTY);
                }
            }
        }
        if need_a || need_s {
            self.apply(
                vc,
                l,
                need_a.then_some(&a),
                if need_s { cur_s.as_ref() } else { None },
                preserve,
            )?;
        }
        // Same archive under a new id: only the record moves.
        let vs = self.vstate(&vc.folder);
        if vs
            .addons_base
            .as_ref()
            .is_some_and(|b| b.id != a.desc.id && b.archive == a.desc.archive)
        {
            self.set_base(
                vc,
                Kind::Addons,
                Some(BaseRef {
                    id: a.desc.id.clone(),
                    archive: a.desc.archive.clone(),
                }),
                None,
            )?;
        }
        if let Some(s) = &cur_s {
            let vs = self.vstate(&vc.folder);
            if vs
                .settings_base
                .as_ref()
                .is_some_and(|b| b.id != s.desc.id && b.archive == s.desc.archive)
            {
                self.set_base(
                    vc,
                    Kind::Settings,
                    Some(BaseRef {
                        id: s.desc.id.clone(),
                        archive: s.desc.archive.clone(),
                    }),
                    None,
                )?;
            }
        }
        Ok(())
    }

    // ---- settings conflict ----------------------------------------------------------------

    /// Keeps this computer's settings beside the group's (never current) and remembers the
    /// conflict. The person decides; nothing is overwritten.
    pub(crate) fn record_settings_conflict(
        &mut self,
        vc: &VariantConfig,
        l: &Listing,
        cur_a: &Listed,
        cur_s: &Listed,
        m: &crate::manifest::Manifest,
    ) -> Result<()> {
        let mut st = self.vstate(&vc.folder);
        if let Some(c) = &st.conflict {
            if c.theirs == cur_s.desc.id {
                return Ok(());
            }
            self.mark_resolved(vc, &c.mine.clone())?;
        }
        let d = self.publish_aside(
            vc,
            l,
            Role::Conflict,
            m,
            Some(cur_a.desc.id.clone()),
            Some(cur_s.desc.id.clone()),
        )?;
        st.conflict = Some(state::ConflictState {
            theirs: cur_s.desc.id.clone(),
            mine: d.id.clone(),
        });
        self.set_vstate(&vc.folder, st)?;
        self.log(format!(
            "Settings changed here and in the group: kept this computer's copy as {} and asked which to keep",
            self.name_of(&d)
        ));
        Ok(())
    }

    fn mark_resolved(&self, vc: &VariantConfig, id: &str) -> Result<()> {
        let store = self.store(vc)?;
        let l = store.list(self.now())?;
        if let Some(x) = l.find(Kind::Settings, id) {
            let mut d = x.desc.clone();
            d.resolved = true;
            store.write_desc(&d)?;
        }
        Ok(())
    }

    pub fn resolve_settings_conflict(&mut self, folder: &str, keep: Keep) -> Result<()> {
        let vc = self.vcfg(folder)?;
        self.operation("Resolving the settings conflict", folder, |e| {
            let l = e.list(&vc)?;
            e.require_ready(&vc, &l)?;
            e.recover_swaps(&vc)?;
            e.reconcile_conflict(&vc, &l)?;
            e.resolve_inner(&vc, &l, keep, false)
        })
    }

    /// The confirmed way to share settings that look lost (a deliberate large deletion):
    /// publishes this computer's settings exactly as they are, through a pending conflict if
    /// there is one. The previous group settings stay in History.
    pub fn share_settings_as_is(&mut self, folder: &str) -> Result<()> {
        let vc = self.vcfg(folder)?;
        self.operation("Sharing this computer's settings", folder, |e| {
            let l = e.list(&vc)?;
            e.require_ready(&vc, &l)?;
            e.recover_swaps(&vc)?;
            e.reconcile_conflict(&vc, &l)?;
            if e.vstate(&vc.folder).conflict.is_some() {
                return e.resolve_inner(&vc, &l, Keep::Mine, true);
            }
            let (cur_a, _) = pair(&l);
            let Some(a) = cur_a else {
                return Err(SnapError::Incomplete(
                    "The group's current state is not available yet.".into(),
                ));
            };
            if !e.changed(&vc, Kind::Settings)?.0 {
                return Err(SnapError::Refused(
                    "These settings are already the group's.".into(),
                ));
            }
            e.publish_settings_with(&vc, &l, &a, true)?;
            Ok(())
        })
    }

    fn resolve_inner(
        &mut self,
        vc: &VariantConfig,
        l: &Listing,
        keep: Keep,
        allow_lost: bool,
    ) -> Result<()> {
        let vc = vc.clone();
        let l = l.clone();
        let e = self;
        {
            let st = e.vstate(&vc.folder);
            let Some(conf) = st.conflict.clone() else {
                return Err(SnapError::Refused("There is no settings conflict.".into()));
            };
            let (cur_a, cur_s) = pair(&l);
            let (Some(a), Some(s)) = (cur_a, cur_s) else {
                return Err(SnapError::Incomplete(
                    "The group's current state is not available yet.".into(),
                ));
            };
            // The add-ons the group's settings go with must be here before either choice;
            // otherwise the settings would be recorded against add-ons this computer does not have.
            let a_differs = st
                .addons_base
                .as_ref()
                .is_none_or(|b| b.archive != a.desc.archive);
            if a_differs && e.changed(&vc, Kind::Addons)?.0 {
                return Err(SnapError::NeedsChoice(
                    crate::messages::ADDONS_NOT_SAVED.into(),
                ));
            }
            match keep {
                Keep::Mine => {
                    if !allow_lost {
                        let m = e.walk(&vc, Kind::Settings)?;
                        if let Some(lost) = e.settings_lost(&vc, &l, &m) {
                            e.report_settings_lost(&vc.folder, lost);
                            return Err(SnapError::NeedsChoice(
                                crate::messages::LOST_SHARE_REFUSED.into(),
                            ));
                        }
                    }
                    if a_differs {
                        e.apply(&vc, &l, Some(&a), None, false)?;
                    }
                    let l = e.list(&vc)?;
                    let m = e.walk(&vc, Kind::Settings)?;
                    let d = e.publish_new(
                        &vc,
                        &l,
                        Kind::Settings,
                        &m,
                        Meta {
                            parent: Some(s.desc.id.clone()),
                            addons: Some(a.desc.id.clone()),
                            ..Meta::normal()
                        },
                    )?;
                    e.set_base(
                        &vc,
                        Kind::Settings,
                        Some(BaseRef {
                            id: d.id.clone(),
                            archive: d.archive.clone(),
                        }),
                        Some(&m),
                    )?;
                    e.log(format!(
                        "Kept this computer's settings as the group's → {}",
                        e.name_of(&d)
                    ));
                }
                Keep::Theirs => {
                    let mut st = e.vstate(&vc.folder);
                    st.declined_addons = None;
                    st.declined_settings = None;
                    e.set_vstate(&vc.folder, st)?;
                    e.apply(&vc, &l, a_differs.then_some(&a), Some(&s), false)?;
                    e.log("Took the group's settings; this computer's are kept in a local backup");
                }
            }
            e.mark_resolved(&vc, &conf.mine)?;
            let mut st = e.vstate(&vc.folder);
            st.conflict = None;
            e.set_vstate(&vc.folder, st)?;
            e.prune(&vc);
            Ok(())
        }
    }

    // ---- restore ----------------------------------------------------------------------------

    pub fn restore(&mut self, folder: &str, settings_id: &str) -> Result<()> {
        let vc = self.vcfg(folder)?;
        self.operation("Restoring a snapshot", folder, |e| {
            e.restore_inner(&vc, settings_id)
        })
    }

    fn restore_inner(&mut self, vc: &VariantConfig, settings_id: &str) -> Result<()> {
        let l = self.list(vc)?;
        self.require_ready(vc, &l)?;
        self.recover_swaps(vc)?;
        self.refuse_if_conflict(vc, &l)?;
        let target = l
            .find(Kind::Settings, settings_id)
            .filter(|x| x.complete)
            .cloned()
            .ok_or_else(|| {
                SnapError::NotFound("That settings snapshot is not available.".into())
            })?;
        let (cur_a, cur_s) = pair(&l);
        let cur_a =
            cur_a.ok_or_else(|| SnapError::Refused("The group has no snapshot yet.".into()))?;
        if cur_s.as_ref().is_some_and(|c| c.desc.id == target.desc.id) {
            return Err(SnapError::Refused(
                "That is already the group's current state.".into(),
            ));
        }
        let link = match target.desc.addons.as_deref() {
            Some(id) => l
                .find(Kind::Addons, id)
                .filter(|x| x.complete)
                .cloned()
                .ok_or_else(|| {
                    SnapError::Refused(
                        "The add-ons that went with those settings are no longer kept.".into(),
                    )
                })?,
            None => cur_a.clone(),
        };

        // Keep unshared settings before anything is replaced.
        let (dirty, m) = self.changed(vc, Kind::Settings)?;
        if dirty && m.files() > 0 {
            let base_a = self.vstate(&vc.folder).addons_base.map(|b| b.id);
            self.publish_aside(vc, &l, Role::Preserved, &m, base_a, None)?;
        }

        let l = self.list(vc)?;
        let a_new_id = if link.desc.archive == cur_a.desc.archive {
            cur_a.desc.id.clone()
        } else {
            let d = self.publish_ref(
                vc,
                &l,
                &link.desc,
                Meta {
                    restore_of: Some(link.desc.id.clone()),
                    ..Meta::normal()
                },
            )?;
            d.id
        };
        let l = self.list(vc)?;
        let d = self.publish_ref(
            vc,
            &l,
            &target.desc,
            Meta {
                addons: Some(a_new_id),
                restore_of: Some(target.desc.id.clone()),
                restored_over: cur_s.as_ref().map(|c| c.desc.id.clone()),
                ..Meta::normal()
            },
        )?;
        let mut st = self.vstate(&vc.folder);
        st.declined_addons = None;
        st.declined_settings = None;
        self.set_vstate(&vc.folder, st)?;
        self.log(format!(
            "Restored the state of {} as {}",
            self.name_of(&target.desc),
            self.name_of(&d)
        ));
        let l = self.list(vc)?;
        self.apply_current_state(vc, &l, true, false)?;
        self.prune(vc);
        Ok(())
    }

    pub fn undo_restore(&mut self, folder: &str) -> Result<()> {
        let vc = self.vcfg(folder)?;
        let l = self.list(&vc)?;
        let (_, s) = pair(&l);
        let over = s
            .and_then(|s| s.desc.restored_over)
            .ok_or_else(|| SnapError::Refused("The newest change was not a restore.".into()))?;
        self.restore(folder, &over)
    }

    // ---- undo last sync --------------------------------------------------------------------

    pub fn undo_last_sync(&mut self, folder: &str) -> Result<()> {
        let vc = self.vcfg(folder)?;
        self.operation("Undoing the last sync", folder, |e| e.undo_sync_inner(&vc))
    }

    fn undo_sync_inner(&mut self, vc: &VariantConfig) -> Result<()> {
        self.guard_active()?;
        self.require_closed(vc)?;
        let st = self.vstate(&vc.folder);
        let Some(last) = st.backups.last().cloned() else {
            return Err(SnapError::Refused("There is nothing to undo.".into()));
        };
        let ops: Vec<_> = st
            .backups
            .iter()
            .filter(|b| b.op == last.op)
            .cloned()
            .collect();
        let l = self.list(vc)?;
        let (cur_a, cur_s) = pair(&l);
        let new_op = format!(
            "{}-{}",
            crate::util::compact_utc(self.now() / 1000),
            crate::util::random_hex(2)
        );
        let backups = vc.work_dir().join("backups");
        std::fs::create_dir_all(&backups).map_err(|e| io_at(&backups, &e))?;
        self.recover_swaps(vc)?;
        let entries: Vec<state::SwapEntry> = ops
            .iter()
            .map(|b| {
                let live_manifest = state::manifest_path(&self.state_dir, &vc.folder, b.kind);
                let saved_manifest =
                    state::backup_manifest_path(&self.state_dir, &vc.folder, &new_op, b.kind);
                let _ = std::fs::copy(&live_manifest, &saved_manifest);
                state::SwapEntry {
                    kind: b.kind,
                    live: vc.live_dir(b.kind),
                    displaced: backups.join(format!("{new_op}-{}", b.kind.dir())),
                    source: backups.join(format!("{}-{}", b.op, b.kind.dir())),
                    had_live: true,
                    live_manifest,
                    saved_manifest,
                    expected_manifest: None,
                }
            })
            .collect();
        let journal = state::SwapJournal {
            op: new_op.clone(),
            undo: true,
            entries,
            targets: Vec::new(),
        };
        if let Err(e) = self.undo_swap(vc, &journal) {
            if !self.crashed {
                if self.rollback_swap(vc, &journal).is_ok() {
                    state::remove_swap_journal(&self.state_dir, &vc.folder);
                }
                return Err(e);
            }
            return Err(e);
        }
        let mut st = self.vstate(&vc.folder);
        let now = self.now();
        for b in &ops {
            let kind = b.kind;
            let current_base = match kind {
                Kind::Addons => st.addons_base.clone(),
                Kind::Settings => st.settings_base.clone(),
            };
            let live_m = state::manifest_path(&self.state_dir, &vc.folder, kind);
            let bk_m = state::backup_manifest_path(&self.state_dir, &vc.folder, &b.op, kind);
            if std::fs::copy(&bk_m, &live_m).is_err() {
                let m = self.walk(vc, kind)?;
                self.save_manifest(vc, kind, &m)?;
            }
            match kind {
                Kind::Addons => {
                    st.addons_base = b.prev_base.clone();
                    st.declined_addons = cur_a.as_ref().map(|a| a.desc.archive.clone());
                }
                Kind::Settings => {
                    st.settings_base = b.prev_base.clone();
                    st.declined_settings = cur_s.as_ref().map(|s| s.desc.id.clone());
                }
            }
            st.backups.retain(|x| !(x.op == b.op && x.kind == kind));
            st.backups.push(crate::state::Backup {
                op: new_op.clone(),
                kind,
                unix_ms: now,
                prev_base: current_base,
            });
        }
        self.trim_backups(vc, &mut st);
        self.crash_point()?;
        self.set_vstate(&vc.folder, st)?;
        self.crash_point()?;
        state::remove_swap_journal(&self.state_dir, &vc.folder);
        for b in &ops {
            let _ = std::fs::remove_file(state::backup_manifest_path(
                &self.state_dir,
                &vc.folder,
                &b.op,
                b.kind,
            ));
        }
        self.log("Undid the last sync: the previous state is back; the group's state will not be applied again until it changes");
        Ok(())
    }

    /// The renames of an undo: the live folders become the new backups and the old backups
    /// become live again. The journal is written first so a crash is recovered.
    fn undo_swap(&mut self, vc: &VariantConfig, j: &state::SwapJournal) -> Result<()> {
        self.ensure_alive()?;
        state::save_swap_journal(&self.state_dir, &vc.folder, j)?;
        self.crash_point()?;
        for en in &j.entries {
            std::fs::rename(&en.live, &en.displaced).map_err(|e| io_at(&en.live, &e))?;
            self.crash_point()?;
            std::fs::rename(&en.source, &en.live).map_err(|e| io_at(&en.live, &e))?;
            self.crash_point()?;
        }
        Ok(())
    }

    // ---- retention --------------------------------------------------------------------------

    pub fn set_retention(&mut self, addons: usize, settings: usize) -> Result<()> {
        if addons < 1 || settings < 1 {
            return Err(SnapError::RetentionTooLow);
        }
        let mut c = self.cfg()?.clone();
        c.retention_addons = addons;
        c.retention_settings = settings;
        state::save_config(&self.state_dir, &c)?;
        let variants = c.variants.clone();
        self.cfg = Some(c);
        for vc in &variants {
            self.prune(vc);
        }
        Ok(())
    }

    /// Deletes snapshots beyond retention, oldest first, keeping everything something kept
    /// depends on. Only after a successful publish; only complete snapshots; never when a newer
    /// app's data is present or something is still arriving.
    pub(crate) fn prune(&mut self, vc: &VariantConfig) {
        let Ok(cfg) = self.cfg() else { return };
        let (na, ns) = (cfg.retention_addons.max(1), cfg.retention_settings.max(1));
        let Ok(store) = self.store(vc) else { return };
        let Ok(l) = store.list(self.now()) else {
            return;
        };
        if l.newer_format || l.arriving {
            return;
        }
        let (cur_a, cur_s) = l.current();
        let newest_n = |v: &[Listed], n: usize| -> HashSet<String> {
            v.iter()
                .rev()
                .filter(|x| x.complete && !x.desc.unresolved_conflict())
                .take(n)
                .map(|x| x.desc.id.clone())
                .collect()
        };
        let mut keep_s = newest_n(&l.settings, ns);
        let mut keep_a = newest_n(&l.addons, na);
        if let Some(a) = cur_a {
            keep_a.insert(a.desc.id.clone());
        }
        if let Some(s) = cur_s {
            keep_s.insert(s.desc.id.clone());
            if let Some(p) = &s.desc.restored_over {
                keep_s.insert(p.clone());
            }
        }
        for s in &l.settings {
            if s.desc.unresolved_conflict() {
                keep_s.insert(s.desc.id.clone());
                if let Some(w) = &s.desc.conflict_with {
                    keep_s.insert(w.clone());
                }
            }
        }
        let now = self.now();
        for (list, keep) in [(&l.settings, &mut keep_s), (&l.addons, &mut keep_a)] {
            for x in list.iter() {
                if x.desc
                    .referenced_unix_ms
                    .is_some_and(|t| now - t < crate::store::INFLIGHT_MS)
                {
                    keep.insert(x.desc.id.clone());
                }
            }
        }
        for s in &l.settings {
            if keep_s.contains(&s.desc.id) {
                if let Some(a) = &s.desc.addons {
                    keep_a.insert(a.clone());
                }
            }
        }
        let mut deleted = 0;
        for (kind, list, keep) in [
            (Kind::Settings, &l.settings, &keep_s),
            (Kind::Addons, &l.addons, &keep_a),
        ] {
            let gone: Vec<&Listed> = list
                .iter()
                .filter(|x| {
                    x.complete
                        && !keep.contains(&x.desc.id)
                        && !x
                            .desc
                            .referenced_unix_ms
                            .is_some_and(|t| self.now() - t < crate::store::INFLIGHT_MS)
                })
                .collect();
            if gone.is_empty() {
                continue;
            }
            let still: HashSet<&str> = list
                .iter()
                .filter(|x| !gone.iter().any(|g| g.desc.id == x.desc.id))
                .map(|x| x.desc.archive.as_str())
                .collect();
            for g in gone {
                if store.delete_desc(kind, &g.desc.id).is_err() {
                    continue;
                }
                deleted += 1;
                if !still.contains(g.desc.archive.as_str()) {
                    let _ = store.delete_archive(kind, &g.desc.archive);
                }
            }
        }
        if deleted > 0 {
            self.log(format!(
                "Removed {deleted} old snapshots beyond the kept number"
            ));
        }
    }

    // ---- history ------------------------------------------------------------------------------

    pub fn history(&self, folder: &str, kind: Kind) -> Result<Vec<HistoryEntry>> {
        let vc = self.vcfg(folder)?;
        let l = self.list(&vc)?;
        let (cur_a, cur_s) = l.current();
        let vs = self.vstate(folder);
        let linked: HashSet<&str> = l
            .settings
            .iter()
            .filter_map(|s| s.desc.addons.as_deref())
            .collect();
        let cur_id = match kind {
            Kind::Addons => cur_a.map(|x| x.desc.id.clone()),
            Kind::Settings => cur_s.map(|x| x.desc.id.clone()),
        };
        let base_id = match kind {
            Kind::Addons => vs.addons_base.as_ref().map(|b| b.id.clone()),
            Kind::Settings => vs.settings_base.as_ref().map(|b| b.id.clone()),
        };
        let (na, ns) = self
            .cfg()
            .map(|c| (c.retention_addons.max(1), c.retention_settings.max(1)))
            .unwrap_or((3, 5));
        let n = if kind == Kind::Addons { na } else { ns };
        // The newest `n` ordinary snapshots are within the kept count; anything else kept shows why.
        let within: HashSet<&str> = l
            .of(kind)
            .iter()
            .rev()
            .filter(|x| x.complete && !x.desc.unresolved_conflict())
            .take(n)
            .map(|x| x.desc.id.as_str())
            .collect();
        let conflict_targets: HashSet<&str> = l
            .settings
            .iter()
            .filter(|s| s.desc.unresolved_conflict())
            .filter_map(|s| s.desc.conflict_with.as_deref())
            .collect();
        let over_current: Option<&str> = cur_s.and_then(|s| s.desc.restored_over.as_deref());
        let now = self.now();
        let mut out: Vec<HistoryEntry> =
            l.of(kind)
                .iter()
                .filter(|x| x.complete)
                .map(|x| {
                    let id = x.desc.id.as_str();
                    let is_current = cur_id.as_deref() == Some(id);
                    let link_missing = x
                        .desc
                        .addons
                        .as_deref()
                        .is_none_or(|a| !l.find(Kind::Addons, a).is_some_and(|y| y.complete));
                    let kept_reason = if x.desc.role == Role::Preserved && link_missing {
                        Some(format!(
                            "kept from {}, add-ons no longer available",
                            x.desc.computer_name
                        ))
                    } else if x.desc.role == Role::Preserved {
                        Some(format!(
                            "kept from {} before a newer save replaced it",
                            x.desc.computer_name
                        ))
                    } else if is_current || within.contains(id) {
                        None
                    } else if x.desc.unresolved_conflict() {
                        Some("kept until you choose between the two settings".to_string())
                    } else if conflict_targets.contains(id) {
                        Some("kept: an unresolved conflict is about it".to_string())
                    } else if kind == Kind::Addons && linked.contains(id) {
                        Some("kept: settings that are kept go with it".to_string())
                    } else if over_current == Some(id) {
                        Some("kept: the settings before the latest restore".to_string())
                    } else if x
                        .desc
                        .referenced_unix_ms
                        .is_some_and(|t| now - t < crate::store::INFLIGHT_MS)
                    {
                        Some("kept for now: a newer snapshot refers to it".to_string())
                    } else {
                        Some("kept beyond the usual number".to_string())
                    };
                    HistoryEntry {
                        info: info_of(&x.desc),
                        linked_addons: x.desc.addons.clone(),
                        linked_info: x
                            .desc
                            .addons
                            .as_deref()
                            .and_then(|a| l.find(Kind::Addons, a))
                            .map(|y| info_of(&y.desc)),
                        restore_of: x.desc.restore_of.clone(),
                        protected_by_link: kind == Kind::Addons && linked.contains(id),
                        conflict: x.desc.unresolved_conflict(),
                        is_current,
                        is_base: base_id.as_deref() == Some(id),
                        restorable: kind == Kind::Settings
                            && x.desc.addons.as_deref().is_none_or(|a| {
                                l.find(Kind::Addons, a).is_some_and(|y| y.complete)
                            }),
                        kept_reason,
                    }
                })
                .collect();
        out.reverse();
        Ok(out)
    }

    pub fn cancel(&self) {
        self.hub.cancel.store(true, Ordering::Relaxed);
    }
}
