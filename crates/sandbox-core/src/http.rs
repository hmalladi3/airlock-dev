//! The parsed-request view shared by EGR (which builds it), CRED (which checks and edits its
//! headers) and GATE (which classifies it).

/// How the request reaches its upstream.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Transport {
    /// An intercepted `CONNECT` session or a TLS-originated `https://` forward request, with the
    /// upstream certificate verified (EGR-TLS-004).
    VerifiedTls,
    /// An absolute-form `http://` forward request.
    Plaintext,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Header {
    pub name: String,
    pub value: Vec<u8>,
}

/// One parsed request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    pub method: String,
    /// Normalized host (lowercase punycode, no trailing dot; IP literals without brackets).
    pub host: String,
    pub port: u16,
    /// The origin-form target: path plus optional `?query`, as received (still percent-encoded).
    pub target: String,
    pub headers: Vec<Header>,
    /// A buffered prefix of the decoded body, when GATE asked for one (GATE-BUF-001).
    pub body_prefix: Option<BodyPrefix>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BodyPrefix {
    /// Decoded bytes, at most the requested limit.
    pub bytes: Vec<u8>,
    /// The whole body fit within the limit.
    pub complete: bool,
    /// The body could not be decoded (unsupported encoding, bad framing).
    pub undecodable: bool,
}

impl Request {
    pub fn new(method: &str, host: &str, port: u16, target: &str) -> Request {
        Request {
            method: method.into(),
            host: host.into(),
            port,
            target: target.into(),
            headers: vec![],
            body_prefix: None,
        }
    }
    pub fn with_header(mut self, name: &str, value: impl AsRef<[u8]>) -> Request {
        self.headers.push(Header {
            name: name.into(),
            value: value.as_ref().to_vec(),
        });
        self
    }
    /// The first value of `name`, compared case-insensitively.
    pub fn header(&self, name: &str) -> Option<&[u8]> {
        self.headers
            .iter()
            .find(|h| h.name.eq_ignore_ascii_case(name))
            .map(|h| h.value.as_slice())
    }
    /// The path part of the target.
    pub fn path(&self) -> &str {
        self.target.split('?').next().unwrap_or("")
    }
    /// The raw query string, without `?`.
    pub fn query(&self) -> Option<&str> {
        self.target.split_once('?').map(|(_, q)| q)
    }
    /// Query parameters as raw `(name, value)` pairs (not percent-decoded).
    pub fn query_params(&self) -> Vec<(&str, &str)> {
        self.query()
            .map(|q| {
                q.split('&')
                    .filter(|p| !p.is_empty())
                    .map(|p| p.split_once('=').unwrap_or((p, "")))
                    .collect()
            })
            .unwrap_or_default()
    }
}
