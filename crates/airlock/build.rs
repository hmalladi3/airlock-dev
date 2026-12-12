//! Records the target triple and the git commit for `airlock version` (CLI-CMD-005).
//! Reads `.git` files directly; runs no commands and downloads nothing (REL-DEP-003).

use std::path::Path;

fn main() {
    println!(
        "cargo:rustc-env=BUILD_TARGET={}",
        std::env::var("TARGET").unwrap_or_default()
    );
    println!("cargo:rerun-if-env-changed=RELEASE_SIGNED");
    let git = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.git");
    let commit = commit(&git).unwrap_or_else(|| "unknown".into());
    println!("cargo:rustc-env=BUILD_GIT_COMMIT={commit}");
    println!("cargo:rerun-if-changed={}", git.join("HEAD").display());
}

fn commit(git: &Path) -> Option<String> {
    let head = std::fs::read_to_string(git.join("HEAD")).ok()?;
    let head = head.trim();
    let Some(r) = head.strip_prefix("ref: ") else {
        return Some(head.chars().take(12).collect());
    };
    println!("cargo:rerun-if-changed={}", git.join(r).display());
    let full = std::fs::read_to_string(git.join(r)).ok().or_else(|| {
        let packed = std::fs::read_to_string(git.join("packed-refs")).ok()?;
        packed
            .lines()
            .find(|l| l.ends_with(r))
            .map(|l| l.split(' ').next().unwrap_or("").to_string())
    })?;
    Some(full.trim().chars().take(12).collect())
}
