//! The macOS [`ChildSandbox`]: applies prepared bytecode with `sandbox_apply`, or profile text
//! with `sandbox_init` when the private API is missing (MAC-CACHE-003, MAC-CACHE-004).

use std::ffi::c_char;
use std::os::fd::RawFd;

use sandbox_core::proc::Pid;
use sandbox_core::proc::spawn::ChildSandbox;

use crate::cache::{Backend, Prepared, SbProfile, private_api};

unsafe extern "C" {
    fn sandbox_init(profile: *const c_char, flags: u64, errorbuf: *mut *mut c_char) -> i32;
}

pub struct MacSandbox {
    pub prepared: Prepared,
    pub backend: Backend,
    apply: Option<unsafe extern "C" fn(*const SbProfile) -> i32>,
}

impl MacSandbox {
    pub fn new(prepared: Prepared, backend: Backend) -> MacSandbox {
        // Resolved here, before fork: the child calls through the pointer only.
        let apply = if backend == Backend::System {
            private_api().map(|a| a.apply)
        } else {
            None
        };
        MacSandbox {
            prepared,
            backend,
            apply,
        }
    }
}

impl ChildSandbox for MacSandbox {
    // @spec MAC-CACHE-003
    fn apply_in_child(&self, _handshake: RawFd) -> Result<(), i32> {
        match &self.prepared {
            Prepared::Bytecode { bytes, .. } => {
                let apply = self.apply.ok_or(libc::ENOSYS)?;
                let p = SbProfile {
                    ty: 0,
                    reserved: 0,
                    bytecode: bytes.as_ptr().cast(),
                    len: bytes.len(),
                };
                if unsafe { apply(&p) } != 0 {
                    return Err(libc::EINVAL);
                }
                Ok(())
            }
            Prepared::Text(text) => {
                let mut err: *mut c_char = std::ptr::null_mut();
                if unsafe { sandbox_init(text.as_ptr(), 0, &mut err) } != 0 {
                    return Err(libc::EINVAL);
                }
                Ok(())
            }
        }
    }
    fn after_fork(&mut self, _handshake: RawFd, _child: Pid) -> std::io::Result<()> {
        Ok(())
    }
}
