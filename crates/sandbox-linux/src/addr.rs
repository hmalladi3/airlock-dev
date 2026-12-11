//! The single canonical address classifier (LNX-ADDR).

use std::net::{IpAddr, SocketAddr};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Class {
    Loopback,
    Unspecified,
    Other,
}

/// Unmap IPv4-mapped IPv6 addresses.
// @spec LNX-ADDR-001
pub fn unmap(ip: IpAddr) -> IpAddr {
    let _ = ip;
    todo!()
}

// @spec LNX-ADDR-001, LNX-ADDR-002
pub fn classify(ip: IpAddr) -> Class {
    let _ = ip;
    todo!()
}

/// A `connect` destination after rewriting the unspecified address to loopback of the same
/// family (LNX-ADDR-003).
// @spec LNX-ADDR-003
pub fn connect_target(sa: SocketAddr) -> SocketAddr {
    let _ = sa;
    todo!()
}
