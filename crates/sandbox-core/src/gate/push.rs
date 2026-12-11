//! Git push classification and the forgery-resistant ancestry walk (GATE-PUSH).

use std::path::Path;
use std::time::Duration;

use super::PushKind;

/// The body prefix limit (GATE-BUF-001, GATE-PUSH-004).
pub const SECTION_LIMIT: usize = 64 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Command {
    pub old: String,
    pub new: String,
    pub refname: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Malformed {
    Malformed,
    TooLarge,
}

/// Parse the decoded body's command section (GATE-PUSH-001 to -004). `complete` says whether
/// `body` holds the whole body or only a prefix.
// @spec GATE-PUSH-001, GATE-PUSH-002, GATE-PUSH-003, GATE-PUSH-004
pub fn parse_commands(body: &[u8], complete: bool) -> Result<Vec<Command>, Malformed> {
    let _ = (body, complete);
    todo!()
}

/// Limits for the ancestry walk (GATE-PUSH-008).
#[derive(Debug, Clone, Copy)]
pub struct WalkLimits {
    pub max_commits: usize,
    pub max_time: Duration,
}

impl Default for WalkLimits {
    fn default() -> Self {
        WalkLimits { max_commits: 100_000, max_time: Duration::from_millis(200) }
    }
}

/// Whether `old` is an ancestor of `new` in the repository whose git dir is `gitdir`, reading
/// only hash-verified loose and packed objects. `None` when it can't be decided (missing or
/// corrupt object, shallow repository, limits hit).
// @spec GATE-PUSH-007
pub fn is_ancestor(gitdir: &Path, old: &str, new: &str, limits: WalkLimits) -> Option<bool> {
    let _ = (gitdir, old, new, limits);
    todo!()
}

/// The push classes of `commands` (GATE-PUSH-005/006/008).
// @spec GATE-PUSH-005, GATE-PUSH-006, GATE-PUSH-008
pub fn classify(commands: &[Command], gitdir: &Path, protected: &[String], limits: WalkLimits) -> Vec<PushKind> {
    let _ = (commands, gitdir, protected, limits);
    todo!()
}
