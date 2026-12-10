//! Path grammar, canonicalization and component-wise comparison (POL-PATH).

use std::path::{Path, PathBuf};

use super::PolicyError;

/// Values for the path tokens (POL-PATH-001).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tokens {
    pub home: PathBuf,
    pub project: PathBuf,
    pub tmp: PathBuf,
}

/// Expand `~`, `{home}`, `{project}` and `{tmp}`, then check the result is absolute with no
/// empty or `..` components (POL-PATH-001, POL-PATH-002). Never expands environment variables.
pub fn expand(raw: &str, tokens: &Tokens) -> Result<PathBuf, PolicyError> {
    let _ = (raw, tokens);
    todo!("POL-PATH-001")
}

/// Resolve symlinks in the longest existing prefix and append the rest literally (POL-PATH-003).
pub fn canonicalize(path: &Path) -> PathBuf {
    let _ = path;
    todo!("POL-PATH-003")
}

/// Whether `inner` equals or is beneath `outer`, by component (POL-PATH-004).
pub fn is_within(inner: &Path, outer: &Path, case_insensitive: bool) -> bool {
    let _ = (inner, outer, case_insensitive);
    todo!("POL-PATH-004")
}

/// Whether the volume holding `path` compares names case-insensitively.
pub fn volume_is_case_insensitive(path: &Path) -> bool {
    let _ = path;
    todo!("POL-PATH-004")
}
