//! The attaching client's side (DASH-ATT-010..016), shared by the dash and `muzzle attach`:
//! the client's screen model and status line, the detach key, target matching, and the new
//! session form's word splitting (DASH-DET-004).

use sandbox_core::dash::proto::Facts;
use sandbox_core::dash::screen::clamp_size;
use sandbox_core::gate::ui::sanitize;
use unicode_width::UnicodeWidthChar;

/// A `[dash] detach_key` value that isn't one of the allowed keys.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BadKey;

/// The detach key (DASH-ATT-013): one control byte.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DetachKey(u8);

impl Default for DetachKey {
    fn default() -> Self {
        DetachKey(0x1d)
    }
}

/// Letters whose control byte the terminal or the agent needs: ^C ^D ^H(backspace) ^I(tab)
/// ^J ^M(newlines) ^Q ^S(flow control) ^Z.
const RESERVED: &str = "cdhijmqsz";

impl DetachKey {
    /// `[dash] detach_key`: `ctrl-]`, `ctrl-\`, `ctrl-^`, `ctrl-_`, or `ctrl-` and a letter
    /// other than c, d, h, i, j, m, q, s, z.
    // @spec DASH-ATT-013
    pub fn parse(s: &str) -> Result<DetachKey, BadKey> {
        let rest = s.strip_prefix("ctrl-").ok_or(BadKey)?;
        let mut cs = rest.chars();
        let (Some(c), None) = (cs.next(), cs.next()) else {
            return Err(BadKey);
        };
        match c {
            ']' => Ok(DetachKey(0x1d)),
            '\\' => Ok(DetachKey(0x1c)),
            '^' => Ok(DetachKey(0x1e)),
            '_' => Ok(DetachKey(0x1f)),
            'a'..='z' if !RESERVED.contains(c) => Ok(DetachKey(c as u8 - b'a' + 1)),
            _ => Err(BadKey),
        }
    }
    /// The configured key, or the default and the one notice naming the setting.
    pub fn from_config(value: Option<&str>) -> (DetachKey, Option<String>) {
        match value.map(DetachKey::parse) {
            None => (DetachKey::default(), None),
            Some(Ok(k)) => (k, None),
            Some(Err(BadKey)) => (
                DetachKey::default(),
                Some(format!(
                    "muzzle: [dash] detach_key = \"{}\" isn't a key muzzle can use (ctrl-] ctrl-\\ ctrl-^ ctrl-_ or ctrl-<letter> except c d h i j m q s z); using {}",
                    sanitize(value.unwrap_or_default(), 32),
                    DetachKey::default().label()
                )),
            ),
        }
    }
    pub fn byte(self) -> u8 {
        self.0
    }
    /// For the status line: `Ctrl-]`.
    pub fn label(self) -> String {
        let c = match self.0 {
            0x1c => '\\',
            0x1d => ']',
            0x1e => '^',
            0x1f => '_',
            b => (b - 1 + b'A') as char,
        };
        format!("Ctrl-{c}")
    }
}

/// Watches the client's input for the detach key (DASH-ATT-013).
pub struct KeyFilter {
    key: DetachKey,
}

impl KeyFilter {
    pub fn new(key: DetachKey) -> KeyFilter {
        KeyFilter { key }
    }
    /// The bytes to forward, and whether the detach key was pressed (bytes after it are
    /// not forwarded).
    pub fn feed(&mut self, input: &[u8]) -> (Vec<u8>, bool) {
        match input.iter().position(|b| *b == self.key.0) {
            Some(i) => (input[..i].to_vec(), true),
            None => (input.to_vec(), false),
        }
    }
}

/// The longest prefix of `s` that fits in `width` columns; a wide character is never cut.
fn fit(s: &str, width: usize) -> String {
    let mut out = String::new();
    let mut used = 0;
    for c in s.chars() {
        let w = c.width().unwrap_or(0);
        if used + w > width {
            break;
        }
        used += w;
        out.push(c);
    }
    out
}

/// The status line's text (DASH-ATT-011). `waiting` holds the other live sessions with open
/// prompts: their name and prompt count.
// @spec DASH-ATT-011
pub fn status_line(
    name: &str,
    sigil: &str,
    waiting: &[(String, usize)],
    key: DetachKey,
    width: usize,
) -> String {
    let clean = |s: &str| sanitize(s, usize::MAX / 2);
    let mut parts = vec![format!("{}·{}", clean(name), clean(sigil))];
    let total: usize = waiting.iter().map(|w| w.1).sum();
    if total > 0 {
        let what = if total == 1 { "prompt" } else { "prompts" };
        let wher = match waiting {
            [(n, _)] => clean(n),
            _ => format!("{} sessions", waiting.len()),
        };
        parts.push(format!("{total} {what} waiting in {wher}"));
    }
    parts.push(format!("{} detach", key.label()));
    fit(&parts.join(" · "), width)
}

#[derive(Default)]
struct Cb {
    title: Option<Vec<u8>>,
    bells: usize,
}

impl vt100::Callbacks for Cb {
    fn set_window_title(&mut self, _: &mut vt100::Screen, title: &[u8]) {
        self.title = Some(title.to_vec());
    }
    fn audible_bell(&mut self, _: &mut vt100::Screen) {
        self.bells += 1;
    }
}

/// The client's view of an attached session (DASH-ATT-010, -012): its own screen model of the
/// agent's terminal, drawn above the status line. Only what the model renders reaches the
/// terminal, plus input modes, cursor visibility, the bell and a sanitized title: no agent
/// sequence is passed through (DASH-ATT-012).
pub struct View {
    cols: u16,
    rows: u16,
    p: vt100::Parser<Cb>,
    /// The screen as last drawn; `None` until the first frame and after a resize.
    prev: Option<vt100::Screen>,
    status: Option<String>,
    title: Option<Vec<u8>>,
}

fn nz(n: u16) -> std::num::NonZeroU16 {
    std::num::NonZeroU16::new(n.max(1)).expect("at least 1")
}

fn pty_of(cols: u16, rows: u16) -> (u16, u16) {
    clamp_size(cols, rows.saturating_sub(1))
}

impl View {
    /// A view for a terminal of `cols` × `rows`.
    pub fn new(cols: u16, rows: u16) -> View {
        let (pc, pr) = pty_of(cols, rows);
        View {
            cols,
            rows,
            p: vt100::Parser::new_with_callbacks(nz(pr), nz(pc), 0, Cb::default()),
            prev: None,
            status: None,
            title: None,
        }
    }
    /// The pty size to ask for: one row shorter than the terminal.
    // @spec DASH-ATT-010
    pub fn pty_size(&self) -> (u16, u16) {
        pty_of(self.cols, self.rows)
    }
    /// The terminal was resized; returns the pty size to send in `resize`.
    pub fn resize(&mut self, cols: u16, rows: u16) -> (u16, u16) {
        self.cols = cols;
        self.rows = rows;
        let (pc, pr) = pty_of(cols, rows);
        self.p.screen_mut().set_size(nz(pr), nz(pc));
        self.prev = None;
        (pc, pr)
    }
    /// An `out` message's bytes.
    pub fn out(&mut self, bytes: &[u8]) {
        self.p.process(bytes);
    }
    /// What to write to the terminal now: the changes since the last frame (the whole screen
    /// the first time), the passed-through modes, bell and title, and the status line.
    // @spec DASH-ATT-010, DASH-ATT-011, DASH-ATT-012
    pub fn frame(&mut self, status: &str) -> Vec<u8> {
        let mut out = String::new();
        let first = self.prev.is_none();
        let s = self.p.screen();
        match &self.prev {
            None => out.push_str(&s.state_formatted()),
            Some(prev) => out.push_str(&s.state_diff(prev)),
        }
        let status = fit(status, self.cols as usize);
        if first || self.status.as_deref() != Some(status.as_str()) {
            out.push_str(&format!(
                "\x1b[{};1H\x1b[0m\x1b[2K{status}",
                self.rows.max(1)
            ));
            out.push_str(&s.attributes_formatted());
            out.push_str(&s.cursor_state_formatted());
            self.status = Some(status);
        }
        self.prev = Some(s.clone());
        let mut bytes = out.into_bytes();
        let cb = self.p.callbacks_mut();
        if let Some(t) = cb.title.take()
            && self.title.as_ref() != Some(&t)
        {
            let clean = sanitize(&String::from_utf8_lossy(&t), 256);
            bytes.extend(format!("\x1b]2;{clean}\x07").into_bytes());
            self.title = Some(t);
        }
        let bells = std::mem::take(&mut cb.bells);
        bytes.resize(bytes.len() + bells, 0x07);
        bytes
    }
}

/// Why the form's command line was refused (DASH-DET-004).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WordsError {
    Empty,
    UnbalancedQuote,
}

/// Split a command line as a POSIX shell does with quotes and backslashes only, with no
/// expansion (DASH-DET-004).
// @spec DASH-DET-004
pub fn split_words(line: &str) -> Result<Vec<String>, WordsError> {
    let mut words = vec![];
    let mut cur = String::new();
    let mut in_word = false;
    let mut cs = line.chars().peekable();
    while let Some(c) = cs.next() {
        match c {
            ' ' | '\t' | '\n' => {
                if in_word {
                    words.push(std::mem::take(&mut cur));
                    in_word = false;
                }
            }
            '\\' => {
                in_word = true;
                match cs.next() {
                    Some(n) => cur.push(n),
                    None => cur.push('\\'),
                }
            }
            '\'' => {
                in_word = true;
                loop {
                    match cs.next() {
                        Some('\'') => break,
                        Some(n) => cur.push(n),
                        None => return Err(WordsError::UnbalancedQuote),
                    }
                }
            }
            '"' => {
                in_word = true;
                loop {
                    match cs.next() {
                        Some('"') => break,
                        Some('\\') => match cs.next() {
                            Some(n @ ('$' | '`' | '"' | '\\')) => cur.push(n),
                            Some(n) => {
                                cur.push('\\');
                                cur.push(n);
                            }
                            None => return Err(WordsError::UnbalancedQuote),
                        },
                        Some(n) => cur.push(n),
                        None => return Err(WordsError::UnbalancedQuote),
                    }
                }
            }
            _ => {
                in_word = true;
                cur.push(c);
            }
        }
    }
    if in_word {
        words.push(cur);
    }
    if words.is_empty() {
        return Err(WordsError::Empty);
    }
    Ok(words)
}

/// What `muzzle attach <target>` found (DASH-ATT-014).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    One(Facts),
    Many(Vec<Facts>),
    None,
}

/// Match `target` against live sessions: exact name, then sigil ignoring case, then ID prefix;
/// the first step with a match decides.
// @spec DASH-ATT-014
pub fn resolve(target: &str, live: &[Facts]) -> Target {
    let steps: [&dyn Fn(&Facts) -> bool; 3] = [
        &|f| f.name == target,
        &|f| f.sigil.eq_ignore_ascii_case(target),
        &|f| !target.is_empty() && f.session.starts_with(target),
    ];
    for step in steps {
        let mut hit: Vec<Facts> = live.iter().filter(|f| step(f)).cloned().collect();
        match hit.len() {
            0 => continue,
            1 => return Target::One(hit.remove(0)),
            _ => return Target::Many(hit),
        }
    }
    Target::None
}
