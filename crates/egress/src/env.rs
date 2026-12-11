//! The agent's proxy and trust environment (EGR-ENV).

use std::path::Path;

use sandbox_core::policy::EnvSnapshot;

pub const LOOPBACK_NO_PROXY: &str = "localhost,127.0.0.1,::1";

pub fn proxy_url(token: &str, port: u16) -> String {
    format!("http://airlock:{token}@127.0.0.1:{port}")
}

/// Variables to set (`Some`) or remove (`None`). `git_config` are extra `GIT_CONFIG_*`
/// entries (the SSH rewrites), appended after `http.proxy`.
// @spec EGR-ENV-001, EGR-ENV-002, EGR-ENV-003, EGR-ENV-004, EGR-ENV-005
pub fn agent_env(token: &str, port: u16, trust_dir: &Path, inherited: &EnvSnapshot, git_config: &[(String, String)]) -> Vec<(String, Option<String>)> {
    let _ = (token, port, trust_dir, inherited, git_config);
    todo!()
}
