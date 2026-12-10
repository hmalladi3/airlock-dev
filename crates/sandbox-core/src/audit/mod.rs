//! Audit & replay (AUD). See `docs/llds/audit-replay.md`.

pub mod events;
pub mod export;
pub mod jcs;
pub mod local;
pub mod replay;
pub mod scrub;
pub mod store;
pub mod verify;
pub mod writer;

use std::fmt;

pub use local::LocalFileSink;
pub use writer::{AuditHandle, AuditWriter, WriterConfig};

/// Event schema version (`v`).
pub const SCHEMA_VERSION: u64 = 1;

/// Every v1 record type (AUD-EVT-008).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum EventType {
    SessionStart,
    PolicyLoaded,
    SandboxApplied,
    NetConnect,
    NetRequest,
    DnsResolve,
    CredInject,
    CredWithheld,
    GateDecision,
    GuardQuarantine,
    GuardRevert,
    GuardRestored,
    GuardReview,
    PolicyPersisted,
    ProcExit,
    ProcCleanup,
    SandboxViolation,
    AuditCoalesced,
    AuditCapReached,
    AuditDegraded,
    SessionEnd,
    SessionAbort,
}

impl EventType {
    pub const ALL: [EventType; 22] = [
        EventType::SessionStart,
        EventType::PolicyLoaded,
        EventType::SandboxApplied,
        EventType::NetConnect,
        EventType::NetRequest,
        EventType::DnsResolve,
        EventType::CredInject,
        EventType::CredWithheld,
        EventType::GateDecision,
        EventType::GuardQuarantine,
        EventType::GuardRevert,
        EventType::GuardRestored,
        EventType::GuardReview,
        EventType::PolicyPersisted,
        EventType::ProcExit,
        EventType::ProcCleanup,
        EventType::SandboxViolation,
        EventType::AuditCoalesced,
        EventType::AuditCapReached,
        EventType::AuditDegraded,
        EventType::SessionEnd,
        EventType::SessionAbort,
    ];

    /// The wire name, e.g. `"net.request"`.
    pub fn as_str(self) -> &'static str {
        todo!("AUD-EVT-008")
    }

    pub fn is_seal(self) -> bool {
        matches!(self, EventType::SessionEnd | EventType::SessionAbort)
    }
}

/// An event as a producer hands it to the writer, before `seq`, scrubbing and chaining.
#[derive(Debug, Clone, PartialEq)]
pub struct Event {
    /// Monotonic ns since session start, stamped by the producer (AUD-REC-004).
    pub ev_ns: u64,
    pub ty: EventType,
    /// Type-specific payload. A `"decision"` starting with `"deny"` marks a denied event, and
    /// `"dest"` names its destination (AUD-FLOOD-001).
    pub data: serde_json::Map<String, serde_json::Value>,
}

/// A record after scrubbing and chaining: what every sink receives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SealedRecord {
    pub seq: u64,
    pub ty: String,
    /// The JCS line, without the trailing newline.
    pub line: Vec<u8>,
    pub hash: [u8; 32],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditError {
    pub message: String,
}

impl fmt::Display for AuditError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for AuditError {}

/// The extension seam for audit destinations (AUD-SINK-001).
pub trait AuditSink: Send {
    fn id(&self) -> &str;
    /// Required sinks fail the session closed on error; optional sinks are disabled.
    fn required(&self) -> bool;
    fn open(&mut self, header: &SealedRecord) -> Result<(), AuditError>;
    fn write(&mut self, recs: &[SealedRecord]) -> Result<(), AuditError>;
    /// Called with the seal; flush and make durable.
    fn close(&mut self, seal: &SealedRecord) -> Result<(), AuditError>;
}

/// Encode bytes for a record: a JSON string if valid UTF-8, else `{"b64": …}` (AUD-REC-007).
pub fn bytes_value(bytes: &[u8]) -> serde_json::Value {
    let _ = bytes;
    todo!("AUD-REC-007")
}

/// Encode a u64 as a decimal string (AUD-REC-005).
pub fn u64_value(v: u64) -> serde_json::Value {
    let _ = v;
    todo!("AUD-REC-005")
}
