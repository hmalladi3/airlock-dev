//! Session shutdown (PROC-STOP): the platform-neutral sequence over a platform [`Tracker`].

use std::time::Duration;

use super::Pid;
use crate::audit::Event;

/// Shutdown phases, as recorded in `proc.cleanup`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Graceful,
    Forced,
    Sweep,
}

impl Phase {
    pub fn as_str(self) -> &'static str {
        match self {
            Phase::Graceful => "graceful",
            Phase::Forced => "forced",
            Phase::Sweep => "sweep",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Signalled {
    pub pid: Pid,
    pub name: String,
    pub signal: i32,
    pub phase: Phase,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Escaped {
    pub pid: Pid,
    pub name: String,
    pub reason: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CleanupReport {
    pub signalled: Vec<Signalled>,
    pub escaped: Vec<Escaped>,
    /// Descendants still present after the last forced round (Linux: should be empty).
    pub survivors: Vec<Pid>,
}

impl CleanupReport {
    /// The `proc.cleanup` audit record.
    // @spec PROC-STOP-009
    pub fn event(&self, ev_ns: u64) -> Event {
        let _ = ev_ns;
        todo!()
    }
}

/// A platform's view of the session's processes.
pub trait Tracker {
    /// Session descendants currently alive (re-enumerated), excluding processes already reaped.
    fn descendants(&mut self) -> Vec<Pid>;
    /// Send `sig` to `pid` only if it is verified, at this moment, as part of the session.
    /// Returns whether the signal was sent.
    fn signal_verified(&mut self, pid: Pid, sig: i32) -> bool;
    /// Send `sig` to the agent's process group, if the group still exists.
    fn signal_group(&mut self, sig: i32) -> bool;
    /// Reap exited children without blocking.
    fn reap(&mut self);
    /// Whether the agent has been reaped.
    fn agent_reaped(&self) -> bool;
    /// A short process name for reports.
    fn name(&self, pid: Pid) -> String;
    /// Platform sweep after the forced phase (macOS, PROC-STOP-007). Default: nothing.
    fn sweep(&mut self, report: &mut CleanupReport) {
        let _ = report;
    }
}

/// Components the shutdown sequence stops or closes.
pub trait ShutdownHooks {
    /// The proxy stops accepting, the connect supervisor denies new connects, the relay stops
    /// forwarding output (PROC-STOP-002).
    fn stop_new_work(&mut self);
    /// Linux: close the seccomp notification listener (PROC-STOP-010).
    fn close_listener(&mut self);
    /// Restore the developer's terminal (PROC-STOP-011).
    fn restore_terminal(&mut self);
}

#[derive(Debug, Clone, Copy)]
pub struct ShutdownConfig {
    pub grace: Duration,
    /// Forced-phase re-enumeration rounds (Linux: 50).
    pub max_rounds: u32,
    /// How often the graceful phase re-checks while waiting.
    pub poll: Duration,
}

/// Grace period from `[session] shutdown_grace`: default 2 s, clamped to 0–30 s.
// @spec PROC-STOP-003
pub fn grace_period(configured: Option<u32>) -> Duration {
    let _ = configured;
    todo!()
}

/// Why shutdown began.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trigger {
    AgentExited,
    Signal(i32),
    InputEof,
}

/// Whether an event begins shutdown.
// @spec PROC-STOP-001
pub fn shutdown_trigger(agent_exited: bool, signal: Option<i32>, interactive_input_eof: bool) -> Option<Trigger> {
    let _ = (agent_exited, signal, interactive_input_eof);
    todo!()
}

/// Run the shutdown sequence: stop new work, graceful phase, forced phase, platform sweep,
/// close the listener, restore the terminal.
// @spec PROC-STOP-002, PROC-STOP-003, PROC-STOP-004, PROC-STOP-008, PROC-STOP-010, PROC-STOP-011
pub fn shutdown(tracker: &mut dyn Tracker, hooks: &mut dyn ShutdownHooks, cfg: ShutdownConfig) -> CleanupReport {
    let _ = (tracker, hooks, cfg);
    todo!()
}

/// airlock received `SIGTSTP` while interactive: restore the terminal, forward `SIGTSTP` to the
/// agent's process group, and stop airlock. Returns after airlock is continued.
// @spec PROC-PTY-007
pub fn suspend(terminal: Option<&super::pty::TerminalGuard>, tracker: &mut dyn Tracker) {
    let _ = (terminal, tracker);
    todo!()
}

/// airlock received `SIGCONT`: re-enter raw mode, reapply the window size, forward `SIGCONT`.
// @spec PROC-PTY-007
pub fn resume(
    terminal: Option<&super::pty::TerminalGuard>,
    relay: Option<&mut super::pty::Relay>,
    dev_terminal: std::os::fd::RawFd,
    tracker: &mut dyn Tracker,
) {
    let _ = (terminal, relay, dev_terminal, tracker);
    todo!()
}
