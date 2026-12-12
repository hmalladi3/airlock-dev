//! Preset seed files and dirs, and Claude Code's config dir (CLI-PRE-003, CLI-PRE-005,
//! CLI-SEED).

use std::path::{Path, PathBuf};

use sandbox_core::policy::resolve::ResolveHooks;
use sandbox_core::policy::{EnvSnapshot, Platform};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SeedContent {
    Bytes(&'static [u8]),
    /// A copy of `source` (`~/`-relative, read without following symlinks), or `fallback`
    /// when it doesn't exist.
    CopyOf {
        source: &'static str,
        fallback: &'static [u8],
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeedFile {
    /// `~/`-relative.
    pub path: String,
    pub content: SeedContent,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Seeds {
    /// `~/`-relative, created in order.
    pub dirs: Vec<String>,
    pub files: Vec<SeedFile>,
}

/// The seeds a compiled-in preset declares (none for unknown names).
// @spec CLI-PRE-003, CLI-PRE-005
pub fn seeds_for(preset: &str, platform: Platform, env: &EnvSnapshot) -> Seeds {
    let _ = (preset, platform, env);
    todo!()
}

/// What the `claude-code` preset does about `CLAUDE_CONFIG_DIR`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClaudeConfig {
    /// The variable to set in the agent's environment, when the developer hasn't set it.
    pub set_env: Option<(String, String)>,
    /// The directory the preset grants write on.
    pub write_dir: PathBuf,
}

// @spec CLI-PRE-005
pub fn claude_config(home: &Path, env: &EnvSnapshot) -> ClaudeConfig {
    let _ = (home, env);
    todo!()
}

/// Check a declared seed path: under home, outside protected and persistence paths.
// @spec CLI-SEED-002
pub fn validate(path: &str, home: &Path, platform: Platform) -> Result<PathBuf, String> {
    let _ = (path, home, platform);
    todo!()
}

/// Create missing seed dirs (0700) and files (0600), exclusively, relative to directory handles,
/// never following symlinks and never modifying what exists. Returns what was created.
// @spec CLI-SEED-001
pub fn create(home: &Path, seeds: &Seeds, platform: Platform) -> Result<Vec<PathBuf>, String> {
    let _ = (home, seeds, platform);
    todo!()
}

/// POL's seeding hook: called with the presets applied by trusted sources, after the trust gate
/// and before canonicalization.
pub struct Seeder {
    pub home: PathBuf,
    pub platform: Platform,
    pub env: EnvSnapshot,
    pub created: Vec<PathBuf>,
    pub errors: Vec<String>,
}

impl ResolveHooks for Seeder {
    // @spec CLI-SEED-003
    fn seed(&mut self, applied_presets: &[String]) {
        let _ = applied_presets;
        todo!()
    }
}
