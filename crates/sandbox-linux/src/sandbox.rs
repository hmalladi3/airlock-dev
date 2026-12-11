//! The Linux [`ChildSandbox`]: `NO_NEW_PRIVS`, Landlock, seccomp with a listener passed to the
//! supervisor, then `exec` on the supervisor's go (LNX-SC-015, LNX-FS).

use std::os::fd::RawFd;
use std::path::PathBuf;

use sandbox_core::proc::Pid;
use sandbox_core::proc::spawn::ChildSandbox;
use sandbox_core::spec::{Applied, SandboxError, SandboxSpec};

use crate::detect::Layers;
use crate::notify::{AuditFn, ProxyPortFn, Supervisor};

/// The Linux base read grants (LNX-FS-004).
pub const BASE_READ: &[&str] = &["/usr", "/bin", "/sbin", "/lib", "/lib64", "/opt", "/sys/fs/cgroup", "/sys/devices/system/cpu"];
/// The `/etc` entries granted for reading (LNX-FS-004).
pub const BASE_ETC: &[&str] = &[
    "ld.so.cache",
    "ld.so.conf",
    "ld.so.conf.d",
    "localtime",
    "passwd",
    "group",
    "nsswitch.conf",
    "hosts",
    "resolv.conf",
    "host.conf",
    "gai.conf",
    "ssl",
    "ca-certificates",
    "pki",
    "alternatives",
    "os-release",
    "mime.types",
];
/// The base write grants besides `{tmp}` (LNX-FS-004).
pub const BASE_WRITE: &[&str] = &["/dev/null", "/dev/zero", "/dev/full", "/dev/random", "/dev/urandom", "/dev/tty", "/dev/ptmx"];
/// The `/proc` entries granted for reading (LNX-FS-006).
pub const PROC_READ: &[&str] = &[
    "/proc/cpuinfo",
    "/proc/meminfo",
    "/proc/stat",
    "/proc/loadavg",
    "/proc/uptime",
    "/proc/version",
    "/proc/filesystems",
    "/proc/mounts",
    "/proc/sys/kernel",
    "/proc/sys/vm/overcommit_memory",
];

/// Runtime hooks for the supervisor.
#[derive(Clone, Default)]
pub struct Hooks {
    pub audit: Option<AuditFn>,
    pub on_proxy_connect: Option<ProxyPortFn>,
}

pub struct LinuxSandbox {
    _paths: Vec<PathBuf>,
}

impl LinuxSandbox {
    /// Prepare every artifact the child needs (paths as C strings, the BPF program).
    // @spec LNX-FS-002, LNX-FS-003, LNX-FS-004, LNX-FS-005, LNX-FS-006, LNX-FS-007, LNX-FS-009, LNX-UNSAFE-001
    pub fn prepare(spec: &SandboxSpec, layers: &Layers, hooks: Hooks) -> Result<(LinuxSandbox, Applied), SandboxError> {
        let _ = (spec, layers, hooks);
        todo!()
    }
    /// Environment contributions: `TMPDIR` (LNX-FS-008).
    // @spec LNX-FS-008
    pub fn env(&self) -> Vec<(String, String)> {
        todo!()
    }
    /// The running notification supervisor, after spawn.
    pub fn supervisor(&mut self) -> Option<&mut Supervisor> {
        todo!()
    }
}

impl ChildSandbox for LinuxSandbox {
    // @spec LNX-SC-015, LNX-FS-001, LNX-FS-006, LNX-SC-016
    fn apply_in_child(&self, _handshake: RawFd) -> Result<(), i32> {
        todo!()
    }
    fn after_fork(&mut self, _handshake: RawFd, _child: Pid) -> std::io::Result<()> {
        todo!()
    }
}
