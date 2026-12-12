//! EARS citation check (REL-CI-002).

use std::path::Path;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Problem {
    /// Code or a test cites an ID that no spec defines: (file, line, id).
    UnknownId(String, usize, String),
    /// A spec marked `[x]` has no test citing it.
    Untested(String),
}

/// Scan `docs/specs/*.md` and the `@spec` annotations under `crates/` and `xtask/`.
// @spec REL-CI-002
pub fn check(repo: &Path) -> Vec<Problem> {
    let _ = repo;
    todo!()
}
