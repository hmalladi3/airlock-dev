//! Placeholders (CRED-PH): `<prefix>airlock_<name>_<22 base62>`, stable per (user, credential).

use std::path::Path;

/// The per-user placeholder key at `<state dir>/cred/placeholder.key`.
#[derive(Clone)]
pub struct PlaceholderKey([u8; 32]);

impl PlaceholderKey {
    pub fn from_bytes(b: [u8; 32]) -> PlaceholderKey {
        PlaceholderKey(b)
    }
    /// Load the key, creating it (256 random bits, mode 0600) when absent.
    // @spec CRED-PH-002
    pub fn load_or_create(state_dir: &Path) -> std::io::Result<PlaceholderKey> {
        let _ = state_dir;
        todo!()
    }
    /// Replace the key with a new random one (`airlock secret reset-placeholders`).
    // @spec CRED-PH-003
    pub fn reset(state_dir: &Path) -> std::io::Result<PlaceholderKey> {
        let _ = state_dir;
        todo!()
    }
    /// The placeholder for credential `name`.
    // @spec CRED-PH-001
    pub fn placeholder(&self, name: &str, prefix: &str) -> String {
        let _ = (&self.0, name, prefix);
        todo!()
    }
}
