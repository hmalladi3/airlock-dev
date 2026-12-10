//! Project policy trust (POL-TRUST).

use std::path::{Path, PathBuf};

use super::PolicyError;

/// One trusted version of a project's `airlock.toml`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrustEntry {
    pub sha256: [u8; 32],
    pub snapshot: Vec<u8>,
}

/// The trust store under `<state dir>/trust/` (POL-TRUST-001).
#[derive(Debug)]
pub struct TrustStore {
    pub dir: PathBuf,
}

impl TrustStore {
    pub fn open(state_dir: &Path) -> std::io::Result<TrustStore> {
        let _ = state_dir;
        todo!("POL-TRUST-001")
    }
    pub fn get(&self, project_root: &Path) -> std::io::Result<Option<TrustEntry>> {
        let _ = project_root;
        todo!("POL-TRUST-001")
    }
    /// Replace the entry for `project_root` (POL-TRUST-010).
    pub fn set(&self, project_root: &Path, bytes: &[u8]) -> std::io::Result<()> {
        let _ = (project_root, bytes);
        todo!("POL-TRUST-010")
    }
    pub fn remove(&self, project_root: &Path) -> std::io::Result<()> {
        let _ = project_root;
        todo!("POL-TRUST-007")
    }
}

/// The project file's bytes, read once (POL-TRUST-002, POL-TRUST-003).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectFile {
    pub path: PathBuf,
    pub bytes: Vec<u8>,
    pub sha256: [u8; 32],
}

impl ProjectFile {
    /// `Ok(None)` when `airlock.toml` is absent.
    pub fn load(project_root: &Path) -> Result<Option<ProjectFile>, PolicyError> {
        let _ = project_root;
        todo!("POL-TRUST-002")
    }
}

/// What the developer is shown before approving a project file (POL-TRUST-005).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReviewRequest {
    /// The escaped file, or an escaped diff against the trusted snapshot.
    pub display: String,
    pub is_diff: bool,
    /// The effective grants the project layer adds, one per line.
    pub effective_grants: Vec<String>,
    /// Number of characters flagged by POL-TRUST-006.
    pub flagged_chars: usize,
}

/// The developer's side of the trust gate. The CLI implements it on the terminal.
pub trait Reviewer {
    fn approve(&mut self, req: &ReviewRequest) -> bool;
    fn confirm_removal(&mut self, project_root: &Path) -> bool;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrustOutcome {
    NoProjectFile,
    AlreadyTrusted,
    Approved,
    RemovalConfirmed,
}

/// Run the trust gate for the project file (POL-TRUST-004 to POL-TRUST-008, POL-TRUST-010).
pub fn trust_gate(
    store: &TrustStore,
    project_root: &Path,
    file: Option<&ProjectFile>,
    interactive: bool,
    reviewer: &mut dyn Reviewer,
) -> Result<TrustOutcome, PolicyError> {
    let _ = (store, project_root, file, interactive, reviewer);
    todo!("POL-TRUST-004")
}

/// Text made safe for review display, with the count of flagged characters (POL-TRUST-006).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Escaped {
    pub text: String,
    pub flagged: usize,
}

pub fn escape_for_review(text: &str) -> Escaped {
    let _ = text;
    todo!("POL-TRUST-006")
}
