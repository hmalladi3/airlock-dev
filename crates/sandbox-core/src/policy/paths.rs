//! Path grammar, canonicalization and component-wise comparison (POL-PATH).

use std::ffi::OsStr;
use std::fs;
use std::path::{Component, Path, PathBuf};

use unicode_normalization::UnicodeNormalization;

use super::PolicyError;

/// Values for the path tokens (POL-PATH-001).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tokens {
    pub home: PathBuf,
    pub project: PathBuf,
    pub tmp: PathBuf,
    pub cache_home: PathBuf,
    pub data_home: PathBuf,
}

fn bad(raw: &str, why: &str) -> PolicyError {
    PolicyError {
        spec: "POL-PATH-002",
        file: None,
        line: None,
        col: None,
        message: format!("invalid path {raw:?}: {why}"),
    }
}

/// Expand `~`, `{home}`, `{project}`, `{tmp}`, `{cache_home}` and `{data_home}`, then check the result is absolute with no
/// empty or `..` components (POL-PATH-001, POL-PATH-002). Never expands environment variables.
// @spec POL-PATH-001, POL-PATH-002
pub fn expand(raw: &str, tokens: &Tokens) -> Result<PathBuf, PolicyError> {
    let text: String = if let Some(rest) = raw.strip_prefix('~') {
        if !(rest.is_empty() || rest.starts_with('/')) {
            return Err(bad(raw, "`~` must stand alone or be followed by `/`"));
        }
        format!("{}{rest}", tokens.home.to_string_lossy())
    } else if raw.starts_with('{') {
        let known = [
            ("{home}", &tokens.home),
            ("{project}", &tokens.project),
            ("{tmp}", &tokens.tmp),
            ("{cache_home}", &tokens.cache_home),
            ("{data_home}", &tokens.data_home),
        ];
        match known.iter().find(|(t, _)| raw.starts_with(t)) {
            Some((t, v)) => format!("{}{}", v.to_string_lossy(), &raw[t.len()..]),
            None => {
                return Err(bad(
                    raw,
                    "unknown token; only {home}, {project}, {tmp}, {cache_home} and {data_home} exist",
                ));
            }
        }
    } else {
        raw.to_string()
    };
    if !text.starts_with('/') {
        return Err(bad(raw, "the path must be absolute"));
    }
    let body = text.strip_prefix('/').unwrap();
    let body = body.strip_suffix('/').unwrap_or(body);
    let mut out = PathBuf::from("/");
    if body.is_empty() {
        return Ok(out);
    }
    for part in body.split('/') {
        match part {
            "" => return Err(bad(raw, "empty path component")),
            "." | ".." => return Err(bad(raw, "`.` and `..` components are not allowed")),
            p => out.push(p),
        }
    }
    Ok(out)
}

/// Resolve symlinks in the longest existing prefix and append the rest literally (POL-PATH-003).
// @spec POL-PATH-003
pub fn canonicalize(path: &Path) -> PathBuf {
    resolve(path, 0)
}

fn resolve(path: &Path, depth: u32) -> PathBuf {
    let mut cur = PathBuf::from("/");
    let mut comps = path.components().peekable();
    while let Some(c) = comps.next() {
        match c {
            Component::RootDir | Component::Prefix(_) | Component::CurDir => {}
            Component::ParentDir => {
                cur.pop();
            }
            Component::Normal(name) => {
                let next = cur.join(name);
                match fs::symlink_metadata(&next) {
                    Ok(m) if m.file_type().is_symlink() && depth < 40 => match fs::read_link(&next)
                    {
                        Ok(target) => cur = resolve(&cur.join(target), depth + 1),
                        Err(_) => cur = next,
                    },
                    Ok(_) => cur = next,
                    Err(_) => {
                        cur = next;
                        for rest in comps.by_ref() {
                            if let Component::Normal(n) = rest {
                                cur.push(n);
                            }
                        }
                    }
                }
            }
        }
    }
    cur
}

/// [`canonicalize`] with memoized prefixes, for resolving many paths under one home at once.
#[derive(Default)]
pub(crate) struct CanonCache {
    /// Raw prefix → (resolved prefix, whether it exists).
    map: std::collections::HashMap<PathBuf, (PathBuf, bool)>,
}

impl CanonCache {
    pub(crate) fn canonicalize(&mut self, path: &Path) -> PathBuf {
        if path
            .components()
            .any(|c| matches!(c, Component::ParentDir | Component::CurDir))
        {
            return canonicalize(path);
        }
        // Start from the nearest ancestor already resolved.
        let mut base = path;
        let mut start: Option<(PathBuf, bool)> = None;
        while let Some(parent) = base.parent() {
            base = parent;
            if let Some(hit) = self.map.get(base) {
                start = Some(hit.clone());
                break;
            }
        }
        let (mut cur, exists) = start.unwrap_or_else(|| (PathBuf::from("/"), true));
        let mut raw = base.to_path_buf();
        let rest = path.strip_prefix(base).unwrap_or(path);
        let mut comps = rest.components();
        if !exists {
            cur.push(rest);
            return cur;
        }
        while let Some(c) = comps.next() {
            let Component::Normal(name) = c else { continue };
            raw.push(name);
            let next = cur.join(name);
            let (resolved, exists) = match fs::symlink_metadata(&next) {
                Ok(m) if m.file_type().is_symlink() => match fs::read_link(&next) {
                    Ok(target) => (resolve(&cur.join(target), 1), true),
                    Err(_) => (next, true),
                },
                Ok(_) => (next, true),
                Err(_) => (next, false),
            };
            self.map.insert(raw.clone(), (resolved.clone(), exists));
            cur = resolved;
            if !exists {
                cur.push(comps.as_path());
                break;
            }
        }
        cur
    }
}

/// A path as a comparison key: its components, folded when the volume is case-insensitive,
/// each followed by `/`, so a key is a prefix of another exactly when the path is an ancestor
/// or equal.
pub(crate) fn key(path: &Path, case_insensitive: bool) -> Vec<u8> {
    let mut k = Vec::with_capacity(path.as_os_str().len() + 1);
    for c in path.components() {
        if let Component::Normal(n) = c {
            if case_insensitive {
                k.extend_from_slice(&fold(n));
            } else {
                k.extend_from_slice(n.as_encoded_bytes());
            }
            k.push(b'/');
        }
    }
    k
}

/// Whether either key is a prefix of the other (equal, ancestor or descendant).
pub(crate) fn keys_related(a: &[u8], b: &[u8]) -> bool {
    a.starts_with(b) || b.starts_with(a)
}

fn fold(c: &OsStr) -> Vec<u8> {
    let b = c.as_encoded_bytes();
    if b.is_ascii() {
        return b.to_ascii_lowercase();
    }
    match c.to_str() {
        Some(s) => s.nfc().collect::<String>().to_lowercase().into_bytes(),
        None => c.as_encoded_bytes().to_vec(),
    }
}

/// Whether `inner` equals or is beneath `outer`, by component (POL-PATH-004).
// @spec POL-PATH-004
pub fn is_within(inner: &Path, outer: &Path, case_insensitive: bool) -> bool {
    let mut i = inner.components();
    for o in outer.components() {
        match i.next() {
            Some(c) if c == o => {}
            Some(Component::Normal(a)) if case_insensitive => match o {
                Component::Normal(b) if fold(a) == fold(b) => {}
                _ => return false,
            },
            _ => return false,
        }
    }
    true
}

/// Whether the volume holding `path` compares names case-insensitively.
pub fn volume_is_case_insensitive(path: &Path) -> bool {
    #[cfg(target_os = "macos")]
    {
        use std::os::unix::ffi::OsStrExt;
        let mut p = path.to_path_buf();
        while fs::symlink_metadata(&p).is_err() && p.pop() {}
        let Ok(c) = std::ffi::CString::new(p.as_os_str().as_bytes()) else {
            return true;
        };
        // SAFETY: c is a valid NUL-terminated path.
        let r = unsafe { libc::pathconf(c.as_ptr(), libc::_PC_CASE_SENSITIVE) };
        // 0 means case-insensitive; on error assume the macOS default (insensitive), which is
        // the stricter reading for the nesting checks.
        r != 1
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = path;
        false
    }
}
