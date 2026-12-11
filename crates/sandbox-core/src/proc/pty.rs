//! The pty relay (PROC-PTY): a supervisor-owned pty, raw-mode relay, window-size propagation,
//! terminal restoration on every exit path, and the pause/overlay/resume hook GATE uses.

use std::io;
use std::os::fd::{OwnedFd, RawFd};
use std::path::PathBuf;
use std::time::Duration;

use super::vt::DecModes;

/// Maximum agent output buffered while paused.
pub const PAUSE_BUFFER: usize = 1 << 20;
/// How long pause waits for a VT ground-state boundary before writing `CAN`.
pub const PAUSE_BOUNDARY_WAIT: Duration = Duration::from_millis(100);
/// How long output is drained after the agent is reaped.
pub const DRAIN_AFTER_REAP: Duration = Duration::from_millis(200);

pub struct Pty {
    pub master: OwnedFd,
    pub slave: OwnedFd,
    pub slave_path: PathBuf,
}

/// Open a pty. With `terminal`, copy its termios and window size to the slave.
pub fn open_pty(terminal: Option<RawFd>) -> io::Result<Pty> {
    let _ = terminal;
    todo!()
}

/// Whether the calling process is in `fd`'s terminal foreground process group.
pub fn in_foreground(fd: RawFd) -> bool {
    let _ = fd;
    todo!()
}

/// Whether to run the agent on a pty: interactive and in the foreground at start.
// @spec PROC-PTY-001, PROC-PTY-002
pub fn use_pty(interactive: bool, foreground: bool) -> bool {
    let _ = (interactive, foreground);
    todo!()
}

/// Saved terminal attributes, restored on drop, on panic, and (through
/// [`restore_terminal_now`]) from the shutdown-signal paths.
pub struct TerminalGuard {
    _fd: RawFd,
}

impl TerminalGuard {
    /// Save `fd`'s attributes, register them for restoration, and enter raw mode.
    // @spec PROC-PTY-006
    pub fn enter_raw(fd: RawFd) -> io::Result<TerminalGuard> {
        let _ = fd;
        todo!()
    }
    /// Restore the saved attributes (raw mode can be re-entered with [`Self::reenter_raw`]).
    pub fn restore(&self) {
        todo!()
    }
    pub fn reenter_raw(&self) -> io::Result<()> {
        todo!()
    }
}

impl Drop for TerminalGuard {
    fn drop(&mut self) {}
}

/// Restore the registered terminal attributes. Async-signal-safe.
pub fn restore_terminal_now() {
    todo!()
}

/// What one relay iteration observed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RelayEvent {
    /// Data was moved, or nothing happened before the timeout.
    Progress,
    /// The developer's input reached end-of-file.
    InputEof,
    /// Reading the master returned `EIO` or end-of-file.
    Hangup,
}

/// Result of [`Relay::pause_output`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Paused {
    /// `CAN` was written because no ground-state boundary came within 100 ms.
    pub cancelled: bool,
}

pub struct Relay {
    _master: OwnedFd,
}

impl Relay {
    /// Relay between the developer's terminal (`input`, `output`) and the pty `master`.
    pub fn new(input: RawFd, output: RawFd, master: OwnedFd) -> Relay {
        let _ = (input, output);
        Relay { _master: master }
    }
    /// The master descriptor.
    pub fn master(&self) -> RawFd {
        todo!()
    }
    /// Wait up to `timeout` and move whatever data is ready in both directions.
    pub fn pump(&mut self, timeout: Duration) -> io::Result<RelayEvent> {
        let _ = timeout;
        todo!()
    }
    /// Copy the window size of `from` (the developer's terminal) to the pty.
    pub fn propagate_winsize(&mut self, from: RawFd) -> io::Result<()> {
        let _ = from;
        todo!()
    }
    // @spec PROC-PTY-003
    pub fn pause_output(&mut self) -> io::Result<Paused> {
        todo!()
    }
    /// While paused: read developer input meant for the overlay.
    pub fn overlay_read(&mut self, buf: &mut [u8], timeout: Duration) -> io::Result<usize> {
        let _ = (buf, timeout);
        todo!()
    }
    /// While paused: write overlay output to the developer's terminal.
    pub fn overlay_write(&mut self, bytes: &[u8]) -> io::Result<()> {
        let _ = bytes;
        todo!()
    }
    pub fn resume(&mut self) -> io::Result<()> {
        todo!()
    }
    /// Bytes buffered while paused.
    pub fn buffered(&self) -> usize {
        todo!()
    }
    // @spec PROC-PTY-008
    pub fn modes(&self) -> DecModes {
        todo!()
    }
    /// After the agent is reaped: keep relaying until hang-up or [`DRAIN_AFTER_REAP`].
    // @spec PROC-PTY-005
    pub fn drain_after_reap(&mut self) -> io::Result<()> {
        todo!()
    }
    /// Stop forwarding agent output to the developer (shutdown); output is discarded.
    pub fn stop_forwarding(&mut self) {
        todo!()
    }
}
