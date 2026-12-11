//! The single canonical address classifier (LNX-ADDR).

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Class {
    Loopback,
    Unspecified,
    Other,
}

/// Unmap IPv4-mapped IPv6 addresses.
// @spec LNX-ADDR-001
pub fn unmap(ip: IpAddr) -> IpAddr {
    match ip {
        IpAddr::V6(v6) => v6.to_ipv4_mapped().map_or(ip, IpAddr::V4),
        v4 => v4,
    }
}

// @spec LNX-ADDR-001, LNX-ADDR-002
pub fn classify(ip: IpAddr) -> Class {
    let ip = unmap(ip);
    if ip.is_unspecified() {
        Class::Unspecified
    } else if ip.is_loopback() {
        Class::Loopback
    } else {
        Class::Other
    }
}

/// A `connect` destination after rewriting the unspecified address (including its IPv4-mapped
/// form) to loopback (LNX-ADDR-003). Other addresses are returned unchanged.
// @spec LNX-ADDR-003
pub fn connect_target(sa: SocketAddr) -> SocketAddr {
    let ip = unmap(sa.ip());
    let ip = match ip {
        IpAddr::V4(v) if v.is_unspecified() => IpAddr::V4(Ipv4Addr::LOCALHOST),
        IpAddr::V6(v) if v.is_unspecified() => IpAddr::V6(Ipv6Addr::LOCALHOST),
        _ => return sa,
    };
    SocketAddr::new(ip, sa.port())
}
