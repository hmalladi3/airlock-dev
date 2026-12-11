//! Tunnel vs intercept and the client TLS peek (EGR-MODE).

use std::time::Duration;

use sandbox_core::policy::DomainPattern;

use crate::host::Host;

pub const PEEK_TIMEOUT: Duration = Duration::from_secs(10);

/// Code-and-package hosts, always intercepted.
pub const CODE_AND_PACKAGE_HOSTS: &[&str] = &[
    "github.com",
    "gitlab.com",
    "bitbucket.org",
    "registry.npmjs.org",
    "upload.pypi.org",
    "crates.io",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Tunnel,
    Intercept,
}

// @spec EGR-MODE-001
pub fn choose(
    host: &str,
    port: u16,
    credential_hosts: &[DomainPattern],
    inspection_hosts: &[DomainPattern],
) -> Mode {
    let hit = credential_hosts
        .iter()
        .chain(inspection_hosts)
        .any(|p| p.matches(host, port))
        || (port == 443 && CODE_AND_PACKAGE_HOSTS.contains(&host));
    if hit { Mode::Intercept } else { Mode::Tunnel }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Peek {
    /// More bytes needed.
    Incomplete,
    NotTls,
    Hello {
        sni: Option<String>,
        alpn: Vec<Vec<u8>>,
    },
}

/// The largest ClientHello reassembled.
const MAX_HELLO: usize = 64 * 1024;

struct R<'a> {
    b: &'a [u8],
    i: usize,
}

impl<'a> R<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let s = self.b.get(self.i..self.i.checked_add(n)?)?;
        self.i += n;
        Some(s)
    }
    fn u8(&mut self) -> Option<usize> {
        self.take(1).map(|b| b[0] as usize)
    }
    fn u16(&mut self) -> Option<usize> {
        self.take(2)
            .map(|b| u16::from_be_bytes([b[0], b[1]]) as usize)
    }
    fn vec8(&mut self) -> Option<&'a [u8]> {
        let n = self.u8()?;
        self.take(n)
    }
    fn vec16(&mut self) -> Option<&'a [u8]> {
        let n = self.u16()?;
        self.take(n)
    }
}

fn parse_hello(msg: &[u8]) -> Option<(Option<String>, Vec<Vec<u8>>)> {
    let mut r = R { b: msg, i: 0 };
    r.take(2)?; // legacy_version
    r.take(32)?; // random
    r.vec8()?; // session id
    r.vec16()?; // cipher suites
    r.vec8()?; // compression
    let mut sni = None;
    let mut alpn = Vec::new();
    if r.i == msg.len() {
        return Some((sni, alpn));
    }
    let mut ext = R {
        b: r.vec16()?,
        i: 0,
    };
    while ext.i < ext.b.len() {
        let ty = ext.u16()?;
        let mut body = R {
            b: ext.vec16()?,
            i: 0,
        };
        match ty {
            0 => {
                let mut list = R {
                    b: body.vec16()?,
                    i: 0,
                };
                while list.i < list.b.len() {
                    let kind = list.u8()?;
                    let name = list.vec16()?;
                    if kind == 0 {
                        sni = Some(String::from_utf8(name.to_vec()).ok()?);
                    }
                }
            }
            16 => {
                let mut list = R {
                    b: body.vec16()?,
                    i: 0,
                };
                while list.i < list.b.len() {
                    alpn.push(list.vec8()?.to_vec());
                }
            }
            _ => {}
        }
    }
    Some((sni, alpn))
}

/// Parse a TLS ClientHello (possibly spread over several records) from the client's first bytes.
// @spec EGR-MODE-002
pub fn peek(bytes: &[u8]) -> Peek {
    if bytes.is_empty() {
        return Peek::Incomplete;
    }
    if bytes[0] != 0x16 {
        return Peek::NotTls;
    }
    let mut hs: Vec<u8> = Vec::new();
    let mut i = 0;
    loop {
        let Some(h) = bytes.get(i..i + 5) else {
            return Peek::Incomplete;
        };
        if h[0] != 0x16 || h[1] != 0x03 {
            return Peek::NotTls;
        }
        let len = u16::from_be_bytes([h[3], h[4]]) as usize;
        if len == 0 || len > 16384 + 2048 {
            return Peek::NotTls;
        }
        let Some(body) = bytes.get(i + 5..i + 5 + len) else {
            // Use what's there to detect a non-hello early.
            hs.extend_from_slice(&bytes[i + 5..]);
            if hs.first().is_some_and(|t| *t != 1) {
                return Peek::NotTls;
            }
            return Peek::Incomplete;
        };
        hs.extend_from_slice(body);
        i += 5 + len;
        if hs[0] != 1 {
            return Peek::NotTls;
        }
        if hs.len() >= 4 {
            let need = 4 + (((hs[1] as usize) << 16) | ((hs[2] as usize) << 8) | hs[3] as usize);
            if need > MAX_HELLO {
                return Peek::NotTls;
            }
            if hs.len() >= need {
                return match parse_hello(&hs[4..need]) {
                    Some((sni, alpn)) => Peek::Hello { sni, alpn },
                    None => Peek::NotTls,
                };
            }
        }
    }
}

/// The peek's verdict: `Ok` to proceed, `Err(reason)` to close or deny.
// @spec EGR-MODE-003, EGR-MODE-004
pub fn check(peek: &Peek, connect_host: &Host, mode: Mode) -> Result<(), &'static str> {
    match peek {
        Peek::Incomplete => Err("tls_peek_timeout"),
        Peek::NotTls => match mode {
            Mode::Intercept => Err("intercept_requires_tls"),
            Mode::Tunnel => Ok(()),
        },
        Peek::Hello { sni, .. } => {
            let sni = sni
                .as_deref()
                .map(|s| s.strip_suffix('.').unwrap_or(s).to_ascii_lowercase());
            match (connect_host, sni) {
                (Host::Name(n), Some(s)) if *n == s => Ok(()),
                (Host::Name(_), _) => Err("sni_mismatch"),
                (Host::Ip(_), None) => Ok(()),
                (Host::Ip(ip), Some(s))
                    if s.trim_start_matches('[')
                        .trim_end_matches(']')
                        .parse::<std::net::IpAddr>()
                        .ok()
                        == Some(*ip) =>
                {
                    Ok(())
                }
                (Host::Ip(_), Some(_)) => Err("sni_mismatch"),
            }
        }
    }
}
