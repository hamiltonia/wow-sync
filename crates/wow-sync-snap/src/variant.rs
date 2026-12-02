//! Game-version identity (SPEC R-03 / R-13): which client folder this is, and what a person must
//! confirm before an unfamiliar one may take part. Copied from `wow-sync-core` (identity part
//! only); snapshots need no add-on layout mapping.

use crate::bpsv::{parse_bpsv, Bpsv};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

pub const SYNTHETIC_MARKER_LINE: &str = "wowsync-synthetic/1";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileObs {
    Missing,
    Unreadable(String),
    Bytes(Vec<u8>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DirObs {
    Missing,
    PlainDir,
    NotPlain,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VariantObservation {
    pub folder_name: String,
    pub flavor_info: FileObs,
    pub build_info: FileObs,
    pub addons_dir: DirObs,
    /// `<install root>/.wowsync-synthetic` (slice gate, F-01).
    pub synthetic_marker: FileObs,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct ProductCode(String);

impl ProductCode {
    pub fn parse(s: &str) -> Option<Self> {
        let s = s.trim();
        let ok = !s.is_empty()
            && s.len() <= 32
            && s.bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_');
        ok.then(|| Self(s.to_string()))
    }
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Profile {
    pub product: &'static str,
    pub folder: &'static str,
    pub label: &'static str,
}

/// Only `wowf` (Forever) is known. It is not Classic Era.
pub const KNOWN_PROFILES: &[Profile] = &[Profile {
    product: "wowf",
    folder: "_forever_",
    label: "Forever",
}];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VariantIdentity {
    pub product: ProductCode,
    pub folder: String,
    pub build_version: Option<String>,
    pub profile: Option<&'static Profile>,
}

impl VariantIdentity {
    /// Canonical product label, e.g. "World of Warcraft: Forever (wowf)".
    pub fn display_label(&self) -> String {
        match self.profile {
            Some(p) => format!("World of Warcraft: {} ({})", p.label, self.product.as_str()),
            None => format!("Unfamiliar game version ({})", self.product.as_str()),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RefuseReason {
    FlavorMissing,
    FlavorUnreadable(String),
    FlavorUnparseable,
    InvalidProductCode,
    BuildInfo(String),
    ProductNotInBuildInfo,
    ProductAmbiguousInBuildInfo,
    ProductInactive,
    FolderMismatch,
    AddOnsMissing,
    /// F-01: the install root has no valid synthetic marker (Q-24).
    NotSyntheticInstall,
    ConfirmationRequired,
    StaleConfirmation,
    /// Reconfirmation offered for a different product or folder than the enrolled one.
    VariantChanged,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VariantVerdict {
    Recognized(VariantIdentity),
    Unfamiliar(VariantIdentity),
    Refused(RefuseReason),
}

fn column(b: &Bpsv, name: &str) -> Option<usize> {
    b.columns.iter().position(|c| c.eq_ignore_ascii_case(name))
}

fn marker_ok(obs: &FileObs) -> bool {
    match obs {
        FileObs::Bytes(b) => {
            let b = b.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(b);
            let first = b.split(|&c| c == b'\n').next().unwrap_or(&[]);
            let first = first.strip_suffix(b"\r").unwrap_or(first);
            first == SYNTHETIC_MARKER_LINE.as_bytes()
        }
        _ => false,
    }
}

/// Whether an install must carry the synthetic marker (D-28). Real installs need none by default;
/// the per-computer test mode switches to `Required` so only marker-carrying test folders enroll.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MarkerPolicy {
    #[default]
    NotRequired,
    Required,
}

impl MarkerPolicy {
    pub fn from_test_mode(test_mode: bool) -> Self {
        if test_mode {
            MarkerPolicy::Required
        } else {
            MarkerPolicy::NotRequired
        }
    }
}

/// Validates metadata (domain.md §2 table) and then, under `MarkerPolicy::Required`, the synthetic
/// marker. The marker is consumed here, after metadata errors, so no usable verdict exists
/// without it in test mode (F-01, D-28).
pub fn validate_variant(obs: &VariantObservation, policy: MarkerPolicy) -> VariantVerdict {
    use RefuseReason as R;
    use VariantVerdict::Refused;
    let flavor = match &obs.flavor_info {
        FileObs::Missing => return Refused(R::FlavorMissing),
        FileObs::Unreadable(e) => return Refused(R::FlavorUnreadable(e.clone())),
        FileObs::Bytes(b) => b,
    };
    let flavor = match parse_bpsv(flavor) {
        Ok(f) if f.columns.len() == 1 && !f.rows.is_empty() => f,
        _ => return Refused(R::FlavorUnparseable),
    };
    let Some(product) = ProductCode::parse(&flavor.rows[0][0]) else {
        return Refused(R::InvalidProductCode);
    };
    let build = match &obs.build_info {
        FileObs::Missing => return Refused(R::BuildInfo("missing".into())),
        FileObs::Unreadable(e) => return Refused(R::BuildInfo(format!("unreadable: {e}"))),
        FileObs::Bytes(b) => match parse_bpsv(b) {
            Ok(b) => b,
            Err(e) => return Refused(R::BuildInfo(format!("{e:?}"))),
        },
    };
    let (Some(pc), Some(ac)) = (column(&build, "Product"), column(&build, "Active")) else {
        return Refused(R::BuildInfo("lacks Product or Active column".into()));
    };
    let vc = column(&build, "Version");
    let matching: Vec<&Vec<String>> = build
        .rows
        .iter()
        .filter(|r| r[pc] == product.as_str())
        .collect();
    let row = match matching.as_slice() {
        [] => return Refused(R::ProductNotInBuildInfo),
        [r] => *r,
        _ => return Refused(R::ProductAmbiguousInBuildInfo),
    };
    if row[ac] != "1" {
        return Refused(R::ProductInactive);
    }
    let profile = KNOWN_PROFILES
        .iter()
        .find(|p| p.product == product.as_str());
    if let Some(p) = profile {
        if !obs.folder_name.eq_ignore_ascii_case(p.folder) {
            return Refused(R::FolderMismatch);
        }
    }
    if obs.addons_dir != DirObs::PlainDir {
        return Refused(R::AddOnsMissing);
    }
    if policy == MarkerPolicy::Required && !marker_ok(&obs.synthetic_marker) {
        return Refused(R::NotSyntheticInstall);
    }
    let build_version = vc
        .map(|i| row[i].trim().to_string())
        .filter(|v| !v.is_empty());
    let identity = VariantIdentity {
        product,
        folder: obs.folder_name.clone(),
        build_version,
        profile,
    };
    if profile.is_some() {
        VariantVerdict::Recognized(identity)
    } else {
        VariantVerdict::Unfamiliar(identity)
    }
}

/// What a person must confirm for an unfamiliar version: this digest ties the confirmation to
/// the exact product, folder and build observed, so a changed client is never covered by an old
/// confirmation.
pub fn identity_digest(i: &VariantIdentity) -> String {
    let mut h = Sha256::new();
    h.update(b"wowsync-identity/1\0");
    h.update(i.product.as_str().as_bytes());
    h.update(b"\0");
    h.update(i.folder.to_ascii_lowercase().as_bytes());
    h.update(b"\0");
    h.update(i.build_version.as_deref().unwrap_or("").as_bytes());
    crate::util::hex(&h.finalize())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuidedConfirmation {
    /// "This is the game version I mean."
    pub identity: bool,
    /// "Sync only this version's add-ons and account settings."
    pub scope: bool,
    /// The digest the person was shown (`PreviewVariant::digest`).
    pub digest: String,
}

/// Evidence stored with the local configuration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VariantValidation {
    /// `known` or `guided`.
    pub kind: String,
    pub product: String,
    pub folder: String,
    pub build_version: Option<String>,
    pub digest: String,
    pub identity_confirmed: bool,
    pub scope_confirmed: bool,
}

/// Turns a verdict and optional consent into stored evidence. A recognized version needs no
/// consent; an unfamiliar one needs both confirmations for the current digest.
pub fn confirm(
    v: &VariantVerdict,
    c: Option<&GuidedConfirmation>,
) -> std::result::Result<(VariantIdentity, VariantValidation), RefuseReason> {
    let (identity, unfamiliar) = match v {
        VariantVerdict::Refused(r) => return Err(r.clone()),
        VariantVerdict::Recognized(i) => (i, false),
        VariantVerdict::Unfamiliar(i) => (i, true),
    };
    let digest = identity_digest(identity);
    let (ic, sc) = match c {
        Some(c) => {
            if unfamiliar {
                if !c.identity || !c.scope {
                    return Err(RefuseReason::ConfirmationRequired);
                }
                if c.digest != digest {
                    return Err(RefuseReason::StaleConfirmation);
                }
            }
            (c.identity, c.scope)
        }
        None if unfamiliar => return Err(RefuseReason::ConfirmationRequired),
        None => (false, false),
    };
    Ok((
        identity.clone(),
        VariantValidation {
            kind: if unfamiliar { "guided" } else { "known" }.to_string(),
            product: identity.product.as_str().to_string(),
            folder: identity.folder.clone(),
            build_version: identity.build_version.clone(),
            digest,
            identity_confirmed: ic,
            scope_confirmed: sc,
        },
    ))
}

/// Re-checks an enrolled version each cycle: a different product, folder, or an unfamiliar one
/// whose confirmation is incomplete, stops it taking part until a person confirms again.
pub fn confirm_enrolled(
    v: &VariantVerdict,
    stored: &VariantValidation,
) -> std::result::Result<VariantIdentity, RefuseReason> {
    let (identity, unfamiliar) = match v {
        VariantVerdict::Refused(r) => return Err(r.clone()),
        VariantVerdict::Recognized(i) => (i, false),
        VariantVerdict::Unfamiliar(i) => (i, true),
    };
    if stored.product != identity.product.as_str() || stored.folder != identity.folder {
        return Err(RefuseReason::VariantChanged);
    }
    if unfamiliar != (stored.kind == "guided") {
        return Err(RefuseReason::StaleConfirmation);
    }
    if unfamiliar && !(stored.identity_confirmed && stored.scope_confirmed) {
        return Err(RefuseReason::ConfirmationRequired);
    }
    Ok(identity.clone())
}

/// Reads the files that identify a game version (read-only, bounded).
pub fn observe(install_root: &std::path::Path, folder: &str) -> VariantObservation {
    use wow_sync_adapters::probe::read_bytes_bounded;
    let file = |p: std::path::PathBuf| match std::fs::symlink_metadata(&p) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => FileObs::Missing,
        Err(e) => FileObs::Unreadable(e.to_string()),
        Ok(_) => match read_bytes_bounded(&p, 1024 * 1024) {
            Some(b) => FileObs::Bytes(b),
            None => FileObs::Unreadable("cannot be read".into()),
        },
    };
    let vdir = install_root.join(folder);
    let addons = vdir.join("Interface").join("AddOns");
    let addons_dir = match std::fs::symlink_metadata(&addons) {
        Err(_) => DirObs::Missing,
        Ok(m) if m.is_dir() && !m.file_type().is_symlink() => DirObs::PlainDir,
        Ok(_) => DirObs::NotPlain,
    };
    VariantObservation {
        folder_name: folder.to_string(),
        flavor_info: file(vdir.join(".flavor.info")),
        build_info: file(install_root.join(".build.info")),
        addons_dir,
        synthetic_marker: file(install_root.join(".wowsync-synthetic")),
    }
}

pub fn verdict(install_root: &std::path::Path, folder: &str) -> VariantVerdict {
    validate_variant(&observe(install_root, folder), MarkerPolicy::NotRequired)
}

/// Plain words for a refusal.
pub fn refuse_text(r: &RefuseReason) -> String {
    use RefuseReason as R;
    match r {
        R::FlavorMissing => {
            "This folder has no .flavor.info, so it does not look like a game version.".into()
        }
        R::FlavorUnreadable(e) => format!("The game version file could not be read: {e}"),
        R::FlavorUnparseable => {
            "The game version file is not in a form WoW Sync understands.".into()
        }
        R::InvalidProductCode => "The game version file names an invalid product.".into(),
        R::BuildInfo(e) => format!("The game's .build.info cannot be used: {e}"),
        R::ProductNotInBuildInfo => "The game's .build.info does not list this version.".into(),
        R::ProductAmbiguousInBuildInfo => {
            "The game's .build.info lists this version more than once.".into()
        }
        R::ProductInactive => "The game's .build.info says this version is not installed.".into(),
        R::FolderMismatch => "The folder name does not match the game version inside it.".into(),
        R::AddOnsMissing => "This version has no Interface\\AddOns folder.".into(),
        R::NotSyntheticInstall => "Test mode only accepts marked test folders.".into(),
        R::ConfirmationRequired => "Please confirm this game version first.".into(),
        R::StaleConfirmation => {
            "The game version changed since you confirmed it. Please confirm again.".into()
        }
        R::VariantChanged => "This is a different game version from the one set up.".into(),
    }
}
