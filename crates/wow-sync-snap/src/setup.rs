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
    /// Create a group with this display name. Setting up a computer refuses a name that exists\n    /// (another computer may have just made it); switching group takes a numbered name.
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
    /// Bytes this computer keeps in its `.wowsync` folders (local backups).
    pub local_backup_bytes: u64,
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

use crate::error::SnapError;
use crate::eval::{read_peers, removed_path, PeerFile, RemovedMarker};
use crate::layout;
use crate::state::{self, VariantConfig};
use crate::util::{now_ms, random_hex, write_atomic};
use crate::variant::{self, VariantVerdict};
use std::collections::BTreeMap;

pub struct Setup {
    state_dir: PathBuf,
}

fn refuse<T>(s: impl Into<String>) -> Result<T> {
    Err(SnapError::Refused(s.into()))
}

fn json_str(v: &serde_json::Value, key: &str) -> Option<String> {
    v.get(key)?.as_str().map(str::to_string)
}

fn read_json(path: &Path) -> Option<serde_json::Value> {
    let b = crate::util::read_bounded(path, 256 * 1024).ok()??;
    serde_json::from_slice(&b).ok()
}

/// The product each version folder of a group holds, from any one snapshot description.
fn group_products(group_dir: &Path) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    let Ok(rd) = std::fs::read_dir(layout::v2_dir(group_dir)) else {
        return out;
    };
    for e in rd.flatten() {
        let folder = e.file_name().to_string_lossy().to_string();
        if folder == "computers" || !e.path().is_dir() {
            continue;
        }
        'kinds: for kind in [crate::desc::Kind::Addons, crate::desc::Kind::Settings] {
            let Ok(files) = std::fs::read_dir(layout::kind_dir(group_dir, &folder, kind)) else {
                continue;
            };
            for f in files.flatten() {
                if f.path().extension().is_some_and(|x| x == "json") {
                    if let Some(p) = read_json(&f.path()).and_then(|v| json_str(&v, "product")) {
                        out.insert(folder.clone(), p);
                        break 'kinds;
                    }
                }
            }
        }
    }
    for (p, rm) in read_peers(group_dir) {
        if rm.is_none() {
            for (folder, pv) in p.variants {
                if !pv.product.is_empty() {
                    out.entry(folder).or_insert(pv.product);
                }
            }
        }
    }
    out
}

fn clear_local_state(state_dir: &Path, folder: &str) {
    let Ok(rd) = std::fs::read_dir(state_dir) else {
        return;
    };
    let safe = state::file_safe(folder);
    let json = format!("snap-{safe}.json");
    let prefix = format!("snap-{safe}-");
    for e in rd.flatten() {
        let n = e.file_name().to_string_lossy().to_string();
        if n == json || (n.starts_with(&prefix) && n.ends_with(".manifest")) {
            let _ = std::fs::remove_file(e.path());
        }
    }
}

/// Forgets a version's local state and removes its `.wowsync` folder (backups, staging) unless
/// a half-finished swap still needs it.
fn leave_variant(state_dir: &Path, v: &VariantConfig) {
    clear_local_state(state_dir, &v.folder);
    if !state::swap_journal_path(state_dir, &v.folder).exists() {
        let work = v.work_dir();
        if work.file_name().is_some_and(|n| n == ".wowsync") {
            let _ = std::fs::remove_dir_all(work);
        }
    }
}

fn dir_bytes(p: &Path, depth: usize) -> u64 {
    let Ok(rd) = std::fs::read_dir(p) else {
        return 0;
    };
    rd.flatten()
        .map(|e| match e.metadata() {
            Ok(m) if m.is_dir() && depth < 32 && !m.file_type().is_symlink() => {
                dir_bytes(&e.path(), depth + 1)
            }
            Ok(m) if m.is_file() => m.len(),
            _ => 0,
        })
        .sum()
}

/// What v0.4 left in the shared folder, for the confirmation before it is deleted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct V04Summary {
    pub folder: PathBuf,
    /// (group name, bytes)
    pub groups: Vec<(String, u64)>,
}

/// v0.4 kept its data under `<shared root>\WoWSync`, and its shared root was the
/// `WoW Sync` folder inside Dropbox. Both places are looked at.
fn v04_root(dropbox: &Path) -> PathBuf {
    let inner = dropbox.join("WoW Sync").join(layout::V04_ROOT_NAME);
    if inner.join("groups").is_dir() {
        inner
    } else {
        dropbox.join(layout::V04_ROOT_NAME)
    }
}

/// The Dropbox folder for a v0.4 `shared_root` (which already ends in `WoW Sync`).
fn dropbox_of_v04(shared_root: &Path) -> PathBuf {
    let ends_in_wow_sync = shared_root
        .file_name()
        .is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case("WoW Sync"));
    match shared_root.parent() {
        Some(p) if ends_in_wow_sync => p.to_path_buf(),
        _ => shared_root.to_path_buf(),
    }
}

pub fn v04_summary(dropbox: &Path) -> Option<V04Summary> {
    let root = v04_root(dropbox);
    let groups = root.join("groups");
    let rd = std::fs::read_dir(&groups).ok()?;
    let mut out = Vec::new();
    for e in rd.flatten() {
        if !e.path().is_dir() {
            continue;
        }
        let id = e.file_name().to_string_lossy().to_string();
        let name = read_json(&e.path().join("group.json"))
            .and_then(|g| json_str(&g, "display_name"))
            .unwrap_or(id);
        out.push((name, dir_bytes(&e.path(), 0)));
    }
    out.sort();
    Some(V04Summary {
        folder: root,
        groups: out,
    })
}

fn info_of(c: &Config) -> ComputerInfo {
    ComputerInfo {
        name: c.computer_name.clone(),
        key: c.computer_key.clone(),
        group: c.group.clone(),
        dropbox: c.dropbox.clone(),
        variants: c
            .variants
            .iter()
            .map(|v| VariantInfo {
                folder: v.folder.clone(),
                product: v.product.clone(),
                label: v.label.clone(),
                install_root: v.install_root.clone(),
                guided: v.validation.kind == "guided",
            })
            .collect(),
        retention_addons: c.retention_addons,
        retention_settings: c.retention_settings,
        v04_data_present: v04_present(&c.dropbox),
        local_backup_bytes: c.variants.iter().map(|v| dir_bytes(&v.work_dir(), 0)).sum(),
    }
}

fn v04_present(dropbox: &Path) -> bool {
    v04_root(dropbox).join("groups").is_dir()
}

/// Deletes the v0.4 `WoWSync` folder after checking it is v0.4 data (never the v2 folder).
pub fn remove_v04_data_at(dropbox: &Path) -> Result<()> {
    let root = v04_root(dropbox);
    let meta = std::fs::symlink_metadata(&root)
        .map_err(|_| SnapError::NotFound("There is no v0.4 data in the shared folder.".into()))?;
    if !meta.is_dir() || meta.file_type().is_symlink() || !root.join("groups").is_dir() {
        return refuse("That folder does not look like WoW Sync v0.4 data, so it was left alone.");
    }
    std::fs::remove_dir_all(&root).map_err(|e| crate::error::io_at(&root, &e))
}

impl Setup {
    /// Opens the state folder and migrates v0.4 state when found (R-10).
    pub fn open(state_dir: &Path) -> Result<Setup> {
        std::fs::create_dir_all(state_dir).map_err(|e| crate::error::io_at(state_dir, &e))?;
        let s = Setup {
            state_dir: state_dir.to_path_buf(),
        };
        // An unreadable enrollment counts as none: setup is offered again.
        let _ = migrate_if_needed(state_dir);
        Ok(s)
    }

    /// Test hook: opens the state folder without carrying an earlier setup forward.
    #[doc(hidden)]
    pub fn open_without_upgrade(state_dir: &Path) -> Result<Setup> {
        std::fs::create_dir_all(state_dir).map_err(|e| crate::error::io_at(state_dir, &e))?;
        Ok(Setup {
            state_dir: state_dir.to_path_buf(),
        })
    }

    fn load(&self) -> Result<Config> {
        state::load_config(&self.state_dir)?
            .ok_or_else(|| SnapError::Refused("This computer is not set up yet.".into()))
    }

    /// The configuration, if this computer is set up.
    pub fn config(&self) -> Option<Config> {
        state::load_config(&self.state_dir).ok().flatten()
    }

    pub fn computer_info(&self) -> Option<ComputerInfo> {
        self.config().map(|c| info_of(&c))
    }

    /// Candidate Dropbox folders (Dropbox's own record first).
    pub fn find_dropbox() -> Vec<PathBuf> {
        crate::discover::find_dropbox(
            &crate::discover::dropbox_info_files(),
            &crate::discover::dropbox_defaults(),
        )
    }

    /// Read-only search for game installs.
    pub fn discover_wow() -> crate::discover::Discovery {
        crate::discover::discover_wow()
    }

    /// Validates a version folder (read-only) and says what confirming it would involve.
    pub fn preview_variant(install_root: &Path, folder: &str) -> VariantPreview {
        let verdict = variant::verdict(install_root, folder);
        let addon_folders =
            std::fs::read_dir(install_root.join(folder).join("Interface").join("AddOns"))
                .map(|rd| rd.flatten().filter(|e| e.path().is_dir()).count() as u32)
                .unwrap_or(0);
        let disclosures = vec![
            "Syncs this version's add-ons (Interface\\AddOns) and account settings (WTF\\Account).".to_string(),
            "Does not sync Config.wtf, caches, .bak or .old files, other versions or other accounts.".to_string(),
            "Changes game files only while the game is closed, and keeps a local backup of what it replaces.".to_string(),
        ];
        let mut p = VariantPreview {
            folder: folder.to_string(),
            product: String::new(),
            label: String::new(),
            build_version: None,
            recognized: false,
            refused: None,
            digest: String::new(),
            disclosures,
            addon_folders,
        };
        match &verdict {
            VariantVerdict::Refused(r) => p.refused = Some(variant::refuse_text(r)),
            VariantVerdict::Recognized(i) | VariantVerdict::Unfamiliar(i) => {
                p.product = i.product.as_str().to_string();
                p.label = i.display_label();
                p.build_version = i.build_version.clone();
                p.recognized = matches!(verdict, VariantVerdict::Recognized(_));
                p.digest = variant::identity_digest(i);
            }
        }
        p
    }

    /// Groups already in a shared folder.
    pub fn list_groups(dropbox: &Path) -> Vec<GroupListing> {
        let mut out = Vec::new();
        let Ok(rd) = std::fs::read_dir(layout::root_dir(dropbox)) else {
            return out;
        };
        for e in rd.flatten() {
            if !e.path().is_dir() {
                continue;
            }
            let group = e.file_name().to_string_lossy().to_string();
            let peers = read_peers(&e.path());
            let mut products: Vec<String> = group_products(&e.path()).into_values().collect();
            products.sort();
            products.dedup();
            out.push(GroupListing {
                group,
                computers: peers
                    .iter()
                    .filter(|(_, r)| r.is_none())
                    .map(|(p, _)| p.name.clone())
                    .collect(),
                products,
                removed: peers
                    .iter()
                    .filter(|(_, r)| r.is_some())
                    .map(|(p, _)| p.name.clone())
                    .collect(),
            });
        }
        out.sort_by(|a, b| a.group.cmp(&b.group));
        out
    }

    fn make_variant(
        &self,
        install_root: &Path,
        folder: &str,
        confirmation: Option<&GuidedConfirmation>,
    ) -> Result<VariantConfig> {
        let verdict = variant::verdict(install_root, folder);
        let (identity, validation) = variant::confirm(&verdict, confirmation)
            .map_err(|r| SnapError::Refused(variant::refuse_text(&r)))?;
        Ok(VariantConfig {
            folder: folder.to_string(),
            product: identity.product.as_str().to_string(),
            label: identity.display_label(),
            install_root: install_root.to_path_buf(),
            validation,
        })
    }

    /// Chooses the group's folder name and makes sure the group may take this version.
    fn resolve_group(
        dropbox: &Path,
        choice: &GroupChoice,
        variants: &[VariantConfig],
        name: &str,
        key: &str,
        current: Option<(&str, &str)>,
        numbered: bool,
    ) -> Result<String> {
        if !dropbox.is_dir() {
            return refuse("The shared folder was not found.");
        }
        let group = match choice {
            GroupChoice::New { name: n } => {
                let base = layout::safe_folder_name(n);
                if !numbered && layout::group_dir(dropbox, &base).exists() {
                    return refuse(format!(
                        "A group named {base} already exists, perhaps made by another computer just now. Join it, or choose a different name."
                    ));
                }
                let mut g = base.clone();
                let mut i = 2;
                while layout::group_dir(dropbox, &g).exists() {
                    g = format!("{base} {i}");
                    i += 1;
                }
                g
            }
            GroupChoice::Join { group } => {
                let dir = layout::group_dir(dropbox, group);
                if !dir.is_dir() || layout::safe_folder_name(group) != *group {
                    return Err(SnapError::NotFound(format!(
                        "There is no group named {group}."
                    )));
                }
                let products = group_products(&dir);
                for v in variants {
                    if let Some(p) = products.get(&v.folder) {
                        if *p != v.product {
                            return refuse(format!(
                                "This group's {} is a different game version ({p}) from yours ({}). Groups never mix game versions.",
                                v.folder, v.product
                            ));
                        }
                    }
                }
                for (p, rm) in read_peers(&dir) {
                    let same_computer = current.is_some_and(|(_, k)| k == p.key);
                    if rm.is_none()
                        && !same_computer
                        && (p.key == key || p.name.eq_ignore_ascii_case(name))
                    {
                        return refuse(format!(
                            "A computer named {name} is already in this group. Choose a different computer name."
                        ));
                    }
                }
                group.clone()
            }
        };
        Ok(group)
    }

    fn write_peer(c: &Config) -> Result<()> {
        let group = c.group_dir();
        let dir = layout::computers_dir(&group);
        std::fs::create_dir_all(&dir).map_err(|e| crate::error::io_at(&dir, &e))?;
        let pf = PeerFile {
            format: 1,
            key: c.computer_key.clone(),
            name: c.computer_name.clone(),
            enrolled_unix_ms: c.enrolled_unix_ms,
            updated_unix_ms: now_ms(),
            variants: c
                .variants
                .iter()
                .map(|v| {
                    (
                        v.folder.clone(),
                        crate::eval::PeerVariant {
                            product: v.product.clone(),
                            ..Default::default()
                        },
                    )
                })
                .collect(),
        };
        write_atomic(
            &crate::eval::peer_path(&group, &c.computer_key),
            &serde_json::to_vec_pretty(&pf).expect("status serializes"),
        )
    }

    fn enrolled_after_removal(group_dir: &Path, key: &str) -> i64 {
        let removed = crate::util::read_bounded(&removed_path(group_dir, key), 64 * 1024)
            .ok()
            .flatten()
            .and_then(|b| serde_json::from_slice::<RemovedMarker>(&b).ok())
            .map_or(0, |m| m.removed_unix_ms);
        now_ms().max(removed + 1)
    }

    /// Creates or joins a group and records this computer. The first version of a computer;
    /// `add_variant` adds more. Fails on a name already used in the group, a product that
    /// differs from the group's, or a missing confirmation for an unfamiliar version.
    pub fn enroll(&self, req: EnrollRequest) -> Result<ComputerInfo> {
        if self.config().is_some() {
            return refuse(
                "This computer is already set up. Switch group or add a game version instead.",
            );
        }
        let name = req.computer_name.trim().to_string();
        if name.is_empty() {
            return refuse("Give this computer a name.");
        }
        let key = crate::desc::computer_key(&name);
        let v = self.make_variant(&req.install_root, &req.folder, req.confirmation.as_ref())?;
        let group = Self::resolve_group(
            &req.dropbox,
            &req.group,
            std::slice::from_ref(&v),
            &name,
            &key,
            None,
            false,
        )?;
        let gdir = layout::group_dir(&req.dropbox, &group);
        let c = Config {
            schema: state::CONFIG_SCHEMA,
            dropbox: req.dropbox,
            group,
            computer_id: random_hex(16),
            computer_name: name,
            computer_key: key.clone(),
            enrolled_unix_ms: Self::enrolled_after_removal(&gdir, &key),
            retention_addons: state::DEFAULT_RETENTION_ADDONS,
            retention_settings: state::DEFAULT_RETENTION_SETTINGS,
            variants: vec![v],
        };
        Self::write_peer(&c)?;
        state::save_config(&self.state_dir, &c)?;
        Ok(info_of(&c))
    }

    /// Adds another game version of the same installation to this computer.
    pub fn add_variant(
        &self,
        install_root: &Path,
        folder: &str,
        confirmation: Option<GuidedConfirmation>,
    ) -> Result<ComputerInfo> {
        let mut c = self.load()?;
        if c.variant(folder).is_some() {
            return refuse("That game version is already set up.");
        }
        if c.variants.first().is_some_and(|f| {
            f.install_root.to_string_lossy().to_lowercase()
                != install_root.to_string_lossy().to_lowercase()
        }) {
            return refuse("Add game versions from the same installation as the first one.");
        }
        let v = self.make_variant(install_root, folder, confirmation.as_ref())?;
        if let Some(p) = group_products(&c.group_dir()).get(&v.folder) {
            if *p != v.product {
                return refuse(format!(
                    "This group's {} is a different game version ({p}) from yours ({}).",
                    v.folder, v.product
                ));
            }
        }
        c.variants.push(v);
        state::save_config(&self.state_dir, &c)?;
        Ok(info_of(&c))
    }

    fn check_wow(&self, c: &Config, variant: &str, chosen: &Path) -> Result<PathBuf> {
        let v = c
            .variant(variant)
            .ok_or_else(|| SnapError::NotFound(format!("No game version {variant} is set up.")))?;
        let Some((det, _)) = crate::discover::install_from_choice(chosen) else {
            return refuse("That folder is not a World of Warcraft installation.");
        };
        if !det.variants.contains(&v.folder) {
            return refuse(format!("That installation has no {} folder.", v.folder));
        }
        let verdict = variant::verdict(&det.root, &v.folder);
        variant::confirm_enrolled(&verdict, &v.validation)
            .map_err(|r| SnapError::Refused(variant::refuse_text(&r)))?;
        Ok(det.root)
    }

    pub fn check_wow_folder(&self, variant: &str, chosen: &Path) -> FolderCheck {
        let r = self
            .load()
            .and_then(|c| self.check_wow(&c, variant, chosen));
        match r {
            Ok(_) => FolderCheck {
                ok: true,
                message: "This is the same game version. It can be used.".into(),
            },
            Err(e) => FolderCheck {
                ok: false,
                message: e.to_string(),
            },
        }
    }

    /// Points a version at its moved install. Must be the same product and folder.
    pub fn change_wow_folder(&self, variant: &str, chosen: &Path) -> Result<()> {
        let mut c = self.load()?;
        let root = self.check_wow(&c, variant, chosen)?;
        if let Some(v) = c
            .variants
            .iter_mut()
            .find(|v| v.folder.eq_ignore_ascii_case(variant))
        {
            v.install_root = root;
        }
        state::save_config(&self.state_dir, &c)
    }

    pub fn check_dropbox_folder(&self, chosen: &Path) -> FolderCheck {
        let r = self.load().and_then(|c| {
            if !chosen.is_dir() {
                return refuse("That folder does not exist.");
            }
            if !layout::group_dir(chosen, &c.group).is_dir() {
                return refuse(format!(
                    "There is no WoW Sync group named {} in that folder.",
                    c.group
                ));
            }
            Ok(())
        });
        match r {
            Ok(()) => FolderCheck {
                ok: true,
                message: "The group was found. It can be used.".into(),
            },
            Err(e) => FolderCheck {
                ok: false,
                message: e.to_string(),
            },
        }
    }

    /// Points at a moved shared folder. The group must exist there.
    pub fn change_dropbox_folder(&self, chosen: &Path) -> Result<()> {
        let check = self.check_dropbox_folder(chosen);
        if !check.ok {
            return refuse(check.message);
        }
        let mut c = self.load()?;
        c.dropbox = chosen.to_path_buf();
        state::save_config(&self.state_dir, &c)
    }

    fn put_marker(group_dir: &Path, key: &str, name: &str, enrolled: i64) -> Result<()> {
        let dir = layout::computers_dir(group_dir);
        std::fs::create_dir_all(&dir).map_err(|e| crate::error::io_at(&dir, &e))?;
        let m = RemovedMarker {
            removed_unix_ms: now_ms().max(enrolled),
            name: name.to_string(),
        };
        write_atomic(
            &removed_path(group_dir, key),
            &serde_json::to_vec_pretty(&m).expect("marker serializes"),
        )
    }

    /// Leaves the current group (its data stays) and joins or creates another. Local bases are
    /// cleared; the new group's current state is applied with a local backup.
    pub fn switch_group(&self, choice: GroupChoice) -> Result<ComputerInfo> {
        let mut c = self.load()?;
        let group = Self::resolve_group(
            &c.dropbox,
            &choice,
            &c.variants,
            &c.computer_name,
            &c.computer_key,
            Some((&c.group, &c.computer_key)),
            true,
        )?;
        if group == c.group {
            return refuse("This computer is already in that group.");
        }
        let old = c.group_dir();
        if old.is_dir() {
            Self::put_marker(&old, &c.computer_key, &c.computer_name, c.enrolled_unix_ms)?;
        }
        for v in &c.variants {
            leave_variant(&self.state_dir, v);
        }
        c.group = group;
        c.enrolled_unix_ms = Self::enrolled_after_removal(&c.group_dir(), &c.computer_key);
        Self::write_peer(&c)?;
        state::save_config(&self.state_dir, &c)?;
        Ok(info_of(&c))
    }

    /// Removes a computer (by name) from the group: its history stays, it can no longer publish
    /// or apply. Removing this computer also clears its local setup.
    pub fn remove_computer(&self, name: &str) -> Result<()> {
        let c = self.load()?;
        let gdir = c.group_dir();
        let (peer, _) = read_peers(&gdir)
            .into_iter()
            .find(|(p, r)| r.is_none() && p.name.eq_ignore_ascii_case(name.trim()))
            .ok_or_else(|| {
                SnapError::NotFound(format!("No computer named {name} is in this group."))
            })?;
        Self::put_marker(&gdir, &peer.key, &peer.name, peer.enrolled_unix_ms)?;
        if peer.key == c.computer_key {
            for v in &c.variants {
                leave_variant(&self.state_dir, v);
            }
            let p = self.state_dir.join(state::CONFIG_FILE);
            std::fs::remove_file(&p).map_err(|e| crate::error::io_at(&p, &e))?;
        }
        Ok(())
    }

    /// Deletes the v0.4 data in the shared folder, after checking it is v0.4 data.
    pub fn remove_v04_data(&self) -> Result<()> {
        remove_v04_data_at(&self.load()?.dropbox)
    }

    /// The v0.4 groups in the shared folder and their sizes (R-11 confirmation text).
    pub fn v04_summary(&self) -> Option<V04Summary> {
        v04_summary(&self.config()?.dropbox)
    }

    /// Bytes held by this computer's `.wowsync` folders (local backups, R-15 transparency).
    pub fn local_backup_bytes(&self) -> u64 {
        self.config().map_or(0, |c| {
            c.variants.iter().map(|v| dir_bytes(&v.work_dir(), 0)).sum()
        })
    }
}

/// The setup an earlier build wrote from a v0.4 record whose shared root already ended in
/// `WoW Sync`, with no snapshot data under it yet.
fn is_doubled_upgrade(state_dir: &Path, c: &Config) -> bool {
    let Some(en) = read_json(&state_dir.join("enrollment.json")) else {
        return false;
    };
    let Some(root) = json_str(&en, "shared_root") else {
        return false;
    };
    let root = PathBuf::from(root);
    if c.dropbox != root || dropbox_of_v04(&root) == root {
        return false;
    }
    let v2 = layout::v2_dir(&layout::group_dir(&c.dropbox, &c.group));
    let has_data = std::fs::read_dir(&v2).is_ok_and(|rd| {
        rd.flatten()
            .any(|e| e.file_name() != std::ffi::OsStr::new("computers"))
    });
    !has_data
}

/// Brings a v0.4 enrollment forward when this computer has no current setup. Returns why it
/// could not, when v0.4 records exist; nothing is written unless the whole upgrade works.
pub fn migrate_if_needed(state_dir: &Path) -> std::result::Result<bool, String> {
    if let Ok(Some(c)) = state::load_config(state_dir) {
        if !is_doubled_upgrade(state_dir, &c) {
            return Ok(false);
        }
        // An earlier build carried a v0.4 setup over to `WoW Sync\WoW Sync`, where nothing was
        // ever saved. It is redone against the real folder.
        let p = state_dir.join(state::CONFIG_FILE);
        std::fs::remove_file(&p)
            .map_err(|e| format!("The old upgrade could not be redone: {e}"))?;
    }
    match migrate_v04(state_dir)? {
        Some(c) => {
            state::save_config(state_dir, &c)
                .map_err(|e| format!("The upgrade could not save this computer's setup: {e}"))?;
            Ok(true)
        }
        None => Ok(false),
    }
}

/// Reads what v0.4 left in the state folder (never changes or deletes it). `Ok(None)` means
/// there is nothing to upgrade.
fn migrate_v04(state_dir: &Path) -> std::result::Result<Option<Config>, String> {
    let Some(en) = read_json(&state_dir.join("enrollment.json")) else {
        return Ok(None);
    };
    let bad = |what: &str| format!("The old record has no {what}.");
    let comp = read_json(&state_dir.join("computer.json"));
    let shared_root = json_str(&en, "shared_root").ok_or_else(|| bad("shared folder"))?;
    let dropbox = dropbox_of_v04(Path::new(&shared_root));
    let install_root =
        PathBuf::from(json_str(&en, "install_root").ok_or_else(|| bad("game folder"))?);
    let folder = json_str(&en, "variant_folder").ok_or_else(|| bad("game version"))?;
    let product = json_str(&en, "product").ok_or_else(|| bad("game version"))?;
    let gid = json_str(&en, "group_id").ok_or_else(|| bad("group"))?;
    let name = comp
        .as_ref()
        .and_then(|c| json_str(c, "display_name"))
        .unwrap_or_else(|| "This computer".into());
    let computer_id = comp
        .as_ref()
        .and_then(|c| json_str(c, "computer_id"))
        .unwrap_or_else(|| random_hex(16));
    let v04 = v04_root(&dropbox);
    let group_name = read_json(&v04.join("groups").join(&gid).join("group.json"))
        .and_then(|g| json_str(&g, "display_name"))
        .unwrap_or_else(|| "Group".into());
    // Two v0.4 groups with one name keep distinct folders: the later id gets its id appended.
    let mut group = layout::safe_folder_name(&group_name);
    if let Ok(rd) = std::fs::read_dir(v04.join("groups")) {
        let clash = rd.flatten().any(|e| {
            let other = e.file_name().to_string_lossy().to_string();
            other != gid
                && other < gid
                && read_json(&e.path().join("group.json"))
                    .and_then(|g| json_str(&g, "display_name"))
                    .is_some_and(|n| layout::safe_folder_name(&n) == group)
        });
        if clash {
            let tail: String = gid.chars().take(8).collect();
            group = layout::safe_folder_name(&format!("{group_name} {tail}"));
        }
    }
    let val = en.get("validation").ok_or_else(|| bad("game check"))?;
    let flag = |k: &str| val.get(k).and_then(|x| x.as_bool()).unwrap_or(false);
    let validation = variant::VariantValidation {
        kind: json_str(val, "kind").unwrap_or_else(|| "known".into()),
        product: json_str(val, "product").unwrap_or_else(|| product.clone()),
        folder: json_str(val, "folder").unwrap_or_else(|| folder.clone()),
        build_version: json_str(val, "build_version"),
        digest: val.get("digest").map(|d| d.to_string()).unwrap_or_default(),
        identity_confirmed: flag("identity_confirmed"),
        scope_confirmed: flag("scope_confirmed"),
    };
    let verdict = variant::verdict(&install_root, &folder);
    let label = match &verdict {
        VariantVerdict::Recognized(i) | VariantVerdict::Unfamiliar(i) => i.display_label(),
        VariantVerdict::Refused(_) => folder.clone(),
    };
    let key = crate::desc::computer_key(&name);
    let variants = vec![VariantConfig {
        folder,
        product,
        label,
        install_root,
        validation,
    }];
    // The same checks as joining: an existing group must hold the same game version and no
    // other computer of this name. A refusal leaves this computer to enroll again by hand.
    if layout::group_dir(&dropbox, &group).is_dir() {
        Setup::resolve_group(
            &dropbox,
            &GroupChoice::Join {
                group: group.clone(),
            },
            &variants,
            &name,
            &key,
            Some((&group, &key)),
            false,
        )
        .map_err(|e| format!("The old group cannot be joined as it is: {e}"))?;
    }
    let c = Config {
        schema: state::CONFIG_SCHEMA,
        dropbox,
        group,
        computer_id,
        computer_key: key,
        computer_name: name,
        enrolled_unix_ms: now_ms(),
        retention_addons: state::DEFAULT_RETENTION_ADDONS,
        retention_settings: state::DEFAULT_RETENTION_SETTINGS,
        variants,
    };
    Setup::write_peer(&c).map_err(|e| format!("The shared folder could not be written to: {e}"))?;
    Ok(Some(c))
}
