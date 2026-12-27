//! The session's control socket (DASH-PROTO, DASH-SEC, DASH-EVT): accepts dash clients,
//! sends them the session's state and events, and takes their answers.
//!
//! Threads: one accept loop (poll on the listener and a wake pipe), one reader and one writer
//! per connection, and one ticker that samples CPU once a second while a client is connected
//! (DASH-STAT-004) and applies deferred dash-count changes. Publishing never blocks: each
//! client has a bounded queue, and a full queue drops that client (DASH-EVT-001).

use std::collections::{HashSet, VecDeque};
use std::io::{Read, Write};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, SyncSender, TrySendError, sync_channel};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, Weak};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use sandbox_core::audit::{Event, EventType, time};
use sandbox_core::dash::names;
use sandbox_core::dash::peer::{self, Peer, PeerRefusal};
use sandbox_core::dash::proto::{
    self, AttentionItem, ClientMsg, Facts, FeedEntry, PromptInfo, ProtoError, Role, Section,
    ServerMsg, Summary, VERSION, Via,
};
use sandbox_core::dash::screen;
use sandbox_core::dash::status::{DenialKey, Tracker};
use sandbox_core::dash::token::{self, TokenCheck};
use sandbox_core::gate::engine::{AnswerError, Gate, PromptSink};
use serde_json::json;

/// At most this many clients per session (DASH-EVT-002).
pub const MAX_CLIENTS: usize = 8;
/// Messages queued per client before it is dropped as slow (DASH-EVT-001).
pub const CLIENT_QUEUE: usize = 1024;
/// The first message must arrive within this (DASH-PROTO-002).
pub const HELLO_TIMEOUT: Duration = Duration::from_secs(2);
/// Feed entries kept for `welcome` (DASH-PROTO-004).
pub const FEED_KEEP: usize = 50;
/// A client that doesn't take a write for this long is gone.
const WRITE_TIMEOUT: Duration = Duration::from_secs(10);
/// Output kept for a slow attached terminal before it is replaced by a repaint (DASH-ATT-005).
pub const ATTACH_BUFFER: usize = 1 << 20;
/// The largest `out` message's data (DASH-ATT-003).
pub const OUT_MAX: usize = 16 * 1024;

/// Reads a connecting process's uid, pid and sandbox state from the socket.
pub trait PeerSource: Send + Sync {
    fn peer(&self, s: &UnixStream) -> Peer;
}

/// The OS's answer (`getpeereid`/`LOCAL_PEERPID` + `sandbox_check`; `SO_PEERCRED` +
/// `/proc/<pid>/status`).
// @spec DASH-SEC-002, DASH-SEC-003
pub struct OsPeers;

impl PeerSource for OsPeers {
    fn peer(&self, s: &UnixStream) -> Peer {
        // Unreadable credentials refuse the peer (an impossible uid, unknown sandbox state).
        peer::of_stream(s).unwrap_or(Peer {
            uid: u32::MAX,
            pid: 0,
            sandboxed: None,
        })
    }
}

/// Live descendants: pid, name, start.
pub type ProcList = Vec<(i32, String, Instant)>;

/// What the control socket needs from the rest of the session.
pub trait ControlHooks: Send + Sync {
    fn audit(&self, ev: Event);
    /// Apply a rename: validated and sanitized values, already checked (DASH-NAME-004).
    fn renamed(&self, name: &str, desc: &str);
    /// Whether the audit log can be written (DASH-PR-013).
    fn degraded(&self) -> bool;
    /// The agent's process tree's total CPU time; sampled once a second only while a client
    /// is connected (DASH-STAT-004).
    fn cpu_time(&self) -> Option<Duration>;
    /// The agent's live descendants (pid, name, start), read with `cpu_time` (DASH-STAT-003).
    fn procs(&self) -> Option<ProcList> {
        None
    }
    /// A client sent `stop` (DASH-STOP-001): begin shutdown with reason `stopped`.
    fn stop(&self, client_pid: i32) {
        let _ = client_pid;
    }
    /// A terminal attached (`true`) or detached (`false`) (CLI-INT-003, GATE-Q-012).
    fn attach_changed(&self, attached: bool) {
        let _ = attached;
    }
}

/// A detached session's pty, as an attach sees it (DASH-ATT-001, -003).
pub trait AttachPort: Send + Sync {
    /// Bytes typed at the attached terminal, for the pty master.
    fn input(&self, bytes: &[u8]);
    /// Resize the pty (already clamped).
    fn resize(&self, cols: u16, rows: u16);
    /// The screen model's repaint, plus any prompt overlay drawn again (GATE-UI-011).
    fn repaint(&self) -> Vec<u8>;
}

/// The agent's model hosts, from its preset (DASH-STAT-002).
pub fn model_hosts(preset: Option<&str>) -> Vec<&'static str> {
    match preset {
        Some("claude-code") => vec!["api.anthropic.com"],
        Some("codex") => vec!["api.openai.com", "chatgpt.com"],
        _ => vec![],
    }
}

/// Whether a proxied request counts as a model request in flight: to a model host, and
/// intercepted (tunneled connections count only as requests).
// @spec DASH-STAT-002
pub fn is_model_request(model_hosts: &[&str], host: &str, intercepted: bool) -> bool {
    intercepted && model_hosts.contains(&host)
}

pub struct ControlConfig {
    pub uid: u32,
    pub state_dir: PathBuf,
    pub max_clients: usize,
    pub queue: usize,
    pub hello_timeout: Duration,
}

impl ControlConfig {
    pub fn new(uid: u32, state_dir: PathBuf) -> Self {
        ControlConfig {
            uid,
            state_dir,
            max_clients: MAX_CLIENTS,
            queue: CLIENT_QUEUE,
            hello_timeout: HELLO_TIMEOUT,
        }
    }
}

type Line = Arc<[u8]>;

/// What a connection's writer is sent: a line, or the switch to the attached terminal's queue.
enum WMsg {
    Line(Line),
    Attach(Arc<AttConn>),
}

enum Item {
    Out(Vec<u8>),
    Line(Line),
}

#[derive(Default)]
struct AttQ {
    items: VecDeque<Item>,
    /// `Out` bytes queued.
    bytes: usize,
    /// No more items: the writer closes the connection once they are written.
    closed: bool,
}

/// The attached connection's queue: output and its few lines, in order (DASH-ATT-003).
struct AttConn {
    id: u64,
    pid: i32,
    q: Mutex<AttQ>,
    cv: Condvar,
}

impl AttConn {
    fn lock(&self) -> MutexGuard<'_, AttQ> {
        self.q.lock().unwrap_or_else(|e| e.into_inner())
    }
    fn push(&self, it: Item) {
        let mut q = self.lock();
        if q.closed {
            return;
        }
        if let Item::Out(b) = &it {
            q.bytes += b.len();
        }
        q.items.push_back(it);
        self.cv.notify_all();
    }
    /// The last item: the connection closes after it.
    fn close(&self, last: Option<&ServerMsg>) {
        let mut q = self.lock();
        if q.closed {
            return;
        }
        if let Some(m) = last {
            q.items
                .push_back(Item::Line(proto::encode_server(m).into()));
        }
        q.closed = true;
        self.cv.notify_all();
    }
}

#[derive(Default)]
struct Att {
    port: Option<Arc<dyn AttachPort>>,
    cur: Option<Arc<AttConn>>,
}

struct Slot {
    id: u64,
    pid: i32,
    role: Role,
    /// Holds the terminal: gets no events and is not a dash (DASH-ATT-003, DASH-PROTO-007).
    attached: bool,
    tx: SyncSender<WMsg>,
    /// For shutting the connection down from another thread (a slow client).
    stream: UnixStream,
    queued: Arc<AtomicUsize>,
}

struct St {
    facts: Facts,
    tracker: Tracker,
    feed: VecDeque<FeedEntry>,
    clients: Vec<Slot>,
    next_client: u64,
    /// Open prompts, oldest first (for attention items).
    open: Vec<u64>,
    /// Model requests in flight.
    models: HashSet<u64>,
    last: (Section, String, Section, Vec<AttentionItem>),
    /// A client was dropped where the gate can't be told at once (inside a gate callback).
    count_dirty: bool,
    ended: bool,
    stop: bool,
    /// Descendants the tracker knows about (DASH-STAT-003).
    procs: HashSet<i32>,
}

struct Shared {
    cfg: ControlConfig,
    gate: Arc<Gate>,
    hooks: Arc<dyn ControlHooks>,
    peers: Arc<dyn PeerSource>,
    st: Mutex<St>,
    cv: Condvar,
    /// Serializes telling the gate how many dashes are connected.
    count_lock: Mutex<()>,
    writers: AtomicUsize,
    /// Lock order: `att` before `st`, and before an `AttConn`'s queue.
    att: Mutex<Att>,
}

pub struct Control {
    sh: Arc<Shared>,
    wake: Option<OwnedFd>,
    accept: Option<JoinHandle<()>>,
    ticker: Option<JoinHandle<()>>,
}

fn event(ty: EventType, data: serde_json::Value) -> Event {
    let serde_json::Value::Object(data) = data else {
        unreachable!("event data is an object")
    };
    Event {
        ev_ns: time::now_ns(),
        ty,
        data,
    }
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, St> {
        self.st.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Dash records are written only while the log can be (DASH-PR-013).
    fn record(&self, ty: EventType, data: serde_json::Value) {
        if !self.hooks.degraded() {
            self.hooks.audit(event(ty, data));
        }
    }

    /// Queue `line` for every client; drop those whose queue is full (DASH-EVT-001). Returns
    /// whether any was dropped.
    fn send_all(&self, st: &mut St, line: &Line) -> bool {
        let mut slow = vec![];
        for c in st.clients.iter().filter(|c| !c.attached) {
            match c.tx.try_send(WMsg::Line(line.clone())) {
                Ok(()) => {
                    c.queued.fetch_add(1, Ordering::SeqCst);
                }
                Err(TrySendError::Full(_)) | Err(TrySendError::Disconnected(_)) => slow.push(c.id),
            }
        }
        for id in &slow {
            if let Some(p) = st.clients.iter().position(|c| c.id == *id) {
                let c = st.clients.remove(p);
                let _ = c.stream.shutdown(std::net::Shutdown::Both);
                self.record(
                    EventType::DashDisconnected,
                    json!({"reason": "slow", "pid": c.pid}),
                );
            }
        }
        if !slow.is_empty() {
            st.count_dirty = true;
            self.cv.notify_all();
        }
        !slow.is_empty()
    }

    fn publish(&self, st: &mut St, m: &ServerMsg) {
        if st.clients.is_empty() {
            return;
        }
        let line: Line = proto::encode_server(m).into();
        self.send_all(st, &line);
    }

    /// Recompute the status and send it when it changed (DASH-PROTO-005).
    // @spec DASH-PROTO-005, DASH-STAT-007
    fn status(&self, st: &mut St, now: Instant) {
        st.tracker.set_degraded(self.hooks.degraded());
        let (section, detail) = st.tracker.status(now);
        let activity = st.tracker.activity(now);
        let attention = st.tracker.attention();
        if st.last.0 == section
            && st.last.1 == detail
            && st.last.2 == activity
            && st.last.3 == attention
        {
            return;
        }
        st.last = (section, detail.clone(), activity, attention.clone());
        self.publish(
            st,
            &ServerMsg::Status {
                section,
                detail,
                activity: Some(activity),
                attention,
            },
        );
    }

    /// Tell the gate how many dashes are connected. Never called from inside a gate callback.
    fn sync_count(&self) {
        let _g = self.count_lock.lock().unwrap_or_else(|e| e.into_inner());
        let n = {
            let mut st = self.lock();
            st.count_dirty = false;
            dashes(&st)
        };
        self.gate.set_dashes(n);
    }

    fn att(&self) -> MutexGuard<'_, Att> {
        self.att.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// End the attachment of connection `id`, if it holds the terminal.
    fn detach(&self, id: u64, reason: &str, last: Option<&ServerMsg>) {
        let gone = {
            let mut a = self.att();
            match &a.cur {
                Some(c) if c.id == id => a.cur.take(),
                _ => None,
            }
        };
        if let Some(c) = gone {
            c.close(last);
            self.record(
                EventType::AttachEnded,
                json!({"reason": reason, "pid": c.pid}),
            );
            self.hooks.attach_changed(false);
        }
    }

    /// Remove client `id` (if still there) with `reason`, letting its writer flush first.
    fn leave(&self, id: u64, reason: &str) {
        let gone = {
            let mut st = self.lock();
            st.clients
                .iter()
                .position(|c| c.id == id)
                .map(|p| st.clients.remove(p))
        };
        if let Some(c) = gone {
            self.record(
                EventType::DashDisconnected,
                json!({"reason": reason, "pid": c.pid}),
            );
            drop(c);
            self.sync_count();
        }
    }

    /// Send one message to one client, in order with everything else it is sent.
    fn reply(&self, id: u64, m: &ServerMsg) {
        let line: Line = proto::encode_server(m).into();
        {
            let a = self.att();
            if let Some(c) = a.cur.as_ref().filter(|c| c.id == id) {
                c.push(Item::Line(line));
                return;
            }
        }
        let mut st = self.lock();
        let mut full = false;
        if let Some(c) = st.clients.iter().find(|c| c.id == id && !c.attached) {
            match c.tx.try_send(WMsg::Line(line)) {
                Ok(()) => {
                    c.queued.fetch_add(1, Ordering::SeqCst);
                }
                Err(_) => full = true,
            }
        }
        if full && let Some(p) = st.clients.iter().position(|c| c.id == id) {
            let c = st.clients.remove(p);
            let _ = c.stream.shutdown(std::net::Shutdown::Both);
            self.record(
                EventType::DashDisconnected,
                json!({"reason": "slow", "pid": c.pid}),
            );
            st.count_dirty = true;
            self.cv.notify_all();
        }
    }

    fn welcome(&self, st: &mut St) -> ServerMsg {
        let now = Instant::now();
        st.tracker.set_degraded(self.hooks.degraded());
        let (section, detail) = st.tracker.status(now);
        let activity = st.tracker.activity(now);
        let attention = st.tracker.attention();
        st.last = (section, detail.clone(), activity, attention.clone());
        ServerMsg::Welcome {
            version: VERSION,
            facts: st.facts.clone(),
            section,
            detail,
            activity: Some(activity),
            prompts: self.gate.open_prompts(),
            attention,
            feed: st.feed.iter().cloned().collect(),
        }
    }
}

/// Connected dashes, for the gate: role dash and not holding a terminal (DASH-PROTO-007).
fn dashes(st: &St) -> usize {
    st.clients
        .iter()
        .filter(|c| c.role == Role::Dash && !c.attached)
        .count()
}

fn error(code: &str, message: impl Into<String>) -> ServerMsg {
    ServerMsg::Error {
        code: code.into(),
        message: message.into(),
    }
}

/// The gate's prompt events, to every client.
struct Sink(Weak<Shared>);

impl PromptSink for Sink {
    fn opened(&self, p: &PromptInfo) {
        let Some(sh) = self.0.upgrade() else { return };
        let mut st = sh.lock();
        if !st.open.contains(&p.id) {
            st.open.push(p.id);
        }
        let open = st.open.clone();
        st.tracker.set_prompts(&open);
        sh.publish(&mut st, &ServerMsg::PromptOpen(p.clone()));
        sh.status(&mut st, Instant::now());
    }
    fn closed(&self, id: u64, outcome: &str, via: Via) {
        let Some(sh) = self.0.upgrade() else { return };
        let mut st = sh.lock();
        st.open.retain(|o| *o != id);
        let open = st.open.clone();
        st.tracker.set_prompts(&open);
        sh.publish(
            &mut st,
            &ServerMsg::PromptClose {
                id,
                outcome: outcome.into(),
                via,
            },
        );
        sh.status(&mut st, Instant::now());
    }
    fn flood(&self, on: bool) {
        let Some(sh) = self.0.upgrade() else { return };
        let mut st = sh.lock();
        st.tracker.set_flood(on);
        sh.status(&mut st, Instant::now());
    }
}

enum LineErr {
    Timeout,
    Eof,
    TooLong,
}

/// The next line from `s` (without its newline), keeping leftovers in `buf`. With a
/// deadline, the whole line must arrive by then (a trickle can't extend it).
fn read_line(
    s: &mut UnixStream,
    buf: &mut Vec<u8>,
    deadline: Option<Instant>,
) -> Result<Vec<u8>, LineErr> {
    let mut chunk = [0u8; 8192];
    loop {
        if let Some(p) = buf.iter().position(|b| *b == b'\n') {
            if p > proto::MAX_LINE {
                return Err(LineErr::TooLong);
            }
            let line = buf[..p].to_vec();
            buf.drain(..=p);
            return Ok(line);
        }
        if buf.len() > proto::MAX_LINE {
            return Err(LineErr::TooLong);
        }
        if let Some(d) = deadline {
            let left = d.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Err(LineErr::Timeout);
            }
            let _ = s.set_read_timeout(Some(left));
        }
        match s.read(&mut chunk) {
            Ok(0) => return Err(LineErr::Eof),
            Ok(n) => buf.extend_from_slice(&chunk[..n]),
            Err(e)
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                ) =>
            {
                if deadline.is_some_and(|d| Instant::now() >= d) {
                    return Err(LineErr::Timeout);
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(_) => return Err(LineErr::Eof),
        }
    }
}

/// Close a refused connection without resetting it: stop writing, then read what the peer
/// already sent, so its last message (an `error`) isn't discarded by a reset (Linux resets a
/// Unix socket closed with unread input).
fn linger(s: &UnixStream) {
    let _ = s.shutdown(std::net::Shutdown::Write);
    let _ = s.set_read_timeout(Some(Duration::from_millis(200)));
    let mut buf = [0u8; 8192];
    let mut left = 1 << 20;
    let mut r = s;
    while left > 0 {
        match r.read(&mut buf) {
            Ok(0) | Err(_) => break,
            Ok(n) => left -= n.min(left),
        }
    }
}

fn write_direct(s: &mut UnixStream, m: &ServerMsg) {
    let _ = s.set_write_timeout(Some(Duration::from_secs(2)));
    let _ = s.write_all(&proto::encode_server(m));
}

fn writer(sh: Arc<Shared>, mut s: UnixStream, rx: Receiver<WMsg>, queued: Arc<AtomicUsize>) {
    let _ = s.set_write_timeout(Some(WRITE_TIMEOUT));
    let mut failed = false;
    while let Ok(m) = rx.recv() {
        queued.fetch_sub(1, Ordering::SeqCst);
        match m {
            WMsg::Line(line) => {
                if s.write_all(&line).is_err() {
                    failed = true;
                    break;
                }
            }
            WMsg::Attach(c) => {
                failed = !attached_writer(&mut s, &c);
                // Whatever is left was for the events connection it no longer is.
                break;
            }
        }
    }
    // A closed queue ends only the writing side, so the reader can drain what the client still
    // sends; a failed write ends both, to stop the reader too.
    let _ = s.shutdown(if failed {
        std::net::Shutdown::Both
    } else {
        std::net::Shutdown::Write
    });
    sh.writers.fetch_sub(1, Ordering::SeqCst);
}

/// Write the attached connection's queue until it is closed and empty. Output goes out as
/// `out` messages of at most 16 KiB. Returns false if a write failed.
// @spec DASH-ATT-003
fn attached_writer(s: &mut UnixStream, c: &AttConn) -> bool {
    loop {
        let batch: Vec<Item> = {
            let mut q = c.lock();
            while q.items.is_empty() && !q.closed {
                q = c.cv.wait(q).unwrap_or_else(|e| e.into_inner());
            }
            if q.items.is_empty() {
                return true;
            }
            q.bytes = 0;
            q.items.drain(..).collect()
        };
        let mut buf: Vec<u8> = Vec::new();
        let mut pending: Vec<u8> = Vec::new();
        let flush = |pending: &mut Vec<u8>, buf: &mut Vec<u8>| {
            for chunk in pending.chunks(OUT_MAX) {
                buf.extend(proto::encode_server(&ServerMsg::Out(chunk.to_vec())));
            }
            pending.clear();
        };
        for it in batch {
            match it {
                Item::Out(b) => pending.extend(b),
                Item::Line(l) => {
                    flush(&mut pending, &mut buf);
                    buf.extend_from_slice(&l);
                }
            }
        }
        flush(&mut pending, &mut buf);
        if s.write_all(&buf).is_err() {
            c.close(None);
            return false;
        }
    }
}

/// One connection: the peer check, hello, then the client's messages.
// @spec DASH-SEC-002, DASH-SEC-003, DASH-SEC-004, DASH-SEC-008, DASH-PROTO-002, DASH-PROTO-003, DASH-EVT-002
fn serve(sh: Arc<Shared>, mut s: UnixStream) {
    let peer = sh.peers.peer(&s);
    let refuse = |reason: &str| {
        sh.record(
            EventType::DashRefused,
            json!({"reason": reason, "pid": peer.pid}),
        );
    };
    match peer::check(&peer, sh.cfg.uid) {
        Ok(()) => {}
        Err(PeerRefusal::Uid) => {
            refuse("uid");
            linger(&s);
            return;
        }
        Err(PeerRefusal::Sandboxed) => {
            write_direct(
                &mut s,
                &error(
                    "sandboxed",
                    "sessions refuse a dash that runs inside a sandbox; run muzzle dash from an ordinary terminal",
                ),
            );
            refuse("sandboxed");
            linger(&s);
            return;
        }
    }
    let mut buf = Vec::new();
    let deadline = Instant::now() + sh.cfg.hello_timeout;
    let first = match read_line(&mut s, &mut buf, Some(deadline)) {
        Ok(l) => l,
        Err(LineErr::Timeout) => {
            refuse("timeout");
            linger(&s);
            return;
        }
        Err(LineErr::Eof) => return,
        Err(LineErr::TooLong) => {
            refuse("protocol");
            linger(&s);
            return;
        }
    };
    let (version, tok, role) = match proto::parse_client(&first) {
        Ok(ClientMsg::Hello {
            version,
            token,
            role,
        }) => (version, token, role),
        _ => {
            refuse("protocol");
            linger(&s);
            return;
        }
    };
    if version.0 != VERSION.0 {
        write_direct(
            &mut s,
            &error(
                "version",
                format!(
                    "the dash speaks protocol {}.{} and this session speaks {}.{}; use the same muzzle for both",
                    version.0, version.1, VERSION.0, VERSION.1
                ),
            ),
        );
        refuse("version");
        linger(&s);
        return;
    }
    if token::verify(&sh.cfg.state_dir, &tok) != TokenCheck::Ok {
        refuse("token");
        linger(&s);
        return;
    }
    let _ = s.set_read_timeout(None);
    // Accept: register, queue the welcome first, and tell the gate before anything is sent.
    let (tx, rx) = sync_channel::<WMsg>(sh.cfg.queue.max(1));
    let queued = Arc::new(AtomicUsize::new(0));
    let Ok(wstream) = s.try_clone() else { return };
    let Ok(kill) = s.try_clone() else { return };
    let id = {
        let _g = sh.count_lock.lock().unwrap_or_else(|e| e.into_inner());
        let n;
        let id;
        {
            let mut st = sh.lock();
            if st.ended {
                return;
            }
            if st.clients.len() >= sh.cfg.max_clients {
                drop(st);
                write_direct(
                    &mut s,
                    &error(
                        "busy",
                        format!(
                            "this session already has {} dashes connected",
                            sh.cfg.max_clients
                        ),
                    ),
                );
                return;
            }
            id = st.next_client;
            st.next_client += 1;
            let w = sh.welcome(&mut st);
            let line: Line = proto::encode_server(&w).into();
            let _ = tx.try_send(WMsg::Line(line));
            queued.fetch_add(1, Ordering::SeqCst);
            st.clients.push(Slot {
                id,
                pid: peer.pid,
                role,
                attached: false,
                tx,
                stream: kill,
                queued: queued.clone(),
            });
            n = dashes(&st);
            st.count_dirty = false;
            sh.cv.notify_all();
        }
        sh.gate.set_dashes(n);
        id
    };
    // @spec DASH-SEC-007
    sh.record(
        EventType::DashConnected,
        json!({"pid": peer.pid, "role": match role { Role::Dash => "dash", Role::Watch => "watch" }}),
    );
    sh.writers.fetch_add(1, Ordering::SeqCst);
    {
        let sh2 = sh.clone();
        let spawned = std::thread::Builder::new()
            .name("muzzle-dash-write".into())
            .spawn(move || writer(sh2, wstream, rx, queued));
        if spawned.is_err() {
            sh.writers.fetch_sub(1, Ordering::SeqCst);
            sh.leave(id, "closed");
            return;
        }
    }
    loop {
        let line = match read_line(&mut s, &mut buf, None) {
            Ok(l) => l,
            Err(LineErr::TooLong) => {
                sh.reply(id, &error("protocol", "a line is longer than 64 KiB"));
                break;
            }
            Err(_) => break,
        };
        let m = match proto::parse_client(&line) {
            Ok(m) => m,
            Err(e) => {
                let why = match e {
                    ProtoError::TooLong => "a line is longer than 64 KiB".to_string(),
                    ProtoError::NotJson => "a line is not JSON".to_string(),
                    ProtoError::NotObject => "a line is not a JSON object".to_string(),
                    ProtoError::UnknownType(t) => {
                        format!(
                            "unknown message type {:?}",
                            names::check_desc(&t).unwrap_or_default()
                        )
                    }
                    ProtoError::BadField(f) => format!("bad or missing field {f:?}"),
                };
                sh.reply(id, &error("protocol", why));
                break;
            }
        };
        if !handle(&sh, id, peer.pid, role, m) {
            break;
        }
    }
    sh.detach(id, "closed", None);
    sh.leave(id, "closed");
    // After a protocol error the client may still be sending: read it, so closing doesn't reset
    // the connection before the client has read the error.
    let _ = s.set_read_timeout(Some(Duration::from_millis(200)));
    let mut sink = [0u8; 8192];
    let mut left = 1usize << 20;
    while left > 0 {
        match s.read(&mut sink) {
            Ok(0) | Err(_) => break,
            Ok(n) => left -= n.min(left),
        }
    }
}

/// Whether connection `id` holds the terminal.
fn holds(sh: &Shared, id: u64) -> bool {
    sh.att().cur.as_ref().is_some_and(|c| c.id == id)
}

/// Make connection `id` the attached terminal (DASH-ATT-001, -002, -004). Returns false when the
/// connection is to close.
// @spec DASH-ATT-001, DASH-ATT-002, DASH-ATT-004, DASH-ATT-009
fn attach(sh: &Arc<Shared>, id: u64, pid: i32, cols: u16, rows: u16) -> bool {
    let detached = sh.lock().facts.detached;
    let mut a = sh.att();
    let Some(port) = a.port.clone().filter(|_| detached) else {
        drop(a);
        sh.reply(
            id,
            &error(
                "not_attachable",
                "this session runs in a terminal; only sessions started with muzzle run --detach can be attached",
            ),
        );
        return false;
    };
    if a.cur.as_ref().is_some_and(|c| c.id == id) {
        // A second attach on the same connection.
        drop(a);
        sh.detach(id, "closed", None);
        return false;
    }
    let (cols, rows) = screen::clamp_size(cols, rows);
    port.resize(cols, rows);
    let conn = Arc::new(AttConn {
        id,
        pid,
        q: Mutex::new(AttQ::default()),
        cv: Condvar::new(),
    });
    conn.push(Item::Line(
        proto::encode_server(&ServerMsg::Attached { cols, rows }).into(),
    ));
    conn.push(Item::Out(port.repaint()));
    let old = a.cur.replace(conn.clone());
    // The connection leaves the events and the dash count, then its writer switches.
    let sent = {
        let mut st = sh.lock();
        match st.clients.iter_mut().find(|c| c.id == id) {
            Some(c) => {
                c.attached = true;
                c.queued.fetch_add(1, Ordering::SeqCst);
                c.tx.try_send(WMsg::Attach(conn.clone())).is_ok()
            }
            None => false,
        }
    };
    drop(a);
    if let Some(o) = &old {
        o.close(Some(&ServerMsg::Detached {
            reason: "taken_over".into(),
            exit: None,
        }));
        sh.record(
            EventType::AttachEnded,
            json!({"reason": "taken_over", "pid": o.pid}),
        );
    }
    sh.record(EventType::AttachStarted, json!({"pid": pid}));
    if old.is_none() {
        sh.hooks.attach_changed(true);
    }
    sh.sync_count();
    if !sent {
        sh.detach(id, "closed", None);
        return false;
    }
    true
}

/// One client message. Returns false when the connection is to close.
fn handle(sh: &Arc<Shared>, id: u64, pid: i32, role: Role, m: ClientMsg) -> bool {
    // @spec DASH-PROTO-007
    let acts = matches!(
        m,
        ClientMsg::Answer { .. }
            | ClientMsg::Rename { .. }
            | ClientMsg::Ack { .. }
            | ClientMsg::FloodOverride
            | ClientMsg::Stop
    );
    if acts && role == Role::Watch {
        sh.reply(
            id,
            &error("invalid", "a watching connection can't act on the session"),
        );
        return true;
    }
    match m {
        // A second hello changes nothing.
        ClientMsg::Hello { .. } => {}
        // @spec DASH-STOP-001
        ClientMsg::Stop => {
            sh.record(EventType::SessionStopped, json!({"pid": pid}));
            sh.hooks.stop(pid);
        }
        ClientMsg::Attach { cols, rows } => return attach(sh, id, pid, cols, rows),
        // @spec DASH-ATT-003
        ClientMsg::In(bytes) => {
            let port = {
                let a = sh.att();
                match &a.cur {
                    Some(c) if c.id == id => a.port.clone(),
                    _ => None,
                }
            };
            match port {
                Some(p) => p.input(&bytes),
                None => return not_attached(sh, id),
            }
        }
        ClientMsg::Resize { cols, rows } => {
            let port = {
                let a = sh.att();
                match &a.cur {
                    Some(c) if c.id == id => a.port.clone(),
                    _ => None,
                }
            };
            match port {
                Some(p) => {
                    let (c, r) = screen::clamp_size(cols, rows);
                    p.resize(c, r);
                }
                None => return not_attached(sh, id),
            }
        }
        // @spec DASH-ATT-007
        ClientMsg::Detach => {
            if !holds(sh, id) {
                return not_attached(sh, id);
            }
            sh.detach(
                id,
                "client",
                Some(&ServerMsg::Detached {
                    reason: "client".into(),
                    exit: None,
                }),
            );
            return false;
        }
        // @spec DASH-PR-001, DASH-PR-002, DASH-PR-004, DASH-PR-013
        ClientMsg::Answer { prompt, choice } => {
            let r = if sh.hooks.degraded() {
                Err(AnswerError::Degraded)
            } else {
                sh.gate.answer(prompt, choice)
            };
            match r {
                Ok(()) => {}
                Err(AnswerError::Closed) => sh.reply(
                    id,
                    &error("closed", format!("prompt {prompt} is already answered")),
                ),
                Err(AnswerError::Invalid) => sh.reply(
                    id,
                    &error("invalid", "only network prompts can be allowlisted"),
                ),
                Err(AnswerError::Degraded) => sh.reply(
                    id,
                    &error(
                        "degraded",
                        "the audit log can't be written, so this session can't take answers",
                    ),
                ),
            }
        }
        // @spec DASH-NAME-004
        ClientMsg::Rename { name, desc } => {
            let n = name.as_deref().map(names::check_name).transpose();
            let d = desc.as_deref().map(names::check_desc).transpose();
            let (Ok(n), Ok(d)) = (n, d) else {
                sh.reply(
                    id,
                    &error(
                        "invalid",
                        format!(
                            "a name is 1 to {} characters and a description at most {}",
                            names::NAME_MAX,
                            names::DESC_MAX
                        ),
                    ),
                );
                return true;
            };
            let mut st = sh.lock();
            let (old_name, old_desc) = (st.facts.name.clone(), st.facts.desc.clone());

            let name = n.unwrap_or_else(|| old_name.clone());
            let desc = d.unwrap_or_else(|| old_desc.clone());
            st.facts.name = name.clone();
            st.facts.desc = desc.clone();
            sh.hooks.renamed(&name, &desc);
            sh.record(
                EventType::SessionRenamed,
                json!({"old_name": old_name, "old_desc": old_desc, "name": name, "desc": desc}),
            );
            sh.publish(&mut st, &ServerMsg::Renamed { name, desc });
        }
        // @spec DASH-STAT-005
        ClientMsg::Ack { item } => {
            let mut st = sh.lock();
            let now = Instant::now();
            if st.tracker.ack(&item, now) {
                sh.status(&mut st, now);
            }
        }
        // @spec DASH-PR-011
        ClientMsg::FloodOverride => {
            let r = if sh.hooks.degraded() {
                Err(AnswerError::Degraded)
            } else {
                sh.gate.flood_override()
            };
            match r {
                Ok(()) => {}
                Err(AnswerError::Degraded) => sh.reply(
                    id,
                    &error(
                        "degraded",
                        "the audit log can't be written, so this session can't take answers",
                    ),
                ),
                Err(_) => sh.reply(id, &error("invalid", "the flood guard isn't active")),
            }
        }
    }
    true
}

/// Terminal messages on a connection that holds no terminal: a protocol error. A connection
/// whose terminal was taken over drops them silently (DASH-ATT-004).
fn not_attached(sh: &Arc<Shared>, id: u64) -> bool {
    let was = sh.lock().clients.iter().any(|c| c.id == id && c.attached);
    if !was {
        sh.reply(
            id,
            &error("protocol", "terminal messages need an attached connection"),
        );
        return false;
    }
    true
}

fn accept_loop(sh: Arc<Shared>, listener: UnixListener, wake: OwnedFd) {
    let lfd = listener.as_raw_fd();
    loop {
        let mut fds = [
            libc::pollfd {
                fd: lfd,
                events: libc::POLLIN,
                revents: 0,
            },
            libc::pollfd {
                fd: wake.as_raw_fd(),
                events: libc::POLLIN,
                revents: 0,
            },
        ];
        let r = unsafe { libc::poll(fds.as_mut_ptr(), 2, -1) };
        if r < 0 {
            if std::io::Error::last_os_error().kind() == std::io::ErrorKind::Interrupted {
                continue;
            }
            return;
        }
        if fds[1].revents != 0 || sh.lock().stop {
            return;
        }
        if fds[0].revents & libc::POLLIN != 0 {
            match listener.accept() {
                Ok((s, _)) => {
                    let _ = s.set_nonblocking(false);
                    let sh2 = sh.clone();
                    let _ = std::thread::Builder::new()
                        .name("muzzle-dash-read".into())
                        .spawn(move || serve(sh2, s));
                }
                Err(_) => std::thread::sleep(Duration::from_millis(10)),
            }
        }
    }
}

/// Once a second while a client is connected: sample CPU and recompute the status (the
/// Working window ends without any event). Also applies deferred dash-count changes.
// @spec DASH-STAT-004
fn ticker(sh: Arc<Shared>) {
    let mut next = Instant::now();
    loop {
        let mut st = sh.lock();
        loop {
            if st.stop {
                return;
            }
            if st.count_dirty {
                break;
            }
            if !st.clients.is_empty() && Instant::now() >= next {
                break;
            }
            st = if st.clients.is_empty() {
                // Nothing to sample: wait for a client.
                next = Instant::now();
                sh.cv.wait(st).unwrap_or_else(|e| e.into_inner())
            } else {
                let left = next.saturating_duration_since(Instant::now());
                sh.cv
                    .wait_timeout(st, left)
                    .unwrap_or_else(|e| e.into_inner())
                    .0
            };
        }
        if st.count_dirty {
            drop(st);
            sh.sync_count();
            continue;
        }
        drop(st);
        let cpu = sh.hooks.cpu_time();
        let procs = sh.hooks.procs();
        let now = Instant::now();
        let mut st = sh.lock();
        if let Some(c) = cpu {
            st.tracker.cpu(c, now);
        }
        if let Some(ps) = procs {
            let live: HashSet<i32> = ps.iter().map(|p| p.0).collect();
            let gone: Vec<i32> = st.procs.difference(&live).copied().collect();
            for pid in gone {
                st.tracker.process_exited(pid);
                st.procs.remove(&pid);
            }
            for (pid, name, at) in ps {
                if st.procs.insert(pid) {
                    st.tracker.process_started(pid, &name, at);
                }
            }
        }
        sh.status(&mut st, now);
        next = now + Duration::from_secs(1);
    }
}

impl Control {
    /// Start accepting on `listener` (DASH-PROTO, DASH-SEC).
    // @spec DASH-PROTO-002, DASH-PROTO-003, DASH-PROTO-004, DASH-SEC-004, DASH-SEC-007, DASH-EVT-002
    pub fn start(
        listener: UnixListener,
        cfg: ControlConfig,
        gate: Arc<Gate>,
        facts: Facts,
        peers: Arc<dyn PeerSource>,
        hooks: Arc<dyn ControlHooks>,
    ) -> Control {
        let sh = Arc::new(Shared {
            cfg,
            gate: gate.clone(),
            hooks,
            peers,
            st: Mutex::new(St {
                facts,
                tracker: Tracker::new(),
                feed: VecDeque::new(),
                clients: vec![],
                next_client: 0,
                open: vec![],
                models: HashSet::new(),
                last: (Section::Idle, String::new(), Section::Idle, vec![]),
                count_dirty: false,
                ended: false,
                stop: false,
                procs: HashSet::new(),
            }),
            cv: Condvar::new(),
            count_lock: Mutex::new(()),
            writers: AtomicUsize::new(0),
            att: Mutex::new(Att::default()),
        });
        {
            let mut st = sh.lock();
            st.open = gate.open_prompts().iter().map(|p| p.id).collect();
            let open = st.open.clone();
            st.tracker.set_prompts(&open);
        }
        gate.set_sink(Arc::new(Sink(Arc::downgrade(&sh))));
        let mut p = [0i32; 2];
        let piped = unsafe { libc::pipe(p.as_mut_ptr()) } == 0;
        let (wake, accept) = if piped {
            let (r, w) = unsafe { (OwnedFd::from_raw_fd(p[0]), OwnedFd::from_raw_fd(p[1])) };
            for fd in [r.as_raw_fd(), w.as_raw_fd()] {
                unsafe { libc::fcntl(fd, libc::F_SETFD, libc::FD_CLOEXEC) };
            }
            let sh2 = sh.clone();
            let h = std::thread::Builder::new()
                .name("muzzle-dash-accept".into())
                .spawn(move || accept_loop(sh2, listener, r))
                .ok();
            (Some(w), h)
        } else {
            (None, None)
        };
        let sh2 = sh.clone();
        let ticker = std::thread::Builder::new()
            .name("muzzle-dash-tick".into())
            .spawn(move || ticker(sh2))
            .ok();
        Control {
            sh,
            wake,
            accept,
            ticker,
        }
    }

    /// Make the session attachable through `port` (detached sessions only, DASH-ATT-002).
    pub fn set_attach_port(&self, port: Arc<dyn AttachPort>) {
        self.sh.att().port = Some(port);
    }

    /// Bytes for the attached terminal (an overlay), not the agent's output.
    pub fn output(&self, bytes: &[u8]) {
        self.output_fed(bytes, |_| {});
    }

    /// The agent's output: `feed` (the screen model) and the attached connection's queue see it
    /// in the same order, so a repaint never misses or repeats output. A queue over 1 MiB is
    /// replaced by a repaint (DASH-ATT-005). Never blocks on the connection.
    // @spec DASH-ATT-003, DASH-ATT-005
    pub fn output_fed(&self, bytes: &[u8], feed: impl FnOnce(&[u8])) {
        let a = self.sh.att();
        feed(bytes);
        let Some(c) = &a.cur else { return };
        if bytes.is_empty() {
            return;
        }
        let over = c.lock().bytes + bytes.len() > ATTACH_BUFFER;
        if over {
            let paint = a.port.as_ref().map(|p| p.repaint()).unwrap_or_default();
            let mut q = c.lock();
            if q.closed {
                return;
            }
            q.items.retain(|i| matches!(i, Item::Line(_)));
            q.bytes = paint.len();
            q.items.push_back(Item::Out(paint));
            c.cv.notify_all();
        } else {
            c.push(Item::Out(bytes.to_vec()));
        }
    }

    /// Whether a terminal is attached.
    pub fn attached(&self) -> bool {
        self.sh.att().cur.is_some()
    }

    /// Send a message to every client without blocking (DASH-EVT-001, -003).
    // @spec DASH-EVT-001, DASH-EVT-003
    pub fn publish(&self, m: ServerMsg) {
        let mut st = self.sh.lock();
        self.sh.publish(&mut st, &m);
    }

    /// A feed entry: kept for `welcome` and sent (DASH-PROTO-004, -005).
    pub fn feed(&self, e: FeedEntry, key: Option<DenialKey>) {
        let now = Instant::now();
        let mut st = self.sh.lock();
        if let Some(k) = key {
            st.tracker.denial(k, now);
        }
        st.feed.push_back(e.clone());
        while st.feed.len() > FEED_KEEP {
            st.feed.pop_front();
        }
        self.sh.publish(&mut st, &ServerMsg::Feed(e));
        self.sh.status(&mut st, now);
    }

    /// Any request through the proxy, and whether it went to a model host (DASH-STAT-002).
    pub fn request(&self, id: u64, model: bool) {
        let now = Instant::now();
        let mut st = self.sh.lock();
        if model {
            st.models.insert(id);
            st.tracker.model_start(id, now);
        } else {
            st.tracker.request(now);
        }
        self.sh.status(&mut st, now);
    }
    pub fn request_end(&self, id: u64) {
        let now = Instant::now();
        let mut st = self.sh.lock();
        if st.models.remove(&id) {
            st.tracker.model_end(id, now);
        } else {
            st.tracker.request(now);
        }
        self.sh.status(&mut st, now);
    }

    /// A descendant of the agent started or exited (DASH-STAT-003).
    pub fn process_started(&self, pid: i32, name: &str) {
        let now = Instant::now();
        let mut st = self.sh.lock();
        st.tracker.process_started(pid, name, now);
        self.sh.status(&mut st, now);
    }
    pub fn process_exited(&self, pid: i32) {
        let mut st = self.sh.lock();
        st.tracker.process_exited(pid);
        self.sh.status(&mut st, Instant::now());
    }

    /// The session's unresolved guard items (DASH-STAT-001).
    pub fn guard_items(&self, items: &[sandbox_core::dash::status::GuardItem]) {
        let mut st = self.sh.lock();
        st.tracker.set_guard(items);
        self.sh.status(&mut st, Instant::now());
    }

    /// The session's project directory, as its facts record it.
    pub fn project(&self) -> std::path::PathBuf {
        std::path::PathBuf::from(&self.sh.lock().facts.project)
    }

    /// Connected and accepted clients.
    pub fn clients(&self) -> usize {
        self.sh.lock().clients.len()
    }

    /// Whether the session is buffering anything for clients (DASH-EVT-003).
    pub fn buffered(&self) -> usize {
        self.sh
            .lock()
            .clients
            .iter()
            .map(|c| c.queued.load(Ordering::SeqCst))
            .sum()
    }

    fn stop(&mut self) {
        {
            let mut st = self.sh.lock();
            st.stop = true;
            self.sh.cv.notify_all();
        }
        if let Some(w) = self.wake.take() {
            let _ = unsafe { libc::write(w.as_raw_fd(), b"x".as_ptr().cast(), 1) };
            drop(w);
        }
        if let Some(h) = self.accept.take() {
            let _ = h.join();
        }
        if let Some(h) = self.ticker.take() {
            let _ = h.join();
        }
    }

    /// Send `ended`, close every client with `shutdown`, stop accepting.
    pub fn end(mut self, exit: i32, summary: Summary) {
        // @spec DASH-ATT-008
        let att = self.sh.att().cur.take();
        if let Some(c) = att {
            c.close(Some(&ServerMsg::Detached {
                reason: "ended".into(),
                exit: Some(exit),
            }));
            self.sh.record(
                EventType::AttachEnded,
                json!({"reason": "ended", "pid": c.pid}),
            );
        }
        let gone = {
            let mut st = self.sh.lock();
            self.sh
                .publish(&mut st, &ServerMsg::Ended { exit, summary });
            st.ended = true;
            std::mem::take(&mut st.clients)
        };
        for c in &gone {
            self.sh.record(
                EventType::DashDisconnected,
                json!({"reason": "shutdown", "pid": c.pid}),
            );
        }
        // Dropping the senders lets each writer flush `ended`, then close.
        drop(gone);
        self.sh.sync_count();
        self.stop();
        let t0 = Instant::now();
        while self.sh.writers.load(Ordering::SeqCst) > 0 && t0.elapsed() < Duration::from_secs(1) {
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

impl Drop for Control {
    fn drop(&mut self) {
        self.stop();
        let gone = std::mem::take(&mut self.sh.lock().clients);
        for c in &gone {
            let _ = c.stream.shutdown(std::net::Shutdown::Both);
        }
        if let Some(c) = self.sh.att().cur.take() {
            c.close(None);
        }
    }
}
