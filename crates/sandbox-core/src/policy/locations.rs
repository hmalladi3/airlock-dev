//! Resolved locations and integrity of airlock's own files (POL-LOC).

use std::path::{Path, PathBuf};

use super::{EnvSnapshot, PolicyError};

/// airlock's own directories, resolved without trusting `$HOME`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Locations {
    pub home: PathBuf,
    pub config_dir: PathBuf,
    pub state_dir: PathBuf,
    pub cache_dir: PathBuf,
}

impl Locations {
    /// The home directory from the password database entry for the current uid (POL-LOC-001).
    pub fn home_from_passwd() -> std::io::Result<PathBuf> {
        todo!("POL-LOC-001")
    }

    /// Resolve the config, state and cache dirs from `home` and the `XDG_*` variables in `env`
    /// (POL-LOC-002, POL-LOC-003, POL-LOC-007). Never reads `$HOME`.
    pub fn resolve(home: &Path, env: &EnvSnapshot) -> Locations {
        let _ = (home, env);
        todo!("POL-LOC-002")
    }

    /// Fail if any of the dirs, canonicalized, lies inside `project`, `tmp` or a write grant
    /// (POL-LOC-004).
    pub fn check_placement(&self, project: &Path, tmp: &Path, write_grants: &[PathBuf]) -> Result<(), PolicyError> {
        let _ = (project, tmp, write_grants);
        todo!("POL-LOC-004")
    }
}

/// The type an integrity-checked path must have.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExpectedType {
    Dir,
    File,
}

/// One path that POL-LOC-005 checks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IntegrityItem {
    pub path: PathBuf,
    pub expected: ExpectedType,
    /// Optional items are skipped when absent; required ones fail when absent.
    pub optional: bool,
}

/// Verify ownership, mode, symlink status and type of each item (POL-LOC-005, POL-LOC-006).
pub fn check_integrity(items: &[IntegrityItem]) -> Result<(), PolicyError> {
    let _ = items;
    todo!("POL-LOC-005")
}

/// The items POL-LOC-005 lists for these locations: config, state and cache dirs, `<cache>/trust`
/// and `config.toml` when present, the trust store, and the managed bundle and signature if
/// configured.
pub fn integrity_items(loc: &Locations, managed_bundle: Option<&Path>) -> Vec<IntegrityItem> {
    let _ = (loc, managed_bundle);
    todo!("POL-LOC-005")
}
