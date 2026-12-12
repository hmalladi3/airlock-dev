//! AUD-STORE (storage and retention), AUD-VERIFY, AUD-REPLAY and AUD-EXPORT.

mod common;

use std::fs::{self, File, OpenOptions};
use std::os::fd::AsRawFd;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use common::aud::*;
use sandbox_core::audit::export::{ExportError, ExportOptions, Format, export};
use sandbox_core::audit::local::LocalFileSink;
use sandbox_core::audit::replay::{Filter, escape_terminal, render};
use sandbox_core::audit::store::{
    ResolveError, Retention, check_sessions_dir, prune, resolve_session,
};
use sandbox_core::audit::verify::{
    VerifyError, VerifyStatus, exit_code, verify_bytes, verify_file,
};
use sandbox_core::audit::{AuditSink, SealedRecord};
use serde_json::{Value, json};
use ulid::Ulid;

const DAY: Duration = Duration::from_secs(86_400);

fn lock_ex_nb(f: &File) -> bool {
    // SAFETY: flock on a valid fd.
    unsafe { libc::flock(f.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) == 0 }
}

fn ulid_at(t: SystemTime, n: u128) -> String {
    Ulid::from_parts(
        t.duration_since(SystemTime::UNIX_EPOCH)
            .unwrap()
            .as_millis() as u64,
        n,
    )
    .to_string()
}

fn rec(seq: u64) -> SealedRecord {
    SealedRecord {
        seq,
        ty: "session.start".into(),
        line: b"{}".to_vec(),
        hash: [0; 32],
    }
}

// ------------------------------------------------------------------ AUD-STORE

// @spec AUD-STORE-001
#[test]
fn log_path_is_sessions_dir_slash_ulid_jsonl() {
    let (_t, dir) = sessions_dir();
    let id = Ulid::new().to_string();
    let mut s = LocalFileSink::new(&dir, &id);
    assert_eq!(s.path, dir.join(format!("{id}.jsonl")));
    s.open(&rec(0)).unwrap();
    assert!(dir.join(format!("{id}.jsonl")).is_file());
}

// @spec AUD-STORE-002
#[test]
fn sessions_dir_must_be_private_owned_and_real() {
    let (t, dir) = sessions_dir();
    check_sessions_dir(&dir).unwrap();
    for m in [0o755, 0o750, 0o701, 0o710, 0o600, 0o707] {
        fs::set_permissions(&dir, fs::Permissions::from_mode(m)).unwrap();
        assert!(check_sessions_dir(&dir).is_err(), "mode {m:o} accepted");
    }
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o700)).unwrap();
    let link = t.path().join("link");
    symlink(&dir, &link).unwrap();
    assert!(check_sessions_dir(&link).is_err(), "symlink accepted");
    let file = t.path().join("file");
    fs::write(&file, "").unwrap();
    fs::set_permissions(&file, fs::Permissions::from_mode(0o700)).unwrap();
    assert!(check_sessions_dir(&file).is_err(), "regular file accepted");
    // Owned by root, not by us.
    assert!(check_sessions_dir(Path::new("/")).is_err());
    let e = check_sessions_dir(&link).unwrap_err();
    assert!(
        e.message.contains("integrity_check_failed"),
        "{}",
        e.message
    );
}

// @spec AUD-STORE-003
#[test]
fn log_created_exclusively_0600_without_following_symlinks() {
    let (_t, dir) = sessions_dir();
    let mut s = LocalFileSink::new(&dir, "A");
    s.open(&rec(0)).unwrap();
    assert_eq!(
        fs::metadata(&s.path).unwrap().permissions().mode() & 0o777,
        0o600
    );

    // Exists already: refuse, and leave it alone.
    fs::write(dir.join("B.jsonl"), "precious").unwrap();
    assert!(LocalFileSink::new(&dir, "B").open(&rec(0)).is_err());
    assert_eq!(fs::read_to_string(dir.join("B.jsonl")).unwrap(), "precious");

    // Dangling symlink planted at the path: refuse, and create nothing at the target.
    let target = dir.parent().unwrap().join("planted");
    symlink(&target, dir.join("C.jsonl")).unwrap();
    assert!(LocalFileSink::new(&dir, "C").open(&rec(0)).is_err());
    assert!(!target.exists());
}

// @spec AUD-STORE-004
#[test]
fn running_session_holds_exclusive_lock_until_close() {
    let (_t, dir) = sessions_dir();
    let mut s = LocalFileSink::new(&dir, "L");
    s.open(&rec(0)).unwrap();
    let other = File::open(&s.path).unwrap();
    assert!(!lock_ex_nb(&other), "lock not held while running");
    s.close(&rec(1)).unwrap();
    drop(s);
    assert!(lock_ex_nb(&other), "lock still held after close");
}

fn touch_session(dir: &Path, id: &str, bytes: usize) -> PathBuf {
    let p = dir.join(format!("{id}.jsonl"));
    fs::write(&p, vec![b'x'; bytes]).unwrap();
    p
}

// @spec AUD-STORE-005
#[test]
fn unique_prefixes_and_last() {
    let (_t, dir) = sessions_dir();
    let now = SystemTime::now();
    let old = ulid_at(now - DAY, 1);
    let new = ulid_at(now, 2);
    let a = touch_session(&dir, &old, 1);
    let b = touch_session(&dir, &new, 1);
    assert_eq!(resolve_session(&dir, &old).unwrap(), a, "full id");
    assert_eq!(
        resolve_session(&dir, &old[..20]).unwrap(),
        a,
        "unique prefix"
    );
    assert_eq!(
        resolve_session(&dir, &old.to_lowercase()[..20]).unwrap(),
        a,
        "ULIDs are case-insensitive"
    );
    assert_eq!(resolve_session(&dir, "last").unwrap(), b);
    // Both share the leading timestamp characters only partly; the first char is shared.
    assert!(
        matches!(resolve_session(&dir, &old[..1]), Err(ResolveError::Ambiguous(v)) if v.len() == 2)
    );
    assert_eq!(resolve_session(&dir, "ZZZZ"), Err(ResolveError::NotFound));
    assert!(
        resolve_session(&dir, "").is_err(),
        "an empty query must not select a session"
    );
    assert!(
        resolve_session(&dir, "index").is_err(),
        "non-session files are not sessions"
    );
}

// @spec AUD-STORE-005, AUD-STORE-007
#[test]
fn last_is_by_ulid_time_not_mtime_or_name_of_index_files() {
    let (_t, dir) = sessions_dir();
    let now = SystemTime::now();
    let newer = ulid_at(now, 1);
    let older = ulid_at(now - DAY, 2);
    touch_session(&dir, &newer, 1);
    let o = touch_session(&dir, &older, 1);
    // Make the older log the most recently modified.
    let f = OpenOptions::new().append(true).open(&o).unwrap();
    f.set_modified(now + DAY).unwrap();
    fs::write(dir.join("index.jsonl"), "").unwrap();
    fs::write(dir.join(".prune.lock"), "").unwrap();
    assert_eq!(
        resolve_session(&dir, "last").unwrap(),
        dir.join(format!("{newer}.jsonl"))
    );
}

// @spec AUD-STORE-006
#[test]
fn prune_by_age_respecting_floors() {
    let (_t, dir) = sessions_dir();
    let now = SystemTime::now();
    // 25 sessions: 22 are 40 days old, 3 are recent.
    let old: Vec<String> = (0..22)
        .map(|i| ulid_at(now - DAY * 40 - Duration::from_secs(i), i as u128))
        .collect();
    let recent: Vec<String> = (0..3)
        .map(|i| ulid_at(now - Duration::from_secs(60 * i), 100 + i as u128))
        .collect();
    for id in old.iter().chain(&recent) {
        touch_session(&dir, id, 10);
    }
    let deleted = prune(&dir, now, Retention::defaults()).unwrap();
    // Keep the newest 20: the 3 recent plus the 17 newest of the old ones; delete 5.
    assert_eq!(deleted.len(), 5, "{deleted:?}");
    let mut old_sorted = old.clone();
    old_sorted.sort();
    for id in &old_sorted[..5] {
        assert!(deleted.contains(id), "oldest {id} should be pruned");
        assert!(!dir.join(format!("{id}.jsonl")).exists());
    }
    for id in old_sorted[5..].iter().chain(&recent) {
        assert!(
            dir.join(format!("{id}.jsonl")).exists(),
            "{id} pruned below the 20-session floor"
        );
    }
}

// @spec AUD-STORE-006
#[test]
fn prune_by_size_oldest_first_but_never_young_or_newest_20() {
    let (_t, dir) = sessions_dir();
    let now = SystemTime::now();
    let mut r = Retention::defaults();
    r.max_bytes = 1000;
    // 30 sessions of 100 bytes: ages 10..39 days (all past 7 days, none past 30 days for the first 20).
    let ids: Vec<String> = (0..30)
        .map(|i| ulid_at(now - DAY * (10 + i as u32), i as u128))
        .collect();
    for id in &ids {
        touch_session(&dir, id, 100);
    }
    let deleted = prune(&dir, now, r).unwrap();
    // Newest 20 (ages 10..29) are kept regardless of size; the other 10 are over 30 days or oldest.
    assert_eq!(deleted.len(), 10);
    for id in &ids[..20] {
        assert!(dir.join(format!("{id}.jsonl")).exists());
    }

    // Young sessions are never deleted even when over size.
    let (_t2, dir2) = sessions_dir();
    let young: Vec<String> = (0..25)
        .map(|i| ulid_at(now - Duration::from_secs(3600 * i), i as u128))
        .collect();
    for id in &young {
        touch_session(&dir2, id, 100);
    }
    assert!(
        prune(&dir2, now, r).unwrap().is_empty(),
        "sessions younger than 7 days were pruned"
    );
}

// @spec AUD-STORE-006
#[test]
fn prune_ignores_non_session_files() {
    let (_t, dir) = sessions_dir();
    let now = SystemTime::now();
    for i in 0..25 {
        touch_session(&dir, &ulid_at(now - DAY * 60, i), 1);
    }
    fs::write(dir.join("index.jsonl"), "keep").unwrap();
    fs::write(dir.join("notes.txt"), "keep").unwrap();
    prune(&dir, now, Retention::defaults()).unwrap();
    assert!(dir.join("index.jsonl").exists() && dir.join("notes.txt").exists());
}

// @spec AUD-STORE-007
#[test]
fn age_from_ulid_not_mtime() {
    let (_t, dir) = sessions_dir();
    let now = SystemTime::now();
    let ids: Vec<String> = (0..25).map(|i| ulid_at(now - DAY * 60, i)).collect();
    for id in &ids {
        let p = touch_session(&dir, id, 1);
        // The agent "freshens" mtime; age must still come from the ULID.
        OpenOptions::new()
            .append(true)
            .open(&p)
            .unwrap()
            .set_modified(now)
            .unwrap();
    }
    assert_eq!(prune(&dir, now, Retention::defaults()).unwrap().len(), 5);

    // And a recent ULID with an ancient mtime is kept.
    let (_t2, dir2) = sessions_dir();
    let ids: Vec<String> = (0..25)
        .map(|i| ulid_at(now - Duration::from_secs(i), i as u128))
        .collect();
    for id in &ids {
        let p = touch_session(&dir2, id, 1);
        OpenOptions::new()
            .append(true)
            .open(&p)
            .unwrap()
            .set_modified(now - DAY * 365)
            .unwrap();
    }
    assert!(prune(&dir2, now, Retention::defaults()).unwrap().is_empty());
}

// @spec AUD-STORE-008
#[test]
fn prune_skips_logs_locked_by_running_sessions_and_takes_prune_lock() {
    let (_t, dir) = sessions_dir();
    let now = SystemTime::now();
    let ids: Vec<String> = (0..25)
        .map(|i| ulid_at(now - DAY * 60 - Duration::from_secs(i), i as u128))
        .collect();
    for id in &ids {
        touch_session(&dir, id, 1);
    }
    let mut sorted = ids.clone();
    sorted.sort();
    let live = File::open(dir.join(format!("{}.jsonl", sorted[0]))).unwrap();
    assert!(lock_ex_nb(&live));
    let deleted = prune(&dir, now, Retention::defaults()).unwrap();
    assert!(!deleted.contains(&sorted[0]), "locked log was pruned");
    assert!(dir.join(format!("{}.jsonl", sorted[0])).exists());
    assert!(dir.join(".prune.lock").exists(), "prune lock file not used");
}

// @spec AUD-STORE-008
#[test]
fn prune_does_nothing_while_another_prune_holds_the_lock() {
    let (_t, dir) = sessions_dir();
    let now = SystemTime::now();
    for i in 0..25 {
        touch_session(&dir, &ulid_at(now - DAY * 60, i), 1);
    }
    let lock = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(dir.join(".prune.lock"))
        .unwrap();
    assert!(lock_ex_nb(&lock));
    // While another process prunes, this one must not delete anything.
    let deleted = prune(&dir, now, Retention::defaults()).unwrap();
    assert!(deleted.is_empty(), "pruned without holding the prune lock");
    drop(lock);
    assert_eq!(prune(&dir, now, Retention::defaults()).unwrap().len(), 5);
}

// @spec AUD-STORE-006, AUD-STORE-009
#[test]
fn retention_defaults_and_config_floors() {
    let d = Retention::defaults();
    assert_eq!(
        (d.max_age_days, d.keep_newest, d.max_bytes),
        (30, 20, 1 << 30)
    );
    let r = Retention::from_config(Some(90), Some(50), Some(5 << 30));
    assert_eq!(
        (r.max_age_days, r.keep_newest, r.max_bytes),
        (90, 50, 5 << 30)
    );
    let r = Retention::from_config(Some(1), Some(3), Some(1));
    assert_eq!(
        (r.max_age_days, r.keep_newest),
        (7, 20),
        "floor is 7 days / 20 sessions"
    );
    assert_eq!(r.max_bytes, 1);
    let r = Retention::from_config(None, None, None);
    assert_eq!(r, d);
}

// @spec AUD-STORE-009
#[test]
fn raised_floor_is_honored_by_prune() {
    let (_t, dir) = sessions_dir();
    let now = SystemTime::now();
    for i in 0..40 {
        touch_session(&dir, &ulid_at(now - DAY * 60, i), 1);
    }
    let deleted = prune(&dir, now, Retention::from_config(None, Some(35), None)).unwrap();
    assert_eq!(deleted.len(), 5);
}

// ------------------------------------------------------------------ AUD-VERIFY

fn status(log: &[u8]) -> VerifyStatus {
    verify_bytes(log).unwrap_or_else(|e| panic!("verify error: {}", e.message))
}

fn line_vec(log: &[u8]) -> Vec<Vec<u8>> {
    log.split(|b| *b == b'\n')
        .filter(|l| !l.is_empty())
        .map(|l| l.to_vec())
        .collect()
}

fn join(lines: &[Vec<u8>]) -> Vec<u8> {
    lines
        .iter()
        .flat_map(|l| l.iter().copied().chain(*b"\n"))
        .collect()
}

/// Rewrite record `i` with `f`, keeping its stored hash (so the chain breaks there).
fn tamper(log: &[u8], i: usize, f: impl Fn(&mut Value)) -> Vec<u8> {
    let mut ls = line_vec(log);
    let mut v: Value = serde_json::from_slice(&ls[i]).unwrap();
    f(&mut v);
    ls[i] = jcs(&v).into_bytes();
    join(&ls)
}

// @spec AUD-VERIFY-001
#[test]
fn intact_and_sealed() {
    assert_eq!(status(&sealed_log()), VerifyStatus::IntactSealed);
    assert_eq!(exit_code(&Ok(VerifyStatus::IntactSealed)), 0);
}

// @spec AUD-VERIFY-001
#[test]
fn every_kind_of_tampering_is_broken_at_the_right_seq() {
    let log = sealed_log();
    let cases: Vec<(&str, Vec<u8>, u64)> = vec![
        (
            "edit data",
            tamper(&log, 1, |v| v["data"]["host"] = json!("evil.example")),
            1,
        ),
        (
            "edit type",
            tamper(&log, 2, |v| v["type"] = json!("dns.resolve")),
            2,
        ),
        (
            "edit ts",
            tamper(&log, 2, |v| {
                v["ts"] = json!("2030-01-01T00:00:00.000000000Z")
            }),
            2,
        ),
        (
            "edit hash",
            tamper(&log, 1, |v| v["hash"] = json!("00".repeat(32))),
            1,
        ),
        (
            "edit header",
            tamper(&log, 0, |v| v["data"]["session_id"] = json!("x")),
            0,
        ),
        ("edit seq", tamper(&log, 2, |v| v["seq"] = json!("7")), 2),
        (
            "delete middle",
            {
                let mut l = line_vec(&log);
                l.remove(1);
                join(&l)
            },
            1,
        ),
        (
            "swap",
            {
                let mut l = line_vec(&log);
                l.swap(1, 2);
                join(&l)
            },
            1,
        ),
        (
            "duplicate",
            {
                let mut l = line_vec(&log);
                let d = l[1].clone();
                l.insert(2, d);
                join(&l)
            },
            2,
        ),
        (
            "blank line",
            {
                let mut l = line_vec(&log);
                let mut j = join(&l[..2]);
                j.push(b'\n');
                j.extend(join(&l.split_off(2)));
                j
            },
            2,
        ),
    ];
    for (name, bad, seq) in cases {
        assert_eq!(status(&bad), VerifyStatus::Broken { seq }, "{name}");
        assert_eq!(exit_code(&Ok(VerifyStatus::Broken { seq })), 1);
    }
}

// @spec AUD-VERIFY-001
#[test]
fn records_after_the_seal_break_the_log() {
    let full = build_log(&[
        ("session.start", json!({})),
        ("session.end", json!({})),
        ("net.request", json!({"host": "late.example"})),
    ]);
    assert_eq!(status(&full), VerifyStatus::Broken { seq: 2 });
}

// @spec AUD-VERIFY-001
#[test]
fn splicing_across_sessions_breaks() {
    let a = line_vec(&sealed_log());
    let b = line_vec(&build_log(&[
        ("session.start", json!({"other": true})),
        ("net.request", json!({"x": 1})),
        ("session.end", json!({})),
    ]));
    // Same nonce in helper, so splice the header of b onto the rest of a.
    let spliced = join(&[b[0].clone(), a[1].clone(), a[2].clone(), a[3].clone()]);
    assert_eq!(status(&spliced), VerifyStatus::Broken { seq: 1 });
}

// @spec AUD-VERIFY-001, AUD-VERIFY-002
#[test]
fn unsealed_and_partial_lines() {
    let ls = line_vec(&sealed_log());
    let unsealed = join(&ls[..3]);
    assert_eq!(status(&unsealed), VerifyStatus::Unsealed);
    assert_eq!(exit_code(&Ok(VerifyStatus::Unsealed)), 2);

    let mut partial = join(&ls[..3]);
    partial.extend_from_slice(&ls[3][..ls[3].len() / 2]);
    assert_eq!(
        status(&partial),
        VerifyStatus::Unsealed,
        "partial final line"
    );

    let mut no_newline = join(&ls);
    no_newline.pop();
    assert_eq!(
        status(&no_newline),
        VerifyStatus::Unsealed,
        "seal without its newline is a partial line"
    );

    assert_eq!(
        status(&join(&ls[..1])),
        VerifyStatus::Unsealed,
        "header only"
    );
}

// @spec AUD-VERIFY-002
#[test]
fn broken_takes_precedence_over_unsealed() {
    let ls = line_vec(&tamper(&sealed_log(), 1, |v| {
        v["data"]["host"] = json!("x")
    }));
    assert_eq!(status(&join(&ls[..3])), VerifyStatus::Broken { seq: 1 });
    let mut partial = join(&ls[..3]);
    partial.extend_from_slice(b"{\"v\":1,\"se");
    assert_eq!(status(&partial), VerifyStatus::Broken { seq: 1 });
}

// @spec AUD-VERIFY-003
#[test]
fn duplicate_keys_and_non_canonical_lines_are_broken() {
    let ls = line_vec(&sealed_log());
    let l1 = String::from_utf8(ls[1].clone()).unwrap();
    let variants = [
        (
            "duplicate key",
            l1.replacen(
                "{\"data\":",
                "{\"data\":{\"host\":\"evil.example\"},\"data\":",
                1,
            ),
        ),
        ("space after colon", l1.replacen("\"v\":1", "\"v\": 1", 1)),
        ("escaped slash", {
            let mut v: Value = serde_json::from_str(&l1).unwrap();
            v["data"]["host"] = json!("a/b");
            jcs(&v).replace("a/b", "a\\/b")
        }),
        ("reordered keys", {
            let v: Value = serde_json::from_str(&l1).unwrap();
            let o = v.as_object().unwrap();
            let mut keys: Vec<_> = o.keys().collect();
            keys.reverse();
            format!(
                "{{{}}}",
                keys.iter()
                    .map(|k| format!("{}:{}", jcs(&json!(k)), jcs(&o[*k])))
                    .collect::<Vec<_>>()
                    .join(",")
            )
        }),
        ("number as float", l1.replacen("\"v\":1", "\"v\":1.0", 1)),
        (
            "unicode escape for plain char",
            l1.replacen("github.com", "github\\u002ecom", 1),
        ),
        ("trailing whitespace", format!("{l1} ")),
        ("CRLF", format!("{l1}\r")),
    ];
    for (name, line) in variants {
        assert_ne!(line.as_bytes(), &ls[1][..], "{name}: variant identical");
        let log = join(&[
            ls[0].clone(),
            line.into_bytes(),
            ls[2].clone(),
            ls[3].clone(),
        ]);
        assert_eq!(status(&log), VerifyStatus::Broken { seq: 1 }, "{name}");
    }
}

// @spec AUD-VERIFY-004
#[test]
fn payload_schema_is_not_checked() {
    let log = build_log(&[
        (
            "session.start",
            json!({"anything": [1, 2, {"nested": null}]}),
        ),
        ("future.event.v9", json!({"unknown": "fields", "n": 42})),
        ("session.end", json!(null)),
    ]);
    assert_eq!(status(&log), VerifyStatus::IntactSealed);
    // An unknown schema version, properly chained, still verifies.
    let v99 = build_log_v(
        &[
            ("session.start", json!({})),
            ("x.y", json!({})),
            ("session.end", json!({})),
        ],
        99,
    );
    assert_eq!(status(&v99), VerifyStatus::IntactSealed);
}

// @spec AUD-VERIFY-001
#[test]
fn in_progress_missing_and_unparseable() {
    let (_t, dir) = sessions_dir();
    let p = dir.join("x.jsonl");
    fs::write(&p, sealed_log()).unwrap();
    assert_eq!(verify_file(&p).unwrap(), VerifyStatus::IntactSealed);
    let holder = File::open(&p).unwrap();
    assert!(lock_ex_nb(&holder));
    assert_eq!(verify_file(&p).unwrap(), VerifyStatus::InProgress);
    assert_eq!(exit_code(&Ok(VerifyStatus::InProgress)), 3);
    drop(holder);

    let missing = verify_file(&dir.join("nope.jsonl"));
    assert!(missing.is_err());
    assert_eq!(exit_code(&missing), 4);
    assert_eq!(exit_code(&verify_file(&dir)), 4, "a directory");
    for bad in [&b""[..], b"\n", b"not json\n", b"[1,2]\n", b"{\"v\":1}\n"] {
        let r = verify_bytes(bad);
        assert!(
            r.is_err(),
            "{:?} should be an unparseable header",
            String::from_utf8_lossy(bad)
        );
        assert_eq!(exit_code(&r), 4);
    }
    assert_eq!(
        exit_code(&Err(VerifyError {
            message: "usage".into()
        })),
        4
    );
}

// ------------------------------------------------------------------ AUD-REPLAY

// @spec AUD-REPLAY-001
#[test]
fn replay_header_shows_status() {
    assert!(
        render(&sealed_log(), &Filter::default())
            .lines()
            .next()
            .unwrap()
            .contains("intact and sealed")
    );
    let ls = line_vec(&sealed_log());
    assert!(
        render(&join(&ls[..3]), &Filter::default())
            .lines()
            .next()
            .unwrap()
            .contains("unsealed")
    );
    let broken = tamper(&sealed_log(), 2, |v| v["data"]["dest"] = json!("x"));
    assert!(
        render(&broken, &Filter::default())
            .lines()
            .next()
            .unwrap()
            .contains("broken at seq 2")
    );
}

// @spec AUD-REPLAY-002
#[test]
fn records_after_break_marked_unverified_but_shown() {
    let broken = tamper(&sealed_log(), 1, |v| {
        v["data"]["host"] = json!("tampered.example")
    });
    let out = render(&broken, &Filter::default());
    let body: Vec<&str> = out
        .lines()
        .skip(1)
        .filter(|l| !l.trim().is_empty())
        .collect();
    let rec_lines: Vec<&&str> = body
        .iter()
        .filter(|l| l.contains("session.") || l.contains("net."))
        .collect();
    assert_eq!(rec_lines.len(), 4, "all records rendered:\n{out}");
    assert!(
        !rec_lines[0].contains("unverified"),
        "record before the break is verified:\n{out}"
    );
    for l in &rec_lines[1..] {
        assert!(
            l.contains("unverified"),
            "record after break not marked: {l}"
        );
    }
    assert!(out.contains("tampered.example"));
}

// @spec AUD-REPLAY-003
#[test]
fn filters() {
    let log = build_log(&[
        ("session.start", json!({})),
        (
            "net.request",
            json!({"host": "allowed.example", "decision": "allow"}),
        ),
        (
            "net.connect",
            json!({"dest": "denied.example:22", "decision": "deny"}),
        ),
        (
            "gate.decision",
            json!({"outcome": "denied_noninteractive", "decision": "deny_noninteractive"}),
        ),
        (
            "dns.resolve",
            json!({"host": "dns.example", "decision": "allow"}),
        ),
        ("session.end", json!({})),
    ]);
    let only = |f: Filter| render(&log, &f);
    let t = only(Filter {
        types: vec!["net.request".into()],
        ..Default::default()
    });
    assert!(
        t.contains("allowed.example")
            && !t.contains("denied.example")
            && !t.contains("dns.example")
    );
    let t = only(Filter {
        types: vec!["net.request".into(), "dns.resolve".into()],
        ..Default::default()
    });
    assert!(
        t.contains("allowed.example") && t.contains("dns.example") && !t.contains("denied.example")
    );
    let d = only(Filter {
        denied_only: true,
        ..Default::default()
    });
    assert!(d.contains("denied.example") && d.contains("denied_noninteractive"));
    assert!(!d.contains("allowed.example") && !d.contains("dns.example"));
    // All records in the helper share one ts; a later --since excludes them, an earlier one keeps them.
    let base = SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000);
    let none = only(Filter {
        since: Some(base + DAY),
        ..Default::default()
    });
    assert!(!none.contains("allowed.example"));
    let all = only(Filter {
        since: Some(base - DAY),
        ..Default::default()
    });
    assert!(all.contains("allowed.example"));
}

// @spec AUD-REPLAY-004
#[test]
fn terminal_escaping() {
    assert_eq!(
        escape_terminal("plain text, café 日本"),
        "plain text, café 日本"
    );
    let hostile = [
        '\u{1b}', '\u{7}', '\u{0}', '\u{8}', '\r', '\n', '\u{7f}', '\u{9b}', '\u{85}', '\u{202e}',
        '\u{202a}', '\u{2066}', '\u{2069}', '\u{200b}', '\u{200c}', '\u{200d}', '\u{2060}',
        '\u{feff}', '\u{200e}', '\u{200f}',
    ];
    for c in hostile {
        let out = escape_terminal(&format!("a{c}b"));
        assert!(!out.contains(c), "{:?} not escaped: {out:?}", c);
        assert!(
            out.starts_with('a') && out.ends_with('b') && out.len() > 3,
            "{c:?} -> {out:?}"
        );
    }
    // OSC 52 clipboard write and a CSI clear-screen can't survive.
    let out = escape_terminal("evil\u{1b}]52;c;ZWNobyBwd24=\u{7}\u{1b}[2J.example");
    assert!(!out.contains('\u{1b}') && !out.contains('\u{7}'));
}

// @spec AUD-REPLAY-004
#[test]
fn rendered_records_are_escaped() {
    let log = build_log(&[
        ("session.start", json!({})),
        (
            "net.request",
            json!({"host": "x\u{1b}[2J\u{202e}moc.live", "decision": "deny"}),
        ),
        ("session.end", json!({})),
    ]);
    let out = render(&log, &Filter::default());
    assert!(
        !out.contains('\u{1b}') && !out.contains('\u{202e}'),
        "{out:?}"
    );
}

// ------------------------------------------------------------------ AUD-EXPORT

fn opts() -> ExportOptions {
    ExportOptions {
        format: Format::Jsonl,
        redact_hosts: false,
        force: false,
        project_root: "/home/alice/work/repo".into(),
        home: "/home/alice".into(),
        username: "alice".into(),
        internal_domains: vec!["corp.example".into()],
    }
}

fn export_text(log: &[u8], o: &ExportOptions) -> String {
    String::from_utf8(export(log, o).unwrap()).unwrap()
}

fn rich_log() -> Vec<u8> {
    build_log(&[
        (
            "session.start",
            json!({"project_root": "/home/alice/work/repo", "argv": ["claude", "--token", "hunter2hunter2"]}),
        ),
        (
            "net.request",
            json!({"host": "github.com", "path": "/home/alice/work/repo2/x", "decision": "allow"}),
        ),
        (
            "net.request",
            json!({"host": "wiki.corp.example", "decision": "allow", "note": "user alice, not malice"}),
        ),
        (
            "net.connect",
            json!({"dest": "10.1.2.3:5432", "decision": "deny"}),
        ),
        (
            "net.connect",
            json!({"dest": "10.1.2.3:6379", "decision": "deny"}),
        ),
        (
            "net.connect",
            json!({"dest": "[fd12::1]:80", "decision": "deny"}),
        ),
        (
            "net.connect",
            json!({"dest": "169.254.10.10:80", "decision": "deny"}),
        ),
        (
            "net.connect",
            json!({"dest": "93.184.216.34:443", "decision": "allow"}),
        ),
        (
            "net.request",
            json!({"host": "buildbox", "decision": "deny"}),
        ),
        (
            "net.connect",
            json!({"dest": "/home/alice/.colima/docker.sock", "decision": "deny"}),
        ),
        (
            "net.request",
            json!({"host": "api.github.com", "path": "/x/ghp_AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA", "url": "https://u:p@h.example/?k=secretvalue"}),
        ),
        ("session.end", json!({"exit_code": "0"})),
    ])
}

// @spec AUD-EXPORT-001
#[test]
fn jsonl_by_default() {
    let out = export_text(&sealed_log(), &opts());
    for l in out.lines() {
        let v: Value = serde_json::from_str(l).expect("each line is JSON");
        assert_eq!(jcs(&v), l, "export lines are JCS");
    }
}

/// Whether every non-fence line of `md` that contains `needle` sits inside a fenced block,
/// following CommonMark fence rules (a closing fence uses the same char, at least as long).
fn inside_fences(md: &str, needle: &str) -> bool {
    let mut open: Option<(char, usize)> = None;
    for line in md.lines() {
        let t = line.trim_start();
        let fence = |c: char| t.chars().take_while(|x| *x == c).count();
        match open {
            None => {
                for c in ['`', '~'] {
                    if fence(c) >= 3 {
                        open = Some((c, fence(c)));
                    }
                }
                if open.is_none() && line.contains(needle) {
                    return false;
                }
            }
            Some((c, n)) => {
                if fence(c) >= n && t.trim_end().chars().all(|x| x == c) {
                    open = None;
                }
            }
        }
    }
    true
}

// @spec AUD-EXPORT-001
#[test]
fn markdown_keeps_all_content_in_fences_even_against_breakout() {
    let log = build_log(&[
        ("session.start", json!({})),
        (
            "net.request",
            json!({"host": "a.example", "note": "```\n# Injected heading\n![img](https://evil.example/x.png)\n````"}),
        ),
        (
            "net.request",
            json!({"host": "b.example", "note": "~~~\n[click](https://evil.example)"}),
        ),
        ("session.end", json!({})),
    ]);
    let md = export_text(
        &log,
        &ExportOptions {
            format: Format::Markdown,
            ..opts()
        },
    );
    for needle in ["Injected heading", "evil.example", "a.example", "b.example"] {
        assert!(md.contains(needle), "{needle} missing from export");
        assert!(
            inside_fences(&md, needle),
            "{needle} escaped the fences:\n{md}"
        );
    }
}

// @spec AUD-EXPORT-002
#[test]
fn default_path_and_user_redaction_on_boundaries() {
    let out = export_text(&rich_log(), &opts());
    assert!(out.contains("\"project_root\":\"{project}\""), "{out}");
    assert!(
        out.contains("~/work/repo2/x"),
        "sibling of the project must become ~/…, not {{project}}2: {out}"
    );
    assert!(!out.contains("{project}2"));
    assert!(out.contains("user <user>, not malice"), "{out}");
    assert!(!out.contains("/home/alice"));
    assert!(!out.contains("alice,"));
}

// @spec AUD-EXPORT-002
#[test]
fn username_as_path_component_and_word_only() {
    let log = build_log(&[
        (
            "session.start",
            json!({"a": "/srv/alice/data", "b": "alice.txt", "c": "alicex", "d": "x-alice", "e": "/srv/alicex/y"}),
        ),
        ("session.end", json!({})),
    ]);
    let out = export_text(&log, &opts());
    assert!(out.contains("/srv/<user>/data"));
    assert!(out.contains("\"<user>.txt\""));
    assert!(out.contains("\"alicex\""));
    assert!(out.contains("/srv/alicex/y"));
}

// @spec AUD-EXPORT-003
#[test]
fn redact_hosts_pseudonymizes_internal_names_only() {
    let o = ExportOptions {
        redact_hosts: true,
        ..opts()
    };
    let out = export_text(&rich_log(), &o);
    for gone in [
        "wiki.corp.example",
        "10.1.2.3",
        "fd12::1",
        "169.254.10.10",
        "buildbox",
        ".colima/docker.sock",
    ] {
        assert!(!out.contains(gone), "{gone} not redacted: {out}");
    }
    for kept in ["github.com", "93.184.216.34", "api.github.com"] {
        assert!(out.contains(kept), "public {kept} was redacted");
    }
    // The same internal address maps to the same pseudonym within an export.
    let v: Vec<Value> = out
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    let d4 = v[4]["data"]["dest"].as_str().unwrap().to_string();
    let d5 = v[5]["data"]["dest"].as_str().unwrap().to_string();
    assert!(d4.starts_with("ip-") && d5.starts_with("ip-"), "{d4} {d5}");
    assert_eq!(
        d4.split(':').next(),
        d5.split(':').next(),
        "same IP, same pseudonym"
    );
    assert!(v[3]["data"]["host"].as_str().unwrap().starts_with("host-"));
    // Without --redact-hosts, internal names stay.
    assert!(export_text(&rich_log(), &opts()).contains("wiki.corp.example"));
}

// @spec AUD-EXPORT-004
#[test]
fn export_rescrubs_patterns_and_structure() {
    let out = export_text(&rich_log(), &opts());
    assert!(!out.contains("ghp_AAAA"), "pattern detector not re-applied");
    assert!(!out.contains("hunter2hunter2"), "argv rule not re-applied");
    assert!(
        !out.contains("secretvalue") && !out.contains("u:p@"),
        "URL rules not re-applied"
    );
}

// @spec AUD-EXPORT-005
#[test]
fn bad_sources_refused_unless_forced() {
    let ls = line_vec(&sealed_log());
    let unsealed = join(&ls[..3]);
    let broken = tamper(&sealed_log(), 1, |v| v["data"]["host"] = json!("x"));
    for (name, log, label) in [
        ("unsealed", &unsealed, "unsealed"),
        ("broken", &broken, "broken"),
    ] {
        assert!(
            matches!(export(log, &opts()), Err(ExportError::SourceNotIntact(_))),
            "{name}"
        );
        let forced = export_text(
            log,
            &ExportOptions {
                force: true,
                ..opts()
            },
        );
        let head: Value = serde_json::from_str(forced.lines().next().unwrap()).unwrap();
        assert!(
            head["data"]["source_status"]
                .as_str()
                .unwrap()
                .contains(label),
            "{name}: {head}"
        );
        let md = export_text(
            log,
            &ExportOptions {
                force: true,
                format: Format::Markdown,
                ..opts()
            },
        );
        let top: String = md.lines().take(3).collect::<Vec<_>>().join("\n");
        assert!(
            top.to_lowercase().contains(label),
            "{name}: markdown top lacks status:\n{top}"
        );
    }
}

// @spec AUD-EXPORT-006
#[test]
fn export_has_its_own_verifiable_chain_and_references_source() {
    let src = sealed_log();
    let src_final =
        serde_json::from_slice::<Value>(line_vec(&src).last().unwrap()).unwrap()["hash"]
            .as_str()
            .unwrap()
            .to_string();
    let a = export(&src, &opts()).unwrap();
    let b = export(&src, &opts()).unwrap();
    assert_eq!(verify_bytes(&a).unwrap(), VerifyStatus::IntactSealed);
    let head: Value = serde_json::from_slice(&line_vec(&a)[0]).unwrap();
    assert_eq!(head["data"]["source_hash"], src_final);
    assert_eq!(head["data"]["source_status"], "intact and sealed");
    assert_ne!(
        head["prev"],
        hex::encode(NONCE),
        "export must use a new nonce"
    );
    let head_b: Value = serde_json::from_slice(&line_vec(&b)[0]).unwrap();
    assert_ne!(
        head["prev"], head_b["prev"],
        "each export gets a fresh nonce"
    );
}

// ================================================================== review round 2

use sandbox_core::audit::replay::{parse_since, render_file};

// @spec AUD-REPLAY-001
#[test]
fn replay_of_a_live_session_shows_in_progress_and_its_records() {
    let (_t, dir) = sessions_dir();
    let p = dir.join("live.jsonl");
    let ls = line_vec(&sealed_log());
    fs::write(&p, join(&ls[..3])).unwrap();
    let holder = File::open(&p).unwrap();
    assert!(lock_ex_nb(&holder));
    let out = render_file(&p, &Filter::default()).unwrap();
    assert!(out.lines().next().unwrap().contains("in progress"), "{out}");
    assert!(
        out.contains("github.com") && out.contains("10.0.0.5:5432"),
        "records written so far are shown:\n{out}"
    );
    assert!(
        !out.contains("unverified"),
        "an in-progress prefix that chains correctly is not unverified"
    );
    drop(holder);
    assert!(
        render_file(&p, &Filter::default())
            .unwrap()
            .lines()
            .next()
            .unwrap()
            .contains("unsealed")
    );
    fs::write(&p, sealed_log()).unwrap();
    assert!(
        render_file(&p, &Filter::default())
            .unwrap()
            .lines()
            .next()
            .unwrap()
            .contains("intact and sealed")
    );
    assert!(render_file(&dir.join("missing.jsonl"), &Filter::default()).is_err());
}

// @spec AUD-REPLAY-003
#[test]
fn since_accepts_rfc3339_and_relative_durations() {
    let now = SystemTime::UNIX_EPOCH + Duration::from_secs(1_800_000_000);
    let at = |s: u64, ns: u32| SystemTime::UNIX_EPOCH + Duration::new(s, ns);
    assert_eq!(
        parse_since("2023-11-14T22:13:20Z", now).unwrap(),
        at(1_700_000_000, 0)
    );
    assert_eq!(
        parse_since("2023-11-14T22:13:20.5Z", now).unwrap(),
        at(1_700_000_000, 500_000_000)
    );
    assert_eq!(
        parse_since("2023-11-14T22:13:20.000000001Z", now).unwrap(),
        at(1_700_000_000, 1)
    );
    assert_eq!(
        parse_since("2023-11-14T23:13:20+01:00", now).unwrap(),
        at(1_700_000_000, 0)
    );
    assert_eq!(
        parse_since("2023-11-14T21:43:20-00:30", now).unwrap(),
        at(1_700_000_000, 0)
    );
    assert_eq!(
        parse_since("2023-11-14t22:13:20z", now).unwrap(),
        at(1_700_000_000, 0),
        "RFC 3339 allows lowercase t/z"
    );
    assert_eq!(
        parse_since("90s", now).unwrap(),
        now - Duration::from_secs(90)
    );
    assert_eq!(
        parse_since("30m", now).unwrap(),
        now - Duration::from_secs(1800)
    );
    assert_eq!(
        parse_since("2h", now).unwrap(),
        now - Duration::from_secs(7200)
    );
    assert_eq!(parse_since("7d", now).unwrap(), now - DAY * 7);
    assert_eq!(parse_since("0s", now).unwrap(), now);
    for bad in [
        "",
        "5",
        "5w",
        "-5m",
        "+5m",
        "5 m",
        " 5m",
        "5m ",
        "m",
        "1.5h",
        "yesterday",
        "2023-13-01T00:00:00Z",
        "2023-02-30T00:00:00Z",
        "2023-11-14 22:13:20Z",
        "2023-11-14T22:13:20",
        "2023-11-14",
        "2023-11-14T25:00:00Z",
        "99999999999999999999d",
    ] {
        assert!(parse_since(bad, now).is_err(), "{bad:?} accepted");
    }
}

// @spec AUD-EXPORT-002
#[test]
fn project_under_home_is_replaced_before_home() {
    let log = build_log(&[
        (
            "session.start",
            json!({"project_root": "/home/alice/work/repo"}),
        ),
        (
            "net.request",
            json!({
                "a": "/home/alice/work/repo/src/main.rs",
                "b": "see /home/alice/work/repo/src/main.rs:12 and /home/alice/notes.txt",
                "c": "/home/alice",
                "d": "/home/alice/work/repository/x",
                "e": "/home/alicex/y",
                "f": "/home/alice/work/repo"
            }),
        ),
        ("session.end", json!({})),
    ]);
    let v: Vec<Value> = export_text(&log, &opts())
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    let d = &v.iter().find(|r| r["type"] == "net.request").unwrap()["data"];
    assert_eq!(d["a"], "{project}/src/main.rs");
    assert_eq!(d["b"], "see {project}/src/main.rs:12 and ~/notes.txt");
    assert_eq!(d["c"], "~");
    assert_eq!(
        d["d"], "~/work/repository/x",
        "a longer sibling name is not the project"
    );
    assert_eq!(
        d["e"], "/home/alicex/y",
        "home is matched on a component boundary only"
    );
    assert_eq!(d["f"], "{project}");
}

// @spec AUD-EXPORT-003
#[test]
fn pseudonyms_are_numbered_in_first_seen_order_per_kind() {
    let o = ExportOptions {
        redact_hosts: true,
        ..opts()
    };
    let v: Vec<Value> = export_text(&rich_log(), &o)
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    let data = |i: usize, k: &str| v[i]["data"][k].as_str().unwrap().to_string();
    // Index 0 is the export's own header, so rich_log record i is export record i + 1.
    // rich_log order: wiki.corp.example (host), 10.1.2.3 twice, fd12::1, 169.254.10.10, buildbox, socket path.
    assert_eq!(data(3, "host"), "host-1");
    assert_eq!(data(4, "dest"), "ip-1:5432");
    assert_eq!(data(5, "dest"), "ip-1:6379");
    assert_eq!(data(6, "dest"), "[ip-2]:80");
    assert_eq!(data(7, "dest"), "ip-3:80");
    assert_eq!(data(9, "host"), "host-2");
    assert_eq!(data(10, "dest"), "path-1");
    // Deterministic per export: a second export of the same log has the same contents (only the chain differs).
    let again: Vec<Value> = export_text(&rich_log(), &o)
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    let datas = |v: &[Value]| v.iter().map(|r| r["data"].clone()).collect::<Vec<_>>();
    assert_eq!(datas(&v), datas(&again));
}
