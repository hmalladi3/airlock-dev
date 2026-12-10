//! The built-in base layer, compiled-in presets and the credential catalog (POL-PROV, POL-PROT).

use super::{EnvSnapshot, LoadContext, Locations, Platform, PolicyError, PolicyLayer, PolicyProvider, TrustClass};

/// Names of every compiled-in preset.
pub const PRESET_NAMES: &[&str] = &["claude-code", "codex", "cursor-agent", "rust", "node", "python", "go"];

/// The TOML source of a compiled-in preset.
pub fn preset_source(name: &str) -> Option<&'static str> {
    let _ = name;
    todo!("POL-FILE-007")
}

/// Protected (`deny`) paths of the built-in base layer, unexpanded (POL-PROT-001), for `platform`.
pub fn protected_paths(platform: Platform) -> Vec<String> {
    let _ = platform;
    todo!("POL-PROT-001")
}

/// Persistence (`deny_write`) paths of the built-in base layer, unexpanded (POL-PROT-003).
pub fn persistence_paths(platform: Platform) -> Vec<String> {
    let _ = platform;
    todo!("POL-PROT-003")
}

/// Build the base layer: base grants, protected and persistence paths including the resolved
/// airlock dirs (POL-PROT-002, POL-PROT-004), the active catalog entries (POL-PROV-007) and the
/// preset hint as an implicit `extends` (POL-PROV-005).
pub fn base_layer(loc: &Locations, platform: Platform, launch_env: &EnvSnapshot, preset_hint: Option<&str>) -> Result<PolicyLayer, PolicyError> {
    let _ = (loc, platform, launch_env, preset_hint);
    todo!("POL-PROV-007")
}

/// Provider for the base layer and presets (layers 0 and 1).
#[derive(Debug, Default)]
pub struct BuiltinProvider;

impl PolicyProvider for BuiltinProvider {
    fn id(&self) -> &str {
        "builtin"
    }
    fn trust(&self) -> TrustClass {
        TrustClass::Trusted
    }
    fn load(&self, ctx: &LoadContext) -> Result<Vec<PolicyLayer>, PolicyError> {
        let _ = ctx;
        todo!("POL-PROV-002")
    }
}
