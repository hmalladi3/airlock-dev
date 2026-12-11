//! A minimal VT parser over agent output: ground-state tracking and DEC private modes
//! (PROC-PTY-003, PROC-PTY-008).

/// DEC private modes the agent has enabled.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DecModes {
    /// 47, 1047 or 1049.
    pub alt_screen: bool,
    pub mouse_1000: bool,
    pub mouse_1002: bool,
    pub mouse_1003: bool,
    pub mouse_1006: bool,
    /// 2004.
    pub bracketed_paste: bool,
    /// 1 (DECCKM).
    pub app_cursor: bool,
    /// 25 (DECTCEM); `true` at start.
    pub cursor_visible: bool,
}

impl Default for DecModes {
    fn default() -> Self {
        DecModes {
            alt_screen: false,
            mouse_1000: false,
            mouse_1002: false,
            mouse_1003: false,
            mouse_1006: false,
            bracketed_paste: false,
            app_cursor: false,
            cursor_visible: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum State {
    #[default]
    Ground,
    Esc,
    EscInter,
    Csi,
    /// OSC: ends with BEL or ST.
    Osc,
    /// DCS, SOS, PM, APC: end with ST.
    Str,
    /// ESC seen inside a string: `\` ends it.
    OscEsc,
    StrEsc,
}

const CSI_MAX: usize = 64;

#[derive(Debug, Clone, Default)]
pub struct VtParser {
    state: State,
    csi: Vec<u8>,
    modes: DecModes,
}

impl VtParser {
    pub fn new() -> VtParser {
        VtParser {
            state: State::Ground,
            csi: Vec::with_capacity(CSI_MAX),
            modes: DecModes::default(),
        }
    }

    fn step(&mut self, b: u8) {
        // CAN and SUB abort any sequence.
        if b == 0x18 || b == 0x1a {
            self.state = State::Ground;
            return;
        }
        self.state = match self.state {
            State::Ground => {
                if b == 0x1b {
                    State::Esc
                } else {
                    State::Ground
                }
            }
            State::Esc => match b {
                b'[' => {
                    self.csi.clear();
                    State::Csi
                }
                b']' => State::Osc,
                b'P' | b'X' | b'^' | b'_' => State::Str,
                0x1b => State::Esc,
                0x20..=0x2f => State::EscInter,
                0x30..=0x7e => State::Ground,
                _ => State::Esc,
            },
            State::EscInter => match b {
                0x20..=0x2f => State::EscInter,
                0x30..=0x7e => State::Ground,
                0x1b => State::Esc,
                _ => State::EscInter,
            },
            State::Csi => match b {
                0x40..=0x7e => {
                    self.apply_csi(b);
                    State::Ground
                }
                0x1b => State::Esc,
                0x20..=0x3f => {
                    if self.csi.len() < CSI_MAX {
                        self.csi.push(b);
                    }
                    State::Csi
                }
                _ => State::Csi,
            },
            State::Osc => match b {
                0x07 => State::Ground,
                0x1b => State::OscEsc,
                _ => State::Osc,
            },
            State::OscEsc => {
                if b == b'\\' {
                    State::Ground
                } else {
                    State::Osc
                }
            }
            State::Str => {
                if b == 0x1b {
                    State::StrEsc
                } else {
                    State::Str
                }
            }
            State::StrEsc => {
                if b == b'\\' {
                    State::Ground
                } else {
                    State::Str
                }
            }
        };
    }

    fn apply_csi(&mut self, fin: u8) {
        if fin != b'h' && fin != b'l' {
            return;
        }
        let Some(params) = self.csi.strip_prefix(b"?") else {
            return;
        };
        let on = fin == b'h';
        for p in params.split(|c| *c == b';') {
            let Ok(s) = std::str::from_utf8(p) else {
                continue;
            };
            let m = &mut self.modes;
            match s {
                "47" | "1047" | "1049" => m.alt_screen = on,
                "1000" => m.mouse_1000 = on,
                "1002" => m.mouse_1002 = on,
                "1003" => m.mouse_1003 = on,
                "1006" => m.mouse_1006 = on,
                "2004" => m.bracketed_paste = on,
                "1" => m.app_cursor = on,
                "25" => m.cursor_visible = on,
                _ => {}
            }
        }
    }

    /// Feed output bytes.
    pub fn feed(&mut self, bytes: &[u8]) {
        for b in bytes {
            self.step(*b);
        }
    }
    /// Whether the stream is outside every escape, CSI, OSC, DCS and string sequence.
    pub fn in_ground(&self) -> bool {
        self.state == State::Ground
    }
    /// The length of the longest prefix of `bytes` after which the parser (fed from its
    /// current state) is in the ground state, or `None`. Does not change the state.
    pub fn ground_boundary(&self, bytes: &[u8]) -> Option<usize> {
        let mut p = self.clone();
        let mut last = None;
        for (i, b) in bytes.iter().enumerate() {
            p.step(*b);
            if p.in_ground() {
                last = Some(i + 1);
            }
        }
        last
    }
    /// The length of the shortest non-empty prefix after which the parser is in the ground
    /// state (0 if it already is), or `None`.
    pub(crate) fn first_boundary(&self, bytes: &[u8]) -> Option<usize> {
        if self.in_ground() {
            return Some(0);
        }
        let mut p = self.clone();
        for (i, b) in bytes.iter().enumerate() {
            p.step(*b);
            if p.in_ground() {
                return Some(i + 1);
            }
        }
        None
    }
    pub fn modes(&self) -> DecModes {
        self.modes
    }
}
