//! Release and CI checks (REL). Run as `cargo xtask <command>`.

pub mod bench;
pub mod compat;
pub mod size;
pub mod specs;

/// `spec-check`, `size-check <file>…`, `bench-check <results.json> [--relax N]`,
/// `compat-report <results-dir> <out.md>`. Returns the exit code.
pub fn run(args: &[String]) -> i32 {
    let _ = args;
    todo!()
}
