//! Network-access and request decisions, the prompt queue, and prompt interaction (GATE-NET,
//! GATE-RULE, GATE-CH, GATE-Q, GATE-FAIL).

use std::net::IpAddr;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use super::{Facts, GateRule};
use crate::audit::Event;
use crate::cred::broker::GateSignal;
use crate::http::Request;

/// What EGR knows about a destination when it asks for network access (EGR-REQ-007).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NetDescriptor {
    pub host: String,
    pub port: u16,
    /// A usable private address, when the host resolves to one (GATE-UI-003).
    pub private_addr: Option<IpAddr>,
    /// The requesting process where known (Linux).
    pub process: Option<(String, i32)>,
    /// CRED saw a placeholder for another host in the request.
    pub placeholder_seen: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Grant {
    Once,
    Session,
    Allowlist,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    Allow(Option<Grant>),
    /// `403` (EGR renders it) with `reason` and a one-line `body`.
    Deny { reason: String, body: String },
}

/// The terminal side of a prompt, provided by the CLI over PROC's pty relay (PROC-PTY-003).
pub trait Overlay: Send + Sync {
    /// Pause agent output at a ground-state boundary, take the overlay, and discard pending
    /// developer input (`tcflush(TCIFLUSH)`).
    fn open(&self);
    fn write(&self, bytes: &[u8]);
    /// Developer input, waiting at most `timeout`.
    fn read(&self, timeout: Duration) -> Option<Vec<u8>>;
    /// Write the postamble restoring the agent's terminal modes (PROC-PTY-008) and resume.
    fn close(&self);
    /// The redraw nudge (GATE-UI-008).
    fn nudge(&self);
}

/// POL's refusal to persist (POL-PERSIST-002).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PersistRefusal {
    pub reason: String,
    pub diff: String,
}

pub trait GateHooks: Send + Sync {
    fn audit(&self, ev: Event);
    /// Persist `host[:port]` to the project's `network.allow` (GATE-CH-004).
    fn persist_allow(&self, host: &str, port: u16) -> Result<(), PersistRefusal>;
}

#[derive(Debug, Clone)]
pub struct GateConfig {
    pub interactive: bool,
    /// Resolved `network.unknown = "deny"`.
    pub unknown_deny: bool,
    /// `[gating] prompt_timeout` (default 60 s).
    pub prompt_timeout: Duration,
    /// The input guard after drawing (400 ms).
    pub input_guard: Duration,
    /// The session sigil (4 characters).
    pub sigil: String,
}

impl Default for GateConfig {
    fn default() -> Self {
        GateConfig { interactive: true, unknown_deny: false, prompt_timeout: Duration::from_secs(60), input_guard: Duration::from_millis(400), sigil: "K7QF".into() }
    }
}

/// Set when the waiting client's connection closes (GATE-Q-003).
#[derive(Clone, Default)]
pub struct Cancel(pub Arc<AtomicBool>);

/// The flood guard: more than this many prompts shown within the window (GATE-Q-008).
pub const FLOOD_PROMPTS: usize = 10;
pub const FLOOD_WINDOW: Duration = Duration::from_secs(60);
pub const FLOOD_PERIOD: Duration = Duration::from_secs(300);
/// Queued prompt keys (GATE-Q-010).
pub const QUEUE_CAP: usize = 32;

pub struct Gate {
    _p: (),
}

impl Gate {
    // @spec GATE-Q-001, GATE-Q-002, GATE-Q-003, GATE-Q-007, GATE-Q-008, GATE-Q-009, GATE-Q-010, GATE-UI-001, GATE-UI-007, GATE-UI-008
    pub fn new(rules: Vec<GateRule>, cfg: GateConfig, overlay: Arc<dyn Overlay>, hooks: Arc<dyn GateHooks>) -> Gate {
        let _ = (rules, cfg, overlay, hooks);
        todo!()
    }
    /// A network-access decision (GATE-NET-001). Blocks while a prompt is pending.
    // @spec GATE-NET-001, GATE-NET-002, GATE-CH-001, GATE-CH-002, GATE-CH-004, GATE-CH-005, GATE-CH-006, GATE-CH-007
    pub fn network_access(&self, d: &NetDescriptor, cancel: &Cancel) -> Verdict {
        let _ = (d, cancel);
        todo!()
    }
    /// A request decision (GATE-RULE-005 to -010). Blocks while a prompt is pending.
    // @spec GATE-RULE-007, GATE-RULE-008, GATE-RULE-009, GATE-RULE-010, GATE-CH-003, GATE-Q-011
    pub fn evaluate(&self, req: &Request, facts: &Facts, cancel: &Cancel) -> Verdict {
        let _ = (req, facts, cancel);
        todo!()
    }
    /// Whether `host:port` has a session approval.
    pub fn approved(&self, host: &str, port: u16) -> bool {
        let _ = (host, port);
        todo!()
    }
    /// CRED's signals (`foreign_credential`, `destination_mismatch`), surfaced in the next
    /// prompt and the audit record.
    pub fn signal(&self, s: GateSignal) {
        let _ = s;
        todo!()
    }
    /// The session became degraded (GATE-Q-004, GATE-FAIL-001).
    // @spec GATE-Q-004, GATE-FAIL-001
    pub fn set_degraded(&self) {
        todo!()
    }
    /// Shutdown began or the agent exited (GATE-Q-005).
    // @spec GATE-Q-005
    pub fn shutdown(&self) {
        todo!()
    }
    /// `SIGTSTP` / `SIGCONT` (GATE-Q-006).
    // @spec GATE-Q-006
    pub fn suspend(&self) {
        todo!()
    }
    pub fn resume(&self) {
        todo!()
    }
}
