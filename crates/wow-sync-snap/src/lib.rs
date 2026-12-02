//! Snapshot sync engine for WoW Sync.
//!
//! Two kinds of snapshot per game version: add-ons (`Interface\AddOns`) and account settings
//! (`WTF\Account`), published as tar + zstd archives with a small description file to a shared
//! folder. See the repository `SPEC.md` (version 2).
#![forbid(unsafe_code)]

pub mod archive;
pub mod bpsv;
pub mod desc;
pub mod discover;
pub mod engine;
pub mod error;
pub mod eval;
pub mod gate;
pub mod layout;
pub mod manifest;
pub mod messages;
pub mod ops;
pub mod service;
pub mod setup;
pub mod state;
pub mod status;
pub mod store;
pub mod util;
pub mod variant;

pub use desc::{Kind, Role};
pub use error::{Result, SnapError};
pub use gate::{SystemGate, WowGate, WowState};
pub use service::{Service, ServiceOptions};
pub use setup::{
    ComputerInfo, EnrollRequest, FolderCheck, GroupChoice, GroupListing, Setup, V04Summary,
    VariantInfo, VariantPreview,
};
pub use status::*;
pub use variant::GuidedConfirmation;
