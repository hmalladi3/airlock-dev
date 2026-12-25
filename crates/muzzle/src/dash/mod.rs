//! `muzzle dash` (DASH-UI): the terminal client over every live session's control socket.

pub mod discover;
pub mod model;
pub mod render;

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant};

use sandbox_core::dash::proto::{self, ClientMsg, ServerMsg};
use sandbox_core::dash::registry;

use discover::{RESCAN, Retry};
use model::{Input, Model, Out};
use render::TerminalGuard;

/// The one-line refusal inside a session (DASH-UI-001).
pub const INSIDE: &str =
    "muzzle: dash can't run inside a muzzle session; start it from an ordinary terminal";

/// Redraw at least this often, for ages and countdowns.
const TICK: Duration = Duration::from_secs(1);

enum Ev {
    Key(Input),
    Msg(String, u64, Box<ServerMsg>),
    Closed(String, u64),
    Signal,
    Resize,
    StdinClosed,
}

/// Run the dash in this terminal; the exit code.
// @spec DASH-UI-001, DASH-UI-008
pub fn main(state_dir: &Path, inside_session: bool) -> i32 {
    if inside_session {
        eprintln!("{INSIDE}");
        return 2;
    }
    let token = match sandbox_core::dash::token::create_or_read(state_dir) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("muzzle: dash: can't read the dash token: {e}");
            return 1;
        }
    };
    // Entries a crashed session left behind (DASH-REG-006).
    for d in registry::run_dirs_for_dash(state_dir) {
        registry::sweep_stale(&d);
    }
    let (tx, rx) = mpsc::channel::<Ev>();
    let raw = match RawMode::enter() {
        Ok(r) => r,
        Err(e) => {
            eprintln!("muzzle: dash needs a terminal: {e}");
            return 1;
        }
    };
    signals(tx.clone());
    stdin_reader(tx.clone());
    let code = {
        let guard = TerminalGuard::enter(std::io::stdout());
        run(state_dir, &token, tx, rx, guard)
    };
    drop(raw);
    code
}

/// One open connection.
struct Conn {
    stream: UnixStream,
    epoch: u64,
}

fn run(
    state_dir: &Path,
    token: &[u8],
    tx: Sender<Ev>,
    rx: Receiver<Ev>,
    mut guard: TerminalGuard<std::io::Stdout>,
) -> i32 {
    let mut m = Model::new();
    let mut conns: HashMap<String, Conn> = HashMap::new();
    let mut dirs: HashMap<String, std::path::PathBuf> = HashMap::new();
    let mut retry = Retry::default();
    let mut epoch = 0u64;
    let mut last_frame: Vec<String> = vec![];
    let mut last_draw = Instant::now() - TICK;
    let mut next_scan = Instant::now();
    let mut dirty = true;
    loop {
        let now = Instant::now();
        if now >= next_scan || retry.soonest().is_some_and(|t| now >= t) {
            for f in discover::scan(state_dir) {
                dirs.insert(f.id.clone(), f.dir.clone());
                if conns.contains_key(&f.id) || !retry.due(&f.id, now) {
                    continue;
                }
                epoch += 1;
                match connect(&f.dir, &f.id, token, epoch, tx.clone()) {
                    Ok(stream) => {
                        retry.connected(&f.id);
                        conns.insert(f.id.clone(), Conn { stream, epoch });
                    }
                    Err(_) => retry.failed(&f.id, now),
                }
            }
            if now >= next_scan {
                next_scan = now + RESCAN;
            }
        }
        let wake = [Some(next_scan), retry.soonest(), Some(last_draw + TICK)]
            .into_iter()
            .flatten()
            .min()
            .unwrap_or(now + TICK);
        let ev = match rx.recv_timeout(wake.saturating_duration_since(Instant::now())) {
            Ok(e) => Some(e),
            Err(mpsc::RecvTimeoutError::Timeout) => None,
            Err(mpsc::RecvTimeoutError::Disconnected) => return 1,
        };
        let now = Instant::now();
        let mut quit = false;
        // Take every waiting event before drawing once.
        let mut evs: Vec<Ev> = ev.into_iter().collect();
        while let Ok(e) = rx.try_recv() {
            evs.push(e);
        }
        for e in evs {
            dirty = true;
            match e {
                Ev::Key(k) => {
                    for o in m.input(k, now) {
                        match o {
                            Out::Quit => quit = true,
                            Out::Send { session, msg } => {
                                if let Some(c) = conns.get_mut(&session) {
                                    let _ = c.stream.write_all(&proto::encode_client(&msg));
                                }
                            }
                        }
                    }
                }
                Ev::Msg(id, g, msg) => {
                    if conns.get(&id).is_some_and(|c| c.epoch == g) {
                        m.message(&id, *msg, now);
                    }
                }
                Ev::Closed(id, g) => {
                    if conns.get(&id).is_some_and(|c| c.epoch == g) {
                        conns.remove(&id);
                        let live = dirs.get(&id).is_some_and(|d| registry::is_live(d, &id));
                        m.disconnected(&id, live, now);
                        if live {
                            retry.failed(&id, now);
                        } else {
                            retry.forget(&id);
                            dirs.remove(&id);
                        }
                    }
                }
                Ev::Signal | Ev::StdinClosed => quit = true,
                Ev::Resize => last_frame.clear(),
            }
        }
        if quit {
            for c in conns.values() {
                let _ = c.stream.shutdown(std::net::Shutdown::Both);
            }
            return 0;
        }
        if dirty || now >= last_draw + TICK {
            let (w, h) = term_size();
            let frame = render::lines(&m, w, h, now);
            if frame != last_frame {
                paint(&mut guard.out, &frame, &last_frame);
                last_frame = frame;
            }
            last_draw = now;
            dirty = false;
        }
    }
}

/// Paint only the lines that changed.
fn paint(out: &mut impl Write, frame: &[String], prev: &[String]) {
    let mut buf = Vec::new();
    for (i, l) in frame.iter().enumerate() {
        if prev.get(i) == Some(l) && prev.len() == frame.len() {
            continue;
        }
        let _ = write!(buf, "\x1b[{};1H{l}\x1b[0m\x1b[K", i + 1);
    }
    let _ = out.write_all(&buf);
    let _ = out.flush();
}

/// Connect, say hello and start reading (DASH-UI-002).
fn connect(
    dir: &Path,
    id: &str,
    token: &[u8],
    epoch: u64,
    tx: Sender<Ev>,
) -> std::io::Result<UnixStream> {
    let mut s = UnixStream::connect(dir.join(format!("{id}.sock")))?;
    s.write_all(&proto::encode_client(&ClientMsg::Hello {
        version: proto::VERSION,
        token: token.to_vec(),
    }))?;
    let r = s.try_clone()?;
    let id = id.to_string();
    std::thread::spawn(move || {
        let mut rd = BufReader::new(r.take(u64::MAX));
        let mut line = Vec::new();
        loop {
            line.clear();
            match rd
                .by_ref()
                .take(proto::MAX_LINE as u64 + 1)
                .read_until(b'\n', &mut line)
            {
                Ok(0) | Err(_) => break,
                Ok(_) => {}
            }
            if line.last() != Some(&b'\n') {
                break;
            }
            if let Ok(msg) = proto::parse_server(&line)
                && tx.send(Ev::Msg(id.clone(), epoch, Box::new(msg))).is_err()
            {
                return;
            }
        }
        let _ = tx.send(Ev::Closed(id, epoch));
    });
    Ok(s)
}

fn term_size() -> (u16, u16) {
    let mut ws: libc::winsize = unsafe { std::mem::zeroed() };
    // SAFETY: TIOCGWINSZ fills a winsize.
    let ok = unsafe { libc::ioctl(libc::STDOUT_FILENO, libc::TIOCGWINSZ, &mut ws) } == 0;
    if ok && ws.ws_col > 0 && ws.ws_row > 0 {
        (ws.ws_col, ws.ws_row)
    } else {
        (80, 24)
    }
}

/// Raw input mode on stdin, restored on drop (DASH-UI-008).
struct RawMode {
    saved: libc::termios,
}

impl RawMode {
    fn enter() -> std::io::Result<Self> {
        let mut t: libc::termios = unsafe { std::mem::zeroed() };
        // SAFETY: tcgetattr fills a termios for fd 0.
        if unsafe { libc::tcgetattr(libc::STDIN_FILENO, &mut t) } != 0 {
            return Err(std::io::Error::last_os_error());
        }
        let saved = t;
        // Keys arrive one at a time and unechoed; signals still work (Ctrl-C restores).
        t.c_lflag &= !(libc::ICANON | libc::ECHO | libc::IEXTEN);
        t.c_iflag &= !(libc::ICRNL | libc::IXON);
        t.c_cc[libc::VMIN] = 1;
        t.c_cc[libc::VTIME] = 0;
        // SAFETY: as above.
        if unsafe { libc::tcsetattr(libc::STDIN_FILENO, libc::TCSAFLUSH, &t) } != 0 {
            return Err(std::io::Error::last_os_error());
        }
        Ok(RawMode { saved })
    }
}

impl Drop for RawMode {
    fn drop(&mut self) {
        // SAFETY: restores what enter saved.
        unsafe { libc::tcsetattr(libc::STDIN_FILENO, libc::TCSAFLUSH, &self.saved) };
    }
}

static SIG_FD: AtomicI32 = AtomicI32::new(-1);

extern "C" fn on_signal(sig: libc::c_int) {
    let fd = SIG_FD.load(Ordering::Relaxed);
    if fd >= 0 {
        let b = sig as u8;
        // SAFETY: write(2) is async-signal-safe.
        unsafe { libc::write(fd, &b as *const u8 as *const libc::c_void, 1) };
    }
}

/// SIGINT, SIGTERM and SIGHUP end the dash through its normal exit path, so the terminal is
/// restored (DASH-UI-008); SIGWINCH redraws.
fn signals(tx: Sender<Ev>) {
    let mut fds = [0i32; 2];
    // SAFETY: pipe fills two fds.
    if unsafe { libc::pipe(fds.as_mut_ptr()) } != 0 {
        return;
    }
    for fd in fds {
        // SAFETY: fd is ours.
        unsafe { libc::fcntl(fd, libc::F_SETFD, libc::FD_CLOEXEC) };
    }
    SIG_FD.store(fds[1], Ordering::Relaxed);
    for sig in [libc::SIGINT, libc::SIGTERM, libc::SIGHUP, libc::SIGWINCH] {
        // SAFETY: installs a handler that only calls write(2).
        unsafe {
            let mut sa: libc::sigaction = std::mem::zeroed();
            sa.sa_sigaction = on_signal as extern "C" fn(libc::c_int) as usize;
            sa.sa_flags = libc::SA_RESTART;
            libc::sigemptyset(&mut sa.sa_mask);
            libc::sigaction(sig, &sa, std::ptr::null_mut());
        }
    }
    let rfd = fds[0];
    std::thread::spawn(move || {
        let mut b = [0u8; 1];
        loop {
            // SAFETY: reads one byte into b.
            let n = unsafe { libc::read(rfd, b.as_mut_ptr() as *mut libc::c_void, 1) };
            if n == 1 {
                let sig = b[0] as i32;
                let ev = if sig == libc::SIGWINCH {
                    Ev::Resize
                } else {
                    Ev::Signal
                };
                if tx.send(ev).is_err() {
                    return;
                }
            } else if n < 0
                && std::io::Error::last_os_error().kind() == std::io::ErrorKind::Interrupted
            {
                continue;
            } else {
                return;
            }
        }
    });
}

/// Keys from stdin (DASH-UI-007).
fn stdin_reader(tx: Sender<Ev>) {
    std::thread::spawn(move || {
        let mut buf = [0u8; 256];
        let mut stdin = std::io::stdin().lock();
        loop {
            let n = match stdin.read(&mut buf) {
                Ok(0) => {
                    let _ = tx.send(Ev::StdinClosed);
                    return;
                }
                Ok(n) => n,
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(_) => {
                    let _ = tx.send(Ev::StdinClosed);
                    return;
                }
            };
            for k in keys(&buf[..n]) {
                if tx.send(Ev::Key(k)).is_err() {
                    return;
                }
            }
        }
    });
}

/// Decode one read's bytes into keys; a lone ESC is Esc, `ESC [ A/B` the arrows.
pub fn keys(b: &[u8]) -> Vec<Input> {
    let mut out = vec![];
    let s = String::from_utf8_lossy(b);
    let cs: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < cs.len() {
        let c = cs[i];
        i += 1;
        match c {
            '\x1b' => {
                if cs.get(i) == Some(&'[') || cs.get(i) == Some(&'O') {
                    let mut j = i + 1;
                    while j < cs.len() && !cs[j].is_ascii_alphabetic() && cs[j] != '~' {
                        j += 1;
                    }
                    match cs.get(j) {
                        Some('A') => out.push(Input::Up),
                        Some('B') => out.push(Input::Down),
                        _ => {}
                    }
                    i = j + 1;
                } else {
                    out.push(Input::Esc);
                }
            }
            '\t' => out.push(Input::Tab),
            '\r' | '\n' => out.push(Input::Enter),
            '\x7f' | '\x08' => out.push(Input::Backspace),
            c if c.is_control() => {}
            c => out.push(Input::Char(c)),
        }
    }
    out
}
