//! Credential sources and the resolver thread (CRED-SRC).

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use super::{CredError, Credential};
use crate::policy::EnvSnapshot;

/// How long a request waits for a resolution in progress (CRED-SRC-004).
pub const RESOLVE_WAIT: Duration = Duration::from_secs(30);

/// A real value: zeroed on drop, locked in memory where allowed (CRED-SRC-009).
pub struct Secret {
    bytes: Vec<u8>,
}

impl Secret {
    pub fn new(bytes: Vec<u8>) -> Secret {
        let _ = &bytes;
        todo!()
    }
    pub fn expose(&self) -> &[u8] {
        &self.bytes
    }
    /// Whether the buffer is `mlock`ed.
    pub fn locked(&self) -> bool {
        todo!()
    }
}

impl Drop for Secret {
    fn drop(&mut self) {}
}

impl std::fmt::Debug for Secret {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Secret(..)")
    }
}

/// The OS secret store (Keychain on macOS, Secret Service on Linux), provided by the platform
/// crate (CRED-SRC-005).
pub trait OsStore: Send + Sync {
    fn read(&self, service: &str, account: &str) -> Result<Vec<u8>, String>;
}

/// Why a credential is unavailable (CRED-SRC-007, CRED-SRC-008).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unavailable {
    /// Missing, empty, unreadable, or refused by the OS store.
    Unavailable,
    InvalidValue,
    /// The wait expired while the resolution continues (CRED-SRC-004).
    Timeout,
}

impl Unavailable {
    /// The audit / 403 reason.
    pub fn reason(self) -> &'static str {
        match self {
            Unavailable::InvalidValue => "invalid_value",
            _ => "credential_unavailable",
        }
    }
}

/// A value's validity (CRED-SRC-007).
// @spec CRED-SRC-007
pub fn validate(value: &[u8]) -> Result<(), Unavailable> {
    let _ = value;
    todo!()
}

/// Session-start checks for a `file:` source (CRED-SRC-002). `grants` are the resolved read and
/// write grants.
// @spec CRED-SRC-002
pub fn check_file_source(path: &Path, grants: &[PathBuf]) -> Result<(), CredError> {
    let _ = (path, grants);
    todo!()
}

/// Read a `file:` source, stripping one trailing LF or CRLF (CRED-SRC-006).
// @spec CRED-SRC-006
pub fn read_file_source(path: &Path) -> Result<Vec<u8>, Unavailable> {
    let _ = path;
    todo!()
}

/// Called once per credential that becomes unavailable (records `cred.withheld`), and with
/// each real value before its first use (registers it with the audit scrubber, CRED-AUD-001).
pub trait ResolverHooks: Send + Sync {
    fn withheld(&self, credential: &str, reason: &str);
    fn register(&self, credential: &str, value: &[u8]);
}

/// Resolves every credential: `env:` at start from the launching environment, `file:` and
/// `os-store:` on first use on a dedicated thread.
pub struct Resolver {
    _p: (),
}

impl Resolver {
    // @spec CRED-SRC-001, CRED-SRC-003, CRED-SRC-008, CRED-AUD-001
    pub fn start(creds: &[Credential], launch: &EnvSnapshot, store: Arc<dyn OsStore>, hooks: Arc<dyn ResolverHooks>) -> Resolver {
        let _ = (creds, launch, store, hooks);
        todo!()
    }
    /// Like [`Resolver::start`] with a different wait limit (tests).
    pub fn with_wait(self, wait: Duration) -> Resolver {
        let _ = wait;
        todo!()
    }
    /// The credential's real value, waiting for a resolution in progress (CRED-SRC-004).
    // @spec CRED-SRC-004
    pub fn get(&self, name: &str) -> Result<Arc<Secret>, Unavailable> {
        let _ = name;
        todo!()
    }
}

/// Process hardening for real values: `RLIMIT_CORE` 0 on macOS (CRED-SRC-009).
// @spec CRED-SRC-009
pub fn harden_process() {
    todo!()
}
