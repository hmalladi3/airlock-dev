//! The per-request order on intercepted and forward requests: CRED's foreign-credential check,
//! then GATE, then credential substitution.

use super::Facts;
use super::engine::{Cancel, Gate, Verdict};
use crate::cred::broker::Broker;
use crate::http::{Request, Transport};

/// Run the check, GATE and substitution in order; the first denial wins and later steps don't
/// run. On allow, `req` carries the substituted credentials.
// @spec CRED-CHK-001, GATE-RULE-005
pub fn evaluate(broker: &Broker, gate: &Gate, req: &mut Request, transport: Transport, facts: &Facts, cancel: &Cancel, degraded: bool) -> Verdict {
    let _ = (broker, gate, req, transport, facts, cancel, degraded);
    todo!()
}
