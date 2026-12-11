//! The agent's environment (PROC-SPAWN-009) and scrubbing the supervisor's own (PROC-SPAWN-010).

use std::ffi::{OsStr, OsString};

/// Which component contributed a variable. Later sources override earlier ones and the
/// inherited environment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum EnvSource {
    Proxy,
    Credentials,
    Platform,
    Cli,
}

/// Build the agent's environment: `inherited` minus every variable `strip` selects, plus
/// `contributions` applied in [`EnvSource`] order. The result keeps the inherited order, with
/// new variables appended in contribution order.
// @spec PROC-SPAWN-009
pub fn build_agent_env(
    inherited: &[(OsString, OsString)],
    strip: &dyn Fn(&OsStr) -> bool,
    contributions: &[(EnvSource, String, String)],
) -> Vec<(OsString, OsString)> {
    let _ = (inherited, strip, contributions);
    todo!()
}

/// Overwrite the supervisor's initial environment strings in place (the memory `environ`
/// pointed at when the process started), so other same-uid processes reading this process's
/// environment see no values. Call after the agent's environment has been built from a copy.
///
/// # Safety
/// No other thread may read the environment concurrently.
// @spec PROC-SPAWN-010
pub unsafe fn scrub_initial_environ() {
    todo!()
}
