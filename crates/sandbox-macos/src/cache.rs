//! Compiling and caching profiles (MAC-CACHE).

use std::path::{Path, PathBuf};

use sandbox_core::spec::SandboxError;

/// How profiles are compiled and applied. [`Backend::system`] resolves the private
/// `sandbox_compile_string`/`sandbox_apply` with `dlsym`; tests substitute others.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Backend {
    /// The private compile/apply API, when present; otherwise [`Backend::PublicOnly`].
    System,
    /// Behave as if the private API were missing: `sandbox_init` with text in the child.
    PublicOnly,
    /// Every method fails (tests MAC-CACHE-005).
    Broken,
}

impl Backend {
    /// Whether the private compile/apply API resolved.
    pub fn has_private_api(self) -> bool {
        todo!()
    }
}

/// What the child applies.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Prepared {
    /// Compiled bytecode for `sandbox_apply`.
    Bytecode { bytes: Vec<u8>, from_cache: bool },
    /// Profile text for `sandbox_init` (no private API).
    Text(std::ffi::CString),
}

/// The cache entry path for a profile (MAC-CACHE-001).
pub fn cache_path(state_dir: &Path, policy_hash: &[u8; 32], slot: u32, os_build: &str) -> PathBuf {
    let _ = (state_dir, policy_hash, slot, os_build);
    todo!()
}

/// Look up or compile `profile`. `slot` is `None` for the uncached fallback (MAC-SLOT-004).
/// Returns the prepared artifact and any warnings.
// @spec MAC-CACHE-001, MAC-CACHE-002, MAC-CACHE-004, MAC-CACHE-005
pub fn prepare(
    backend: Backend,
    state_dir: &Path,
    policy_hash: &[u8; 32],
    slot: Option<u32>,
    os_build: &str,
    profile: &str,
) -> Result<(Prepared, Vec<String>), SandboxError> {
    let _ = (backend, state_dir, policy_hash, slot, os_build, profile);
    todo!()
}

/// Compile `profile` with the private API (no cache).
pub fn compile(backend: Backend, profile: &str) -> Result<Vec<u8>, SandboxError> {
    let _ = (backend, profile);
    todo!()
}

/// Drop a cache entry whose bytecode failed to apply, recompile, store and return the new
/// bytecode (MAC-CACHE-002).
// @spec MAC-CACHE-002
pub fn recompile_after_apply_failure(
    backend: Backend,
    state_dir: &Path,
    policy_hash: &[u8; 32],
    slot: u32,
    os_build: &str,
    profile: &str,
) -> Result<Prepared, SandboxError> {
    let _ = (backend, state_dir, policy_hash, slot, os_build, profile);
    todo!()
}
