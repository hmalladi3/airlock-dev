//! Linux process tracking (PROC-TRACK-001/002) and pidfd-verified signalling (PROC-STOP-005).
//!
//! The supervisor is a child subreaper (PROC-SPAWN-002), so a session process whose parent
//! exits is re-parented to the supervisor, not to init. A **session member** is therefore any
//! process whose parent chain reaches the agent or the supervisor (other than the supervisor
//! itself): the supervisor has no children besides the agent and what it adopted.

use std::os::fd::{FromRawFd, OwnedFd};

use sandbox_core::proc::Pid;
use sandbox_core::proc::lifecycle::Tracker;

/// `/proc/<pid>/stat` fields after the command name: (state, ppid, pgrp, session).
pub(crate) fn stat(pid: Pid) -> Option<(char, Pid, Pid, Pid)> {
    let s = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    let rest = &s[s.rfind(')')? + 2..];
    let mut f = rest.split_whitespace();
    let state = f.next()?.chars().next()?;
    let ppid = f.next()?.parse().ok()?;
    let pgrp = f.next()?.parse().ok()?;
    let session = f.next()?.parse().ok()?;
    Some((state, ppid, pgrp, session))
}

fn proc_pids() -> Vec<Pid> {
    let Ok(rd) = std::fs::read_dir("/proc") else {
        return vec![];
    };
    rd.filter_map(|e| e.ok()?.file_name().to_str()?.parse::<Pid>().ok())
        .collect()
}

/// Children of `pid` from `/proc/<pid>/task/<tid>/children`; `None` if unavailable.
pub fn children_via_proc_children(pid: Pid) -> Option<Vec<Pid>> {
    let tasks = std::fs::read_dir(format!("/proc/{pid}/task")).ok()?;
    let mut out = vec![];
    let mut any = false;
    for t in tasks.flatten() {
        let Ok(s) = std::fs::read_to_string(t.path().join("children")) else {
            continue;
        };
        any = true;
        out.extend(s.split_whitespace().filter_map(|x| x.parse::<Pid>().ok()));
    }
    if !any {
        return None;
    }
    out.sort_unstable();
    out.dedup();
    Some(out)
}

/// Children of `pid` by scanning the parent field of every `/proc/*/stat`.
pub fn children_via_stat_scan(pid: Pid) -> Vec<Pid> {
    let mut out: Vec<Pid> = proc_pids()
        .into_iter()
        .filter(|p| stat(*p).is_some_and(|s| s.1 == pid))
        .collect();
    out.sort_unstable();
    out
}

fn children(pid: Pid) -> Vec<Pid> {
    children_via_proc_children(pid).unwrap_or_else(|| children_via_stat_scan(pid))
}

/// All descendants of `root` (not including `root`).
// @spec PROC-TRACK-001
pub fn descendants_of(root: Pid) -> Vec<Pid> {
    let mut out = vec![];
    let mut queue = vec![root];
    while let Some(p) = queue.pop() {
        for c in children(p) {
            if !out.contains(&c) {
                out.push(c);
                queue.push(c);
            }
        }
    }
    out
}

/// Whether `pid` is `root` or descends from it, by its parent chain.
pub fn is_descendant(pid: Pid, root: Pid) -> bool {
    let mut p = pid;
    for _ in 0..4096 {
        if p == root {
            return true;
        }
        if p <= 1 {
            return false;
        }
        match stat(p) {
            Some((_, ppid, _, _)) => p = ppid,
            None => return false,
        }
    }
    false
}

/// Whether `pid` belongs to the session rooted at `agent` (see the module docs).
pub fn is_session_member(pid: Pid, agent: Pid) -> bool {
    let me = unsafe { libc::getpid() };
    pid != me && pid > 0 && (is_descendant(pid, agent) || is_descendant(pid, me))
}

pub(crate) fn pidfd_open(pid: Pid) -> Option<OwnedFd> {
    let fd = unsafe { libc::syscall(libc::SYS_pidfd_open, pid, 0u32) };
    (fd >= 0).then(|| unsafe { OwnedFd::from_raw_fd(fd as i32) })
}

pub(crate) fn pidfd_send_signal(fd: &OwnedFd, sig: i32) -> std::io::Result<()> {
    use std::os::fd::AsRawFd;
    let r = unsafe {
        libc::syscall(
            libc::SYS_pidfd_send_signal,
            fd.as_raw_fd(),
            sig,
            std::ptr::null::<libc::siginfo_t>(),
            0u32,
        )
    };
    if r < 0 {
        Err(std::io::Error::last_os_error())
    } else {
        Ok(())
    }
}

pub struct LinuxTracker {
    agent: Pid,
    status: Option<i32>,
}

impl LinuxTracker {
    pub fn new(agent: Pid) -> LinuxTracker {
        LinuxTracker {
            agent,
            status: None,
        }
    }
    /// The agent's raw wait status once reaped (PROC-TRACK-002).
    pub fn agent_status(&self) -> Option<i32> {
        self.status
    }
}

impl Tracker for LinuxTracker {
    fn descendants(&mut self) -> Vec<Pid> {
        self.reap();
        let me = unsafe { libc::getpid() };
        // Everything below the supervisor: the agent's tree and adopted orphans. Zombies are
        // already dead and are reaped, not signalled.
        descendants_of(me)
            .into_iter()
            .filter(|p| stat(*p).is_some_and(|s| s.0 != 'Z'))
            .collect()
    }
    // @spec PROC-STOP-005, PROC-STOP-008
    fn signal_verified(&mut self, pid: Pid, sig: i32) -> bool {
        // Pin the process first, then verify, then signal through the pin: a recycled pid can't
        // receive the signal.
        let Some(fd) = pidfd_open(pid) else {
            return false;
        };
        is_session_member(pid, self.agent) && pidfd_send_signal(&fd, sig).is_ok()
    }
    fn signal_group(&mut self, sig: i32) -> bool {
        // The agent leads its own session and group: every member is a session process.
        unsafe { libc::kill(-self.agent, sig) == 0 }
    }
    // @spec PROC-TRACK-002
    fn reap(&mut self) {
        loop {
            let mut st = 0;
            let p = unsafe { libc::waitpid(-1, &mut st, libc::WNOHANG) };
            if p <= 0 {
                break;
            }
            if p == self.agent {
                self.status = Some(st);
            }
        }
    }
    fn agent_reaped(&self) -> bool {
        self.status.is_some()
    }
    fn name(&self, pid: Pid) -> String {
        std::fs::read_to_string(format!("/proc/{pid}/comm"))
            .map(|s| s.trim_end().to_string())
            .unwrap_or_default()
    }
}
