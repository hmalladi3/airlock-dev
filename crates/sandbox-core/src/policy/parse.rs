//! Policy file syntax (POL-FILE) and the per-layer shape and restriction rules.

use super::{LayerKind, PolicyError, PolicyLayer, Source};

/// Maximum size of any policy file (POL-FILE-002).
pub const MAX_POLICY_BYTES: usize = 256 * 1024;

/// Parse and validate one policy file as a layer of `kind`. Applies the syntax rules (POL-FILE),
/// the domain and socket grammar (POL-NET), the project-layer restrictions (POL-PROJ) and the
/// managed-bundle shape (POL-MGD-006). Paths stay unexpanded.
pub fn parse_layer(bytes: &[u8], kind: LayerKind, source: Source) -> Result<PolicyLayer, PolicyError> {
    let _ = (bytes, kind, source);
    todo!("POL-FILE-001")
}
