//! `airlock init` (CLI-INIT).

use std::path::PathBuf;

use sandbox_core::policy::{EnvSnapshot, Platform};

use crate::args::InitArgs;

/// What `init` sees of its surroundings.
pub struct InitEnv {
    pub project_root: PathBuf,
    pub home: PathBuf,
    pub config_dir: PathBuf,
    pub state_dir: PathBuf,
    pub cache_dir: PathBuf,
    pub platform: Platform,
    /// The directories of `PATH`, in order.
    pub path_dirs: Vec<PathBuf>,
    pub env: EnvSnapshot,
    pub interactive: bool,
}

/// The developer's answers.
pub trait Prompter {
    /// Pick one of `options`; `None` cancels.
    fn choose(&mut self, question: &str, options: &[String]) -> Option<usize>;
    fn confirm(&mut self, question: &str) -> bool;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InitOutcome {
    pub code: i32,
    /// Everything printed.
    pub output: String,
    pub written: bool,
}

/// The agent presets found on `PATH`, in `claude`, `codex`, `cursor-agent` order.
// @spec CLI-INIT-003
pub fn detect_agents(path_dirs: &[PathBuf]) -> Vec<&'static str> {
    let _ = path_dirs;
    todo!()
}

/// Toolchain presets for the marker files in the project root.
// @spec CLI-INIT-004
pub fn detect_toolchains(project_root: &std::path::Path) -> Vec<&'static str> {
    let _ = project_root;
    todo!()
}

// @spec CLI-INIT-001, CLI-INIT-002, CLI-INIT-003, CLI-INIT-005, CLI-INIT-006, CLI-INIT-007, CLI-INIT-008, CLI-INIT-009, CLI-INIT-010, CLI-INIT-011, CLI-INIT-012, CLI-INIT-013, CLI-INIT-014, CLI-INIT-015
pub fn run(args: &InitArgs, env: &InitEnv, prompter: &mut dyn Prompter) -> InitOutcome {
    let _ = (args, env, prompter);
    todo!()
}
