//! DNS resolution (EGR-DNS).

use std::net::IpAddr;
use std::sync::Arc;
use std::time::Duration;

use sandbox_core::audit::Event;

/// The platform resolver, or a test double.
pub trait Lookup: Send + Sync + 'static {
    fn lookup(&self, host: &str) -> std::io::Result<Vec<IpAddr>>;
}

/// `getaddrinfo`.
pub struct Platform;

impl Lookup for Platform {
    fn lookup(&self, host: &str) -> std::io::Result<Vec<IpAddr>> {
        let _ = host;
        todo!()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DnsConfig {
    pub threads: usize,
    pub queue: usize,
    pub timeout: Duration,
    pub ttl_ok: Duration,
    pub ttl_err: Duration,
}

impl Default for DnsConfig {
    fn default() -> Self {
        DnsConfig { threads: 4, queue: 64, timeout: Duration::from_secs(5), ttl_ok: Duration::from_secs(30), ttl_err: Duration::from_secs(5) }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DnsError {
    /// `503 dns_busy`.
    Busy,
    /// `502 dns_timeout`.
    Timeout,
    Failed(String),
}

pub struct Resolver {
    _p: (),
}

impl Resolver {
    // @spec EGR-DNS-001, EGR-DNS-002, EGR-DNS-003, EGR-DNS-004
    pub fn new(lookup: Arc<dyn Lookup>, cfg: DnsConfig, audit: Arc<dyn Fn(Event) + Send + Sync>) -> Resolver {
        let _ = (lookup, cfg, audit);
        todo!()
    }
    pub fn resolve(&self, host: &str) -> Result<Vec<IpAddr>, DnsError> {
        let _ = host;
        todo!()
    }
}
