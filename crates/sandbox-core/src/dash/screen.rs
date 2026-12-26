//! The screen model of a detached session's pty (DASH-ATT-001, -006): what an attaching
//! terminal is shown at once.
//!
//! One `vt100` parser sees every byte and is the agent's terminal. The main screen doesn't change
//! while the agent is in the alternate screen (vim, less), so the bytes that draw it are taken
//! once, as the agent enters it, and a repaint taken meanwhile puts them beneath the alternate
//! screen (DASH-ATT-001); a second parser would cost a full grid (DASH-PERF-007). Output is fed
//! in segments that start at an escape; a sequence still incomplete at the end of a feed is held
//! until the next one, so a split stream behaves as the whole stream.

use std::num::NonZeroU16;

/// The pty sizes an attach may set (DASH-ATT-001).
pub const MIN_SIZE: (u16, u16) = (2, 1);
pub const MAX_SIZE: (u16, u16) = (500, 200);

/// The longest incomplete sequence held back between feeds; a longer one is passed on as is.
const HOLD_MAX: usize = 256;

/// Clamp a requested pty size to [`MIN_SIZE`]..=[`MAX_SIZE`] (DASH-ATT-001).
// @spec DASH-ATT-001
pub fn clamp_size(cols: u16, rows: u16) -> (u16, u16) {
    (
        cols.clamp(MIN_SIZE.0, MAX_SIZE.0),
        rows.clamp(MIN_SIZE.1, MAX_SIZE.1),
    )
}

fn nz(n: u16) -> NonZeroU16 {
    NonZeroU16::new(n.max(1)).expect("at least 1")
}

/// The agent's terminal: its screen, cursor and modes, fed every byte it writes.
pub struct Screen {
    cur: vt100::Parser,
    /// While the agent is in the alternate screen: the main screen beneath it, as bytes.
    main: Option<Vec<u8>>,
    held: Vec<u8>,
}

impl Screen {
    pub fn new(cols: u16, rows: u16) -> Screen {
        Screen {
            cur: vt100::Parser::new(nz(rows), nz(cols), 0),
            main: None,
            held: Vec::new(),
        }
    }

    /// Every byte the agent writes to the pty (DASH-ATT-006).
    // @spec DASH-ATT-006
    pub fn feed(&mut self, bytes: &[u8]) {
        let mut buf = std::mem::take(&mut self.held);
        buf.extend_from_slice(bytes);
        let keep = incomplete_tail(&buf);
        let (now, later) = buf.split_at(buf.len() - keep);
        let mut start = 0;
        for i in 1..=now.len() {
            if i == now.len() || now[i] == 0x1b {
                self.segment(&now[start..i]);
                start = i;
            }
        }
        self.held = later.to_vec();
    }

    /// One segment: an escape sequence and the text after it (or text alone).
    fn segment(&mut self, seg: &[u8]) {
        if seg.is_empty() {
            return;
        }
        let was = self.cur.screen().alternate_screen();
        // Only a private mode set (`CSI ? … h`) enters the alternate screen: the main screen
        // is taken just before one, and kept if it did.
        let before = (!was && seg.starts_with(b"\x1b[?") && enters(seg))
            .then(|| self.cur.screen().contents_formatted().into_bytes());
        self.cur.process(seg);
        if self.cur.screen().alternate_screen() {
            if !was {
                self.main = before;
            }
        } else {
            self.main = None;
        }
    }

    pub fn resize(&mut self, cols: u16, rows: u16) {
        // The main screen beneath follows the resize as the agent's own main grid does.
        if let Some(m) = self.main.take() {
            let (r, c) = self.cur.screen().size();
            let mut p = vt100::Parser::new(r, c, 0);
            p.process(&m);
            p.screen_mut().set_size(nz(rows), nz(cols));
            self.main = Some(p.screen().contents_formatted().into_bytes());
        }
        self.cur.screen_mut().set_size(nz(rows), nz(cols));
    }

    pub fn size(&self) -> (u16, u16) {
        let (r, c) = self.cur.screen().size();
        (c.get(), r.get())
    }

    /// Bytes that make a terminal of this size, showing only them, show this screen: its
    /// contents (and the main screen beneath an alternate screen), cursor position and
    /// visibility, and the agent's modes (DASH-ATT-001).
    // @spec DASH-ATT-001
    pub fn repaint(&self) -> Vec<u8> {
        let s = self.cur.screen();
        let mut out = Vec::new();
        if s.alternate_screen()
            && let Some(m) = &self.main
        {
            out.extend_from_slice(m);
            out.extend_from_slice(b"\x1b[?1049h");
        }
        out.extend_from_slice(s.state_formatted().as_bytes());
        out
    }

    /// The visible rows as text, for status and tests.
    pub fn rows(&self) -> Vec<String> {
        let (_, cols) = self.cur.screen().size();
        self.cur.screen().rows(0, cols.get()).collect()
    }
}

/// Whether the `CSI ? … h` at the start of `seg` sets an alternate-screen mode.
fn enters(seg: &[u8]) -> bool {
    let Some(n) = sequence_len(seg) else {
        return false;
    };
    let body = &seg[..n];
    body.last() == Some(&b'h')
        && body[3..n - 1]
            .split(|b| *b == b';')
            .any(|p| matches!(p, b"47" | b"1047" | b"1049"))
}

/// How many bytes at the end of `buf` are an escape sequence not yet complete.
fn incomplete_tail(buf: &[u8]) -> usize {
    let Some(esc) = buf.iter().rposition(|b| *b == 0x1b) else {
        return 0;
    };
    let tail = &buf[esc..];
    if tail.len() > HOLD_MAX {
        return 0;
    }
    match sequence_len(tail) {
        Some(_) => 0,
        None => tail.len(),
    }
}

/// The length of the escape sequence at the start of `s`, or `None` if it isn't complete.
fn sequence_len(s: &[u8]) -> Option<usize> {
    if s.first() != Some(&0x1b) {
        return Some(0);
    }
    match s.get(1)? {
        b'[' => s[2..]
            .iter()
            .position(|b| (0x40..=0x7e).contains(b))
            .map(|i| i + 3),
        // OSC, DCS, APC, PM, SOS: up to BEL or ST.
        b']' | b'P' | b'_' | b'^' | b'X' => {
            let body = &s[2..];
            for (i, b) in body.iter().enumerate() {
                if *b == 0x07 {
                    return Some(i + 3);
                }
                if *b == 0x1b {
                    // ST is ESC \; any other ESC ends the string too.
                    return if body.get(i + 1).is_some() {
                        Some(i + 2 + if body[i + 1] == b'\\' { 2 } else { 0 })
                    } else {
                        None
                    };
                }
            }
            None
        }
        // ESC ( B and friends take one more byte.
        b'(' | b')' | b'*' | b'+' | b'#' | b'%' | b' ' => s.get(2).map(|_| 3),
        _ => Some(2),
    }
}
