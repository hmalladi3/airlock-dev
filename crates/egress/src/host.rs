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
    if let Some(inner) = text.strip_prefix('[') {
        let v6 = inner.strip_suffix(']').ok_or(InvalidHost)?;
        return v6
            .parse::<std::net::Ipv6Addr>()
            .map(|a| Host::Ip(IpAddr::V6(a)))
            .map_err(|_| InvalidHost);
    }
    if let Ok(ip) = text.parse::<IpAddr>() {
        return Ok(Host::Ip(ip));
    }
    let name = text.strip_suffix('.').unwrap_or(text);
    if name.is_empty()
        || name.len() > 253
        || name.chars().any(|c| c.is_control() || c.is_whitespace())
    {
        return Err(InvalidHost);
    }
    let ascii = idna::domain_to_ascii_strict(name)
        .map_err(|_| InvalidHost)?
        .to_ascii_lowercase();
    if ascii.is_empty()
        || ascii
            .split('.')
            .any(|l| l.is_empty() || l.len() > 63 || l.starts_with('-') || l.ends_with('-'))
    {
        return Err(InvalidHost);
    }
    // A name that looks like an address but didn't parse as one (e.g. `1.2.3`) is refused.
    if ascii
        .split('.')
        .next_back()
        .is_some_and(|l| l.bytes().all(|b| b.is_ascii_digit()))
    {
        return Err(InvalidHost);
    }
    Ok(Host::Name(ascii))
}

/// Whether `host:port` matches `pattern`: an IP literal only matches an IP-literal entry, and a
/// hostname entry never covers an IP literal.
// @spec EGR-REQ-005
pub fn allowed_by(pattern: &sandbox_core::policy::DomainPattern, host: &Host, port: u16) -> bool {
    if pattern.port.unwrap_or(443) != port {
        return false;
    }
    let pat_ip = pattern
        .host
        .trim_start_matches('[')
        .trim_end_matches(']')
        .parse::<IpAddr>()
        .ok();
    match (host, pat_ip) {
        (Host::Ip(ip), Some(p)) => !pattern.wildcard && *ip == p,
        (Host::Ip(_), None) => false,
        (Host::Name(_), Some(_)) => false,
        (Host::Name(n), None) => pattern.matches(n, port),
    }
}
