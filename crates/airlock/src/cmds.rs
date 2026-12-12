//! `policy`, `sessions`, `export`, `guard review` and `doctor` (CLI-POL, CLI-SES, CLI-GRD,
//! CLI-DOC).

use std::path::{Path, PathBuf};

use sandbox_core::policy::{EnvSnapshot, Locations, Platform};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outcome {
    pub code: i32,
    pub output: String,
}

/// What the read-only commands see.
pub struct Ctx {
    pub cwd: PathBuf,
    pub locations: Locations,
    pub platform: Platform,
    pub env: EnvSnapshot,
    pub interactive: bool,
    pub path_dirs: Vec<PathBuf>,
}

// @spec CLI-POL-001, CLI-POL-002
pub fn policy_explain(ctx: &Ctx, json: bool) -> Outcome {
    let _ = (ctx, json);
    todo!()
}

// @spec CLI-POL-003
pub fn policy_trust(
    ctx: &Ctx,
    reviewer: &mut dyn sandbox_core::policy::trust::Reviewer,
) -> Outcome {
    let _ = (ctx, reviewer);
    todo!()
}

// @spec CLI-POL-004
pub fn policy_check(ctx: &Ctx) -> Outcome {
    let _ = ctx;
    todo!()
}

/// Resolve a session `<id>` (prefix or `last`) to its log.
// @spec CLI-CMD-004
pub fn resolve_id(sessions_dir: &Path, id: &str) -> Result<PathBuf, String> {
    let _ = (sessions_dir, id);
    todo!()
}

// @spec CLI-SES-001
pub fn sessions(sessions_dir: &Path, limit: Option<usize>, json: bool) -> Outcome {
    let _ = (sessions_dir, limit, json);
    todo!()
}

/// Write `bytes` to `out` (exclusive create) or return them for stdout.
// @spec CLI-SES-002
pub fn export_output(
    bytes: &[u8],
    out: Option<&Path>,
    stdout: &mut dyn std::io::Write,
) -> Result<(), String> {
    let _ = (bytes, out, stdout);
    todo!()
}

/// A finished session's guard items, as GATE stored them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuardSession {
    pub session_id: String,
    pub project: PathBuf,
    /// Device and inode of the project directory at session start.
    pub project_id: (u64, u64),
    pub unresolved: usize,
}

/// GATE's stored guard state and its review (cross-segment seam: see TODO).
pub trait GuardSessions {
    /// Sessions with stored guard items, oldest first.
    fn list(&self) -> Vec<GuardSession>;
    /// Run GATE's review overlay and safe file operations on the session's items.
    fn review(&self, session: &GuardSession) -> Result<(), String>;
}

// @spec CLI-GRD-001, CLI-GRD-002, CLI-GRD-003
pub fn guard_review(id: Option<&str>, interactive: bool, store: &dyn GuardSessions) -> Outcome {
    let _ = (id, interactive, store);
    todo!()
}

// @spec CLI-DOC-001, CLI-DOC-002
pub fn doctor(ctx: &Ctx) -> Outcome {
    let _ = ctx;
    todo!()
}
