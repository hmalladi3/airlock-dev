//! Session slots (MAC-SLOT): 16 per user, each with a stable proxy port, temp dir and marker.

use std::fs::File;
use std::path::{Path, PathBuf};

pub const SLOTS: u32 = 16;
pub const PORT_RANGE: std::ops::RangeInclusive<u16> = 49152..=65535;

/// A claimed slot. The lock is held until this value is dropped.
#[derive(Debug)]
pub struct Slot {
    pub index: u32,
    pub proxy_port: u16,
    pub tmp_dir: PathBuf,
    /// `/.airlock-slot-<uid>-<k>-<install-nonce>`: never exists; its read rule identifies
    /// processes in this slot's sandbox.
    pub marker: PathBuf,
    _lock: File,
}

/// The outcome of claiming: a slot, or the uncached fallback.
#[derive(Debug)]
pub enum Claim {
    Slot(Slot),
    /// No slot could be claimed (MAC-SLOT-004).
    Fallback { proxy_port: u16, tmp_dir: PathBuf, marker: PathBuf, warning: String },
}

impl Claim {
    pub fn proxy_port(&self) -> u16 {
        todo!()
    }
    pub fn tmp_dir(&self) -> &Path {
        todo!()
    }
    pub fn marker(&self) -> &Path {
        todo!()
    }
    /// The slot index, `None` for the fallback.
    pub fn index(&self) -> Option<u32> {
        todo!()
    }
    /// `TMPDIR` for the agent (MAC-SLOT-003).
    pub fn env(&self) -> Vec<(String, String)> {
        todo!()
    }
}

/// Claim the lowest-numbered slot whose lock can be taken and whose port `can_bind` accepts.
/// `install_nonce` is a per-install random value persisted by the caller.
// @spec MAC-SLOT-001, MAC-SLOT-002, MAC-SLOT-003, MAC-SLOT-004
pub fn claim(state_dir: &Path, uid: u32, install_nonce: &str, can_bind: &dyn Fn(u16) -> bool) -> std::io::Result<Claim> {
    let _ = (state_dir, uid, install_nonce, can_bind);
    todo!()
}
