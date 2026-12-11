//! The credential broker (CRED): the credential model, the agent's credential environment,
//! placeholders, sources, the foreign-credential check, substitution and injection, response
//! scrubbing, and exposure warnings.

pub mod broker;
pub mod env;
pub mod placeholder;
pub mod scrub;
pub mod source;
pub mod warn;

use std::path::PathBuf;

use crate::policy::{DomainPattern, Provenance, ResolvedPolicy};

/// How a real value is put into a request header.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Inject {
    /// `<header>: Bearer <secret>`, `token <secret>` or `<secret>`.
    Header { name: String, scheme: HeaderScheme },
    /// `Authorization: Basic b64(<user>:<secret>)`.
    Basic { user: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeaderScheme {
    Bearer,
    Token,
    Raw,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Destination {
    pub host: DomainPattern,
    /// The destination's own `inject`, else the credential-level one.
    pub inject: Option<Inject>,
    pub git_inject: Option<Inject>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    /// `env:<NAME>`; catalog entries may list fallbacks (`GITHUB_TOKEN`, else `GH_TOKEN`).
    Env(Vec<String>),
    File(PathBuf),
    OsStore { service: String, account: String },
}

/// An active credential, interpreted from a resolved `[[credentials]]` entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Credential {
    pub name: String,
    pub source: Source,
    pub placeholder_env: Vec<String>,
    pub prefix: String,
    pub destinations: Vec<Destination>,
    pub prov: Provenance,
}

impl Credential {
    /// The destination matching `host:port`, if any.
    pub fn destination_for(&self, host: &str, port: u16) -> Option<&Destination> {
        self.destinations.iter().find(|d| d.host.matches(host, port))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CredError {
    pub spec: &'static str,
    pub message: String,
}

impl std::fmt::Display for CredError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} ({})", self.message, self.spec)
    }
}

impl std::error::Error for CredError {}

/// Interpret the resolved policy's `[[credentials]]` entries.
// @spec CRED-MOD-001, CRED-MOD-003
pub fn credentials(policy: &ResolvedPolicy) -> Result<Vec<Credential>, CredError> {
    let _ = policy;
    todo!()
}

/// Every credential destination host with its credential name, in policy order: the implicit
/// `network.allow` entries (CRED-MOD-002).
// @spec CRED-MOD-002
pub fn implicit_allows(creds: &[Credential]) -> Vec<(String, DomainPattern)> {
    let _ = creds;
    todo!()
}

/// The startup-line fragment, e.g.
/// `airlock: credentials: github → github.com, api.github.com`.
pub fn startup_line(creds: &[Credential]) -> Option<String> {
    let _ = creds;
    todo!()
}

/// Whether `path`/`query` make a git smart-HTTP request.
pub fn is_git_smart_http(path: &str, query: Option<&str>) -> bool {
    let _ = (path, query);
    todo!()
}

/// The code-and-package hosts (EGR), auth-guarded even with no credential bound.
pub const CODE_AND_PACKAGE_HOSTS: [&str; 6] = ["github.com", "gitlab.com", "bitbucket.org", "registry.npmjs.org", "upload.pypi.org", "crates.io"];
