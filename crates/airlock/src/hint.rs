//! The preset hint (CLI-HINT, POL-PROV-005).

use std::ffi::OsString;
use std::path::Path;

/// The preset detected from the wrapped command, if any.
// @spec CLI-HINT-001
pub fn detect(command: &[OsString]) -> Option<&'static str> {
    let _ = command;
    todo!()
}

/// The hint for this session. `project_file` is the project's `airlock.toml` when it exists.
/// `Err` is the one-line reason for exit 125.
// @spec CLI-HINT-001, CLI-HINT-002, CLI-HINT-003
pub fn preset_hint(
    command: &[OsString],
    flag: Option<&str>,
    project_file: Option<&Path>,
) -> Result<Option<String>, String> {
    let _ = (command, flag, project_file);
    todo!()
}
