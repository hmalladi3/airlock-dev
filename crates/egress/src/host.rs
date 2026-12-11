//! Target host normalization (EGR-REQ-004, EGR-REQ-005).

use std::net::IpAddr;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Host {
    Name(String),
    Ip(IpAddr),
}

impl Host {
    pub fn as_str(&self) -> String {
        match self {
            Host::Name(n) => n.clone(),
            Host::Ip(ip) => ip.to_string(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InvalidHost;

/// Lowercase, IDNA to punycode, strip one trailing dot; bracketed IPv6 and IPv4 literals become
/// `Host::Ip`. `Err` when normalization fails.
// @spec EGR-REQ-004
pub fn normalize(text: &str) -> Result<Host, InvalidHost> {
    let _ = text;
    todo!()
}

/// Whether `host:port` matches `pattern`: an IP literal only matches an IP-literal entry, and a
/// hostname entry never covers an IP literal.
// @spec EGR-REQ-005
pub fn allowed_by(pattern: &sandbox_core::policy::DomainPattern, host: &Host, port: u16) -> bool {
    let _ = (pattern, host, port);
    todo!()
}
