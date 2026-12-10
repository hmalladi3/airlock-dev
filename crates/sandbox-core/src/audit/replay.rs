//! Replay rendering (AUD-REPLAY).

use std::time::SystemTime;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Filter {
    pub types: Vec<String>,
    pub denied_only: bool,
    pub since: Option<SystemTime>,
}

/// Render a log for the terminal: a status header, then the filtered records.
pub fn render(log: &[u8], filter: &Filter) -> String {
    let _ = (log, filter);
    todo!("AUD-REPLAY-001")
}

/// Show C0/C1 controls, bidi overrides and zero-width characters as visible escapes
/// (AUD-REPLAY-004).
pub fn escape_terminal(s: &str) -> String {
    let _ = s;
    todo!("AUD-REPLAY-004")
}
