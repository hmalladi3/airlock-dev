//! SBPL profile generation (MAC-BASE, MAC-FS, MAC-NET). Pure: the same inputs always produce
//! the same text (MAC-SLOT-005).

use std::path::PathBuf;

use sandbox_core::spec::SandboxSpec;

/// The MAC base sysctl list: exact names.
pub const SYSCTL_NAMES: &[&str] = &[
    "hw.ncpu",
    "hw.activecpu",
    "hw.physicalcpu",
    "hw.logicalcpu",
    "hw.memsize",
    "hw.pagesize",
    "hw.cachelinesize",
    "kern.osversion",
    "kern.osrelease",
    "kern.ostype",
    "kern.osproductversion",
    "kern.argmax",
    "kern.hostname",
    "kern.boottime",
    "kern.maxfilesperproc",
    "sysctl.proc_translated",
    "vm.footprint_suppressed_changed",
];

/// The MAC base sysctl list: prefixes.
pub const SYSCTL_PREFIXES: &[&str] = &["hw.optional.", "hw.perflevel", "machdep.cpu."];

/// The mach-lookup allowlist (MAC-BASE-012).
pub const MACH_ALLOW: &[&str] = &[
    "com.apple.system.opendirectoryd.libinfo",
    "com.apple.system.opendirectoryd.membership",
    "com.apple.system.notification_center",
    "com.apple.system.logger",
    "com.apple.logd",
    "com.apple.trustd",
    "com.apple.trustd.agent",
    "com.apple.cfprefsd.daemon",
    "com.apple.cfprefsd.agent",
    "com.apple.FSEvents",
    "com.apple.SystemConfiguration.configd",
];

/// Setuid/setgid binaries whose exec is denied (MAC-BASE-003).
pub const SETUID_DENY: &[&str] = &[
    "/usr/bin/sudo",
    "/usr/bin/su",
    "/usr/bin/login",
    "/usr/bin/newgrp",
    "/usr/bin/at",
    "/usr/bin/atq",
    "/usr/bin/atrm",
    "/usr/bin/batch",
    "/usr/bin/crontab",
];

/// Host facts the base grants depend on. Fixed per machine, never per session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Host {
    /// `/opt/homebrew` on Apple Silicon, `/usr/local` on Intel.
    pub homebrew: PathBuf,
    pub xcode_present: bool,
    /// The dyld shared-cache directories present on this OS.
    pub dyld_cache_dirs: Vec<PathBuf>,
}

impl Host {
    /// Detect the current host.
    pub fn detect() -> Host {
        todo!()
    }
}

/// Per-slot values. Fixed for a slot, so the profile is cacheable (MAC-SLOT-005).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlotValues {
    pub proxy_port: u16,
    pub tmp_dir: PathBuf,
    pub marker: PathBuf,
}

/// The result of generation: the profile and the grants it omitted (MAC-FS-002).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Profile {
    pub text: String,
    pub skipped: Vec<PathBuf>,
}

/// Escape `s` as an SBPL string literal, including the quotes.
pub fn sbpl_string(s: &str) -> String {
    let _ = s;
    todo!()
}

/// Generate the profile.
// @spec MAC-BASE-001, MAC-BASE-002, MAC-BASE-003, MAC-BASE-004, MAC-BASE-005, MAC-BASE-006, MAC-BASE-007, MAC-BASE-008, MAC-BASE-009, MAC-BASE-010, MAC-BASE-011, MAC-BASE-012
// @spec MAC-FS-001, MAC-FS-002, MAC-FS-003, MAC-FS-004, MAC-FS-005, MAC-FS-006, MAC-NET-001, MAC-NET-002, MAC-NET-003, MAC-NET-004, MAC-NET-005, MAC-SLOT-005
pub fn generate(spec: &SandboxSpec, slot: &SlotValues, host: &Host) -> Profile {
    let _ = (spec, slot, host);
    todo!()
}
