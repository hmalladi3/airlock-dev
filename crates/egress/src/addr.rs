//! Destination address classification (EGR-DST).

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AddrClass {
    Blocked,
    Private,
    Public,
}

/// The IPv4 address embedded in an IPv4-mapped, NAT64 or 6to4 address.
// @spec EGR-DST-001
pub fn embedded_v4(a: Ipv6Addr) -> Option<Ipv4Addr> {
    let _ = a;
    todo!()
}

// @spec EGR-DST-001, EGR-DST-002, EGR-DST-003
pub fn classify(a: IpAddr) -> AddrClass {
    let _ = a;
    todo!()
}

/// Whether an IP-literal target is refused outright (EGR-REQ-006): loopback, link-local,
/// cloud-metadata or unspecified.
// @spec EGR-REQ-006
pub fn literal_blocked(a: IpAddr) -> bool {
    let _ = a;
    todo!()
}

/// How the host was allowed: `exact` for an exact-host entry or approval, or an exact IP literal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AllowedBy {
    Exact,
    Wildcard,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NoneUsable;

/// Keep the usable addresses, in order. `Err` when none remain
/// (`destination_address_blocked`).
// @spec EGR-DST-004
pub fn usable(addrs: &[IpAddr], by: AllowedBy) -> Result<Vec<IpAddr>, NoneUsable> {
    let _ = (addrs, by);
    todo!()
}
