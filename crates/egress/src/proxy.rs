//! The proxy server: listener, per-connection pipeline, tunnels and interception (EGR-LSN,
//! EGR-REQ, EGR-MODE, EGR-TLS, EGR-FAIL).

use std::net::{SocketAddr, TcpStream};
use std::sync::Arc;

use sandbox_core::audit::Event;
use sandbox_core::gate::engine::{NetDescriptor, Verdict};
use sandbox_core::http::{Request, Transport};
use sandbox_core::policy::DomainPattern;

use crate::auth::{PeerPorts, ProxyToken};
use crate::ca::Ca;
use crate::dns::{DnsConfig, Lookup};
use crate::upstream::Upstream;

pub enum Listen {
    /// Linux: bind `127.0.0.1:0`.
    Loopback,
    /// macOS: the slot's pre-bound socket.
    Adopt(std::net::TcpListener),
}

/// Opens TCP connections to checked addresses (a test double maps them to local servers).
pub trait Dialer: Send + Sync {
    fn dial(&self, addr: SocketAddr) -> std::io::Result<TcpStream>;
}

pub struct Direct;

impl Dialer for Direct {
    fn dial(&self, addr: SocketAddr) -> std::io::Result<TcpStream> {
        let _ = addr;
        todo!()
    }
}

/// Rewrites intercepted response bytes (CRED's scrubber).
pub type Scrubber = Box<dyn FnMut(&[u8]) -> Vec<u8> + Send>;

/// GATE, CRED and AUD, as the proxy sees them.
pub trait ProxyHooks: Send + Sync {
    fn audit(&self, ev: Event);
    /// An exact-host session approval exists (GATE-NET-002).
    fn approved(&self, host: &str, port: u16) -> bool;
    fn network_access(&self, d: &NetDescriptor) -> Verdict;
    /// GATE evaluation, with CRED's checks and substitution (intercepted and forward requests).
    /// May edit `req`'s headers. CRED substitutes only on `Transport::VerifiedTls`.
    fn request(&self, req: &mut Request, transport: Transport) -> Verdict;
    /// A response scrubber for intercepted responses from `host`.
    fn scrubber(&self, host: &str) -> Option<Scrubber> {
        let _ = host;
        None
    }
}

pub struct ProxyConfig {
    pub listen: Listen,
    pub token: ProxyToken,
    pub allow: Vec<DomainPattern>,
    pub credential_hosts: Vec<DomainPattern>,
    pub inspection_hosts: Vec<DomainPattern>,
    pub upstream: Upstream,
    pub ca: Arc<Ca>,
    /// Inherited CA certificates (DER), trusted for upstream verification as well.
    pub extra_roots: Vec<Vec<u8>>,
    pub lookup: Arc<dyn Lookup>,
    pub dns: DnsConfig,
    pub dialer: Arc<dyn Dialer>,
    /// Linux: the connect supervisor's published ports.
    pub peer_ports: Option<Arc<dyn PeerPorts>>,
}

pub struct Proxy {
    _p: (),
}

impl Proxy {
    // @spec EGR-LSN-001, EGR-LSN-002, EGR-REQ-001, EGR-REQ-007, EGR-REQ-009, EGR-MODE-005
    pub fn start(cfg: ProxyConfig, hooks: Arc<dyn ProxyHooks>) -> std::io::Result<Proxy> {
        let _ = (cfg, hooks);
        todo!()
    }
    pub fn addr(&self) -> SocketAddr {
        todo!()
    }
    /// `503 audit_degraded` for new requests; close every tunnel and intercepted connection.
    // @spec EGR-FAIL-001, EGR-FAIL-002
    pub fn set_degraded(&self) {
        todo!()
    }
    // @spec EGR-LSN-003
    pub fn stop_accepting(&self) {
        todo!()
    }
    /// PROC's forced phase ended.
    // @spec EGR-FAIL-003
    pub fn close_all(&self) {
        todo!()
    }
    pub fn open_connections(&self) -> usize {
        todo!()
    }
}
