//! Project root discovery (POL-ROOT).

use std::path::{Path, PathBuf};

use super::PolicyError;

/// Walk up from `cwd` to the first directory containing `airlock.toml` or `.git`, stopping before
/// `home` and at `/` (POL-ROOT-001 to POL-ROOT-003).
pub fn discover_project_root(cwd: &Path, home: &Path) -> Result<PathBuf, PolicyError> {
    let _ = (cwd, home);
    todo!("POL-ROOT-001")
}
