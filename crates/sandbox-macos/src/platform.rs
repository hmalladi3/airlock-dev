//! Platform checks (MAC-PLAT-001).

use sandbox_core::spec::SandboxError;

/// The running macOS version as (major, minor).
pub fn os_version() -> (u32, u32) {
    todo!()
}

/// The running OS build (`kern.osversion`, e.g. `24G84`).
pub fn os_build() -> String {
    todo!()
}

/// Reject macOS older than 13.
// @spec MAC-PLAT-001
pub fn check_version(version: (u32, u32)) -> Result<(), SandboxError> {
    let _ = version;
    todo!()
}
