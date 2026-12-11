//! Linux process tracking (PROC-TRACK-001/002) and pidfd-verified signalling (PROC-STOP-005).

use sandbox_core::proc::Pid;
use sandbox_core::proc::lifecycle::Tracker;

/// Children of `pid` from `/proc/<pid>/task/<tid>/children`; `None` if unavailable.
pub fn children_via_proc_children(pid: Pid) -> Option<Vec<Pid>> {
    let _ = pid;
    todo!()
}

/// Children of `pid` by scanning the parent field of every `/proc/*/stat`.
pub fn children_via_stat_scan(pid: Pid) -> Vec<Pid> {
    let _ = pid;
    todo!()
}

/// All descendants of `root` (not including `root`).
// @spec PROC-TRACK-001
pub fn descendants_of(root: Pid) -> Vec<Pid> {
    let _ = root;
    todo!()
}

/// Whether `pid` is `root` or descends from it, by its parent chain.
pub fn is_descendant(pid: Pid, root: Pid) -> bool {
    let _ = (pid, root);
    todo!()
}

pub struct LinuxTracker {
    _agent: Pid,
}

impl LinuxTracker {
    pub fn new(agent: Pid) -> LinuxTracker {
        LinuxTracker { _agent: agent }
    }
    /// The agent's raw wait status once reaped (PROC-TRACK-002).
    pub fn agent_status(&self) -> Option<i32> {
        todo!()
    }
}

impl Tracker for LinuxTracker {
    fn descendants(&mut self) -> Vec<Pid> {
        todo!()
    }
    // @spec PROC-STOP-005, PROC-STOP-008
    fn signal_verified(&mut self, pid: Pid, sig: i32) -> bool {
        let _ = (pid, sig);
        todo!()
    }
    fn signal_group(&mut self, sig: i32) -> bool {
        let _ = sig;
        todo!()
    }
    // @spec PROC-TRACK-002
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
}
