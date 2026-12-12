//! `airlock run`: session orchestration (CLI-RUN).

use std::io::Write;
use std::path::PathBuf;

use sandbox_core::policy::EnvSnapshot;

use crate::args::RunArgs;
use crate::interactive::Terminal;

/// The start-up steps, in the order CLI-RUN-001 fixes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    ParseArgs,
    NestedCheck,
    BlockSignals,
    EnvSnapshot,
    Detect,
    Locations,
    OpenSinks,
    PresetHint,
    LoadPolicy,
    Seed,
    Resolve,
    Credentials,
    WriterStart,
    SandboxPrepare,
    ProxyStart,
    Guard,
    StartupLine,
    Spawn,
    /// Background trust rebuild, git-config conflict scan, ancestor-environment scan.
    Deferred,
}

impl Step {
    /// Whether threads may exist while this step runs (CLI-RUN-002).
    pub fn threads_allowed(self) -> bool {
        todo!()
    }
}

pub const ORDER: &[Step] = &[
    Step::ParseArgs,
    Step::NestedCheck,
    Step::BlockSignals,
    Step::EnvSnapshot,
    Step::Detect,
    Step::Locations,
    Step::OpenSinks,
    Step::PresetHint,
    Step::LoadPolicy,
    Step::Seed,
    Step::Resolve,
    Step::Credentials,
    Step::WriterStart,
    Step::SandboxPrepare,
    Step::ProxyStart,
    Step::Guard,
    Step::StartupLine,
    Step::Spawn,
    Step::Deferred,
];

/// The deferred work, run after the agent has been executed (CLI-RUN-003).
pub const DEFERRED: &[&str] = &[
    "trust_rebuild",
    "git_config_conflict_scan",
    "ancestor_env_scan",
];

/// A pre-spawn failure.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Abort {
    /// `session.abort` reason code (e.g. `policy_invalid`, `user_cancelled`).
    pub reason: String,
    /// The one-line message naming the fix.
    pub message: String,
}

/// One step's work.
pub trait Steps {
    fn step(&mut self, s: Step) -> Result<(), Abort>;
}

/// Run `ORDER` until a step aborts.
// @spec CLI-RUN-001
pub fn run_steps(s: &mut dyn Steps) -> Result<(), Abort> {
    let _ = s;
    todo!()
}

/// The stderr line for an abort.
// @spec CLI-RUN-004
pub fn abort_line(a: &Abort) -> String {
    let _ = a;
    todo!()
}

/// What a session needs from its surroundings. `main` builds it from the password database
/// home, the process environment and the real terminal; tests inject their own.
pub struct SessionEnv {
    pub home: PathBuf,
    /// The inherited environment, copied once (CLI-RUN-005).
    pub env: EnvSnapshot,
    pub cwd: PathBuf,
    pub terminal: Box<dyn Terminal>,
    pub stderr: Box<dyn Write + Send>,
}

/// Run a session; returns airlock's exit code (the agent's, or 125/126/127).
// @spec CLI-RUN-001, CLI-RUN-002, CLI-RUN-003, CLI-RUN-004, CLI-RUN-005, CLI-RUN-006, CLI-NEST-001
pub fn session(args: RunArgs, env: SessionEnv) -> i32 {
    let _ = (args, env);
    todo!()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wait {
    /// Bytes are available on the terminal.
    Input,
    /// Ctrl-C byte, `SIGINT`, `SIGTERM` or `SIGHUP`: `user_cancelled`.
    Cancelled,
}

/// Wait on terminal input (`fd`) and the blocked signals together. Consumes a Ctrl-C byte.
// @spec CLI-RUN-007
pub fn wait_input(fd: std::os::fd::RawFd) -> std::io::Result<Wait> {
    let _ = fd;
    todo!()
}
