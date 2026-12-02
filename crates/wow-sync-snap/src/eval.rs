//! The periodic evaluation: look at the game, the shared folder and the live folders cheaply,
//! decide what (if anything) to do, and keep the status current. A quiet pass reads directory
//! listings and file sizes only, writes nothing, and leaves the status untouched.

use crate::desc::{parse_id, Kind, Role};
use crate::engine::{info_of, Engine, RETRY_AFTER_MS};
use crate::error::{Result, SnapError};
use crate::state::VariantConfig;
use crate::status::*;
use crate::store::{Listed, Listing, INFLIGHT_MS};
use crate::util::{read_bounded, write_atomic};
use crate::variant;
use serde::{Deserialize, Serialize};
use std::sync::atomic::Ordering;

pub const STALE_MS: i64 = 3 * 60 * 60 * 1000;
pub const HEARTBEAT_MS: i64 = 60 * 60 * 1000;
const PEER_LIMIT: u64 = 256 * 1024;

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct PeerVariant {
    #[serde(default)]
    pub product: String,
    pub addons_base: Option<String>,
    pub settings_base: Option<String>,
    pub state: String,
}

/// `computers\<key>.json`: what one computer reports about itself.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct PeerFile {
    pub format: u32,
    pub key: String,
    pub name: String,
    pub enrolled_unix_ms: i64,
    pub updated_unix_ms: i64,
    pub variants: std::collections::BTreeMap<String, PeerVariant>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct RemovedMarker {
    pub removed_unix_ms: i64,
    pub name: String,
}

pub fn peer_path(group_dir: &std::path::Path, key: &str) -> std::path::PathBuf {
    crate::layout::computers_dir(group_dir).join(format!("{key}.json"))
}

pub fn removed_path(group_dir: &std::path::Path, key: &str) -> std::path::PathBuf {
    crate::layout::computers_dir(group_dir).join(format!("{key}.removed.json"))
}

/// All computers of a group with a status file: (file, removed marker if any).
pub fn read_peers(group_dir: &std::path::Path) -> Vec<(PeerFile, Option<RemovedMarker>)> {
    let dir = crate::layout::computers_dir(group_dir);
    let Ok(rd) = std::fs::read_dir(&dir) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for e in rd.flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        if name.ends_with(".removed.json") || !name.ends_with(".json") {
            continue;
        }
        let Ok(Some(b)) = read_bounded(&e.path(), PEER_LIMIT) else {
            continue;
        };
        let Ok(p) = serde_json::from_slice::<PeerFile>(&b) else {
            continue;
        };
        let rm = read_bounded(&removed_path(group_dir, &p.key), PEER_LIMIT)
            .ok()
            .flatten()
            .and_then(|b| serde_json::from_slice::<RemovedMarker>(&b).ok())
            .filter(|m| m.removed_unix_ms >= p.enrolled_unix_ms);
        out.push((p, rm));
    }
    out.sort_by(|a, b| a.0.name.cmp(&b.0.name));
    out
}

fn pair(l: &Listing) -> (Option<Listed>, Option<Listed>) {
    let (a, s) = l.current();
    (a.cloned(), s.cloned())
}

/// The problem line for lost settings; names both ways out.
pub fn lost_text(l: &SettingsLost) -> String {
    format!(
        "Your settings folder is missing or nearly empty ({} files here, it had {}), so it was not shared. Choose Apply the group's settings to bring yours back, or Share this computer's settings as they are to remove those files for every computer.",
        l.now, l.was
    )
}

impl Engine {
    /// Makes the next `tick` look at everything and try again after a failure.
    pub fn check_now(&mut self) {
        for c in self.cache.values_mut() {
            c.dirty = true;
            c.fail = None;
        }
    }

    pub(crate) fn refresh_removed(&mut self) {
        let Some(c) = &self.cfg else { return };
        let p = removed_path(&c.group_dir(), &c.computer_key);
        self.removed = read_bounded(&p, PEER_LIMIT)
            .ok()
            .flatten()
            .and_then(|b| serde_json::from_slice::<RemovedMarker>(&b).ok())
            .is_some_and(|m| m.removed_unix_ms >= c.enrolled_unix_ms);
    }

    /// One evaluation of every game version.
    pub fn tick(&mut self) {
        if self.crashed || self.hub.stopping.load(Ordering::Relaxed) {
            return;
        }
        let Some(cfg) = &self.cfg else { return };
        let vcs = cfg.variants.clone();
        self.refresh_removed();
        for vc in &vcs {
            let t0 = std::time::Instant::now();
            let (full0, ops0) = (
                self.full_checks,
                self.hub.ops_started.load(Ordering::Relaxed),
            );
            let r = self.eval_variant(vc);
            if self.hub.dev_timing.load(Ordering::Relaxed)
                && self.full_checks != full0
                && self.hub.ops_started.load(Ordering::Relaxed) == ops0
            {
                self.log(format!(
                    "dev: quiet check of {} took {} ms",
                    vc.label,
                    t0.elapsed().as_millis()
                ));
            }
            if let Err(e) = r {
                let msg = e.to_string();
                let v = self
                    .views
                    .entry(vc.folder.clone())
                    .or_insert_with(|| VariantStatus {
                        variant: vc.folder.clone(),
                        label: vc.label.clone(),
                        product: vc.product.clone(),
                        ..Default::default()
                    });
                v.headline = msg.clone();
                v.last_error = Some(msg);
            }
        }
        self.write_status_file();
        self.publish_status();
    }

    fn vm(&mut self, folder: &str) -> &mut VariantStatus {
        self.views.entry(folder.to_string()).or_default()
    }

    pub(crate) fn vm_problem(&mut self, folder: &str, why: &str) {
        self.vm(folder).problem = Some(why.to_string());
    }

    /// Whether the live settings look lost rather than changed on purpose: the folder is gone,
    /// or empty, or holds under half of what this computer last synced from a sizeable set.
    pub(crate) fn settings_lost(
        &self,
        vc: &VariantConfig,
        l: &Listing,
        now_m: &crate::manifest::Manifest,
    ) -> Option<SettingsLost> {
        let vs = self.vstate(&vc.folder);
        vs.settings_base.as_ref()?;
        let base = crate::manifest::load(&crate::state::manifest_path(
            &self.state_dir,
            &vc.folder,
            Kind::Settings,
        ))
        .ok()
        .flatten()?;
        let (was, is) = (base.files(), now_m.files());
        let gone = !vc.settings_dir().is_dir();
        if was > 0 && (gone || is == 0 || (was >= 10 && is * 2 < was)) {
            let group = pair(l).1.map_or(was, |s| s.desc.files);
            Some(SettingsLost {
                was,
                now: is,
                group,
            })
        } else {
            None
        }
    }

    /// Shows the lost-settings problem with its two explicit ways out.
    pub(crate) fn report_settings_lost(&mut self, folder: &str, lost: SettingsLost) {
        let v = self.vm(folder);
        v.settings_lost = Some(lost);
        if v.problem.is_none() {
            v.problem = Some(lost_text(&lost));
        }
    }

    fn eval_variant(&mut self, vc: &VariantConfig) -> Result<()> {
        let folder = vc.folder.clone();
        let now = self.now();
        let idle_ms = self.idle_ms;
        let wow = self.gate.state(&vc.dir());
        let store = self.store(vc)?;
        let sig = store.signature();
        let known = self.views.contains_key(&folder);
        {
            let c = self.cache.entry(folder.clone()).or_default();
            let full = c.dirty
                || c.sig != sig
                || c.wow.as_ref() != Some(&wow)
                || now - c.last_full_ms >= idle_ms
                || !known;
            if !full {
                return Ok(());
            }
        }
        let fail_key = format!("{sig}|{wow:?}");
        self.full_checks += 1;
        let backoff = self
            .cache
            .get(&folder)
            .and_then(|c| c.fail.clone())
            .filter(|(t, k, _)| k == &fail_key && now - t < RETRY_AFTER_MS);
        let vs0 = self.vstate(&folder);
        let mut view = VariantStatus {
            variant: folder.clone(),
            label: vc.label.clone(),
            product: vc.product.clone(),
            can_undo_sync: !vs0.backups.is_empty(),
            last_error: backoff.as_ref().map(|(_, _, m)| m.clone()),
            activity: Activity::Idle,
            ..Default::default()
        };
        {
            let c = self.cache.entry(folder.clone()).or_default();
            c.sig = sig.clone();
            c.wow = Some(wow.clone());
            c.last_full_ms = now;
            c.dirty = false;
        }
        if self.removed {
            view.headline = "This computer was removed from the group.".into();
            self.views.insert(folder, view);
            return Ok(());
        }
        if wow.closed() {
            if let Err(e) = self.recover_swaps(vc) {
                view.last_error = Some(e.to_string());
                view.headline = e.to_string();
                self.views.insert(folder, view);
                return Ok(());
            }
        } else if crate::state::swap_journal_path(&self.state_dir, &folder).exists() {
            view.waiting_for_wow = true;
            view.headline =
                "An update was interrupted; waiting for WoW to close to finish it.".into();
            self.views.insert(folder, view);
            return Ok(());
        }
        let verdict = variant::verdict(&vc.install_root, &vc.folder);
        if let Err(r) = variant::confirm_enrolled(&verdict, &vc.validation) {
            view.last_error = Some(variant::refuse_text(&r));
            view.headline = variant::refuse_text(&r);
            self.views.insert(folder, view);
            return Ok(());
        }
        let l = store.list(now)?;
        let own_key = self
            .cfg
            .as_ref()
            .map(|c| c.computer_key.clone())
            .unwrap_or_default();
        if store.clean_tmps(now, &own_key) > 0 {
            self.log("Removed an unfinished upload left by an earlier run");
        }
        self.reconcile_conflict(vc, &l)?;
        view.needs_app_update = l.newer_format;
        view.waiting_for_dropbox = l.arriving;
        view.warnings = l.warnings.clone();
        let (cur_a, cur_s) = pair(&l);
        view.no_snapshot_yet = cur_a.is_none();
        view.current_addons = cur_a.as_ref().map(|x| info_of(&x.desc));
        view.current_settings = cur_s.as_ref().map(|x| info_of(&x.desc));

        let (a_changed, _) = self.changed(vc, Kind::Addons)?;
        let wow_closed = wow.closed();
        let s_changed = self.changed(vc, Kind::Settings)?.0;
        {
            let c = self.cache.entry(folder.clone()).or_default();
            c.a_changed = a_changed;
            c.s_changed = s_changed;
        }
        self.views.insert(folder.clone(), view);

        if !l.newer_format && !l.arriving && backoff.is_none() {
            if let Some(a) = &cur_a {
                let r = self.decide(vc, &l, a, cur_s.as_ref(), a_changed, s_changed, wow_closed);
                if let Err(e) = r {
                    self.vm(&folder).last_error = Some(e.to_string());
                    if !matches!(e, crate::error::SnapError::Cancelled) {
                        let msg = e.to_string();
                        self.cache.entry(folder.clone()).or_default().fail =
                            Some((now, fail_key, msg));
                    }
                }
            }
        }
        self.finish_view(vc, &l, now, a_changed, s_changed);
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    fn decide(
        &mut self,
        vc: &VariantConfig,
        l: &Listing,
        a: &Listed,
        s: Option<&Listed>,
        a_changed: bool,
        s_changed: bool,
        wow_closed: bool,
    ) -> Result<()> {
        let folder = vc.folder.clone();
        let vs = self.vstate(&folder);
        if let (Some(conf), Some(s)) = (&vs.conflict, s) {
            if conf.theirs == s.desc.id {
                self.show_conflict(l, s, &conf.mine);
                return Ok(());
            }
        }
        let declined_a = vs.declined_addons.as_deref() == Some(a.desc.archive.as_str());
        let a_new = vs
            .addons_base
            .as_ref()
            .is_none_or(|b| b.archive != a.desc.archive)
            && !declined_a;
        if a_new {
            if vs.addons_base.is_some() && a_changed {
                self.vm(&folder).prompt = Some(Prompt::UnsavedAddons {
                    shared: info_of(&a.desc),
                });
                return Ok(());
            }
            if !wow_closed {
                self.vm(&folder).waiting_for_wow = true;
                return Ok(());
            }
            // A-14: unshared settings are published first, linked to the add-ons they were made
            // with, so the incoming save cannot silently take them over.
            let mut l_apply: Option<Listing> = None;
            let base_is_current = vs
                .settings_base
                .as_ref()
                .is_some_and(|b| s.is_none_or(|s| s.desc.archive == b.archive));
            if s_changed && vs.addons_base.is_some() && base_is_current {
                let before = self.vstate(&folder).settings_base.map(|b| b.id);
                self.publish_settings(vc, l, a)?;
                if self.vstate(&folder).settings_base.map(|b| b.id) != before {
                    self.log(
                        "Your unshared settings were shared before the new add-ons were applied. To get them back later, restore that settings snapshot from History.",
                    );
                    l_apply = Some(self.list(vc)?);
                }
            }
            return self.operation("Applying the group's state", &folder, |e| {
                e.apply_current_state(vc, l_apply.as_ref().unwrap_or(l), false, true)
            });
        }
        if !declined_a {
            if let Some(b) = vs.addons_base.as_ref().filter(|b| b.id != a.desc.id) {
                let _ = b;
                self.set_base(
                    vc,
                    Kind::Addons,
                    Some(crate::state::BaseRef {
                        id: a.desc.id.clone(),
                        archive: a.desc.archive.clone(),
                    }),
                    None,
                )?;
            }
        }
        let Some(s) = s else {
            // Add-ons are current but no settings were taken with them yet.
            let mine = self
                .vstate(&folder)
                .addons_base
                .as_ref()
                .is_some_and(|b| b.id == a.desc.id);
            if mine && wow_closed && (s_changed || vs.settings_base.is_none()) {
                return self.publish_settings(vc, l, a);
            }
            if !mine && self.now() - a.desc.created_unix_ms < INFLIGHT_MS {
                self.vm(&folder).waiting_for_dropbox = true;
            }
            return Ok(());
        };
        let declined_s = vs.declined_settings.as_deref() == Some(s.desc.id.as_str());
        if let Some(conf) = &vs.conflict {
            if conf.theirs == s.desc.id {
                self.show_conflict(l, s, &conf.mine);
                return Ok(());
            }
        }
        let s_new = vs
            .settings_base
            .as_ref()
            .is_none_or(|b| b.archive != s.desc.archive)
            && !declined_s;
        if s_new {
            if !wow_closed {
                self.vm(&folder).waiting_for_wow = true;
                return Ok(());
            }
            if s_changed && vs.settings_base.is_some() {
                let m = self.walk(vc, Kind::Settings)?;
                if self.settings_lost(vc, l, &m).is_some() {
                    // Lost settings are never kept aside as a competing choice; the problem
                    // offers the two explicit ways out.
                    return Ok(());
                }
                self.operation("Keeping this computer's settings aside", &folder, |e| {
                    e.record_settings_conflict(vc, l, a, s, &m)
                })?;
                if let Some(conf) = self.vstate(&folder).conflict {
                    let l2 = self.list(vc)?;
                    self.show_conflict(&l2, s, &conf.mine);
                }
                return Ok(());
            }
            return self.operation("Applying the group's settings", &folder, |e| {
                e.apply_current_state(vc, l, false, true)
            });
        }
        if let Some(b) = vs
            .settings_base
            .as_ref()
            .filter(|b| b.id != s.desc.id && !declined_s)
        {
            let _ = b;
            self.set_base(
                vc,
                Kind::Settings,
                Some(crate::state::BaseRef {
                    id: s.desc.id.clone(),
                    archive: s.desc.archive.clone(),
                }),
                None,
            )?;
        }
        if s_changed && wow_closed {
            return self.publish_settings(vc, l, a);
        }
        Ok(())
    }

    fn show_conflict(&mut self, l: &Listing, theirs: &Listed, mine_id: &str) {
        if let Some(m) = l.find(Kind::Settings, mine_id) {
            let folder = theirs.desc.id.clone();
            let _ = folder;
            let p = Prompt::SettingsConflict {
                theirs: info_of(&theirs.desc),
                mine: info_of(&m.desc),
            };
            // The caller's folder is the one being evaluated: set on every view that has none.
            for v in self.views.values_mut() {
                if v.prompt.is_none()
                    && v.current_settings.as_ref().map(|c| &c.id) == Some(&theirs.desc.id)
                {
                    v.prompt = Some(p.clone());
                }
            }
        }
    }

    /// Publishes this computer's changed settings as the group's, linked to the add-ons they
    /// were made with. Settings that look lost rather than changed are not shared (F2), and
    /// settings are never linked to add-ons this computer is not running (F4).
    fn publish_settings(&mut self, vc: &VariantConfig, l: &Listing, a: &Listed) -> Result<()> {
        self.publish_settings_with(vc, l, a, false)
    }

    /// `force` shares the settings even when they look lost (the person confirmed), and says
    /// why instead of staying quiet when they cannot be shared.
    pub(crate) fn publish_settings_with(
        &mut self,
        vc: &VariantConfig,
        l: &Listing,
        a: &Listed,
        force: bool,
    ) -> Result<()> {
        let folder = vc.folder.clone();
        let m = self.walk(vc, Kind::Settings)?;
        if !force {
            if let Some(lost) = self.settings_lost(vc, l, &m) {
                self.report_settings_lost(&folder, lost);
                return Ok(());
            }
        }
        let vs = self.vstate(&folder);
        let mut link = a.desc.id.clone();
        if let Some(b) = vs
            .addons_base
            .as_ref()
            .filter(|b| b.archive != a.desc.archive)
        {
            // The group's add-ons were declined or undone here: these settings belong to the
            // add-ons this computer runs, not to the group's current ones.
            let (a_changed, _) = self.changed(vc, Kind::Addons)?;
            let held = l
                .addons
                .iter()
                .rev()
                .find(|x| x.complete && x.desc.archive == b.archive);
            match (a_changed, held) {
                (false, Some(h)) => link = h.desc.id.clone(),
                (false, None) => {
                    let why = "Your settings changed, but the add-ons they go with are no longer kept, so they were not shared.";
                    if force {
                        return Err(SnapError::Refused(why.into()));
                    }
                    // Keep them in the group's history, never current and never linked, so the
                    // group's own save wins and these are not shared again over it.
                    let d = self.publish_aside(vc, l, Role::Preserved, &m, None, None)?;
                    self.set_base(
                        vc,
                        Kind::Settings,
                        Some(crate::state::BaseRef {
                            id: d.id.clone(),
                            archive: d.archive.clone(),
                        }),
                        None,
                    )?;
                    self.log(
                        "Your settings changed, but the add-ons they go with are no longer kept. They were kept in History and not shared.",
                    );
                    return Ok(());
                }
                _ if force => {
                    return Err(SnapError::NeedsChoice(
                        crate::messages::ADDONS_NOT_SAVED.into(),
                    ))
                }
                _ => return Ok(()),
            }
        }
        let body = |e: &mut Engine| -> Result<()> {
            let parent = e.vstate(&vc.folder).settings_base.map(|b| b.id);
            let d = e.publish_new(
                vc,
                l,
                Kind::Settings,
                &m,
                crate::engine::Meta {
                    parent,
                    addons: Some(link),
                    ..crate::engine::Meta::normal()
                },
            )?;
            e.set_base(
                vc,
                Kind::Settings,
                Some(crate::state::BaseRef {
                    id: d.id.clone(),
                    archive: d.archive.clone(),
                }),
                Some(&m),
            )?;
            e.log(format!(
                "Shared settings: {} files, {} → {}",
                d.files,
                crate::util::human_bytes(d.bytes),
                e.name_of(&d)
            ));
            e.prune(vc);
            Ok(())
        };
        if force {
            body(self)
        } else {
            self.operation("Sharing settings", &folder, body)
        }
    }

    fn finish_view(
        &mut self,
        vc: &VariantConfig,
        l: &Listing,
        now: i64,
        a_changed: bool,
        s_changed: bool,
    ) {
        let folder = vc.folder.clone();
        let vs = self.vstate(&folder);
        let (cur_a, cur_s) = pair(l);
        let my_key = self
            .cfg
            .as_ref()
            .map(|c| c.computer_key.clone())
            .unwrap_or_default();
        let my_name = self
            .cfg
            .as_ref()
            .map(|c| c.computer_name.clone())
            .unwrap_or_default();
        let group_dir = self.cfg.as_ref().map(|c| c.group_dir());
        let (peers, removed): (Vec<_>, Vec<_>) = group_dir
            .as_ref()
            .map(|g| read_peers(g))
            .unwrap_or_default()
            .into_iter()
            .partition(|(_, r)| r.is_none());
        let _ = removed;
        let v = self.vm(&folder);
        v.can_undo_sync = !vs.backups.is_empty();
        v.base_addons = vs.addons_base.as_ref().map(|b| b.id.clone());
        v.base_settings = vs.settings_base.as_ref().map(|b| b.id.clone());
        v.current_addons = cur_a.as_ref().map(|x| info_of(&x.desc));
        v.current_settings = cur_s.as_ref().map(|x| info_of(&x.desc));
        v.addons_changed_here = a_changed && (vs.addons_base.is_some() || cur_a.is_none());
        v.settings_changed_here = s_changed && (vs.settings_base.is_some() || cur_s.is_none());
        v.can_undo_restore = cur_s
            .as_ref()
            .is_some_and(|s| s.desc.restored_over.is_some());
        v.superseded.clear();
        if let (Some(mine), Some(cur)) = (vs.last_saved.as_deref(), cur_a.as_ref()) {
            if cur.desc.id.as_str() > mine && cur.desc.computer != my_key {
                let mine_ms = parse_id(mine).map_or(0, |p| p.secs * 1000);
                if cur.desc.created_unix_ms - mine_ms < 10 * 60 * 1000 {
                    v.superseded.push(format!(
                        "Your save of {} was replaced by {}'s save a few minutes later. It is kept in the history.",
                        crate::util::compact_utc(mine_ms / 1000),
                        cur.desc.computer_name
                    ));
                }
            }
        }
        let wow_closed = self
            .cache
            .get(&folder)
            .and_then(|c| c.wow.clone())
            .is_some_and(|w| w.closed());
        let mut rows = vec![ComputerRow {
            name: my_name,
            is_this: true,
            last_seen_unix_ms: vs.last_sync_unix_ms,
            stale: false,
            addons_base: vs.addons_base.as_ref().map(|b| b.id.clone()),
            settings_base: vs.settings_base.as_ref().map(|b| b.id.clone()),
            up_to_date: None,
            state: String::new(),
        }];
        for (p, _) in &peers {
            if p.key == my_key {
                continue;
            }
            let pv = p.variants.get(&folder);
            let up = match (&cur_a, pv) {
                (Some(a), Some(pv)) => Some(
                    pv.addons_base.as_deref() == Some(a.desc.id.as_str())
                        && cur_s.as_ref().is_none_or(|s| {
                            pv.settings_base.as_deref() == Some(s.desc.id.as_str())
                        }),
                ),
                _ => None,
            };
            rows.push(ComputerRow {
                name: p.name.clone(),
                is_this: false,
                last_seen_unix_ms: p.updated_unix_ms,
                stale: now - p.updated_unix_ms > STALE_MS,
                addons_base: pv.and_then(|x| x.addons_base.clone()),
                settings_base: pv.and_then(|x| x.settings_base.clone()),
                up_to_date: if now - p.updated_unix_ms > STALE_MS {
                    None
                } else {
                    up
                },
                state: pv.map(|x| x.state.clone()).unwrap_or_default(),
            });
        }
        let v = self.vm(&folder);
        v.computers = rows;
        if s_changed && vs.settings_base.is_some() && wow_closed {
            if let Ok(m) = self.walk(vc, Kind::Settings) {
                if let Some(lost) = self.settings_lost(vc, l, &m) {
                    self.report_settings_lost(&folder, lost);
                }
            }
        }
        let kept = recovered_folders(vc);
        if !kept.is_empty() {
            let v = self.vm(&folder);
            v.warnings.push(format!(
                "Files that appeared after an interrupted update were kept in {}. Delete them when you no longer need them.",
                kept.join(", ")
            ));
        }
        if let (Some(conf), Some(s)) = (&vs.conflict, &cur_s) {
            if conf.theirs == s.desc.id {
                let (conf_mine, s) = (conf.mine.clone(), s.clone());
                self.show_conflict(l, &s, &conf_mine);
            }
        }
        let v = self.vm(&folder);
        let headline = headline_of(v);
        v.headline = headline.clone();
        if let Some(r) = v.computers.iter_mut().find(|r| r.is_this) {
            r.state = headline;
            r.up_to_date = Some(
                !v.waiting_for_wow
                    && v.prompt.is_none()
                    && !v.addons_changed_here
                    && v.last_error.is_none()
                    && v.problem.is_none()
                    && !v.no_snapshot_yet,
            );
        }
    }

    fn write_status_file(&mut self) {
        let Some(cfg) = &self.cfg else { return };
        if self.removed {
            return;
        }
        let now = self.now();
        let mut pf = PeerFile {
            format: 1,
            key: cfg.computer_key.clone(),
            name: cfg.computer_name.clone(),
            enrolled_unix_ms: cfg.enrolled_unix_ms,
            updated_unix_ms: 0,
            variants: Default::default(),
        };
        for v in &cfg.variants {
            if let Some(view) = self.views.get(&v.folder) {
                pf.variants.insert(
                    v.folder.clone(),
                    PeerVariant {
                        product: v.product.clone(),
                        addons_base: view.base_addons.clone(),
                        settings_base: view.base_settings.clone(),
                        state: view.headline.clone(),
                    },
                );
            }
        }
        let body = serde_json::to_string(&pf).expect("status serializes");
        if self
            .status_file
            .as_ref()
            .is_some_and(|(b, t)| *b == body && now - t < HEARTBEAT_MS)
        {
            return;
        }
        let group = cfg.group_dir();
        if !group.is_dir() {
            return;
        }
        pf.updated_unix_ms = now;
        let dir = crate::layout::computers_dir(&group);
        let r = std::fs::create_dir_all(&dir)
            .map_err(crate::error::SnapError::from)
            .and_then(|_| {
                write_atomic(
                    &peer_path(&group, &pf.key),
                    &serde_json::to_vec_pretty(&pf).expect("status serializes"),
                )
            });
        match r {
            Ok(()) => self.status_file = Some((body, now)),
            Err(e) => self.log(format!("Could not write this computer's status: {e}")),
        }
    }

    pub(crate) fn publish_status(&mut self) {
        let mut snap = StatusSnapshot {
            generation: 0,
            enrolled: self.cfg.is_some(),
            computer_name: self
                .cfg
                .as_ref()
                .map(|c| c.computer_name.clone())
                .unwrap_or_default(),
            group: self
                .cfg
                .as_ref()
                .map(|c| c.group.clone())
                .unwrap_or_default(),
            variants: Vec::new(),
            removed_from_group: self.removed,
            upgrade_problem: self.upgrade_problem.clone(),
        };
        if let Some(c) = &self.cfg {
            for v in &c.variants {
                if let Some(view) = self.views.get(&v.folder) {
                    snap.variants.push(view.clone());
                }
            }
        }
        let mut cur = self.hub.status.lock().unwrap();
        let mut cmp = cur.clone();
        cmp.generation = 0;
        if cmp != snap {
            self.generation += 1;
            snap.generation = self.generation;
            *cur = snap;
        }
    }
}

/// Local backup folders that hold files found after an interrupted update (N3).
fn recovered_folders(vc: &VariantConfig) -> Vec<String> {
    let Ok(rd) = std::fs::read_dir(vc.work_dir().join("backups")) else {
        return Vec::new();
    };
    let mut v: Vec<String> = rd
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().starts_with("recovered-"))
        .map(|e| e.path().display().to_string())
        .collect();
    v.sort();
    v
}

fn headline_of(v: &VariantStatus) -> String {
    if v.needs_app_update {
        "Update WoW Sync: the shared data was written by a newer version.".into()
    } else if let Some(e) = &v.last_error {
        e.clone()
    } else if let Some(p) = &v.problem {
        p.clone()
    } else if v.prompt.is_some() {
        "Needs your decision.".into()
    } else if v.waiting_for_wow {
        "Waiting for WoW to close.".into()
    } else if v.waiting_for_dropbox {
        "Waiting for the shared folder to finish syncing.".into()
    } else if v.no_snapshot_yet {
        if v.addons_changed_here {
            "No snapshot yet. Save your add-ons to start sharing.".into()
        } else {
            "No snapshot yet.".into()
        }
    } else if v.addons_changed_here {
        "Add-ons changed here \u{2014} not saved.".into()
    } else if v.settings_changed_here {
        "Settings changed here \u{2014} shared when WoW closes.".into()
    } else {
        "Up to date.".into()
    }
}
