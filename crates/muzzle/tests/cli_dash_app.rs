//! The dash app, without a terminal: DASH-UI-003..009 (model, keys, rendering, backoff,
//! terminal restore) and DASH-NAME-002 (`--name`/`--desc` parsing), CLI-CMD-001 (`dash`).

use std::ffi::OsString;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use muzzle_cli::args::{self, Cmd};
use muzzle_cli::dash::discover::{Backoff, RESCAN};
use muzzle_cli::dash::model::*;
use muzzle_cli::dash::render::{TerminalGuard, lines};
use sandbox_core::dash::proto::*;

fn ms(base: Instant, n: u64) -> Instant {
    base + Duration::from_millis(n)
}

fn now_ns() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos() as u64
}

fn facts(id: &str, name: &str) -> Facts {
    Facts {
        session: id.into(),
        sigil: format!("S{id}"),
        name: name.into(),
        desc: format!("{name} desc"),
        project: format!("/r/{name}"),
        agent: "claude".into(),
        argc: 1,
        pid: 100,
        start_ns: now_ns(),
        interactive: false,
    }
}

fn net_prompt(id: u64, host: &str) -> PromptInfo {
    PromptInfo {
        id,
        kind: "network".into(),
        class: None,
        rules: vec![],
        host: host.into(),
        port: 443,
        method: None,
        path: None,
        reasons: vec!["[builtin] domain not in allowlist".into()],
        details: vec![],
        remaining_ms: 300_000,
    }
}

fn action_prompt(id: u64) -> PromptInfo {
    PromptInfo {
        id,
        kind: "action".into(),
        class: Some("write".into()),
        rules: vec!["git-push-ci".into()],
        host: "github.com".into(),
        port: 443,
        method: Some("POST".into()),
        path: Some("/o/r.git/git-receive-pack".into()),
        reasons: vec!["[builtin] push changing CI definitions".into()],
        details: vec!["refs/heads/main: .github/workflows/ci.yml added".into()],
        remaining_ms: 300_000,
    }
}

fn welcome(
    f: Facts,
    section: Section,
    detail: &str,
    prompts: Vec<PromptInfo>,
    attention: Vec<AttentionItem>,
) -> ServerMsg {
    ServerMsg::Welcome {
        version: VERSION,
        facts: f,
        section,
        detail: detail.into(),
        prompts,
        attention,
        feed: vec![],
    }
}

fn item(id: &str) -> AttentionItem {
    AttentionItem {
        id: id.into(),
        text: format!("text of {id}"),
    }
}

fn sends(out: &[Out]) -> Vec<(String, ClientMsg)> {
    out.iter()
        .filter_map(|o| match o {
            Out::Send { session, msg } => Some((session.clone(), msg.clone())),
            _ => None,
        })
        .collect()
}

/// A model with one session `A` that has one network prompt, selected, opened at `b`.
fn one_prompt(b: Instant) -> Model {
    let mut m = Model::new();
    m.message(
        "A",
        welcome(
            facts("A", "alpha"),
            Section::Attention,
            "",
            vec![net_prompt(7, "x.example")],
            vec![item("prompt:7")],
        ),
        b,
    );
    m
}

fn order(m: &Model, now: Instant) -> Vec<(RowSection, String)> {
    m.rows(now).into_iter().map(|r| (r.section, r.id)).collect()
}

// ---------------------------------------------------------------------------------------------
// DASH-UI-004: sections and order

// @spec DASH-UI-004
#[test]
fn ui_004_sections_in_order_attention_working_idle_ended() {
    let b = Instant::now();
    let mut m = Model::new();
    m.message(
        "I",
        welcome(facts("I", "idle"), Section::Idle, "", vec![], vec![]),
        ms(b, 0),
    );
    m.message(
        "W",
        welcome(facts("W", "work"), Section::Working, "", vec![], vec![]),
        ms(b, 1),
    );
    m.message(
        "E",
        welcome(facts("E", "ended"), Section::Idle, "", vec![], vec![]),
        ms(b, 2),
    );
    m.message(
        "E",
        ServerMsg::Ended {
            exit: 1,
            summary: Summary {
                allowed: 3,
                denied: 2,
                prompts: 1,
            },
        },
        ms(b, 3),
    );
    m.message(
        "A",
        welcome(
            facts("A", "attn"),
            Section::Attention,
            "",
            vec![],
            vec![item("flood")],
        ),
        ms(b, 4),
    );
    assert_eq!(
        order(&m, ms(b, 10)),
        vec![
            (RowSection::Attention, "A".into()),
            (RowSection::Working, "W".into()),
            (RowSection::Idle, "I".into()),
            (RowSection::Ended, "E".into()),
        ]
    );
}

#[test]
fn ui_004_within_a_section_oldest_entry_first() {
    let b = Instant::now();
    let mut m = Model::new();
    for (i, id) in ["P", "Q", "R"].iter().enumerate() {
        m.message(
            id,
            welcome(facts(id, id), Section::Idle, "", vec![], vec![]),
            ms(b, i as u64),
        );
    }
    assert_eq!(
        order(&m, ms(b, 5))
            .iter()
            .map(|r| r.1.as_str())
            .collect::<Vec<_>>(),
        vec!["P", "Q", "R"]
    );
    // P becomes working, then back to idle: it now entered Idle last.
    m.message(
        "P",
        ServerMsg::Status {
            section: Section::Working,
            detail: "".into(),
            attention: vec![],
        },
        ms(b, 10),
    );
    m.message(
        "P",
        ServerMsg::Status {
            section: Section::Idle,
            detail: "".into(),
            attention: vec![],
        },
        ms(b, 20),
    );
    assert_eq!(
        order(&m, ms(b, 25))
            .iter()
            .map(|r| r.1.as_str())
            .collect::<Vec<_>>(),
        vec!["Q", "R", "P"]
    );
}

#[test]
fn ui_004_entry_time_is_when_it_entered_not_when_it_started() {
    let b = Instant::now();
    let mut m = Model::new();
    let mut old = facts("OLD", "old");
    old.start_ns -= 3_600_000_000_000;
    m.message(
        "NEW",
        welcome(facts("NEW", "new"), Section::Working, "", vec![], vec![]),
        ms(b, 0),
    );
    m.message(
        "OLD",
        welcome(old, Section::Idle, "", vec![], vec![]),
        ms(b, 1),
    );
    m.message(
        "OLD",
        ServerMsg::Status {
            section: Section::Working,
            detail: "".into(),
            attention: vec![],
        },
        ms(b, 5),
    );
    assert_eq!(
        order(&m, ms(b, 6))
            .iter()
            .map(|r| r.1.as_str())
            .collect::<Vec<_>>(),
        vec!["NEW", "OLD"]
    );
}

#[test]
fn ui_004_a_status_with_the_same_section_keeps_the_entry_time() {
    let b = Instant::now();
    let mut m = Model::new();
    m.message(
        "P",
        welcome(facts("P", "p"), Section::Working, "", vec![], vec![]),
        ms(b, 0),
    );
    m.message(
        "Q",
        welcome(facts("Q", "q"), Section::Working, "", vec![], vec![]),
        ms(b, 1),
    );
    m.message(
        "P",
        ServerMsg::Status {
            section: Section::Working,
            detail: "thinking".into(),
            attention: vec![],
        },
        ms(b, 9),
    );
    assert_eq!(
        order(&m, ms(b, 10))
            .iter()
            .map(|r| r.1.as_str())
            .collect::<Vec<_>>(),
        vec!["P", "Q"]
    );
}

#[test]
fn ui_004_ended_rows_carry_exit_and_counts_until_dismissed() {
    let b = Instant::now();
    let mut m = Model::new();
    m.message(
        "E",
        welcome(facts("E", "e"), Section::Idle, "", vec![], vec![]),
        b,
    );
    m.message(
        "E",
        ServerMsg::Ended {
            exit: 3,
            summary: Summary {
                allowed: 240,
                denied: 11,
                prompts: 6,
            },
        },
        b,
    );
    m.disconnected("E", false, b);
    let rows = m.rows(b);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].section, RowSection::Ended);
    let (exit, text) = rows[0].ended.clone().unwrap();
    assert_eq!(exit, 3);
    assert!(
        text.contains("240") && text.contains("11") && text.contains('6'),
        "{text}"
    );
    let out = m.input(Input::Char('x'), ms(b, 500));
    assert!(sends(&out).is_empty(), "dismissing is local");
    assert!(m.rows(ms(b, 500)).is_empty());
}

#[test]
fn ui_004_ended_rows_are_drawn_dimmed() {
    let b = Instant::now();
    let mut m = Model::new();
    m.message(
        "E",
        welcome(facts("E", "gone"), Section::Idle, "", vec![], vec![]),
        b,
    );
    m.message(
        "E",
        ServerMsg::Ended {
            exit: 0,
            summary: Summary {
                allowed: 1,
                denied: 0,
                prompts: 0,
            },
        },
        b,
    );
    let text = lines(&m, 100, 20, b).join("\n");
    let row = text.lines().find(|l| l.contains("gone")).unwrap();
    assert!(row.contains("\x1b[2m"), "dim attribute: {row:?}");
}

#[test]
fn ui_004_a_live_session_that_reconnects_keeps_its_place() {
    let b = Instant::now();
    let mut m = Model::new();
    m.message(
        "P",
        welcome(facts("P", "p"), Section::Idle, "", vec![], vec![]),
        ms(b, 0),
    );
    m.message(
        "Q",
        welcome(facts("Q", "q"), Section::Idle, "", vec![], vec![]),
        ms(b, 1),
    );
    m.disconnected("P", true, ms(b, 2));
    m.message(
        "P",
        welcome(facts("P", "p"), Section::Idle, "", vec![], vec![]),
        ms(b, 3),
    );
    assert_eq!(
        order(&m, ms(b, 4))
            .iter()
            .map(|r| r.1.as_str())
            .collect::<Vec<_>>(),
        vec!["P", "Q"]
    );
}

#[test]
fn ui_004_a_session_that_vanished_without_ended_is_removed() {
    let b = Instant::now();
    let mut m = Model::new();
    m.message(
        "P",
        welcome(facts("P", "p"), Section::Idle, "", vec![], vec![]),
        b,
    );
    m.disconnected("P", false, b);
    assert!(
        m.rows(b)
            .iter()
            .all(|r| r.id != "P" || r.section == RowSection::Ended)
    );
}

// ---------------------------------------------------------------------------------------------
// DASH-UI-005: what a row and the detail pane show

// @spec DASH-UI-005
#[test]
fn ui_005_row_fields() {
    let b = Instant::now();
    let mut m = Model::new();
    let mut f = facts("A", "rustcli");
    f.start_ns = now_ns() - 65_000_000_000;
    f.sigil = "K7QF".into();
    m.message(
        "A",
        welcome(
            f,
            Section::Working,
            "running: cargo (2m10s)",
            vec![],
            vec![],
        ),
        b,
    );
    let r = &m.rows(b)[0];
    assert_eq!(r.name, "rustcli");
    assert_eq!(r.agent, "claude");
    assert_eq!(r.detail, "running: cargo (2m10s)");
    assert_eq!(r.sigil, "K7QF");
    assert!(
        r.age >= Duration::from_secs(65) && r.age < Duration::from_secs(67),
        "{:?}",
        r.age
    );
    let text = lines(&m, 120, 30, b).join("\n");
    for want in [
        "rustcli",
        "claude",
        "running: cargo (2m10s)",
        "K7QF",
        "1m05s",
        "Working",
    ] {
        assert!(text.contains(want), "missing {want:?} in:\n{text}");
    }
}

#[test]
fn ui_005_section_headers_are_drawn() {
    let b = Instant::now();
    let mut m = Model::new();
    m.message(
        "A",
        welcome(
            facts("A", "a"),
            Section::Attention,
            "",
            vec![],
            vec![item("flood")],
        ),
        b,
    );
    m.message(
        "W",
        welcome(facts("W", "w"), Section::Working, "", vec![], vec![]),
        b,
    );
    m.message(
        "I",
        welcome(facts("I", "i"), Section::Idle, "", vec![], vec![]),
        b,
    );
    let text = lines(&m, 120, 40, b).join("\n");
    let pa = text.find("Needs attention").expect("attention header");
    let pw = text.find("Working").expect("working header");
    let pi = text.find("Idle").expect("idle header");
    assert!(pa < pw && pw < pi);
}

#[test]
fn ui_005_the_selected_sessions_prompts_are_shown_in_full() {
    let b = Instant::now();
    let mut m = Model::new();
    m.message(
        "A",
        welcome(
            facts("A", "a"),
            Section::Attention,
            "",
            vec![net_prompt(1, "first.example"), action_prompt(2)],
            vec![],
        ),
        b,
    );
    let text = lines(&m, 160, 50, b).join("\n");
    for want in [
        "first.example",
        "domain not in allowlist",
        "github.com",
        "POST",
        "/o/r.git/git-receive-pack",
        "git-push-ci",
        "push changing CI definitions",
        ".github/workflows/ci.yml added",
        "write",
    ] {
        assert!(text.contains(want), "missing {want:?}:\n{text}");
    }
}

#[test]
fn ui_005_unselected_sessions_prompts_are_not_expanded() {
    let b = Instant::now();
    let mut m = Model::new();
    m.message(
        "A",
        welcome(
            facts("A", "a"),
            Section::Attention,
            "",
            vec![net_prompt(1, "mine.example")],
            vec![],
        ),
        b,
    );
    m.message(
        "B",
        welcome(
            facts("B", "b"),
            Section::Attention,
            "",
            vec![net_prompt(2, "theirs.example")],
            vec![],
        ),
        ms(b, 1),
    );
    assert_eq!(m.selected().as_deref(), Some("A"));
    let text = lines(&m, 160, 50, b).join("\n");
    assert!(text.contains("mine.example"));
    assert!(!text.contains("theirs.example"), "{text}");
}

#[test]
fn ui_005_the_last_50_feed_entries_of_the_selected_session() {
    let b = Instant::now();
    let mut m = Model::new();
    let feed: Vec<FeedEntry> = (0..60)
        .map(|n| FeedEntry {
            time_ns: n,
            kind: FeedKind::Denial {
                host: format!("h{n:02}.example"),
                rule: None,
                reason: "not_allowlisted".into(),
                plain: "the host isn't allowed in this session".into(),
            },
        })
        .collect();
    m.message(
        "A",
        ServerMsg::Welcome {
            version: VERSION,
            facts: facts("A", "a"),
            section: Section::Idle,
            detail: "".into(),
            prompts: vec![],
            attention: vec![],
            feed: feed[..40].to_vec(),
        },
        b,
    );
    for e in &feed[40..] {
        m.message("A", ServerMsg::Feed(e.clone()), b);
    }
    let text = lines(&m, 160, 200, b).join("\n");
    assert!(!text.contains("h09.example"), "older than the last 50");
    for n in 10..60 {
        assert!(text.contains(&format!("h{n:02}.example")), "h{n:02}");
    }
}

#[test]
fn ui_005_lines_fit_the_screen() {
    let b = Instant::now();
    let mut m = Model::new();
    for i in 0..30 {
        let id = format!("S{i}");
        m.message(
            &id,
            welcome(
                facts(&id, &"n".repeat(40)),
                Section::Idle,
                &"d".repeat(200),
                vec![],
                vec![],
            ),
            b,
        );
    }
    for (w, h) in [(80u16, 24u16), (40, 10), (200, 60), (1, 1)] {
        let l = lines(&m, w, h, b);
        assert_eq!(l.len(), h as usize, "{w}x{h}");
        for line in &l {
            let visible = strip_sgr(line);
            assert!(
                visible.chars().count() <= w as usize,
                "{w}x{h}: {visible:?}"
            );
        }
    }
}

fn strip_sgr(s: &str) -> String {
    let mut out = String::new();
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        if c == '\x1b' && it.peek() == Some(&'[') {
            for d in it.by_ref() {
                if d.is_ascii_alphabetic() {
                    break;
                }
            }
        } else {
            out.push(c);
        }
    }
    out
}

#[test]
fn ui_005_renamed_and_status_messages_update_the_row() {
    let b = Instant::now();
    let mut m = Model::new();
    m.message(
        "A",
        welcome(facts("A", "old"), Section::Idle, "", vec![], vec![]),
        b,
    );
    m.message(
        "A",
        ServerMsg::Renamed {
            name: "new".into(),
            desc: "d".into(),
        },
        b,
    );
    m.message(
        "A",
        ServerMsg::Status {
            section: Section::Working,
            detail: "thinking".into(),
            attention: vec![],
        },
        b,
    );
    let r = &m.rows(b)[0];
    assert_eq!(
        (r.name.as_str(), r.detail.as_str(), r.section),
        ("new", "thinking", RowSection::Working)
    );
}

#[test]
fn ui_005_prompt_close_removes_the_prompt() {
    let b = Instant::now();
    let mut m = one_prompt(b);
    m.message(
        "A",
        ServerMsg::PromptClose {
            id: 7,
            outcome: "approve_once".into(),
            via: Via::Terminal,
        },
        b,
    );
    assert_eq!(m.selected_prompt(), None);
    assert!(!lines(&m, 120, 30, b).join("\n").contains("x.example"));
}

// ---------------------------------------------------------------------------------------------
// DASH-UI-009: session strings are escaped whatever the session sent

// @spec DASH-UI-009
#[test]
fn ui_009_every_session_string_is_escaped() {
    let b = Instant::now();
    let evil = "a\u{1b}[2Jb\u{202e}c\u{200b}d\u{7}";
    let mut f = facts("A", evil);
    f.agent = evil.into();
    f.sigil = evil.into();
    let mut p = net_prompt(1, evil);
    p.reasons = vec![evil.into()];
    p.details = vec![evil.into()];
    let mut m = Model::new();
    m.message(
        "A",
        ServerMsg::Welcome {
            version: VERSION,
            facts: f,
            section: Section::Attention,
            detail: evil.into(),
            prompts: vec![p],
            attention: vec![AttentionItem {
                id: "flood".into(),
                text: evil.into(),
            }],
            feed: vec![FeedEntry {
                time_ns: 1,
                kind: FeedKind::Denial {
                    host: evil.into(),
                    rule: Some(evil.into()),
                    reason: evil.into(),
                    plain: evil.into(),
                },
            }],
        },
        b,
    );
    let text = lines(&m, 400, 80, b).join("\n");
    let visible = strip_sgr(&text);
    for bad in ['\u{202e}', '\u{200b}', '\u{7}'] {
        assert!(!text.contains(bad), "raw {bad:?} reached the screen");
    }
    assert!(
        !text.contains("\u{1b}[2J"),
        "a session's escape sequence reached the screen"
    );
    assert!(
        visible.contains("\\u{1b}")
            && visible.contains("\\u{202e}")
            && visible.contains("\\u{200b}")
    );
}

#[test]
fn ui_009_renamed_and_status_strings_are_escaped_too() {
    let b = Instant::now();
    let mut m = Model::new();
    m.message(
        "A",
        welcome(facts("A", "ok"), Section::Idle, "", vec![], vec![]),
        b,
    );
    m.message(
        "A",
        ServerMsg::Renamed {
            name: "x\u{1b}]0;pwn\u{7}".into(),
            desc: "".into(),
        },
        b,
    );
    m.message(
        "A",
        ServerMsg::Status {
            section: Section::Working,
            detail: "\u{9b}31m".into(),
            attention: vec![],
        },
        b,
    );
    let text = lines(&m, 200, 30, b).join("\n");
    assert!(
        !text.contains("\u{1b}]0;") && !text.contains('\u{9b}'),
        "{text:?}"
    );
}

// ---------------------------------------------------------------------------------------------
// DASH-UI-006: answering

// @spec DASH-UI-006
#[test]
fn ui_006_keys_send_their_choice_after_the_guard() {
    for (key, choice) in [
        ('o', Choice::ApproveOnce),
        ('s', Choice::AllowSession),
        ('d', Choice::Deny),
    ] {
        let b = Instant::now();
        let mut m = one_prompt(b);
        assert_eq!(
            sends(&m.input(Input::Char(key), ms(b, 399))),
            vec![],
            "{key} inside the guard"
        );
        assert_eq!(
            sends(&m.input(Input::Char(key), ms(b, 400))),
            vec![("A".to_string(), ClientMsg::Answer { prompt: 7, choice })],
            "{key}"
        );
    }
}

#[test]
fn ui_006_guard_is_400ms() {
    assert_eq!(PROMPT_GUARD, Duration::from_millis(400));
}

#[test]
fn ui_006_a_then_enter_allowlists_a_network_prompt() {
    let b = Instant::now();
    let mut m = one_prompt(b);
    assert_eq!(sends(&m.input(Input::Char('a'), ms(b, 500))), vec![]);
    assert_eq!(m.mode(), Mode::ConfirmAllow);
    assert!(
        lines(&m, 120, 30, ms(b, 500))
            .join("\n")
            .contains("x.example")
    );
    assert_eq!(
        sends(&m.input(Input::Enter, ms(b, 600))),
        vec![(
            "A".to_string(),
            ClientMsg::Answer {
                prompt: 7,
                choice: Choice::Allowlist
            }
        )]
    );
    assert_eq!(m.mode(), Mode::Normal);
}

#[test]
fn ui_006_a_then_any_other_key_cancels() {
    for k in [
        Input::Char('o'),
        Input::Char('d'),
        Input::Esc,
        Input::Char('a'),
        Input::Down,
        Input::Tab,
    ] {
        let b = Instant::now();
        let mut m = one_prompt(b);
        m.input(Input::Char('a'), ms(b, 500));
        assert_eq!(
            sends(&m.input(k.clone(), ms(b, 600))),
            vec![],
            "{k:?} cancels, sends nothing"
        );
        assert_eq!(m.mode(), Mode::Normal, "{k:?}");
    }
}

#[test]
fn ui_006_a_does_nothing_for_an_action_prompt() {
    let b = Instant::now();
    let mut m = Model::new();
    m.message(
        "A",
        welcome(
            facts("A", "a"),
            Section::Attention,
            "",
            vec![action_prompt(2)],
            vec![],
        ),
        b,
    );
    assert_eq!(sends(&m.input(Input::Char('a'), ms(b, 500))), vec![]);
    assert_eq!(m.mode(), Mode::Normal);
    assert_eq!(sends(&m.input(Input::Enter, ms(b, 600))), vec![]);
}

#[test]
fn ui_006_a_inside_the_guard_is_ignored() {
    let b = Instant::now();
    let mut m = one_prompt(b);
    m.input(Input::Char('a'), ms(b, 100));
    assert_eq!(m.mode(), Mode::Normal);
    assert_eq!(sends(&m.input(Input::Enter, ms(b, 500))), vec![]);
}

#[test]
fn ui_006_switching_prompts_restarts_the_guard() {
    let b = Instant::now();
    let mut m = Model::new();
    m.message(
        "A",
        welcome(
            facts("A", "a"),
            Section::Attention,
            "",
            vec![net_prompt(1, "one"), net_prompt(2, "two")],
            vec![],
        ),
        b,
    );
    assert_eq!(m.selected_prompt(), Some(1));
    m.input(Input::Tab, ms(b, 1_000));
    assert_eq!(m.selected_prompt(), Some(2));
    assert_eq!(
        sends(&m.input(Input::Char('o'), ms(b, 1_200))),
        vec![],
        "200 ms after it was selected"
    );
    assert_eq!(
        sends(&m.input(Input::Char('o'), ms(b, 1_400))),
        vec![(
            "A".to_string(),
            ClientMsg::Answer {
                prompt: 2,
                choice: Choice::ApproveOnce
            }
        )]
    );
}

#[test]
fn ui_006_switching_sessions_restarts_the_guard() {
    let b = Instant::now();
    let mut m = Model::new();
    m.message(
        "A",
        welcome(
            facts("A", "a"),
            Section::Attention,
            "",
            vec![net_prompt(1, "one")],
            vec![],
        ),
        b,
    );
    m.message(
        "B",
        welcome(
            facts("B", "b"),
            Section::Attention,
            "",
            vec![net_prompt(9, "nine")],
            vec![],
        ),
        b,
    );
    m.input(Input::Down, ms(b, 1_000));
    assert_eq!(m.selected().as_deref(), Some("B"));
    assert_eq!(sends(&m.input(Input::Char('d'), ms(b, 1_100))), vec![]);
    assert_eq!(
        sends(&m.input(Input::Char('d'), ms(b, 1_400))),
        vec![(
            "B".to_string(),
            ClientMsg::Answer {
                prompt: 9,
                choice: Choice::Deny
            }
        )]
    );
}

#[test]
fn ui_006_a_prompt_that_takes_the_selected_slot_gets_its_own_guard() {
    // The selected prompt closes (answered at the terminal) and the next slides into view: a
    // key pressed for the old one must not answer the new one.
    let b = Instant::now();
    let mut m = Model::new();
    m.message(
        "A",
        welcome(
            facts("A", "a"),
            Section::Attention,
            "",
            vec![net_prompt(1, "one"), net_prompt(2, "two")],
            vec![],
        ),
        b,
    );
    m.message(
        "A",
        ServerMsg::PromptClose {
            id: 1,
            outcome: "approve_once".into(),
            via: Via::Terminal,
        },
        ms(b, 1_000),
    );
    assert_eq!(m.selected_prompt(), Some(2));
    assert_eq!(sends(&m.input(Input::Char('o'), ms(b, 1_050))), vec![]);
    assert_eq!(sends(&m.input(Input::Char('o'), ms(b, 1_400))).len(), 1);
}

#[test]
fn ui_006_a_new_prompt_arriving_does_not_steal_the_selection() {
    let b = Instant::now();
    let mut m = one_prompt(b);
    m.message(
        "A",
        ServerMsg::PromptOpen(net_prompt(8, "later")),
        ms(b, 450),
    );
    assert_eq!(m.selected_prompt(), Some(7));
    assert_eq!(
        sends(&m.input(Input::Char('o'), ms(b, 460))),
        vec![(
            "A".to_string(),
            ClientMsg::Answer {
                prompt: 7,
                choice: Choice::ApproveOnce
            }
        )]
    );
}

#[test]
fn ui_006_the_first_prompt_arriving_in_a_selected_session_starts_its_guard_then() {
    let b = Instant::now();
    let mut m = Model::new();
    m.message(
        "A",
        welcome(facts("A", "a"), Section::Idle, "", vec![], vec![]),
        b,
    );
    m.message(
        "A",
        ServerMsg::PromptOpen(net_prompt(3, "new")),
        ms(b, 5_000),
    );
    assert_eq!(sends(&m.input(Input::Char('o'), ms(b, 5_100))), vec![]);
    assert_eq!(sends(&m.input(Input::Char('o'), ms(b, 5_400))).len(), 1);
}

#[test]
fn ui_006_help_and_rename_screens_hide_the_prompt_so_keys_do_nothing() {
    let b = Instant::now();
    let mut m = one_prompt(b);
    m.input(Input::Char('?'), ms(b, 500));
    assert_eq!(m.mode(), Mode::Help);
    assert_eq!(sends(&m.input(Input::Char('o'), ms(b, 600))), vec![]);
    m.input(Input::Esc, ms(b, 700));
    assert_eq!(m.mode(), Mode::Normal);
    // Back from help, the prompt is visible again from now: a fresh guard.
    assert_eq!(sends(&m.input(Input::Char('o'), ms(b, 800))), vec![]);
    assert_eq!(sends(&m.input(Input::Char('o'), ms(b, 1_100))).len(), 1);
}

#[test]
fn ui_006_no_prompt_no_answer() {
    let b = Instant::now();
    let mut m = Model::new();
    m.message(
        "A",
        welcome(facts("A", "a"), Section::Idle, "", vec![], vec![]),
        b,
    );
    for k in ['o', 's', 'd', 'a'] {
        assert_eq!(sends(&m.input(Input::Char(k), ms(b, 5_000))), vec![], "{k}");
    }
}

#[test]
fn ui_006_no_sessions_no_crash() {
    let b = Instant::now();
    let mut m = Model::new();
    for k in [
        Input::Char('o'),
        Input::Up,
        Input::Down,
        Input::Tab,
        Input::Char('x'),
        Input::Char('r'),
        Input::Enter,
        Input::Char('F'),
    ] {
        assert_eq!(sends(&m.input(k, b)), vec![]);
    }
    assert_eq!(lines(&m, 80, 24, b).len(), 24);
}

// ---------------------------------------------------------------------------------------------
// DASH-UI-007: navigation and other keys

// @spec DASH-UI-007
#[test]
fn ui_007_arrows_and_jk_move_the_selection_in_display_order() {
    let b = Instant::now();
    let mut m = Model::new();
    m.message(
        "I",
        welcome(facts("I", "i"), Section::Idle, "", vec![], vec![]),
        b,
    );
    m.message(
        "A",
        welcome(
            facts("A", "a"),
            Section::Attention,
            "",
            vec![],
            vec![item("flood")],
        ),
        b,
    );
    m.message(
        "W",
        welcome(facts("W", "w"), Section::Working, "", vec![], vec![]),
        b,
    );
    assert_eq!(
        m.selected().as_deref(),
        Some("I"),
        "the first session stays selected as others arrive"
    );
    m.input(Input::Up, b);
    assert_eq!(m.selected().as_deref(), Some("W"));
    m.input(Input::Char('k'), b);
    assert_eq!(m.selected().as_deref(), Some("A"));
    m.input(Input::Char('j'), b);
    assert_eq!(m.selected().as_deref(), Some("W"));
    m.input(Input::Down, b);
    assert_eq!(m.selected().as_deref(), Some("I"));
}

#[test]
fn ui_007_the_selection_follows_its_session_when_rows_reorder() {
    let b = Instant::now();
    let mut m = Model::new();
    m.message(
        "P",
        welcome(facts("P", "p"), Section::Idle, "", vec![], vec![]),
        b,
    );
    m.message(
        "Q",
        welcome(facts("Q", "q"), Section::Idle, "", vec![], vec![]),
        b,
    );
    m.input(Input::Down, b);
    assert_eq!(m.selected().as_deref(), Some("Q"));
    m.message(
        "Q",
        ServerMsg::Status {
            section: Section::Attention,
            detail: "".into(),
            attention: vec![item("flood")],
        },
        b,
    );
    assert_eq!(m.selected().as_deref(), Some("Q"));
}

#[test]
fn ui_007_tab_cycles_the_selected_sessions_prompts() {
    let b = Instant::now();
    let mut m = Model::new();
    m.message(
        "A",
        welcome(
            facts("A", "a"),
            Section::Attention,
            "",
            vec![net_prompt(1, "1"), net_prompt(2, "2"), net_prompt(3, "3")],
            vec![],
        ),
        b,
    );
    let mut seen = vec![m.selected_prompt().unwrap()];
    for _ in 0..3 {
        m.input(Input::Tab, b);
        seen.push(m.selected_prompt().unwrap());
    }
    assert_eq!(seen, vec![1, 2, 3, 1]);
}

#[test]
fn ui_007_r_renames_the_selected_session() {
    let b = Instant::now();
    let mut m = Model::new();
    m.message(
        "A",
        welcome(facts("A", "old"), Section::Idle, "", vec![], vec![]),
        b,
    );
    m.input(Input::Char('r'), b);
    assert!(matches!(m.mode(), Mode::Rename(_)));
    // Typing keys there are text, not commands.
    for _ in 0..3 {
        m.input(Input::Backspace, b);
    }
    for c in "api".chars() {
        assert_eq!(sends(&m.input(Input::Char(c), b)), vec![]);
    }
    assert_eq!(m.mode(), Mode::Rename("api".into()));
    assert_eq!(
        sends(&m.input(Input::Enter, b)),
        vec![(
            "A".to_string(),
            ClientMsg::Rename {
                name: Some("api".into()),
                desc: None
            }
        )]
    );
    assert_eq!(m.mode(), Mode::Normal);
}

#[test]
fn ui_007_rename_starts_from_the_current_name_and_esc_cancels() {
    let b = Instant::now();
    let mut m = Model::new();
    m.message(
        "A",
        welcome(facts("A", "old"), Section::Idle, "", vec![], vec![]),
        b,
    );
    m.input(Input::Char('r'), b);
    assert_eq!(m.mode(), Mode::Rename("old".into()));
    m.input(Input::Char('q'), b);
    assert_eq!(
        m.mode(),
        Mode::Rename("oldq".into()),
        "q is text here, not quit"
    );
    assert_eq!(sends(&m.input(Input::Esc, b)), vec![]);
    assert_eq!(m.mode(), Mode::Normal);
}

#[test]
fn ui_007_e_edits_the_description() {
    let b = Instant::now();
    let mut m = Model::new();
    let mut f = facts("A", "a");
    f.desc = String::new();
    m.message("A", welcome(f, Section::Idle, "", vec![], vec![]), b);
    m.input(Input::Char('e'), b);
    assert_eq!(m.mode(), Mode::Describe(String::new()));
    for c in "fix it".chars() {
        m.input(Input::Char(c), b);
    }
    assert_eq!(
        sends(&m.input(Input::Enter, b)),
        vec![(
            "A".to_string(),
            ClientMsg::Rename {
                name: None,
                desc: Some("fix it".into())
            }
        )]
    );
}

#[test]
fn ui_007_x_acknowledges_a_burst() {
    let b = Instant::now();
    let mut m = Model::new();
    m.message(
        "A",
        welcome(
            facts("A", "a"),
            Section::Attention,
            "",
            vec![],
            vec![item("burst:host:x.example")],
        ),
        b,
    );
    assert_eq!(
        sends(&m.input(Input::Char('x'), b)),
        vec![(
            "A".to_string(),
            ClientMsg::Ack {
                item: "burst:host:x.example".into()
            }
        )]
    );
}

#[test]
fn ui_007_x_hides_a_guard_item_in_this_dash_only() {
    let b = Instant::now();
    let mut m = Model::new();
    m.message(
        "A",
        welcome(
            facts("A", "a"),
            Section::Attention,
            "",
            vec![],
            vec![item("guard:4")],
        ),
        b,
    );
    assert_eq!(
        sends(&m.input(Input::Char('x'), b)),
        vec![],
        "nothing sent: it isn't resolved"
    );
    let text = lines(&m, 120, 30, b).join("\n");
    assert!(!text.contains("text of guard:4"), "{text}");
    // A later status that still carries it doesn't bring it back.
    m.message(
        "A",
        ServerMsg::Status {
            section: Section::Attention,
            detail: "".into(),
            attention: vec![item("guard:4")],
        },
        b,
    );
    assert!(!lines(&m, 120, 30, b).join("\n").contains("text of guard:4"));
}

#[test]
fn ui_007_x_does_not_dismiss_prompts_or_floods() {
    let b = Instant::now();
    let mut m = Model::new();
    m.message(
        "A",
        welcome(
            facts("A", "a"),
            Section::Attention,
            "",
            vec![net_prompt(1, "p")],
            vec![item("prompt:1"), item("flood")],
        ),
        b,
    );
    assert_eq!(sends(&m.input(Input::Char('x'), ms(b, 1_000))), vec![]);
    assert_eq!(m.selected_prompt(), Some(1));
}

#[test]
fn ui_007_shift_f_overrides_an_active_flood_after_the_guard() {
    let b = Instant::now();
    let mut m = Model::new();
    m.message(
        "A",
        welcome(facts("A", "a"), Section::Idle, "", vec![], vec![]),
        b,
    );
    m.message(
        "A",
        ServerMsg::Status {
            section: Section::Attention,
            detail: "".into(),
            attention: vec![item("flood")],
        },
        ms(b, 1_000),
    );
    assert_eq!(
        sends(&m.input(Input::Char('F'), ms(b, 1_200))),
        vec![],
        "inside the guard"
    );
    assert_eq!(
        sends(&m.input(Input::Char('F'), ms(b, 1_400))),
        vec![("A".to_string(), ClientMsg::FloodOverride)]
    );
}

#[test]
fn ui_007_f_without_a_flood_and_lowercase_f_do_nothing() {
    let b = Instant::now();
    let mut m = Model::new();
    m.message(
        "A",
        welcome(facts("A", "a"), Section::Idle, "", vec![], vec![]),
        b,
    );
    assert_eq!(sends(&m.input(Input::Char('F'), ms(b, 5_000))), vec![]);
    m.message(
        "A",
        ServerMsg::Status {
            section: Section::Attention,
            detail: "".into(),
            attention: vec![item("flood")],
        },
        ms(b, 5_000),
    );
    assert_eq!(sends(&m.input(Input::Char('f'), ms(b, 9_000))), vec![]);
}

#[test]
fn ui_007_help_screen() {
    let b = Instant::now();
    let mut m = Model::new();
    m.input(Input::Char('?'), b);
    assert_eq!(m.mode(), Mode::Help);
    let text = lines(&m, 100, 40, b).join("\n");
    for k in ["o", "s", "a", "d", "Tab", "r", "e", "x", "F", "q"] {
        assert!(text.contains(k), "help names {k}");
    }
}

#[test]
fn ui_007_q_quits_at_once_without_prompts() {
    let b = Instant::now();
    let mut m = Model::new();
    m.message(
        "A",
        welcome(facts("A", "a"), Section::Idle, "", vec![], vec![]),
        b,
    );
    assert_eq!(m.input(Input::Char('q'), b), vec![Out::Quit]);
}

#[test]
fn ui_007_q_with_prompts_open_asks_first() {
    let b = Instant::now();
    let mut m = Model::new();
    m.message(
        "A",
        welcome(facts("A", "a"), Section::Idle, "", vec![], vec![]),
        b,
    );
    m.message(
        "B",
        welcome(
            facts("B", "b"),
            Section::Attention,
            "",
            vec![net_prompt(1, "p")],
            vec![],
        ),
        b,
    );
    assert_eq!(
        m.input(Input::Char('q'), b),
        vec![],
        "any session's prompt counts"
    );
    assert_eq!(m.mode(), Mode::ConfirmQuit);
    assert!(
        lines(&m, 100, 30, b)
            .join("\n")
            .to_lowercase()
            .contains("quit")
    );
    assert_eq!(m.input(Input::Char('n'), b), vec![]);
    assert_eq!(m.mode(), Mode::Normal);
    m.input(Input::Char('q'), b);
    assert_eq!(m.input(Input::Esc, b), vec![]);
    assert_eq!(m.mode(), Mode::Normal);
    m.input(Input::Char('q'), b);
    assert_eq!(m.input(Input::Char('y'), b), vec![Out::Quit]);
}

// ---------------------------------------------------------------------------------------------
// DASH-UI-003: reconnect backoff; DASH-UI-002: rescan interval

// @spec DASH-UI-003
#[test]
fn ui_003_backoff_doubles_from_100ms_to_5s() {
    let mut b = Backoff::default();
    let got: Vec<u64> = (0..9).map(|_| b.next().as_millis() as u64).collect();
    assert_eq!(
        got,
        vec![100, 200, 400, 800, 1_600, 3_200, 5_000, 5_000, 5_000]
    );
    b.reset();
    assert_eq!(b.next(), Duration::from_millis(100));
}

// @spec DASH-UI-002
#[test]
fn ui_002_rescan_every_2s() {
    assert_eq!(RESCAN, Duration::from_secs(2));
}

// ---------------------------------------------------------------------------------------------
// DASH-UI-008: terminal restore (the writer half; raw mode and signals in cli_dash_session.rs)

// @spec DASH-UI-008
#[test]
fn ui_008_guard_enters_and_restores_the_screen() {
    let mut buf = Vec::new();
    {
        let g = TerminalGuard::enter(&mut buf);
        drop(g);
    }
    let s = String::from_utf8_lossy(&buf);
    let enter = s.find("\x1b[?1049h").expect("alternate screen");
    let hide = s.find("\x1b[?25l").expect("cursor hidden");
    let show = s.rfind("\x1b[?25h").expect("cursor shown");
    let leave = s.rfind("\x1b[?1049l").expect("main screen back");
    assert!(enter < leave && hide < show);
}

#[test]
fn ui_008_guard_restores_on_panic() {
    let buf = std::sync::Arc::new(std::sync::Mutex::new(Vec::<u8>::new()));
    struct W(std::sync::Arc<std::sync::Mutex<Vec<u8>>>);
    impl std::io::Write for W {
        fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(b);
            Ok(b.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let b2 = buf.clone();
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || {
        let _g = TerminalGuard::enter(W(b2));
        panic!("boom");
    }));
    assert!(r.is_err());
    let s = String::from_utf8_lossy(&buf.lock().unwrap()).into_owned();
    assert!(
        s.ends_with("\x1b[?1049l") || s.contains("\x1b[?1049l"),
        "{s:?}"
    );
}

// ---------------------------------------------------------------------------------------------
// DASH-NAME-002 and CLI-CMD-001: parsing

fn a(v: &[&str]) -> Vec<OsString> {
    v.iter().map(OsString::from).collect()
}

// @spec CLI-CMD-001
#[test]
fn cmd_001_dash_is_a_command() {
    assert_eq!(args::parse(&a(&["dash"])).unwrap(), Cmd::Dash);
    assert!(args::COMMANDS.contains(&"dash"));
    assert_eq!(args::COMMANDS.len(), 15);
    let e = args::parse(&a(&["dash", "extra"])).expect_err("no arguments");
    assert!(e.message.to_lowercase().contains("usage"), "{}", e.message);
    assert!(args::parse(&a(&["das"])).is_err(), "no abbreviations");
}

// @spec DASH-NAME-002
#[test]
fn name_002_run_takes_name_and_desc() {
    let run = |v: &[&str]| match args::parse(&a(v)).unwrap() {
        Cmd::Run(r) => r,
        o => panic!("{o:?}"),
    };
    let r = run(&[
        "run",
        "--name",
        "api",
        "--desc",
        "fixes the api",
        "--",
        "claude",
    ]);
    assert_eq!(r.name.as_deref(), Some("api"));
    assert_eq!(r.desc.as_deref(), Some("fixes the api"));
    assert_eq!(r.command, a(&["claude"]));
    let r = run(&["run", "--name=api", "--desc=", "claude"]);
    assert_eq!(r.name.as_deref(), Some("api"));
    assert_eq!(r.desc.as_deref(), Some(""));
    let r = run(&["run", "claude", "--name", "x"]);
    assert_eq!(r.name, None, "after the command they belong to it");
    assert_eq!(r.command, a(&["claude", "--name", "x"]));
    let r = run(&["run", "claude"]);
    assert_eq!((r.name, r.desc), (None, None));
}

#[test]
fn name_002_out_of_range_values_are_usage_errors() {
    for v in [
        vec!["run", "--name", "", "claude"],
        vec!["run", "--name=", "claude"],
        vec!["run", "--name", &"n".repeat(41), "claude"],
        vec!["run", "--desc", &"d".repeat(121), "claude"],
        vec!["run", "--name"],
        vec!["run", "--desc"],
    ] {
        let v: Vec<&str> = v.iter().map(|s| s.as_ref()).collect();
        let e = args::parse(&a(&v)).expect_err(&format!("{v:?}"));
        assert!(
            e.message.to_lowercase().contains("usage"),
            "{v:?}: {}",
            e.message
        );
    }
    let forty = "n".repeat(40);
    let hundred_twenty = "d".repeat(120);
    assert!(
        args::parse(&a(&[
            "run",
            "--name",
            &forty,
            "--desc",
            &hundred_twenty,
            "claude"
        ]))
        .is_ok()
    );
}

#[test]
fn name_002_a_name_that_starts_with_a_dash_is_a_value() {
    let Cmd::Run(r) = args::parse(&a(&["run", "--name", "-x", "claude"])).unwrap() else {
        panic!()
    };
    assert_eq!(r.name.as_deref(), Some("-x"));
}

#[test]
fn name_002_usage_line_names_the_options() {
    let u = args::usage_line("run");
    assert!(
        u.contains("--name <text>") && u.contains("--desc <text>"),
        "{u}"
    );
}

// @spec DASH-NAME-003
#[test]
fn name_003_run_stores_names_escaped() {
    let Cmd::Run(r) = args::parse(&a(&[
        "run",
        "--name",
        "a\u{7}b",
        "--desc",
        "x\u{202e}y",
        "claude",
    ]))
    .unwrap() else {
        panic!()
    };
    assert_eq!(r.name.as_deref(), Some("a\\u{7}b"));
    assert_eq!(r.desc.as_deref(), Some("x\\u{202e}y"));
}

#[test]
fn ui_005_title_and_empty_state() {
    let b = Instant::now();
    let m = Model::new();
    let l = lines(&m, 80, 24, b);
    assert!(l[0].contains("muzzle dash"), "{:?}", l[0]);
    assert!(l.join("\n").contains("no sessions"), "{l:?}");
}

// ---------------------------------------------------------------------------------------------
// DASH-UI-010: a new prompt takes the selection only when the selected session has none

/// `A` (no prompts) selected, `B` connected with none.
fn two_quiet(b: Instant) -> Model {
    let mut m = Model::new();
    for (id, n) in [("A", "alpha"), ("B", "beta")] {
        m.message(
            id,
            welcome(facts(id, n), Section::Working, "", vec![], vec![]),
            b,
        );
    }
    assert_eq!(m.selected().as_deref(), Some("A"));
    m
}

// @spec DASH-UI-010
#[test]
fn ui_010_a_prompt_in_another_session_takes_an_empty_selection() {
    let b = Instant::now();
    let mut m = two_quiet(b);
    m.message(
        "B",
        ServerMsg::PromptOpen(net_prompt(4, "b.example")),
        ms(b, 5_000),
    );
    assert_eq!(m.selected().as_deref(), Some("B"));
    assert_eq!(m.selected_prompt(), Some(4));
    // The guard runs from the move: a key 100 ms later answers nothing, anywhere.
    assert_eq!(sends(&m.input(Input::Char('o'), ms(b, 5_100))), vec![]);
    assert_eq!(
        sends(&m.input(Input::Char('o'), ms(b, 5_400))),
        vec![(
            "B".to_string(),
            ClientMsg::Answer {
                prompt: 4,
                choice: Choice::ApproveOnce
            }
        )]
    );
}

#[test]
fn ui_010_the_selection_stays_on_a_session_with_its_own_prompt() {
    let b = Instant::now();
    let mut m = one_prompt(b);
    m.message(
        "B",
        welcome(facts("B", "beta"), Section::Working, "", vec![], vec![]),
        b,
    );
    m.message(
        "B",
        ServerMsg::PromptOpen(net_prompt(4, "b.example")),
        ms(b, 450),
    );
    assert_eq!(m.selected().as_deref(), Some("A"));
    assert_eq!(m.selected_prompt(), Some(7));
    assert_eq!(
        sends(&m.input(Input::Char('o'), ms(b, 460))),
        vec![(
            "A".to_string(),
            ClientMsg::Answer {
                prompt: 7,
                choice: Choice::ApproveOnce
            }
        )]
    );
}

#[test]
fn ui_010_the_first_asker_keeps_the_selection_when_a_second_asks() {
    let b = Instant::now();
    let mut m = two_quiet(b);
    m.message(
        "C",
        welcome(facts("C", "gamma"), Section::Working, "", vec![], vec![]),
        b,
    );
    m.message(
        "B",
        ServerMsg::PromptOpen(net_prompt(4, "b.example")),
        ms(b, 1_000),
    );
    m.message(
        "C",
        ServerMsg::PromptOpen(net_prompt(5, "c.example")),
        ms(b, 1_200),
    );
    assert_eq!(m.selected().as_deref(), Some("B"));
    assert_eq!(m.selected_prompt(), Some(4));
}

#[test]
fn ui_010_no_move_while_typing_a_name_or_description_or_confirming() {
    let b = Instant::now();
    for (keys, want) in [
        (vec![Input::Char('r')], Mode::Rename("alpha".into())),
        (vec![Input::Char('e')], Mode::Describe("alpha desc".into())),
        (vec![Input::Char('?')], Mode::Help),
    ] {
        let mut m = two_quiet(b);
        for k in keys {
            m.input(k, ms(b, 1_000));
        }
        assert_eq!(m.mode(), want);
        m.message(
            "B",
            ServerMsg::PromptOpen(net_prompt(4, "b.example")),
            ms(b, 2_000),
        );
        assert_eq!(m.selected().as_deref(), Some("A"), "{want:?}");
        assert_eq!(m.mode(), want, "the mode is untouched");
    }
    // A confirmation (quit with prompts open) also holds it.
    let mut m = one_prompt(b);
    m.message(
        "B",
        welcome(facts("B", "beta"), Section::Working, "", vec![], vec![]),
        b,
    );
    m.input(Input::Char('q'), ms(b, 1_000));
    assert_eq!(m.mode(), Mode::ConfirmQuit);
    m.message(
        "B",
        ServerMsg::PromptOpen(net_prompt(4, "b.example")),
        ms(b, 2_000),
    );
    assert_eq!(m.selected().as_deref(), Some("A"));
}

#[test]
fn ui_010_an_ended_selected_session_gives_way() {
    let b = Instant::now();
    let mut m = two_quiet(b);
    m.message(
        "A",
        ServerMsg::Ended {
            exit: 0,
            summary: Summary {
                allowed: 0,
                denied: 0,
                prompts: 0,
            },
        },
        b,
    );
    m.message(
        "B",
        ServerMsg::PromptOpen(net_prompt(4, "b.example")),
        ms(b, 1_000),
    );
    assert_eq!(m.selected().as_deref(), Some("B"));
}

#[test]
fn ui_010_a_session_connecting_with_prompts_takes_an_empty_selection() {
    let b = Instant::now();
    let mut m = two_quiet(b);
    m.message(
        "C",
        welcome(
            facts("C", "gamma"),
            Section::Attention,
            "",
            vec![net_prompt(9, "c.example")],
            vec![item("prompt:9")],
        ),
        ms(b, 1_000),
    );
    assert_eq!(m.selected().as_deref(), Some("C"));
    assert_eq!(m.selected_prompt(), Some(9));
    assert_eq!(sends(&m.input(Input::Char('d'), ms(b, 1_200))), vec![]);
    assert_eq!(sends(&m.input(Input::Char('d'), ms(b, 1_400))).len(), 1);
}

#[test]
fn ui_010_the_selected_session_answering_its_last_prompt_does_not_jump_back() {
    // Once moved, the selection stays put when the prompt closes.
    let b = Instant::now();
    let mut m = two_quiet(b);
    m.message(
        "B",
        ServerMsg::PromptOpen(net_prompt(4, "b.example")),
        ms(b, 1_000),
    );
    m.message(
        "B",
        ServerMsg::PromptClose {
            id: 4,
            outcome: "approve_once".into(),
            via: Via::Dash,
        },
        ms(b, 2_000),
    );
    assert_eq!(m.selected().as_deref(), Some("B"));
    assert_eq!(m.selected_prompt(), None);
}

// ---------------------------------------------------------------------------------------------
// DASH-UI-005 / UI-004 amendments: Idle rows show no detail; counts are singular for one

// @spec DASH-UI-005
#[test]
fn ui_005_idle_rows_show_no_status_detail() {
    let b = Instant::now();
    let mut m = Model::new();
    m.message(
        "A",
        welcome(
            facts("A", "alpha"),
            Section::Idle,
            "running: sleep (4s)",
            vec![],
            vec![],
        ),
        b,
    );
    assert_eq!(m.rows(b)[0].detail, "");
    let text = lines(&m, 120, 30, b).join("\n");
    assert!(!text.contains("running: sleep"), "{text}");
    // Back to Working, the detail shows again.
    m.message(
        "A",
        ServerMsg::Status {
            section: Section::Working,
            detail: "running: sleep (5s)".into(),
            attention: vec![],
        },
        ms(b, 1_000),
    );
    assert_eq!(m.rows(b)[0].detail, "running: sleep (5s)");
}

// @spec DASH-UI-004
#[test]
fn ui_004_summary_counts_are_singular_for_one() {
    let s = |prompts| Summary {
        allowed: 5,
        denied: 0,
        prompts,
    };
    assert_eq!(
        summary_text(0, &s(1)),
        "exit 0 · 5 allowed, 0 denied, 1 prompt"
    );
    assert_eq!(
        summary_text(0, &s(2)),
        "exit 0 · 5 allowed, 0 denied, 2 prompts"
    );
    assert_eq!(
        summary_text(3, &s(0)),
        "exit 3 · 5 allowed, 0 denied, 0 prompts"
    );
}

// ---------------------------------------------------------------------------------------------
// DASH-STAT-001's CPU rule: a process tree's CPU includes children that already exited

// @spec DASH-STAT-001
#[test]
fn stat_001_cpu_counts_children_that_ran_and_were_reaped() {
    use std::io::BufRead;
    // The outer shell runs a CPU-bound child to completion, says so, then sleeps.
    let mut c = std::process::Command::new("/bin/sh")
        .args([
            "-c",
            "/bin/sh -c 'i=0; while [ $i -lt 400000 ]; do i=$((i+1)); done'; echo done; sleep 20",
        ])
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let mut line = String::new();
    std::io::BufReader::new(c.stdout.take().unwrap())
        .read_line(&mut line)
        .unwrap();
    assert_eq!(line.trim(), "done");
    let p = muzzle_cli::proctree::read(&[c.id() as i32]);
    let _ = c.kill();
    let _ = c.wait();
    assert_eq!(p.len(), 1);
    assert!(
        p[0].cpu >= Duration::from_millis(100),
        "the reaped child's CPU is counted: {:?}",
        p[0].cpu
    );
}
