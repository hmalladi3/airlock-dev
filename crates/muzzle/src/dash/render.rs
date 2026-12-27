//! The dash's screen as text lines (DASH-UI-005, -009); the terminal layer paints them.
//!
//! Every string a session supplied goes through `esc` (control, bidi and zero-width
//! characters escaped as `\u{…}`) before it is placed, whatever the session sent
//! (DASH-UI-009). Styling is added after escaping and truncation, so it can't be cut.

use std::time::Instant;

use sandbox_core::dash::proto::FeedKind;
use sandbox_core::dash::status::fmt_age;
use sandbox_core::gate::ui::sanitize;

use super::model::{Mode, Model, RowSection};

const DIM: &str = "\x1b[2m";
const BOLD: &str = "\x1b[1m";
const REV: &str = "\x1b[7m";
const RESET: &str = "\x1b[0m";

/// A session-supplied string, escaped (DASH-UI-009).
fn esc(s: &str) -> String {
    sanitize(s, 4096)
}

/// One screen line: plain text (already escaped) and an optional style.
struct L {
    text: String,
    style: Option<&'static str>,
}

fn l(text: impl Into<String>) -> L {
    L {
        text: text.into(),
        style: None,
    }
}

fn styled(text: impl Into<String>, style: &'static str) -> L {
    L {
        text: text.into(),
        style: Some(style),
    }
}

/// Word-wrap `s` to lines of at most `w` characters.
fn wrap(s: &str, w: usize) -> Vec<String> {
    let mut out = vec![];
    let mut cur = String::new();
    for word in s.split(' ') {
        let len = cur.chars().count();
        if len > 0 && len + 1 + word.chars().count() > w {
            out.push(std::mem::take(&mut cur));
        }
        if !cur.is_empty() {
            cur.push(' ');
        }
        cur.push_str(word);
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

fn fit(s: &str, w: usize) -> String {
    s.chars().take(w).collect()
}

fn help_lines() -> Vec<L> {
    vec![
        styled("keys", BOLD),
        l("  ↑/↓ or k/j   select a session"),
        l("  ←/→ or h/l   previous / next prompt of the selected session (Tab: next)"),
        l("  o            allow once"),
        l("  s            allow for the session"),
        l("  a            always allow (network prompts; Enter to confirm)"),
        l("  d            deny"),
        l("  r            rename the session"),
        l("  e            edit its description"),
        l("  x            acknowledge a burst, hide a guard item, dismiss an ended session"),
        l("  F            end the flood guard's auto-deny"),
        l("  n            new session (started detached, then attached)"),
        l("  Enter        attach to the selected detached session"),
        l("  X            stop the selected session (asks first)"),
        l("  ?            this help (Esc to go back)"),
        l("  q            quit"),
        l(""),
        l("A prompt can't be answered in its first 400 ms on screen."),
    ]
}

/// The screen, `height` lines of at most `width` characters each.
// @spec DASH-UI-005, DASH-UI-009
pub fn lines(m: &Model, width: u16, height: u16, now: Instant) -> Vec<String> {
    let w = width as usize;
    let h = height as usize;
    let rows = m.rows(now);
    let mut top: Vec<L> = vec![styled(
        format!(
            "muzzle dash · {} session{} · {} prompt{} open",
            rows.len(),
            if rows.len() == 1 { "" } else { "s" },
            m.open_prompts(),
            if m.open_prompts() == 1 { "" } else { "s" },
        ),
        BOLD,
    )];
    if let Some(n) = &m.notice {
        for part in wrap(n, w.max(1)) {
            top.push(styled(part, BOLD));
        }
    }
    let mut body: Vec<L> = vec![];
    let mut sel_line = 0;
    match m.mode() {
        Mode::Help => body.extend(help_lines()),
        // @spec DASH-DET-004
        Mode::NewSession(f) => {
            body.push(l(""));
            body.push(styled(
                "new session · ↑/↓ field · Tab complete a path · Enter start · Esc cancel",
                BOLD,
            ));
            for (i, (label, v)) in [
                ("directory", &f.dir),
                ("command", &f.command),
                ("name", &f.name),
                ("description", &f.desc),
            ]
            .into_iter()
            .enumerate()
            {
                let cur = i == f.field;
                let text = format!(
                    "{} {:<12} {}{}",
                    if cur { ">" } else { " " },
                    label,
                    esc(v),
                    if cur { "_" } else { "" }
                );
                body.push(if cur { styled(text, REV) } else { l(text) });
            }
            if let Some(e) = &f.error {
                body.push(l(""));
                body.push(styled(esc(e), BOLD));
            }
        }
        mode => {
            if rows.is_empty() {
                body.push(l(""));
                body.push(l(
                    "no sessions: press n to start one, or run muzzle run in another terminal",
                ));
            }
            let mut last: Option<RowSection> = None;
            for r in &rows {
                if last != Some(r.section) {
                    last = Some(r.section);
                    body.push(styled(
                        match r.section {
                            RowSection::Attention => "Needs attention",
                            RowSection::Working => "Working",
                            RowSection::Idle => "Idle",
                            RowSection::Ended => "Ended",
                        },
                        BOLD,
                    ));
                }
                let sel = m.selected().as_deref() == Some(r.id.as_str());
                let mut text = format!(
                    "{} {:<24} {:<12} {:<4} {:>7}  ",
                    if sel { ">" } else { " " },
                    esc(&r.name),
                    esc(&r.agent),
                    esc(&r.sigil),
                    fmt_age(r.age),
                );
                let mut detail = esc(&r.detail);
                // @spec DASH-UI-005, DASH-UI-011
                // The detail is cut at its end so the `[detached]` marker always fits. An ended
                // session can't be attached, so it has no marker.
                if r.detached && r.ended.is_none() {
                    const MARK: &str = "  [detached]";
                    let room = w
                        .saturating_sub(text.chars().count())
                        .saturating_sub(MARK.chars().count());
                    detail = fit(&detail, room);
                    text.push_str(&detail);
                    text.push_str(MARK);
                } else {
                    text.push_str(&detail);
                    if let Some((_, t)) = &r.ended {
                        text.push_str(&format!("  {}", esc(t)));
                    }
                }
                if sel {
                    sel_line = body.len();
                }
                body.push(match (r.section, sel) {
                    (RowSection::Ended, _) => styled(text, DIM),
                    (_, true) => styled(text, REV),
                    _ => l(text),
                });
            }
            let list_len = body.len();
            if let Some(s) = m.selected_session() {
                body.push(l(""));
                body.push(styled(
                    format!(
                        "{} · {} · {}",
                        esc(&s.facts.name),
                        esc(&s.facts.agent),
                        esc(&s.facts.project)
                    ),
                    BOLD,
                ));
                if !s.facts.desc.is_empty() {
                    body.push(l(format!("  {}", esc(&s.facts.desc))));
                }
                // What needs attention and what clears it, above the prompts (DASH-UI-012).
                // @spec DASH-UI-012
                for a in s.visible_attention() {
                    if a.id.starts_with("prompt:") {
                        continue;
                    }
                    body.push(l(format!(
                        "  ! {}{}",
                        esc(&a.text),
                        super::model::clear_hint(&a.id)
                    )));
                }
                let selp = m.selected_prompt();
                for p in &s.prompts {
                    let i = &p.info;
                    let mark = if Some(i.id) == selp { ">" } else { " " };
                    let left = p.remaining(now).as_secs();
                    let head = if i.kind == "network" {
                        format!(
                            "{mark} prompt {}: reach {}:{} ({}s left)",
                            i.id,
                            esc(&i.host),
                            i.port,
                            left
                        )
                    } else {
                        format!(
                            "{mark} prompt {}: {} {} {}{} ({}s left)",
                            i.id,
                            esc(i.class.as_deref().unwrap_or("")),
                            esc(i.method.as_deref().unwrap_or("")),
                            esc(&i.host),
                            esc(i.path.as_deref().unwrap_or("")),
                            left
                        )
                    };
                    body.push(if Some(i.id) == selp {
                        styled(head, REV)
                    } else {
                        l(head)
                    });
                    if !i.rules.is_empty() {
                        body.push(l(format!(
                            "    rules: {}",
                            i.rules
                                .iter()
                                .map(|r| esc(r))
                                .collect::<Vec<_>>()
                                .join(", ")
                        )));
                    }
                    for r in &i.reasons {
                        body.push(l(format!("    {}", esc(r))));
                    }
                    for d in &i.details {
                        body.push(l(format!("    {}", esc(d))));
                    }
                }
                match &mode {
                    Mode::ConfirmAllow => {
                        if let Some(p) = s.prompts.iter().find(|p| Some(p.info.id) == selp) {
                            body.push(styled(
                                format!(
                                    "press Enter to always allow {}, any other key to go back",
                                    esc(&p.info.host)
                                ),
                                BOLD,
                            ));
                        }
                    }
                    Mode::Rename(t) => body.push(styled(
                        format!("new name: {}_   (Enter to save, Esc to cancel)", esc(t)),
                        BOLD,
                    )),
                    Mode::Describe(t) => body.push(styled(
                        format!("description: {}_   (Enter to save, Esc to cancel)", esc(t)),
                        BOLD,
                    )),
                    _ => {}
                }
                if !s.feed.is_empty() {
                    body.push(styled("recent", BOLD));
                }
                for e in s.feed.iter().rev() {
                    body.push(l(match &e.kind {
                        FeedKind::Denial {
                            host,
                            rule,
                            reason,
                            plain,
                        } => format!(
                            "  denied {}{}: {} ({})",
                            esc(host),
                            rule.as_deref()
                                .map(|r| format!(" by {}", esc(r)))
                                .unwrap_or_default(),
                            esc(plain),
                            esc(reason)
                        ),
                        FeedKind::Guard { kind, path, shared } => format!(
                            "  guard {} {}{}",
                            esc(kind),
                            esc(path),
                            if *shared { " (shared git dir)" } else { "" }
                        ),
                    }));
                }
            }
            // @spec DASH-STOP-002
            if let Mode::ConfirmStop(id) = &mode {
                let name = m
                    .session(id)
                    .map(|s| esc(&s.facts.name))
                    .unwrap_or_default();
                body.push(l(""));
                body.push(styled(format!("Stop {name}? y/n"), BOLD));
            }
            if mode == Mode::ConfirmQuit {
                body.push(l(""));
                body.push(styled(
                    format!(
                        "{} prompt{} open: press y to quit anyway (a session without a terminal then denies {}), any other key to stay",
                        m.open_prompts(),
                        if m.open_prompts() == 1 { " is" } else { "s are" },
                        if m.open_prompts() == 1 { "it" } else { "them" }
                    ),
                    BOLD,
                ));
            }
            // Scroll the list so the selected row stays on screen.
            let room = h.saturating_sub(top.len() + 1);
            if body.len() > room && sel_line >= room / 2 && list_len > room / 2 {
                let skip = (sel_line + 1).saturating_sub(room / 2).min(list_len);
                body.drain(..skip);
            }
        }
    }
    let footer = styled(
        "o once  s session  a always  d deny  Tab prompt  n new  Enter attach  X stop  r rename  e describe  x dismiss  F flood  ? help  q quit",
        DIM,
    );
    let mut all: Vec<L> = top;
    all.extend(body);
    let mut out: Vec<String> = Vec::with_capacity(h);
    let keep = h.saturating_sub(1).min(all.len());
    for x in all.into_iter().take(keep) {
        out.push(paint(&x, w));
    }
    while out.len() + 1 < h {
        out.push(String::new());
    }
    if h > 0 {
        out.push(paint(&footer, w));
    }
    out.truncate(h);
    out
}

fn paint(x: &L, w: usize) -> String {
    let t = fit(&x.text, w);
    match x.style {
        Some(s) => format!("{s}{t}{RESET}"),
        None => t,
    }
}

/// Restores the terminal when dropped, on every exit path (DASH-UI-008).
pub struct TerminalGuard<W: std::io::Write> {
    pub out: W,
}

impl<W: std::io::Write> TerminalGuard<W> {
    /// Enter the alternate screen and hide the cursor.
    // @spec DASH-UI-008
    pub fn enter(mut out: W) -> Self {
        let _ = out.write_all(b"\x1b[?1049h\x1b[?25l\x1b[2J");
        let _ = out.flush();
        TerminalGuard { out }
    }
}

impl<W: std::io::Write> Drop for TerminalGuard<W> {
    fn drop(&mut self) {
        let _ = self.out.write_all(b"\x1b[0m\x1b[?25h\x1b[?1049l");
        let _ = self.out.flush();
    }
}
