//! Strict HTTP/1.1 parsing, hygiene and re-serialization (EGR-HTTP).

pub const MAX_HEAD: usize = 64 * 1024;
pub const MAX_FIELDS: usize = 100;
pub const H2_PREFACE: &[u8] = b"PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Head {
    pub method: String,
    pub target: String,
    /// `"HTTP/1.1"` or `"HTTP/1.0"`.
    pub version: String,
    pub headers: Vec<(String, Vec<u8>)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResponseHead {
    pub version: String,
    pub status: u16,
    pub reason: String,
    pub headers: Vec<(String, Vec<u8>)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Framing {
    None,
    Length(u64),
    Chunked,
    /// Responses only: read to close.
    Close,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Malformed;

/// Parse a request head from the front of `buf`. `Ok(None)` when more bytes are needed;
/// `Ok(Some((head, framing, consumed)))` when complete.
// @spec EGR-HTTP-001
pub fn parse_request(buf: &[u8]) -> Result<Option<(Head, Framing, usize)>, Malformed> {
    let _ = buf;
    todo!()
}

/// Parse a response head; `method` decides bodyless responses.
// @spec EGR-HTTP-008
pub fn parse_response(buf: &[u8], method: &str) -> Result<Option<(ResponseHead, Framing, usize)>, Malformed> {
    let _ = (buf, method);
    todo!()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChunkEvent {
    Data(Vec<u8>),
    Trailers(Vec<(String, Vec<u8>)>),
}

/// Incremental chunked decoder: chunk extensions are dropped.
#[derive(Debug, Default)]
pub struct ChunkDecoder {
    _p: (),
}

impl ChunkDecoder {
    /// Feed bytes; returns events and whether the body is complete.
    // @spec EGR-HTTP-001
    pub fn push(&mut self, bytes: &[u8]) -> Result<(Vec<ChunkEvent>, bool), Malformed> {
        let _ = bytes;
        todo!()
    }
}

/// Remove proxy and hop-by-hop fields. `upgrade` keeps `Upgrade` (and `Connection: upgrade`) on
/// an upgrade handshake; `h2` keeps `TE: trailers`.
// @spec EGR-HTTP-005
pub fn hygiene(headers: &mut Vec<(String, Vec<u8>)>, upgrade: bool, h2: bool) {
    let _ = (headers, upgrade, h2);
    todo!()
}

/// Build the upstream head from parsed fields: always `HTTP/1.1`, fields in order.
// @spec EGR-HTTP-002
pub fn serialize_request(head: &Head) -> Vec<u8> {
    let _ = head;
    todo!()
}

/// Re-chunk one piece of body data (`data` empty ends the body; trailers follow).
// @spec EGR-HTTP-002
pub fn chunk(data: &[u8], last: bool, trailers: &[(String, Vec<u8>)]) -> Vec<u8> {
    let _ = (data, last, trailers);
    todo!()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    Connect { host: String, port: u16 },
    Absolute { https: bool, host: String, port: u16, path: String, authority: String },
}

/// Classify a request target (EGR-REQ-001). `Err` for origin-form and other schemes.
// @spec EGR-REQ-001
pub fn parse_target(method: &str, target: &str) -> Result<Target, Malformed> {
    let _ = (method, target);
    todo!()
}

/// Whether an intercepted request's `Host`/`:authority` agrees with the `CONNECT` target.
// @spec EGR-HTTP-006
pub fn host_matches_connect(host: &str, connect_host: &str, connect_port: u16) -> bool {
    let _ = (host, connect_host, connect_port);
    todo!()
}

/// Whether an absolute-form request's `Host` agrees with its target authority.
// @spec EGR-HTTP-007
pub fn host_matches_authority(host: &str, authority: &str, https: bool) -> bool {
    let _ = (host, authority, https);
    todo!()
}

/// HTTP/2 request header validation: no connection-specific fields, lowercase names, and an
/// `:authority` that agrees with the `CONNECT` target. `Err(reason)` otherwise.
// @spec EGR-TLS-006
pub fn check_h2_request(headers: &[(String, Vec<u8>)], connect_host: &str, connect_port: u16) -> Result<(), &'static str> {
    let _ = (headers, connect_host, connect_port);
    todo!()
}

/// The HTTP/2 client settings airlock sends upstream.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct H2Settings {
    pub enable_push: bool,
}

// @spec EGR-TLS-006
pub fn upstream_h2_settings() -> H2Settings {
    todo!()
}

/// A complete proxy-generated response.
pub fn response(status: u16, extra: &[(&str, &str)], body: &str) -> Vec<u8> {
    let _ = (status, extra, body);
    todo!()
}
