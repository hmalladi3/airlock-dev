//! DASH-ATT-001, -005, -006: the detached session's screen model and its repaint. "A terminal
//! of that size showing only the repaint shows the model's screen" is checked against an
//! independent terminal emulator (the `vt100` crate as a stand-in for the developer's terminal),
//! and against hand-written expected screens, never against the model's own output alone.

use std::num::NonZeroU16;

use sandbox_core::dash::screen::{MAX_SIZE, MIN_SIZE, Screen, clamp_size};

fn nz(n: u16) -> NonZeroU16 {
    NonZeroU16::new(n).unwrap()
}

/// A fresh terminal of `cols` × `rows` that has been shown `bytes`.
fn term(cols: u16, rows: u16, bytes: &[u8]) -> vt100::Parser {
    let mut p = vt100::Parser::new(nz(rows), nz(cols), 0);
    p.process(bytes);
    p
}

/// A terminal shown only the model's repaint.
fn shown(s: &Screen) -> vt100::Parser {
    let (c, r) = s.size();
    term(c, r, &s.repaint())
}

/// Rows as text, trailing spaces trimmed.
fn rows(p: &vt100::Parser) -> Vec<String> {
    let (_, cols) = p.screen().size();
    p.screen()
        .rows(0, cols.get())
        .map(|r| r.trim_end().to_string())
        .collect()
}

/// A cell: text, colours, bold, italic, underline, inverse, wide.
type Cell = (
    String,
    vt100::Color,
    vt100::Color,
    bool,
    bool,
    bool,
    bool,
    bool,
);

/// Everything a developer can see or that changes what their keys send: every cell's text and
/// attributes, the cursor and its visibility, and the passed-through modes.
#[derive(Debug, PartialEq)]
struct Seen {
    cells: Vec<Cell>,
    cursor: (u16, u16),
    hide_cursor: bool,
    alternate: bool,
    bracketed_paste: bool,
    app_cursor: bool,
    mouse: vt100::MouseProtocolMode,
    mouse_enc: vt100::MouseProtocolEncoding,
}

fn seen(p: &vt100::Parser) -> Seen {
    let s = p.screen();
    let (rows, cols) = s.size();
    let mut cells = vec![];
    for r in 0..rows.get() {
        for c in 0..cols.get() {
            let x = s.cell(r, c).unwrap();
            cells.push((
                x.contents().to_string(),
                x.fgcolor(),
                x.bgcolor(),
                x.bold(),
                x.italic(),
                x.underline(),
                x.inverse(),
                x.is_wide(),
            ));
        }
    }
    Seen {
        cells,
        cursor: s.cursor_position(),
        hide_cursor: s.hide_cursor(),
        alternate: s.alternate_screen(),
        bracketed_paste: s.bracketed_paste(),
        app_cursor: s.application_cursor(),
        mouse: s.mouse_protocol_mode(),
        mouse_enc: s.mouse_protocol_encoding(),
    }
}

fn model(cols: u16, rows: u16, bytes: &[u8]) -> Screen {
    let mut s = Screen::new(cols, rows);
    s.feed(bytes);
    s
}

/// The core property: a terminal shown only the repaint equals one shown everything.
fn assert_repaints(cols: u16, rows: u16, bytes: &[u8]) {
    let s = model(cols, rows, bytes);
    assert_eq!(s.size(), (cols, rows));
    assert_eq!(
        seen(&shown(&s)),
        seen(&term(cols, rows, bytes)),
        "repaint differs from the terminal that saw everything; bytes {:?}",
        String::from_utf8_lossy(bytes)
    );
}

// ---------------------------------------------------------------------------------------------
// clamp_size (DASH-ATT-001)

// @spec DASH-ATT-001
#[test]
fn att_001_size_limits_are_2x1_and_500x200() {
    assert_eq!(MIN_SIZE, (2, 1));
    assert_eq!(MAX_SIZE, (500, 200));
}

#[test]
fn att_001_clamps_each_dimension_on_its_own() {
    for (req, want) in [
        ((80, 24), (80, 24)),
        ((2, 1), (2, 1)),
        ((500, 200), (500, 200)),
        ((0, 0), (2, 1)),
        ((1, 0), (2, 1)),
        ((0, 24), (2, 24)),
        ((80, 0), (80, 1)),
        ((501, 201), (500, 200)),
        ((65535, 65535), (500, 200)),
        ((3, 500), (3, 200)),
        ((1000, 1), (500, 1)),
        ((499, 199), (499, 199)),
    ] {
        assert_eq!(clamp_size(req.0, req.1), want, "{req:?}");
    }
}

// ---------------------------------------------------------------------------------------------
// The model's size

#[test]
fn att_001_model_takes_its_size_and_resizes() {
    let mut s = Screen::new(120, 40);
    assert_eq!(s.size(), (120, 40));
    s.resize(80, 23);
    assert_eq!(s.size(), (80, 23));
    s.resize(500, 200);
    assert_eq!(s.size(), (500, 200));
}

// ---------------------------------------------------------------------------------------------
// The repaint, against hand-written screens

// @spec DASH-ATT-001, DASH-ATT-006
#[test]
fn att_001_repaint_of_plain_lines() {
    let s = model(20, 4, b"hello\r\nworld");
    let p = shown(&s);
    assert_eq!(rows(&p), vec!["hello", "world", "", ""]);
    assert_eq!(p.screen().cursor_position(), (1, 5));
}

#[test]
fn att_001_repaint_of_an_empty_screen_is_blank_with_the_cursor_home() {
    let s = Screen::new(10, 3);
    let p = shown(&s);
    assert_eq!(rows(&p), vec!["", "", ""]);
    assert_eq!(p.screen().cursor_position(), (0, 0));
    assert!(!p.screen().hide_cursor());
}

#[test]
fn att_001_repaint_shows_only_the_last_rows_after_scrolling() {
    let s = model(10, 3, b"1\r\n2\r\n3\r\n4\r\n5");
    assert_eq!(rows(&shown(&s)), vec!["3", "4", "5"]);
}

#[test]
fn att_001_repaint_after_a_clear_shows_only_what_followed() {
    let s = model(10, 3, b"old\r\nstuff\x1b[2J\x1b[Hnew");
    let p = shown(&s);
    assert_eq!(rows(&p), vec!["new", "", ""]);
    assert_eq!(p.screen().cursor_position(), (0, 3));
}

#[test]
fn att_001_repaint_puts_the_cursor_where_the_agent_left_it() {
    let s = model(30, 10, b"abc\x1b[6;12H");
    assert_eq!(shown(&s).screen().cursor_position(), (5, 11));
    // The last column and row.
    let s = model(30, 10, b"\x1b[10;30H");
    assert_eq!(shown(&s).screen().cursor_position(), (9, 29));
}

#[test]
fn att_001_repaint_carries_cursor_visibility_both_ways() {
    assert!(shown(&model(10, 2, b"\x1b[?25l")).screen().hide_cursor());
    assert!(
        !shown(&model(10, 2, b"\x1b[?25l\x1b[?25h"))
            .screen()
            .hide_cursor()
    );
}

#[test]
fn att_001_repaint_carries_colours_and_attributes() {
    let s = model(
        20,
        2,
        b"\x1b[1;31mred\x1b[0m \x1b[4;44mblue\x1b[0m \x1b[7mrev\x1b[0m \x1b[3mit\x1b[0m",
    );
    let p = shown(&s);
    let sc = p.screen();
    let c = sc.cell(0, 0).unwrap();
    assert_eq!(
        (c.contents(), c.bold(), c.fgcolor()),
        ("r", true, vt100::Color::Idx(1))
    );
    let c = sc.cell(0, 4).unwrap();
    assert_eq!(
        (c.contents(), c.underline(), c.bgcolor()),
        ("b", true, vt100::Color::Idx(4))
    );
    let c = sc.cell(0, 9).unwrap();
    assert_eq!((c.contents(), c.inverse()), ("r", true));
    let c = sc.cell(0, 13).unwrap();
    assert_eq!((c.contents(), c.italic()), ("i", true));
    // A space between runs has no attributes.
    let c = sc.cell(0, 3).unwrap();
    assert_eq!((c.bold(), c.fgcolor()), (false, vt100::Color::Default));
    assert_repaints(20, 2, b"\x1b[38;2;10;20;30mrgb\x1b[48;5;200mx");
}

#[test]
fn att_001_repaint_of_wide_and_combining_characters() {
    let s = model(10, 2, "日本e\u{301}🙂".as_bytes());
    let p = shown(&s);
    let sc = p.screen();
    assert_eq!(sc.cell(0, 0).unwrap().contents(), "日");
    assert!(sc.cell(0, 0).unwrap().is_wide());
    assert_eq!(sc.cell(0, 2).unwrap().contents(), "本");
    assert_eq!(sc.cell(0, 4).unwrap().contents(), "e\u{301}");
    assert_eq!(sc.cell(0, 5).unwrap().contents(), "🙂");
    assert_eq!(sc.cursor_position(), (0, 7));
}

#[test]
fn att_001_repaint_of_wrapped_lines() {
    let s = model(5, 3, b"abcdefgh");
    let p = shown(&s);
    assert_eq!(rows(&p), vec!["abcde", "fgh", ""]);
    assert_eq!(p.screen().cursor_position(), (1, 3));
}

#[test]
fn att_001_repaint_of_a_full_screen_in_the_last_cell() {
    // Writing the bottom-right cell leaves the terminal in its pending-wrap state; the next
    // character after the repaint must land where it would have.
    let mut all = Vec::new();
    for r in 0..3 {
        all.extend_from_slice(if r == 0 { b"aaaa" } else { b"\r\nbbbb" });
    }
    let s = model(4, 3, &all);
    let mut p = shown(&s);
    p.process(b"Z");
    let mut q = term(4, 3, &all);
    q.process(b"Z");
    assert_eq!(rows(&p), rows(&q));
}

// ---------------------------------------------------------------------------------------------
// Modes (DASH-ATT-001: alternate screen, bracketed paste, mouse, application cursor keys)

#[test]
fn att_001_repaint_carries_the_alternate_screen() {
    let s = model(20, 3, b"main\x1b[?1049h\x1b[Hfull screen app");
    let p = shown(&s);
    assert!(p.screen().alternate_screen());
    assert_eq!(rows(&p), vec!["full screen app", "", ""]);
    // Leaving the alternate screen afterwards shows the main screen again, as it would have.
    let mut p = shown(&s);
    p.process(b"\x1b[?1049l");
    let mut q = term(20, 3, b"main\x1b[?1049h\x1b[Hfull screen app");
    q.process(b"\x1b[?1049l");
    assert_eq!(rows(&p), rows(&q));
    assert_eq!(rows(&p)[0], "main");
}

#[test]
fn att_001_repaint_after_leaving_the_alternate_screen() {
    let s = model(20, 3, b"main\x1b[?1049happ\x1b[?1049l");
    let p = shown(&s);
    assert!(!p.screen().alternate_screen());
    assert_eq!(rows(&p), vec!["main", "", ""]);
}

#[test]
fn att_001_repaint_carries_input_modes() {
    let s = model(10, 2, b"\x1b[?2004h\x1b[?1h\x1b[?1002h\x1b[?1006h");
    let sc = shown(&s);
    let sc = sc.screen();
    assert!(sc.bracketed_paste());
    assert!(sc.application_cursor());
    assert_eq!(
        sc.mouse_protocol_mode(),
        vt100::MouseProtocolMode::ButtonMotion
    );
    assert_eq!(
        sc.mouse_protocol_encoding(),
        vt100::MouseProtocolEncoding::Sgr
    );
    for m in [
        &b"\x1b[?1000h"[..],
        b"\x1b[?1003h",
        b"\x1b[?9h",
        b"\x1b[?1000h\x1b[?1005h",
    ] {
        assert_repaints(10, 2, m);
    }
}

#[test]
fn att_001_modes_turned_off_are_off_in_the_repaint() {
    let s = model(
        10,
        2,
        b"\x1b[?2004h\x1b[?1h\x1b[?1000h\x1b[?2004l\x1b[?1l\x1b[?1000l",
    );
    let p = shown(&s);
    let sc = p.screen();
    assert!(!sc.bracketed_paste());
    assert!(!sc.application_cursor());
    assert_eq!(sc.mouse_protocol_mode(), vt100::MouseProtocolMode::None);
}

#[test]
fn att_001_a_full_reset_is_carried() {
    assert_repaints(10, 3, b"x\x1b[?2004h\x1b[?25l\x1b[1;31m\x1bcy");
    let p = shown(&model(10, 3, b"x\x1b[?2004h\x1b[?25l\x1bcy"));
    assert_eq!(rows(&p), vec!["y", "", ""]);
    assert!(!p.screen().bracketed_paste());
    assert!(!p.screen().hide_cursor());
}

// ---------------------------------------------------------------------------------------------
// Feeding (DASH-ATT-006)

#[test]
fn att_006_split_sequences_and_utf8_across_feeds_are_one_stream() {
    // Every split point of a stream mixing escapes and multi-byte characters gives the same
    // screen as feeding it whole.
    let stream = "a\x1b[1;31mé日\x1b[2;3H\x1b[?1049hz🙂\x1b]0;t\x07q".as_bytes();
    let whole = seen(&shown(&model(12, 4, stream)));
    for cut in 0..=stream.len() {
        let mut s = Screen::new(12, 4);
        s.feed(&stream[..cut]);
        s.feed(&stream[cut..]);
        assert_eq!(seen(&shown(&s)), whole, "cut at {cut}");
    }
    // One byte at a time.
    let mut s = Screen::new(12, 4);
    for b in stream {
        s.feed(std::slice::from_ref(b));
    }
    assert_eq!(seen(&shown(&s)), whole);
}

#[test]
fn att_006_invalid_utf8_and_stray_controls_do_not_break_the_model() {
    let junk = b"\xff\xfe\xc3\x28a\x00\x07\x7f\x1b[999;999H\x1b[99999m\x1b]\x1b\\b\x1bPq\x1b\\c";
    let s = model(10, 3, junk);
    assert_eq!(s.size(), (10, 3));
    assert_repaints(10, 3, junk);
}

#[test]
fn att_006_an_unterminated_sequence_at_the_end_is_held_not_drawn() {
    // The agent was cut off mid-escape: the repaint shows no fragment of it.
    let s = model(10, 2, b"ok\x1b[3");
    assert_eq!(rows(&shown(&s)), vec!["ok", ""]);
}

#[test]
fn att_006_property_random_streams_repaint_exactly() {
    // 400 random streams of text, controls and escape sequences, at random sizes inside the
    // clamp range: the repaint equals the terminal that saw everything.
    let mut rng = Rng(0x9e37_79b9_7f4a_7c15);
    for case in 0..400 {
        let cols = 2 + (rng.next() % 120) as u16;
        let rows = 1 + (rng.next() % 50) as u16;
        let n = 1 + (rng.next() % 3000) as usize;
        let bytes = rng.stream(n);
        let s = model(cols, rows, &bytes);
        assert_eq!(
            seen(&shown(&s)),
            seen(&term(cols, rows, &bytes)),
            "case {case}: {cols}x{rows} {:?}",
            String::from_utf8_lossy(&bytes)
        );
    }
}

// ---------------------------------------------------------------------------------------------
// Resize (DASH-ATT-001, -003)

#[test]
fn att_001_resize_then_repaint_matches_a_resized_terminal() {
    let bytes = b"line one is long\r\nline two\r\n\x1b[?2004hthree";
    for (c, r) in [(8, 2), (40, 10), (2, 1), (16, 3), (500, 200)] {
        let mut s = model(20, 5, bytes);
        s.resize(c, r);
        assert_eq!(s.size(), (c, r));
        let mut q = term(20, 5, bytes);
        q.set_size(nz(r), nz(c));
        assert_eq!(seen(&shown(&s)), seen(&q), "{c}x{r}");
    }
}

#[test]
fn att_001_output_after_a_resize_draws_at_the_new_size() {
    let mut s = Screen::new(20, 5);
    s.resize(5, 2);
    s.feed(b"abcdefg");
    assert_eq!(rows(&shown(&s)), vec!["abcde", "fg"]);
}

#[test]
fn att_001_repaint_at_the_largest_size() {
    let mut bytes = Vec::new();
    for r in 0..200 {
        bytes.extend(format!("\x1b[{};1H{}", r + 1, "x".repeat(500)).as_bytes());
    }
    let s = model(500, 200, &bytes);
    let p = shown(&s);
    assert!(rows(&p).iter().all(|r| r == &"x".repeat(500)));
    // A plain full screen's repaint is far under the 1 MiB attach buffer (DASH-ATT-005).
    assert!(s.repaint().len() < 256 * 1024, "{}", s.repaint().len());
}

#[test]
fn att_001_repaint_is_repeatable_and_does_not_change_the_model() {
    let s = model(20, 4, b"one\r\n\x1b[1mtwo\x1b[?1049hthree");
    let a = s.repaint();
    let b = s.repaint();
    assert_eq!(a, b);
}

// ---------------------------------------------------------------------------------------------

/// xorshift64*: a small deterministic generator (no proptest in the tree).
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }
    fn pick<'a>(&mut self, xs: &[&'a [u8]]) -> &'a [u8] {
        xs[(self.next() % xs.len() as u64) as usize]
    }
    /// Roughly `n` bytes of terminal output: text, newlines, cursor moves, erases, SGR, scroll
    /// regions, modes, OSC titles, wide characters, and the occasional random byte.
    fn stream(&mut self, n: usize) -> Vec<u8> {
        const PIECES: &[&[u8]] = &[
            b"hello",
            b" ",
            b"\r\n",
            b"\n",
            b"\r",
            b"\t",
            b"\x08",
            "日".as_bytes(),
            "é".as_bytes(),
            "🙂".as_bytes(),
            b"\x1b[K",
            b"\x1b[2K",
            b"\x1b[J",
            b"\x1b[2J",
            b"\x1b[H",
            b"\x1b[A",
            b"\x1b[3B",
            b"\x1b[10C",
            b"\x1b[2D",
            b"\x1b[1;31m",
            b"\x1b[0m",
            b"\x1b[7m",
            b"\x1b[48;5;33m",
            b"\x1b[2;5r",
            b"\x1b[r",
            b"\x1bM",
            b"\x1b7",
            b"\x1b8",
            b"\x1b[?25l",
            b"\x1b[?25h",
            b"\x1b[?1049h",
            b"\x1b[?1049l",
            b"\x1b[?47h",
            b"\x1b[?47l",
            b"\x1b[?2004h",
            b"\x1b[?2004l",
            b"\x1b[?1h",
            b"\x1b[?1l",
            b"\x1b[?1000h",
            b"\x1b[?1006h",
            b"\x1b[?1000l",
            b"\x1b[3L",
            b"\x1b[2M",
            b"\x1b[4@",
            b"\x1b[3P",
            b"\x1b[5X",
            b"\x1b[2S",
            b"\x1b[T",
            b"\x1b]0;title\x07",
            b"\x1b[?7l",
            b"\x1b[?7h",
            b"\x1b[6n",
            b"\x1b[4h",
            b"\x1b[4l",
        ];
        let mut out = Vec::with_capacity(n + 16);
        while out.len() < n {
            if self.next().is_multiple_of(20) {
                out.push((self.next() & 0xff) as u8);
            } else if self.next().is_multiple_of(6) {
                let r = 1 + self.next() % 60;
                let c = 1 + self.next() % 130;
                out.extend(format!("\x1b[{r};{c}H").as_bytes());
            } else {
                out.extend_from_slice(self.pick(PIECES));
            }
        }
        out
    }
}
