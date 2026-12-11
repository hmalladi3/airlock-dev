//! Git over SSH rewritten to HTTPS (EGR-GIT).

use std::path::Path;
use std::sync::Mutex;

use sandbox_core::gate::guard::gitcfg;
use sandbox_core::policy::DomainPattern;

/// `GIT_CONFIG` entries for each exact allowed host.
// @spec EGR-GIT-001
pub fn ssh_rewrites(allow: &[DomainPattern]) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut seen: Vec<(String, Option<u16>)> = Vec::new();
    for p in allow {
        if p.wildcard
            || p.host.parse::<std::net::IpAddr>().is_ok()
            || seen.contains(&(p.host.clone(), p.port))
        {
            continue;
        }
        seen.push((p.host.clone(), p.port));
        let h = &p.host;
        let base = match p.port {
            Some(port) if port != 443 => format!("https://{h}:{port}/"),
            _ => format!("https://{h}/"),
        };
        for key in ["insteadOf", "pushInsteadOf"] {
            for from in [format!("git@{h}:"), format!("ssh://git@{h}/")] {
                out.push((format!("url.{base}.{key}"), from));
            }
        }
    }
    out
}

/// Whether `git --version` output is at least 2.31; `None` when unparseable.
pub fn version_ok(output: &str) -> Option<bool> {
    let v = output
        .trim()
        .strip_prefix("git version ")?
        .split_whitespace()
        .next()?;
    let mut it = v.split('.');
    let major: u32 = it.next()?.parse().ok()?;
    let minor: u32 = it.next()?.parse().ok()?;
    Some((major, minor) >= (2, 31))
}

/// Runs `git --version` once, when first needed, and warns once if it's too old.
pub struct VersionCheck {
    run: Box<dyn Fn() -> Option<String> + Send + Sync>,
    done: Mutex<bool>,
}

impl VersionCheck {
    pub fn new(run: Box<dyn Fn() -> Option<String> + Send + Sync>) -> VersionCheck {
        VersionCheck {
            run,
            done: Mutex::new(false),
        }
    }
    /// The warning, the first time only.
    // @spec EGR-GIT-002
    pub fn ensure(&self) -> Option<String> {
        let mut done = self.done.lock().unwrap_or_else(|e| e.into_inner());
        if *done {
            return None;
        }
        *done = true;
        let out = (self.run)()?;
        match version_ok(&out) {
            Some(false) => Some(format!(
                "airlock: {} is older than 2.31, so SSH remotes (git@host:…) won't be rewritten to HTTPS through airlock's proxy; use HTTPS remote URLs",
                out.trim()
            )),
            _ => None,
        }
    }
}

fn is_ssh(base: &str) -> bool {
    base.starts_with("ssh://")
        || base.starts_with("git+ssh://")
        || (!base.contains("://") && base.contains('@') && base.contains(':'))
}

/// One warning per `insteadOf`/`pushInsteadOf` rule in `text` (a git config file, parsed without
/// executing anything) that rewrites an allowed host's HTTPS URL to an SSH form.
// @spec EGR-GIT-003
pub fn conflicts(file: &Path, text: &str, allowed_hosts: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    for l in gitcfg::parse(text.as_bytes()) {
        let (key, name, value) = match &l.kind {
            gitcfg::LineKind::Entry { key, name, value } => (key, name, value),
            gitcfg::LineKind::Header {
                entry: Some((key, name, value)),
                ..
            } => (key, name, value),
            _ => continue,
        };
        let lower = name.to_ascii_lowercase();
        if lower != "insteadof" && lower != "pushinsteadof" {
            continue;
        }
        let Some(base) = key
            .strip_prefix("url.")
            .and_then(|r| r.strip_suffix(&format!(".{lower}")))
        else {
            continue;
        };
        let from = gitcfg::unquote(value);
        if !is_ssh(base) {
            continue;
        }
        if let Some(h) = allowed_hosts
            .iter()
            .find(|h| from == format!("https://{h}") || from.starts_with(&format!("https://{h}/")))
        {
            out.push(format!(
                "airlock: {}: url.\"{base}\".{name} rewrites https://{h}/ to SSH, which can't go through airlock's proxy; git to {h} will fail inside the sandbox",
                file.display()
            ));
        }
    }
    out
}
