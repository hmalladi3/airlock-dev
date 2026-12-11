//! Supervisor self-protection (LNX-SELF).

/// `PR_SET_DUMPABLE 0`: the supervisor's `/proc/<pid>/{environ,mem,fd}` become inaccessible to
/// same-uid processes. Call at startup, before reading any credential.
// @spec LNX-SELF-001
pub fn make_nondumpable() -> std::io::Result<()> {
    if unsafe { libc::prctl(libc::PR_SET_DUMPABLE, 0, 0, 0, 0) } != 0 {
        return Err(std::io::Error::last_os_error());
    }
    Ok(())
}
