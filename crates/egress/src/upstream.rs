//! The inherited corporate upstream proxy (EGR-UP).

use sandbox_core::policy::EnvSnapshot;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProxyUrl {
    pub https: bool,
    pub host: String,
    pub port: u16,
    /// Userinfo from the URL: sent as Basic `Proxy-Authorization` to this proxy only.
    pub auth: Option<(String, String)>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Upstream {
    /// For `https` destinations and tunnels.
    pub https: Option<ProxyUrl>,
    /// For plain `http` destinations.
    pub http: Option<ProxyUrl>,
    pub no_proxy: Vec<String>,
}

/// Read the inherited proxy variables, preferring lowercase. Returns the warnings to print
/// (one for an ignored `socks*` URL).
// @spec EGR-UP-001, EGR-UP-004
pub fn from_env(env: &EnvSnapshot) -> (Upstream, Vec<String>) {
    let _ = env;
    todo!()
}

impl Upstream {
    /// The proxy to use for `host:port` (`tls` for TLS and tunnels), after the no-proxy list
    /// (curl's rules).
    // @spec EGR-UP-002
    pub fn for_dest(&self, host: &str, port: u16, tls: bool) -> Option<&ProxyUrl> {
        let _ = (host, port, tls);
        todo!()
    }
}

/// The `CONNECT` request airlock sends to the upstream proxy.
// @spec EGR-UP-002, EGR-UP-003
pub fn connect_request(p: &ProxyUrl, host: &str, port: u16) -> Vec<u8> {
    let _ = (p, host, port);
    todo!()
}

/// `Proxy-Authorization` for an absolute-form plain-HTTP request through the proxy.
// @spec EGR-UP-003
pub fn auth_header(p: &ProxyUrl) -> Option<(String, Vec<u8>)> {
    let _ = p;
    todo!()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConnectOutcome {
    Established,
    /// `502 upstream_proxy_auth`: a scheme other than Basic was demanded.
    AuthScheme,
    Refused(u16),
}

/// Interpret the upstream proxy's response to `CONNECT`.
// @spec EGR-UP-006
pub fn connect_outcome(status: u16, headers: &[(String, Vec<u8>)]) -> ConnectOutcome {
    let _ = (status, headers);
    todo!()
}

/// While chaining: the addresses to check, or `None` to proceed by hostname when local
/// resolution failed.
// @spec EGR-UP-005
pub fn chained_addresses(local: Result<Vec<std::net::IpAddr>, crate::dns::DnsError>) -> Option<Vec<std::net::IpAddr>> {
    let _ = local;
    todo!()
}
