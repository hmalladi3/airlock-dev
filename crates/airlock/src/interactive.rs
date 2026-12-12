//! The definition of an interactive session (CLI-INT-001, D8).

/// The terminal facts at start.
pub trait Terminal {
    fn stdin_tty(&self) -> bool;
    fn stdout_tty(&self) -> bool;
    /// `tcgetpgrp(0) == getpgrp()`.
    fn foreground(&self) -> bool;
}

/// The real terminal.
pub struct Real;

impl Terminal for Real {
    fn stdin_tty(&self) -> bool {
        todo!()
    }
    fn stdout_tty(&self) -> bool {
        todo!()
    }
    fn foreground(&self) -> bool {
        todo!()
    }
}

// @spec CLI-INT-001
pub fn interactive(t: &dyn Terminal, non_interactive_flag: bool) -> bool {
    let _ = (t, non_interactive_flag);
    todo!()
}
