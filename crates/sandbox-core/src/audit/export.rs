//! Redacted export (AUD-EXPORT).

use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Jsonl,
    Markdown,
}

#[derive(Debug, Clone)]
pub struct ExportOptions {
    pub format: Format,
    pub redact_hosts: bool,
    pub force: bool,
    pub project_root: PathBuf,
    pub home: PathBuf,
    pub username: String,
    pub internal_domains: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExportError {
    /// The source is broken or unsealed and `--force` was not given (AUD-EXPORT-005).
    SourceNotIntact(String),
    Invalid(String),
}

pub fn export(log: &[u8], opts: &ExportOptions) -> Result<Vec<u8>, ExportError> {
    let _ = (log, opts);
    todo!("AUD-EXPORT-001")
}
