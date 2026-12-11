//! Trust files in `<cache dir>/trust/` (EGR-TRUST).

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use sandbox_core::policy::EnvSnapshot;

pub const BUNDLE: &str = "bundle.pem";
pub const EXTRA: &str = "extra.pem";
pub const CA_FILE: &str = "airlock-ca.pem";
pub const KEY_FILE: &str = "cache-key";
pub const MAX_FILE: u64 = 4 * 1024 * 1024;

/// Linux system bundles, first existing wins.
pub const LINUX_BUNDLES: &[&str] = &["/etc/ssl/certs/ca-certificates.crt", "/etc/pki/tls/certs/ca-bundle.crt", "/etc/ssl/ca-bundle.pem", "/etc/ssl/cert.pem"];

/// The inherited variables naming CA files.
pub const CA_FILE_VARS: &[&str] = &["SSL_CERT_FILE", "NODE_EXTRA_CA_CERTS", "REQUESTS_CA_BUNDLE", "CURL_CA_BUNDLE", "PIP_CERT", "GIT_SSL_CAINFO", "CARGO_HTTP_CAINFO", "AWS_CA_BUNDLE"];

/// The certificate DER blocks in PEM text; other block types are skipped.
pub fn pem_certs(bytes: &[u8]) -> Vec<Vec<u8>> {
    let _ = bytes;
    todo!()
}

/// The files the inherited CA variables name, plus `*.pem`, `*.crt` and `*.0` in `SSL_CERT_DIR`.
// @spec EGR-TRUST-003
pub fn inherited_sources(env: &EnvSnapshot) -> Vec<PathBuf> {
    let _ = env;
    todo!()
}

/// Read the certificates of every source, at most 4 MiB each; one notice per unreadable or
/// oversized file.
// @spec EGR-TRUST-003
pub fn collect_inherited(sources: &[PathBuf], notice: &mut dyn FnMut(String)) -> Vec<Vec<u8>> {
    let _ = (sources, notice);
    todo!()
}

/// The first existing Linux system bundle among `candidates`.
// @spec EGR-TRUST-004
pub fn linux_bundle(candidates: &[&Path]) -> Option<PathBuf> {
    let _ = candidates;
    todo!()
}

/// The platform roots: the Linux system bundle, or on macOS the System Roots anchors plus
/// admin/user-domain SSL trust roots, without distrusted certificates.
// @spec EGR-TRUST-004
pub fn platform_roots() -> Vec<Vec<u8>> {
    todo!()
}

/// The three files' PEM text: (bundle, extra, ca). Deduplicated by hash, ordered inherited,
/// platform, airlock CA.
// @spec EGR-TRUST-001, EGR-TRUST-005
pub fn render(inherited: &[Vec<u8>], platform: &[Vec<u8>], ca: &[u8]) -> (String, String, String) {
    let _ = (inherited, platform, ca);
    todo!()
}

/// Write `bytes` to `dir/name` through an exclusive no-follow temp file, mode 0644, fsync, rename.
// @spec EGR-TRUST-002
pub fn write_atomic(dir: &Path, name: &str, bytes: &[u8]) -> std::io::Result<()> {
    let _ = (dir, name, bytes);
    todo!()
}

/// The rebuild cache key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CacheKey(pub String);

impl CacheKey {
    // @spec EGR-TRUST-006
    pub fn compute(sources: &[PathBuf], system_bundle: Option<&Path>, ca_fingerprint: &str, now: SystemTime) -> CacheKey {
        let _ = (sources, system_bundle, ca_fingerprint, now);
        todo!()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Startup {
    UpToDate,
    /// Use the existing files; rebuild in the background.
    RebuildInBackground,
    /// Rebuild before spawning the agent.
    RebuildNow,
}

// @spec EGR-TRUST-006
pub fn startup(trust_dir: &Path, key: &CacheKey, ca_fingerprint: &str) -> Startup {
    let _ = (trust_dir, key, ca_fingerprint);
    todo!()
}

/// Rebuild the trust dir and store `key` (session start, `trust refresh`, `trust rotate`).
// @spec EGR-TRUST-001, EGR-TRUST-007
pub fn rebuild(trust_dir: &Path, inherited: &[Vec<u8>], platform: &[Vec<u8>], ca: &[u8], key: &CacheKey) -> std::io::Result<()> {
    let _ = (trust_dir, inherited, platform, ca, key);
    todo!()
}
