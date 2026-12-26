//! The attaching client (DASH-ATT-010..016), shared by `muzzle attach` and the dash: one attach
//! connection drawn through a [`View`], and the terminal modes it needs.

use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::sync::Mutex;

use sandbox_core::dash::proto::{self, ClientMsg, Role, ServerMsg};

use super::attach::{DetachKey, KeyFilter, View};

/// What undoes the modes an agent may have set on the real terminal, at detach (DASH-ATT-012).
pub const RESET: &[u8] =
    b"\x1b[?1000l\x1b[?1002l\x1b[?1003l\x1b[?1005l\x1b[?1006l\x1b[?2004l\x1b[?1l\x1b>\x1b[0m\x1b[?25h";

/// Open a connection, say hello, and deliver each message (then `None` at the end) to `on`.
pub fn open(
    sock: &Path,
    token: &[u8],
    role: Role,
    on: impl Fn(Option<ServerMsg>) -> bool + Send + 'static,
) -> std::io::Result<UnixStream> {
    let mut s = UnixStream::connect(sock)?;
    s.write_all(&proto::encode_client(&ClientMsg::Hello {
        version: proto::VERSION,
        token: token.to_vec(),
        role,
    }))?;
    let r = s.try_clone()?;
    std::thread::spawn(move || {
        let mut rd = BufReader::new(r);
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
            if let Ok(m) = proto::parse_server(&line)
                && !on(Some(m))
            {
                return;
            }
        }
        on(None);
    });
    Ok(s)
}

/// How an attach finished.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Finish {
    /// `detached` with its reason, and the agent's outcome when the session ended.
    Detached(String, Option<i32>),
    /// The connection dropped without `detached`.
    Gone,
    /// The session refused the attach.
    Refused(String),
}

/// One attach, drawn on the terminal below.
pub struct Attachment {
    stream: UnixStream,
    pub id: String,
    pub name: String,
    pub sigil: String,
    pub key: DetachKey,
    view: View,
    filter: KeyFilter,
}

impl Attachment {
    /// Ask to attach on `stream` (hello already sent) for a terminal of `cols` × `rows`.
    // @spec DASH-ATT-010
    pub fn start(
        mut stream: UnixStream,
        id: &str,
        name: &str,
        sigil: &str,
        key: DetachKey,
        (cols, rows): (u16, u16),
    ) -> Attachment {
        let view = View::new(cols, rows);
        let (pc, pr) = view.pty_size();
        let _ = stream.write_all(&proto::encode_client(&ClientMsg::Attach {
            cols: pc,
            rows: pr,
        }));
        Attachment {
            stream,
            id: id.into(),
            name: name.into(),
            sigil: sigil.into(),
            key,
            view,
            filter: KeyFilter::new(key),
        }
    }
    /// Keys from the terminal; true when the detach key was among them (DASH-ATT-013).
    // @spec DASH-ATT-013
    pub fn keys(&mut self, b: &[u8]) -> bool {
        let (fwd, detach) = self.filter.feed(b);
        if !fwd.is_empty() {
            let _ = self
                .stream
                .write_all(&proto::encode_client(&ClientMsg::In(fwd)));
        }
        if detach {
            let _ = self
                .stream
                .write_all(&proto::encode_client(&ClientMsg::Detach));
        }
        detach
    }
    pub fn resize(&mut self, cols: u16, rows: u16) {
        let (pc, pr) = self.view.resize(cols, rows);
        let _ = self
            .stream
            .write_all(&proto::encode_client(&ClientMsg::Resize {
                cols: pc,
                rows: pr,
            }));
    }
    /// A message on the attach connection; `Some` when the attach is over.
    pub fn message(&mut self, m: Option<ServerMsg>) -> Option<Finish> {
        match m {
            None => Some(Finish::Gone),
            Some(ServerMsg::Out(b)) => {
                self.view.out(&b);
                None
            }
            Some(ServerMsg::Detached { reason, exit }) => Some(Finish::Detached(reason, exit)),
            Some(ServerMsg::Error { message, .. }) => Some(Finish::Refused(message)),
            Some(_) => None,
        }
    }
    pub fn frame(&mut self, status: &str) -> Vec<u8> {
        self.view.frame(status)
    }
    pub fn close(&self) {
        let _ = self.stream.shutdown(std::net::Shutdown::Both);
    }
}

/// Terminal attributes saved at the first change, restored on drop and by the panic hook.
static SAVED: Mutex<Option<libc::termios>> = Mutex::new(None);

/// The terminal's modes: the attach's full raw mode, or put back as found.
pub struct Raw;

impl Raw {
    /// Full raw mode: every key, Ctrl-C included, goes to the agent (DASH-ATT-010).
    pub fn enter() -> std::io::Result<Raw> {
        let mut t: libc::termios = unsafe { std::mem::zeroed() };
        // SAFETY: tcgetattr fills a termios for fd 0.
        if unsafe { libc::tcgetattr(0, &mut t) } != 0 {
            return Err(std::io::Error::last_os_error());
        }
        {
            let mut s = SAVED.lock().unwrap_or_else(|e| e.into_inner());
            if s.is_none() {
                *s = Some(t);
                let prev = std::panic::take_hook();
                std::panic::set_hook(Box::new(move |i| {
                    restore();
                    let _ = std::io::stdout().write_all(RESET);
                    prev(i);
                }));
            }
        }
        // SAFETY: cfmakeraw edits `t`; tcsetattr applies it.
        unsafe {
            libc::cfmakeraw(&mut t);
            libc::tcsetattr(0, libc::TCSAFLUSH, &t);
        }
        Ok(Raw)
    }
}

/// Put the terminal back as it was before the first [`Raw::enter`].
pub fn restore() {
    if let Some(t) = *SAVED.lock().unwrap_or_else(|e| e.into_inner()) {
        // SAFETY: restores saved attributes.
        unsafe { libc::tcsetattr(0, libc::TCSAFLUSH, &t) };
    }
}

impl Drop for Raw {
    fn drop(&mut self) {
        restore();
    }
}

/// `[dash] detach_key` from the user config (DASH-ATT-013), and the notice for a bad one.
pub fn detach_key(config_dir: &Path) -> (DetachKey, Option<String>) {
    let text = std::fs::read_to_string(config_dir.join("config.toml")).unwrap_or_default();
    let v = text
        .parse::<toml::Table>()
        .ok()
        .and_then(|t| t.get("dash").cloned())
        .and_then(|d| d.get("detach_key").cloned());
    match v {
        None => DetachKey::from_config(None),
        Some(toml::Value::String(s)) => DetachKey::from_config(Some(&s)),
        Some(_) => DetachKey::from_config(Some("")),
    }
}

/// The terminal's size, or 80 × 24.
pub fn term_size() -> (u16, u16) {
    let mut ws: libc::winsize = unsafe { std::mem::zeroed() };
    // SAFETY: TIOCGWINSZ fills a winsize.
    let ok = unsafe { libc::ioctl(1, libc::TIOCGWINSZ, &mut ws) } == 0
        || unsafe { libc::ioctl(0, libc::TIOCGWINSZ, &mut ws) } == 0;
    if ok && ws.ws_col > 0 && ws.ws_row > 0 {
        (ws.ws_col, ws.ws_row)
    } else {
        (80, 24)
    }
}

/// Stops a stdin reader from taking keys while another process owns the terminal.
#[derive(Default)]
pub struct Pause {
    pub want: std::sync::atomic::AtomicBool,
    pub parked: std::sync::atomic::AtomicBool,
}

impl Pause {
    /// Ask the reader to stop and wait until it has.
    pub fn hold(&self) {
        use std::sync::atomic::Ordering::SeqCst;
        self.want.store(true, SeqCst);
        let t0 = std::time::Instant::now();
        while !self.parked.load(SeqCst) && t0.elapsed() < std::time::Duration::from_secs(1) {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }
    pub fn release(&self) {
        self.want.store(false, std::sync::atomic::Ordering::SeqCst);
    }
}

/// Read stdin on a thread: each read's bytes, then `None` at EOF. Never reads while paused.
pub fn stdin_bytes(
    pause: std::sync::Arc<Pause>,
    on: impl Fn(Option<Vec<u8>>) -> bool + Send + 'static,
) {
    use std::sync::atomic::Ordering::SeqCst;
    std::thread::spawn(move || {
        let mut buf = [0u8; 4096];
        loop {
            if pause.want.load(SeqCst) {
                pause.parked.store(true, SeqCst);
                std::thread::sleep(std::time::Duration::from_millis(10));
                continue;
            }
            pause.parked.store(false, SeqCst);
            let mut pfd = libc::pollfd {
                fd: 0,
                events: libc::POLLIN,
                revents: 0,
            };
            // SAFETY: one pollfd.
            let n = unsafe { libc::poll(&mut pfd, 1, 50) };
            if n <= 0 || pause.want.load(SeqCst) {
                continue;
            }
            // SAFETY: reads into buf.
            let n = unsafe { libc::read(0, buf.as_mut_ptr().cast(), buf.len()) };
            if n > 0 {
                if !on(Some(buf[..n as usize].to_vec())) {
                    return;
                }
            } else if n == 0
                || std::io::Error::last_os_error().kind() != std::io::ErrorKind::Interrupted
            {
                on(None);
                return;
            }
        }
    });
}

enum E {
    Key(Option<Vec<u8>>),
    Att(Option<ServerMsg>),
    Watch(String, Option<ServerMsg>),
    Sig(i32),
}

/// `muzzle attach <target>` (DASH-ATT-014, -015); the exit code.
// @spec DASH-ATT-014, DASH-ATT-015
pub fn main(state_dir: &Path, config_dir: &Path, target: &str, inside_session: bool) -> i32 {
    use super::attach::{Target, resolve};
    use sandbox_core::dash::registry;
    if inside_session {
        eprintln!(
            "muzzle: attach can't run inside a muzzle session: it would hand this sandbox another session's terminal"
        );
        return 2;
    }
    let token = match sandbox_core::dash::token::create_or_read(state_dir) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("muzzle: attach: can't read the dash token: {e}");
            return 1;
        }
    };
    let found = super::discover::scan(state_dir);
    let live: Vec<_> = found
        .iter()
        .filter(|f| registry::is_live(&f.dir, &f.id))
        .filter_map(|f| registry::read_facts(&f.dir, &f.id).map(|x| (f.dir.clone(), x)))
        .collect();
    let facts: Vec<_> = live.iter().map(|(_, f)| f.clone()).collect();
    let me = match resolve(target, &facts) {
        Target::None => {
            eprintln!("muzzle: no live session matches {target:?}");
            return 1;
        }
        Target::Many(m) => {
            eprintln!("muzzle: {target:?} matches more than one session:");
            for f in m {
                eprintln!("  {}  {}  {}", f.name, f.sigil, f.session);
            }
            return 2;
        }
        Target::One(f) => f,
    };
    if !me.detached {
        eprintln!(
            "muzzle: {} wasn't started with --detach: it runs in its own terminal, attach from there",
            me.name
        );
        return 1;
    }
    let dir = live
        .iter()
        .find(|(_, f)| f.session == me.session)
        .map(|(d, _)| d.clone())
        .expect("found above");
    let (key, notice) = detach_key(config_dir);
    let (tx, rx) = std::sync::mpsc::channel::<E>();
    let t = tx.clone();
    let stream = match open(
        &dir.join(format!("{}.sock", me.session)),
        &token,
        Role::Watch,
        move |m| t.send(E::Att(m)).is_ok(),
    ) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("muzzle: {} is gone: {e}", me.name);
            return 1;
        }
    };
    // Watch connections, the target's included, keep the status line and the summary current.
    let mut watches: Vec<UnixStream> = vec![];
    for (d, f) in &live {
        let (t, id) = (tx.clone(), f.session.clone());
        if let Ok(s) = open(
            &d.join(format!("{id}.sock")),
            &token,
            Role::Watch,
            move |m| t.send(E::Watch(id.clone(), m)).is_ok(),
        ) {
            watches.push(s);
        }
    }
    let t = tx.clone();
    super::on_signals(move |s| t.send(E::Sig(s)).is_ok());
    let t = tx.clone();
    stdin_bytes(std::sync::Arc::new(Pause::default()), move |b| {
        t.send(E::Key(b)).is_ok()
    });
    if let Some(n) = &notice {
        eprintln!("muzzle: {n}");
    }
    let raw = match Raw::enter() {
        Ok(r) => r,
        Err(e) => {
            eprintln!("muzzle: attach needs a terminal: {e}");
            return 1;
        }
    };
    let mut out = std::io::stdout();
    let _ = out.write_all(b"\x1b[?1049h");
    let mut att = Attachment::start(stream, &me.session, &me.name, &me.sigil, key, term_size());
    let mut model = super::model::Model::new();
    let status = |m: &super::model::Model| {
        super::attach::status_line(
            &me.name,
            &me.sigil,
            &m.waiting_elsewhere(&me.session),
            key,
            term_size().0 as usize,
        )
    };
    let mut known: std::collections::HashSet<String> =
        live.iter().map(|(_, f)| f.session.clone()).collect();
    let mut next_scan = std::time::Instant::now() + super::discover::RESCAN;
    let finish = loop {
        // Sessions started since: watched too, for the status line (DASH-ATT-011).
        if std::time::Instant::now() >= next_scan {
            next_scan = std::time::Instant::now() + super::discover::RESCAN;
            for f in super::discover::scan(state_dir) {
                if known.contains(&f.id) || !registry::is_live(&f.dir, &f.id) {
                    continue;
                }
                known.insert(f.id.clone());
                let (t, id) = (tx.clone(), f.id.clone());
                if let Ok(s) = open(
                    &f.dir.join(format!("{id}.sock")),
                    &token,
                    Role::Watch,
                    move |m| t.send(E::Watch(id.clone(), m)).is_ok(),
                ) {
                    watches.push(s);
                }
            }
        }
        let ev =
            match rx.recv_timeout(next_scan.saturating_duration_since(std::time::Instant::now())) {
                Ok(e) => e,
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => continue,
                Err(_) => break Finish::Gone,
            };
        let mut evs = vec![ev];
        while let Ok(e) = rx.try_recv() {
            evs.push(e);
        }
        let mut done = None;
        for e in evs {
            match e {
                E::Key(Some(b)) => {
                    if att.keys(&b) {
                        done = Some(Finish::Detached("client".into(), None));
                    }
                }
                E::Key(None) => {}
                E::Att(m) => {
                    if done.is_none() {
                        done = att.message(m);
                    }
                }
                E::Watch(id, Some(m)) => model.message(&id, m, std::time::Instant::now()),
                E::Watch(id, None) => model.disconnected(&id, false, std::time::Instant::now()),
                E::Sig(s) if s == libc::SIGWINCH => {
                    let (c, r) = term_size();
                    att.resize(c, r);
                }
                E::Sig(s) => done = Some(Finish::Detached(format!("signal {s}"), None)),
            }
        }
        let _ = out.write_all(&att.frame(&status(&model)));
        let _ = out.flush();
        if let Some(f) = done {
            break f;
        }
    };
    let _ = out.write_all(RESET);
    let _ = out.write_all(b"\x1b[?1049l");
    let _ = out.flush();
    drop(raw);
    att.close();
    match finish {
        Finish::Detached(r, _) if r == "client" => 0,
        Finish::Detached(r, _) if r.starts_with("signal ") => {
            let s: i32 = r[7..].parse().unwrap_or(1);
            128 + s
        }
        Finish::Detached(r, exit) if r == "ended" => {
            let exit = exit.unwrap_or(1);
            // `ended` reaches the watch connection right after `detached`.
            let t0 = std::time::Instant::now();
            let mut summary = None;
            while summary.is_none() && t0.elapsed() < std::time::Duration::from_secs(1) {
                if let Some((_, s)) = model.session(&me.session).and_then(|s| s.ended.clone()) {
                    summary = Some(s);
                    break;
                }
                if let Ok(E::Watch(id, Some(m))) =
                    rx.recv_timeout(std::time::Duration::from_millis(50))
                {
                    model.message(&id, m, std::time::Instant::now());
                }
            }
            match summary {
                Some(s) => {
                    eprintln!(
                        "muzzle: {} ended: {}",
                        me.name,
                        super::model::summary_text(exit, &s)
                    );
                    // @spec GATE-GRD-026
                    if let Some(g) = s.guard {
                        eprintln!(
                            "muzzle: the guard quarantined {} and reverted {}: muzzle guard review {}",
                            g.quarantined, g.reverted, me.session
                        );
                    }
                }
                None => eprintln!("muzzle: {} ended: exit {exit}", me.name),
            }
            exit
        }
        Finish::Detached(r, _) if r == "taken_over" => {
            eprintln!("muzzle: another client attached to {}", me.name);
            0
        }
        Finish::Detached(..) => 0,
        Finish::Gone => {
            eprintln!("muzzle: {} is gone", me.name);
            1
        }
        Finish::Refused(m) => {
            eprintln!("muzzle: {} refused the attach: {m}", me.name);
            1
        }
    }
}
