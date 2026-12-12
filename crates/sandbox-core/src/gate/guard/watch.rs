//! Change notification for the guarded set (GATE-GRD-006): inotify on Linux, kqueue
//! `EVFILT_VNODE` on macOS. A watch set is armed, the guard rescans, then waits for any event.

use std::ffi::OsString;
use std::io;
use std::os::fd::RawFd;
use std::time::Duration;

/// Directories (pinned handles) and files inside them to watch.
pub struct Targets {
    pub dirs: Vec<RawFd>,
    /// (directory handle, entry name): watched individually where the platform needs it
    /// (macOS; inotify directory watches already cover their entries).
    #[cfg_attr(target_os = "linux", allow(dead_code))]
    pub files: Vec<(RawFd, OsString)>,
}

/// Wait until `fd` or `wake` is readable, or `timeout`. Returns (fd ready, woken); a poll
/// error counts as `fd` ready.
pub fn poll_pair(fd: RawFd, wake: RawFd, timeout: Duration) -> (bool, bool) {
    let mut p = [
        libc::pollfd {
            fd,
            events: libc::POLLIN,
            revents: 0,
        },
        libc::pollfd {
            fd: wake,
            events: libc::POLLIN,
            revents: 0,
        },
    ];
    let n = unsafe {
        libc::poll(
            p.as_mut_ptr(),
            if wake >= 0 { 2 } else { 1 },
            timeout.as_millis() as libc::c_int,
        )
    };
    if n < 0 {
        return (
            io::Error::last_os_error().kind() != io::ErrorKind::Interrupted,
            false,
        );
    }
    (p[0].revents != 0, wake >= 0 && p[1].revents != 0)
}

#[cfg(target_os = "linux")]
pub struct Watch {
    fd: std::os::fd::OwnedFd,
    wds: Vec<libc::c_int>,
}

#[cfg(target_os = "linux")]
impl Watch {
    pub fn arm(t: &Targets) -> io::Result<Watch> {
        use std::os::fd::FromRawFd;
        let fd = unsafe { libc::inotify_init1(libc::IN_NONBLOCK | libc::IN_CLOEXEC) };
        if fd < 0 {
            return Err(io::Error::last_os_error());
        }
        let mut w = Watch {
            fd: unsafe { std::os::fd::OwnedFd::from_raw_fd(fd) },
            wds: vec![],
        };
        w.rearm(t)?;
        Ok(w)
    }
    /// Point the same inotify instance at `t`. Closing an instance that ever held a watch waits
    /// for an SRCU grace period (about 16 ms), so the instance is kept for the guard's life:
    /// directories still wanted keep their watch (re-adding returns the same descriptor, without
    /// an event) and only the ones no longer wanted are removed.
    pub fn rearm(&mut self, t: &Targets) -> io::Result<()> {
        use std::os::fd::AsRawFd;
        let fd = self.fd.as_raw_fd();
        let mask = libc::IN_CREATE
            | libc::IN_MODIFY
            | libc::IN_ATTRIB
            | libc::IN_MOVED_TO
            | libc::IN_MOVED_FROM
            | libc::IN_DELETE
            | libc::IN_CLOSE_WRITE
            | libc::IN_DELETE_SELF
            | libc::IN_MOVE_SELF;
        let mut wds = Vec::with_capacity(t.dirs.len());
        for d in &t.dirs {
            // The magic link resolves to the pinned directory itself, wherever it now lives.
            let p = std::ffi::CString::new(format!("/proc/self/fd/{d}")).expect("no NUL");
            let wd = unsafe { libc::inotify_add_watch(fd, p.as_ptr(), mask) };
            if wd < 0 {
                return Err(io::Error::last_os_error());
            }
            wds.push(wd);
        }
        for old in &self.wds {
            if !wds.contains(old) {
                unsafe { libc::inotify_rm_watch(fd, *old) };
            }
        }
        self.wds = wds;
        Ok(())
    }
    /// Wait up to `timeout` or until `wake` is readable; true when something changed (or the
    /// queue overflowed). `IN_IGNORED` notices for removed watches don't count as changes.
    pub fn wait(&self, timeout: Duration, wake: RawFd) -> bool {
        use std::os::fd::AsRawFd;
        let (ready, _) = poll_pair(self.fd.as_raw_fd(), wake, timeout);
        if !ready {
            return false;
        }
        let mut changed = false;
        let mut buf = [0u8; 4096];
        loop {
            let n = unsafe { libc::read(self.fd.as_raw_fd(), buf.as_mut_ptr().cast(), buf.len()) };
            if n <= 0 {
                break;
            }
            let n = n as usize;
            let mut at = 0;
            // struct inotify_event { int wd; uint32_t mask, cookie, len; char name[len]; }
            while at + 16 <= n {
                let mask = u32::from_ne_bytes(buf[at + 4..at + 8].try_into().expect("4 bytes"));
                let len = u32::from_ne_bytes(buf[at + 12..at + 16].try_into().expect("4 bytes"));
                if mask & libc::IN_IGNORED == 0 {
                    changed = true;
                }
                at += 16 + len as usize;
            }
        }
        changed
    }
}

#[cfg(target_os = "macos")]
pub struct Watch {
    kq: std::os::fd::OwnedFd,
    _files: Vec<std::os::fd::OwnedFd>,
}

#[cfg(target_os = "macos")]
impl Watch {
    /// kqueues close cheaply, so re-arming builds a fresh one.
    pub fn rearm(&mut self, t: &Targets) -> io::Result<()> {
        *self = Watch::arm(t)?;
        Ok(())
    }
    pub fn arm(t: &Targets) -> io::Result<Watch> {
        use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
        use std::os::unix::ffi::OsStrExt;
        let kq = unsafe { libc::kqueue() };
        if kq < 0 {
            return Err(io::Error::last_os_error());
        }
        let kq = unsafe { OwnedFd::from_raw_fd(kq) };
        let mut fds: Vec<RawFd> = Vec::new();
        let mut owned = Vec::new();
        for d in &t.dirs {
            let fd = unsafe {
                libc::openat(
                    *d,
                    c".".as_ptr(),
                    libc::O_EVTONLY | libc::O_DIRECTORY | libc::O_CLOEXEC,
                )
            };
            if fd < 0 {
                return Err(io::Error::last_os_error());
            }
            owned.push(unsafe { OwnedFd::from_raw_fd(fd) });
            fds.push(fd);
        }
        for (d, name) in &t.files {
            let Ok(n) = std::ffi::CString::new(name.as_bytes()) else {
                continue;
            };
            let fd = unsafe {
                libc::openat(
                    *d,
                    n.as_ptr(),
                    libc::O_EVTONLY | libc::O_NOFOLLOW | libc::O_CLOEXEC,
                )
            };
            if fd >= 0 {
                owned.push(unsafe { OwnedFd::from_raw_fd(fd) });
                fds.push(fd);
            }
        }
        let changes: Vec<libc::kevent> = fds
            .iter()
            .map(|fd| libc::kevent {
                ident: *fd as usize,
                filter: libc::EVFILT_VNODE,
                flags: libc::EV_ADD | libc::EV_CLEAR,
                fflags: libc::NOTE_WRITE
                    | libc::NOTE_DELETE
                    | libc::NOTE_RENAME
                    | libc::NOTE_ATTRIB
                    | libc::NOTE_EXTEND
                    | libc::NOTE_LINK
                    | libc::NOTE_REVOKE,
                data: 0,
                udata: std::ptr::null_mut(),
            })
            .collect();
        let rc = unsafe {
            libc::kevent(
                kq.as_raw_fd(),
                changes.as_ptr(),
                changes.len() as i32,
                std::ptr::null_mut(),
                0,
                std::ptr::null(),
            )
        };
        if rc < 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(Watch { kq, _files: owned })
    }
    pub fn wait(&self, timeout: Duration, wake: RawFd) -> bool {
        use std::os::fd::AsRawFd;
        // A kqueue descriptor polls readable when events are pending.
        let (ready, _) = poll_pair(self.kq.as_raw_fd(), wake, timeout);
        if !ready {
            return false;
        }
        let ts = libc::timespec {
            tv_sec: 0,
            tv_nsec: 0,
        };
        let mut ev: [libc::kevent; 16] = unsafe { std::mem::zeroed() };
        let n = unsafe {
            libc::kevent(
                self.kq.as_raw_fd(),
                std::ptr::null(),
                0,
                ev.as_mut_ptr(),
                16,
                &ts,
            )
        };
        // An error counts as a change: the caller rescans (GATE-GRD-007).
        n != 0
    }
}
