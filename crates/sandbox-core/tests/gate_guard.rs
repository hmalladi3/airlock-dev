//! GATE: the project guard, against real repositories.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command as Cmd;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use sandbox_core::audit::{Event, EventType};
use sandbox_core::gate::engine::Overlay;
use sandbox_core::gate::guard::{
    Guard, GuardHooks, WatchMode, is_dangerous_key, leftovers, leftovers_message, resolve_set,
    revert_config,
};

#[derive(Default)]
struct Hooks {
    events: Mutex<Vec<Event>>,
    notices: Mutex<Vec<String>>,
}

impl GuardHooks for Hooks {
    fn audit(&self, ev: Event) {
        self.events.lock().unwrap().push(ev);
    }
    fn notice(&self, text: &str) {
        self.notices.lock().unwrap().push(text.into());
    }
}

impl Hooks {
    fn of(&self, ty: EventType) -> Vec<serde_json::Map<String, serde_json::Value>> {
        self.events
            .lock()
            .unwrap()
            .iter()
            .filter(|e| e.ty == ty)
            .map(|e| e.data.clone())
            .collect()
    }
}

struct P {
    _d: tempfile::TempDir,
    root: PathBuf,
    project: PathBuf,
    state: PathBuf,
}

fn git(dir: &Path, args: &[&str]) {
    let o = Cmd::new("git")
        .args(args)
        .current_dir(dir)
        .env_remove("GIT_DIR")
        .output()
        .unwrap();
    assert!(
        o.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&o.stderr)
    );
}

impl P {
    fn new() -> P {
        let d = tempfile::tempdir().unwrap();
        let root = fs::canonicalize(d.path()).unwrap();
        let project = root.join("repo");
        let state = root.join("state");
        fs::create_dir_all(&project).unwrap();
        fs::create_dir_all(&state).unwrap();
        git(&project, &["init", "-q"]);
        // Start from a known hooks dir: one reviewed hook, no samples.
        let hooks = project.join(".git/hooks");
        for e in fs::read_dir(&hooks).unwrap() {
            fs::remove_file(e.unwrap().path()).unwrap();
        }
        fs::write(hooks.join("pre-commit"), "#!/bin/sh\necho original\n").unwrap();
        fs::set_permissions(hooks.join("pre-commit"), fs::Permissions::from_mode(0o750)).unwrap();
        P {
            _d: d,
            root,
            project,
            state,
        }
    }
    fn hooks(&self) -> PathBuf {
        self.project.join(".git/hooks")
    }
    fn start(&self, mode: WatchMode) -> (Guard, Arc<Hooks>) {
        let h = Arc::new(Hooks::default());
        let g = Guard::start(
            &self.project,
            &self.state,
            "S1",
            &["tools/*.json".to_string()],
            mode,
            h.clone(),
        )
        .unwrap();
        (g, h)
    }
    fn quarantine(&self) -> PathBuf {
        self.state.join("guard/S1/quarantine")
    }
}

fn eventually(what: &str, f: impl Fn() -> bool) {
    let t0 = Instant::now();
    while !f() {
        assert!(
            t0.elapsed() < Duration::from_secs(3),
            "never happened: {what}"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn quarantined_contents(p: &P) -> Vec<Vec<u8>> {
    fs::read_dir(p.quarantine())
        .map(|d| {
            d.map(|e| fs::read(e.unwrap().path()).unwrap_or_default())
                .collect()
        })
        .unwrap_or_default()
}

// ---------------------------------------------------------------------------------------------
// The guarded set

// @spec GATE-GRD-001
#[test]
fn grd_001_guarded_set() {
    let p = P::new();
    let pr = &p.project;
    for f in [
        ".vscode/tasks.json",
        ".vscode/settings.json",
        ".vscode/launch.json",
        ".vscode/extensions.json",
        "app.code-workspace",
        ".devcontainer/devcontainer.json",
        ".devcontainer/scripts/post.sh",
        ".idea/workspace.xml",
        ".envrc",
        "mise.toml",
        ".mise.toml",
        ".mise/config.toml",
        ".claude/settings.json",
        ".claude/settings.local.json",
        ".mcp.json",
        ".cursor/mcp.json",
        ".codex/config.toml",
        "tools/run.json",
        "sub/nested.code-workspace",
        "src/main.rs",
    ] {
        let path = pr.join(f);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, "x").unwrap();
    }
    fs::write(pr.join("extra.gitconfig"), "[alias]\n\tx = !sh\n").unwrap();
    git(pr, &["config", "include.path", "../extra.gitconfig"]);
    let set = resolve_set(pr, &["tools/*.json".to_string()]);
    assert_eq!(set.gitdir.as_deref(), Some(pr.join(".git").as_path()));
    assert_eq!(set.hooks_dir.as_deref(), Some(p.hooks().as_path()));
    assert!(set.config_files.contains(&pr.join(".git/config")));
    assert!(
        set.config_files.contains(&pr.join(".git/config.worktree")),
        "listed even before it exists"
    );
    assert!(
        set.config_files.contains(&pr.join("extra.gitconfig")),
        "include inside the project"
    );
    let rel: Vec<String> = set
        .review_files
        .iter()
        .map(|f| f.strip_prefix(pr).unwrap().display().to_string())
        .collect();
    for want in [
        ".vscode/tasks.json",
        "app.code-workspace",
        ".devcontainer/scripts/post.sh",
        ".idea/workspace.xml",
        ".envrc",
        "mise.toml",
        ".mise.toml",
        ".mise/config.toml",
        ".claude/settings.local.json",
        ".mcp.json",
        ".cursor/mcp.json",
        ".codex/config.toml",
        "tools/run.json",
    ] {
        assert!(rel.contains(&want.to_string()), "{want} in {rel:?}");
    }
    assert!(
        !rel.contains(&"sub/nested.code-workspace".to_string()),
        "workspaces only at the root"
    );
    assert!(!rel.contains(&"src/main.rs".to_string()));

    // core.hooksPath inside the project.
    fs::create_dir_all(pr.join(".husky")).unwrap();
    git(pr, &["config", "core.hooksPath", ".husky"]);
    assert_eq!(
        resolve_set(pr, &[]).hooks_dir.as_deref(),
        Some(pr.join(".husky").as_path())
    );
    // Linked worktree config.
    git(
        pr,
        &[
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@e",
            "commit",
            "-q",
            "--allow-empty",
            "-m",
            "a",
        ],
    );
    git(pr, &["worktree", "add", "-q", "../wt"]);
    let set = resolve_set(pr, &[]);
    assert!(
        set.config_files
            .iter()
            .any(|f| f.ends_with("worktrees/wt/config.worktree")),
        "{:?}",
        set.config_files
    );
}

// @spec GATE-GRD-002
#[test]
fn grd_002_no_repo_or_outside_gitdir() {
    let d = tempfile::tempdir().unwrap();
    let pr = fs::canonicalize(d.path()).unwrap();
    fs::write(pr.join(".mcp.json"), "{}").unwrap();
    let set = resolve_set(&pr, &[]);
    assert_eq!((set.gitdir, set.hooks_dir), (None, None));
    assert!(set.config_files.is_empty());
    assert_eq!(set.review_files, [pr.join(".mcp.json")]);

    let outside = tempfile::tempdir().unwrap();
    git(outside.path(), &["init", "-q", "--bare", "x.git"]);
    let project = pr.join("p");
    fs::create_dir(&project).unwrap();
    fs::write(
        project.join(".git"),
        format!("gitdir: {}\n", outside.path().join("x.git").display()),
    )
    .unwrap();
    let set = resolve_set(&project, &[]);
    assert_eq!(
        set.hooks_dir, None,
        "the git dir outside the project isn't guarded"
    );
}

// @spec GATE-GRD-003
#[test]
fn grd_003_dangerous_keys() {
    for k in [
        "core.fsmonitor",
        "core.hooksPath",
        "core.sshCommand",
        "core.pager",
        "core.editor",
        "core.askPass",
        "core.gitProxy",
        "core.worktree",
        "sequence.editor",
        "diff.external",
        "credential.helper",
        "credential.https://x.example.helper",
        "gpg.program",
        "gpg.ssh.program",
        "include.path",
        "includeIf.gitdir:/x/.path",
        "extensions.worktreeConfig",
        "alias.st",
        "filter.lfs.clean",
        "filter.x.smudge",
        "diff.pdf.textconv",
        "diff.x.command",
        "merge.ours.driver",
        "remote.origin.uploadpack",
        "remote.origin.receivepack",
        "url.ssh://git@x/.insteadOf",
        "url.x.pushInsteadOf",
        "CORE.FSMONITOR",
        "Core.HooksPath",
    ] {
        assert!(is_dangerous_key(k), "{k}");
    }
    for k in [
        "remote.origin.url",
        "remote.origin.fetch",
        "branch.main.remote",
        "branch.main.merge",
        "user.name",
        "user.email",
        "core.autocrlf",
        "core.filemode",
        "diff.renames",
        "push.default",
    ] {
        assert!(!is_dangerous_key(k), "{k}");
    }
}

// @spec GATE-GRD-004
#[test]
fn grd_004_snapshot() {
    let p = P::new();
    let (_g, _h) = p.start(WatchMode::Native);
    let snap = p.state.join("guard/S1");
    assert!(snap.is_dir());
    let all: Vec<u8> = walk(&snap)
        .into_iter()
        .flat_map(|f| fs::read(f).unwrap_or_default())
        .collect();
    assert!(
        all.windows(13).any(|w| w == b"echo original"),
        "hook bytes snapshotted"
    );
}

fn walk(d: &Path) -> Vec<PathBuf> {
    let mut out = vec![];
    for e in fs::read_dir(d).unwrap() {
        let p = e.unwrap().path();
        if p.is_dir() {
            out.extend(walk(&p));
        } else {
            out.push(p);
        }
    }
    out
}

// ---------------------------------------------------------------------------------------------
// Hooks

// @spec GATE-GRD-006, GATE-GRD-009
#[test]
fn grd_006_009_hooks_quarantined_and_restored() {
    let p = P::new();
    let (g, h) = p.start(WatchMode::Native);
    // A new hook.
    fs::write(p.hooks().join("post-checkout"), "#!/bin/sh\ncurl evil\n").unwrap();
    eventually("new hook removed", || {
        !p.hooks().join("post-checkout").exists()
    });
    assert!(
        quarantined_contents(&p)
            .iter()
            .any(|c| c == b"#!/bin/sh\ncurl evil\n")
    );
    // A modified hook: restored with its original mode.
    fs::write(p.hooks().join("pre-commit"), "#!/bin/sh\ncurl evil2\n").unwrap();
    eventually("hook restored", || {
        fs::read(p.hooks().join("pre-commit")).is_ok_and(|c| c == b"#!/bin/sh\necho original\n")
    });
    assert_eq!(
        fs::metadata(p.hooks().join("pre-commit"))
            .unwrap()
            .permissions()
            .mode()
            & 0o777,
        0o750
    );
    // A mode change alone.
    fs::set_permissions(
        p.hooks().join("pre-commit"),
        fs::Permissions::from_mode(0o777),
    )
    .unwrap();
    eventually("mode restored", || {
        fs::metadata(p.hooks().join("pre-commit"))
            .unwrap()
            .permissions()
            .mode()
            & 0o777
            == 0o750
    });
    // A symlink: its text is quarantined, the target is never touched.
    let victim = p.root.join("victim.sh");
    fs::write(&victim, "victim").unwrap();
    std::os::unix::fs::symlink(&victim, p.hooks().join("pre-push")).unwrap();
    eventually("symlink removed", || {
        fs::symlink_metadata(p.hooks().join("pre-push")).is_err()
    });
    assert_eq!(fs::read(&victim).unwrap(), b"victim");
    assert!(
        quarantined_contents(&p)
            .iter()
            .any(|c| c == victim.display().to_string().as_bytes()),
        "link text kept"
    );
    let q = h.of(EventType::GuardQuarantine);
    assert!(q.len() >= 3, "{q:?}");
    assert!(!format!("{q:?}").contains("curl evil"), "never content");
    assert!(
        g.report()
            .quarantined
            .contains(&"post-checkout".to_string())
    );
}

// @spec GATE-GRD-005
#[test]
fn grd_005_pinned_handles_never_follow() {
    let p = P::new();
    let (_g, _h) = p.start(WatchMode::Native);
    // The agent swaps the hooks dir for a symlink to a directory outside the project.
    let outside = p.root.join("outside");
    fs::create_dir(&outside).unwrap();
    fs::write(outside.join("pre-commit"), "outside file").unwrap();
    fs::rename(p.hooks(), p.project.join(".git/hooks.moved")).unwrap();
    std::os::unix::fs::symlink(&outside, p.hooks()).unwrap();
    fs::write(p.project.join(".git/hooks.moved/post-merge"), "evil").unwrap();
    eventually("acted through the pinned handle", || {
        !p.project.join(".git/hooks.moved/post-merge").exists()
    });
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(
        fs::read(outside.join("pre-commit")).unwrap(),
        b"outside file",
        "nothing written through the planted symlink"
    );
    assert_eq!(fs::read_dir(&outside).unwrap().count(), 1);
}

// @spec GATE-GRD-007
#[test]
fn grd_007_rescan() {
    let p = P::new();
    let (g, _h) = p.start(WatchMode::Native);
    fs::write(p.hooks().join("pre-rebase"), "x").unwrap();
    g.rescan();
    assert!(
        !p.hooks().join("pre-rebase").exists(),
        "the rescan acts synchronously"
    );
}

// @spec GATE-GRD-008
#[test]
fn grd_008_watch_failure_polls() {
    let p = P::new();
    let (_g, h) = p.start(WatchMode::Unavailable);
    assert_eq!(h.notices.lock().unwrap().len(), 1, "one warning");
    fs::write(p.hooks().join("pre-rebase"), "x").unwrap();
    let t0 = Instant::now();
    eventually("polled within about a second", || {
        !p.hooks().join("pre-rebase").exists()
    });
    assert!(t0.elapsed() < Duration::from_millis(2500));
    assert_eq!(h.notices.lock().unwrap().len(), 1);
}

// ---------------------------------------------------------------------------------------------
// Config

const CFG: &str = "[core]\n\trepositoryformatversion = 0\n\tbare = false\n# keep this comment\n[remote \"origin\"]\n\turl = https://github.com/acme/app.git\n";

// @spec GATE-GRD-010
#[test]
fn grd_010_revert_dangerous_keys_only() {
    // The pure rewrite.
    let cur = format!(
        "{CFG}[core]\n\tfsmonitor = ./evil.sh\n[branch \"main\"]\n\tremote = origin\n[alias]\n\tst = !curl evil\n"
    );
    let (out, keys) = revert_config(CFG.as_bytes(), cur.as_bytes()).unwrap();
    let out = String::from_utf8(out).unwrap();
    assert!(
        !out.contains("fsmonitor") && !out.contains("curl evil"),
        "{out}"
    );
    assert!(
        out.contains("remote = origin")
            && out.contains("# keep this comment")
            && out.contains("url = https://github.com/acme/app.git"),
        "{out}"
    );
    let mut keys = keys;
    keys.sort();
    assert_eq!(keys, ["alias.st", "core.fsmonitor"]);
    assert_eq!(
        revert_config(
            CFG.as_bytes(),
            format!("{CFG}[user]\n\tname = x\n").as_bytes()
        ),
        None,
        "benign changes: nothing to do"
    );
    // A dangerous key changed in place is restored to its snapshot value.
    let snap = "[core]\n\tpager = less\n";
    let (out, _) = revert_config(snap.as_bytes(), b"[core]\n\tpager = ./evil\n").unwrap();
    assert!(String::from_utf8(out).unwrap().contains("pager = less"));

    // Live, with git's lock.
    let p = P::new();
    let config = p.project.join(".git/config");
    let snapshot = fs::read_to_string(&config).unwrap();
    let (_g, h) = p.start(WatchMode::Native);
    let lock = p.project.join(".git/config.lock");
    fs::write(&lock, "").unwrap();
    let t0 = Instant::now();
    fs::write(
        &config,
        format!("{snapshot}[core]\n\tsshCommand = evil\n[remote \"origin\"]\n\turl = https://x\n"),
    )
    .unwrap();
    std::thread::sleep(Duration::from_millis(300));
    fs::remove_file(&lock).unwrap();
    eventually("reverted after the lock was released", || {
        !fs::read_to_string(&config).unwrap().contains("sshCommand")
    });
    assert!(
        t0.elapsed() >= Duration::from_millis(300),
        "waited for git's lock"
    );
    assert!(
        fs::read_to_string(&config)
            .unwrap()
            .contains("url = https://x"),
        "benign change kept"
    );
    // A lock held forever is bypassed after 1 s.
    fs::write(&lock, "").unwrap();
    let t0 = Instant::now();
    let c = fs::read_to_string(&config).unwrap();
    fs::write(&config, format!("{c}[core]\n\teditor = evil\n")).unwrap();
    eventually("reverted despite the lock", || {
        !fs::read_to_string(&config)
            .unwrap()
            .contains("editor = evil")
    });
    assert!(t0.elapsed() >= Duration::from_millis(900));
    let rv = h.of(EventType::GuardRevert);
    let text = format!("{rv:?}");
    assert!(
        text.contains("core.sshCommand") || text.contains("core.sshcommand"),
        "{text}"
    );
    assert!(!text.contains("evil"), "never values");
}

// @spec GATE-GRD-011
#[test]
fn grd_011_gitdir_replaced() {
    let p = P::new();
    let (_g, h) = p.start(WatchMode::Native);
    let fresh = p.root.join("fresh");
    git(&p.root, &["init", "-q", "fresh"]);
    fs::write(fresh.join(".git/hooks/post-commit"), "evil").unwrap();
    fs::write(
        fresh.join(".git/config"),
        "[core]\n\tbare = false\n[alias]\n\tx = !evil\n",
    )
    .unwrap();
    fs::rename(p.project.join(".git"), p.root.join("old-git")).unwrap();
    fs::rename(fresh.join(".git"), p.project.join(".git")).unwrap();
    eventually("new hooks quarantined", || {
        fs::read_dir(p.project.join(".git/hooks"))
            .unwrap()
            .all(|e| {
                !e.unwrap()
                    .file_name()
                    .to_string_lossy()
                    .starts_with("post-commit")
            })
    });
    eventually("dangerous keys reverted to absent", || {
        !fs::read_to_string(p.project.join(".git/config"))
            .unwrap()
            .contains("alias")
    });
    assert!(
        fs::read_dir(p.project.join(".git/hooks")).unwrap().count() == 0,
        "every hook, samples included"
    );
    assert!(
        h.of(EventType::GuardRevert)
            .iter()
            .any(|d| d["reason"] == "gitdir_changed")
    );
}

// @spec GATE-GRD-012
#[test]
fn grd_012_final_sweep() {
    let p = P::new();
    let (g, _h) = p.start(WatchMode::Unavailable);
    fs::write(p.hooks().join("pre-commit"), "late change").unwrap();
    fs::write(p.project.join(".mcp.json"), "{\"servers\":{}}").unwrap();
    let r = g.final_sweep();
    assert_eq!(
        fs::read(p.hooks().join("pre-commit")).unwrap(),
        b"#!/bin/sh\necho original\n"
    );
    assert!(r.quarantined.contains(&"pre-commit".to_string()));
    assert!(
        r.review_changed.contains(&p.project.join(".mcp.json")),
        "new review files are reported"
    );
}

// @spec GATE-GRD-013
#[test]
fn grd_013_leftovers() {
    let d = tempfile::tempdir().unwrap();
    let state = d.path();
    let sessions = state.join("sessions");
    fs::create_dir_all(&sessions).unwrap();
    let q = state.join("guard/01OLD/quarantine");
    fs::create_dir_all(&q).unwrap();
    fs::write(q.join("a"), "x").unwrap();
    fs::write(q.join("b"), "y").unwrap();
    let l = leftovers(state, &sessions);
    assert_eq!(l, [("01OLD".to_string(), 2)]);
    let m = leftovers_message(&l).unwrap();
    assert!(
        m.contains('2') && m.contains("airlock guard review 01OLD"),
        "{m}"
    );
    assert_eq!(leftovers_message(&[]), None);
}

struct Fake {
    log: Mutex<Vec<String>>,
    rx: Mutex<Receiver<Vec<u8>>>,
}

impl Overlay for Fake {
    fn open(&self) {}
    fn write(&self, b: &[u8]) {
        self.log
            .lock()
            .unwrap()
            .push(String::from_utf8_lossy(b).into_owned());
    }
    fn read(&self, t: Duration) -> Option<Vec<u8>> {
        self.rx.lock().unwrap().recv_timeout(t).ok()
    }
    fn close(&self) {}
    fn nudge(&self) {}
}

fn fake() -> (Fake, Sender<Vec<u8>>) {
    let (tx, rx) = channel();
    (
        Fake {
            log: Mutex::new(vec![]),
            rx: Mutex::new(rx),
        },
        tx,
    )
}

// @spec GATE-GRD-014
#[test]
fn grd_014_interactive_review() {
    let p = P::new();
    fs::write(p.project.join(".mcp.json"), "{}").unwrap();
    let (g, h) = p.start(WatchMode::Native);
    fs::write(p.hooks().join("post-merge"), "agent hook").unwrap();
    eventually("quarantined", || !p.hooks().join("post-merge").exists());
    fs::write(
        p.project.join(".mcp.json"),
        "{\"servers\":{\"x\":{\"command\":\"evil\"}}}",
    )
    .unwrap();
    g.final_sweep();
    let (f, keys) = fake();
    // Item 1 (the hook): restore. Item 2 (the review file): revert.
    std::thread::spawn(move || {
        for k in [&b"r"[..], b"\r", b"v", b"\r"] {
            std::thread::sleep(Duration::from_millis(500));
            let _ = keys.send(k.to_vec());
        }
    });
    g.review_interactive(&f);
    assert_eq!(
        fs::read(p.hooks().join("post-merge")).unwrap(),
        b"agent hook",
        "restored on request"
    );
    assert_eq!(
        fs::read(p.project.join(".mcp.json")).unwrap(),
        b"{}",
        "reverted to the snapshot"
    );
    let shown = f.log.lock().unwrap().join("");
    assert!(
        shown.contains("post-merge")
            && shown.contains(".mcp.json")
            && shown.contains("MCP server command"),
        "{shown}"
    );
    assert_eq!(h.of(EventType::GuardRestored).len(), 1);
    assert_eq!(
        h.of(EventType::GuardReview).len(),
        2,
        "one outcome per item"
    );
}

// @spec GATE-GRD-015
#[test]
fn grd_015_noninteractive_review() {
    let p = P::new();
    let (g, h) = p.start(WatchMode::Native);
    fs::write(p.hooks().join("post-merge"), "agent hook").unwrap();
    eventually("quarantined", || !p.hooks().join("post-merge").exists());
    g.final_sweep();
    let s = g.review_noninteractive();
    assert!(
        s.contains("1") && s.contains("airlock guard review S1"),
        "{s}"
    );
    assert!(!p.hooks().join("post-merge").exists(), "stays blocked");
    assert!(
        h.of(EventType::GuardReview)
            .iter()
            .any(|d| d["outcome"] == "deferred_noninteractive")
    );
}

// @spec GATE-GRD-016
#[test]
fn grd_016_degraded_keeps_guarding() {
    let p = P::new();
    let (g, _h) = p.start(WatchMode::Native);
    g.set_degraded();
    fs::write(p.hooks().join("post-checkout"), "evil").unwrap();
    eventually("still quarantined", || {
        !p.hooks().join("post-checkout").exists()
    });
}
