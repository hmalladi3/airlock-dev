//! Git over SSH rewritten to HTTPS (EGR-GIT).

use std::path::Path;

use sandbox_core::policy::DomainPattern;

/// `GIT_CONFIG` entries for each exact allowed host.
// @spec EGR-GIT-001
pub fn ssh_rewrites(allow: &[DomainPattern]) -> Vec<(String, String)> {
    let _ = allow;
    todo!()
}

/// Whether `git --version` output is at least 2.31; `None` when unparseable.
pub fn version_ok(output: &str) -> Option<bool> {
    let _ = output;
    todo!()
}

/// Runs `git --version` once, when first needed, and warns once if it's too old.
pub struct VersionCheck {
    _p: (),
}

impl VersionCheck {
    pub fn new(run: Box<dyn Fn() -> Option<String> + Send + Sync>) -> VersionCheck {
        let _ = run;
        todo!()
    }
    /// The warning, the first time only.
    // @spec EGR-GIT-002
    pub fn ensure(&self) -> Option<String> {
        todo!()
    }
}

/// One warning per `insteadOf`/`pushInsteadOf` rule in `text` (a git config file, parsed without
/// executing anything) that rewrites an allowed host's HTTPS URL to an SSH form.
// @spec EGR-GIT-003
pub fn conflicts(file: &Path, text: &str, allowed_hosts: &[String]) -> Vec<String> {
    let _ = (file, text, allowed_hosts);
    todo!()
}
