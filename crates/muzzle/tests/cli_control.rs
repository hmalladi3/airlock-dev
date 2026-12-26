//! The session's control socket, in process: DASH-PROTO, DASH-SEC-002..004/-007, DASH-EVT,
//! DASH-NAME-004, DASH-PR (socket side), DASH-STAT (socket side). A real Unix socket, a real
//! gate, and a fake peer source (the real one is exercised in `cli_dash_session.rs`).

use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use muzzle_cli::control::*;
use sandbox_core::audit::{Event, EventType};
use sandbox_core::dash::peer::Peer;
use sandbox_core::dash::proto::*;
use sandbox_core::dash::status::DenialKey;
use sandbox_core::dash::token;
use sandbox_core::gate::engine::{
    Cancel, Gate, GateConfig, GateHooks, Grant, NetDescriptor, Overlay, PersistRefusal, Verdict,
};
use sandbox_core::gate::{Action, Class, Facts as GateFacts, GateRule, Match};
use sandbox_core::http::Request;
use sandbox_core::policy::{DomainPattern, LayerKind};

/// CI's slow runners: MUZZLE_PERF_RELAX scales every "by now it has happened" bound.
fn relax() -> u32 {
    std::env::var("MUZZLE_PERF_RELAX")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(1)
}
/// How long a wait for something that must happen may take.
fn wait() -> Duration {
    Duration::from_secs(5) * relax()
}
/// Allowed lateness past a specified deadline (never earliness).
fn slack() -> Duration {
    Duration::from_millis(300) * relax()
}

// ---------------------------------------------------------------------------------------------
// Fakes

/// A terminal nobody answers.
struct Silent;
impl Overlay for Silent {
    fn open(&self) {}
    fn write(&self, _: &[u8]) {}
    fn read(&self, t: Duration) -> Option<Vec<u8>> {
        std::thread::sleep(t.min(Duration::from_millis(20)));
        None
    }
    fn close(&self) {}
    fn nudge(&self) {}
    fn full_screen(&self) -> bool {
        true
    }
}

#[derive(Default)]
struct H {
    events: Mutex<Vec<Event>>,
    renamed: Mutex<Vec<(String, String)>>,
    degraded: AtomicBool,
    cpu: Mutex<Duration>,
    cpu_calls: AtomicUsize,
}

impl GateHooks for H {
    fn audit(&self, ev: Event) {
        self.events.lock().unwrap().push(ev);
    }
    fn persist_allow(&self, _: &str, _: u16) -> Result<(), PersistRefusal> {
        Ok(())
    }
}

impl ControlHooks for H {
    fn audit(&self, ev: Event) {
        self.events.lock().unwrap().push(ev);
    }
    fn renamed(&self, name: &str, desc: &str) {
        self.renamed
            .lock()
            .unwrap()
            .push((name.into(), desc.into()));
    }
    fn degraded(&self) -> bool {
        self.degraded.load(Ordering::SeqCst)
    }
    fn cpu_time(&self) -> Option<Duration> {
        self.cpu_calls.fetch_add(1, Ordering::SeqCst);
        Some(*self.cpu.lock().unwrap())
    }
}

impl H {
    fn of(&self, ty: EventType) -> Vec<serde_json::Map<String, serde_json::Value>> {
        self.events
            .lock()
            .unwrap()
            .iter()
            .filter(|e| e.ty == ty)
            .map(|e| e.data.clone())
            .collect()
    }
    fn reasons(&self, ty: EventType) -> Vec<String> {
        self.of(ty)
            .iter()
            .map(|d| d["reason"].as_str().unwrap_or("").to_string())
            .collect()
    }
}

struct Peers(Mutex<Peer>);
impl PeerSource for Peers {
    fn peer(&self, _: &UnixStream) -> Peer {
        self.0.lock().unwrap().clone()
    }
}

fn uid() -> u32 {
    unsafe { libc::getuid() }
}

// ---------------------------------------------------------------------------------------------
// The rig: one session's control socket

struct Rig {
    _d: tempfile::TempDir,
    state: PathBuf,
    sock: PathBuf,
    gate: Arc<Gate>,
    hooks: Arc<H>,
    peers: Arc<Peers>,
    control: Option<Control>,
    tok: [u8; 32],
}

fn facts() -> Facts {
    Facts {
        session: "01MAKJ2BQRVWVTTW2DKAQWRT6G".into(),
        sigil: "K7QF".into(),
        name: "rustcli".into(),
        desc: "".into(),
        project: "/r/rustcli".into(),
        agent: "claude".into(),
        argc: 2,
        pid: 4121,
        start_ns: 1,
        interactive: false,
    }
}

fn rules() -> Vec<GateRule> {
    vec![GateRule {
        id: "del".into(),
        matches: vec![Match {
            hosts: vec![DomainPattern {
                host: "api.example.com".into(),
                wildcard: false,
                port: None,
            }],
            methods: vec!["DELETE".into()],
            path: None,
            graphql: None,
            git_push: None,
        }],
        class: Class::Destructive,
        action: Action::Prompt,
        reason: "deletes".into(),
        layer: LayerKind::User,
    }]
}

fn gate_cfg(interactive: bool) -> GateConfig {
    GateConfig {
        interactive,
        input_guard: Duration::from_millis(100),
        prompt_timeout: Duration::from_secs(30),
        dash_timeout: Duration::from_secs(30),
        ..GateConfig::default()
    }
}

fn rig_with(interactive: bool, tune: impl FnOnce(&mut ControlConfig)) -> Rig {
    let d = tempfile::tempdir_in("/tmp").unwrap();
    let base = std::fs::canonicalize(d.path()).unwrap();
    let state = base.join("state");
    std::fs::create_dir_all(state.join("run")).unwrap();
    let sock = state.join("run/s.sock");
    let listener = UnixListener::bind(&sock).unwrap();
    let hooks = Arc::new(H::default());
    let gate = Arc::new(Gate::new(
        rules(),
        gate_cfg(interactive),
        Arc::new(Silent),
        hooks.clone(),
    ));
    let peers = Arc::new(Peers(Mutex::new(Peer {
        uid: uid(),
        pid: std::process::id() as i32,
        sandboxed: Some(false),
    })));
    let mut cfg = ControlConfig::new(uid(), state.clone());
    tune(&mut cfg);
    let tok = token::create_or_read(&state).unwrap();
    let control = Control::start(
        listener,
        cfg,
        gate.clone(),
        facts(),
        peers.clone(),
        hooks.clone(),
    );
    Rig {
        _d: d,
        state,
        sock,
        gate,
        hooks,
        peers,
        control: Some(control),
        tok,
    }
}

fn rig() -> Rig {
    rig_with(false, |_| {})
}

impl Rig {
    fn c(&self) -> &Control {
        self.control.as_ref().unwrap()
    }
    fn raw(&self) -> Client {
        Client::connect(&self.sock)
    }
    /// A client that sent a valid hello and got its welcome.
    fn client(&self) -> (Client, ServerMsg) {
        let mut c = self.raw();
        c.send(&ClientMsg::Hello {
            version: VERSION,
            token: self.tok.to_vec(),
        });
        let w = c.recv().expect("welcome");
        assert!(
            matches!(w, ServerMsg::Welcome { .. }),
            "first message: {w:?}"
        );
        (c, w)
    }
    fn until(&self, what: &str, f: impl Fn(&Self) -> bool) {
        let t0 = Instant::now();
        while !f(self) {
            assert!(t0.elapsed() < wait(), "never happened: {what}");
            std::thread::sleep(Duration::from_millis(5));
        }
    }
    fn net(&self, h: &str) -> JoinHandle<Verdict> {
        let g = self.gate.clone();
        let d = NetDescriptor {
            host: h.into(),
            port: 443,
            private_addr: None,
            process: None,
            placeholder_seen: false,
        };
        std::thread::spawn(move || g.network_access(&d, &Cancel::default()))
    }
    fn del(&self) -> JoinHandle<Verdict> {
        let g = self.gate.clone();
        let r = Request::new("DELETE", "api.example.com", 443, "/x");
        std::thread::spawn(move || g.evaluate(&r, &GateFacts::default(), &Cancel::default()))
    }
    fn feed_denial(&self, host: &str, n: u64) {
        self.c().feed(
            FeedEntry {
                time_ns: n,
                kind: FeedKind::Denial {
                    host: host.into(),
                    rule: None,
                    reason: "not_allowlisted".into(),
                    plain: "the host isn't allowed in this session".into(),
                },
            },
            Some(DenialKey::Host(host.into())),
        );
    }
}

struct Client {
    r: BufReader<UnixStream>,
    w: UnixStream,
}

impl Client {
    fn connect(p: &std::path::Path) -> Client {
        let s = UnixStream::connect(p).unwrap();
        s.set_read_timeout(Some(wait())).unwrap();
        Client {
            r: BufReader::new(s.try_clone().unwrap()),
            w: s,
        }
    }
    fn send(&mut self, m: &ClientMsg) {
        let _ = self.w.write_all(&encode_client(m));
    }
    fn line(&mut self, bytes: &[u8]) {
        let _ = self.w.write_all(bytes);
        let _ = self.w.write_all(b"\n");
    }
    /// The next message; `None` at end of stream. Panics after `wait()` of silence.
    fn recv(&mut self) -> Option<ServerMsg> {
        let mut l = Vec::new();
        match self.r.read_until(b'\n', &mut l) {
            Ok(0) => None,
            Ok(_) => Some(parse_server(l.strip_suffix(b"\n").unwrap_or(&l)).expect("server line")),
            Err(e) if e.kind() == std::io::ErrorKind::ConnectionReset => None,
            Err(e) => panic!("no message within {:?}: {e}", wait()),
        }
    }
    /// Skip messages until one matches.
    fn until(&mut self, f: impl Fn(&ServerMsg) -> bool) -> ServerMsg {
        loop {
            let m = self.recv().expect("stream ended first");
            if f(&m) {
                return m;
            }
        }
    }
    /// Whether the stream ends (after any messages) within `d`.
    fn ends_within(&mut self, d: Duration) -> bool {
        // macOS refuses SO_RCVTIMEO (EINVAL) once the peer has closed: then it has ended.
        let _ = self.w.set_read_timeout(Some(d));
        let _ = self.r.get_ref().set_read_timeout(Some(d));
        let mut buf = Vec::new();
        self.r.read_to_end(&mut buf).is_ok()
    }
    fn error(&mut self) -> (String, String) {
        match self.until(|m| matches!(m, ServerMsg::Error { .. })) {
            ServerMsg::Error { code, message } => (code, message),
            _ => unreachable!(),
        }
    }
}

fn hello(tok: &[u8]) -> ClientMsg {
    ClientMsg::Hello {
        version: VERSION,
        token: tok.to_vec(),
    }
}

// ---------------------------------------------------------------------------------------------
// DASH-PROTO-001: framing and types

// @spec DASH-PROTO-001
#[test]
fn proto_001_an_oversize_line_gets_a_protocol_error_and_closes() {
    let r = rig();
    let (mut c, _) = r.client();
    let mut big = br#"{"type":"ack","item":""#.to_vec();
    big.extend(vec![b'a'; MAX_LINE]);
    big.extend(br#""}"#);
    c.line(&big);
    assert_eq!(c.error().0, "protocol");
    assert!(c.ends_within(wait()));
}

#[test]
fn proto_001_an_oversize_line_without_a_newline_is_refused_too() {
    // A client that never sends a newline cannot make the session buffer without bound.
    let r = rig();
    let (mut c, _) = r.client();
    let chunk = vec![b'a'; 16 * 1024];
    for _ in 0..8 {
        if c.w.write_all(&chunk).is_err() {
            break;
        }
    }
    assert_eq!(c.error().0, "protocol");
    assert!(c.ends_within(wait()));
}

#[test]
fn proto_001_a_line_of_exactly_64_kib_is_accepted() {
    let r = rig();
    let (mut c, _) = r.client();
    let head = br#"{"type":"rename","desc":""#;
    let tail = br#""}"#;
    // The description is far over 120 characters: the line is valid, the rename is not.
    let mut line = head.to_vec();
    line.extend(vec![b'd'; MAX_LINE - head.len() - tail.len()]);
    line.extend(tail);
    assert_eq!(line.len(), MAX_LINE);
    c.line(&line);
    assert_eq!(c.error().0, "invalid", "parsed, then refused as a rename");
    // The connection survives.
    c.send(&ClientMsg::Rename {
        name: Some("ok".into()),
        desc: None,
    });
    c.until(|m| matches!(m, ServerMsg::Renamed { .. }));
}

#[test]
fn proto_001_bad_lines_get_a_protocol_error_and_close() {
    for bad in [
        &b"not json"[..],
        b"[1,2]",
        b"42",
        b"{\"type\":\"welcome\"}",
        b"{\"type\":\"frobnicate\"}",
        b"{\"no_type\":1}",
        b"{\"type\":\"ack\",\"item\":\"\xff\"}",
    ] {
        let r = rig();
        let (mut c, _) = r.client();
        c.line(bad);
        assert_eq!(
            c.error().0,
            "protocol",
            "{:?}",
            String::from_utf8_lossy(bad)
        );
        assert!(c.ends_within(wait()));
        r.until("disconnected", |r| r.c().clients() == 0);
    }
}

#[test]
fn proto_001_a_protocol_error_leaves_other_clients_connected() {
    let r = rig();
    let (mut good, _) = r.client();
    let (mut bad, _) = r.client();
    bad.line(b"garbage");
    assert_eq!(bad.error().0, "protocol");
    r.until("one left", |r| r.c().clients() == 1);
    good.send(&ClientMsg::Rename {
        name: Some("still".into()),
        desc: None,
    });
    good.until(|m| matches!(m, ServerMsg::Renamed { .. }));
}

#[test]
fn proto_001_messages_split_across_writes_are_reassembled() {
    let r = rig();
    let mut c = r.raw();
    let bytes = encode_client(&hello(&r.tok));
    for b in bytes {
        c.w.write_all(&[b]).unwrap();
        std::thread::sleep(Duration::from_millis(1));
    }
    assert!(matches!(c.recv(), Some(ServerMsg::Welcome { .. })));
}

#[test]
fn proto_001_several_messages_in_one_write_are_all_handled() {
    let r = rig();
    let mut c = r.raw();
    let mut bytes = encode_client(&hello(&r.tok));
    bytes.extend(encode_client(&ClientMsg::Rename {
        name: Some("a".into()),
        desc: None,
    }));
    bytes.extend(encode_client(&ClientMsg::Rename {
        name: Some("b".into()),
        desc: None,
    }));
    c.w.write_all(&bytes).unwrap();
    assert!(matches!(c.recv(), Some(ServerMsg::Welcome { .. })));
    let names: Vec<String> = (0..2)
        .map(
            |_| match c.until(|m| matches!(m, ServerMsg::Renamed { .. })) {
                ServerMsg::Renamed { name, .. } => name,
                _ => unreachable!(),
            },
        )
        .collect();
    assert_eq!(names, vec!["a", "b"]);
}

// ---------------------------------------------------------------------------------------------
// DASH-PROTO-002 / -003: hello

// @spec DASH-PROTO-002
#[test]
fn proto_002_a_first_message_other_than_hello_closes_and_records_protocol() {
    let r = rig();
    let mut c = r.raw();
    c.send(&ClientMsg::Answer {
        prompt: 1,
        choice: Choice::ApproveOnce,
    });
    assert!(c.ends_within(wait()));
    r.until("refused", |r| {
        !r.hooks.of(EventType::DashRefused).is_empty()
    });
    assert_eq!(r.hooks.reasons(EventType::DashRefused), vec!["protocol"]);
    assert_eq!(r.hooks.of(EventType::DashConnected).len(), 0);
}

#[test]
fn proto_002_garbage_before_hello_is_protocol() {
    let r = rig();
    let mut c = r.raw();
    c.line(b"GET / HTTP/1.1");
    assert!(c.ends_within(wait()));
    r.until("refused", |r| {
        !r.hooks.of(EventType::DashRefused).is_empty()
    });
    assert_eq!(r.hooks.reasons(EventType::DashRefused), vec!["protocol"]);
}

#[test]
fn proto_002_no_hello_within_the_timeout_closes_and_records_timeout() {
    let r = rig_with(false, |c| c.hello_timeout = Duration::from_millis(400));
    let mut c = r.raw();
    let t0 = Instant::now();
    assert!(c.ends_within(wait()));
    let e = t0.elapsed();
    assert!(
        e >= Duration::from_millis(380) && e <= Duration::from_millis(400) + slack(),
        "{e:?}"
    );
    r.until("refused", |r| {
        !r.hooks.of(EventType::DashRefused).is_empty()
    });
    assert_eq!(r.hooks.reasons(EventType::DashRefused), vec!["timeout"]);
}

#[test]
fn proto_002_a_partial_hello_still_times_out() {
    let r = rig_with(false, |c| c.hello_timeout = Duration::from_millis(400));
    let mut c = r.raw();
    c.w.write_all(br#"{"type":"hel"#).unwrap();
    let t0 = Instant::now();
    assert!(c.ends_within(wait()));
    assert!(t0.elapsed() <= Duration::from_millis(400) + slack());
    r.until("refused", |r| {
        !r.hooks.of(EventType::DashRefused).is_empty()
    });
    assert_eq!(r.hooks.reasons(EventType::DashRefused), vec!["timeout"]);
}

#[test]
fn proto_002_a_trickled_hello_cannot_extend_the_timeout() {
    let r = rig_with(false, |c| c.hello_timeout = Duration::from_millis(400));
    let mut c = r.raw();
    let t0 = Instant::now();
    let w = c.w.try_clone().unwrap();
    let trickle = std::thread::spawn(move || {
        let mut w = w;
        for b in br#"{"type":"hello","version":"1.0","token":"#.iter() {
            if w.write_all(&[*b]).is_err() {
                return;
            }
            std::thread::sleep(Duration::from_millis(40));
        }
    });
    assert!(c.ends_within(wait()));
    assert!(
        t0.elapsed() <= Duration::from_millis(400) + slack(),
        "{:?}",
        t0.elapsed()
    );
    trickle.join().unwrap();
}

#[test]
fn proto_002_hello_timeout_is_2s() {
    assert_eq!(HELLO_TIMEOUT, Duration::from_secs(2));
    assert_eq!(
        ControlConfig::new(1, "/x".into()).hello_timeout,
        HELLO_TIMEOUT
    );
}

#[test]
fn proto_002_a_silent_client_does_not_block_others() {
    let r = rig_with(false, |c| c.hello_timeout = Duration::from_secs(2));
    let _silent = r.raw();
    let t0 = Instant::now();
    let (_c, _) = r.client();
    assert!(
        t0.elapsed() < Duration::from_millis(500) * relax(),
        "accepted while another waits"
    );
}

// @spec DASH-PROTO-003
#[test]
fn proto_003_another_major_version_is_refused_naming_both() {
    for v in [(2, 0), (0, 9), (99, 1)] {
        let r = rig();
        let mut c = r.raw();
        c.send(&ClientMsg::Hello {
            version: v,
            token: r.tok.to_vec(),
        });
        let (code, msg) = c.error();
        assert_eq!(code, "version");
        assert!(
            msg.contains(&format!("{}.{}", v.0, v.1)) && msg.contains("1.0"),
            "{msg}"
        );
        assert!(c.ends_within(wait()));
        r.until("refused", |r| {
            !r.hooks.of(EventType::DashRefused).is_empty()
        });
        assert_eq!(r.hooks.reasons(EventType::DashRefused), vec!["version"]);
    }
}

#[test]
fn proto_003_another_minor_version_is_accepted() {
    let r = rig();
    let mut c = r.raw();
    c.send(&ClientMsg::Hello {
        version: (1, 7),
        token: r.tok.to_vec(),
    });
    assert!(matches!(c.recv(), Some(ServerMsg::Welcome { .. })));
}

#[test]
fn proto_003_version_is_checked_before_the_token() {
    let r = rig();
    let mut c = r.raw();
    c.send(&ClientMsg::Hello {
        version: (2, 0),
        token: vec![0; 32],
    });
    assert_eq!(c.error().0, "version");
}

// ---------------------------------------------------------------------------------------------
// DASH-PROTO-004: welcome

// @spec DASH-PROTO-004
#[test]
fn proto_004_welcome_carries_facts_status_prompts_attention_and_feed() {
    let r = rig_with(true, |_| {});
    let _p = r.net("waiting.example.com");
    r.until("prompt queued", |r| r.gate.open_prompts().len() == 1);
    for n in 1..=60 {
        r.feed_denial(&format!("h{n}.example"), n);
    }
    let (_c, w) = r.client();
    let ServerMsg::Welcome {
        version,
        facts: f,
        section,
        prompts,
        attention,
        feed,
        ..
    } = w
    else {
        unreachable!()
    };
    assert_eq!(version, VERSION);
    assert_eq!(f, facts());
    assert_eq!(section, Section::Attention);
    assert_eq!(prompts.len(), 1);
    assert_eq!(prompts[0].host, "waiting.example.com");
    assert!(prompts[0].remaining_ms > 0);
    assert!(
        attention
            .iter()
            .any(|a| a.id == format!("prompt:{}", prompts[0].id)),
        "{attention:?}"
    );
    assert_eq!(feed.len(), FEED_KEEP);
    assert_eq!(FEED_KEEP, 50);
    let times: Vec<u64> = feed.iter().map(|e| e.time_ns).collect();
    assert_eq!(
        times,
        (11..=60).collect::<Vec<_>>(),
        "the newest 50, oldest first"
    );
    r.gate.shutdown();
}

#[test]
fn proto_004_welcome_of_a_quiet_session() {
    let r = rig();
    let (_c, w) = r.client();
    let ServerMsg::Welcome {
        section,
        detail,
        prompts,
        attention,
        feed,
        ..
    } = w
    else {
        unreachable!()
    };
    assert_eq!(section, Section::Idle);
    assert_eq!(detail, "");
    assert!(prompts.is_empty() && attention.is_empty() && feed.is_empty());
}

#[test]
fn proto_004_welcome_reflects_a_rename() {
    let r = rig();
    let (mut a, _) = r.client();
    a.send(&ClientMsg::Rename {
        name: Some("api".into()),
        desc: Some("fix it".into()),
    });
    a.until(|m| matches!(m, ServerMsg::Renamed { .. }));
    let (_b, w) = r.client();
    let ServerMsg::Welcome { facts: f, .. } = w else {
        unreachable!()
    };
    assert_eq!((f.name.as_str(), f.desc.as_str()), ("api", "fix it"));
}

#[test]
fn proto_004_nothing_is_sent_before_welcome() {
    // An event racing the accept is delivered after welcome (or folded into it), never before.
    for _ in 0..20 {
        let r = rig();
        let mut c = r.raw();
        c.send(&hello(&r.tok));
        r.feed_denial("race.example", 1);
        assert!(matches!(c.recv(), Some(ServerMsg::Welcome { .. })));
    }
}

#[test]
fn proto_004_an_acknowledged_burst_is_not_in_welcome() {
    let r = rig();
    for n in 0..3 {
        r.feed_denial("b.example", n);
    }
    let (mut a, w) = r.client();
    let ServerMsg::Welcome { attention, .. } = w else {
        unreachable!()
    };
    assert_eq!(
        attention.iter().map(|a| a.id.as_str()).collect::<Vec<_>>(),
        vec!["burst:host:b.example"]
    );
    a.send(&ClientMsg::Ack {
        item: "burst:host:b.example".into(),
    });
    a.until(|m| matches!(m, ServerMsg::Status { attention, .. } if attention.is_empty()));
    let (_b, w) = r.client();
    let ServerMsg::Welcome { attention, .. } = w else {
        unreachable!()
    };
    assert!(attention.is_empty());
}

// ---------------------------------------------------------------------------------------------
// DASH-PROTO-005: the event stream

// @spec DASH-PROTO-005
#[test]
fn proto_005_prompt_open_and_close_reach_every_client() {
    let r = rig();
    let (mut a, _) = r.client();
    let (mut b, _) = r.client();
    let h = r.net("p.example.com");
    let ServerMsg::PromptOpen(p) = a.until(|m| matches!(m, ServerMsg::PromptOpen(_))) else {
        unreachable!()
    };
    assert_eq!(p.host, "p.example.com");
    assert!(
        matches!(b.until(|m| matches!(m, ServerMsg::PromptOpen(_))), ServerMsg::PromptOpen(q) if q == p)
    );
    a.send(&ClientMsg::Answer {
        prompt: p.id,
        choice: Choice::ApproveOnce,
    });
    assert_eq!(h.join().unwrap(), Verdict::Allow(Some(Grant::Once)));
    for c in [&mut a, &mut b] {
        assert_eq!(
            c.until(|m| matches!(m, ServerMsg::PromptClose { .. })),
            ServerMsg::PromptClose {
                id: p.id,
                outcome: "approve_once".into(),
                via: Via::Dash
            }
        );
    }
}

#[test]
fn proto_005_feed_entries_are_sent_in_order() {
    let r = rig();
    let (mut a, _) = r.client();
    for n in 1..=5 {
        r.feed_denial("f.example", n);
    }
    let mut seen = vec![];
    while seen.len() < 5 {
        if let ServerMsg::Feed(e) = a.recv().unwrap() {
            seen.push(e.time_ns);
        }
    }
    assert_eq!(seen, vec![1, 2, 3, 4, 5]);
}

#[test]
fn proto_005_guard_events_are_fed() {
    let r = rig();
    let (mut a, _) = r.client();
    let e = FeedEntry {
        time_ns: 9,
        kind: FeedKind::Guard {
            kind: "quarantine".into(),
            path: ".git/hooks/pre-push".into(),
            shared: false,
        },
    };
    r.c().feed(e.clone(), None);
    assert_eq!(
        a.until(|m| matches!(m, ServerMsg::Feed(_))),
        ServerMsg::Feed(e)
    );
}

#[test]
fn proto_005_status_is_sent_on_change_only() {
    let r = rig();
    let (mut a, _) = r.client();
    r.c().request(1, false);
    r.c().request_end(1);
    r.c().request(2, false);
    r.c().request_end(2);
    assert_eq!(
        a.until(|m| matches!(m, ServerMsg::Status { .. })),
        ServerMsg::Status {
            section: Section::Working,
            detail: String::new(),
            attention: vec![]
        }
    );
    // No second identical status for the second request.
    a.r.get_ref()
        .set_read_timeout(Some(Duration::from_millis(500)))
        .unwrap();
    let mut l = String::new();
    let more = a.r.read_line(&mut l);
    assert!(more.is_err() || l.is_empty(), "unexpected: {l}");
}

#[test]
fn proto_005_status_returns_to_idle_after_the_working_window() {
    // Window is 10 s: this checks the transition message, not the timing (DASH-STAT-001).
    let r = rig();
    let (mut a, _) = r.client();
    r.c().request(1, false);
    r.c().request_end(1);
    a.until(|m| {
        matches!(
            m,
            ServerMsg::Status {
                section: Section::Working,
                ..
            }
        )
    });
    let t0 = Instant::now();
    a.r.get_ref()
        .set_read_timeout(Some(Duration::from_secs(15)))
        .unwrap();
    let m = a.until(|m| matches!(m, ServerMsg::Status { .. }));
    assert_eq!(
        m,
        ServerMsg::Status {
            section: Section::Idle,
            detail: String::new(),
            attention: vec![]
        }
    );
    let e = t0.elapsed();
    assert!(
        e >= Duration::from_secs(9) && e <= Duration::from_secs(12),
        "{e:?}"
    );
}

#[test]
fn proto_005_model_requests_show_thinking() {
    let r = rig();
    let (mut a, _) = r.client();
    r.c().request(7, true);
    assert_eq!(
        a.until(|m| matches!(m, ServerMsg::Status { .. })),
        ServerMsg::Status {
            section: Section::Working,
            detail: "thinking".into(),
            attention: vec![]
        }
    );
    r.c().request_end(7);
    assert_eq!(
        a.until(|m| matches!(m, ServerMsg::Status { .. })),
        ServerMsg::Status {
            section: Section::Working,
            detail: String::new(),
            attention: vec![]
        }
    );
}

#[test]
fn proto_005_running_commands_show_in_the_detail() {
    let r = rig();
    let (mut a, _) = r.client();
    r.c().process_started(55, "cargo");
    let ServerMsg::Status { detail, .. } = a.until(|m| matches!(m, ServerMsg::Status { .. }))
    else {
        unreachable!()
    };
    assert_eq!(detail, "running: cargo (0s)");
    r.c().process_exited(55);
    let ServerMsg::Status { detail, .. } = a.until(|m| matches!(m, ServerMsg::Status { .. }))
    else {
        unreachable!()
    };
    assert_eq!(detail, "");
}

#[test]
fn proto_005_guard_items_and_flood_put_the_session_in_attention() {
    let r = rig();
    let (mut a, _) = r.client();
    r.c().guard_items(&[4]);
    let ServerMsg::Status {
        section, attention, ..
    } = a.until(|m| matches!(m, ServerMsg::Status { .. }))
    else {
        unreachable!()
    };
    assert_eq!(section, Section::Attention);
    assert_eq!(
        attention.iter().map(|a| a.id.as_str()).collect::<Vec<_>>(),
        vec!["guard:4"]
    );
    r.c().guard_items(&[]);
    a.until(|m| {
        matches!(
            m,
            ServerMsg::Status {
                section: Section::Idle,
                ..
            }
        )
    });
}

#[test]
fn proto_005_ended_is_sent_last_and_closes() {
    let mut r = rig();
    let (mut a, _) = r.client();
    let (mut b, _) = r.client();
    r.control.take().unwrap().end(
        3,
        Summary {
            allowed: 10,
            denied: 2,
            prompts: 1,
        },
    );
    for c in [&mut a, &mut b] {
        assert_eq!(
            c.until(|m| matches!(m, ServerMsg::Ended { .. })),
            ServerMsg::Ended {
                exit: 3,
                summary: Summary {
                    allowed: 10,
                    denied: 2,
                    prompts: 1
                }
            }
        );
        assert!(c.recv().is_none(), "nothing after ended");
    }
    assert_eq!(
        r.hooks.reasons(EventType::DashDisconnected),
        vec!["shutdown", "shutdown"]
    );
    // No longer accepting.
    let s = UnixStream::connect(&r.sock);
    if let Ok(s) = s {
        let mut s = s;
        s.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
        let mut buf = [0u8; 1];
        assert!(matches!(s.read(&mut buf), Ok(0) | Err(_)));
    }
}

// ---------------------------------------------------------------------------------------------
// DASH-SEC-002 / -003 / -004 / -007

// @spec DASH-SEC-002
#[test]
fn sec_002_another_uid_is_refused_before_anything_is_read() {
    let r = rig();
    *r.peers.0.lock().unwrap() = Peer {
        uid: uid() + 1,
        pid: 1,
        sandboxed: Some(false),
    };
    let mut c = r.raw();
    c.send(&hello(&r.tok));
    let mut got = vec![];
    while let Some(m) = c.recv() {
        got.push(m);
    }
    assert!(
        got.iter().all(|m| !matches!(m, ServerMsg::Welcome { .. })),
        "{got:?}"
    );
    r.until("refused", |r| {
        !r.hooks.of(EventType::DashRefused).is_empty()
    });
    assert_eq!(r.hooks.reasons(EventType::DashRefused), vec!["uid"]);
    assert_eq!(r.hooks.of(EventType::DashConnected).len(), 0);
    assert_eq!(r.c().clients(), 0);
}

#[test]
fn sec_002_the_real_peer_check_accepts_this_unsandboxed_process() {
    let d = tempfile::tempdir_in("/tmp").unwrap();
    let state = std::fs::canonicalize(d.path()).unwrap();
    std::fs::create_dir_all(state.join("run")).unwrap();
    let sock = state.join("run/s.sock");
    let l = UnixListener::bind(&sock).unwrap();
    let hooks = Arc::new(H::default());
    let gate = Arc::new(Gate::new(
        vec![],
        gate_cfg(false),
        Arc::new(Silent),
        hooks.clone(),
    ));
    let tok = token::create_or_read(&state).unwrap();
    let ctl = Control::start(
        l,
        ControlConfig::new(uid(), state.clone()),
        gate,
        facts(),
        Arc::new(OsPeers),
        hooks.clone(),
    );
    let mut c = Client::connect(&sock);
    c.send(&hello(&tok));
    assert!(matches!(c.recv(), Some(ServerMsg::Welcome { .. })));
    assert_eq!(hooks.of(EventType::DashConnected).len(), 1);
    let pid = hooks.of(EventType::DashConnected)[0]["pid"].as_u64();
    assert_eq!(pid, Some(std::process::id() as u64), "records the peer pid");
    ctl.end(
        0,
        Summary {
            allowed: 0,
            denied: 0,
            prompts: 0,
        },
    );
}

#[test]
fn sec_002_the_real_peer_check_refuses_another_uid() {
    // The session's uid is set to one this process doesn't have.
    let d = tempfile::tempdir_in("/tmp").unwrap();
    let state = std::fs::canonicalize(d.path()).unwrap();
    std::fs::create_dir_all(state.join("run")).unwrap();
    let sock = state.join("run/s.sock");
    let l = UnixListener::bind(&sock).unwrap();
    let hooks = Arc::new(H::default());
    let gate = Arc::new(Gate::new(
        vec![],
        gate_cfg(false),
        Arc::new(Silent),
        hooks.clone(),
    ));
    let tok = token::create_or_read(&state).unwrap();
    let ctl = Control::start(
        l,
        ControlConfig::new(uid() + 1, state.clone()),
        gate,
        facts(),
        Arc::new(OsPeers),
        hooks.clone(),
    );
    let mut c = Client::connect(&sock);
    c.send(&hello(&tok));
    while let Some(m) = c.recv() {
        assert!(!matches!(m, ServerMsg::Welcome { .. }));
    }
    let t0 = Instant::now();
    while hooks.of(EventType::DashRefused).is_empty() {
        assert!(t0.elapsed() < wait());
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(hooks.reasons(EventType::DashRefused), vec!["uid"]);
    ctl.end(
        0,
        Summary {
            allowed: 0,
            denied: 0,
            prompts: 0,
        },
    );
}

// @spec DASH-SEC-003
#[test]
fn sec_003_a_sandboxed_peer_gets_an_error_and_is_closed() {
    for state in [Some(true), None] {
        let r = rig();
        *r.peers.0.lock().unwrap() = Peer {
            uid: uid(),
            pid: 1,
            sandboxed: state,
        };
        let mut c = r.raw();
        c.send(&hello(&r.tok));
        let (code, _) = c.error();
        assert_eq!(code, "sandboxed", "{state:?}");
        assert!(c.ends_within(wait()));
        r.until("refused", |r| {
            !r.hooks.of(EventType::DashRefused).is_empty()
        });
        assert_eq!(r.hooks.reasons(EventType::DashRefused), vec!["sandboxed"]);
        assert_eq!(r.hooks.of(EventType::DashConnected).len(), 0);
    }
}

#[test]
fn sec_003_a_sandboxed_peer_never_sees_session_facts() {
    let r = rig_with(true, |_| {});
    let _p = r.net("secret-host.example.com");
    r.until("queued", |r| r.gate.open_prompts().len() == 1);
    *r.peers.0.lock().unwrap() = Peer {
        uid: uid(),
        pid: 1,
        sandboxed: Some(true),
    };
    let mut c = r.raw();
    c.send(&hello(&r.tok));
    let mut all = Vec::new();
    c.r.read_to_end(&mut all).unwrap();
    let text = String::from_utf8_lossy(&all);
    assert!(
        !text.contains("secret-host") && !text.contains("rustcli") && !text.contains("/r/"),
        "{text}"
    );
    r.gate.shutdown();
}

// @spec DASH-SEC-004
#[test]
fn sec_004_a_wrong_token_closes_and_records_token() {
    let r = rig();
    let mut bad = r.tok;
    bad[31] ^= 1;
    for t in [
        bad.to_vec(),
        vec![],
        r.tok[..31].to_vec(),
        [r.tok.to_vec(), vec![0]].concat(),
    ] {
        let mut c = r.raw();
        c.send(&hello(&t));
        while let Some(m) = c.recv() {
            assert!(!matches!(m, ServerMsg::Welcome { .. }), "{t:?}");
        }
    }
    r.until("refused", |r| r.hooks.of(EventType::DashRefused).len() == 4);
    assert_eq!(r.hooks.reasons(EventType::DashRefused), vec!["token"; 4]);
    assert_eq!(r.hooks.of(EventType::DashConnected).len(), 0);
}

#[test]
fn sec_004_a_missing_or_short_token_file_refuses_everyone() {
    let r = rig();
    std::fs::remove_file(token::path(&r.state)).unwrap();
    let mut c = r.raw();
    c.send(&hello(&r.tok));
    while let Some(m) = c.recv() {
        assert!(!matches!(m, ServerMsg::Welcome { .. }));
    }
    std::fs::write(token::path(&r.state), &r.tok[..31]).unwrap();
    let mut c = r.raw();
    c.send(&hello(&r.tok[..31]));
    while let Some(m) = c.recv() {
        assert!(!matches!(m, ServerMsg::Welcome { .. }));
    }
    r.until("refused", |r| r.hooks.of(EventType::DashRefused).len() == 2);
    assert_eq!(
        r.hooks.reasons(EventType::DashRefused),
        vec!["token", "token"]
    );
}

#[test]
fn sec_004_the_token_is_read_at_each_hello_so_deleting_it_revokes() {
    let r = rig();
    let (_a, _) = r.client();
    std::fs::remove_file(token::path(&r.state)).unwrap();
    let fresh = token::create_or_read(&r.state).unwrap();
    assert_ne!(fresh, r.tok);
    let mut c = r.raw();
    c.send(&hello(&r.tok));
    while let Some(m) = c.recv() {
        assert!(!matches!(m, ServerMsg::Welcome { .. }), "old token refused");
    }
    let mut c = r.raw();
    c.send(&hello(&fresh));
    assert!(
        matches!(c.recv(), Some(ServerMsg::Welcome { .. })),
        "new token accepted"
    );
}

#[test]
fn sec_004_nothing_is_read_or_answered_after_a_refusal() {
    let r = rig_with(true, |_| {});
    let h = r.net("x.example.com");
    r.until("queued", |r| r.gate.open_prompts().len() == 1);
    let id = r.gate.open_prompts()[0].id;
    let mut c = r.raw();
    let mut bytes = encode_client(&hello(&[0; 32]));
    bytes.extend(encode_client(&ClientMsg::Answer {
        prompt: id,
        choice: Choice::ApproveOnce,
    }));
    c.w.write_all(&bytes).unwrap();
    while c.recv().is_some() {}
    std::thread::sleep(Duration::from_millis(200));
    assert!(
        !h.is_finished(),
        "the answer after a refused hello was not applied"
    );
    r.gate.shutdown();
    assert!(matches!(h.join().unwrap(), Verdict::Deny { ref reason, .. } if reason == "shutdown"));
}

// @spec DASH-SEC-007
#[test]
fn sec_007_connected_and_disconnected_closed() {
    let r = rig();
    let (c, _) = r.client();
    r.until("connected", |r| {
        r.hooks.of(EventType::DashConnected).len() == 1
    });
    drop(c);
    r.until("disconnected", |r| {
        r.hooks.of(EventType::DashDisconnected).len() == 1
    });
    assert_eq!(r.hooks.reasons(EventType::DashDisconnected), vec!["closed"]);
    assert_eq!(r.c().clients(), 0);
}

#[test]
fn sec_007_refused_clients_are_never_connected_or_disconnected() {
    let r = rig();
    let mut c = r.raw();
    c.send(&hello(&[1; 32]));
    while c.recv().is_some() {}
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(r.hooks.of(EventType::DashConnected).len(), 0);
    assert_eq!(r.hooks.of(EventType::DashDisconnected).len(), 0);
}

// ---------------------------------------------------------------------------------------------
// DASH-EVT

// @spec DASH-EVT-001
#[test]
fn evt_001_a_slow_client_is_dropped_and_publishing_never_blocks() {
    // 64 queued messages: margin for a reader starved by a loaded machine; the client that
    // never reads still falls 5 000 behind.
    let r = rig_with(false, |c| c.queue = 64);
    let (slow, _) = r.client();
    let (mut fast, _) = r.client();
    let reader = std::thread::spawn(move || {
        let mut n = 0;
        while let Some(m) = fast.recv() {
            if matches!(m, ServerMsg::Feed(_)) {
                n += 1;
                if n == 5_000 {
                    break;
                }
            }
        }
        n
    });
    let t0 = Instant::now();
    let mut each = Vec::with_capacity(5_000);
    for n in 0..5_000 {
        let s = Instant::now();
        r.c().feed(
            FeedEntry {
                time_ns: n,
                kind: FeedKind::Guard {
                    kind: "revert".into(),
                    path: "x".repeat(200),
                    shared: false,
                },
            },
            None,
        );
        each.push(s.elapsed());
        // Paced, so a client that reads keeps up while one that never reads falls behind.
        if n % 4 == 3 {
            std::thread::sleep(Duration::from_millis(1));
        }
    }
    let relax = relax();
    // A publish that blocked on the stuck client would never return; a shared runner can still
    // stall a thread now and then, so the bar is on the 99th percentile.
    each.sort();
    let p99 = each[each.len() * 99 / 100];
    assert!(
        p99 < Duration::from_millis(5) * relax,
        "publishes took {p99:?} at the 99th percentile (worst {:?})",
        each[each.len() - 1]
    );
    assert!(
        t0.elapsed() < Duration::from_secs(5) * relax,
        "publishing took {:?}",
        t0.elapsed()
    );
    r.until("slow dropped", |r| {
        r.hooks
            .reasons(EventType::DashDisconnected)
            .contains(&"slow".to_string())
    });
    assert_eq!(
        reader.join().unwrap(),
        5_000,
        "the fast client got everything"
    );
    drop(slow);
    // The fast client leaves when its reader ends: `closed`. The slow one only once: `slow`.
    let rs = r.hooks.reasons(EventType::DashDisconnected);
    assert_eq!(rs.iter().filter(|r| *r == "slow").count(), 1, "{rs:?}");
    assert!(rs.iter().all(|r| r == "slow" || r == "closed"), "{rs:?}");
}

#[test]
fn evt_001_a_dropped_client_resyncs_from_welcome() {
    let r = rig_with(false, |c| c.queue = 4);
    let (_slow, _) = r.client();
    for n in 0..2_000 {
        r.feed_denial("s.example", n);
    }
    r.until("dropped", |r| {
        r.hooks.reasons(EventType::DashDisconnected) == vec!["slow"]
    });
    let (_again, w) = r.client();
    let ServerMsg::Welcome { feed, .. } = w else {
        unreachable!()
    };
    assert_eq!(feed.len(), 50);
    assert_eq!(feed.last().unwrap().time_ns, 1_999);
}

#[test]
fn evt_001_queue_is_1024() {
    assert_eq!(CLIENT_QUEUE, 1_024);
    assert_eq!(ControlConfig::new(1, "/x".into()).queue, 1_024);
}

#[test]
fn evt_001_a_stuck_client_does_not_hold_up_the_gate() {
    // Interactive, so the prompts stay queued even once the stuck client is dropped as slow.
    let r = rig_with(true, |c| c.queue = 4);
    let (_stuck, _) = r.client();
    // The gate's prompt traffic goes through the fan-out too: it must not wait on the client.
    let t0 = Instant::now();
    // Ten: more than 10 within a minute would start the flood guard.
    let hs: Vec<_> = (0..10)
        .map(|i| r.net(&format!("g{i}.example.com")))
        .collect();
    r.until("all queued", |r| r.gate.open_prompts().len() == 10);
    assert!(t0.elapsed() < Duration::from_secs(2) * relax());
    r.gate.shutdown();
    for h in hs {
        h.join().unwrap();
    }
}

// @spec DASH-EVT-002
#[test]
fn evt_002_a_ninth_client_is_busy() {
    let r = rig();
    let eight: Vec<_> = (0..8).map(|_| r.client()).collect();
    assert_eq!(r.c().clients(), 8);
    let mut ninth = r.raw();
    ninth.send(&hello(&r.tok));
    assert_eq!(ninth.error().0, "busy");
    assert!(ninth.ends_within(wait()));
    assert_eq!(r.c().clients(), 8);
    assert_eq!(r.hooks.of(EventType::DashConnected).len(), 8);
    drop(eight);
    r.until("all left", |r| r.c().clients() == 0);
    let (_c, _) = r.client();
    assert_eq!(r.c().clients(), 1);
}

#[test]
fn evt_002_a_slot_frees_when_a_client_leaves() {
    let r = rig();
    let mut eight: Vec<_> = (0..8).map(|_| r.client()).collect();
    eight.pop();
    r.until("seven", |r| r.c().clients() == 7);
    let (_c, _) = r.client();
    assert_eq!(r.c().clients(), 8);
}

#[test]
fn evt_002_max_clients_is_8() {
    assert_eq!(MAX_CLIENTS, 8);
    assert_eq!(ControlConfig::new(1, "/x".into()).max_clients, 8);
}

// @spec DASH-EVT-003
#[test]
fn evt_003_nothing_is_buffered_without_clients() {
    let r = rig();
    for n in 0..5_000 {
        r.feed_denial("n.example", n);
    }
    assert_eq!(r.c().buffered(), 0);
    let (c, _) = r.client();
    drop(c);
    r.until("gone", |r| r.c().clients() == 0);
    for n in 0..100 {
        r.feed_denial("n.example", n);
    }
    assert_eq!(r.c().buffered(), 0);
}

// ---------------------------------------------------------------------------------------------
// DASH-NAME-004: rename

// @spec DASH-NAME-004
#[test]
fn name_004_rename_applies_records_and_broadcasts() {
    let r = rig();
    let (mut a, _) = r.client();
    let (mut b, _) = r.client();
    a.send(&ClientMsg::Rename {
        name: Some("api".into()),
        desc: Some("fixes the api".into()),
    });
    for c in [&mut a, &mut b] {
        assert_eq!(
            c.until(|m| matches!(m, ServerMsg::Renamed { .. })),
            ServerMsg::Renamed {
                name: "api".into(),
                desc: "fixes the api".into()
            }
        );
    }
    assert_eq!(
        *r.hooks.renamed.lock().unwrap(),
        vec![("api".into(), "fixes the api".into())]
    );
    let ev = r.hooks.of(EventType::SessionRenamed);
    assert_eq!(ev.len(), 1);
    assert_eq!(ev[0]["old_name"], "rustcli");
    assert_eq!(ev[0]["old_desc"], "");
    assert_eq!(ev[0]["name"], "api");
    assert_eq!(ev[0]["desc"], "fixes the api");
}

#[test]
fn name_004_a_rename_with_one_field_keeps_the_other() {
    let r = rig();
    let (mut a, _) = r.client();
    a.send(&ClientMsg::Rename {
        name: None,
        desc: Some("only desc".into()),
    });
    assert_eq!(
        a.until(|m| matches!(m, ServerMsg::Renamed { .. })),
        ServerMsg::Renamed {
            name: "rustcli".into(),
            desc: "only desc".into()
        }
    );
    a.send(&ClientMsg::Rename {
        name: Some("n2".into()),
        desc: None,
    });
    assert_eq!(
        a.until(|m| matches!(m, ServerMsg::Renamed { .. })),
        ServerMsg::Renamed {
            name: "n2".into(),
            desc: "only desc".into()
        }
    );
}

#[test]
fn name_004_invalid_renames_change_nothing() {
    let r = rig();
    let (mut a, _) = r.client();
    for m in [
        ClientMsg::Rename {
            name: Some(String::new()),
            desc: None,
        },
        ClientMsg::Rename {
            name: Some("n".repeat(41)),
            desc: None,
        },
        ClientMsg::Rename {
            name: None,
            desc: Some("d".repeat(121)),
        },
        ClientMsg::Rename {
            name: Some(format!("{}\u{7}", "a".repeat(36))),
            desc: None,
        },
        // A valid name with an invalid description: all or nothing.
        ClientMsg::Rename {
            name: Some("fine".into()),
            desc: Some("d".repeat(121)),
        },
    ] {
        a.send(&m);
        assert_eq!(a.error().0, "invalid", "{m:?}");
    }
    assert!(r.hooks.renamed.lock().unwrap().is_empty());
    assert!(r.hooks.of(EventType::SessionRenamed).is_empty());
    let (_b, w) = r.client();
    let ServerMsg::Welcome { facts: f, .. } = w else {
        unreachable!()
    };
    assert_eq!(f.name, "rustcli");
}

#[test]
fn name_004_rename_is_sanitized_before_it_is_applied_or_sent() {
    let r = rig();
    let (mut a, _) = r.client();
    a.send(&ClientMsg::Rename {
        name: Some("x\u{202e}y".into()),
        desc: Some("\u{1b}[31mred".into()),
    });
    assert_eq!(
        a.until(|m| matches!(m, ServerMsg::Renamed { .. })),
        ServerMsg::Renamed {
            name: "x\\u{202e}y".into(),
            desc: "\\u{1b}[31mred".into()
        }
    );
    assert_eq!(
        *r.hooks.renamed.lock().unwrap(),
        vec![("x\\u{202e}y".into(), "\\u{1b}[31mred".into())]
    );
}

#[test]
fn name_004_renaming_to_the_same_name_still_records() {
    let r = rig();
    let (mut a, _) = r.client();
    a.send(&ClientMsg::Rename {
        name: Some("rustcli".into()),
        desc: None,
    });
    a.until(|m| matches!(m, ServerMsg::Renamed { .. }));
    assert_eq!(r.hooks.of(EventType::SessionRenamed).len(), 1);
}

// ---------------------------------------------------------------------------------------------
// Answers over the socket (DASH-PR-001/-002/-004/-005/-007/-011/-013)

// @spec DASH-PR-001, DASH-PR-005
#[test]
fn pr_001_005_a_non_interactive_session_waits_for_and_takes_a_socket_answer() {
    let r = rig();
    let (mut a, _) = r.client();
    let h = r.net("n.example.com");
    let ServerMsg::PromptOpen(p) = a.until(|m| matches!(m, ServerMsg::PromptOpen(_))) else {
        unreachable!()
    };
    std::thread::sleep(Duration::from_millis(200));
    assert!(!h.is_finished());
    a.send(&ClientMsg::Answer {
        prompt: p.id,
        choice: Choice::AllowSession,
    });
    assert_eq!(h.join().unwrap(), Verdict::Allow(Some(Grant::Session)));
    let d = r.hooks.of(EventType::GateDecision);
    assert_eq!(d.last().unwrap()["via"], "dash");
}

#[test]
fn pr_005_without_a_client_the_session_denies_at_once() {
    let r = rig();
    let v = r.net("n.example.com").join().unwrap();
    assert!(
        matches!(v, Verdict::Deny { ref reason, .. } if reason == "denied_noninteractive"),
        "{v:?}"
    );
}

#[test]
fn pr_005_a_refused_client_does_not_count_as_connected() {
    let r = rig();
    let mut c = r.raw();
    c.send(&hello(&[0; 32]));
    while c.recv().is_some() {}
    let v = r.net("n.example.com").join().unwrap();
    assert!(matches!(v, Verdict::Deny { ref reason, .. } if reason == "denied_noninteractive"));
}

#[test]
fn pr_005_a_client_before_hello_does_not_count_as_connected() {
    let r = rig();
    let _c = r.raw();
    std::thread::sleep(Duration::from_millis(100));
    let v = r.net("n.example.com").join().unwrap();
    assert!(matches!(v, Verdict::Deny { ref reason, .. } if reason == "denied_noninteractive"));
}

// @spec DASH-PR-002
#[test]
fn pr_002_a_late_answer_over_the_socket_is_closed() {
    let r = rig();
    let (mut a, _) = r.client();
    let (mut b, _) = r.client();
    let h = r.net("n.example.com");
    let ServerMsg::PromptOpen(p) = a.until(|m| matches!(m, ServerMsg::PromptOpen(_))) else {
        unreachable!()
    };
    a.send(&ClientMsg::Answer {
        prompt: p.id,
        choice: Choice::Deny,
    });
    h.join().unwrap();
    b.until(|m| matches!(m, ServerMsg::PromptClose { .. }));
    b.send(&ClientMsg::Answer {
        prompt: p.id,
        choice: Choice::ApproveOnce,
    });
    assert_eq!(b.error().0, "closed");
    a.send(&ClientMsg::Answer {
        prompt: 424242,
        choice: Choice::ApproveOnce,
    });
    assert_eq!(a.error().0, "closed");
}

// @spec DASH-PR-004
#[test]
fn pr_004_allowlisting_an_action_over_the_socket_is_invalid() {
    let r = rig();
    let (mut a, _) = r.client();
    let h = r.del();
    let ServerMsg::PromptOpen(p) = a.until(|m| matches!(m, ServerMsg::PromptOpen(_))) else {
        unreachable!()
    };
    a.send(&ClientMsg::Answer {
        prompt: p.id,
        choice: Choice::Allowlist,
    });
    assert_eq!(a.error().0, "invalid");
    assert!(!h.is_finished());
    a.send(&ClientMsg::Answer {
        prompt: p.id,
        choice: Choice::ApproveOnce,
    });
    assert_eq!(h.join().unwrap(), Verdict::Allow(Some(Grant::Once)));
}

// @spec DASH-PR-007
#[test]
fn pr_007_the_last_client_leaving_denies_non_interactive_prompts() {
    let r = rig();
    let (a, _) = r.client();
    let (mut b, _) = r.client();
    let h = r.net("n.example.com");
    b.until(|m| matches!(m, ServerMsg::PromptOpen(_)));
    drop(a);
    std::thread::sleep(Duration::from_millis(200));
    assert!(!h.is_finished(), "one client still connected");
    drop(b);
    let v = h.join().unwrap();
    assert!(
        matches!(v, Verdict::Deny { ref reason, .. } if reason == "dash_disconnected"),
        "{v:?}"
    );
}

#[test]
fn pr_007_a_slow_drop_counts_as_leaving() {
    let r = rig_with(false, |c| c.queue = 4);
    let (_slow, _) = r.client();
    let h = r.net("n.example.com");
    r.until("queued", |r| r.gate.open_prompts().len() == 1);
    for n in 0..1_000 {
        r.feed_denial("x.example", n);
    }
    let v = h.join().unwrap();
    assert!(
        matches!(v, Verdict::Deny { ref reason, .. } if reason == "dash_disconnected"),
        "{v:?}"
    );
}

// @spec DASH-PR-011
#[test]
fn pr_011_flood_override_over_the_socket() {
    let r = rig();
    let (mut a, _) = r.client();
    a.send(&ClientMsg::FloodOverride);
    assert_eq!(a.error().0, "invalid", "no flood guard active");
    for i in 1..=11 {
        let h = r.net(&format!("f{i}.example.com"));
        let ServerMsg::PromptOpen(p) = a.until(|m| matches!(m, ServerMsg::PromptOpen(_))) else {
            unreachable!()
        };
        a.send(&ClientMsg::Answer {
            prompt: p.id,
            choice: Choice::ApproveOnce,
        });
        h.join().unwrap();
    }
    let v = r.net("f12.example.com").join().unwrap();
    assert!(matches!(v, Verdict::Deny { ref reason, .. } if reason == "auto_denied_flood"));
    let ServerMsg::Status { attention, .. } =
        a.until(|m| matches!(m, ServerMsg::Status { attention, .. } if attention.iter().any(|i| i.id == "flood")))
    else {
        unreachable!()
    };
    assert!(attention.iter().any(|i| i.id == "flood"));
    a.send(&ClientMsg::FloodOverride);
    a.until(|m| matches!(m, ServerMsg::Status { attention, .. } if !attention.iter().any(|i| i.id == "flood")));
    let d = r.hooks.of(EventType::GateDecision);
    assert!(
        d.iter()
            .any(|d| d["outcome"] == "flood_override" && d["via"] == "dash")
    );
}

// @spec DASH-PR-013
#[test]
fn pr_013_a_degraded_session_accepts_clients_but_refuses_answers() {
    let r = rig();
    r.hooks.degraded.store(true, Ordering::SeqCst);
    r.gate.set_degraded();
    let (mut a, w) = r.client();
    let ServerMsg::Welcome {
        section, detail, ..
    } = w
    else {
        unreachable!()
    };
    assert_eq!(section, Section::Attention);
    assert_eq!(detail, "audit log failing");
    a.send(&ClientMsg::Answer {
        prompt: 1,
        choice: Choice::ApproveOnce,
    });
    assert_eq!(a.error().0, "degraded");
    a.send(&ClientMsg::FloodOverride);
    assert_eq!(a.error().0, "degraded");
    // Renames are still applied to the live view (they don't need the log to show).
    drop(a);
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(r.hooks.of(EventType::DashConnected).len(), 0);
    assert_eq!(r.hooks.of(EventType::DashDisconnected).len(), 0);
}

// ---------------------------------------------------------------------------------------------
// DASH-STAT over the socket

// @spec DASH-STAT-004
#[test]
fn stat_004_cpu_is_sampled_once_a_second_only_while_a_client_is_connected() {
    let r = rig();
    std::thread::sleep(Duration::from_millis(2_500));
    assert_eq!(
        r.hooks.cpu_calls.load(Ordering::SeqCst),
        0,
        "no client: no sampling"
    );
    let (c, _) = r.client();
    std::thread::sleep(Duration::from_millis(3_200));
    let n = r.hooks.cpu_calls.load(Ordering::SeqCst);
    assert!((3..=5).contains(&n), "about once a second: {n}");
    drop(c);
    r.until("gone", |r| r.c().clients() == 0);
    let at = r.hooks.cpu_calls.load(Ordering::SeqCst);
    std::thread::sleep(Duration::from_millis(2_500));
    assert!(
        r.hooks.cpu_calls.load(Ordering::SeqCst) <= at + 1,
        "stops after the last client"
    );
}

// @spec DASH-STAT-001
#[test]
fn stat_001_cpu_use_makes_the_session_working() {
    let r = rig();
    let (mut a, _) = r.client();
    // 3 % of one CPU: 30 ms of CPU per second, reported as a growing total.
    let hooks = r.hooks.clone();
    let stop = Arc::new(AtomicBool::new(false));
    let s2 = stop.clone();
    let bump = std::thread::spawn(move || cpu_at_rate(&hooks.cpu, 0.03, &s2));
    a.r.get_ref()
        .set_read_timeout(Some(Duration::from_secs(15)))
        .unwrap();
    a.until(|m| {
        matches!(
            m,
            ServerMsg::Status {
                section: Section::Working,
                ..
            }
        )
    });
    stop.store(true, Ordering::SeqCst);
    bump.join().unwrap();
}

/// Grow `cpu` at `rate` of one CPU against the wall time that actually passed, so a runner
/// whose sleeps run long still reports the intended rate.
fn cpu_at_rate(cpu: &Mutex<Duration>, rate: f64, stop: &AtomicBool) {
    let t0 = Instant::now();
    let base = *cpu.lock().unwrap();
    while !stop.load(Ordering::SeqCst) {
        *cpu.lock().unwrap() = base + t0.elapsed().mul_f64(rate);
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[test]
fn stat_001_a_little_cpu_keeps_it_idle() {
    let r = rig();
    let (mut a, _) = r.client();
    let hooks = r.hooks.clone();
    let stop = Arc::new(AtomicBool::new(false));
    let s2 = stop.clone();
    let bump = std::thread::spawn(move || cpu_at_rate(&hooks.cpu, 0.01, &s2));
    a.r.get_ref()
        .set_read_timeout(Some(Duration::from_secs(4)))
        .unwrap();
    let mut l = String::new();
    let got = a.r.read_line(&mut l);
    stop.store(true, Ordering::SeqCst);
    bump.join().unwrap();
    assert!(got.is_err() || l.is_empty(), "no status change: {l}");
}

// @spec DASH-STAT-005
#[test]
fn stat_005_bursts_and_acks_over_the_socket() {
    let r = rig();
    let (mut a, _) = r.client();
    for n in 0..3 {
        r.feed_denial("burst.example", n);
    }
    let ServerMsg::Status {
        section, attention, ..
    } = a.until(|m| matches!(m, ServerMsg::Status { .. }))
    else {
        unreachable!()
    };
    assert_eq!(section, Section::Attention);
    assert_eq!(attention.len(), 1);
    assert_eq!(attention[0].id, "burst:host:burst.example");
    assert!(
        attention[0].text.contains("burst.example"),
        "{:?}",
        attention[0]
    );
    a.send(&ClientMsg::Ack {
        item: "burst:host:burst.example".into(),
    });
    assert_eq!(
        a.until(|m| matches!(m, ServerMsg::Status { .. })),
        ServerMsg::Status {
            section: Section::Idle,
            detail: String::new(),
            attention: vec![]
        }
    );
}

#[test]
fn stat_005_acking_a_prompt_or_guard_item_does_not_clear_it() {
    let r = rig_with(true, |_| {});
    let (mut a, _) = r.client();
    r.c().guard_items(&[3]);
    a.until(|m| matches!(m, ServerMsg::Status { .. }));
    a.send(&ClientMsg::Ack {
        item: "guard:3".into(),
    });
    a.r.get_ref()
        .set_read_timeout(Some(Duration::from_millis(500)))
        .unwrap();
    let mut l = String::new();
    let got = a.r.read_line(&mut l);
    assert!(
        got.is_err() || l.is_empty() || !l.contains("\"idle\""),
        "{l}"
    );
    let (_b, w) = r.client();
    let ServerMsg::Welcome { attention, .. } = w else {
        unreachable!()
    };
    assert_eq!(
        attention.iter().map(|a| a.id.as_str()).collect::<Vec<_>>(),
        vec!["guard:3"]
    );
}

// ---------------------------------------------------------------------------------------------
// DASH-PERF-001 (in process): prompt to dash

// @spec DASH-PERF-001
#[test]
#[ignore = "timing: run with --release --ignored on the reference hardware (make bench)"]
fn perf_001_prompt_reaches_a_dash_within_100ms_median() {
    let mut lat = vec![];
    // Five sessions of ten prompts each: clear of the flood guard (more than 10 a minute).
    for _ in 0..5 {
        let r = rig();
        let (mut a, _) = r.client();
        for i in 0..10 {
            let t0 = Instant::now();
            let h = r.net(&format!("p{i}.example.com"));
            let ServerMsg::PromptOpen(p) = a.until(|m| matches!(m, ServerMsg::PromptOpen(_)))
            else {
                unreachable!()
            };
            lat.push(t0.elapsed());
            a.send(&ClientMsg::Answer {
                prompt: p.id,
                choice: Choice::ApproveOnce,
            });
            h.join().unwrap();
        }
    }
    assert_eq!(lat.len(), 50);
    lat.sort();
    let relax: u32 = std::env::var("MUZZLE_PERF_RELAX")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(1);
    println!("prompt→dash p50 {:?}", lat[25]);
    assert!(
        lat[25] <= Duration::from_millis(100) * relax,
        "{:?}",
        lat[25]
    );
}

// ---------------------------------------------------------------------------------------------
// DASH-STAT-002: model hosts and tunnels

// @spec DASH-STAT-002
#[test]
fn stat_002_model_hosts_come_from_the_preset() {
    assert_eq!(model_hosts(Some("claude-code")), vec!["api.anthropic.com"]);
    assert_eq!(
        model_hosts(Some("codex")),
        vec!["api.openai.com", "chatgpt.com"]
    );
    assert_eq!(model_hosts(Some("python")), Vec::<&str>::new());
    assert_eq!(model_hosts(None), Vec::<&str>::new());
}

#[test]
fn stat_002_only_intercepted_requests_to_model_hosts_are_model_requests() {
    let hosts = ["api.anthropic.com"];
    assert!(is_model_request(&hosts, "api.anthropic.com", true));
    assert!(
        !is_model_request(&hosts, "api.anthropic.com", false),
        "tunneled: only a request"
    );
    assert!(!is_model_request(&hosts, "statsig.anthropic.com", true));
    assert!(!is_model_request(
        &hosts,
        "api.anthropic.com.evil.example",
        true
    ));
    assert!(!is_model_request(&hosts, "xapi.anthropic.com", true));
    assert!(!is_model_request(&[], "api.anthropic.com", true));
}

#[test]
fn stat_002_a_model_request_stays_in_flight_until_it_ends() {
    let r = rig();
    let (mut a, _) = r.client();
    r.c().request(1, true);
    a.until(|m| matches!(m, ServerMsg::Status { detail, .. } if detail == "thinking"));
    // Long past the 10 s window is not needed: nothing changes while it is in flight.
    a.r.get_ref()
        .set_read_timeout(Some(Duration::from_millis(1_500)))
        .unwrap();
    let mut l = String::new();
    let got = a.r.read_line(&mut l);
    assert!(
        got.is_err() || l.is_empty(),
        "no change while in flight: {l}"
    );
    r.c().request_end(1);
    a.r.get_ref().set_read_timeout(Some(wait())).unwrap();
    a.until(|m| matches!(m, ServerMsg::Status { detail, .. } if detail.is_empty()));
}

// ---------------------------------------------------------------------------------------------
// DASH-PERF-003: the per-request cost of a connected dash

// @spec DASH-PERF-003
#[test]
#[ignore = "timing: run with --release --ignored on the reference hardware after make bench"]
fn perf_003_a_connected_dash_adds_at_most_5_percent_per_request() {
    // The proxy's per-request work for the dash is `request` + `request_end` (+ a status when
    // the section changes). Measure that with one dash connected and reading, against none, and
    // compare the added median with the proxy's own per-request latency from the newest
    // `make bench` result (intercept mode, the cheaper denominator).
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../bench/results");
    let newest = std::fs::read_dir(&root)
        .expect("run make bench first")
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "json"))
        .max_by_key(|p| std::fs::metadata(p).unwrap().modified().unwrap())
        .expect("a bench result");
    let v: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&newest).unwrap()).unwrap();
    let base_ms = v["latency"]["intercept"]["added_p50_ms"]
        .as_f64()
        .expect("latency.intercept.added_p50_ms in the bench result");
    let measure = |connected: bool| -> Duration {
        let r = rig();
        let client = connected.then(|| {
            let (mut c, _) = r.client();
            std::thread::spawn(move || while c.recv().is_some() {})
        });
        let mut t = Vec::with_capacity(1_000);
        for i in 0..1_000 {
            let s = Instant::now();
            r.c().request(i, false);
            r.c().request_end(i);
            t.push(s.elapsed());
        }
        drop(client);
        t.sort();
        t[500]
    };
    let none = measure(false);
    let one = measure(true);
    let added = one.saturating_sub(none).as_secs_f64() * 1e3;
    println!("added per request {added:.4} ms against {base_ms:.4} ms");
    assert!(added <= 0.05 * base_ms, "{added} ms > 5 % of {base_ms} ms");
}
