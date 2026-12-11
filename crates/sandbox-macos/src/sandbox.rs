//! The macOS [`ChildSandbox`]: applies prepared bytecode with `sandbox_apply`, or profile text
//! with `sandbox_init` when the private API is missing (MAC-CACHE-003, MAC-CACHE-004).

use std::os::fd::RawFd;

use sandbox_core::proc::Pid;
use sandbox_core::proc::spawn::ChildSandbox;

use crate::cache::{Backend, Prepared};

pub struct MacSandbox {
    pub prepared: Prepared,
    pub backend: Backend,
}

impl MacSandbox {
    pub fn new(prepared: Prepared, backend: Backend) -> MacSandbox {
        MacSandbox { prepared, backend }
    }
}

impl ChildSandbox for MacSandbox {
    // @spec MAC-CACHE-003
    fn apply_in_child(&self, _handshake: RawFd) -> Result<(), i32> {
        todo!()
    }
    fn after_fork(&mut self, _handshake: RawFd, _child: Pid) -> std::io::Result<()> {
        Ok(())
    }
}
