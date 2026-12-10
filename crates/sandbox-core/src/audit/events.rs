//! Builders for records whose content the specs constrain (AUD-EVT).

use super::Event;

/// Coverage of denial kinds on the host platform (AUD-EVT-003).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Coverage {
    pub network: bool,
    pub direct_connect: bool,
    pub filesystem: bool,
    pub credential: bool,
    pub gating: bool,
}

impl Coverage {
    /// The coverage v1 provides on the host OS.
    pub fn host() -> Coverage {
        todo!("AUD-EVT-003")
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionStart {
    pub session_id: String,
    pub airlock_version: String,
    pub os: String,
    pub arch: String,
    pub kernel: String,
    pub kernel_features: Vec<String>,
    pub protections: Vec<String>,
    /// Protections disabled by `--unsafe-no-kernel-sandbox`; empty when not in effect.
    pub unsafe_disabled: Option<Vec<String>>,
    pub coverage: Coverage,
    pub project_root: Vec<u8>,
    pub argv: Vec<Vec<u8>>,
    pub provider_ids: Vec<String>,
    pub policy_hash: Option<[u8; 32]>,
}

/// AUD-EVT-001 to AUD-EVT-003.
pub fn session_start(ev_ns: u64, s: &SessionStart) -> Event {
    let _ = (ev_ns, s);
    todo!("AUD-EVT-001")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AbortReason {
    PolicyUntrusted,
    PolicyInvalid,
    KernelUnsupported,
    IntegrityCheckFailed,
    SinkOpenFailed,
}

/// AUD-EVT-005.
pub fn session_abort(ev_ns: u64, reason: AbortReason, detail: &str) -> Event {
    let _ = (ev_ns, reason, detail);
    todo!("AUD-EVT-005")
}

/// AUD-EVT-004. Counts and suppressed counts are filled in by the writer.
pub fn session_end(ev_ns: u64, exit_code: i32, duration_ns: u64) -> Event {
    let _ = (ev_ns, exit_code, duration_ns);
    todo!("AUD-EVT-004")
}

/// AUD-EVT-006: `url` is sanitized (userinfo removed, query values dropped).
pub fn net_request(ev_ns: u64, method: &str, url: &str, decision: &str) -> Event {
    let _ = (ev_ns, method, url, decision);
    todo!("AUD-EVT-006")
}

/// AUD-EVT-007. Never takes a credential value.
pub fn cred_inject(ev_ns: u64, credential: &str, host: &str, decision: &str) -> Event {
    let _ = (ev_ns, credential, host, decision);
    todo!("AUD-EVT-007")
}

/// AUD-EVT-007.
pub fn cred_withheld(ev_ns: u64, credential: &str, host: &str, reason: &str) -> Event {
    let _ = (ev_ns, credential, host, reason);
    todo!("AUD-EVT-007")
}

/// AUD-EVT-009: a quarantined hook, by path and hash.
pub fn guard_quarantine(ev_ns: u64, path: &[u8], content: &[u8], quarantine_path: &[u8]) -> Event {
    let _ = (ev_ns, path, content, quarantine_path);
    todo!("AUD-EVT-009")
}

/// AUD-EVT-009: reverted config keys, by name only.
pub fn guard_revert(ev_ns: u64, config_file: &[u8], keys: &[(&str, &str)], reason: &str) -> Event {
    let _ = (ev_ns, config_file, keys, reason);
    todo!("AUD-EVT-009")
}
