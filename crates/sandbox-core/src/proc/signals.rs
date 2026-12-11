//! Supervisor signal state (PROC-SPAWN-001, PROC-SIG) and the signal decision table.

use std::io;
use std::time::Duration;

/// Signals the supervisor blocks before creating any thread and receives synchronously.
pub const SUPERVISOR_SIGNALS: [libc::c_int; 8] =
    [libc::SIGCHLD, libc::SIGTERM, libc::SIGINT, libc::SIGHUP, libc::SIGQUIT, libc::SIGTSTP, libc::SIGCONT, libc::SIGWINCH];

/// Block [`SUPERVISOR_SIGNALS`] in the calling thread's mask and ignore `SIGPIPE`. Must run
/// before any thread exists, so every thread inherits the mask.
// @spec PROC-SPAWN-001, PROC-SIG-003
pub fn block_supervisor_signals() -> io::Result<()> {
    todo!()
}

/// Receives the blocked supervisor signals synchronously (`signalfd` on Linux, `kqueue`
/// `EVFILT_SIGNAL` on macOS).
pub struct SignalWaiter {
    _fd: std::os::fd::OwnedFd,
}

impl SignalWaiter {
    pub fn new() -> io::Result<SignalWaiter> {
        todo!()
    }
    /// The descriptor to poll for readability.
    pub fn fd(&self) -> std::os::fd::RawFd {
        todo!()
    }
    /// The next pending supervisor signal, waiting at most `timeout`.
    pub fn next(&mut self, timeout: Duration) -> io::Result<Option<libc::c_int>> {
        let _ = timeout;
        todo!()
    }
}

/// What the supervisor does with a signal it receives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SignalAction {
    /// Forward to the agent's process group.
    Forward,
    /// Forward to the agent's process group and begin shutdown.
    ForwardAndShutdown,
    /// Restore the terminal, forward `SIGTSTP` to the group, stop airlock (interactive).
    Suspend,
    /// Re-enter raw mode, reapply the window size, forward `SIGCONT` (interactive).
    Resume,
    /// Forward and stop airlock alongside (non-interactive `SIGTSTP`).
    ForwardAndStop,
    /// Propagate the window size to the pty.
    Resize,
    /// Reap children.
    Reap,
    /// Nothing.
    Ignore,
}

/// The decision table for signals delivered to airlock.
// @spec PROC-SIG-001, PROC-SIG-002, PROC-PTY-007
pub fn signal_action(sig: libc::c_int, interactive: bool) -> SignalAction {
    let _ = (sig, interactive);
    todo!()
}
