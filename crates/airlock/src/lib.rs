//! airlock's command-line interface: the command surface, session orchestration, terminal
//! output, presets' seeds, `init`, `secret` and the read-only commands (CLI).
//!
//! Every command is a thin call into `sandbox-core` or a component crate; this crate holds no
//! enforcement or decision logic.

pub mod args;
pub mod cmds;
pub mod exit;
pub mod hint;
pub mod init;
pub mod interactive;
pub mod nest;
pub mod output;
pub mod run;
pub mod secret;
pub mod seed;
pub mod settings;
pub mod version;

/// Entry point used by `main`: parse `argv`, run the command, and return the exit code.
pub fn main_entry(argv: Vec<std::ffi::OsString>) -> i32 {
    let _ = argv;
    todo!()
}
