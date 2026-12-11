//! The project guard (GATE-GRD): git hooks, git config and run-on-open files.

use std::path::{Path, PathBuf};

use super::engine::Overlay;
use crate::audit::Event;

/// Whether `key` (git's `section[.subsection].name` form) is dangerous (GATE-GRD-003).
// @spec GATE-GRD-003
pub fn is_dangerous_key(key: &str) -> bool {
    let _ = key;
    todo!()
}

/// The guarded set resolved at session start (GATE-GRD-001/002).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GuardSet {
    /// `None` when no repository exists or the git dir is outside the project.
    pub gitdir: Option<PathBuf>,
    pub hooks_dir: Option<PathBuf>,
    pub config_files: Vec<PathBuf>,
    pub review_files: Vec<PathBuf>,
}

// @spec GATE-GRD-001, GATE-GRD-002
pub fn resolve_set(project: &Path, review_globs: &[String]) -> GuardSet {
    let _ = (project, review_globs);
    todo!()
}

/// Rewrite `current` with every dangerous key restored to its value in `snapshot`, keeping
/// other changes and formatting. `None` when no dangerous key differs. Returns the new bytes
/// and the reverted key names.
pub fn revert_config(snapshot: &[u8], current: &[u8]) -> Option<(Vec<u8>, Vec<String>)> {
    let _ = (snapshot, current);
    todo!()
}

pub trait GuardHooks: Send + Sync {
    fn audit(&self, ev: Event);
    /// A warning notice for the CLI (CLI-OUT-002).
    fn notice(&self, text: &str);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WatchMode {
    Native,
    /// Behave as if no watch could be established (GATE-GRD-008).
    Unavailable,
}

/// What the guard did this session.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Report {
    /// Hook names quarantined.
    pub quarantined: Vec<String>,
    /// Config files and the keys reverted in each.
    pub reverted: Vec<(PathBuf, Vec<String>)>,
    pub review_changed: Vec<PathBuf>,
}

impl Report {
    pub fn is_empty(&self) -> bool {
        self.quarantined.is_empty() && self.reverted.is_empty() && self.review_changed.is_empty()
    }
}

pub struct Guard {
    _p: (),
}

impl Guard {
    /// Snapshot the guarded set into `<state dir>/guard/<session>/` and start watching.
    // @spec GATE-GRD-004, GATE-GRD-005, GATE-GRD-006, GATE-GRD-008, GATE-GRD-009, GATE-GRD-010, GATE-GRD-011, GATE-GRD-016
    pub fn start(project: &Path, state_dir: &Path, session: &str, review_globs: &[String], mode: WatchMode, hooks: std::sync::Arc<dyn GuardHooks>) -> std::io::Result<Guard> {
        let _ = (project, state_dir, session, review_globs, mode, hooks);
        todo!()
    }
    /// Compare every guarded file with its snapshot (watch overflow or error).
    // @spec GATE-GRD-007
    pub fn rescan(&self) {
        todo!()
    }
    /// The final sweep at shutdown (GATE-GRD-012).
    // @spec GATE-GRD-012
    pub fn final_sweep(&self) -> Report {
        todo!()
    }
    /// The session became degraded: the guard keeps quarantining and reverting (GATE-GRD-016).
    pub fn set_degraded(&self) {
        todo!()
    }
    pub fn report(&self) -> Report {
        todo!()
    }
    /// The session-end review overlay (GATE-GRD-014).
    // @spec GATE-GRD-014
    pub fn review_interactive(&self, overlay: &dyn Overlay) {
        let _ = overlay;
        todo!()
    }
    /// The non-interactive summary line(s) for stderr (GATE-GRD-015).
    // @spec GATE-GRD-015
    pub fn review_noninteractive(&self) -> String {
        todo!()
    }
    pub fn stop(self) {}
}

/// Quarantine items left by sessions without a seal: (session, count) (GATE-GRD-013).
// @spec GATE-GRD-013
pub fn leftovers(state_dir: &Path, sessions_dir: &Path) -> Vec<(String, usize)> {
    let _ = (state_dir, sessions_dir);
    todo!()
}

/// The startup message for leftovers.
pub fn leftovers_message(items: &[(String, usize)]) -> Option<String> {
    let _ = items;
    todo!()
}
