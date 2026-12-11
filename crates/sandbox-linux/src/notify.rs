//! The user-notification supervisor (LNX-NOTIF, LNX-NET, LNX-BIND, LNX-SIG, LNX-FAIL): one
//! receiver thread answering denials and binds inline, and a pool of 8 workers performing
//! allowed connects.

use std::os::fd::OwnedFd;
use std::path::PathBuf;
use std::sync::Arc;

use sandbox_core::audit::Event;
use sandbox_core::proc::Pid;

/// Connect workers (LNX-NOTIF-004).
pub const WORKERS: usize = 8;
/// Allowed-connect timeout (LNX-NOTIF-005).
pub const CONNECT_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(5);

/// Called with each audit event the supervisor produces.
pub type AuditFn = Arc<dyn Fn(Event) + Send + Sync>;
/// Called with the local port of each socket connected to the proxy (LNX-NET-001).
pub type ProxyPortFn = Arc<dyn Fn(u16) + Send + Sync>;

#[derive(Clone)]
pub struct NotifyConfig {
    pub proxy_port: u16,
    pub loopback_ports: Vec<u16>,
    pub unix_sockets: Vec<PathBuf>,
    pub write_grants: Vec<PathBuf>,
    /// Rule provenance (see `SandboxSpec::provenance`).
    pub provenance: std::collections::BTreeMap<String, String>,
    /// Trap and mediate `kill`-family calls (Landlock ABI < 6).
    pub signals: bool,
    pub pidfd_thread: bool,
    pub audit: Option<AuditFn>,
    pub on_proxy_connect: Option<ProxyPortFn>,
}

/// A running supervisor.
pub struct Supervisor {
    _listener: Option<OwnedFd>,
}

impl Supervisor {
    /// Start the receiver thread and worker pool on `listener` for the session rooted at `agent`.
    // @spec LNX-NOTIF-001, LNX-NOTIF-002, LNX-NOTIF-003, LNX-NOTIF-004, LNX-NOTIF-005, LNX-NOTIF-006, LNX-NOTIF-007, LNX-NET-001, LNX-NET-002, LNX-NET-003, LNX-NET-004, LNX-NET-005, LNX-NET-006, LNX-NET-008
    // @spec LNX-BIND-001, LNX-BIND-002, LNX-BIND-003, LNX-BIND-004, LNX-BIND-005, LNX-BIND-006, LNX-BIND-007, LNX-SIG-001, LNX-SIG-002, LNX-FAIL-002
    pub fn start(listener: OwnedFd, agent: Pid, cfg: NotifyConfig) -> std::io::Result<Supervisor> {
        let _ = (listener, agent, cfg);
        todo!()
    }
    /// Degraded audit: deny every connect except `AF_UNSPEC` (LNX-NET-007).
    // @spec LNX-NET-007
    pub fn set_degraded(&self, on: bool) {
        let _ = on;
        todo!()
    }
    /// Shutdown: deny new connects (PROC-STOP-002).
    pub fn deny_new_connects(&self) {
        todo!()
    }
    /// Ports bound by the session (LNX-BIND-001).
    pub fn session_bound_ports(&self) -> Vec<u16> {
        todo!()
    }
    /// Close the listener: every pending and later trapped call fails (LNX-FAIL-001,
    /// PROC-STOP-010).
    // @spec LNX-FAIL-001
    pub fn close(&mut self) {
        todo!()
    }
}
