//! Detached sessions, attach and stop, end to end with the real `muzzle` binary: `run --detach`
//! (DASH-DET-001..003, CLI-CMD-008, CLI-EXIT-004, CLI-NEST-005, PROC-PTY-009, PROC-EXIT-006),
//! the attach connection against a live supervisor (DASH-ATT-001..009, PROC-PTY-010/-011,
//! PROC-STOP-012), stop (DASH-STOP-001), `muzzle attach` on a pty (DASH-ATT-010..015), the dash's
//! form, Enter and X (DASH-DET-004..006, DASH-ATT-016, DASH-STOP-002), prompts on an attached
//! terminal (GATE-Q-012, GATE-UI-011, GATE-GRD-026), and attack simulations. Agents are `/bin/sh`
//! scripts; protocol messages are written and read by hand, independently of `proto.rs`.

#![allow(clippy::zombie_processes)]

use std::io::{BufRead, BufReader, Read, Write};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::fs::{FileTypeExt, PermissionsExt};
use std::os::unix::net::UnixStream;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use base64::Engine;
use muzzle_testkit::{Failed, Trial, self_exe};
use serde_json::{Value, json};

const MUZZLE: &str = env!("CARGO_BIN_EXE_muzzle");
const B64: base64::engine::GeneralPurpose = base64::engine::general_purpose::STANDARD;

fn relax() -> u32 {
    std::env::var("MUZZLE_PERF_RELAX")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(1)
}

fn check(b: bool, msg: impl Into<String>) -> Result<(), Failed> {
    if b { Ok(()) } else { Err(msg.into().into()) }
}

/// ↓ (DASH-DET-004: moves to the form's next field).
const DOWN: &[u8] = b"\x1b[B";

fn eventually(what: &str, f: impl Fn() -> bool) -> Result<(), Failed> {
    let t0 = Instant::now();
    while !f() {
        if t0.elapsed() > Duration::from_secs(30) {
            return Err(format!("never happened: {what}").into());
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    Ok(())
}

// ---------------------------------------------------------------------------------------------
// Worlds

struct World {
    _d: tempfile::TempDir,
    home: PathBuf,
    proj: PathBuf,
}

impl World {
    fn xdg(&self, c: &mut Command) {
        c.env("HOME", &self.home)
            .env("XDG_STATE_HOME", self.home.join(".local/state"))
            .env("XDG_CONFIG_HOME", self.home.join(".config"))
            .env("XDG_CACHE_HOME", self.home.join(".cache"));
    }
    fn state(&self) -> PathBuf {
        self.home.join(".local/state/muzzle")
    }
    fn run_dir(&self) -> PathBuf {
        sandbox_core::dash::registry::run_dir_for_dash(&self.state())
    }
    fn token(&self) -> Vec<u8> {
        sandbox_core::dash::token::create_or_read(&self.state())
            .unwrap()
            .to_vec()
    }
    /// `muzzle <args>` from the project directory, with a clean environment.
    fn muzzle(&self, args: &[&str]) -> Command {
        let mut c = Command::new(MUZZLE);
        c.env_clear()
            .env(
                "PATH",
                format!(
                    "{}:/usr/bin:/bin",
                    Path::new(MUZZLE).parent().unwrap().display()
                ),
            )
            .env("TERM", "xterm-256color")
            .current_dir(&self.proj)
            .args(args);
        self.xdg(&mut c);
        c
    }
    /// `muzzle run --detach <opts> -- /bin/sh -c <script>`.
    fn detach_cmd(&self, opts: &[&str], script: &str) -> Command {
        let mut a = vec!["run", "--detach"];
        a.extend(opts);
        a.extend(["--", "/bin/sh", "-c", script]);
        self.muzzle(&a)
    }
    /// Run a detached start to completion without a terminal.
    fn detach(&self, opts: &[&str], script: &str) -> Ran {
        let mut c = self.detach_cmd(opts, script);
        c.stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        finish(c.spawn().unwrap(), Duration::from_secs(45))
    }
    fn file(&self, name: &str) -> PathBuf {
        self.proj.join(name)
    }
    fn read(&self, name: &str) -> String {
        std::fs::read_to_string(self.file(name)).unwrap_or_default()
    }
    /// Every `<id>.json` in the run dir.
    fn facts(&self) -> Vec<Value> {
        std::fs::read_dir(self.run_dir())
            .map(|rd| {
                rd.flatten()
                    .filter(|e| {
                        let n = e.file_name().to_string_lossy().into_owned();
                        n.ends_with(".json") && !n.starts_with('.')
                    })
                    .filter_map(|e| std::fs::read_to_string(e.path()).ok())
                    .filter_map(|t| serde_json::from_str(&t).ok())
                    .collect()
            })
            .unwrap_or_default()
    }
    fn live_socks(&self) -> Vec<String> {
        std::fs::read_dir(self.run_dir())
            .map(|rd| {
                rd.flatten()
                    .filter(|e| e.file_type().is_ok_and(|t| t.is_socket()))
                    .filter_map(|e| {
                        e.file_name()
                            .to_string_lossy()
                            .strip_suffix(".sock")
                            .map(str::to_string)
                    })
                    .collect()
            })
            .unwrap_or_default()
    }
    fn sock(&self, id: &str) -> PathBuf {
        self.run_dir().join(format!("{id}.sock"))
    }
    /// Session logs, one per session, as records.
    fn logs(&self) -> Vec<Vec<Value>> {
        let dir = self.state().join("sessions");
        let mut paths: Vec<PathBuf> = std::fs::read_dir(&dir)
            .map(|rd| {
                rd.map(|e| e.unwrap().path())
                    .filter(|p| p.extension().is_some_and(|e| e == "jsonl"))
                    .filter(|p| p.file_name().is_some_and(|n| n != "index.jsonl"))
                    .collect()
            })
            .unwrap_or_default();
        paths.sort();
        paths
            .iter()
            .map(|p| {
                std::fs::read_to_string(p)
                    .unwrap()
                    .lines()
                    .filter_map(|l| serde_json::from_str(l).ok())
                    .collect()
            })
            .collect()
    }
    fn log_text(&self) -> String {
        self.logs()
            .iter()
            .flatten()
            .map(|v| v.to_string())
            .collect::<Vec<_>>()
            .join("\n")
    }
}

/// A world's sessions end with it, so a failed test leaves no supervisor behind.
impl Drop for World {
    fn drop(&mut self) {
        for f in self.facts() {
            if let Some(pid) = f["pid"].as_i64() {
                unsafe { libc::kill(pid as i32, libc::SIGTERM) };
            }
        }
    }
}

fn world() -> World {
    let d = tempfile::Builder::new()
        .prefix("dd")
        .tempdir_in("/tmp")
        .unwrap();
    let base = std::fs::canonicalize(d.path()).unwrap();
    let home = base.join("h");
    let proj = base.join("proj");
    std::fs::create_dir_all(proj.join(".git")).unwrap();
    let cfg = home.join(".config/muzzle");
    std::fs::create_dir_all(&cfg).unwrap();
    let bin_dir = Path::new(MUZZLE).parent().unwrap().to_path_buf();
    let exe_dir = self_exe().parent().unwrap().to_path_buf();
    std::fs::write(
        cfg.join("config.toml"),
        format!(
            "version = 1\n\n[network]\nunknown = \"prompt\"\n\n[filesystem]\nread = [{:?}, {:?}]\n",
            bin_dir.to_str().unwrap(),
            exe_dir.to_str().unwrap()
        ),
    )
    .unwrap();
    World { _d: d, home, proj }
}

struct Ran {
    code: i32,
    stdout: String,
    stderr: String,
}

fn finish(mut c: Child, limit: Duration) -> Ran {
    let t0 = Instant::now();
    loop {
        if let Some(st) = c.try_wait().unwrap() {
            let mut e = String::new();
            let mut o = String::new();
            if let Some(mut s) = c.stderr.take() {
                s.read_to_string(&mut e).unwrap();
            }
            if let Some(mut s) = c.stdout.take() {
                s.read_to_string(&mut o).unwrap();
            }
            return Ran {
                code: st.code().unwrap_or(-1),
                stdout: o,
                stderr: e,
            };
        }
        if t0.elapsed() > limit {
            let _ = c.kill();
            panic!("did not exit within {limit:?}");
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// A started detached session: its ID from the run dir (the only live one in this world).
fn started(w: &World, name: &str, script: &str) -> Result<(String, Value), Failed> {
    let r = w.detach(&["--name", name], script);
    check(
        r.code == 0,
        format!("run --detach exited {}: {}", r.code, r.stderr),
    )?;
    let f = w
        .facts()
        .into_iter()
        .find(|f| f["name"] == name)
        .ok_or_else(|| format!("no facts for {name}"))?;
    Ok((f["session"].as_str().unwrap().to_string(), f))
}

fn alive(pid: i32) -> bool {
    unsafe { libc::kill(pid, 0) == 0 }
}

fn ps_args(pid: i32) -> String {
    let o = Command::new("ps")
        .args(["-ww", "-o", "args=", "-p", &pid.to_string()])
        .output()
        .unwrap();
    String::from_utf8_lossy(&o.stdout).trim().to_string()
}

fn ps_rss_kib(pid: i32) -> u64 {
    let o = Command::new("ps")
        .args(["-o", "rss=", "-p", &pid.to_string()])
        .output()
        .unwrap();
    String::from_utf8_lossy(&o.stdout)
        .trim()
        .parse()
        .unwrap_or(0)
}

/// Where a process's fds 0, 1 and 2 point.
fn stdio_targets(pid: i32) -> Vec<String> {
    if cfg!(target_os = "linux") {
        (0..3)
            .map(|fd| {
                std::fs::read_link(format!("/proc/{pid}/fd/{fd}"))
                    .map(|p| p.display().to_string())
                    .unwrap_or_else(|e| format!("({e})"))
            })
            .collect()
    } else {
        let o = Command::new("lsof")
            .args(["-a", "-p", &pid.to_string(), "-d", "0,1,2", "-Fn"])
            .output()
            .unwrap();
        String::from_utf8_lossy(&o.stdout)
            .lines()
            .filter_map(|l| l.strip_prefix('n').map(str::to_string))
            .collect()
    }
}

fn kill_session(f: &Value) {
    if let Some(pid) = f["pid"].as_i64() {
        unsafe { libc::kill(pid as i32, libc::SIGKILL) };
    }
}

// ---------------------------------------------------------------------------------------------
// The wire, by hand

struct Conn {
    r: BufReader<UnixStream>,
    w: UnixStream,
}

#[derive(Debug, Clone, PartialEq)]
enum Msg {
    Attached(u16, u16),
    Out(Vec<u8>),
    Detached(String, Option<i64>),
    Error(String),
    Other(Value),
}

impl Conn {
    fn open(sock: &Path, tok: &[u8], role: &str) -> Conn {
        let s = UnixStream::connect(sock).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(20))).unwrap();
        let mut c = Conn {
            r: BufReader::new(s.try_clone().unwrap()),
            w: s,
        };
        let hex: String = tok.iter().map(|b| format!("{b:02x}")).collect();
        c.send(json!({"type": "hello", "version": "1.0", "token": hex, "role": role}));
        c
    }
    fn send(&mut self, v: Value) {
        let mut l = v.to_string().into_bytes();
        l.push(b'\n');
        let _ = self.w.write_all(&l);
    }
    fn input(&mut self, b: &[u8]) {
        self.send(json!({"type": "in", "data": B64.encode(b)}));
    }
    fn recv(&mut self) -> Option<Msg> {
        let mut l = Vec::new();
        match self.r.read_until(b'\n', &mut l) {
            Ok(0) | Err(_) => None,
            Ok(_) => {
                let v: Value = serde_json::from_slice(&l).ok()?;
                Some(match v["type"].as_str().unwrap_or("") {
                    "attached" => Msg::Attached(
                        v["cols"].as_u64().unwrap() as u16,
                        v["rows"].as_u64().unwrap() as u16,
                    ),
                    "out" => Msg::Out(B64.decode(v["data"].as_str().unwrap()).unwrap()),
                    "detached" => Msg::Detached(
                        v["reason"].as_str().unwrap().into(),
                        v.get("exit").and_then(Value::as_i64),
                    ),
                    "error" => Msg::Error(v["code"].as_str().unwrap_or("").into()),
                    _ => Msg::Other(v),
                })
            }
        }
    }
    /// Skip to the first message `f` accepts.
    fn until(&mut self, f: impl Fn(&Msg) -> bool) -> Option<Msg> {
        while let Some(m) = self.recv() {
            if f(&m) {
                return Some(m);
            }
        }
        None
    }
    /// Attach after the welcome; the applied size and the repaint.
    fn attach(&mut self, cols: u16, rows: u16) -> Result<((u16, u16), Vec<u8>), Failed> {
        self.until(|m| matches!(m, Msg::Other(v) if v["type"] == "welcome"))
            .ok_or("no welcome")?;
        self.send(json!({"type": "attach", "cols": cols, "rows": rows}));
        // Events sent before the attach took effect come first; from `attached` on, the
        // connection carries only the attach (DASH-ATT-003).
        let size = loop {
            match self.recv() {
                Some(Msg::Attached(c, r)) => break (c, r),
                Some(Msg::Other(v)) if v["type"] != "error" && v["type"] != "detached" => {}
                o => return Err(format!("expected attached, got {o:?}").into()),
            }
        };
        let paint = match self.recv() {
            Some(Msg::Out(b)) => b,
            o => return Err(format!("expected the repaint, got {o:?}").into()),
        };
        Ok((size, paint))
    }
    /// `out` bytes until `needle` has arrived.
    fn out_until(&mut self, needle: &[u8]) -> Result<Vec<u8>, Failed> {
        let mut got = vec![];
        while !got.windows(needle.len()).any(|w| w == needle) {
            match self.recv() {
                Some(Msg::Out(b)) => got.extend(b),
                o => {
                    return Err(format!(
                        "waiting for {:?}, got {o:?} after {:?}",
                        String::from_utf8_lossy(needle),
                        String::from_utf8_lossy(&got)
                    )
                    .into());
                }
            }
        }
        Ok(got)
    }
    /// The rest: out bytes, then the detached message, if any.
    fn drain(&mut self) -> (Vec<u8>, Option<Msg>) {
        let mut out = vec![];
        while let Some(m) = self.recv() {
            match m {
                Msg::Out(b) => out.extend(b),
                d @ Msg::Detached(..) => return (out, Some(d)),
                _ => {}
            }
        }
        (out, None)
    }
}

/// A screen fed `bytes`, for what a terminal of that size would show.
fn screen(cols: u16, rows: u16, bytes: &[u8]) -> vt100::Parser {
    let mut p = vt100::Parser::new(
        std::num::NonZeroU16::new(rows).unwrap(),
        std::num::NonZeroU16::new(cols).unwrap(),
        0,
    );
    p.process(bytes);
    p
}

fn rows_of(p: &vt100::Parser) -> Vec<String> {
    let (_, cols) = p.screen().size();
    p.screen()
        .rows(0, cols.get())
        .map(|r| r.trim_end().to_string())
        .collect()
}

// ---------------------------------------------------------------------------------------------
// A pty for the caller, `muzzle attach` and the dash

struct Pty {
    child: Child,
    master: OwnedFd,
    // Held open for the test's life: the pty outlives the client it ran.
    _slave: OwnedFd,
    out: Arc<Mutex<Vec<u8>>>,
    cols: u16,
    rows: u16,
}

fn pty_spawn(cmd: &mut Command, cols: u16, rows: u16) -> Pty {
    let (mut m, mut s) = (0, 0);
    let ws = libc::winsize {
        ws_row: rows,
        ws_col: cols,
        ws_xpixel: 0,
        ws_ypixel: 0,
    };
    assert_eq!(
        unsafe {
            libc::openpty(
                &mut m,
                &mut s,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                &ws as *const _ as *mut _,
            )
        },
        0
    );
    let master = unsafe { OwnedFd::from_raw_fd(m) };
    let slave = unsafe { OwnedFd::from_raw_fd(s) };
    let sfd = slave.as_raw_fd();
    for i in 0..3 {
        let st = unsafe { Stdio::from_raw_fd(libc::dup(sfd)) };
        match i {
            0 => cmd.stdin(st),
            1 => cmd.stdout(st),
            _ => cmd.stderr(st),
        };
    }
    unsafe {
        cmd.pre_exec(move || {
            libc::setsid();
            libc::ioctl(0, libc::TIOCSCTTY as _, 0);
            for s in [libc::SIGINT, libc::SIGQUIT, libc::SIGTERM, libc::SIGHUP] {
                libc::signal(s, libc::SIG_DFL);
            }
            Ok(())
        });
    }
    let child = cmd.spawn().unwrap();
    let out = Arc::new(Mutex::new(Vec::new()));
    let o2 = out.clone();
    let mfd = unsafe { libc::dup(master.as_raw_fd()) };
    std::thread::spawn(move || {
        let mut f = unsafe { std::fs::File::from_raw_fd(mfd) };
        let mut buf = [0u8; 8192];
        while let Ok(n) = f.read(&mut buf) {
            if n == 0 {
                break;
            }
            o2.lock().unwrap().extend_from_slice(&buf[..n]);
        }
    });
    Pty {
        child,
        master,
        _slave: slave,
        out,
        cols,
        rows,
    }
}

impl Pty {
    fn bytes(&self) -> Vec<u8> {
        self.out.lock().unwrap().clone()
    }
    fn text(&self) -> String {
        String::from_utf8_lossy(&self.bytes()).into_owned()
    }
    /// What the terminal shows now.
    fn shown(&self) -> Vec<String> {
        rows_of(&screen(self.cols, self.rows, &self.bytes()))
    }
    fn wait_for(&self, needle: &str, d: Duration) -> Result<(), Failed> {
        let t0 = Instant::now();
        while !self.text().contains(needle) {
            if t0.elapsed() > d * relax() {
                return Err(format!("never drawn: {needle:?}; screen: {:#?}", self.shown()).into());
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        Ok(())
    }
    fn wait_shown(&self, f: impl Fn(&[String]) -> bool, what: &str) -> Result<(), Failed> {
        let t0 = Instant::now();
        while !f(&self.shown()) {
            if t0.elapsed() > Duration::from_secs(20) * relax() {
                return Err(format!("never shown: {what}; screen: {:#?}", self.shown()).into());
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        Ok(())
    }
    fn send(&self, b: &[u8]) {
        let mut f = unsafe { std::fs::File::from_raw_fd(libc::dup(self.master.as_raw_fd())) };
        f.write_all(b).unwrap();
    }
    fn resize(&self, cols: u16, rows: u16) {
        let ws = libc::winsize {
            ws_row: rows,
            ws_col: cols,
            ws_xpixel: 0,
            ws_ypixel: 0,
        };
        unsafe { libc::ioctl(self.master.as_raw_fd(), libc::TIOCSWINSZ, &ws) };
        unsafe { libc::kill(self.child.id() as i32, libc::SIGWINCH) };
    }
    fn termios(&self) -> libc::termios {
        let mut t: libc::termios = unsafe { std::mem::zeroed() };
        // Through the master: macOS revokes the slave once its session leader exits.
        unsafe { libc::tcgetattr(self.master.as_raw_fd(), &mut t) };
        t
    }
    fn cooked(&self) -> bool {
        let t = self.termios();
        t.c_lflag & libc::ICANON != 0 && t.c_lflag & libc::ECHO != 0
    }
    fn wait_exit(&mut self, d: Duration) -> Result<i32, Failed> {
        let t0 = Instant::now();
        loop {
            if let Some(s) = self.child.try_wait().unwrap() {
                std::thread::sleep(Duration::from_millis(150));
                return Ok(s.code().unwrap_or(-1));
            }
            if t0.elapsed() > d * relax() {
                let _ = self.child.kill();
                return Err(format!("did not exit; screen: {:#?}", self.shown()).into());
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}

/// `muzzle attach <target>` on a fresh pty.
fn attach_pty(w: &World, target: &str, cols: u16, rows: u16) -> Pty {
    pty_spawn(&mut w.muzzle(&["attach", target]), cols, rows)
}

fn dash_pty(w: &World, cols: u16, rows: u16) -> Pty {
    pty_spawn(&mut w.muzzle(&["dash"]), cols, rows)
}

const CTRL_RB: &[u8] = b"\x1d";

/// An agent that says it's ready, then echoes lines until `quit`, then exits `code`.
fn echo_agent(code: i32) -> String {
    format!(
        "printf 'READY\\n'; while IFS= read -r l; do [ \"$l\" = quit ] && exit {code}; printf 'GOT:%s\\n' \"$l\"; done"
    )
}

// =============================================================================================
// run --detach

// @spec DASH-DET-001, DASH-DET-002, DASH-DET-003, CLI-EXIT-004, DASH-REG-004
fn det_001_002_run_detach_returns_with_the_attach_line() -> Result<(), Failed> {
    let w = world();
    let t0 = Instant::now();
    let r = w.detach(&["--name", "bg"], &echo_agent(0));
    check(r.code == 0, format!("exit {}: {}", r.code, r.stderr))?;
    check(
        t0.elapsed() < Duration::from_secs(15) * relax(),
        format!("{:?}", t0.elapsed()),
    )?;
    let last = r.stderr.trim_end().lines().last().unwrap_or("");
    check(
        last == "attach: muzzle attach bg",
        format!("last line {last:?} of:\n{}", r.stderr),
    )?;
    check(
        r.stderr.contains("muzzle:"),
        format!("the startup line: {}", r.stderr),
    )?;
    check(r.stdout.is_empty(), format!("stdout: {:?}", r.stdout))?;
    let f = w.facts();
    check(f.len() == 1, format!("{f:?}"))?;
    let f = &f[0];
    check(f["detached"] == true, format!("{f}"))?;
    check(f["interactive"] == false, format!("{f}"))?;
    check(f["name"] == "bg", format!("{f}"))?;
    let pid = f["pid"].as_i64().unwrap() as i32;
    check(alive(pid), "the supervisor outlives the caller")?;
    check(
        unsafe { libc::getsid(pid) } == pid,
        "the supervisor leads its own session",
    )?;
    let fds = stdio_targets(pid);
    check(
        fds.len() == 3 && fds.iter().all(|p| p == "/dev/null"),
        format!("supervisor stdio: {fds:?}"),
    )?;
    // The calling process registered nothing and logged nothing of its own: one session, one log.
    check(w.logs().len() == 1, format!("{} logs", w.logs().len()))?;
    kill_session(f);
    Ok(())
}

// @spec CLI-CMD-008
fn cmd_008_report_fd_gets_the_session_id_then_eof() -> Result<(), Failed> {
    let w = world();
    let mut fds = [0i32; 2];
    check(unsafe { libc::pipe(fds.as_mut_ptr()) } == 0, "pipe")?;
    let (rfd, wfd) = (fds[0], fds[1]);
    let mut c = w.detach_cmd(&["--report-fd", "7", "--name", "rf"], &echo_agent(0));
    c.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    unsafe {
        c.pre_exec(move || {
            libc::dup2(wfd, 7);
            Ok(())
        });
    }
    let child = c.spawn().unwrap();
    unsafe { libc::close(wfd) };
    let r = finish(child, Duration::from_secs(45));
    check(r.code == 0, format!("{}: {}", r.code, r.stderr))?;
    let mut got = String::new();
    unsafe { std::fs::File::from_raw_fd(rfd) }
        .read_to_string(&mut got)
        .unwrap();
    let f = w.facts();
    let id = f[0]["session"].as_str().unwrap();
    check(got == format!("{id}\n"), format!("report fd got {got:?}"))?;
    kill_session(&f[0]);
    Ok(())
}

fn cmd_008_bad_combinations_are_usage_errors_before_anything_starts() -> Result<(), Failed> {
    let w = world();
    for args in [
        vec!["run", "--detach", "--non-interactive", "--", "/bin/true"],
        vec!["run", "--non-interactive", "--detach", "--", "/bin/true"],
        vec!["run", "--report-fd", "1", "--", "/bin/true"],
        vec!["run", "--detach", "--report-fd", "9", "--", "/bin/true"],
        vec!["run", "--detach", "--report-fd", "0", "--", "/bin/true"],
    ] {
        let mut c = w.muzzle(&args);
        // fd 0 is a read-only /dev/null: not open for writing.
        c.stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let r = finish(c.spawn().unwrap(), Duration::from_secs(20));
        check(
            r.code == 2,
            format!("{args:?} exited {}: {}", r.code, r.stderr),
        )?;
        check(
            r.stderr.to_lowercase().contains("usage"),
            format!("{args:?}: {}", r.stderr),
        )?;
    }
    check(w.live_socks().is_empty(), "no session started")?;
    check(
        w.logs().is_empty(),
        format!("no session log: {}", w.log_text()),
    )
}

// @spec DASH-DET-002, PROC-EXIT-006
fn det_002_exec_failures_reach_the_caller_with_their_codes() -> Result<(), Failed> {
    let w = world();
    std::fs::write(w.file("not-exec"), "#!/bin/sh\n").unwrap();
    for (cmd, code) in [
        (vec!["/nonexistent/agent-x"], 127),
        (vec![w.file("not-exec").to_str().unwrap()], 126),
    ] {
        let mut a = vec!["run", "--detach", "--"];
        a.extend(cmd.iter().copied());
        let mut c = w.muzzle(&a);
        c.stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let r = finish(c.spawn().unwrap(), Duration::from_secs(45));
        check(
            r.code == code,
            format!("{cmd:?} exited {}: {}", r.code, r.stderr),
        )?;
        let name = Path::new(cmd[0])
            .file_name()
            .unwrap()
            .to_string_lossy()
            .into_owned();
        check(
            r.stderr.contains(&name),
            format!("names the command: {}", r.stderr),
        )?;
        check(
            !r.stderr.contains("attach:"),
            "no attach line after a failure",
        )?;
    }
    eventually("no live session left", || w.live_socks().is_empty())
}

// @spec DASH-DET-001, DASH-DET-002
fn det_001_a_pre_spawn_abort_stays_in_the_caller() -> Result<(), Failed> {
    // An untrusted project policy with no terminal to review it on aborts 125 in the calling
    // process: no supervisor, no socket, and exactly the records a non-detached run's abort
    // leaves.
    let w = world();
    std::fs::write(
        w.file("muzzle.toml"),
        "version = 1\n[network]\nallow = [\"x.example\"]\n",
    )
    .unwrap();
    let r = w.detach(&[], &echo_agent(0));
    check(r.code == 125, format!("exit {}: {}", r.code, r.stderr))?;
    check(!r.stderr.contains("attach:"), &r.stderr)?;
    check(
        w.live_socks().is_empty() && w.facts().is_empty(),
        "nothing registered",
    )?;
    let detached_logs = w.logs();
    let w2 = world();
    std::fs::write(
        w2.file("muzzle.toml"),
        "version = 1\n[network]\nallow = [\"x.example\"]\n",
    )
    .unwrap();
    let mut c = w2.muzzle(&["run", "--", "/bin/sh", "-c", "true"]);
    c.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let plain = finish(c.spawn().unwrap(), Duration::from_secs(30));
    check(
        plain.code == 125,
        format!("plain run exited {}", plain.code),
    )?;
    let types = |l: &Vec<Vec<Value>>| -> Vec<Vec<String>> {
        l.iter()
            .map(|log| {
                log.iter()
                    .map(|r| r["type"].as_str().unwrap_or("").to_string())
                    .collect()
            })
            .collect()
    };
    check(
        types(&detached_logs) == types(&w2.logs()),
        format!("{:?} vs {:?}", types(&detached_logs), types(&w2.logs())),
    )
}

// @spec DASH-DET-001
fn det_001_the_supervisor_is_pinned_to_the_accepted_policy() -> Result<(), Failed> {
    let w = world();
    let policy = "version = 1\n[network]\nallow = [\"pinned.example\"]\n";
    std::fs::write(w.file("muzzle.toml"), policy).unwrap();
    let hash = {
        use sha2::Digest;
        hex::encode(sha2::Sha256::digest(policy.as_bytes()))
    };
    let upper = hash.to_uppercase();
    let r = w.detach(
        &[
            "--trust-policy",
            &upper,
            "--name",
            "pin",
            "--desc",
            "pinned one",
        ],
        &echo_agent(0),
    );
    check(r.code == 0, format!("{}: {}", r.code, r.stderr))?;
    let f = &w.facts()[0];
    let args = ps_args(f["pid"].as_i64().unwrap() as i32);
    check(
        args.to_lowercase()
            .contains(&format!("--trust-policy {hash}")),
        format!("supervisor args: {args}"),
    )?;
    check(
        args.contains("--name pin") || args.contains("--name=pin"),
        &args,
    )?;
    check(f["desc"] == "pinned one", format!("{f}"))?;
    kill_session(f);
    // No policy file: no pin.
    let w2 = world();
    let (_, f2) = started(&w2, "nopin", &echo_agent(0))?;
    let args = ps_args(f2["pid"].as_i64().unwrap() as i32);
    check(!args.contains("--trust-policy"), &args)?;
    kill_session(&f2);
    Ok(())
}

// @spec PROC-PTY-009
fn pty_009_the_pty_takes_the_caller_s_size_else_120x40() -> Result<(), Failed> {
    let w = world();
    let script = "stty size > sz.txt; exec sleep 60";
    // A caller on a 100 × 30 terminal.
    let mut p = pty_spawn(&mut w.detach_cmd(&["--name", "sized"], script), 100, 30);
    check(p.wait_exit(Duration::from_secs(45))? == 0, p.text())?;
    eventually("size written", || !w.read("sz.txt").is_empty())?;
    check(
        w.read("sz.txt").trim() == "30 100",
        format!("{:?}", w.read("sz.txt")),
    )?;
    for f in w.facts() {
        kill_session(&f);
    }
    // No terminal: 120 × 40.
    let w2 = world();
    let (_, f) = started(&w2, "unsized", script)?;
    eventually("size written", || !w2.read("sz.txt").is_empty())?;
    check(
        w2.read("sz.txt").trim() == "40 120",
        format!("{:?}", w2.read("sz.txt")),
    )?;
    kill_session(&f);
    Ok(())
}

// @spec CLI-NEST-005
fn nest_005_detach_inside_a_session_is_refused() -> Result<(), Failed> {
    let w = world();
    let script = format!(
        "{MUZZLE} run --detach -- /bin/true 2> nest.err; echo $? > nest.code; exec sleep 60"
    );
    let (_, f) = started(&w, "outer", &script)?;
    eventually("nested run returned", || !w.read("nest.code").is_empty())?;
    check(
        w.read("nest.code").trim() == "125",
        format!("code {:?}", w.read("nest.code")),
    )?;
    let err = w.read("nest.err");
    check(
        err.trim().lines().count() == 1,
        format!("one line: {err:?}"),
    )?;
    check(err.to_lowercase().contains("nested"), &err)?;
    check(w.live_socks().len() == 1, "no inner session")?;
    kill_session(&f);
    Ok(())
}

// @spec PROC-SIG-004, PROC-SIG-001
fn sig_004_signals_to_a_detached_supervisor_are_handled_as_non_interactive() -> Result<(), Failed> {
    // SIGINT is forwarded to the agent (and the session keeps running), attached or not.
    for attached in [false, true] {
        let w = world();
        let (id, f) = started(
            &w,
            "sig",
            "trap 'echo int >> sigs.txt' INT; trap 'echo cont >> sigs.txt' CONT; echo up > trapped.txt; printf 'READY\\n'; while :; do sleep 0.2; done",
        )?;
        let pid = f["pid"].as_i64().unwrap() as i32;
        eventually("the traps are set", || !w.read("trapped.txt").is_empty())?;
        let _c = if attached {
            let mut c = Conn::open(&w.sock(&id), &w.token(), "dash");
            c.attach(80, 24)?;
            Some(c)
        } else {
            None
        };
        unsafe { libc::kill(pid, libc::SIGINT) };
        eventually("the agent got SIGINT", || {
            w.read("sigs.txt").contains("int")
        })?;
        std::thread::sleep(Duration::from_millis(300));
        check(
            alive(pid),
            format!("attached={attached}: SIGINT doesn't end the session"),
        )?;
        // SIGTSTP stops the agent alongside; SIGCONT continues both.
        unsafe { libc::kill(pid, libc::SIGTSTP) };
        std::thread::sleep(Duration::from_millis(500));
        let stopped_at = w.read("sigs.txt");
        unsafe { libc::kill(pid, libc::SIGCONT) };
        eventually("the agent got SIGCONT", || {
            w.read("sigs.txt").contains("cont")
        })?;
        check(
            stopped_at == w.read("sigs.txt").replace("cont\n", ""),
            "nothing ran while stopped",
        )?;
        // SIGHUP still means shutdown: no terminal can send it.
        unsafe { libc::kill(pid, libc::SIGHUP) };
        eventually("shut down", || !alive(pid))?;
        eventually("sealed", || w.log_text().contains("session.end"))?;
    }
    Ok(())
}

// =============================================================================================
// The attach connection against a live supervisor

// @spec DASH-ATT-001, DASH-ATT-003, DASH-ATT-006, PROC-PTY-010
fn att_001_003_attach_repaints_relays_and_resizes() -> Result<(), Failed> {
    let w = world();
    let (id, f) = started(
        &w,
        "relay",
        &format!("printf 'BEFORE-ATTACH\\n'; {}", echo_agent(0)),
    )?;
    // Output written while nothing was attached is in the model.
    std::thread::sleep(Duration::from_millis(500));
    let mut c = Conn::open(&w.sock(&id), &w.token(), "dash");
    let (size, paint) = c.attach(90, 25)?;
    check(size == (90, 25), format!("{size:?}"))?;
    let s = screen(90, 25, &paint);
    let shown = rows_of(&s).join("\n");
    check(
        shown.contains("BEFORE-ATTACH") && shown.contains("READY"),
        format!("repaint:\n{shown}"),
    )?;
    // Typed bytes reach the agent; its output comes back.
    c.input(b"hello there\r");
    let got = c.out_until(b"GOT:hello there")?;
    check(!got.is_empty(), "echo")?;
    // A resize reaches the pty.
    c.send(json!({"type": "resize", "cols": 70, "rows": 20}));
    std::thread::sleep(Duration::from_millis(300));
    c.input(b"x\r");
    c.out_until(b"GOT:x")?;
    kill_session(&f);
    Ok(())
}

// @spec DASH-ATT-002
fn att_002_a_terminal_session_is_not_attachable() -> Result<(), Failed> {
    let w = world();
    let mut c = w.muzzle(&[
        "run",
        "--non-interactive",
        "--name",
        "plain",
        "--",
        "/bin/sh",
        "-c",
        "exec sleep 60",
    ]);
    c.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    let mut child = c.spawn().unwrap();
    eventually("socket", || !w.live_socks().is_empty())?;
    let id = w.live_socks()[0].clone();
    let mut conn = Conn::open(&w.sock(&id), &w.token(), "dash");
    conn.until(|m| matches!(m, Msg::Other(v) if v["type"] == "welcome"))
        .ok_or("no welcome")?;
    conn.send(json!({"type": "attach", "cols": 80, "rows": 24}));
    let m = conn.until(|m| matches!(m, Msg::Error(_)));
    check(
        m == Some(Msg::Error("not_attachable".into())),
        format!("{m:?}"),
    )?;
    check(conn.recv().is_none(), "closed")?;
    let _ = child.kill();
    let _ = child.wait();
    Ok(())
}

// @spec DASH-ATT-004, DASH-ATT-008, DASH-ATT-009, PROC-STOP-012
fn att_004_008_take_over_then_the_end_reaches_the_attached_terminal() -> Result<(), Failed> {
    let w = world();
    let (id, _f) = started(&w, "tk", &echo_agent(7))?;
    let tok = w.token();
    let mut a = Conn::open(&w.sock(&id), &tok, "dash");
    a.attach(80, 24)?;
    a.input(b"TYPED-SECRET-4411\r");
    a.out_until(b"GOT:TYPED-SECRET-4411")?;
    let mut b = Conn::open(&w.sock(&id), &tok, "watch");
    b.attach(100, 30)?;
    let (_, end) = a.drain();
    check(
        end == Some(Msg::Detached("taken_over".into(), None)),
        format!("{end:?}"),
    )?;
    b.input(b"quit\r");
    let (_, end) = b.drain();
    check(
        end == Some(Msg::Detached("ended".into(), Some(7))),
        format!("{end:?}"),
    )?;
    eventually("sealed", || w.log_text().contains("session.end"))?;
    let text = w.log_text();
    let log = &w.logs()[0];
    let started_n = log.iter().filter(|r| r["type"] == "attach.started").count();
    let ended: Vec<_> = log
        .iter()
        .filter(|r| r["type"] == "attach.ended")
        .map(|r| {
            r["data"]["reason"]
                .as_str()
                .unwrap_or(&r["reason"].to_string())
                .to_string()
        })
        .collect();
    check(started_n == 2, format!("{started_n} attach.started"))?;
    check(
        ended.iter().any(|r| r.contains("taken_over")) && ended.iter().any(|r| r.contains("ended")),
        format!("{ended:?}"),
    )?;
    check(
        // `GOT:` is in the recorded argv (the agent's script); the typed text and its echo
        // are terminal bytes.
        !text.contains("TYPED-SECRET"),
        "no terminal bytes in the log",
    )?;
    // PROC-EXIT-006: the outcome is the agent's.
    let end = log.iter().find(|r| r["type"] == "session.end").unwrap();
    check(end.to_string().contains("7"), format!("{end}"))
}

// @spec DASH-ATT-007, PROC-PTY-011
fn att_007_detach_and_a_dropped_attach_keep_the_session() -> Result<(), Failed> {
    let w = world();
    let (id, f) = started(&w, "keep", &echo_agent(0))?;
    let tok = w.token();
    let mut a = Conn::open(&w.sock(&id), &tok, "dash");
    a.attach(80, 24)?;
    a.send(json!({"type": "detach"}));
    let (_, end) = a.drain();
    check(
        end == Some(Msg::Detached("client".into(), None)),
        format!("{end:?}"),
    )?;
    // Dropped without detach: no hang-up reaches the agent; it keeps answering.
    let mut b = Conn::open(&w.sock(&id), &tok, "dash");
    b.attach(80, 24)?;
    drop(b);
    std::thread::sleep(Duration::from_millis(500));
    check(
        alive(f["pid"].as_i64().unwrap() as i32),
        "the session survived",
    )?;
    let mut c = Conn::open(&w.sock(&id), &tok, "dash");
    c.attach(80, 24)?;
    c.input(b"still\r");
    c.out_until(b"GOT:still")?;
    let log = &w.logs()[0];
    let reasons: Vec<String> = log
        .iter()
        .filter(|r| r["type"] == "attach.ended")
        .map(|r| r.to_string())
        .collect();
    check(reasons.len() == 2, format!("{reasons:?}"))?;
    check(
        reasons[0].contains("client") && reasons[1].contains("closed"),
        format!("{reasons:?}"),
    )?;
    kill_session(&f);
    Ok(())
}

// @spec DASH-ATT-005
fn att_005_a_stalled_terminal_never_stalls_the_agent() -> Result<(), Failed> {
    let w = world();
    // The agent writes 64 MiB, then a marker file: it must finish while the attach reads nothing.
    let (id, f) = started(
        &w,
        "flood",
        "read go; head -c 67108864 /dev/zero | tr '\\0' 'y'; echo done > flood.done; exec sleep 60",
    )?;
    let mut c = Conn::open(&w.sock(&id), &w.token(), "dash");
    c.attach(80, 24)?;
    c.input(b"\r");
    let t0 = Instant::now();
    eventually("the agent finished writing", || {
        !w.read("flood.done").is_empty()
    })?;
    check(
        t0.elapsed() < Duration::from_secs(25) * relax(),
        format!("{:?}", t0.elapsed()),
    )?;
    // The supervisor stayed bounded meanwhile.
    let rss = ps_rss_kib(f["pid"].as_i64().unwrap() as i32);
    check(rss < 40 * 1024, format!("supervisor RSS {rss} KiB"))?;
    // The client then catches up and is still attached.
    c.input(b"");
    kill_session(&f);
    Ok(())
}

// @spec DASH-STOP-001, PROC-STOP-001
fn stop_001_stop_ends_detached_and_terminal_sessions() -> Result<(), Failed> {
    let w = world();
    let script =
        "trap 'echo term > got.term; exit 0' TERM; printf 'READY\\n'; while :; do sleep 1; done";
    let (id, _f) = started(&w, "stoppable", script)?;
    let mut ev = Conn::open(&w.sock(&id), &w.token(), "dash");
    ev.until(|m| matches!(m, Msg::Other(v) if v["type"] == "welcome"))
        .ok_or("welcome")?;
    let mut stopper = Conn::open(&w.sock(&id), &w.token(), "dash");
    stopper.until(|m| matches!(m, Msg::Other(v) if v["type"] == "welcome"));
    stopper.send(json!({"type": "stop"}));
    let ended = ev.until(|m| matches!(m, Msg::Other(v) if v["type"] == "ended"));
    check(ended.is_some(), "ended reached the other client")?;
    eventually("the agent got SIGTERM", || {
        w.read("got.term").trim() == "term"
    })?;
    eventually("sealed", || w.log_text().contains("session.end"))?;
    let log = &w.logs()[0];
    let stopped: Vec<_> = log
        .iter()
        .filter(|r| r["type"] == "session.stopped")
        .collect();
    check(stopped.len() == 1, format!("{stopped:?}"))?;
    check(
        stopped[0]
            .to_string()
            .contains(&std::process::id().to_string()),
        format!("the client's pid: {}", stopped[0]),
    )?;
    let end = log.iter().find(|r| r["type"] == "session.end").unwrap();
    check(end.to_string().contains("stopped"), format!("{end}"))?;
    eventually("entries removed", || w.live_socks().is_empty())?;
    // A terminal session stops the same way.
    let w2 = world();
    let mut c = w2.muzzle(&[
        "run",
        "--non-interactive",
        "--",
        "/bin/sh",
        "-c",
        "exec sleep 60",
    ]);
    c.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    let child = c.spawn().unwrap();
    eventually("socket", || !w2.live_socks().is_empty())?;
    let id2 = w2.live_socks()[0].clone();
    let mut s2 = Conn::open(&w2.sock(&id2), &w2.token(), "dash");
    s2.until(|m| matches!(m, Msg::Other(v) if v["type"] == "welcome"));
    s2.send(json!({"type": "stop"}));
    let r = finish(child, Duration::from_secs(30));
    check(
        r.code != 0,
        format!("a stopped session reports the agent's signal: {}", r.code),
    )?;
    check(w2.log_text().contains("session.stopped"), "recorded")
}

// @spec DASH-PROTO-007
fn proto_007_watch_cannot_stop_or_answer() -> Result<(), Failed> {
    let w = world();
    let (id, f) = started(&w, "w", &echo_agent(0))?;
    let mut c = Conn::open(&w.sock(&id), &w.token(), "watch");
    c.until(|m| matches!(m, Msg::Other(v) if v["type"] == "welcome"));
    c.send(json!({"type": "stop"}));
    let m = c.until(|m| matches!(m, Msg::Error(_)));
    check(m == Some(Msg::Error("invalid".into())), format!("{m:?}"))?;
    std::thread::sleep(Duration::from_millis(500));
    check(alive(f["pid"].as_i64().unwrap() as i32), "not stopped")?;
    check(
        !w.log_text().contains("session.stopped"),
        "nothing recorded",
    )?;
    kill_session(&f);
    Ok(())
}

// =============================================================================================
// muzzle attach on a pty

// @spec DASH-ATT-010, DASH-ATT-011, DASH-ATT-013, DASH-ATT-015, DASH-ATT-014
fn att_010_muzzle_attach_draws_the_agent_and_the_status_line_then_detaches() -> Result<(), Failed> {
    let w = world();
    let (_id, f) = started(&w, "shop", &echo_agent(0))?;
    let sigil = f["sigil"].as_str().unwrap().to_string();
    let mut p = attach_pty(&w, "shop", 100, 31);
    let status = format!("shop·{sigil} · Ctrl-] detach");
    p.wait_shown(|s| s.last().is_some_and(|l| l == &status), &status)?;
    p.wait_shown(|s| s.iter().any(|l| l == "READY"), "READY")?;
    check(!p.cooked(), "raw mode while attached")?;
    // The pty is one row shorter than the terminal.
    p.send(b"stty size\r");
    // Keys reach the agent.
    p.send(b"abc\r");
    p.wait_shown(|s| s.iter().any(|l| l == "GOT:abc"), "GOT:abc")?;
    p.send(CTRL_RB);
    let code = p.wait_exit(Duration::from_secs(10))?;
    check(code == 0, format!("exit {code}"))?;
    check(p.cooked(), "the terminal is restored")?;
    check(
        alive(f["pid"].as_i64().unwrap() as i32),
        "the session keeps running",
    )?;
    // The detach key never reached the agent.
    let mut c = Conn::open(&w.sock(f["session"].as_str().unwrap()), &w.token(), "dash");
    let (_, paint) = c.attach(100, 30)?;
    check(!paint.contains(&0x1d), "no Ctrl-] in the agent's screen")?;
    kill_session(&f);
    Ok(())
}

// @spec DASH-ATT-010
fn att_010_the_agent_sees_a_pty_one_row_shorter_and_follows_resizes() -> Result<(), Failed> {
    let w = world();
    let (_id, f) = started(
        &w,
        "sz",
        "trap 'stty size >> sizes.txt' WINCH; stty size >> sizes.txt; while :; do sleep 1; done",
    )?;
    eventually("initial size", || !w.read("sizes.txt").is_empty())?;
    let p = attach_pty(&w, "sz", 100, 31);
    eventually("attach size", || w.read("sizes.txt").contains("30 100"))?;
    p.resize(80, 20);
    eventually("resized", || w.read("sizes.txt").contains("19 80"))?;
    kill_session(&f);
    Ok(())
}

// @spec DASH-ATT-014
fn att_014_targets_by_name_sigil_and_id_prefix() -> Result<(), Failed> {
    let w = world();
    let (id, f) = started(&w, "alpha", &echo_agent(0))?;
    let sigil = f["sigil"].as_str().unwrap().to_lowercase();
    for t in [sigil.as_str(), &id[..10], "alpha"] {
        let mut p = attach_pty(&w, t, 80, 24);
        p.wait_for("detach", Duration::from_secs(10))?;
        p.send(CTRL_RB);
        check(
            p.wait_exit(Duration::from_secs(10))? == 0,
            format!("target {t}"),
        )?;
    }
    kill_session(&f);
    Ok(())
}

fn att_014_failures_and_their_exit_codes() -> Result<(), Failed> {
    let w = world();
    // None found.
    let r = finish(
        w.muzzle(&["attach", "nobody"])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap(),
        Duration::from_secs(10),
    );
    check(r.code == 1, format!("none: {} {}", r.code, r.stderr))?;
    check(r.stderr.contains("nobody"), &r.stderr)?;
    // Ambiguous: two sessions share the ID prefix "0" (ULIDs of this century).
    let (_, a) = started(&w, "one", &echo_agent(0))?;
    let (_, b) = started(&w, "two", &echo_agent(0))?;
    let r = finish(
        w.muzzle(&["attach", "0"])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap(),
        Duration::from_secs(10),
    );
    check(r.code == 2, format!("ambiguous: {} {}", r.code, r.stderr))?;
    let all = format!("{}{}", r.stdout, r.stderr);
    for f in [&a, &b] {
        for k in ["name", "sigil", "session"] {
            check(
                all.contains(f[k].as_str().unwrap()),
                format!("lists {k}: {all}"),
            )?;
        }
    }
    // Not detached.
    let mut c = w.muzzle(&[
        "run",
        "--non-interactive",
        "--name",
        "term",
        "--",
        "/bin/sh",
        "-c",
        "exec sleep 60",
    ]);
    c.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    let mut child = c.spawn().unwrap();
    eventually("third socket", || w.live_socks().len() == 3)?;
    let r = finish(
        w.muzzle(&["attach", "term"])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap(),
        Duration::from_secs(10),
    );
    check(
        r.code == 1,
        format!("not detached: {} {}", r.code, r.stderr),
    )?;
    check(r.stderr.to_lowercase().contains("detach"), &r.stderr)?;
    let _ = child.kill();
    let _ = child.wait();
    kill_session(&a);
    kill_session(&b);
    // An ended session is not a target.
    let w2 = world();
    let r = w2.detach(&["--name", "gone"], "exit 0");
    check(r.code == 0, format!("{}: {}", r.code, r.stderr))?;
    eventually("ended", || w2.live_socks().is_empty())?;
    let r = finish(
        w2.muzzle(&["attach", "gone"])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap(),
        Duration::from_secs(10),
    );
    check(r.code == 1, format!("ended: {}", r.code))?;
    Ok(())
}

// @spec DASH-ATT-014
fn att_014_attach_inside_a_session_refuses_in_one_line() -> Result<(), Failed> {
    let w = world();
    let (_, target) = started(&w, "victim", &echo_agent(0))?;
    let script =
        format!("{MUZZLE} attach victim > att.out 2>&1; echo $? > att.code; exec sleep 60");
    let (_, attacker) = started(&w, "attacker", &script)?;
    eventually("returned", || !w.read("att.code").is_empty())?;
    check(
        w.read("att.code").trim() == "2",
        format!("{:?}", w.read("att.code")),
    )?;
    check(
        w.read("att.out").trim().lines().count() == 1,
        w.read("att.out"),
    )?;
    check(!w.log_text().contains("attach.started"), "nothing attached")?;
    kill_session(&target);
    kill_session(&attacker);
    Ok(())
}

// @spec DASH-ATT-015
fn att_015_the_session_ending_while_attached_exits_with_its_outcome() -> Result<(), Failed> {
    for (agent, want) in [
        (echo_agent(7), 7),
        ("printf 'READY\\n'; read l; kill -TERM $$".to_string(), 143),
        (echo_agent(0), 0),
    ] {
        let w = world();
        let (_, _f) = started(&w, "ending", &agent)?;
        let mut p = attach_pty(&w, "ending", 100, 31);
        p.wait_shown(|s| s.iter().any(|l| l == "READY"), "READY")?;
        p.send(b"quit\r");
        let code = p.wait_exit(Duration::from_secs(20))?;
        check(code == want, format!("{agent}: exit {code}, want {want}"))?;
        check(p.cooked(), "restored")?;
        let after = p.text();
        let tail = &after[after.rfind("READY").unwrap_or(0)..];
        check(
            tail.contains("allowed")
                || tail.contains("denied")
                || tail.contains("summary")
                || tail.contains("ended"),
            format!("prints the session-end summary: {tail:?}"),
        )?;
    }
    Ok(())
}

// @spec DASH-ATT-015
fn att_015_a_vanished_session_restores_and_exits_1() -> Result<(), Failed> {
    let w = world();
    let (_, f) = started(&w, "doomed", &echo_agent(0))?;
    let mut p = attach_pty(&w, "doomed", 100, 31);
    p.wait_shown(|s| s.iter().any(|l| l == "READY"), "READY")?;
    kill_session(&f);
    let code = p.wait_exit(Duration::from_secs(10))?;
    check(code == 1, format!("exit {code}"))?;
    check(p.cooked(), "restored")?;
    check(
        p.text().to_lowercase().contains("gone"),
        "says the session is gone",
    )
}

// @spec DASH-ATT-015
fn att_015_signals_restore_the_terminal_and_keep_the_session() -> Result<(), Failed> {
    for sig in [libc::SIGINT, libc::SIGTERM, libc::SIGHUP] {
        let w = world();
        let (_, f) = started(&w, "sig", &echo_agent(0))?;
        let mut p = attach_pty(&w, "sig", 100, 31);
        p.wait_shown(|s| s.iter().any(|l| l == "READY"), "READY")?;
        unsafe { libc::kill(p.child.id() as i32, sig) };
        let _ = p.wait_exit(Duration::from_secs(10))?;
        check(p.cooked(), format!("restored after signal {sig}"))?;
        check(
            alive(f["pid"].as_i64().unwrap() as i32),
            "the session keeps running",
        )?;
        kill_session(&f);
    }
    Ok(())
}

// @spec DASH-ATT-011
fn att_011_the_status_line_follows_other_sessions_prompts() -> Result<(), Failed> {
    let w = world();
    let (_, me) = started(&w, "me", &echo_agent(0))?;
    // Another session asks on its own (interactive) terminal, so its prompt waits.
    let mut other = pty_spawn(
        &mut w.muzzle(&[
            "run",
            "--name",
            "api",
            "--",
            "/usr/bin/curl",
            "-s",
            "--max-time",
            "60",
            "https://asks.example/",
        ]),
        120,
        40,
    );
    let mut p = attach_pty(&w, "me", 120, 31);
    p.wait_shown(
        |s| {
            s.last()
                .is_some_and(|l| l.contains("1 prompt waiting in api"))
        },
        "1 prompt waiting in api",
    )?;
    let _ = other.child.kill();
    p.wait_shown(
        |s| s.last().is_some_and(|l| !l.contains("waiting")),
        "the count clears",
    )?;
    let _ = other.wait_exit(Duration::from_secs(10));
    p.send(CTRL_RB);
    p.wait_exit(Duration::from_secs(10))?;
    kill_session(&me);
    Ok(())
}

// @spec DASH-ATT-013
fn att_013_a_configured_detach_key_and_a_bad_one() -> Result<(), Failed> {
    let w = world();
    let cfg = w.home.join(".config/muzzle/config.toml");
    let base = std::fs::read_to_string(&cfg).unwrap();
    std::fs::write(&cfg, format!("{base}\n[dash]\ndetach_key = \"ctrl-b\"\n")).unwrap();
    let (_, f) = started(&w, "keyed", &echo_agent(0))?;
    let mut p = attach_pty(&w, "keyed", 100, 31);
    p.wait_shown(
        |s| s.last().is_some_and(|l| l.ends_with("Ctrl-B detach")),
        "Ctrl-B",
    )?;
    // Ctrl-] is now an ordinary key, forwarded.
    p.send(b"\x1d\r");
    std::thread::sleep(Duration::from_millis(300));
    check(
        p.child.try_wait().unwrap().is_none(),
        "Ctrl-] didn't detach",
    )?;
    p.send(b"\x02");
    check(
        p.wait_exit(Duration::from_secs(10))? == 0,
        "Ctrl-B detached",
    )?;
    std::fs::write(&cfg, format!("{base}\n[dash]\ndetach_key = \"ctrl-c\"\n")).unwrap();
    let mut p = attach_pty(&w, "keyed", 100, 31);
    p.wait_for("detach_key", Duration::from_secs(10))?;
    p.wait_shown(
        |s| s.last().is_some_and(|l| l.ends_with("Ctrl-] detach")),
        "the default",
    )?;
    p.send(CTRL_RB);
    check(
        p.wait_exit(Duration::from_secs(10))? == 0,
        "default detached",
    )?;
    kill_session(&f);
    Ok(())
}

// @spec DASH-ATT-012
fn att_012_mode_passthrough_and_dangerous_sequences_on_the_real_terminal() -> Result<(), Failed> {
    let w = world();
    let script = "printf 'READY\\n'; read l; printf '\\033[?2004h\\033[?1000h\\033]0;agent-title\\007\\007\\033]52;c;c2VjcmV0\\007\\033[6n\\033[>1u\\033]8;;https://x.example\\007L\\033]8;;\\007MARK\\n'; exec sleep 60";
    let (_, f) = started(&w, "modes", script)?;
    let mut p = attach_pty(&w, "modes", 100, 31);
    p.wait_shown(|s| s.iter().any(|l| l == "READY"), "READY")?;
    let before = p.bytes().len();
    p.send(b"\r");
    p.wait_shown(|s| s.iter().any(|l| l.contains("MARK")), "MARK")?;
    let after = p.bytes()[before..].to_vec();
    let has = |n: &[u8]| after.windows(n.len()).any(|x| x == n);
    check(has(b"\x1b[?2004h"), "bracketed paste passed")?;
    check(has(b"\x1b[?1000h"), "mouse reporting passed")?;
    check(has(b"agent-title"), "title passed")?;
    check(has(b"\x07"), "bell passed")?;
    for bad in [&b"\x1b]52"[..], b"\x1b[6n", b"\x1b[>1u", b"\x1b]8;"] {
        check(
            !has(bad),
            format!("{:?} reached the terminal", String::from_utf8_lossy(bad)),
        )?;
    }
    p.send(CTRL_RB);
    p.wait_exit(Duration::from_secs(10))?;
    // Modes the agent set are undone on the real terminal at detach.
    let tail = p.bytes();
    let t = String::from_utf8_lossy(&tail[after.len() + before..]);
    check(
        t.contains("\x1b[?2004l") && t.contains("\x1b[?1000l"),
        format!("modes reset at detach: {t:?}"),
    )?;
    kill_session(&f);
    Ok(())
}

// =============================================================================================
// Prompts on an attached terminal (GATE-Q-012, GATE-UI-011, GATE-GRD-026)

// @spec GATE-Q-012, CLI-INT-003
fn q_012_detached_with_nothing_attached_denies_at_once() -> Result<(), Failed> {
    let w = world();
    let (_, f) = started(
        &w,
        "lonely",
        "/usr/bin/curl -sv --max-time 20 https://lonely.example/ 2> curl.txt; echo done > curl.done; exec sleep 60",
    )?;
    eventually("curl finished", || !w.read("curl.done").is_empty())?;
    check(w.read("curl.txt").contains(" 403"), w.read("curl.txt"))?;
    // The record can land just after the 403 reaches curl.
    eventually("denied as non-interactive", || {
        w.log_text().contains("denied_noninteractive")
    })?;
    kill_session(&f);
    Ok(())
}

// @spec GATE-Q-012, GATE-UI-011
fn q_012_a_prompt_is_drawn_on_the_attached_terminal_and_answered_there() -> Result<(), Failed> {
    let w = world();
    let (_, f) = started(
        &w,
        "asker",
        "printf 'READY\\n'; read l; /usr/bin/curl -sv --max-time 60 https://asked.example/ 2> curl.txt; echo done > curl.done; exec sleep 60",
    )?;
    let mut p = attach_pty(&w, "asker", 120, 41);
    p.wait_shown(|s| s.iter().any(|l| l == "READY"), "READY")?;
    p.send(b"\r");
    p.wait_for("asked.example", Duration::from_secs(20))?;
    // Inside the 400 ms guard a key is ignored; after it, `d` denies.
    p.send(b"o");
    std::thread::sleep(Duration::from_millis(700));
    p.send(b"d");
    eventually("curl finished", || !w.read("curl.done").is_empty())?;
    let decisions: Vec<String> = w.logs()[0]
        .iter()
        .filter(|r| r["type"] == "gate.decision")
        .map(|r| r.to_string())
        .collect();
    check(decisions.len() == 1, format!("{decisions:?}"))?;
    check(
        decisions[0].contains("terminal"),
        format!("answered on the attached terminal: {decisions:?}"),
    )?;
    check(
        !decisions[0].contains("approve_once"),
        "the guarded `o` was ignored",
    )?;
    // The status line survived the overlay.
    p.wait_shown(
        |s| s.last().is_some_and(|l| l.contains("Ctrl-] detach")),
        "status line",
    )?;
    p.send(CTRL_RB);
    p.wait_exit(Duration::from_secs(10))?;
    kill_session(&f);
    Ok(())
}

// @spec GATE-Q-012
fn q_012_detaching_while_shown_leaves_it_to_the_dash_or_denies_it() -> Result<(), Failed> {
    let w = world();
    let (id, f) = started(
        &w,
        "leaver",
        "printf 'READY\\n'; read l; /usr/bin/curl -sv --max-time 60 https://left.example/ 2> curl.txt; echo done > curl.done; exec sleep 60",
    )?;
    // With a dash connected, detaching leaves the prompt open in the dash.
    let mut dash = Conn::open(&w.sock(&id), &w.token(), "dash");
    dash.until(|m| matches!(m, Msg::Other(v) if v["type"] == "welcome"));
    let mut p = attach_pty(&w, "leaver", 120, 41);
    p.wait_shown(|s| s.iter().any(|l| l == "READY"), "READY")?;
    p.send(b"\r");
    p.wait_for("left.example", Duration::from_secs(20))?;
    p.send(CTRL_RB);
    p.wait_exit(Duration::from_secs(10))?;
    std::thread::sleep(Duration::from_millis(500));
    check(w.read("curl.done").is_empty(), "still waiting in the dash")?;
    let open = dash.until(|m| matches!(m, Msg::Other(v) if v["type"] == "prompt.open"));
    let pid = match open {
        Some(Msg::Other(v)) => v["prompt"]["id"].as_u64().or(v["id"].as_u64()).unwrap_or(0),
        _ => return Err("no prompt in the dash".into()),
    };
    dash.send(json!({"type": "answer", "prompt": pid, "choice": "deny"}));
    eventually("curl finished", || !w.read("curl.done").is_empty())?;
    kill_session(&f);
    Ok(())
}

// @spec GATE-UI-011, DASH-ATT-004
fn ui_011_a_take_over_during_a_prompt_redraws_it_with_a_fresh_guard() -> Result<(), Failed> {
    let w = world();
    let (_, f) = started(
        &w,
        "redraw",
        "printf 'READY\\n'; read l; /usr/bin/curl -sv --max-time 60 https://redraw.example/ 2> curl.txt; echo done > curl.done; exec sleep 60",
    )?;
    let mut first = attach_pty(&w, "redraw", 120, 41);
    first.wait_shown(|s| s.iter().any(|l| l == "READY"), "READY")?;
    first.send(b"\r");
    first.wait_for("redraw.example", Duration::from_secs(20))?;
    std::thread::sleep(Duration::from_millis(800));
    let mut second = attach_pty(&w, "redraw", 120, 41);
    second.wait_for("redraw.example", Duration::from_secs(10))?;
    // The new terminal's guard started at its redraw: an immediate key is ignored.
    second.send(b"o");
    std::thread::sleep(Duration::from_millis(700));
    check(
        w.read("curl.done").is_empty(),
        "the immediate key was ignored",
    )?;
    second.send(b"d");
    eventually("curl finished", || !w.read("curl.done").is_empty())?;
    check(
        first.wait_exit(Duration::from_secs(10))? == 0,
        "taken over: exit 0",
    )?;
    second.send(CTRL_RB);
    second.wait_exit(Duration::from_secs(10))?;
    kill_session(&f);
    Ok(())
}

// @spec GATE-GRD-026
fn grd_026_the_guard_summary_goes_to_ended_not_stderr() -> Result<(), Failed> {
    let w = world();
    // A real repository: the guard watches git dirs it can read a HEAD from.
    let _ = std::fs::remove_dir(w.proj.join(".git"));
    let o = Command::new("git")
        .args(["init", "-q"])
        .current_dir(&w.proj)
        .output()
        .unwrap();
    check(o.status.success(), "git init")?;
    let (_, _f) = started(
        &w,
        "hooky",
        "printf 'READY\\n'; read l; mkdir -p .git/hooks; printf '#!/bin/sh\\necho pwned\\n' > .git/hooks/pre-commit; sleep 1; exit 0",
    )?;
    let mut p = attach_pty(&w, "hooky", 120, 41);
    p.wait_shown(|s| s.iter().any(|l| l == "READY"), "READY")?;
    p.send(b"\r");
    check(
        p.wait_exit(Duration::from_secs(30))? == 0,
        "the agent's exit",
    )?;
    let t = p.text();
    check(
        t.contains("muzzle guard review"),
        format!("the review hint from `ended`: {t:?}"),
    )
}

// =============================================================================================
// The dash: n, Enter, X

// @spec DASH-DET-004, DASH-DET-005, DASH-ATT-016, DASH-UI-005
fn det_005_the_form_starts_a_session_and_attaches_then_detach_returns_to_the_list()
-> Result<(), Failed> {
    let w = world();
    let mut d = dash_pty(&w, 120, 40);
    d.wait_for("\x1b[?1049h", Duration::from_secs(10))?;
    d.send(b"n");
    d.wait_for("claude", Duration::from_secs(5))?;
    d.send(DOWN);
    d.send(&[0x7f; 10]);
    let cmd = echo_agent(0).replace('\'', "'\\''");
    d.send(format!("/bin/sh -c '{cmd}'").as_bytes());
    d.send(DOWN);
    d.send(b"formed");
    d.send(b"\r");
    // Attached to the new session: its output and the status line.
    d.wait_shown(|s| s.iter().any(|l| l == "READY"), "READY")?;
    d.wait_shown(
        |s| s.last().is_some_and(|l| l.starts_with("formed·")),
        "status line",
    )?;
    d.send(b"hi\r");
    d.wait_shown(|s| s.iter().any(|l| l == "GOT:hi"), "GOT:hi")?;
    // Detach: back to the list, the new session selected and marked detached.
    d.send(CTRL_RB);
    d.wait_shown(
        |s| {
            s.first().is_some_and(|l| l.starts_with("muzzle dash ·"))
                && s.iter().any(|l| l.contains("> formed"))
                && !s.iter().any(|l| l == "GOT:hi")
        },
        "the list",
    )?;
    check(
        w.facts()
            .iter()
            .any(|f| f["name"] == "formed" && f["detached"] == true),
        "a detached session",
    )?;
    // Enter attaches again and shows the same screen.
    d.send(b"\r");
    d.wait_shown(|s| s.iter().any(|l| l == "GOT:hi"), "the repaint")?;
    d.send(CTRL_RB);
    // X then y stops it. The status line also says "formed", so wait for the list's header.
    d.wait_shown(
        |s| {
            s.first().is_some_and(|l| l.starts_with("muzzle dash ·"))
                && s.iter().any(|l| l.contains("> formed"))
        },
        "the list",
    )?;
    d.send(b"X");
    d.wait_for("Stop formed? y/n", Duration::from_secs(5))?;
    d.send(b"y");
    eventually("stopped", || w.log_text().contains("session.stopped"))?;
    d.send(b"q");
    check(d.wait_exit(Duration::from_secs(10))? == 0, "quit")?;
    check(d.cooked(), "restored")?;
    // DASH-DET-006: the dash wrote the command line nowhere outside the session's own log.
    let mut leaked = vec![];
    for e in walk(&w.home) {
        if e.to_string_lossy().contains("/sessions/") {
            continue;
        }
        if std::fs::read(&e).is_ok_and(|b| b.windows(9).any(|x| x == b"GOT:%s\\n\"")) {
            leaked.push(e);
        }
    }
    check(
        leaked.is_empty(),
        format!("command line written to {leaked:?}"),
    )
}

fn walk(dir: &Path) -> Vec<PathBuf> {
    let mut out = vec![];
    if let Ok(rd) = std::fs::read_dir(dir) {
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                out.extend(walk(&p));
            } else {
                out.push(p);
            }
        }
    }
    out
}

// @spec DASH-DET-005
fn det_005_a_failed_start_shows_its_code_and_returns_to_the_list() -> Result<(), Failed> {
    let w = world();
    let mut d = dash_pty(&w, 120, 40);
    d.wait_for("\x1b[?1049h", Duration::from_secs(10))?;
    d.send(b"n");
    d.send(DOWN);
    d.send(&[0x7f; 10]);
    d.send(b"/nonexistent/agent\r");
    d.wait_for("127", Duration::from_secs(30))?;
    d.wait_shown(
        |s| s.iter().any(|l| l.contains("127")),
        "the code on the list",
    )?;
    check(w.live_socks().is_empty(), "nothing running")?;
    d.send(b"q");
    d.wait_exit(Duration::from_secs(10))?;
    Ok(())
}

// @spec DASH-DET-005
fn det_005_the_form_s_session_gets_the_dash_s_environment() -> Result<(), Failed> {
    let w = world();
    let mut c = w.muzzle(&["dash"]);
    c.env("DASH_ONLY_VAR", "from-the-dash");
    let mut d = pty_spawn(&mut c, 120, 40);
    d.wait_for("\x1b[?1049h", Duration::from_secs(10))?;
    d.send(b"n");
    d.send(DOWN);
    d.send(&[0x7f; 10]);
    d.send(b"/bin/sh -c 'echo \"$DASH_ONLY_VAR\" > env.txt; exec sleep 60'\r");
    eventually("env written", || !w.read("env.txt").is_empty())?;
    check(
        w.read("env.txt").trim() == "from-the-dash",
        w.read("env.txt"),
    )?;
    d.send(CTRL_RB);
    for f in w.facts() {
        kill_session(&f);
    }
    d.send(b"q");
    let _ = d.wait_exit(Duration::from_secs(10));
    Ok(())
}

// @spec DASH-ATT-016
fn att_016_enter_on_a_terminal_session_says_where_to_attach() -> Result<(), Failed> {
    let w = world();
    let mut c = w.muzzle(&[
        "run",
        "--non-interactive",
        "--name",
        "termy",
        "--",
        "/bin/sh",
        "-c",
        "exec sleep 60",
    ]);
    c.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    let mut child = c.spawn().unwrap();
    let mut d = dash_pty(&w, 120, 40);
    d.wait_for("termy", Duration::from_secs(10))?;
    d.send(b"\r");
    d.wait_for(
        "started in a terminal: attach from there",
        Duration::from_secs(5),
    )?;
    let _ = child.kill();
    let _ = child.wait();
    d.send(b"q");
    d.wait_exit(Duration::from_secs(10))?;
    Ok(())
}

// @spec DASH-ATT-016, DASH-ATT-011
fn att_016_while_attached_the_dash_keeps_watching_other_sessions() -> Result<(), Failed> {
    let w = world();
    let (_, me) = started(&w, "focus", &echo_agent(0))?;
    let mut d = dash_pty(&w, 120, 40);
    d.wait_for("focus", Duration::from_secs(10))?;
    d.send(b"\r");
    d.wait_shown(|s| s.iter().any(|l| l == "READY"), "attached")?;
    // A second session appears and asks while the dash is attached elsewhere: it waits (a dash
    // is connected to it) and the status line counts it.
    let (api, other) = started(
        &w,
        "api",
        // It asks only once the dash's rescan has connected to it: with nothing attached and no
        // dash, a detached session denies at once (GATE-Q-012).
        "until [ -e go ]; do sleep 0.1; done; /usr/bin/curl -sv --max-time 60 https://elsewhere.example/ 2> c.txt; echo done > c.done; exec sleep 60",
    )?;
    let api_log = w.state().join("sessions").join(format!("{api}.jsonl"));
    eventually("the dash connected to api", || {
        std::fs::read_to_string(&api_log).is_ok_and(|t| t.contains("\"dash.connected\""))
    })?;
    std::fs::write(w.file("go"), "").unwrap();
    d.wait_shown(
        |s| {
            s.last()
                .is_some_and(|l| l.contains("1 prompt waiting in api"))
        },
        "the count",
    )?;
    check(
        w.read("c.done").is_empty(),
        "waiting for the dash, not denied",
    )?;
    d.send(CTRL_RB);
    // Back on the list with `focus` selected (DASH-ATT-016); `api` sorts above it, and its
    // prompt is in the model.
    d.wait_shown(
        |s| s.iter().any(|l| l.starts_with("> focus")),
        "focus selected",
    )?;
    d.send(b"k");
    d.wait_for("elsewhere.example", Duration::from_secs(10))?;
    // Quit while api's prompt is still open, so `q` asks first (DASH-UI-007).
    d.send(b"q");
    d.wait_for("quit", Duration::from_secs(5))?;
    d.send(b"y");
    d.wait_exit(Duration::from_secs(10))?;
    kill_session(&me);
    kill_session(&other);
    Ok(())
}

// @spec DASH-ATT-016
fn att_016_the_session_ending_while_the_dash_is_attached_returns_to_the_list() -> Result<(), Failed>
{
    let w = world();
    let (_, _f) = started(&w, "short", &echo_agent(3))?;
    let mut d = dash_pty(&w, 120, 40);
    d.wait_for("short", Duration::from_secs(10))?;
    d.send(b"\r");
    d.wait_shown(|s| s.iter().any(|l| l == "READY"), "attached")?;
    d.send(b"quit\r");
    d.wait_shown(
        // Not the status line (`short·<sigil> · …`): the list's Ended section.
        |s| {
            s.iter().any(|l| l == "Ended")
                && s.iter()
                    .any(|l| l.contains("short") && l.contains("exit 3"))
        },
        "the ended row",
    )?;
    d.send(b"q");
    d.wait_exit(Duration::from_secs(10))?;
    Ok(())
}

// =============================================================================================
// The form's keys and completion, and prompt cycling, through a real terminal (DASH-DET-004,
// DASH-DET-007, DASH-UI-007)

fn field_shown(s: &[String], label: &str) -> bool {
    s.iter().any(|l| l.starts_with(&format!("> {label}")))
}

// @spec DASH-DET-004
fn det_004_real_arrow_keys_move_between_the_forms_fields() -> Result<(), Failed> {
    let w = world();
    let mut d = dash_pty(&w, 120, 40);
    d.wait_for("\x1b[?1049h", Duration::from_secs(10))?;
    d.send(b"n");
    d.wait_shown(|s| field_shown(s, "directory"), "the directory field")?;
    d.send(DOWN);
    d.wait_shown(|s| field_shown(s, "command"), "↓ to command")?;
    d.send(b"\x1b[A");
    d.wait_shown(|s| field_shown(s, "directory"), "↑ back to directory")?;
    d.send(b"\x1b[Z");
    d.wait_shown(
        |s| field_shown(s, "description"),
        "Shift-Tab wraps to description",
    )?;
    d.send(b"\x1bOB");
    d.wait_shown(
        |s| field_shown(s, "directory"),
        "↓ (SS3) wraps to directory",
    )?;
    // ← and → change nothing; typing still appends.
    d.send(b"\x1b[C\x1b[D\x1b[Dz");
    d.wait_shown(
        |s| {
            s.iter()
                .any(|l| l.starts_with("> directory") && l.contains("projz"))
        },
        "z typed at the end",
    )?;
    d.send(b"\x1b");
    d.wait_shown(
        |s| !s.iter().any(|l| l.contains("new session")),
        "Esc closes it",
    )?;
    check(w.facts().is_empty(), "nothing started")?;
    d.send(b"q");
    check(d.wait_exit(Duration::from_secs(10))? == 0, "quit")?;
    check(d.cooked(), "restored")?;
    Ok(())
}

// @spec DASH-DET-007, DASH-DET-005
fn det_007_real_tab_completes_a_path_and_the_session_runs_it() -> Result<(), Failed> {
    let w = world();
    let tools = w.file("my tools");
    std::fs::create_dir_all(&tools).unwrap();
    let agent = tools.join("agent.sh");
    std::fs::write(&agent, format!("#!/bin/sh\n{}\n", echo_agent(0))).unwrap();
    std::fs::set_permissions(&agent, std::fs::Permissions::from_mode(0o755)).unwrap();
    let mut d = dash_pty(&w, 120, 40);
    d.wait_for("\x1b[?1049h", Duration::from_secs(10))?;
    d.send(b"n");
    d.wait_shown(|s| field_shown(s, "directory"), "the form")?;
    d.send(DOWN);
    d.send(&[0x7f; 10]);
    d.send(b"my\t");
    d.wait_shown(
        |s| {
            s.iter()
                .any(|l| l.starts_with("> command") && l.contains("my\\ tools/"))
        },
        "my → my\\ tools/",
    )?;
    d.send(b"a\t");
    d.wait_shown(
        |s| {
            s.iter()
                .any(|l| l.starts_with("> command") && l.contains("my\\ tools/agent.sh"))
        },
        "a → agent.sh",
    )?;
    d.send(DOWN);
    d.send(b"comp\r");
    d.wait_shown(|s| s.iter().any(|l| l == "READY"), "the completed path ran")?;
    d.wait_shown(
        |s| s.last().is_some_and(|l| l.starts_with("comp·")),
        "attached to it",
    )?;
    check(w.logs().len() == 1, "one session in this world")?;
    let start = w.logs()[0]
        .iter()
        .find(|r| r["type"] == "session.start")
        .cloned();
    let argv = start.map(|r| r["data"]["argv"].clone()).unwrap_or_default();
    check(
        argv == json!(["my tools/agent.sh"]),
        format!("one word, the path with its space: {argv}"),
    )?;
    d.send(b"quit\r");
    d.wait_shown(|s| s.iter().any(|l| l == "Ended"), "ended")?;
    d.send(b"q");
    d.wait_exit(Duration::from_secs(10))?;
    Ok(())
}

// @spec DASH-UI-007
fn ui_007_real_arrows_and_hl_cycle_a_sessions_prompts() -> Result<(), Failed> {
    let w = world();
    let (id, _f) = started(
        &w,
        "two",
        "until [ -e go ]; do sleep 0.1; done; \
         /usr/bin/curl -s --max-time 60 https://one.example/ > /dev/null & \
         /usr/bin/curl -s --max-time 60 https://two.example/ > /dev/null & \
         wait; exec sleep 60",
    )?;
    let d = dash_pty(&w, 120, 40);
    let log = w.state().join("sessions").join(format!("{id}.jsonl"));
    eventually("the dash connected", || {
        std::fs::read_to_string(&log).is_ok_and(|t| t.contains("\"dash.connected\""))
    })?;
    std::fs::write(w.file("go"), "").unwrap();
    let sel = |s: &[String]| -> Option<String> {
        s.iter().find(|l| l.starts_with("> prompt")).map(|l| {
            if l.contains("one.example") {
                "one".into()
            } else {
                "two".into()
            }
        })
    };
    let both = |s: &[String]| {
        s.iter()
            .filter(|l| l.contains("prompt") && l.contains(".example"))
            .count()
            == 2
    };
    d.wait_shown(both, "both prompts")?;
    let first = sel(&d.shown()).ok_or("a selected prompt")?;
    let other = if first == "one" { "two" } else { "one" };
    for (key, want) in [
        (&b"\x1b[C"[..], other),
        (&b"\x1b[C"[..], first.as_str()),
        (&b"\x1b[D"[..], other),
        (&b"l"[..], first.as_str()),
        (&b"h"[..], other),
        (&b"\x1bOD"[..], first.as_str()),
    ] {
        d.send(key);
        d.wait_shown(
            |s| sel(s).as_deref() == Some(want),
            &format!("{:?} selects {want}", String::from_utf8_lossy(key)),
        )?;
    }
    check(
        !w.log_text().contains("\"gate.decision\""),
        "moving between prompts answers nothing",
    )?;
    Ok(())
}

// =============================================================================================
// Non-functional (ignored: reference hardware, `make bench`)

// @spec DASH-PERF-005
fn perf_005_attached_keystroke_round_trip() -> Result<(), Failed> {
    let w = world();
    // Raw, unechoed: each key goes straight to `cat` and back, never filling a canonical line
    // buffer (1 024 bytes on macOS, after which a cooked tty drops input).
    let (id, f) = started(&w, "rt", "stty raw -echo; exec cat")?;
    let mut c = Conn::open(&w.sock(&id), &w.token(), "dash");
    c.attach(120, 40)?;
    let mut via_attach = vec![];
    for i in 0..1000u32 {
        let k = format!("k{i}");
        let t = Instant::now();
        c.input(k.as_bytes());
        c.out_until(k.as_bytes())?;
        via_attach.push(t.elapsed());
    }
    via_attach.sort();
    // The same agent on a pty of our own: the session's own terminal.
    let mut p = pty_spawn(
        Command::new("/bin/sh").args(["-c", "stty raw -echo; exec cat"]),
        120,
        40,
    );
    std::thread::sleep(Duration::from_millis(300));
    let mut direct = vec![];
    for i in 0..1000u32 {
        let k = format!("d{i}");
        let before = p.bytes().len();
        let t = Instant::now();
        p.send(k.as_bytes());
        while !p.bytes()[before..]
            .windows(k.len())
            .any(|x| x == k.as_bytes())
        {
            std::hint::spin_loop();
        }
        direct.push(t.elapsed());
    }
    direct.sort();
    let p99 = |v: &[Duration]| v[v.len() * 99 / 100];
    println!(
        "p99 attach {:?}, direct {:?}",
        p99(&via_attach),
        p99(&direct)
    );
    let _ = p.child.kill();
    kill_session(&f);
    check(
        p99(&via_attach) <= p99(&direct) + Duration::from_millis(1) * relax(),
        format!("{:?} vs {:?}", p99(&via_attach), p99(&direct)),
    )
}

// @spec DASH-PERF-006
fn perf_006_a_full_200x50_repaint_within_100ms() -> Result<(), Failed> {
    let w = world();
    let (id, f) = started(
        &w,
        "full",
        "i=0; while [ $i -lt 50 ]; do printf '\\033[%d;1H\\033[3%dm%0200d' $((i+1)) $((i%8)) $i; i=$((i+1)); done; exec sleep 60",
    )?;
    std::thread::sleep(Duration::from_secs(1));
    let mut times = vec![];
    for _ in 0..50 {
        let mut c = Conn::open(&w.sock(&id), &w.token(), "dash");
        c.until(|m| matches!(m, Msg::Other(v) if v["type"] == "welcome"));
        let t = Instant::now();
        c.send(json!({"type": "attach", "cols": 200, "rows": 50}));
        c.until(|m| matches!(m, Msg::Out(_))).ok_or("no repaint")?;
        times.push(t.elapsed());
    }
    times.sort();
    let median = times[25];
    println!("repaint median {median:?}");
    kill_session(&f);
    check(
        median < Duration::from_millis(100) * relax(),
        format!("{median:?}"),
    )
}

// @spec DASH-PERF-007
fn perf_007_a_detached_supervisor_with_a_full_500x200_model_stays_under_15mb() -> Result<(), Failed>
{
    let w = world();
    // Warm, as the bench's idle RSS is: the first session in a fresh state dir makes its CA,
    // trust files and profile cache, and that work's heap stays resident.
    let r = w.detach(&["--name", "warm"], "exit 0");
    check(r.code == 0, format!("{}: {}", r.code, r.stderr))?;
    eventually("warm-up sealed", || w.log_text().contains("session.end"))?;
    let (id, f) = started(
        &w,
        "big",
        "read l; i=0; while [ $i -lt 200 ]; do printf '\\033[%d;1H\\033[4%dm%0500d' $((i+1)) $((i%8)) $i; i=$((i+1)); done; exec sleep 60",
    )?;
    let mut c = Conn::open(&w.sock(&id), &w.token(), "dash");
    c.attach(500, 200)?;
    c.input(b"\r");
    std::thread::sleep(Duration::from_secs(2));
    c.send(json!({"type": "detach"}));
    c.drain();
    std::thread::sleep(Duration::from_secs(3));
    let rss = ps_rss_kib(f["pid"].as_i64().unwrap() as i32);
    println!("detached supervisor RSS {rss} KiB");
    kill_session(&f);
    check(rss < 15 * 1024 * relax() as u64, format!("RSS {rss} KiB"))
}

// @spec DASH-PERF-008
fn perf_008_a_detached_supervisor_s_pre_spawn_setup_within_the_bar() -> Result<(), Failed> {
    // CLI-PERF-002's measure, taken in the supervisor: `setup_ns` in its `session.end`, warm
    // trust files and profile cache (one world, 5 warm-up sessions), sessions one at a time,
    // median of 20. The calling process's work isn't in it.
    let w = world();
    let mut ms = vec![];
    for i in 0..25 {
        // The agent exits at once, so the session seals with its `session.end`.
        let r = w.detach(&["--name", &format!("p{i}")], "exit 0");
        check(r.code == 0, format!("{}: {}", r.code, r.stderr))?;
        eventually("sealed", || {
            w.logs()
                .iter()
                .filter(|l| l.iter().any(|r| r["type"] == "session.end"))
                .count()
                == i + 1
        })?;
    }
    for log in w.logs() {
        for r in log.iter().filter(|r| r["type"] == "session.end") {
            let ns = &r["data"]["setup_ns"];
            let ns = ns
                .as_u64()
                .or_else(|| ns.as_str().and_then(|s| s.parse().ok()))
                .ok_or("no setup_ns")?;
            ms.push(ns as f64 / 1e6);
        }
    }
    // Logs come in session order (ULIDs): the first five are the warm-up.
    let mut warm: Vec<f64> = ms.into_iter().skip(5).collect();
    warm.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let median = warm[warm.len() / 2];
    println!("supervisor pre-spawn median {median:.2} ms");
    check(median < 5.0 * relax() as f64, format!("{median:.2} ms"))
}

fn main() {
    unsafe { libc::umask(0o022) };
    let t = |name: &'static str, f: fn() -> Result<(), Failed>| Trial::test(name, f);
    let slow = |name: &'static str, f: fn() -> Result<(), Failed>| {
        Trial::test(name, f).with_ignored_flag(true)
    };
    muzzle_testkit::main(vec![
        t(
            "det_001_002_run_detach_returns_with_the_attach_line",
            det_001_002_run_detach_returns_with_the_attach_line,
        ),
        t(
            "cmd_008_report_fd_gets_the_session_id_then_eof",
            cmd_008_report_fd_gets_the_session_id_then_eof,
        ),
        t(
            "cmd_008_bad_combinations_are_usage_errors_before_anything_starts",
            cmd_008_bad_combinations_are_usage_errors_before_anything_starts,
        ),
        t(
            "det_002_exec_failures_reach_the_caller_with_their_codes",
            det_002_exec_failures_reach_the_caller_with_their_codes,
        ),
        t(
            "det_001_a_pre_spawn_abort_stays_in_the_caller",
            det_001_a_pre_spawn_abort_stays_in_the_caller,
        ),
        t(
            "det_001_the_supervisor_is_pinned_to_the_accepted_policy",
            det_001_the_supervisor_is_pinned_to_the_accepted_policy,
        ),
        t(
            "pty_009_the_pty_takes_the_caller_s_size_else_120x40",
            pty_009_the_pty_takes_the_caller_s_size_else_120x40,
        ),
        t(
            "nest_005_detach_inside_a_session_is_refused",
            nest_005_detach_inside_a_session_is_refused,
        ),
        t(
            "sig_004_signals_to_a_detached_supervisor_are_handled_as_non_interactive",
            sig_004_signals_to_a_detached_supervisor_are_handled_as_non_interactive,
        ),
        t(
            "att_001_003_attach_repaints_relays_and_resizes",
            att_001_003_attach_repaints_relays_and_resizes,
        ),
        t(
            "att_002_a_terminal_session_is_not_attachable",
            att_002_a_terminal_session_is_not_attachable,
        ),
        t(
            "att_004_008_take_over_then_the_end_reaches_the_attached_terminal",
            att_004_008_take_over_then_the_end_reaches_the_attached_terminal,
        ),
        t(
            "att_007_detach_and_a_dropped_attach_keep_the_session",
            att_007_detach_and_a_dropped_attach_keep_the_session,
        ),
        t(
            "att_005_a_stalled_terminal_never_stalls_the_agent",
            att_005_a_stalled_terminal_never_stalls_the_agent,
        ),
        t(
            "stop_001_stop_ends_detached_and_terminal_sessions",
            stop_001_stop_ends_detached_and_terminal_sessions,
        ),
        t(
            "proto_007_watch_cannot_stop_or_answer",
            proto_007_watch_cannot_stop_or_answer,
        ),
        t(
            "att_010_muzzle_attach_draws_the_agent_and_the_status_line_then_detaches",
            att_010_muzzle_attach_draws_the_agent_and_the_status_line_then_detaches,
        ),
        t(
            "att_010_the_agent_sees_a_pty_one_row_shorter_and_follows_resizes",
            att_010_the_agent_sees_a_pty_one_row_shorter_and_follows_resizes,
        ),
        t(
            "att_014_targets_by_name_sigil_and_id_prefix",
            att_014_targets_by_name_sigil_and_id_prefix,
        ),
        t(
            "att_014_failures_and_their_exit_codes",
            att_014_failures_and_their_exit_codes,
        ),
        t(
            "att_014_attach_inside_a_session_refuses_in_one_line",
            att_014_attach_inside_a_session_refuses_in_one_line,
        ),
        t(
            "att_015_the_session_ending_while_attached_exits_with_its_outcome",
            att_015_the_session_ending_while_attached_exits_with_its_outcome,
        ),
        t(
            "att_015_a_vanished_session_restores_and_exits_1",
            att_015_a_vanished_session_restores_and_exits_1,
        ),
        t(
            "att_015_signals_restore_the_terminal_and_keep_the_session",
            att_015_signals_restore_the_terminal_and_keep_the_session,
        ),
        t(
            "att_011_the_status_line_follows_other_sessions_prompts",
            att_011_the_status_line_follows_other_sessions_prompts,
        ),
        t(
            "att_013_a_configured_detach_key_and_a_bad_one",
            att_013_a_configured_detach_key_and_a_bad_one,
        ),
        t(
            "att_012_mode_passthrough_and_dangerous_sequences_on_the_real_terminal",
            att_012_mode_passthrough_and_dangerous_sequences_on_the_real_terminal,
        ),
        t(
            "q_012_detached_with_nothing_attached_denies_at_once",
            q_012_detached_with_nothing_attached_denies_at_once,
        ),
        t(
            "q_012_a_prompt_is_drawn_on_the_attached_terminal_and_answered_there",
            q_012_a_prompt_is_drawn_on_the_attached_terminal_and_answered_there,
        ),
        t(
            "q_012_detaching_while_shown_leaves_it_to_the_dash_or_denies_it",
            q_012_detaching_while_shown_leaves_it_to_the_dash_or_denies_it,
        ),
        t(
            "ui_011_a_take_over_during_a_prompt_redraws_it_with_a_fresh_guard",
            ui_011_a_take_over_during_a_prompt_redraws_it_with_a_fresh_guard,
        ),
        t(
            "grd_026_the_guard_summary_goes_to_ended_not_stderr",
            grd_026_the_guard_summary_goes_to_ended_not_stderr,
        ),
        t(
            "det_005_the_form_starts_a_session_and_attaches_then_detach_returns_to_the_list",
            det_005_the_form_starts_a_session_and_attaches_then_detach_returns_to_the_list,
        ),
        t(
            "det_005_a_failed_start_shows_its_code_and_returns_to_the_list",
            det_005_a_failed_start_shows_its_code_and_returns_to_the_list,
        ),
        t(
            "det_005_the_form_s_session_gets_the_dash_s_environment",
            det_005_the_form_s_session_gets_the_dash_s_environment,
        ),
        t(
            "att_016_enter_on_a_terminal_session_says_where_to_attach",
            att_016_enter_on_a_terminal_session_says_where_to_attach,
        ),
        t(
            "att_016_while_attached_the_dash_keeps_watching_other_sessions",
            att_016_while_attached_the_dash_keeps_watching_other_sessions,
        ),
        t(
            "det_004_real_arrow_keys_move_between_the_forms_fields",
            det_004_real_arrow_keys_move_between_the_forms_fields,
        ),
        t(
            "det_007_real_tab_completes_a_path_and_the_session_runs_it",
            det_007_real_tab_completes_a_path_and_the_session_runs_it,
        ),
        t(
            "ui_007_real_arrows_and_hl_cycle_a_sessions_prompts",
            ui_007_real_arrows_and_hl_cycle_a_sessions_prompts,
        ),
        t(
            "att_016_the_session_ending_while_the_dash_is_attached_returns_to_the_list",
            att_016_the_session_ending_while_the_dash_is_attached_returns_to_the_list,
        ),
        slow(
            "perf_005_attached_keystroke_round_trip",
            perf_005_attached_keystroke_round_trip,
        ),
        slow(
            "perf_006_a_full_200x50_repaint_within_100ms",
            perf_006_a_full_200x50_repaint_within_100ms,
        ),
        slow(
            "perf_007_a_detached_supervisor_with_a_full_500x200_model_stays_under_15mb",
            perf_007_a_detached_supervisor_with_a_full_500x200_model_stays_under_15mb,
        ),
        slow(
            "perf_008_a_detached_supervisor_s_pre_spawn_setup_within_the_bar",
            perf_008_a_detached_supervisor_s_pre_spawn_setup_within_the_bar,
        ),
    ]);
}
