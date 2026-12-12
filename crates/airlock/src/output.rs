//! Everything the CLI prints: startup line, unsafe banner, notices, session-end summary
//! (CLI-OUT, CLI-SUM).

use std::io::Write;
use std::time::Duration;

use sandbox_core::policy::EnvSnapshot;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StartupInfo {
    pub session_id: String,
    /// The session sigil GATE prompts carry (GATE-UI-002).
    pub sigil: String,
    pub preset: Option<String>,
    /// Number of allowed hosts.
    pub hosts: usize,
    /// Active credentials with their destination hosts.
    pub credentials: Vec<(String, Vec<String>)>,
    pub interactive: bool,
    /// No `airlock.toml` and no preset hint (CLI-HINT-004).
    pub suggest_init: bool,
}

/// The startup line (one line, without a trailing newline).
// @spec CLI-OUT-001, CLI-OUT-004, CLI-INT-002, CLI-HINT-004
pub fn startup_line(i: &StartupInfo, quiet: bool) -> String {
    let _ = (i, quiet);
    todo!()
}

/// The framed `--unsafe-no-kernel-sandbox` banner naming each lost protection.
// @spec CLI-OUT-005
pub fn unsafe_banner(lost: &[String]) -> String {
    let _ = lost;
    todo!()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    Info,
    Warning,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notice {
    pub severity: Severity,
    pub text: String,
    pub fix: Option<String>,
}

/// Where components send notices after start-up begins.
pub struct NoticeSink {
    _p: (),
}

impl NoticeSink {
    /// `out` is stderr.
    pub fn new(interactive: bool, out: Box<dyn Write + Send>) -> NoticeSink {
        let _ = (interactive, out);
        todo!()
    }
    /// The agent has been spawned: from now on interactive sessions hold notices.
    pub fn spawned(&self) {
        todo!()
    }
    // @spec CLI-OUT-002, CLI-OUT-003
    pub fn emit(&self, n: Notice) {
        let _ = n;
        todo!()
    }
    /// The notices held for the session-end summary.
    pub fn held(&self) -> Vec<Notice> {
        todo!()
    }
}

// @spec CLI-OUT-006
pub fn use_color(stderr_tty: bool, env: &EnvSnapshot) -> bool {
    let _ = (stderr_tty, env);
    todo!()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SummaryInput {
    pub session_id: String,
    pub duration: Duration,
    /// The agent's exit, as text (e.g. `exit 0`, `killed by SIGTERM`).
    pub exit: String,
    pub allowed: u64,
    pub denied: u64,
    /// Prompts by outcome.
    pub prompts: Vec<(String, u64)>,
    pub injections: u64,
    /// Denied hosts with their counts, most-denied first.
    pub denied_hosts: Vec<(String, u64)>,
    pub foreign_hints: Vec<String>,
    pub guard_items: u64,
    pub notices: Vec<Notice>,
    /// `sealed`, `seal_failed`, `degraded` …
    pub seal: String,
    pub unsafe_banner: Option<String>,
}

/// The session-end summary; `None` when `--quiet` and nothing happened.
// @spec CLI-SUM-001, CLI-OUT-004, CLI-OUT-005
pub fn summary(s: &SummaryInput, quiet: bool) -> Option<String> {
    let _ = (s, quiet);
    todo!()
}
