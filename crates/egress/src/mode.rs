//! Tunnel vs intercept and the client TLS peek (EGR-MODE).

use std::time::Duration;

use sandbox_core::policy::DomainPattern;

pub const PEEK_TIMEOUT: Duration = Duration::from_secs(10);

/// Code-and-package hosts, always intercepted.
pub const CODE_AND_PACKAGE_HOSTS: &[&str] = &["github.com", "gitlab.com", "bitbucket.org", "registry.npmjs.org", "upload.pypi.org", "crates.io"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Tunnel,
    Intercept,
}

// @spec EGR-MODE-001
pub fn choose(host: &str, port: u16, credential_hosts: &[DomainPattern], inspection_hosts: &[DomainPattern]) -> Mode {
    let _ = (host, port, credential_hosts, inspection_hosts);
    todo!()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Peek {
    /// More bytes needed.
    Incomplete,
    NotTls,
    Hello { sni: Option<String>, alpn: Vec<Vec<u8>> },
}

/// Parse a TLS ClientHello (possibly spread over several records) from the client's first bytes.
// @spec EGR-MODE-002
pub fn peek(bytes: &[u8]) -> Peek {
    let _ = bytes;
    todo!()
}

/// The peek's verdict: `Ok` to proceed, `Err(reason)` to close or deny.
// @spec EGR-MODE-003, EGR-MODE-004
pub fn check(peek: &Peek, connect_host: &crate::host::Host, mode: Mode) -> Result<(), &'static str> {
    let _ = (peek, connect_host, mode);
    todo!()
}
