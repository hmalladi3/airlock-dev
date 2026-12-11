//! The spawn sequence (PROC-SPAWN): fork from the main thread, an async-signal-safe child that
//! only applies prepared artifacts, and a handshake that gates `exec` on supervisor readiness.

use std::ffi::CString;
use std::io;
use std::os::fd::{OwnedFd, RawFd};

use super::Pid;

/// Everything the child needs, built before `fork`.
#[derive(Debug, Clone)]
pub struct Command {
    /// The executable, as passed to `execve`.
    pub program: CString,
    pub argv: Vec<CString>,
    /// `NAME=value` entries.
    pub env: Vec<CString>,
    pub cwd: Option<CString>,
}

/// A platform sandbox applied in the child between fd cleanup and `exec`.
pub trait ChildSandbox {
    /// Runs in the forked child. Must be async-signal-safe: no allocation, no locks. May use
    /// `handshake` to pass descriptors to the supervisor. Returns an errno on failure.
    fn apply_in_child(&self, handshake: RawFd) -> Result<(), i32>;
    /// Runs in the supervisor after `fork` and before the child is released to `exec`.
    fn after_fork(&mut self, handshake: RawFd, child: Pid) -> io::Result<()>;
}

/// No sandbox (tests, and `--unsafe-no-kernel-sandbox` with nothing available).
pub struct NoSandbox;

impl ChildSandbox for NoSandbox {
    fn apply_in_child(&self, _handshake: RawFd) -> Result<(), i32> {
        Ok(())
    }
    fn after_fork(&mut self, _handshake: RawFd, _child: Pid) -> io::Result<()> {
        Ok(())
    }
}

#[derive(Debug, Default)]
pub struct SpawnOptions {
    /// Interactive sessions: the pty slave, made the child's controlling terminal and stdio.
    pub pty_slave: Option<OwnedFd>,
}

/// Where the child failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChildStage {
    Setup,
    Sandbox,
    Exec,
}

#[derive(Debug)]
pub enum SpawnError {
    /// `spawn` was called off the main thread (PROC-SPAWN-002).
    NotMainThread,
    Io(io::Error),
    /// The child reported a failure over the handshake.
    Child { stage: ChildStage, errno: i32 },
}

impl std::fmt::Display for SpawnError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SpawnError::NotMainThread => write!(f, "the agent must be spawned from the main thread"),
            SpawnError::Io(e) => write!(f, "{e}"),
            SpawnError::Child { stage, errno } => {
                write!(f, "{stage:?} failed in the child: {}", io::Error::from_raw_os_error(*errno))
            }
        }
    }
}

impl std::error::Error for SpawnError {}

/// The running agent. Its process group id equals its pid (`setsid`).
#[derive(Debug)]
pub struct Spawned {
    pub pid: Pid,
}

/// Fork and exec the agent (PROC-SPAWN-002…008, PROC-SPAWN-011).
// @spec PROC-SPAWN-002, PROC-SPAWN-003, PROC-SPAWN-004, PROC-SPAWN-005, PROC-SPAWN-006, PROC-SPAWN-007, PROC-SPAWN-008, PROC-SPAWN-011
pub fn spawn(cmd: &Command, opts: SpawnOptions, sandbox: &mut dyn ChildSandbox) -> Result<Spawned, SpawnError> {
    let _ = (cmd, opts, sandbox);
    todo!()
}

/// Whether the calling thread is the process's main thread.
pub fn on_main_thread() -> bool {
    todo!()
}
