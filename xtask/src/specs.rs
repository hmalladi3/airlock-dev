//! EARS citation check (REL-CI-002).

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Problem {
    /// Code or a test cites an ID that no spec defines: (file, line, id).
    UnknownId(String, usize, String),
    /// A spec marked `[x]` has no test citing it.
    Untested(String),
}

/// Whether `t` looks like an EARS ID: upper-case segments joined by `-`, ending in digits.
fn is_id(t: &str) -> bool {
    let parts: Vec<&str> = t.split('-').collect();
    parts.len() >= 2
        && parts
            .last()
            .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
        && parts[..parts.len() - 1].iter().all(|p| {
            !p.is_empty()
                && p.as_bytes()[0].is_ascii_uppercase()
                && p.bytes()
                    .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
        })
}

/// The spec IDs defined in `docs/specs/*.md`, with their marker (`x`, ` `, `D`).
fn defined(repo: &Path) -> BTreeMap<String, char> {
    let mut out = BTreeMap::new();
    let Ok(rd) = std::fs::read_dir(repo.join("docs/specs")) else {
        return out;
    };
    for e in rd.flatten() {
        let p = e.path();
        if p.extension().is_none_or(|x| x != "md") {
            continue;
        }
        let text = std::fs::read_to_string(&p).unwrap_or_default();
        for l in text.lines() {
            let t = l.trim_start();
            let Some(rest) = t.strip_prefix("- [") else {
                continue;
            };
            let mut ch = rest.chars();
            let (Some(mark), Some(']')) = (ch.next(), ch.next()) else {
                continue;
            };
            let rest = ch.as_str().trim_start();
            let Some(rest) = rest.strip_prefix("**") else {
                continue;
            };
            let Some(end) = rest.find("**") else { continue };
            let id = &rest[..end];
            if is_id(id) {
                out.insert(id.to_string(), mark);
            }
        }
    }
    out
}

fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    for e in rd.flatten() {
        let p = e.path();
        let name = e.file_name();
        if name == "target" || name.to_string_lossy().starts_with('.') {
            continue;
        }
        if p.is_dir() {
            walk(&p, out);
        } else if p.extension().is_some_and(|x| x == "rs" || x == "sh") {
            out.push(p);
        }
    }
}

/// `@spec` citations on comment lines: (line number, id).
fn citations(text: &str) -> Vec<(usize, String)> {
    let mut out = vec![];
    for (i, l) in text.lines().enumerate() {
        let t = l.trim_start();
        if !(t.starts_with("//") || t.starts_with('#')) {
            continue;
        }
        let Some(at) = t.find("@spec") else { continue };
        for tok in t[at + 5..].split(|c: char| c == ',' || c.is_whitespace()) {
            let tok = tok.trim_matches(|c: char| !(c.is_ascii_alphanumeric() || c == '-'));
            if is_id(tok) {
                out.push((i + 1, tok.to_string()));
            }
        }
    }
    out
}

/// A test file: under a `tests/` directory.
fn is_test(rel: &Path) -> bool {
    rel.components().any(|c| c.as_os_str() == "tests")
}

/// Scan `docs/specs/*.md` and the `@spec` annotations under `crates/` and `xtask/`.
// @spec REL-CI-002
pub fn check(repo: &Path) -> Vec<Problem> {
    let specs = defined(repo);
    let mut files = vec![];
    walk(&repo.join("crates"), &mut files);
    walk(&repo.join("xtask"), &mut files);
    files.sort();
    let mut problems = vec![];
    let mut tested: BTreeSet<String> = BTreeSet::new();
    for f in &files {
        let rel = f.strip_prefix(repo).unwrap_or(f);
        let text = std::fs::read_to_string(f).unwrap_or_default();
        for (line, id) in citations(&text) {
            if !specs.contains_key(&id) {
                problems.push(Problem::UnknownId(
                    rel.to_string_lossy().into_owned(),
                    line,
                    id,
                ));
            } else if is_test(rel) {
                tested.insert(id);
            }
        }
    }
    for (id, mark) in &specs {
        if *mark == 'x' && !tested.contains(id) {
            problems.push(Problem::Untested(id.clone()));
        }
    }
    problems
}
