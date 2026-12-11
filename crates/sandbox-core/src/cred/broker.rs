//! The per-request side of CRED: the foreign-credential check, substitution and injection
//! (CRED-CHK, CRED-SUB).

use std::sync::Arc;

use super::Credential;
use super::placeholder::PlaceholderKey;
use super::source::Resolver;
use crate::audit::Event;
use crate::http::{Request, Transport};

/// What CRED tells GATE about a request (GATE surfaces these).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GateSignal {
    ForeignCredential { host: String },
    DestinationMismatch { host: String, credential: String },
}

/// Hooks to the rest of the session.
pub trait BrokerHooks: Send + Sync {
    fn audit(&self, ev: Event);
    fn gate(&self, signal: GateSignal);
}

/// A request CRED refuses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Denial {
    pub status: u16,
    pub reason: String,
    pub body: String,
}

/// How a credential reached a request (CRED-SUB-008).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Applied {
    Substituted(String),
    Injected(String),
}

pub struct Broker {
    _p: (),
}

impl Broker {
    pub fn new(creds: Vec<Credential>, key: &PlaceholderKey, resolver: Arc<Resolver>, hooks: Arc<dyn BrokerHooks>) -> Broker {
        let _ = (creds, key, resolver, hooks);
        todo!()
    }
    /// Whether `host:port` is auth-guarded (a bound host or a code-and-package host).
    pub fn auth_guarded(&self, host: &str, port: u16) -> bool {
        let _ = (host, port);
        todo!()
    }
    /// Whether a credential is bound to `host:port`.
    pub fn bound(&self, host: &str, port: u16) -> bool {
        let _ = (host, port);
        todo!()
    }
    /// The foreign-credential check, run before GATE (CRED-CHK-001).
    // @spec CRED-CHK-001, CRED-CHK-002, CRED-CHK-003, CRED-CHK-004
    pub fn check(&self, req: &Request, transport: Transport) -> Result<(), Denial> {
        let _ = (req, transport);
        todo!()
    }
    /// Substitute or inject after GATE allows. Returns the credentials applied.
    // @spec CRED-SUB-001, CRED-SUB-002, CRED-SUB-003, CRED-SUB-004, CRED-SUB-005, CRED-SUB-006, CRED-SUB-007, CRED-SUB-008, CRED-SUB-009
    pub fn substitute(&self, req: &mut Request, transport: Transport, degraded: bool) -> Result<Vec<Applied>, Denial> {
        let _ = (req, transport, degraded);
        todo!()
    }
    /// Hosts with `foreign_credential` denials this session, with the hint (CRED-CHK-005).
    // @spec CRED-CHK-005
    pub fn foreign_summary(&self) -> Vec<(String, String)> {
        todo!()
    }
    /// The (real value, placeholder) pairs bound to `host:port`, for response scrubbing.
    pub fn scrub_values(&self, host: &str, port: u16) -> Vec<(Arc<super::source::Secret>, String)> {
        let _ = (host, port);
        todo!()
    }
}
