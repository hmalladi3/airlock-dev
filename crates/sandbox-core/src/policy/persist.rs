//! Persisting policy writes to `airlock.toml` (POL-PERSIST).

use std::path::{Path, PathBuf};

use super::trust::TrustStore;

/// A `policy.persisted` audit event as POL reports it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PersistEvent {
    Written { file: PathBuf, entry: String, new_hash: [u8; 32] },
    RefusedUntrustedChange { file: PathBuf },
}

/// Refusal carrying the diff against the trusted snapshot (POL-PERSIST-002).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PersistRefusal {
    pub diff: String,
}

#[derive(Debug)]
pub enum PersistError {
    Refused(PersistRefusal),
    Io(std::io::Error),
    /// The project directory is no longer the session's `{project}` (POL-PERSIST-003 step 1).
    ProjectMoved,
}

/// The writer for `airlock.toml`.
pub struct PolicyWriter<'a> {
    pub project_root: PathBuf,
    /// Device and inode of `{project}` at session start.
    pub project_id: (u64, u64),
    pub store: &'a TrustStore,
    /// Preset hint applied this session, if any (POL-PERSIST-006).
    pub preset_hint: Option<String>,
    pub audit: &'a mut dyn FnMut(PersistEvent),
}

impl PolicyWriter<'_> {
    /// Add `host` to `network.allow` (break-glass "allowlist").
    pub fn add_network_allow(&mut self, host: &str) -> Result<(), PersistError> {
        let _ = host;
        todo!("POL-PERSIST-001")
    }

    /// Write a whole new file (`airlock init`).
    pub fn write_new(&mut self, content: &str) -> Result<(), PersistError> {
        let _ = content;
        todo!("POL-PERSIST-003")
    }
}

/// Device and inode of a directory, for [`PolicyWriter::project_id`].
pub fn dir_id(path: &Path) -> std::io::Result<(u64, u64)> {
    let _ = path;
    todo!("POL-PERSIST-003")
}
