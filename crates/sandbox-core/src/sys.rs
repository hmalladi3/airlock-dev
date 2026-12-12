//! Thin wrappers over the few POSIX calls the core needs.

use std::fs::File;
use std::io;
use std::os::fd::AsRawFd;

pub fn uid() -> u32 {
    // SAFETY: getuid has no preconditions.
    unsafe { libc::getuid() }
}

/// Try a non-blocking `flock`; `Ok(false)` when another holder has it.
fn flock(f: &File, op: libc::c_int) -> io::Result<bool> {
    // SAFETY: flock on a valid fd.
    let r = unsafe { libc::flock(f.as_raw_fd(), op | libc::LOCK_NB) };
    if r == 0 {
        return Ok(true);
    }
    let e = io::Error::last_os_error();
    if e.raw_os_error() == Some(libc::EWOULDBLOCK) {
        Ok(false)
    } else {
        Err(e)
    }
}

pub fn lock_exclusive_nb(f: &File) -> io::Result<bool> {
    flock(f, libc::LOCK_EX)
}

pub fn lock_shared_nb(f: &File) -> io::Result<bool> {
    flock(f, libc::LOCK_SH)
}

pub fn unlock(f: &File) {
    // SAFETY: flock on a valid fd.
    unsafe { libc::flock(f.as_raw_fd(), libc::LOCK_UN) };
}

/// Make a file durable: `F_FULLFSYNC` on macOS (AUD-WR-005), `fsync` elsewhere.
pub fn full_sync(f: &File) -> io::Result<()> {
    #[cfg(target_os = "macos")]
    {
        // SAFETY: fcntl on a valid fd.
        if unsafe { libc::fcntl(f.as_raw_fd(), libc::F_FULLFSYNC) } == 0 {
            return Ok(());
        }
    }
    f.sync_all()
}

/// fsync(2), without macOS's F_FULLFSYNC.
pub fn fsync(f: &File) -> io::Result<()> {
    // SAFETY: fsync on a valid fd.
    if unsafe { libc::fsync(f.as_raw_fd()) } == 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

pub const O_NOFOLLOW: i32 = libc::O_NOFOLLOW;
pub const O_CLOEXEC: i32 = libc::O_CLOEXEC;
