//! Errors shared by the whole crate.

use std::fmt;

/// Why an operation did not happen or did not finish. A failed operation leaves the live
/// folders as they were.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SnapError {
    /// The game is running (or cannot be shown to be closed); nothing was changed.
    WowRunning,
    /// The request is not allowed in the current state. The text says why, in plain words.
    Refused(String),
    /// Something asked for does not exist (a snapshot, a group, a computer).
    NotFound(String),
    /// Shared data is still arriving (a missing description, a short archive).
    Incomplete(String),
    /// A decision is pending and must be made first.
    NeedsChoice(String),
    /// The archive failed its hash check or its entry guard. Nothing was applied.
    Corrupt(String),
    /// The shared data was written by a newer version of the app.
    NewerFormat,
    /// A file operation failed.
    Io(String),
    /// Retention below the minimum of 1.
    RetentionTooLow,
    /// The service is stopping; the operation was abandoned cleanly.
    Cancelled,
}

pub type Result<T> = std::result::Result<T, SnapError>;

impl fmt::Display for SnapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SnapError::WowRunning => write!(f, "World of Warcraft is running. Close it first."),
            SnapError::Refused(s)
            | SnapError::NotFound(s)
            | SnapError::Incomplete(s)
            | SnapError::NeedsChoice(s)
            | SnapError::Corrupt(s)
            | SnapError::Io(s) => write!(f, "{s}"),
            SnapError::NewerFormat => write!(
                f,
                "The shared data was written by a newer version of WoW Sync. Update the app."
            ),
            SnapError::RetentionTooLow => write!(f, "Keep at least 1 snapshot."),
            SnapError::Cancelled => write!(f, "Cancelled."),
        }
    }
}

impl std::error::Error for SnapError {}

impl From<std::io::Error> for SnapError {
    fn from(e: std::io::Error) -> Self {
        SnapError::Io(e.to_string())
    }
}

pub(crate) fn io_at(path: &std::path::Path, e: &std::io::Error) -> SnapError {
    SnapError::Io(format!("{}: {e}", path.display()))
}
