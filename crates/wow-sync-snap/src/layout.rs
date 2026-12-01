//! Where things are in the shared folder.
//!
//! ```text
//! <Dropbox>\WoW Sync\<group>\v2\
//!     <variant>\addons\<id>.tar.zst   <id>.json
//!     <variant>\settings\<id>.tar.zst <id>.json
//!     computers\<key>.json            (one status file per computer)
//!     computers\<key>.removed.json    (a "removed from group" marker)
//! ```
//! The v0.4 data lives in `<Dropbox>\WoWSync\` (no space) and is never written here.

use crate::desc::Kind;
use std::path::{Path, PathBuf};

pub const ROOT_NAME: &str = "WoW Sync";
pub const V04_ROOT_NAME: &str = "WoWSync";
pub const FORMAT_DIR: &str = "v2";

pub fn root_dir(dropbox: &Path) -> PathBuf {
    dropbox.join(ROOT_NAME)
}

pub fn group_dir(dropbox: &Path, group: &str) -> PathBuf {
    root_dir(dropbox).join(group)
}

pub fn v2_dir(group_dir: &Path) -> PathBuf {
    group_dir.join(FORMAT_DIR)
}

pub fn variant_dir(group_dir: &Path, variant: &str) -> PathBuf {
    v2_dir(group_dir).join(variant)
}

pub fn kind_dir(group_dir: &Path, variant: &str, kind: Kind) -> PathBuf {
    variant_dir(group_dir, variant).join(kind.dir())
}

pub fn computers_dir(group_dir: &Path) -> PathBuf {
    v2_dir(group_dir).join("computers")
}

/// A folder name safe on every platform, from what a person typed. Never empty.
pub fn safe_folder_name(name: &str) -> String {
    let mut s: String = name
        .chars()
        .map(|c| {
            if c.is_control() || matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') {
                ' '
            } else {
                c
            }
        })
        .collect();
    s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    let s = s.trim_matches(|c: char| c == '.' || c == ' ').to_string();
    let s: String = s.chars().take(60).collect();
    let stem = s.split('.').next().unwrap_or("").to_ascii_lowercase();
    let reserved = matches!(stem.as_str(), "con" | "prn" | "aux" | "nul")
        || (stem.len() == 4
            && (stem.starts_with("com") || stem.starts_with("lpt"))
            && stem.as_bytes()[3].is_ascii_digit());
    if s.is_empty() {
        "Group".to_string()
    } else if reserved {
        format!("Group {s}")
    } else {
        s
    }
}
