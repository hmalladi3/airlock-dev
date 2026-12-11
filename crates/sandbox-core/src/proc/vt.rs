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

#[derive(Debug, Default)]
pub struct VtParser {
    _state: u8,
}

impl VtParser {
    pub fn new() -> VtParser {
        VtParser::default()
    }
    /// Feed output bytes.
    pub fn feed(&mut self, bytes: &[u8]) {
        let _ = bytes;
        todo!()
    }
    /// Whether the stream is outside every escape, CSI, OSC, DCS and string sequence.
    pub fn in_ground(&self) -> bool {
        todo!()
    }
    /// The length of the longest prefix of `bytes` after which the parser (fed from its
    /// current state) is in the ground state, or `None`. Does not change the state.
    pub fn ground_boundary(&self, bytes: &[u8]) -> Option<usize> {
        let _ = bytes;
        todo!()
    }
    pub fn modes(&self) -> DecModes {
        todo!()
    }
}
