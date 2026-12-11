//! Client authentication (EGR-AUTH).

use std::time::{Duration, Instant};

/// The per-session proxy token: 256 random bits, hex-encoded.
pub struct ProxyToken(String);

impl ProxyToken {
    /// Generate a token and register it with the audit scrubber before returning it.
    // @spec EGR-AUTH-001
    pub fn generate(register: &dyn Fn(&str)) -> ProxyToken {
        let _ = register;
        todo!()
    }
    pub fn from_value(v: &str) -> ProxyToken {
        ProxyToken(v.to_string())
    }
    pub fn value(&self) -> &str {
        &self.0
    }
    /// Check a `Proxy-Authorization` value: Basic, user `airlock`, the token, compared in
    /// constant time.
    // @spec EGR-AUTH-002, EGR-AUTH-003
    pub fn check(&self, header: Option<&[u8]>) -> AuthResult {
        let _ = header;
        todo!()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuthResult {
    Ok,
    /// No header: `407` with a challenge, keep the connection.
    Missing,
    /// `407` and close.
    Bad,
}

/// More than 20 failures within one second: close without a response for the rest of it.
pub const FAILURE_LIMIT: u32 = 20;

#[derive(Debug, Default)]
pub struct FailureLimiter {
    _p: (),
}

impl FailureLimiter {
    /// Record a failure at `now`; returns whether a `407` may still be sent.
    // @spec EGR-AUTH-004
    pub fn fail(&mut self, now: Instant) -> bool {
        let _ = now;
        todo!()
    }
}

/// Linux: the connect supervisor's published peer ports (LNX-NET-001).
pub trait PeerPorts: Send + Sync {
    fn is_published(&self, port: u16) -> bool;
}

pub const PUBLISH_WAIT: Duration = Duration::from_millis(100);

/// Wait up to `PUBLISH_WAIT` for `port` to be published.
// @spec EGR-AUTH-005
pub fn await_published(ports: &dyn PeerPorts, port: u16) -> bool {
    let _ = (ports, port);
    todo!()
}
