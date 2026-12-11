//! Prompt presentation: sanitizing, rendering, and key decoding (GATE-UI).

use std::net::IpAddr;

use crate::policy::LayerKind;

/// Escape control, bidi and zero-width characters as `\u{…}` and middle-truncate to `cap`
/// characters (GATE-UI-004).
// @spec GATE-UI-004
pub fn sanitize(s: &str, cap: usize) -> String {
    let _ = (s, cap);
    todo!()
}

pub const HOST_CAP: usize = 253;
pub const PATH_CAP: usize = 120;
pub const REASON_CAP: usize = 160;

/// `[builtin]`, `[preset]`, `[managed]`, `[user]` or `[project]` (GATE-UI-005).
// @spec GATE-UI-005
pub fn provenance_tag(layer: LayerKind) -> &'static str {
    let _ = layer;
    todo!()
}

/// What a prompt shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PromptView {
    pub sigil: String,
    pub process: Option<(String, i32)>,
    pub host: String,
    pub port: u16,
    /// Network-access prompts: `None`. Action prompts: the action details.
    pub action: Option<ActionView>,
    pub private_addr: Option<IpAddr>,
    /// Network-access reason, e.g. "domain not in allowlist", with its layer.
    pub reason: Option<(LayerKind, String)>,
    pub timeout_secs: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActionView {
    pub class: super::Class,
    pub method: String,
    pub path: String,
    /// (rule id, layer, reason).
    pub rules: Vec<(String, LayerKind, String)>,
}

/// The box text, one string per line (GATE-UI-002/003).
// @spec GATE-UI-002, GATE-UI-003
pub fn render(view: &PromptView) -> Vec<String> {
    let _ = view;
    todo!()
}

/// The mode preamble written before drawing (GATE-UI-001): save cursor, reset attributes,
/// disable mouse reporting and bracketed paste, show cursor.
pub fn preamble() -> Vec<u8> {
    todo!()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Char(char),
    Enter,
    Esc,
    CtrlC,
    CtrlZ,
    CtrlD,
}

/// Decodes developer input into single keypresses, discarding whole escape sequences (CSI,
/// SS3, OSC, DCS) and bracketed-paste content (GATE-UI-006).
#[derive(Default)]
pub struct KeyDecoder {
    _p: (),
}

impl KeyDecoder {
    // @spec GATE-UI-006
    pub fn feed(&mut self, bytes: &[u8]) -> Vec<Key> {
        let _ = bytes;
        todo!()
    }
}

/// The redraw nudge (GATE-UI-008): set the pty one column narrower, call `signal` (which sends
/// `SIGWINCH` to the agent's foreground process group), wait 50 ms, restore the size, signal
/// again.
// @spec GATE-UI-008
pub fn nudge(pty: std::os::fd::RawFd, signal: &dyn Fn()) -> std::io::Result<()> {
    let _ = (pty, signal);
    todo!()
}
