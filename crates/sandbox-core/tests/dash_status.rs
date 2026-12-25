//! DASH-STAT-001..005 and DASH-PR-013's status: sections, details, bursts and attention items,
//! driven with explicit instants (no sleeps).

use std::time::{Duration, Instant};

use sandbox_core::dash::proto::Section;
use sandbox_core::dash::status::*;

fn at(base: Instant, ms: u64) -> Instant {
    base + Duration::from_millis(ms)
}

fn ids(t: &Tracker) -> Vec<String> {
    t.attention().into_iter().map(|a| a.id).collect()
}

// ---------------------------------------------------------------------------------------------
// DASH-STAT-001: sections

// @spec DASH-STAT-001
#[test]
fn stat_001_a_new_session_is_idle() {
    let b = Instant::now();
    let t = Tracker::new();
    assert_eq!(t.status(b), (Section::Idle, String::new()));
    assert_eq!(ids(&t), Vec::<String>::new());
}

#[test]
fn stat_001_a_request_makes_it_working_for_ten_seconds() {
    let b = Instant::now();
    let mut t = Tracker::new();
    t.request(b);
    assert_eq!(t.status(at(b, 0)).0, Section::Working);
    assert_eq!(t.status(at(b, 9_900)).0, Section::Working);
    assert_eq!(t.status(at(b, 10_100)).0, Section::Idle);
}

#[test]
fn stat_001_a_later_request_extends_working() {
    let b = Instant::now();
    let mut t = Tracker::new();
    t.request(b);
    t.request(at(b, 8_000));
    assert_eq!(t.status(at(b, 17_900)).0, Section::Working);
    assert_eq!(t.status(at(b, 18_100)).0, Section::Idle);
}

#[test]
fn stat_001_cpu_above_two_percent_is_working() {
    let b = Instant::now();
    let mut t = Tracker::new();
    t.cpu(Duration::ZERO, b);
    t.cpu(Duration::from_millis(300), at(b, 10_000)); // 3 % over 10 s
    assert_eq!(t.status(at(b, 10_000)).0, Section::Working);
}

#[test]
fn stat_001_cpu_at_or_below_two_percent_is_idle() {
    let b = Instant::now();
    let mut t = Tracker::new();
    t.cpu(Duration::ZERO, b);
    t.cpu(Duration::from_millis(200), at(b, 10_000)); // exactly 2 %: not more than 2 %
    assert_eq!(t.status(at(b, 10_000)).0, Section::Idle);
    let mut t = Tracker::new();
    t.cpu(Duration::ZERO, b);
    t.cpu(Duration::from_millis(100), at(b, 10_000)); // 1 %
    assert_eq!(t.status(at(b, 10_000)).0, Section::Idle);
}

#[test]
fn stat_001_cpu_is_averaged_over_the_last_ten_seconds_only() {
    let b = Instant::now();
    let mut t = Tracker::new();
    // A burst of 5 s of CPU at the start, then nothing for 20 s.
    t.cpu(Duration::ZERO, b);
    t.cpu(Duration::from_secs(5), at(b, 5_000));
    for s in 6..=25 {
        t.cpu(Duration::from_secs(5), at(b, s * 1_000));
    }
    assert_eq!(t.status(at(b, 25_000)).0, Section::Idle);
    // And within the window it counts.
    assert_eq!(t.status(at(b, 5_000)).0, Section::Working);
}

#[test]
fn stat_001_a_single_cpu_sample_is_not_a_rate() {
    let b = Instant::now();
    let mut t = Tracker::new();
    t.cpu(Duration::from_secs(100), b);
    assert_eq!(t.status(b).0, Section::Idle);
}

#[test]
fn stat_001_an_open_prompt_is_attention_even_while_working() {
    let b = Instant::now();
    let mut t = Tracker::new();
    t.request(b);
    t.set_prompts(&[7]);
    assert_eq!(t.status(b).0, Section::Attention);
    assert_eq!(ids(&t), vec!["prompt:7".to_string()]);
    t.set_prompts(&[]);
    assert_eq!(t.status(b).0, Section::Working);
    assert_eq!(ids(&t), Vec::<String>::new());
}

#[test]
fn stat_001_every_open_prompt_is_an_item_oldest_first() {
    let mut t = Tracker::new();
    t.set_prompts(&[3, 9, 4]);
    assert_eq!(ids(&t), vec!["prompt:3", "prompt:9", "prompt:4"]);
}

#[test]
fn stat_001_an_unresolved_guard_item_is_attention() {
    let b = Instant::now();
    let mut t = Tracker::new();
    t.set_guard(&[1, 2]);
    assert_eq!(t.status(b).0, Section::Attention);
    assert_eq!(ids(&t), vec!["guard:1", "guard:2"]);
    t.set_guard(&[]);
    assert_eq!(t.status(b).0, Section::Idle);
}

#[test]
fn stat_001_an_active_flood_guard_is_attention() {
    let b = Instant::now();
    let mut t = Tracker::new();
    t.set_flood(true);
    assert_eq!(t.status(b).0, Section::Attention);
    assert_eq!(ids(&t), vec!["flood"]);
    t.set_flood(false);
    assert_eq!(t.status(b).0, Section::Idle);
}

#[test]
fn stat_001_items_keep_the_order_they_arose_in() {
    let b = Instant::now();
    let mut t = Tracker::new();
    t.set_flood(true);
    t.set_guard(&[5]);
    for i in 0..3 {
        t.denial(DenialKey::Host("x.example".into()), at(b, i));
    }
    t.set_prompts(&[2]);
    assert_eq!(
        ids(&t),
        vec!["flood", "guard:5", "burst:host:x.example", "prompt:2"]
    );
}

// ---------------------------------------------------------------------------------------------
// DASH-PR-013 (status side): a degraded log

// @spec DASH-PR-013
#[test]
fn pr_013_a_degraded_log_is_attention_with_its_detail() {
    let b = Instant::now();
    let mut t = Tracker::new();
    t.model_start(1, b);
    t.set_degraded(true);
    assert_eq!(
        t.status(b),
        (Section::Attention, "audit log failing".into())
    );
    assert_eq!(ids(&t), vec!["degraded"]);
}

// ---------------------------------------------------------------------------------------------
// DASH-STAT-002 / -003: model requests and the detail

// @spec DASH-STAT-002
#[test]
fn stat_002_a_model_request_in_flight_is_working_however_long_it_takes() {
    let b = Instant::now();
    let mut t = Tracker::new();
    t.model_start(1, b);
    assert_eq!(
        t.status(at(b, 600_000)),
        (Section::Working, "thinking".into())
    );
}

#[test]
fn stat_002_after_the_response_ends_it_counts_as_a_request() {
    let b = Instant::now();
    let mut t = Tracker::new();
    t.model_start(1, b);
    t.model_end(1, at(b, 30_000));
    assert_eq!(t.status(at(b, 39_900)), (Section::Working, String::new()));
    assert_eq!(t.status(at(b, 40_100)), (Section::Idle, String::new()));
}

#[test]
fn stat_002_overlapping_model_requests_end_independently() {
    let b = Instant::now();
    let mut t = Tracker::new();
    t.model_start(1, b);
    t.model_start(2, at(b, 1));
    t.model_end(1, at(b, 2));
    assert_eq!(t.status(at(b, 60_000)).1, "thinking");
    t.model_end(2, at(b, 60_000));
    assert_eq!(t.status(at(b, 60_001)).1, "");
}

#[test]
fn stat_002_an_unknown_end_is_ignored() {
    let b = Instant::now();
    let mut t = Tracker::new();
    t.model_start(1, b);
    t.model_end(99, b);
    assert_eq!(t.status(at(b, 20_000)).1, "thinking");
}

// @spec DASH-STAT-003
#[test]
fn stat_003_shows_the_newest_command_started_after_the_last_model_request() {
    let b = Instant::now();
    let mut t = Tracker::new();
    t.model_start(1, b);
    t.model_end(1, at(b, 3_000));
    t.process_started(10, "zsh", at(b, 4_000));
    t.process_started(11, "cargo", at(b, 5_000));
    assert_eq!(
        t.status(at(b, 135_000)),
        (Section::Idle, "running: cargo (2m10s)".into())
    );
}

#[test]
fn stat_003_ignores_processes_older_than_the_last_model_request() {
    let b = Instant::now();
    let mut t = Tracker::new();
    t.process_started(5, "mcp-server", b);
    t.model_start(1, at(b, 1_000));
    t.model_end(1, at(b, 2_000));
    assert_eq!(t.status(at(b, 30_000)).1, "");
}

#[test]
fn stat_003_falls_back_to_the_next_newest_when_one_exits() {
    let b = Instant::now();
    let mut t = Tracker::new();
    t.model_start(1, b);
    t.model_end(1, at(b, 1));
    t.process_started(10, "make", at(b, 2_000));
    t.process_started(11, "cc", at(b, 3_000));
    t.process_exited(11);
    assert_eq!(t.status(at(b, 47_000)).1, "running: make (45s)");
    t.process_exited(10);
    assert_eq!(t.status(at(b, 47_000)).1, "");
}

#[test]
fn stat_003_thinking_wins_over_a_running_command() {
    let b = Instant::now();
    let mut t = Tracker::new();
    t.model_start(1, b);
    t.model_end(1, at(b, 1));
    t.process_started(10, "sleep", at(b, 2));
    t.model_start(2, at(b, 3));
    assert_eq!(t.status(at(b, 10)).1, "thinking");
}

#[test]
fn stat_003_a_new_model_request_hides_commands_started_before_it() {
    let b = Instant::now();
    let mut t = Tracker::new();
    t.model_start(1, b);
    t.model_end(1, at(b, 1));
    t.process_started(10, "sleep", at(b, 2));
    t.model_start(2, at(b, 3));
    t.model_end(2, at(b, 4));
    assert_eq!(t.status(at(b, 5)).1, "");
}

#[test]
fn stat_003_without_any_model_request_every_descendant_counts() {
    let b = Instant::now();
    let mut t = Tracker::new();
    t.process_started(10, "pytest", b);
    assert_eq!(t.status(at(b, 7_000)).1, "running: pytest (7s)");
}

#[test]
fn stat_003_sanitizes_and_caps_the_process_name() {
    let b = Instant::now();
    let mut t = Tracker::new();
    t.process_started(10, "a\u{202e}b", b);
    assert_eq!(t.status(b).1, "running: a\\u{202e}b (0s)");
    let mut t = Tracker::new();
    let long = format!("{}{}", "x".repeat(30), "y".repeat(30));
    t.process_started(11, &long, b);
    let detail = t.status(b).1;
    let name = detail
        .strip_prefix("running: ")
        .and_then(|d| d.strip_suffix(" (0s)"))
        .expect("detail shape");
    assert_eq!(name.chars().count(), NAME_CAP);
    assert_eq!(name, format!("{}…{}", "x".repeat(20), "y".repeat(19)));
}

#[test]
fn stat_003_age_format() {
    let cases = [
        (0, "0s"),
        (45, "45s"),
        (59, "59s"),
        (60, "1m00s"),
        (130, "2m10s"),
        (3_599, "59m59s"),
        (3_600, "1h00m"),
        (3_900, "1h05m"),
        (360_000, "100h00m"),
    ];
    for (s, want) in cases {
        assert_eq!(fmt_age(Duration::from_secs(s)), want, "{s} s");
    }
    assert_eq!(fmt_age(Duration::from_millis(59_999)), "59s");
}

// ---------------------------------------------------------------------------------------------
// DASH-STAT-005: bursts

// @spec DASH-STAT-005
#[test]
fn stat_005_three_denials_of_one_host_within_a_minute_is_a_burst() {
    let b = Instant::now();
    let mut t = Tracker::new();
    for ms in [0, 20_000, 59_000] {
        t.denial(DenialKey::Host("example.org".into()), at(b, ms));
    }
    assert_eq!(ids(&t), vec!["burst:host:example.org"]);
    assert_eq!(t.status(at(b, 59_000)).0, Section::Attention);
}

#[test]
fn stat_005_two_denials_are_not_a_burst() {
    let b = Instant::now();
    let mut t = Tracker::new();
    for ms in [0, 1] {
        t.denial(DenialKey::Host("example.org".into()), at(b, ms));
    }
    assert_eq!(ids(&t), Vec::<String>::new());
}

#[test]
fn stat_005_denials_spread_over_more_than_a_minute_are_not_a_burst() {
    let b = Instant::now();
    let mut t = Tracker::new();
    // longrun's pattern: one denial every 30 s.
    for ms in [0, 30_000, 61_000, 91_500] {
        t.denial(DenialKey::Host("example.org".into()), at(b, ms));
    }
    assert_eq!(ids(&t), Vec::<String>::new());
}

#[test]
fn stat_005_different_keys_do_not_add_up() {
    let b = Instant::now();
    let mut t = Tracker::new();
    t.denial(DenialKey::Host("a.example".into()), b);
    t.denial(DenialKey::Host("a.example".into()), b);
    t.denial(DenialKey::Host("b.example".into()), b);
    t.denial(DenialKey::Rule("a.example".into()), b);
    assert_eq!(ids(&t), Vec::<String>::new());
}

#[test]
fn stat_005_rule_bursts_are_keyed_by_rule() {
    let b = Instant::now();
    let mut t = Tracker::new();
    for _ in 0..3 {
        t.denial(DenialKey::Rule("github-gists".into()), b);
    }
    assert_eq!(ids(&t), vec!["burst:rule:github-gists"]);
}

#[test]
fn stat_005_a_burst_stays_until_acknowledged() {
    let b = Instant::now();
    let mut t = Tracker::new();
    for _ in 0..3 {
        t.denial(DenialKey::Host("x".into()), b);
    }
    assert_eq!(t.status(at(b, 3_600_000)).0, Section::Attention);
    assert!(t.ack("burst:host:x", at(b, 3_600_000)));
    assert_eq!(ids(&t), Vec::<String>::new());
    assert_eq!(t.status(at(b, 3_600_000)).0, Section::Idle);
}

#[test]
fn stat_005_after_an_ack_only_later_denials_count() {
    let b = Instant::now();
    let mut t = Tracker::new();
    for ms in [0, 1, 2, 3, 4] {
        t.denial(DenialKey::Host("x".into()), at(b, ms));
    }
    assert!(t.ack("burst:host:x", at(b, 5)));
    t.denial(DenialKey::Host("x".into()), at(b, 6));
    t.denial(DenialKey::Host("x".into()), at(b, 7));
    assert_eq!(ids(&t), Vec::<String>::new(), "two after the ack");
    t.denial(DenialKey::Host("x".into()), at(b, 8));
    assert_eq!(ids(&t), vec!["burst:host:x"], "three after the ack");
}

#[test]
fn stat_005_a_second_burst_of_one_key_is_one_item() {
    let b = Instant::now();
    let mut t = Tracker::new();
    for ms in 0..9 {
        t.denial(DenialKey::Host("x".into()), at(b, ms));
    }
    assert_eq!(ids(&t), vec!["burst:host:x"]);
}

#[test]
fn stat_005_acking_an_unknown_item_changes_nothing() {
    let b = Instant::now();
    let mut t = Tracker::new();
    for _ in 0..3 {
        t.denial(DenialKey::Host("x".into()), b);
    }
    assert!(!t.ack("burst:host:y", b));
    assert!(!t.ack("prompt:1", b));
    assert_eq!(ids(&t), vec!["burst:host:x"]);
}

#[test]
fn stat_005_constants() {
    assert_eq!(BURST_COUNT, 3);
    assert_eq!(BURST_WINDOW, Duration::from_secs(60));
    assert_eq!(WORKING_WINDOW, Duration::from_secs(10));
    assert_eq!(CPU_SHARE, 0.02);
}
