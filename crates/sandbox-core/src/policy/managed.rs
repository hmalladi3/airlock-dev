//! Signed managed policy (POL-MGD).

use std::path::PathBuf;

use super::{LoadContext, PolicyError, PolicyLayer, PolicyProvider, TrustClass};

/// Loads a minisign-signed bundle configured by the user layer's `[managed]` table.
#[derive(Debug, Clone)]
pub struct SignedFileProvider {
    pub path: PathBuf,
    /// minisign public key, base64 (`RW…`).
    pub pubkey: String,
    /// Where the highest accepted `bundle_version` per key is recorded (POL-MGD-004).
    pub state_dir: PathBuf,
    /// Write grants of the other layers, for POL-MGD-005.
    pub write_grants: Vec<PathBuf>,
}

impl PolicyProvider for SignedFileProvider {
    fn id(&self) -> &str {
        "managed"
    }
    fn trust(&self) -> TrustClass {
        TrustClass::Trusted
    }
    fn load(&self, ctx: &LoadContext) -> Result<Vec<PolicyLayer>, PolicyError> {
        let _ = ctx;
        todo!("POL-MGD-001")
    }
}
