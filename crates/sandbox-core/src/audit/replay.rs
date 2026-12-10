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

/// Render a log file, reporting "in progress" while a live session holds its lock
/// (AUD-REPLAY-001).
pub fn render_file(path: &std::path::Path, filter: &Filter) -> Result<String, crate::audit::verify::VerifyError> {
    let _ = (path, filter);
    todo!("AUD-REPLAY-001")
}

/// Parse `--since`: an RFC 3339 timestamp or `<n>s|m|h|d` back from `now` (AUD-REPLAY-003).
pub fn parse_since(text: &str, now: SystemTime) -> Result<SystemTime, String> {
    let _ = (text, now);
    todo!("AUD-REPLAY-003")
}
