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

#[cfg(test)]
mod tests {
    use super::*;

    const BUILD: &str = "1.15.8.12345";

    fn obs(product: &str, folder: &str) -> VariantObservation {
        VariantObservation {
            folder_name: folder.to_string(),
            flavor_info: FileObs::Bytes(format!("Product!STRING:0\n{product}\n").into_bytes()),
            build_info: FileObs::Bytes(
                format!("Product!STRING:0|Active!DEC:1|Version!STRING:0\n{product}|1|{BUILD}\n")
                    .into_bytes(),
            ),
            addons_dir: DirObs::PlainDir,
            synthetic_marker: FileObs::Bytes(format!("{SYNTHETIC_MARKER_LINE}\n").into_bytes()),
        }
    }

    fn forever() -> VariantObservation {
        obs("wowf", "_forever_")
    }

    fn validate(o: &VariantObservation) -> VariantVerdict {
        validate_variant(o, MarkerPolicy::NotRequired)
    }

    fn with_flavor(mut o: VariantObservation, bytes: &[u8]) -> VariantObservation {
        o.flavor_info = FileObs::Bytes(bytes.to_vec());
        o
    }

    fn refused(o: &VariantObservation) -> RefuseReason {
        match validate(o) {
            VariantVerdict::Refused(r) => r,
            other => panic!("expected refusal, got {other:?}"),
        }
    }

    fn unfamiliar() -> (VariantVerdict, VariantIdentity) {
        let v = validate(&obs("wow_test", "_test_"));
        let VariantVerdict::Unfamiliar(id) = v.clone() else {
            panic!("{v:?}")
        };
        (v, id)
    }

    fn full(id: &VariantIdentity) -> GuidedConfirmation {
        GuidedConfirmation {
            identity: true,
            scope: true,
            digest: identity_digest(id),
        }
    }

    #[test]
    fn forever_metadata_is_recognized() {
        match validate(&forever()) {
            VariantVerdict::Recognized(id) => {
                assert_eq!(id.product.as_str(), "wowf");
                assert_eq!(id.folder, "_forever_");
                assert_eq!(id.build_version.as_deref(), Some(BUILD));
                assert_eq!(id.profile.map(|p| p.label), Some("Forever"));
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn flavor_build_info_disagreement_refused() {
        let mut o = forever();
        o.build_info =
            FileObs::Bytes(b"Product!STRING:0|Active!DEC:1\nwow_classic_era|1\n".to_vec());
        assert_eq!(refused(&o), RefuseReason::ProductNotInBuildInfo);
    }

    #[test]
    fn missing_flavor_info_refused() {
        let mut o = forever();
        o.flavor_info = FileObs::Missing;
        assert_eq!(refused(&o), RefuseReason::FlavorMissing);
        o.flavor_info = FileObs::Unreadable("denied".into());
        assert!(matches!(refused(&o), RefuseReason::FlavorUnreadable(_)));
        assert_eq!(
            refused(&with_flavor(o.clone(), b"A!S:0|B!S:0\nx|y\n")),
            RefuseReason::FlavorUnparseable
        );
        assert_eq!(
            refused(&with_flavor(o, b"A!S:0\n")),
            RefuseReason::FlavorUnparseable
        );
    }

    #[test]
    fn inactive_product_refused() {
        let mut o = forever();
        o.build_info = FileObs::Bytes(b"Product!STRING:0|Active!DEC:1\nwowf|0\n".to_vec());
        assert_eq!(refused(&o), RefuseReason::ProductInactive);
    }

    #[test]
    fn ambiguous_build_rows_refused() {
        let mut o = forever();
        o.build_info = FileObs::Bytes(b"Product!STRING:0|Active!DEC:1\nwowf|1\nwowf|1\n".to_vec());
        assert_eq!(refused(&o), RefuseReason::ProductAmbiguousInBuildInfo);
        o.build_info = FileObs::Bytes(b"Product!STRING:0|Other!DEC:1\nwowf|1\n".to_vec());
        assert!(matches!(refused(&o), RefuseReason::BuildInfo(_)));
        o.build_info = FileObs::Missing;
        assert!(matches!(refused(&o), RefuseReason::BuildInfo(_)));
    }

    #[test]
    fn known_product_in_wrong_folder_refused() {
        assert_eq!(
            refused(&obs("wowf", "_classic_era_")),
            RefuseReason::FolderMismatch
        );
        let mut o = obs("wowf", "_forever_");
        o.addons_dir = DirObs::NotPlain;
        assert_eq!(refused(&o), RefuseReason::AddOnsMissing);
        o.addons_dir = DirObs::Missing;
        assert_eq!(refused(&o), RefuseReason::AddOnsMissing);
    }

    #[test]
    fn invalid_product_code_refused() {
        for bad in ["WoWF", "wow-f", "", &"a".repeat(33)] {
            let o = with_flavor(forever(), format!("Product!STRING:0\n{bad}\n").as_bytes());
            assert!(
                matches!(
                    refused(&o),
                    RefuseReason::InvalidProductCode | RefuseReason::FlavorUnparseable
                ),
                "{bad:?}"
            );
        }
        let o = with_flavor(forever(), b"Product!STRING:0\nWoWF\n");
        assert_eq!(refused(&o), RefuseReason::InvalidProductCode);
    }

    #[test]
    fn unfamiliar_product_requires_confirmation() {
        let (v, id) = unfamiliar();
        assert_eq!(
            confirm(&v, None).unwrap_err(),
            RefuseReason::ConfirmationRequired
        );
        let half = GuidedConfirmation {
            scope: false,
            ..full(&id)
        };
        assert_eq!(
            confirm(&v, Some(&half)).unwrap_err(),
            RefuseReason::ConfirmationRequired
        );
        let half = GuidedConfirmation {
            identity: false,
            ..full(&id)
        };
        assert_eq!(
            confirm(&v, Some(&half)).unwrap_err(),
            RefuseReason::ConfirmationRequired
        );
        let (_, stored) = confirm(&v, Some(&full(&id))).unwrap();
        assert_eq!(stored.kind, "guided");
        assert!(stored.identity_confirmed && stored.scope_confirmed);
        assert_eq!(stored.digest, identity_digest(&id));
        // A recognized version needs no consent.
        let known = validate(&forever());
        assert_eq!(confirm(&known, None).unwrap().1.kind, "known");
    }

    #[test]
    fn wowf_label_is_forever_not_classic_era() {
        let p = &KNOWN_PROFILES[0];
        assert_eq!(p.label, "Forever");
        assert_eq!(p.product, "wowf");
        assert_eq!(p.folder, "_forever_");
        assert!(!p.label.to_lowercase().contains("classic"));
        assert_eq!(KNOWN_PROFILES.len(), 1);
        let VariantVerdict::Recognized(id) = validate(&forever()) else {
            panic!()
        };
        assert_eq!(id.display_label(), "World of Warcraft: Forever (wowf)");
        let (_, u) = unfamiliar();
        assert_eq!(u.display_label(), "Unfamiliar game version (wow_test)");
        // Classic Era's own product is never recognized as Forever.
        assert!(matches!(
            validate(&obs("wow_classic_era", "_classic_era_")),
            VariantVerdict::Unfamiliar(_)
        ));
    }

    #[test]
    fn refused_metadata_cannot_be_confirmed_even_with_full_consent() {
        let (_, id) = unfamiliar();
        let c = full(&id);
        for r in [
            RefuseReason::ProductInactive,
            RefuseReason::FolderMismatch,
            RefuseReason::AddOnsMissing,
        ] {
            let v = VariantVerdict::Refused(r.clone());
            assert_eq!(confirm(&v, Some(&c)).unwrap_err(), r);
        }
        let mut o = obs("wow_test", "_test_");
        o.build_info = FileObs::Bytes(b"Product!STRING:0|Active!DEC:1\nwow_test|0\n".to_vec());
        assert_eq!(
            confirm(&validate(&o), Some(&c)).unwrap_err(),
            RefuseReason::ProductInactive
        );
    }

    #[test]
    fn consent_alone_does_not_confirm() {
        let (v, _) = unfamiliar();
        // A GUI "OK" press with nothing ticked and no digest never confirms.
        let consent = GuidedConfirmation {
            identity: false,
            scope: false,
            digest: String::new(),
        };
        assert!(confirm(&v, Some(&consent)).is_err());
        // Ticks without the digest of what was shown never confirm either.
        let ticks_only = GuidedConfirmation {
            identity: true,
            scope: true,
            digest: String::new(),
        };
        assert_eq!(
            confirm(&v, Some(&ticks_only)).unwrap_err(),
            RefuseReason::StaleConfirmation
        );
    }

    #[test]
    fn stale_digest_rejected() {
        let (v, id) = unfamiliar();
        let c = full(&id);
        assert!(confirm(&v, Some(&c)).is_ok());
        // The client was updated, or another folder was picked, after the person confirmed.
        let mut newer = obs("wow_test", "_test_");
        newer.build_info = FileObs::Bytes(
            b"Product!STRING:0|Active!DEC:1|Version!STRING:0\nwow_test|1|2.0.0.1\n".to_vec(),
        );
        assert_eq!(
            confirm(&validate(&newer), Some(&c)).unwrap_err(),
            RefuseReason::StaleConfirmation
        );
        let moved = validate(&obs("wow_test", "_test2_"));
        assert_eq!(
            confirm(&moved, Some(&c)).unwrap_err(),
            RefuseReason::StaleConfirmation
        );
        let other_product = validate(&obs("wow_other", "_test_"));
        assert_eq!(
            confirm(&other_product, Some(&c)).unwrap_err(),
            RefuseReason::StaleConfirmation
        );
    }

    #[test]
    fn unmarked_install_is_accepted_by_default() {
        for mut base in [forever(), obs("wow_test", "_test_")] {
            base.synthetic_marker = FileObs::Missing;
            assert!(!matches!(validate(&base), VariantVerdict::Refused(_)));
            assert_eq!(
                validate_variant(&base, MarkerPolicy::default()),
                validate(&base)
            );
        }
        assert_eq!(
            MarkerPolicy::from_test_mode(false),
            MarkerPolicy::NotRequired
        );
        assert_eq!(MarkerPolicy::from_test_mode(true), MarkerPolicy::Required);
    }

    #[test]
    fn required_policy_refuses_missing_wrong_or_bom_prefixed_markers() {
        let required = |o: &VariantObservation| validate_variant(o, MarkerPolicy::Required);
        let bad_markers = [
            FileObs::Missing,
            FileObs::Unreadable("denied".into()),
            FileObs::Bytes(b"wowsync-synthetic/2\n".to_vec()),
            FileObs::Bytes(b"\nwowsync-synthetic/1\n".to_vec()),
            FileObs::Bytes(b"real install".to_vec()),
            FileObs::Bytes(Vec::new()),
        ];
        for base in [forever(), obs("wow_test", "_test_")] {
            assert!(!matches!(required(&base), VariantVerdict::Refused(_)));
            for m in &bad_markers {
                let mut o = base.clone();
                o.synthetic_marker = m.clone();
                assert_eq!(
                    required(&o),
                    VariantVerdict::Refused(RefuseReason::NotSyntheticInstall),
                    "{m:?}"
                );
            }
            for ok in [
                b"wowsync-synthetic/1".to_vec(),
                b"wowsync-synthetic/1\r\nextra\n".to_vec(),
                b"\xEF\xBB\xBFwowsync-synthetic/1\n".to_vec(),
            ] {
                let mut o = base.clone();
                o.synthetic_marker = FileObs::Bytes(ok);
                assert!(!matches!(required(&o), VariantVerdict::Refused(_)));
            }
        }
        // Metadata errors keep priority over the marker.
        let mut o = forever();
        o.synthetic_marker = FileObs::Missing;
        o.flavor_info = FileObs::Missing;
        assert_eq!(
            required(&o),
            VariantVerdict::Refused(RefuseReason::FlavorMissing)
        );
    }

    #[test]
    fn enrolled_version_stops_for_a_changed_product_folder_or_class() {
        let (v, id) = unfamiliar();
        let (_, stored) = confirm(&v, Some(&full(&id))).unwrap();
        assert!(confirm_enrolled(&v, &stored).is_ok());
        let other = validate(&obs("wow_other", "_test_"));
        assert_eq!(
            confirm_enrolled(&other, &stored).unwrap_err(),
            RefuseReason::VariantChanged
        );
        let moved = validate(&obs("wow_test", "_other_"));
        assert_eq!(
            confirm_enrolled(&moved, &stored).unwrap_err(),
            RefuseReason::VariantChanged
        );
        let mut as_known = stored.clone();
        as_known.kind = "known".into();
        assert_eq!(
            confirm_enrolled(&v, &as_known).unwrap_err(),
            RefuseReason::StaleConfirmation
        );
        let mut unconfirmed = stored.clone();
        unconfirmed.scope_confirmed = false;
        assert_eq!(
            confirm_enrolled(&v, &unconfirmed).unwrap_err(),
            RefuseReason::ConfirmationRequired
        );
        let refused = VariantVerdict::Refused(RefuseReason::ProductInactive);
        assert_eq!(
            confirm_enrolled(&refused, &stored).unwrap_err(),
            RefuseReason::ProductInactive
        );
        // A later add-on folder or build change does not strand an enrolled version.
        let mut newer = obs("wow_test", "_test_");
        newer.build_info = FileObs::Bytes(
            b"Product!STRING:0|Active!DEC:1|Version!STRING:0\nwow_test|1|2.0.0.1\n".to_vec(),
        );
        assert!(confirm_enrolled(&validate(&newer), &stored).is_ok());
    }

    #[test]
    fn refusal_text_is_plain_and_names_no_internals() {
        for r in [
            RefuseReason::FlavorMissing,
            RefuseReason::ProductInactive,
            RefuseReason::FolderMismatch,
            RefuseReason::ConfirmationRequired,
            RefuseReason::StaleConfirmation,
            RefuseReason::VariantChanged,
        ] {
            let t = refuse_text(&r);
            assert!(
                !t.is_empty() && !t.contains("Refuse") && !t.contains('{'),
                "{t}"
            );
        }
    }
}
