//! The resolution pipeline: trust gate, seed hook, canonicalization, restrictions, merge,
//! validation and `policy_hash` (POL-MERGE).

use std::path::PathBuf;

use super::{
    AuditSection, CredentialEntry, DomainPattern, GateEntry, LoadContext, PolicyError, PolicyLayer, PolicyProvider,
    Provenance, Rule, Unknown, WarningsSection,
};

/// Called between the trust gate and canonicalization (POL-TRUST-009, CLI-SEED-001).
pub trait ResolveHooks {
    /// Create seed files and dirs for the presets that will be applied.
    fn seed(&mut self, applied_presets: &[String]);
}

/// No-op hooks.
pub struct NoHooks;
impl ResolveHooks for NoHooks {
    fn seed(&mut self, _applied_presets: &[String]) {}
}

/// A filesystem grant after expansion and canonicalization.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PathRule {
    pub path: PathBuf,
    /// Literal expanded form, kept for protected and persistence paths (POL-PATH-005).
    pub literal: PathBuf,
    pub prov: Provenance,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ResolvedFs {
    pub read: Vec<PathRule>,
    pub write: Vec<PathRule>,
    pub deny: Vec<PathRule>,
    pub deny_write: Vec<PathRule>,
    /// Grants whose path did not exist at session start (POL-PATH-007).
    pub skipped: Vec<PathRule>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedNet {
    pub allow: Vec<Rule<DomainPattern>>,
    pub loopback_ports: Vec<Rule<u16>>,
    pub unix_sockets: Vec<PathRule>,
    pub unknown: Unknown,
}

/// The one immutable policy value a session uses.
#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedPolicy {
    pub filesystem: ResolvedFs,
    pub network: ResolvedNet,
    pub credentials: Vec<Rule<CredentialEntry>>,
    pub gates: Vec<Rule<GateEntry>>,
    pub prompt_timeout: Option<u32>,
    pub git_hosts: Vec<Rule<DomainPattern>>,
    pub protected_refs: Vec<Rule<String>>,
    pub guard_review_paths: Vec<Rule<String>>,
    pub env_pass: Vec<Rule<String>>,
    pub warnings: WarningsSection,
    pub shutdown_grace: Option<u32>,
    pub audit: AuditSection,
    pub posix_shm: bool,
    /// Presets applied, in order.
    pub presets: Vec<String>,
    pub provider_ids: Vec<String>,
    pub policy_hash: [u8; 32],
}

/// Resolves policy from an ordered provider list (POL-PROV-001).
pub struct Resolver {
    pub providers: Vec<Box<dyn PolicyProvider>>,
}

impl Resolver {
    /// The default provider list (POL-PROV-002): builtin, managed (only when the user config
    /// configures it), user file, project file. Reads the user config to find `[managed]`.
    pub fn default_providers(
        ctx: &LoadContext,
        reviewer: Box<dyn super::trust::Reviewer + Send>,
    ) -> Result<Vec<Box<dyn PolicyProvider>>, PolicyError> {
        let _ = (ctx, reviewer);
        todo!("POL-PROV-002")
    }

    pub fn resolve(&self, ctx: &LoadContext, hooks: &mut dyn ResolveHooks) -> Result<ResolvedPolicy, PolicyError> {
        let _ = (ctx, hooks);
        todo!("POL-PROV-001")
    }
}

/// Resolution after the trust gate and seed hook: token expansion, canonicalization,
/// project-layer path restrictions, merge, validation and `policy_hash` (POL-MERGE-001 to 011).
/// `layers` must be in provider order; each layer's `kind` must be set.
pub fn merge_layers(layers: &[PolicyLayer], ctx: &LoadContext) -> Result<ResolvedPolicy, PolicyError> {
    let _ = (layers, ctx);
    todo!("POL-MERGE-001")
}
