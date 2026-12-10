//! Sessions directory, index, id resolution and retention (AUD-STORE, AUD-ANCHOR-002).

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use super::AuditError;
use super::writer::SealStatus;

/// Verify the sessions directory's owner, mode `0700` and non-symlink status (AUD-STORE-002).
pub fn check_sessions_dir(dir: &Path) -> Result<(), AuditError> {
    let _ = dir;
    todo!("AUD-STORE-002")
}

/// One line of `<state dir>/sessions/index.jsonl`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndexEntry {
    pub session_id: String,
    pub start: SystemTime,
    pub end: SystemTime,
    pub status: SealStatus,
    pub final_hash: [u8; 32],
}

/// AUD-ANCHOR-002.
pub fn append_index(sessions_dir: &Path, entry: &IndexEntry) -> Result<(), AuditError> {
    let _ = (sessions_dir, entry);
    todo!("AUD-ANCHOR-002")
}

pub fn read_index(sessions_dir: &Path) -> Result<Vec<IndexEntry>, AuditError> {
    let _ = sessions_dir;
    todo!("AUD-ANCHOR-002")
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResolveError {
    NotFound,
    Ambiguous(Vec<String>),
}

/// Resolve a unique id prefix or `last` to a log path (AUD-STORE-005).
pub fn resolve_session(sessions_dir: &Path, query: &str) -> Result<PathBuf, ResolveError> {
    let _ = (sessions_dir, query);
    todo!("AUD-STORE-005")
}

/// Retention limits (AUD-STORE-006, AUD-STORE-009).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Retention {
    pub max_age_days: u32,
    pub keep_newest: u32,
    pub max_bytes: u64,
}

impl Retention {
    /// 30 days, 20 sessions, 1 GiB.
    pub fn defaults() -> Retention {
        todo!("AUD-STORE-006")
    }

    /// Apply `[audit]` settings, never going below the floor (AUD-STORE-009).
    pub fn from_config(days: Option<u32>, sessions: Option<u32>, max_bytes: Option<u64>) -> Retention {
        let _ = (days, sessions, max_bytes);
        todo!("AUD-STORE-009")
    }
}

/// Prune under the prune lock, skipping locked logs; returns the deleted session ids
/// (AUD-STORE-006 to AUD-STORE-008).
pub fn prune(sessions_dir: &Path, now: SystemTime, retention: Retention) -> Result<Vec<String>, AuditError> {
    let _ = (sessions_dir, now, retention);
    todo!("AUD-STORE-006")
}
