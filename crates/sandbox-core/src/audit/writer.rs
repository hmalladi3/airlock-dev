//! The single audit writer thread, flood control and failure semantics (AUD-WR, AUD-FLOOD,
//! AUD-FAIL).

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use super::{AuditError, AuditSink, Event};

/// A fresh random 32-byte session nonce from the OS CSPRNG (AUD-REC-006).
pub fn new_nonce() -> [u8; 32] {
    todo!("AUD-REC-006")
}

/// A message the writer hands to the CLI for display (AUD-FAIL-005, CLI-OUT-002).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notice {
    pub text: String,
}

/// Writer settings. [`WriterConfig::new`] gives the spec defaults; tests shorten the timers.
pub struct WriterConfig {
    pub session_id: String,
    /// `<state dir>/sessions`: the writer always adds the required [`super::LocalFileSink`] here
    /// (AUD-SINK-002) and appends the index entry on seal (AUD-ANCHOR-002).
    pub sessions_dir: PathBuf,
    pub start_wall: SystemTime,
    /// 32-byte random session nonce: record 0's `prev` (AUD-REC-006).
    pub nonce: [u8; 32],
    /// Bounded queue size (AUD-WR-002): 4096.
    pub queue_capacity: usize,
    /// Producer enqueue wait (AUD-WR-002): 250 ms.
    pub enqueue_timeout: Duration,
    /// Required-sink watchdog (AUD-WR-007): 2 s.
    pub watchdog: Duration,
    /// Coalescing window (AUD-FLOOD-001): 1 s.
    pub coalesce_window: Duration,
    /// Per-session size cap (AUD-FLOOD-002): 100 MiB.
    pub cap_bytes: u64,
    pub on_notice: Arc<dyn Fn(Notice) + Send + Sync>,
}

impl WriterConfig {
    pub fn new(session_id: String, sessions_dir: PathBuf, start_wall: SystemTime, nonce: [u8; 32]) -> WriterConfig {
        let _ = (session_id, sessions_dir, start_wall, nonce);
        todo!("AUD-WR-002")
    }
}

/// Why a send failed: the session is (now) degraded and the producer must deny its action.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Degraded;

/// The producer side. Cheap to clone.
#[derive(Clone)]
pub struct AuditHandle {}

impl AuditHandle {
    /// Enqueue an event, waiting at most `enqueue_timeout` (AUD-WR-002, AUD-WR-003).
    pub fn send(&self, ev: Event) -> Result<(), Degraded> {
        let _ = ev;
        todo!("AUD-WR-002")
    }

    /// Register a credential value with the scrubber (AUD-SCRUB-003).
    pub fn register_secret(&self, name: &str, value: &[u8]) {
        let _ = (name, value);
        todo!("AUD-SCRUB-003")
    }

    /// Whether the session is degraded (AUD-FAIL-002). Never reverts to false.
    pub fn is_degraded(&self) -> bool {
        todo!("AUD-FAIL-002")
    }
}

/// How the session's seal went (AUD-ANCHOR-002 status).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SealStatus {
    Sealed,
    Aborted,
    SealFailed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SealOutcome {
    pub status: SealStatus,
    pub final_hash: [u8; 32],
    /// The one-line anchor printed to stderr (AUD-ANCHOR-001), if sealed.
    pub anchor_line: Option<String>,
}

/// The running writer thread.
pub struct AuditWriter {}

impl AuditWriter {
    /// Open the local file sink, then each extra sink, with the header, and start the writer
    /// thread. A required sink that fails to open aborts: `session.abort` (`sink_open_failed`)
    /// goes to the sinks that opened (AUD-FAIL-001).
    pub fn start(cfg: WriterConfig, extra_sinks: Vec<Box<dyn AuditSink>>, header: Event) -> Result<(AuditWriter, AuditHandle), AuditError> {
        let _ = (cfg, extra_sinks, header);
        todo!("AUD-WR-001")
    }

    /// Drain the queue, write `seal` (a `session.end` or `session.abort`) and close the sinks.
    /// For `session.end`, the writer fills in record and suppressed counts (AUD-EVT-004,
    /// AUD-FLOOD-003).
    pub fn seal(self, seal: Event) -> SealOutcome {
        let _ = seal;
        todo!("AUD-EVT-004")
    }
}
