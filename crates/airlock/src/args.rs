//! The command surface (CLI-CMD).

use std::ffi::OsString;
use std::path::PathBuf;

/// Every top-level command.
pub const COMMANDS: &[&str] = &[
    "run",
    "init",
    "sessions",
    "replay",
    "verify",
    "export",
    "trust",
    "secret",
    "guard",
    "policy",
    "doctor",
    "completions",
    "version",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunArgs {
    pub non_interactive: bool,
    pub unsafe_no_kernel_sandbox: bool,
    pub preset: Option<String>,
    pub quiet: bool,
    /// The agent command and its arguments, byte for byte.
    pub command: Vec<OsString>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InitArgs {
    pub preset: Option<String>,
    pub yes: bool,
    pub force: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportFormat {
    Jsonl,
    Md,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrustCmd {
    Install,
    Uninstall,
    Refresh,
    Rotate,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SecretCmd {
    Set { name: String, stdin: bool },
    Rm { name: String },
    List,
    ResetPlaceholders,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PolicyCmd {
    Explain { json: bool },
    Trust,
    Check,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shell {
    Bash,
    Zsh,
    Fish,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Cmd {
    Run(RunArgs),
    Init(InitArgs),
    Sessions {
        limit: Option<usize>,
        json: bool,
    },
    Replay {
        id: String,
        ty: Option<String>,
        denied: bool,
        since: Option<String>,
    },
    Verify {
        id: String,
    },
    Export {
        id: String,
        format: ExportFormat,
        redact_hosts: bool,
        force: bool,
        out: Option<PathBuf>,
    },
    Trust(TrustCmd),
    Secret(SecretCmd),
    GuardReview {
        id: Option<String>,
    },
    Policy(PolicyCmd),
    Doctor,
    Completions(Shell),
    Version,
    /// `--help` / `-h`: the usage text for the named command (empty for the top level).
    Help(String),
}

/// A usage error: print `message` and exit 2.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Usage {
    pub message: String,
}

/// Parse `argv` without the program name.
// @spec CLI-CMD-001, CLI-CMD-002, CLI-CMD-003
pub fn parse(argv: &[OsString]) -> Result<Cmd, Usage> {
    let _ = argv;
    todo!()
}
