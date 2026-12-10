//! The local file sink (AUD-SINK-002, AUD-STORE-001 to AUD-STORE-004, AUD-WR-004 to AUD-WR-006).

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::AtomicU64;

use super::{AuditError, AuditSink, SealedRecord};

/// Counters the tests use to observe I/O behavior.
#[derive(Debug, Default)]
pub struct LocalStats {
    /// `write(2)` calls on the log file.
    pub writes: AtomicU64,
    /// Durability calls on the log file.
    pub syncs: AtomicU64,
    /// `fsync` calls on the sessions directory.
    pub dir_syncs: AtomicU64,
}

pub struct LocalFileSink {
    pub path: PathBuf,
    pub stats: Arc<LocalStats>,
}

impl LocalFileSink {
    /// The sink for `<sessions_dir>/<session_id>.jsonl`.
    pub fn new(sessions_dir: &Path, session_id: &str) -> LocalFileSink {
        let _ = (sessions_dir, session_id);
        todo!("AUD-STORE-001")
    }
}

impl AuditSink for LocalFileSink {
    fn id(&self) -> &str {
        "local-file"
    }
    fn required(&self) -> bool {
        true
    }
    fn open(&mut self, header: &SealedRecord) -> Result<(), AuditError> {
        let _ = header;
        todo!("AUD-STORE-003")
    }
    fn write(&mut self, recs: &[SealedRecord]) -> Result<(), AuditError> {
        let _ = recs;
        todo!("AUD-WR-004")
    }
    fn close(&mut self, seal: &SealedRecord) -> Result<(), AuditError> {
        let _ = seal;
        todo!("AUD-WR-005")
    }
}
