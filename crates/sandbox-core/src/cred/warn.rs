//! Exposure warnings (CRED-WARN).

use std::path::{Path, PathBuf};

use super::Credential;
use crate::policy::{Platform, WarningsSection};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WarnKind {
    EnvCredential,
    AncestorEnv,
    AgentCredentialFiles,
}

/// One warning: the CLI text and what `sandbox.applied` records (names and paths only).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Warning {
    pub kind: WarnKind,
    pub text: String,
    pub credentials: Vec<String>,
    pub paths: Vec<PathBuf>,
}

/// Emits each warning at most once per session, honoring `[warnings]` (CRED-WARN-004).
pub struct Warner {
    _p: (),
}

impl Warner {
    // @spec CRED-WARN-004
    pub fn new(platform: Platform, flags: WarningsSection) -> Warner {
        let _ = (platform, flags);
        todo!()
    }
    /// After spawn: `env:` credentials on macOS (CRED-WARN-001).
    // @spec CRED-WARN-001
    pub fn env_credentials(&mut self, creds: &[Credential]) -> Vec<Warning> {
        let _ = creds;
        todo!()
    }
    /// After resolving a `file:`/`os-store:` credential on macOS: ancestor environments
    /// (CRED-WARN-002). `ancestors` are (pid, name, environment bytes) from the parent up.
    // @spec CRED-WARN-002
    pub fn ancestor_env(&mut self, credential: &str, value: &[u8], ancestors: &[(i32, String, Vec<u8>)]) -> Vec<Warning> {
        let _ = (credential, value, ancestors);
        todo!()
    }
    /// Agent credential files readable under the read grants (CRED-WARN-003).
    // @spec CRED-WARN-003
    pub fn agent_credential_files(&mut self, home: &Path, read_grants: &[PathBuf]) -> Vec<Warning> {
        let _ = (home, read_grants);
        todo!()
    }
}

/// airlock's ancestors from the parent up to launchd: (pid, name, environment block), as far
/// as readable. macOS only.
pub fn ancestor_environments() -> Vec<(i32, String, Vec<u8>)> {
    todo!()
}
