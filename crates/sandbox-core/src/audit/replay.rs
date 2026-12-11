//! Replay rendering (AUD-REPLAY).

use std::path::Path;
use std::time::{Duration, SystemTime};

use serde_json::Value;

use super::jcs::canonicalize;
use super::time;
use super::verify::{VerifyError, VerifyStatus, read_log, split_lines, verify_bytes};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Filter {
    pub types: Vec<String>,
    pub denied_only: bool,
    pub since: Option<SystemTime>,
}

/// The status wording shared by replay and export headers.
pub(crate) fn status_label(s: &VerifyStatus) -> String {
    match s {
        VerifyStatus::IntactSealed => "intact and sealed".into(),
        VerifyStatus::Unsealed => "unsealed".into(),
        VerifyStatus::InProgress => "in progress".into(),
        VerifyStatus::Broken { seq } => format!("broken at seq {seq}"),
    }
}

fn icon(s: &VerifyStatus) -> &'static str {
    match s {
        VerifyStatus::IntactSealed => "✓",
        VerifyStatus::Unsealed => "⚠",
        VerifyStatus::InProgress => "⧗",
        VerifyStatus::Broken { .. } => "✗",
    }
}

/// Whether a record's data records a denial.
pub(crate) fn is_denied(data: &Value) -> bool {
    ["decision", "outcome"].iter().any(|k| {
        data.get(*k).and_then(Value::as_str).is_some_and(|d| {
            d.starts_with("deny") || d.starts_with("denied") || d.starts_with("auto_denied")
        })
    })
}

fn render_with(log: &[u8], filter: &Filter, locked: bool) -> String {
    let verified = match verify_bytes(log) {
        Ok(s) => s,
        Err(e) => return format!("✗ unreadable log: {}\n", escape_terminal(&e.message)),
    };
    let status = match &verified {
        VerifyStatus::Broken { .. } => verified.clone(),
        _ if locked => VerifyStatus::InProgress,
        other => other.clone(),
    };
    let break_at = match verified {
        VerifyStatus::Broken { seq } => Some(seq),
        _ => None,
    };
    let mut out = format!("{} {}\n", icon(&status), status_label(&status));
    let (lines, _) = split_lines(log);
    for (i, line) in lines.iter().enumerate() {
        let unverified = break_at.is_some_and(|b| i as u64 >= b);
        let mark = if unverified { "  [unverified]" } else { "" };
        let Ok(v) = serde_json::from_slice::<Value>(line) else {
            if filter == &Filter::default() {
                out.push_str(&escape_terminal(&String::from_utf8_lossy(line)));
                out.push_str(mark);
                out.push('\n');
            }
            continue;
        };
        let ty = v.get("type").and_then(Value::as_str).unwrap_or("?");
        let data = v.get("data").cloned().unwrap_or(Value::Null);
        if !filter.types.is_empty() && !filter.types.iter().any(|t| t == ty) {
            continue;
        }
        if filter.denied_only && !is_denied(&data) {
            continue;
        }
        let ts = v.get("ts").and_then(Value::as_str).unwrap_or("");
        if let Some(since) = filter.since
            && time::parse(ts).is_none_or(|t| t < since)
        {
            continue;
        }
        let seq = v.get("seq").and_then(Value::as_str).unwrap_or("?");
        let text = format!("{seq:>5}  {ts}  {ty}  {}", canonicalize(&data));
        out.push_str(&escape_terminal(&text));
        out.push_str(mark);
        out.push('\n');
    }
    out
}

/// Render a log for the terminal: a status header, then the filtered records.
// @spec AUD-REPLAY-001, AUD-REPLAY-002, AUD-REPLAY-003
pub fn render(log: &[u8], filter: &Filter) -> String {
    render_with(log, filter, false)
}

/// Render a log file, reporting "in progress" while a live session holds its lock
/// (AUD-REPLAY-001).
// @spec AUD-REPLAY-001
pub fn render_file(path: &Path, filter: &Filter) -> Result<String, VerifyError> {
    let (bytes, locked) = read_log(path)?;
    Ok(render_with(&bytes, filter, locked))
}

/// Parse `--since`: an RFC 3339 timestamp or `<n>s|m|h|d` back from `now` (AUD-REPLAY-003).
// @spec AUD-REPLAY-003
pub fn parse_since(text: &str, now: SystemTime) -> Result<SystemTime, String> {
    let bad = || {
        format!(
            "invalid --since {text:?}: expected an RFC 3339 time or a duration like 90s, 30m, 2h, 7d"
        )
    };
    if let Some(unit) = text.chars().last().filter(|c| "smhd".contains(*c)) {
        let num = &text[..text.len() - 1];
        if !num.is_empty() && num.bytes().all(|b| b.is_ascii_digit()) {
            let n: u64 = num.parse().map_err(|_| bad())?;
            let mult = match unit {
                's' => 1,
                'm' => 60,
                'h' => 3600,
                _ => 86_400,
            };
            let secs = n.checked_mul(mult).ok_or_else(bad)?;
            return now.checked_sub(Duration::from_secs(secs)).ok_or_else(bad);
        }
    }
    time::parse(text).ok_or_else(bad)
}

/// Whether a character must be shown as an escape (AUD-REPLAY-004).
pub(crate) fn is_hostile(c: char) -> bool {
    let u = c as u32;
    u < 0x20
        || (0x7f..=0x9f).contains(&u)
        || matches!(u, 0x061c | 0x180e | 0x200b..=0x200f | 0x2028..=0x202e | 0x2060..=0x2064 | 0x2066..=0x2069 | 0xfeff)
}

/// Show C0/C1 controls, bidi overrides and zero-width characters as visible escapes
/// (AUD-REPLAY-004).
// @spec AUD-REPLAY-004
pub fn escape_terminal(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        if is_hostile(c) {
            out.push_str(&format!("\\u{{{:x}}}", c as u32));
        } else {
            out.push(c);
        }
    }
    out
}
