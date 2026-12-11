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
    let s = a.segments();
    let low = || Ipv4Addr::new((s[6] >> 8) as u8, s[6] as u8, (s[7] >> 8) as u8, s[7] as u8);
    if let Some(v4) = a.to_ipv4_mapped() {
        return Some(v4);
    }
    // NAT64 well-known prefix 64:ff9b::/96 and local-use 64:ff9b:1::/48.
    if s[0] == 0x64 && s[1] == 0xff9b && s[2..6] == [0, 0, 0, 0] {
        return Some(low());
    }
    if s[0] == 0x64 && s[1] == 0xff9b && s[2] == 1 {
        return Some(low());
    }
    // 6to4: 2002:AABB:CCDD::/48.
    if s[0] == 0x2002 {
        return Some(Ipv4Addr::new(
            (s[1] >> 8) as u8,
            s[1] as u8,
            (s[2] >> 8) as u8,
            s[2] as u8,
        ));
    }
    None
}

fn v4_class(a: Ipv4Addr) -> AddrClass {
    let o = a.octets();
    let blocked = o[0] == 127
        || o[0] == 0
        || (o[0] == 169 && o[1] == 254)
        || a == Ipv4Addr::new(100, 100, 100, 200)
        || a == Ipv4Addr::new(192, 0, 0, 192)
        || o[0] >= 224;
    if blocked {
        return AddrClass::Blocked;
    }
    let private = o[0] == 10
        || (o[0] == 172 && (16..32).contains(&o[1]))
        || (o[0] == 192 && o[1] == 168)
        || (o[0] == 100 && (64..128).contains(&o[1]));
    if private {
        AddrClass::Private
    } else {
        AddrClass::Public
    }
}

// @spec EGR-DST-001, EGR-DST-002, EGR-DST-003
pub fn classify(a: IpAddr) -> AddrClass {
    match a {
        IpAddr::V4(v4) => v4_class(v4),
        IpAddr::V6(v6) => {
            if let Some(v4) = embedded_v4(v6) {
                return v4_class(v4);
            }
            let s = v6.segments();
            if v6.is_loopback()
                || v6.is_unspecified()
                || (s[0] & 0xffc0) == 0xfe80
                || (s[0] & 0xff00) == 0xff00
                || v6 == "fd00:ec2::254".parse::<Ipv6Addr>().expect("literal")
            {
                AddrClass::Blocked
            } else if (s[0] & 0xfe00) == 0xfc00 {
                AddrClass::Private
            } else {
                AddrClass::Public
            }
        }
    }
}

/// Whether an IP-literal target is refused outright (EGR-REQ-006): loopback, link-local,
/// cloud-metadata or unspecified.
// @spec EGR-REQ-006
pub fn literal_blocked(a: IpAddr) -> bool {
    let v4 = |a: Ipv4Addr| {
        let o = a.octets();
        o[0] == 127
            || o[0] == 0
            || (o[0] == 169 && o[1] == 254)
            || a == Ipv4Addr::new(100, 100, 100, 200)
            || a == Ipv4Addr::new(192, 0, 0, 192)
    };
    match a {
        IpAddr::V4(a) => v4(a),
        IpAddr::V6(v6) => match embedded_v4(v6) {
            Some(a) => v4(a),
            None => {
                v6.is_loopback()
                    || v6.is_unspecified()
                    || (v6.segments()[0] & 0xffc0) == 0xfe80
                    || v6 == "fd00:ec2::254".parse::<Ipv6Addr>().expect("literal")
            }
        },
    }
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
    let out: Vec<IpAddr> = addrs
        .iter()
        .copied()
        .filter(|a| match classify(*a) {
            AddrClass::Public => true,
            AddrClass::Private => by == AllowedBy::Exact,
            AddrClass::Blocked => false,
        })
        .collect();
    if out.is_empty() {
        Err(NoneUsable)
    } else {
        Ok(out)
    }
}
