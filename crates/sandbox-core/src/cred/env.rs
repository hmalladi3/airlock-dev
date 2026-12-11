//! The agent's credential environment (CRED-ENV).

use std::ffi::OsString;

use super::Credential;
use super::placeholder::PlaceholderKey;
use crate::policy::EnvSnapshot;

/// The secret heuristic (CRED-ENV-004).
// @spec CRED-ENV-004
pub fn looks_secret(name: &str, value: &[u8]) -> bool {
    let _ = (name, value);
    todo!()
}

/// What CRED does to the agent's environment.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct EnvPlan {
    /// Variables removed (CRED-ENV-001 to -003), in launching-environment order.
    pub remove: Vec<OsString>,
    /// `placeholder_env` assignments (CRED-ENV-005).
    pub set: Vec<(String, String)>,
    /// Variables removed by the heuristic without a credential binding (CRED-ENV-006).
    pub unbound: Vec<String>,
}

impl EnvPlan {
    /// The one stderr line for unbound removals, when any.
    pub fn notice(&self) -> Option<String> {
        todo!()
    }
}

/// Compute the plan. `pass` is the resolved `[env] pass` list.
// @spec CRED-ENV-001, CRED-ENV-002, CRED-ENV-003, CRED-ENV-005, CRED-ENV-006
pub fn plan(launch: &EnvSnapshot, creds: &[Credential], key: &PlaceholderKey, pass: &[String]) -> EnvPlan {
    let _ = (launch, creds, key, pass);
    todo!()
}

/// Zero, in place in the process's original environment block, the values of `names`.
///
/// # Safety
/// The process must be single-threaded; nothing may read the environment concurrently.
// @spec CRED-ENV-007
pub unsafe fn zero_in_place(names: &[OsString]) {
    let _ = names;
    todo!()
}
