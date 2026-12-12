//! Preset seed files and dirs, and Claude Code's config dir (CLI-PRE-003, CLI-PRE-005,
//! CLI-SEED).

use std::ffi::CString;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::ffi::OsStrExt;
use std::path::{Component, Path, PathBuf};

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

/// The Go build cache, `~/`-relative.
pub fn go_build_cache(platform: Platform) -> &'static str {
    match platform {
        Platform::MacOs => "~/Library/Caches/go-build",
        Platform::Linux => "~/.cache/go-build",
    }
}

/// The seeds a compiled-in preset declares (none for unknown names).
// @spec CLI-PRE-003, CLI-PRE-005
pub fn seeds_for(preset: &str, platform: Platform, env: &EnvSnapshot) -> Seeds {
    let dirs = |v: &[&str]| Seeds {
        dirs: v.iter().map(|d| d.to_string()).collect(),
        files: vec![],
    };
    match preset {
        "claude-code" if env.get("CLAUDE_CONFIG_DIR").is_some() => Seeds::default(),
        "claude-code" => Seeds {
            dirs: vec!["~/.claude".into()],
            files: vec![SeedFile {
                path: "~/.claude/.claude.json".into(),
                content: SeedContent::CopyOf {
                    source: "~/.claude.json",
                    fallback: b"{}",
                },
            }],
        },
        "codex" => dirs(&["~/.codex"]),
        "cursor-agent" => dirs(&["~/.cursor"]),
        "rust" => dirs(&["~/.cargo/registry", "~/.cargo/git"]),
        "node" => dirs(&["~/.npm"]),
        "python" => dirs(&["~/.cache/pip", "~/.cache/uv"]),
        "go" => dirs(&["~/go/pkg/mod", go_build_cache(platform)]),
        _ => Seeds::default(),
    }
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
    match env.get("CLAUDE_CONFIG_DIR") {
        Some(d) => ClaudeConfig {
            set_env: None,
            write_dir: PathBuf::from(d),
        },
        None => {
            let d = home.join(".claude");
            ClaudeConfig {
                set_env: Some(("CLAUDE_CONFIG_DIR".into(), d.to_string_lossy().into_owned())),
                write_dir: d,
            }
        }
    }
}

fn rel_components(path: &str) -> Result<Vec<String>, String> {
    let rest = path
        .strip_prefix("~/")
        .ok_or_else(|| format!("seed path {path:?} is not under ~/"))?;
    let mut out = vec![];
    for c in Path::new(rest).components() {
        match c {
            Component::Normal(n) => out.push(n.to_string_lossy().into_owned()),
            _ => return Err(format!("seed path {path:?} must be a plain path under ~/")),
        }
    }
    if out.is_empty() {
        return Err(format!("seed path {path:?} names home itself"));
    }
    Ok(out)
}

/// Check a declared seed path: under home, outside protected and persistence paths.
// @spec CLI-SEED-002
pub fn validate(path: &str, home: &Path, platform: Platform) -> Result<PathBuf, String> {
    let comps = rel_components(path)?;
    let full = comps.iter().fold(home.to_path_buf(), |p, c| p.join(c));
    let locs = sandbox_core::policy::Locations::resolve(
        home,
        &EnvSnapshot::from_pairs(Vec::<(String, String)>::new()),
    );
    let mut fenced: Vec<PathBuf> = sandbox_core::policy::builtin::protected_paths(platform)
        .into_iter()
        .chain(sandbox_core::policy::builtin::persistence_paths(platform))
        .filter_map(|p| p.strip_prefix("~/").map(|r| home.join(r)))
        .collect();
    fenced.extend([locs.config_dir, locs.state_dir, locs.cache_dir]);
    for f in &fenced {
        if full.starts_with(f) || f.starts_with(&full) {
            return Err(format!(
                "seed path {path:?} overlaps protected path {}",
                f.display()
            ));
        }
    }
    Ok(full)
}

fn cstr(s: &str) -> Result<CString, String> {
    CString::new(s).map_err(|_| format!("bad path component {s:?}"))
}

fn open_dir_at(dir: &OwnedFd, name: &str) -> std::io::Result<OwnedFd> {
    let c = CString::new(name).map_err(|_| std::io::Error::from_raw_os_error(libc::EINVAL))?;
    // SAFETY: `dir` is a valid descriptor and `c` a NUL-terminated name.
    let fd = unsafe {
        libc::openat(
            dir.as_raw_fd(),
            c.as_ptr(),
            libc::O_RDONLY | libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_CLOEXEC,
        )
    };
    if fd < 0 {
        return Err(std::io::Error::last_os_error());
    }
    // SAFETY: `fd` was just returned by openat and is owned here.
    Ok(unsafe { OwnedFd::from_raw_fd(fd) })
}

fn open_home(home: &Path) -> Result<OwnedFd, String> {
    let c = CString::new(home.as_os_str().as_bytes()).map_err(|_| "bad home path".to_string())?;
    // SAFETY: NUL-terminated path.
    let fd = unsafe {
        libc::open(
            c.as_ptr(),
            libc::O_RDONLY | libc::O_DIRECTORY | libc::O_CLOEXEC,
        )
    };
    if fd < 0 {
        return Err(format!(
            "{}: {}",
            home.display(),
            std::io::Error::last_os_error()
        ));
    }
    // SAFETY: owned descriptor from open.
    Ok(unsafe { OwnedFd::from_raw_fd(fd) })
}

/// Walk `comps` from `home`, creating each missing directory 0700 with `mkdirat`, never
/// following symlinks. Returns the last directory's handle.
fn ensure_dirs(
    home: &Path,
    comps: &[String],
    created: &mut Vec<PathBuf>,
) -> Result<OwnedFd, String> {
    let mut fd = open_home(home)?;
    let mut path = home.to_path_buf();
    for c in comps {
        path.push(c);
        let name = cstr(c)?;
        // SAFETY: valid descriptor and name.
        let r = unsafe { libc::mkdirat(fd.as_raw_fd(), name.as_ptr(), 0o700) };
        if r == 0 {
            created.push(path.clone());
        } else {
            let e = std::io::Error::last_os_error();
            if e.raw_os_error() != Some(libc::EEXIST) {
                return Err(format!("{}: {e}", path.display()));
            }
        }
        fd = open_dir_at(&fd, c)
            .map_err(|e| format!("{}: {e} (symlinks are not followed)", path.display()))?;
    }
    Ok(fd)
}

/// Read `~/`-relative `source` without following symlinks; `None` if it doesn't exist.
fn read_source(home: &Path, source: &str) -> Result<Option<Vec<u8>>, String> {
    let comps = rel_components(source)?;
    let (file, dirs) = comps.split_last().ok_or("empty source")?;
    let mut fd = open_home(home)?;
    for d in dirs {
        fd = match open_dir_at(&fd, d) {
            Ok(f) => f,
            Err(e) if e.raw_os_error() == Some(libc::ENOENT) => return Ok(None),
            Err(e) => return Err(format!("{source}: {e}")),
        };
    }
    let name = cstr(file)?;
    // SAFETY: valid descriptor and name.
    let raw = unsafe {
        libc::openat(
            fd.as_raw_fd(),
            name.as_ptr(),
            libc::O_RDONLY | libc::O_NOFOLLOW | libc::O_CLOEXEC | libc::O_NONBLOCK,
        )
    };
    if raw < 0 {
        let e = std::io::Error::last_os_error();
        if e.raw_os_error() == Some(libc::ENOENT) {
            return Ok(None);
        }
        return Err(format!("{source}: {e} (symlinks are not followed)"));
    }
    // SAFETY: owned descriptor from openat.
    let mut f = std::fs::File::from(unsafe { OwnedFd::from_raw_fd(raw) });
    let m = f.metadata().map_err(|e| format!("{source}: {e}"))?;
    if !m.is_file() {
        return Err(format!("{source}: not a regular file"));
    }
    let mut buf = vec![];
    std::io::Read::read_to_end(&mut f, &mut buf).map_err(|e| format!("{source}: {e}"))?;
    Ok(Some(buf))
}

/// Create missing seed dirs (0700) and files (0600), exclusively, relative to directory handles,
/// never following symlinks and never modifying what exists. Returns what was created.
// @spec CLI-SEED-001
pub fn create(home: &Path, seeds: &Seeds, platform: Platform) -> Result<Vec<PathBuf>, String> {
    let mut created = vec![];
    for d in &seeds.dirs {
        validate(d, home, platform)?;
        ensure_dirs(home, &rel_components(d)?, &mut created)?;
    }
    for f in &seeds.files {
        let full = validate(&f.path, home, platform)?;
        let comps = rel_components(&f.path)?;
        let (name, parents) = comps.split_last().ok_or("empty seed path")?;
        let dir = ensure_dirs(home, parents, &mut created)?;
        let cname = cstr(name)?;
        // Skip without reading the source when the file exists.
        let mut st: libc::stat = unsafe { std::mem::zeroed() };
        // SAFETY: valid descriptor, name and out-pointer.
        if unsafe {
            libc::fstatat(
                dir.as_raw_fd(),
                cname.as_ptr(),
                &mut st,
                libc::AT_SYMLINK_NOFOLLOW,
            )
        } == 0
        {
            continue;
        }
        let bytes = match &f.content {
            SeedContent::Bytes(b) => b.to_vec(),
            SeedContent::CopyOf { source, fallback } => {
                read_source(home, source)?.unwrap_or_else(|| fallback.to_vec())
            }
        };
        // SAFETY: valid descriptor and name.
        let raw = unsafe {
            libc::openat(
                dir.as_raw_fd(),
                cname.as_ptr(),
                libc::O_WRONLY | libc::O_CREAT | libc::O_EXCL | libc::O_NOFOLLOW | libc::O_CLOEXEC,
                0o600 as libc::c_uint,
            )
        };
        if raw < 0 {
            let e = std::io::Error::last_os_error();
            if e.raw_os_error() == Some(libc::EEXIST) {
                continue;
            }
            return Err(format!("{}: {e}", full.display()));
        }
        // SAFETY: owned descriptor from openat.
        let mut file = std::fs::File::from(unsafe { OwnedFd::from_raw_fd(raw) });
        std::io::Write::write_all(&mut file, &bytes)
            .map_err(|e| format!("{}: {e}", full.display()))?;
        created.push(full);
    }
    Ok(created)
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
        for p in applied_presets {
            let seeds = seeds_for(p, self.platform, &self.env);
            match create(&self.home, &seeds, self.platform) {
                Ok(c) => self.created.extend(c),
                Err(e) => self.errors.push(e),
            }
        }
    }
}
