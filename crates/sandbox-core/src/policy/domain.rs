//! Domain, IP and socket grammar (POL-NET).

use super::{LayerKind, PolicyError};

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

impl DomainPattern {
    pub fn parse(text: &str, layer: LayerKind, usage: DomainUsage) -> Result<DomainPattern, PolicyError> {
        let _ = (text, layer, usage);
        todo!("POL-NET-001")
    }

    /// Whether a request to `host:port` matches this pattern (POL-NET-001, POL-NET-002).
    pub fn matches(&self, host: &str, port: u16) -> bool {
        let _ = (host, port);
        todo!("POL-NET-001")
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
