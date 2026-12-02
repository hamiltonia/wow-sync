//! Snapshot descriptions and ids.
//!
//! A snapshot is one archive plus one small description file. The id sorts by creation time and
//! names the computer: `20261201T183005Z-ryzenfish-3f2a`.

use crate::util::{compact_utc, parse_compact_utc, random_hex};
use serde::{Deserialize, Serialize};

pub const FORMAT: u32 = 1;
pub const ARCHIVE_EXT: &str = "tar.zst";
pub const DESC_LIMIT: u64 = 64 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Addons,
    Settings,
}

impl Kind {
    pub fn dir(self) -> &'static str {
        match self {
            Kind::Addons => "addons",
            Kind::Settings => "settings",
        }
    }
    pub fn word(self) -> &'static str {
        match self {
            Kind::Addons => "add-ons",
            Kind::Settings => "settings",
        }
    }
}

/// What a snapshot is for. Only `Normal` snapshots can be current.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    /// Published as the group's new state.
    #[default]
    Normal,
    /// This computer's copy kept beside a settings conflict; never current.
    Conflict,
    /// Unshared settings kept before a save replaced them; never current.
    Preserved,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SnapshotDesc {
    pub format: u32,
    pub kind: Kind,
    pub id: String,
    /// The computer key (lowercase letters and digits).
    pub computer: String,
    pub computer_name: String,
    pub created_unix_ms: i64,
    /// Product code of the game version this snapshot belongs to (for example `wowf`).
    pub product: String,
    /// The id of the snapshot whose archive file holds the data. Equal to `id` unless this
    /// snapshot refers to an older archive (a restore, or keeping a conflicting copy).
    pub archive: String,
    pub size: u64,
    pub sha256: String,
    pub files: u64,
    /// Uncompressed bytes, an upper bound for extraction.
    pub bytes: u64,
    /// Settings: the settings snapshot this computer started from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<String>,
    /// Settings: the add-ons snapshot the settings were taken with.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub addons: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub restore_of: Option<String>,
    /// Settings restore: the settings snapshot that was current before the restore.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub restored_over: Option<String>,
    #[serde(default)]
    pub role: Role,
    /// Conflict copy: the group's snapshot it conflicts with.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conflict_with: Option<String>,
    /// Conflict copy: the user has chosen.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub resolved: bool,
    /// When another snapshot last referred to this one's archive; prune keeps it for an hour
    /// while that reference reaches other computers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub referenced_unix_ms: Option<i64>,
}

impl SnapshotDesc {
    pub fn archive_file_name(&self) -> String {
        archive_file_name(&self.archive)
    }
    /// Can this snapshot be the group's current one?
    pub fn eligible(&self) -> bool {
        self.role == Role::Normal
    }
    /// A conflict copy that still waits for the user's choice.
    pub fn unresolved_conflict(&self) -> bool {
        self.role == Role::Conflict && !self.resolved
    }
}

pub fn archive_file_name(archive_id: &str) -> String {
    format!("{archive_id}.{ARCHIVE_EXT}")
}

pub fn desc_file_name(id: &str) -> String {
    format!("{id}.json")
}

/// Lowercase letters and digits only, at most 24; never empty.
pub fn computer_key(name: &str) -> String {
    let mut k: String = name
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_lowercase())
        .take(24)
        .collect();
    if k.is_empty() {
        k = "computer".into();
    }
    k
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedId {
    pub secs: i64,
    pub computer: String,
}

pub fn parse_id(id: &str) -> Option<ParsedId> {
    let secs = parse_compact_utc(id.get(..16)?)?;
    let rest = id.get(16..)?.strip_prefix('-')?;
    let (key, suffix) = rest.rsplit_once('-')?;
    let key_ok = !key.is_empty()
        && key.len() <= 24
        && key
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit());
    let suffix_ok = suffix.len() == 4
        && suffix
            .bytes()
            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
    (key_ok && suffix_ok).then(|| ParsedId {
        secs,
        computer: key.to_string(),
    })
}

/// A new id for `computer`. It is later than `newest` (the newest id the computer can see, of any
/// kind), even if this computer's clock is behind, so that "newest wins" follows what the
/// computer actually saw.
pub fn new_id(now_ms: i64, computer: &str, newest: Option<&str>) -> String {
    let mut secs = now_ms.div_euclid(1000);
    if let Some(p) = newest.and_then(parse_id) {
        secs = secs.max(p.secs + 1);
    }
    format!("{}-{computer}-{}", compact_utc(secs), random_hex(2))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_parse_sort_and_are_later_than_the_newest_seen() {
        let a = new_id(1_796_149_805_000, "ryzenfish", None);
        let p = parse_id(&a).unwrap();
        assert_eq!(p.computer, "ryzenfish");
        // A computer whose clock is behind still creates a later id.
        let b = new_id(1_000_000_000_000, "laptop", Some(&a));
        assert!(b > a, "{b} should sort after {a}");
        assert_eq!(parse_id("garbage"), None);
        assert_eq!(parse_id("20261201T183005Z-ryzenfish-zzzz"), None);
        assert_eq!(computer_key("LENOVO FISH!"), "lenovofish");
        assert_eq!(computer_key("!!"), "computer");
    }
}
