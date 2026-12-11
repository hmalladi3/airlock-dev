//! The exit-status contract (PROC-EXIT).

use std::path::PathBuf;

/// How the agent ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AgentOutcome {
    Exited(i32),
    Signaled(i32),
    /// `exec` failed in the child.
    ExecFailed {
        errno: i32,
        path: PathBuf,
        /// Whether the executable's path lies under any read or write grant.
        in_read_grant: bool,
    },
}

/// What airlock does on exit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExitPlan {
    pub code: i32,
    /// Signal to re-raise against airlock before falling back to `code`.
    pub raise: Option<i32>,
    /// Message for stderr.
    pub message: Option<String>,
    /// Record a policy-denial audit event (PROC-EXIT-004).
    pub audit_policy_denial: bool,
}

// @spec PROC-EXIT-001, PROC-EXIT-003, PROC-EXIT-004, PROC-EXIT-005
pub fn plan_exit(outcome: &AgentOutcome) -> ExitPlan {
    let _ = outcome;
    todo!()
}

/// Carry out `plan`: reset and raise its signal (the caller restores the terminal first),
/// then exit with its code.
// @spec PROC-EXIT-002
pub fn exit_with(plan: &ExitPlan) -> ! {
    let _ = plan;
    todo!()
}
