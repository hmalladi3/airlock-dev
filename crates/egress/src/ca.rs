//! The airlock CA and leaf certificates (EGR-CA, EGR-TLS-001, EGR-TLS-002).

use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

pub const LEAF_CACHE: usize = 1024;
pub const LEAF_BEFORE: Duration = Duration::from_secs(3600);
pub const LEAF_AFTER: Duration = Duration::from_secs(24 * 3600);
pub const LEAF_MIN_LEFT: Duration = Duration::from_secs(3600);

pub struct Ca {
    _p: (),
}

impl Ca {
    /// Load `<state dir>/ca/ca.key` and its certificate, or generate them.
    // @spec EGR-CA-001, EGR-CA-002
    pub fn load_or_create(state_dir: &Path, user: &str, hostname: &str) -> std::io::Result<Ca> {
        let _ = (state_dir, user, hostname);
        todo!()
    }
    /// Replace the CA with a new one (EGR-CA-003).
    // @spec EGR-CA-003
    pub fn rotate(state_dir: &Path, user: &str, hostname: &str) -> std::io::Result<Ca> {
        let _ = (state_dir, user, hostname);
        todo!()
    }
    pub fn cert_der(&self) -> Vec<u8> {
        todo!()
    }
    pub fn cert_pem(&self) -> String {
        todo!()
    }
    /// SHA-256 of the certificate DER, hex.
    pub fn fingerprint(&self) -> String {
        todo!()
    }
}

#[derive(Debug, Clone)]
pub struct Leaf {
    /// Leaf first, then the CA.
    pub chain_der: Vec<Vec<u8>>,
    /// PKCS#8 of the session leaf key (one per session, shared by all leaves).
    pub key_der: Vec<u8>,
    pub not_after: SystemTime,
}

pub struct LeafCache {
    _p: (),
}

impl LeafCache {
    pub fn new(ca: Arc<Ca>, cap: usize) -> LeafCache {
        let _ = (ca, cap);
        todo!()
    }
    /// The leaf for `host` (DNS name or IP literal) at `now`; minted when absent or with less
    /// than an hour left.
    // @spec EGR-TLS-001, EGR-TLS-002
    pub fn leaf(&self, host: &crate::host::Host, now: SystemTime) -> Arc<Leaf> {
        let _ = (host, now);
        todo!()
    }
    pub fn len(&self) -> usize {
        todo!()
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
    /// How many leaves have been minted.
    pub fn minted(&self) -> usize {
        todo!()
    }
}
