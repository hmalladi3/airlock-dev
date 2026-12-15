//! Audit test helpers: an in-memory sink, a reference chain builder, and writer set-up.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use sandbox_core::audit::{AuditError, AuditSink, Event, EventType, SealedRecord, WriterConfig};
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};

/// What a [`MemSink`] saw.
#[derive(Default)]
pub struct Seen {
    pub opened: Option<SealedRecord>,
    pub batches: Vec<Vec<SealedRecord>>,
    pub closed: Option<SealedRecord>,
    /// Sizes of every batch passed to `write`, including failed ones.
    pub attempted: Vec<usize>,
}

impl Seen {
    pub fn records(&self) -> Vec<SealedRecord> {
        let mut v: Vec<_> = self.opened.iter().cloned().collect();
        v.extend(self.batches.iter().flatten().cloned());
        v.extend(self.closed.iter().cloned());
        v
    }
    pub fn types(&self) -> Vec<String> {
        self.records().iter().map(|r| r.ty.clone()).collect()
    }
    pub fn json(&self) -> Vec<Value> {
        self.records()
            .iter()
            .map(|r| serde_json::from_slice(&r.line).unwrap())
            .collect()
    }
}

/// How a [`MemSink`] misbehaves.
#[derive(Clone, Default)]
pub struct Faults {
    pub fail_open: bool,
    /// Fail every `write` from the n-th call (0-based).
    pub fail_write_from: Option<usize>,
    pub fail_close: bool,
    /// Sleep this long in every `write`.
    pub write_delay: Option<Duration>,
}

pub struct MemSink {
    pub id: String,
    pub required: bool,
    pub faults: Faults,
    pub seen: Arc<Mutex<Seen>>,
    writes: usize,
}

impl MemSink {
    pub fn new(id: &str, required: bool, faults: Faults) -> (Box<MemSink>, Arc<Mutex<Seen>>) {
        let seen = Arc::new(Mutex::new(Seen::default()));
        (
            Box::new(MemSink {
                id: id.into(),
                required,
                faults,
                seen: seen.clone(),
                writes: 0,
            }),
            seen,
        )
    }
}

impl AuditSink for MemSink {
    fn id(&self) -> &str {
        &self.id
    }
    fn required(&self) -> bool {
        self.required
    }
    fn open(&mut self, header: &SealedRecord) -> Result<(), AuditError> {
        if self.faults.fail_open {
            return Err(AuditError {
                message: "open failed".into(),
            });
        }
        self.seen.lock().unwrap().opened = Some(header.clone());
        Ok(())
    }
    fn write(&mut self, recs: &[SealedRecord]) -> Result<(), AuditError> {
        let n = self.writes;
        self.writes += 1;
        self.seen.lock().unwrap().attempted.push(recs.len());
        if let Some(d) = self.faults.write_delay {
            std::thread::sleep(d);
        }
        if self.faults.fail_write_from.is_some_and(|k| n >= k) {
            return Err(AuditError {
                message: "disk full".into(),
            });
        }
        self.seen.lock().unwrap().batches.push(recs.to_vec());
        Ok(())
    }
    fn close(&mut self, seal: &SealedRecord) -> Result<(), AuditError> {
        if self.faults.fail_close {
            return Err(AuditError {
                message: "sync failed".into(),
            });
        }
        self.seen.lock().unwrap().closed = Some(seal.clone());
        Ok(())
    }
}

pub fn event(ev_ns: u64, ty: EventType, data: Value) -> Event {
    let data: Map<String, Value> = match data {
        Value::Object(m) => m,
        _ => panic!("data must be an object"),
    };
    Event { ev_ns, ty, data }
}

pub fn denied_connect(ev_ns: u64, dest: &str) -> Event {
    event(
        ev_ns,
        EventType::NetConnect,
        json!({"dest": dest, "decision": "deny"}),
    )
}

pub fn header() -> Event {
    event(0, EventType::SessionStart, json!({"session_id": "test"}))
}

pub fn end(ev_ns: u64) -> Event {
    event(ev_ns, EventType::SessionEnd, json!({"exit_code": 0}))
}

pub const SESSION_ID: &str = "01JF0000000000000000000000";
pub const NONCE: [u8; 32] = [7u8; 32];

/// A private sessions dir in a fresh temp dir.
pub fn sessions_dir() -> (tempfile::TempDir, PathBuf) {
    let t = tempfile::tempdir().unwrap();
    let d = fs::canonicalize(t.path()).unwrap().join("sessions");
    fs::create_dir(&d).unwrap();
    fs::set_permissions(&d, fs::Permissions::from_mode(0o700)).unwrap();
    (t, d)
}

/// A config with the spec defaults except fast timers for tests.
pub fn config(dir: &Path) -> WriterConfig {
    let mut c = WriterConfig::new(
        SESSION_ID.into(),
        dir.to_path_buf(),
        SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000),
        NONCE,
    );
    // The production watchdog (2 s): a real fsync on a slow CI disk can exceed a short one.
    // Tests of the watchdog itself shorten it.
    c.enqueue_timeout = Duration::from_millis(100);
    c
}

/// JCS for test-built records (ASCII keys; serde_json sorts maps and escapes minimally).
pub fn jcs(v: &Value) -> String {
    serde_json::to_string(v).unwrap()
}

/// Build a chained log from `(type, data)` pairs, independently of the writer.
pub fn build_log(records: &[(&str, Value)]) -> Vec<u8> {
    build_log_v(records, 1)
}

/// [`build_log`] with schema version `v`.
pub fn build_log_v(records: &[(&str, Value)], v: u64) -> Vec<u8> {
    let mut prev = NONCE;
    let mut out = Vec::new();
    for (seq, (ty, data)) in records.iter().enumerate() {
        let mut rec = json!({
            "v": v, "seq": seq.to_string(), "ev_ns": (seq as u64 * 1000).to_string(),
            "ts": "2023-11-14T22:13:20.000000000Z", "type": ty, "data": data, "prev": hex::encode(prev),
        });
        let mut h = Sha256::new();
        h.update(prev);
        h.update(jcs(&rec).as_bytes());
        let hash: [u8; 32] = h.finalize().into();
        rec["hash"] = json!(hex::encode(hash));
        out.extend_from_slice(jcs(&rec).as_bytes());
        out.push(b'\n');
        prev = hash;
    }
    out
}

/// A small sealed log.
pub fn sealed_log() -> Vec<u8> {
    build_log(&[
        ("session.start", json!({"session_id": SESSION_ID})),
        (
            "net.request",
            json!({"host": "github.com", "decision": "allow"}),
        ),
        (
            "net.connect",
            json!({"dest": "10.0.0.5:5432", "decision": "deny"}),
        ),
        ("session.end", json!({"exit_code": "0"})),
    ])
}

/// Verify a record's hash against its predecessor.
pub fn check_hash(prev: &[u8; 32], line: &[u8]) -> [u8; 32] {
    let mut v: Value = serde_json::from_slice(line).unwrap();
    let hash = v.as_object_mut().unwrap().remove("hash").unwrap();
    let mut h = Sha256::new();
    h.update(prev);
    h.update(jcs(&v).as_bytes());
    let got: [u8; 32] = h.finalize().into();
    assert_eq!(
        hash.as_str().unwrap(),
        hex::encode(got),
        "hash mismatch in {}",
        String::from_utf8_lossy(line)
    );
    got
}

pub fn lines(path: &Path) -> Vec<Vec<u8>> {
    fs::read(path)
        .unwrap()
        .split(|b| *b == b'\n')
        .filter(|l| !l.is_empty())
        .map(|l| l.to_vec())
        .collect()
}
