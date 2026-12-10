//! The file-backed providers: user config (layer 3) and project file (layer 4).

use std::sync::Mutex;

use super::trust::{Reviewer, TrustStore};
use super::{LoadContext, PolicyError, PolicyLayer, PolicyProvider, TrustClass};

/// `<config dir>/config.toml`.
#[derive(Debug, Default)]
pub struct UserFileProvider;

impl PolicyProvider for UserFileProvider {
    fn id(&self) -> &str {
        "user-file"
    }
    fn trust(&self) -> TrustClass {
        TrustClass::Trusted
    }
    fn load(&self, ctx: &LoadContext) -> Result<Vec<PolicyLayer>, PolicyError> {
        let _ = ctx;
        todo!("POL-PROV-002")
    }
}

/// `airlock.toml` at the project root, behind the trust gate (POL-TRUST).
pub struct ProjectFileProvider {
    pub store: TrustStore,
    pub reviewer: Mutex<Box<dyn Reviewer + Send>>,
}

impl PolicyProvider for ProjectFileProvider {
    fn id(&self) -> &str {
        "project-file"
    }
    fn trust(&self) -> TrustClass {
        TrustClass::Untrusted
    }
    fn load(&self, ctx: &LoadContext) -> Result<Vec<PolicyLayer>, PolicyError> {
        let _ = ctx;
        todo!("POL-TRUST-004")
    }
}
