//! Response scrubbing on hosts with a bound credential (CRED-SCR).

/// A streaming scrubber over one body or one WebSocket message stream.
pub struct StreamScrubber {
    _p: (),
}

impl StreamScrubber {
    /// `values` are (real value, placeholder) pairs; token patterns are always matched.
    // @spec CRED-SCR-001, CRED-SCR-002, CRED-SCR-004
    pub fn new(values: &[(Vec<u8>, String)]) -> StreamScrubber {
        let _ = values;
        todo!()
    }
    /// Feed a chunk; returns the bytes that can be forwarded now.
    pub fn push(&mut self, chunk: &[u8]) -> Vec<u8> {
        let _ = chunk;
        todo!()
    }
    /// End of stream: the rest.
    pub fn finish(&mut self) -> Vec<u8> {
        todo!()
    }
    /// Bytes currently held back.
    pub fn held(&self) -> usize {
        todo!()
    }
    /// The longest pattern length (the holdback bound).
    pub fn max_holdback(&self) -> usize {
        todo!()
    }
}

/// Scrub one header value.
pub fn scrub_header_value(values: &[(Vec<u8>, String)], value: &[u8]) -> Vec<u8> {
    let _ = (values, value);
    todo!()
}

/// The client's HTTP version.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClientVersion {
    Http10,
    Http11,
    Http2,
}

/// How a scrubbed response body is framed toward the client.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Framing {
    /// Unchanged: `HEAD`, `204`, `304`, or no body.
    Untouched,
    Chunked,
    CloseDelimited,
    /// HTTP/2: no length.
    NoLength,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decoding {
    Identity,
    Gzip,
    Deflate,
    Brotli,
}

/// The response plan: framing, decoding, and headers to drop.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResponsePlan {
    pub framing: Framing,
    pub decoding: Decoding,
    /// Header names to remove (`Content-Length`, `Content-Encoding`).
    pub remove: Vec<String>,
}

/// Plan the scrubbed response, or refuse it with `unscrubbable_encoding` (CRED-SCR-005/006).
// @spec CRED-SCR-005, CRED-SCR-006
pub fn plan_response(method: &str, status: u16, headers: &[(String, Vec<u8>)], client: ClientVersion) -> Result<ResponsePlan, &'static str> {
    let _ = (method, status, headers, client);
    todo!()
}

/// A streaming decoder for `gzip`, `deflate` and `br` (Brotli limited to a 16 MiB window).
pub struct Decoder {
    _p: (),
}

impl Decoder {
    pub fn new(d: Decoding) -> Decoder {
        let _ = d;
        todo!()
    }
    /// Decode a chunk; `Err("unscrubbable_encoding")` on corrupt input or an oversized window.
    pub fn push(&mut self, chunk: &[u8]) -> Result<Vec<u8>, &'static str> {
        let _ = chunk;
        todo!()
    }
    pub fn finish(&mut self) -> Result<Vec<u8>, &'static str> {
        todo!()
    }
}

/// WebSocket scrubbing: server-to-client data messages are scrubbed whole and re-framed;
/// client-to-server frames pass unchanged (CRED-SCR-003, CRED-SCR-007).
pub struct WsScrubber {
    _p: (),
}

impl WsScrubber {
    // @spec CRED-SCR-003, CRED-SCR-007
    pub fn new(values: &[(Vec<u8>, String)]) -> WsScrubber {
        let _ = values;
        todo!()
    }
    /// Bytes from the server; returns re-framed bytes for the client.
    pub fn from_server(&mut self, bytes: &[u8]) -> Result<Vec<u8>, &'static str> {
        let _ = bytes;
        todo!()
    }
    /// Bytes from the client; returned unchanged.
    pub fn from_client(&mut self, bytes: &[u8]) -> Vec<u8> {
        bytes.to_vec()
    }
}
