//! Kernel feature detection (LNX-DET) and the layer decision under `--unsafe-no-kernel-sandbox`
//! (LNX-UNSAFE).

use sandbox_core::spec::SandboxError;

/// Why Landlock can't be used.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LandlockMissing {
    /// `ENOSYS`: not compiled in.
    NotCompiled,
    /// `EOPNOTSUPP`: compiled in but not in the active LSM list.
    NotEnabled,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Features {
    /// `uname -r`.
    pub kernel: String,
    pub landlock: Result<u32, LandlockMissing>,
    pub seccomp_notify: bool,
    pub pidfd_open: bool,
    pub pidfd_getfd: bool,
    pub openat2: bool,
    /// Yama `ptrace_scope`, `None` without Yama.
    pub ptrace_scope: Option<u32>,
    pub wait_killable_recv: bool,
    pub pidfd_thread: bool,
}

/// Probe the running kernel.
// @spec LNX-DET-001
#[cfg(target_os = "linux")]
pub fn detect() -> Features {
    todo!()
}

/// The layers a session applies.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Layers {
    /// Landlock ABI in use, `None` when skipped.
    pub landlock_abi: Option<u32>,
    /// The static seccomp filter.
    pub seccomp: bool,
    /// Connect/bind/listen (and signal) supervision through user notification.
    pub notify: bool,
    pub wait_killable_recv: bool,
    pub pidfd_thread: bool,
    /// Protections lost under `--unsafe-no-kernel-sandbox` (LNX-UNSAFE-002).
    pub lost: Vec<String>,
    /// `sandbox.applied` warnings (LNX-DET-003).
    pub warnings: Vec<String>,
    /// Lines for stderr at startup.
    pub stderr: Vec<String>,
}

/// The requirement named in the abort message.
pub const REQUIREMENT: &str = "Linux ≥ 5.13 with Landlock enabled; Yama ptrace_scope ≤ 1";

/// Decide which layers apply, or abort.
// @spec LNX-DET-002, LNX-DET-003, LNX-UNSAFE-001, LNX-UNSAFE-002
pub fn check(f: &Features, unsafe_no_kernel_sandbox: bool) -> Result<Layers, SandboxError> {
    let _ = (f, unsafe_no_kernel_sandbox);
    todo!()
}
