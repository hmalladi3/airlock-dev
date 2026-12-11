//! Domain, IP and socket grammar (POL-NET).

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

use super::{LayerKind, PolicyError};

include!(concat!(env!("OUT_DIR"), "/psl_parents.rs"));

/// Where a domain pattern is used; the rules differ slightly (POL-NET-010, POL-NET-011).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DomainUsage {
    NetworkAllow,
    CredentialDestination,
    GateHost,
    /// `[gating] git_hosts`: exact hosts only.
    GitHost,
    AuditInternal,
}

/// A normalized host pattern with an optional port.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct DomainPattern {
    /// Normalized host (lowercase punycode, no trailing dot), without any `*.` prefix.
    pub host: String,
    pub wildcard: bool,
    /// `None` means 443 only (POL-NET-002).
    pub port: Option<u16>,
}

fn err(spec: &'static str, text: &str, why: &str) -> PolicyError {
    PolicyError {
        spec,
        file: None,
        line: None,
        col: None,
        message: format!("invalid host pattern {text:?}: {why}"),
    }
}

/// The section of the Public Suffix List a wildcard base falls under: the base is a public
/// suffix, or has public suffixes beneath it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Section {
    Icann,
    Private,
}

fn suffix_section(base: &str) -> Option<Section> {
    if let Some(s) = psl::suffix(base.as_bytes())
        && s.as_bytes() == base.as_bytes()
    {
        match s.typ() {
            Some(psl::Type::Icann) => return Some(Section::Icann),
            Some(psl::Type::Private) => return Some(Section::Private),
            None => {}
        }
    }
    match PSL_PARENTS.binary_search_by(|(d, _, _)| (*d).cmp(base)) {
        Ok(i) if PSL_PARENTS[i].1 => Some(Section::Icann),
        Ok(i) if PSL_PARENTS[i].2 => Some(Section::Private),
        _ => None,
    }
}

/// RFC 5952 / dotted-quad canonical form, or an error.
fn canonical_ip(text: &str, ip: IpAddr) -> Result<(), PolicyError> {
    if ip.to_string() == text {
        Ok(())
    } else {
        Err(err(
            "POL-NET-006",
            text,
            "IP literals must be in canonical form",
        ))
    }
}

fn sensitive_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => v4.is_loopback() || v4.is_link_local() || v4.is_private(),
        IpAddr::V6(v6) => {
            let s0 = v6.segments()[0];
            v6.is_loopback() || (s0 & 0xffc0) == 0xfe80 || (s0 & 0xfe00) == 0xfc00
        }
    }
}

/// Lowercase, IDNA → punycode, trailing dot removed, LDH labels (POL-NET-003).
fn normalize_name(text: &str, name: &str) -> Result<String, PolicyError> {
    let name = name.strip_suffix('.').unwrap_or(name);
    let bad = |why: &str| err("POL-NET-003", text, why);
    if name.is_empty() {
        return Err(bad("empty host"));
    }
    let ascii = if name.is_ascii() {
        name.to_ascii_lowercase()
    } else {
        // Only letters and digits may be non-ASCII; IDNA would silently drop format characters
        // such as U+FEFF and U+200B.
        if name.chars().any(|c| !c.is_ascii() && !c.is_alphanumeric()) {
            return Err(bad("non-LDH character"));
        }
        idna::domain_to_ascii(name).map_err(|_| bad("not a valid internationalized name"))?
    };
    if ascii.len() > 253 {
        return Err(bad("host longer than 253 bytes"));
    }
    for label in ascii.split('.') {
        if label.is_empty() {
            return Err(bad("empty label"));
        }
        if label.len() > 63 {
            return Err(bad("label longer than 63 bytes"));
        }
        if !label
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        {
            return Err(bad("labels may contain only letters, digits and hyphens"));
        }
    }
    Ok(ascii)
}

impl DomainPattern {
    // @spec POL-NET-001, POL-NET-002, POL-NET-003, POL-NET-004, POL-NET-005, POL-NET-006, POL-NET-007, POL-NET-010, POL-NET-011
    pub fn parse(
        text: &str,
        layer: LayerKind,
        usage: DomainUsage,
    ) -> Result<DomainPattern, PolicyError> {
        let r = Self::parse_grammar(text, layer, usage);
        match usage {
            // `[audit] internal_domains` must follow the domain grammar (POL-FILE-009).
            DomainUsage::AuditInternal => r.map_err(|e| PolicyError {
                spec: "POL-FILE-009",
                ..e
            }),
            DomainUsage::GitHost => {
                let p = r?;
                if p.wildcard || p.port.is_some() {
                    return Err(err(
                        "POL-FILE-009",
                        text,
                        "git_hosts entries must be exact hostnames without a port",
                    ));
                }
                Ok(p)
            }
            _ => r,
        }
    }

    fn parse_grammar(
        text: &str,
        layer: LayerKind,
        usage: DomainUsage,
    ) -> Result<DomainPattern, PolicyError> {
        if text.is_empty() {
            return Err(err("POL-NET-003", text, "empty pattern"));
        }
        let port_of = |p: &str| -> Result<u16, PolicyError> {
            if p.is_empty() || !p.bytes().all(|b| b.is_ascii_digit()) {
                return Err(err(
                    "POL-NET-002",
                    text,
                    "the port must be a number from 1 to 65535",
                ));
            }
            match p.parse::<u32>() {
                Ok(n @ 1..=65535) => Ok(n as u16),
                _ => Err(err(
                    "POL-NET-002",
                    text,
                    "the port must be a number from 1 to 65535",
                )),
            }
        };
        // Split host and port.
        let (host, port, bracketed) = if let Some(rest) = text.strip_prefix('[') {
            let Some((h, after)) = rest.split_once(']') else {
                return Err(err("POL-NET-002", text, "unclosed `[`"));
            };
            let port = match after {
                "" => None,
                a => match a.strip_prefix(':') {
                    Some(p) => Some(port_of(p)?),
                    None => return Err(err("POL-NET-002", text, "expected `:port` after `]`")),
                },
            };
            (h, port, true)
        } else {
            match text.matches(':').count() {
                0 => (text, None, false),
                1 => {
                    let (h, p) = text.split_once(':').unwrap();
                    (h, Some(port_of(p)?), false)
                }
                _ => (text, None, false),
            }
        };
        if host == "*" {
            return Err(err("POL-NET-002", text, "a bare `*` is not allowed"));
        }
        // IPv6 literal.
        if host.contains(':') {
            let ip: Ipv6Addr = host
                .parse()
                .map_err(|_| err("POL-NET-006", text, "not a valid IPv6 literal"))?;
            if !bracketed
                && let Some((head, last)) = host.rsplit_once(':')
                && !last.is_empty()
                && last.bytes().all(|b| b.is_ascii_digit())
                && head.parse::<Ipv6Addr>().is_ok()
            {
                return Err(err(
                    "POL-NET-002",
                    text,
                    "ambiguous port; write IPv6 literals with a port as [addr]:port",
                ));
            }
            canonical_ip(host, IpAddr::V6(ip))?;
            return Self::finish_ip(text, IpAddr::V6(ip), port, layer);
        }
        if bracketed {
            return Err(err(
                "POL-NET-002",
                text,
                "brackets are only for IPv6 literals",
            ));
        }
        let (wildcard, name) = match host.strip_prefix("*.") {
            Some(rest) => (true, rest),
            None => (false, host),
        };
        if name.contains('*') {
            return Err(err(
                "POL-NET-003",
                text,
                "`*` is only allowed as a leading `*.` label",
            ));
        }
        // IPv4-looking: the last label is numeric or hex.
        let trimmed = name.strip_suffix('.').unwrap_or(name);
        let last = trimmed.rsplit('.').next().unwrap_or("");
        let looks_ip = !last.is_empty()
            && (last.bytes().all(|b| b.is_ascii_digit())
                || last.to_ascii_lowercase().starts_with("0x"));
        if looks_ip {
            if wildcard {
                return Err(err(
                    "POL-NET-003",
                    text,
                    "wildcards don't apply to IP literals",
                ));
            }
            let ip: Ipv4Addr = name.parse().map_err(|_| {
                err(
                    "POL-NET-006",
                    text,
                    "IPv4 literals must be canonical dotted quads",
                )
            })?;
            canonical_ip(name, IpAddr::V4(ip))?;
            return Self::finish_ip(text, IpAddr::V4(ip), port, layer);
        }
        let host = normalize_name(text, name)?;
        if wildcard && let Some(section) = suffix_section(&host) {
            match (section, usage) {
                (Section::Icann, _) => {
                    return Err(err(
                        "POL-NET-004",
                        text,
                        "a wildcard on a public suffix matches unrelated sites",
                    ));
                }
                (Section::Private, DomainUsage::CredentialDestination) => {
                    return Err(err(
                        "POL-NET-010",
                        text,
                        "a credential must never go to shared hosting",
                    ));
                }
                (Section::Private, _) if layer == LayerKind::Project => {
                    return Err(err(
                        "POL-NET-005",
                        text,
                        "a project file may not allow a wildcard on shared hosting",
                    ));
                }
                _ => {}
            }
        }
        Ok(DomainPattern {
            host,
            wildcard,
            port,
        })
    }

    fn finish_ip(
        text: &str,
        ip: IpAddr,
        port: Option<u16>,
        layer: LayerKind,
    ) -> Result<DomainPattern, PolicyError> {
        if layer == LayerKind::Project && sensitive_ip(ip) {
            return Err(err(
                "POL-NET-007",
                text,
                "a project file may not allow loopback, link-local, metadata or private addresses",
            ));
        }
        Ok(DomainPattern {
            host: ip.to_string(),
            wildcard: false,
            port,
        })
    }

    /// Whether a request to `host:port` matches this pattern (POL-NET-001, POL-NET-002).
    pub fn matches(&self, host: &str, port: u16) -> bool {
        if self.port.unwrap_or(443) != port {
            return false;
        }
        let h = host.strip_suffix('.').unwrap_or(host).to_ascii_lowercase();
        if self.wildcard {
            h.len() > self.host.len() + 1
                && h.ends_with(&self.host)
                && h.as_bytes()[h.len() - self.host.len() - 1] == b'.'
        } else {
            h == self.host
        }
    }
}

impl std::fmt::Display for DomainPattern {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.wildcard {
            write!(f, "*.")?;
        }
        if self.host.contains(':') && self.port.is_some() {
            write!(f, "[{}]", self.host)?;
        } else {
            write!(f, "{}", self.host)?;
        }
        if let Some(p) = self.port {
            write!(f, ":{p}")?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    // @spec POL-NET-004, POL-NET-005, POL-NET-010
    #[test]
    fn vendored_psl_rules_match_the_linked_psl_crate() {
        // Every plain ASCII rule in the vendored list is a known suffix to the linked crate, so
        // the derived parents come from the same list the lookups use.
        let mut checked = 0;
        for rule in include_str!("../../data/psl-rules.txt")
            .lines()
            .map(str::trim)
        {
            if rule.is_empty()
                || rule.starts_with("//")
                || rule.starts_with('!')
                || rule.starts_with("*.")
                || !rule.is_ascii()
            {
                continue;
            }
            let s =
                psl::suffix(rule.as_bytes()).unwrap_or_else(|| panic!("{rule}: unknown to psl"));
            assert!(
                s.is_known() && s.as_bytes() == rule.as_bytes(),
                "{rule}: psl resolves it to {:?}",
                std::str::from_utf8(s.as_bytes())
            );
            checked += 1;
        }
        assert!(checked > 5_000, "only {checked} rules checked");
    }

    #[test]
    fn derived_parents_include_shared_hosting_bases() {
        for (d, icann, private) in [("amazonaws.com", false, true), ("kawasaki.jp", true, false)] {
            let i = super::PSL_PARENTS
                .binary_search_by(|(x, _, _)| (*x).cmp(d))
                .unwrap_or_else(|_| panic!("{d} missing"));
            assert_eq!(
                (super::PSL_PARENTS[i].1, super::PSL_PARENTS[i].2),
                (icann, private),
                "{d}"
            );
        }
    }
}
