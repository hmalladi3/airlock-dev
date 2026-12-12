//! The local file sink (AUD-SINK-002, AUD-STORE-001 to AUD-STORE-004, AUD-WR-004 to AUD-WR-006).

use std::fs::{File, OpenOptions};
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use super::{AuditError, AuditSink, SealedRecord};
use crate::sys;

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

/// Minimum spacing of durability calls while running (AUD-WR-005).
const SYNC_INTERVAL: Duration = Duration::from_secs(1);

pub struct LocalFileSink {
    pub path: PathBuf,
    pub stats: Arc<LocalStats>,
    file: Option<File>,
    last_sync: Option<Instant>,
    dirty: bool,
}

fn io_err(path: &Path, e: impl std::fmt::Display) -> AuditError {
    AuditError {
        message: format!("{}: {e}", path.display()),
    }
}

impl LocalFileSink {
    /// The sink for `<sessions_dir>/<session_id>.jsonl`.
    // @spec AUD-STORE-001
    pub fn new(sessions_dir: &Path, session_id: &str) -> LocalFileSink {
        LocalFileSink {
            path: sessions_dir.join(format!("{session_id}.jsonl")),
            stats: Arc::new(LocalStats::default()),
            file: None,
            last_sync: None,
            dirty: false,
        }
    }

    fn file(&mut self) -> Result<&mut File, AuditError> {
        let path = self.path.clone();
        self.file
            .as_mut()
            .ok_or_else(|| io_err(&path, "log is not open"))
    }

    /// One `write(2)` of every record, each followed by a newline (AUD-WR-004).
    fn write_lines(&mut self, recs: &[&SealedRecord]) -> Result<(), AuditError> {
        let mut buf = Vec::with_capacity(recs.iter().map(|r| r.line.len() + 1).sum());
        for r in recs {
            buf.extend_from_slice(&r.line);
            buf.push(b'\n');
        }
        let path = self.path.clone();
        let stats = self.stats.clone();
        let f = self.file()?;
        stats.writes.fetch_add(1, Ordering::SeqCst);
        f.write_all(&buf).map_err(|e| io_err(&path, e))?;
        self.dirty = true;
        Ok(())
    }

    fn sync(&mut self) -> Result<(), AuditError> {
        let path = self.path.clone();
        let stats = self.stats.clone();
        let f = self.file()?;
        stats.syncs.fetch_add(1, Ordering::SeqCst);
        sys::full_sync(f).map_err(|e| io_err(&path, e))?;
        self.last_sync = Some(Instant::now());
        self.dirty = false;
        Ok(())
    }
}

impl AuditSink for LocalFileSink {
    fn id(&self) -> &str {
        "local-file"
    }
    fn required(&self) -> bool {
        true
    }
    // @spec AUD-STORE-003, AUD-STORE-004, AUD-WR-006
    fn open(&mut self, header: &SealedRecord) -> Result<(), AuditError> {
        let f = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .custom_flags(sys::O_NOFOLLOW | sys::O_CLOEXEC)
            .open(&self.path)
            .map_err(|e| io_err(&self.path, e))?;
        if !sys::lock_exclusive_nb(&f).map_err(|e| io_err(&self.path, e))? {
            return Err(io_err(&self.path, "locked by another process"));
        }
        self.file = Some(f);
        // The header is written now and made durable by the first sync, at least a second later
        // or at the seal, on the writer thread (AUD-WR-005 bounds how often, not how soon). A
        // full sync during start-up would also stall the supervisor's own file operations.
        self.write_lines(&[header])?;
        self.last_sync = Some(Instant::now());
        // A plain fsync of the directory (AUD-WR-006). On macOS it isn't flushed past the drive
        // cache by itself; the log's next F_FULLFSYNC flushes the whole cache, entry included.
        let dir = self.path.parent().unwrap_or(Path::new("."));
        let d = File::open(dir).map_err(|e| io_err(dir, e))?;
        self.stats.dir_syncs.fetch_add(1, Ordering::SeqCst);
        sys::fsync(&d).map_err(|e| io_err(dir, e))?;
        Ok(())
    }
    // @spec AUD-WR-004, AUD-WR-005
    fn write(&mut self, recs: &[SealedRecord]) -> Result<(), AuditError> {
        if recs.is_empty() {
            return Ok(());
        }
        let refs: Vec<&SealedRecord> = recs.iter().collect();
        self.write_lines(&refs)?;
        if self.dirty && self.last_sync.is_none_or(|t| t.elapsed() >= SYNC_INTERVAL) {
            self.sync()?;
        }
        Ok(())
    }
    // @spec AUD-WR-005
    fn close(&mut self, seal: &SealedRecord) -> Result<(), AuditError> {
        self.write_lines(&[seal])?;
        self.sync()?;
        if let Some(f) = self.file.take() {
            sys::unlock(&f);
        }
        Ok(())
    }
}
