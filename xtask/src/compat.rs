//! Compatibility report (REL-COMPAT-002).

use std::path::Path;

/// Render `docs/compat.md` from the suite's result files (`<os>.json`).
// @spec REL-COMPAT-002
pub fn report(results_dir: &Path) -> Result<String, String> {
    let _ = results_dir;
    todo!()
}
