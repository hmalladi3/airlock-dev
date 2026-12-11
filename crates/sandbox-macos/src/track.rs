//! macOS process tracking (PROC-TRACK-003…006) and shutdown verification and sweep
//! (PROC-STOP-006, PROC-STOP-007).

use std::path::PathBuf;
use std::time::SystemTime;

use sandbox_core::proc::Pid;
use sandbox_core::proc::lifecycle::{CleanupReport, Tracker};

/// A listening TCP port held by a tracked process.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listener {
    pub port: u16,
    pub pid: Pid,
    /// Process start time, µs since the epoch.
    pub start_us: u64,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Stats {
    pub forks_seen: u64,
    pub enumerations: u64,
}

pub struct MacTracker {
    _agent: Pid,
}

impl MacTracker {
    /// Track `agent` and its descendants. `marker` is the slot marker path; `session_start`
    /// bounds the escape search.
    // @spec PROC-TRACK-003
    pub fn new(agent: Pid, marker: PathBuf, session_start: SystemTime) -> std::io::Result<MacTracker> {
        let _ = (agent, marker, session_start);
        todo!()
    }
    /// Process pending kqueue events (forks, execs, exits), waiting at most `timeout`, and take
    /// a ledger sample when due.
    // @spec PROC-TRACK-003, PROC-TRACK-004, PROC-TRACK-005, PROC-TRACK-006
    pub fn poll(&mut self, timeout: std::time::Duration) -> std::io::Result<()> {
        let _ = timeout;
        todo!()
    }
    /// Start tracking `pid`; returns `false` if it has already exited (ESRCH).
    // @spec PROC-TRACK-004
    pub fn track(&mut self, pid: Pid) -> bool {
        let _ = pid;
        todo!()
    }
    /// Tracked, live pids.
    pub fn tracked(&self) -> Vec<Pid> {
        todo!()
    }
    /// The listener ledger (PROC-TRACK-006).
    pub fn ledger(&self) -> Vec<Listener> {
        todo!()
    }
    pub fn stats(&self) -> Stats {
        todo!()
    }
    /// The kqueue descriptor, for the CLI's run loop.
    pub fn fd(&self) -> std::os::fd::RawFd {
        todo!()
    }
}

/// A process's start time, µs since the epoch (`PROC_PIDTBSDINFO`).
pub fn start_time_us(pid: Pid) -> Option<u64> {
    let _ = pid;
    todo!()
}

/// Whether `pid`'s sandbox allows reading `marker` (`sandbox_check`).
pub fn slot_marked(pid: Pid, marker: &std::path::Path) -> bool {
    let _ = (pid, marker);
    todo!()
}

/// Whether `pid` may be signalled now: its start time matches `recorded_start_us`, or it is
/// slot-marked (PROC-STOP-006).
// @spec PROC-STOP-006
pub fn verify_for_signal(pid: Pid, recorded_start_us: Option<u64>, marker: &std::path::Path) -> bool {
    let _ = (pid, recorded_start_us, marker);
    todo!()
}

impl Tracker for MacTracker {
    fn descendants(&mut self) -> Vec<Pid> {
        todo!()
    }
    // @spec PROC-STOP-006, PROC-STOP-008
    fn signal_verified(&mut self, pid: Pid, sig: i32) -> bool {
        let _ = (pid, sig);
        todo!()
    }
    fn signal_group(&mut self, sig: i32) -> bool {
        let _ = sig;
        todo!()
    }
    fn reap(&mut self) {
        todo!()
    }
    fn agent_reaped(&self) -> bool {
        todo!()
    }
    fn name(&self, pid: Pid) -> String {
        let _ = pid;
        todo!()
    }
    // @spec PROC-STOP-007
    fn sweep(&mut self, report: &mut CleanupReport) {
        let _ = report;
        todo!()
    }
}

/// The agent's exit status once reaped.
impl MacTracker {
    pub fn agent_status(&self) -> Option<i32> {
        todo!()
    }
    pub fn agent(&self) -> Pid {
        self._agent
    }
}

#[allow(dead_code)]
fn _unused(_: SystemTime) {}
