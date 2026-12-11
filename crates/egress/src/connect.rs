//! Upstream connection attempts (EGR-DST-005, EGR-DST-006).

use std::net::SocketAddr;
use std::time::Duration;

pub const ATTEMPT_DELAY: Duration = Duration::from_millis(250);
pub const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

/// Try `addrs` in order with `dial`, starting the next attempt when the current one hasn't
/// succeeded within `delay`; give up after `overall`. Returns the first success.
// @spec EGR-DST-005, EGR-DST-006
pub fn staggered<T: Send + 'static>(
    addrs: &[SocketAddr],
    dial: std::sync::Arc<dyn Fn(SocketAddr) -> std::io::Result<T> + Send + Sync>,
    delay: Duration,
    overall: Duration,
) -> std::io::Result<T> {
    let _ = (addrs, dial, delay, overall);
    todo!()
}
