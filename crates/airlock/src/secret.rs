//! `airlock secret` (CLI-SEC).

use std::path::PathBuf;

/// The OS secret store holding `os-store:airlock/<name>` items.
pub trait SecretStore {
    /// `Err` names the missing service when no provider is available.
    fn available(&self) -> Result<(), String>;
    fn set(&self, name: &str, value: &[u8]) -> Result<(), String>;
    fn rm(&self, name: &str) -> Result<(), String>;
}

/// Where the value comes from.
pub trait SecretInput {
    /// From the terminal with echo disabled.
    fn read_hidden(&mut self, prompt: &str) -> std::io::Result<Vec<u8>>;
    fn read_stdin(&mut self) -> std::io::Result<Vec<u8>>;
}

pub struct SecretEnv<'a> {
    pub config_dir: PathBuf,
    pub state_dir: PathBuf,
    pub store: &'a dyn SecretStore,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outcome {
    pub code: i32,
    pub output: String,
}

/// macOS: the `security` argv storing the item, with the access list trusting `binary`'s
/// designated requirement.
// @spec CLI-SEC-002
pub fn keychain_add_argv(name: &str, binary: &std::path::Path) -> Vec<String> {
    let _ = (name, binary);
    todo!()
}

/// Linux: the Secret Service attributes of the item.
// @spec CLI-SEC-003
pub fn secret_service_attributes(name: &str) -> Vec<(String, String)> {
    let _ = name;
    todo!()
}

/// The message when no Secret Service provider is available.
// @spec CLI-SEC-003
pub fn no_secret_service() -> String {
    todo!()
}

// @spec CLI-SEC-001, CLI-SEC-004, CLI-SEC-005
pub fn set(name: &str, stdin: bool, input: &mut dyn SecretInput, env: &SecretEnv) -> Outcome {
    let _ = (name, stdin, input, env);
    todo!()
}

// @spec CLI-SEC-006
pub fn rm(name: &str, env: &SecretEnv) -> Outcome {
    let _ = (name, env);
    todo!()
}

// @spec CLI-SEC-007
pub fn list(env: &SecretEnv) -> Outcome {
    let _ = env;
    todo!()
}

// @spec CLI-SEC-008
pub fn reset_placeholders(env: &SecretEnv) -> Outcome {
    let _ = env;
    todo!()
}
