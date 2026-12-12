//! User settings the CLI passes on (CLI-SET-001).

use std::time::Duration;

use sandbox_core::audit::store::Retention;
use sandbox_core::policy::AuditSection;

#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    pub shutdown_grace: Duration,
    pub retention: Retention,
    pub internal_domains: Vec<String>,
}

// @spec CLI-SET-001
pub fn derive(shutdown_grace: Option<u32>, audit: &AuditSection) -> Settings {
    let _ = (shutdown_grace, audit);
    todo!()
}
