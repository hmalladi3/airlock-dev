# TODO

## In progress

- **Phase 7 start-up optimization (in progress, no spec changes):** macOS, `airlock run --non-interactive -- /usr/bin/true` whole session 35 → 10.7 ms added p50; agent spawned about 1.5 ms after `run` starts (was about 11 ms). Changes: the audit header is no longer full-synced at open (first sync ≥ 1 s later or at the seal; AUD-WR-005 bounds frequency only) and the sessions-dir sync is a plain `fsync` (AUD-WR-006; the log's next `F_FULLFSYNC` flushes the drive cache); token-pattern regexes compile only when a value contains a pattern's literal anchor (about 0.4 ms); the audit watchdog parks instead of sleeping and is unparked on stop (the seal waited up to 25 ms for it). What remains of the session is mostly the seal's required `F_FULLFSYNC` (about 5 ms here), so CLI-PERF-002 as written (whole session < 1.5 ms) stays failing until the measurement decision below. Remaining pre-spawn costs: policy resolution 0.3 ms, guard start 0.25 ms, writer start 0.2 ms, integrity 0.2 ms. **Linux:** whole session 30 → 18.6 ms (debug build, al-k515). The floor there is the guard's inotify teardown: closing an inotify instance that ever held a watch waits for an SRCU grace period, about 16 ms on 5.15, whether by `close` or at process exit, and removing the watches first doesn't help. The guard now keeps one inotify instance for its whole life (re-arming adds and removes watches instead of opening a new instance per change, which also removes a 16 ms stall from every re-arm on the watcher thread), but the final close remains. So on Linux too, a whole-session CLI-PERF-002 can't reach 1.5 ms without a GATE design change (e.g. arm the watch only after the session has run for some time and rely on the start-up rescan and the final sweep in between); measuring to `exec` avoids it. `gate_guard` `grd_006_009` failed once in about 16 macOS runs (old code 0/10, new 0/10 afterwards): an occasional timing flake
- **Start-up to the agent's `exec`, measured without instrumentation (macOS, thin-LTO release build):** a tiny agent that prints the wall clock as it starts execs **4.8 ms** later under `airlock run` than when launched directly. Where it goes, by wall-clock marks: loading the airlock binary about 1.0 ms over a trivial C binary (0.5 ms of it is Security.framework + CoreFoundation, needed by `rustls-platform-verifier` and the Keychain store); `main` → `run` 0.9 ms, almost all the first `getpwuid` (0.75–1.0 ms on macOS via opendirectoryd; POL LLD requires home from passwd, never `$HOME`, and CLI-RUN-002 forbids starting a thread to overlap it); `run` → spawn about 1.2 ms (policy merge 0.2, audit writer start 0.2, slot claim 0.1, the rest small; path canonicalization is already prefix-cached); forking the agent and its sandboxed `exec` about 1.5 ms, which is a second process launch that any wrapper pays (a direct launch of the same binary is about 1.3 ms here). **HLD question for you:** the bar "< 1.5 ms added (target 0.3–0.8 ms)" can't be met on macOS by any wrapper that launches the agent as a second process, even measured to `exec`, and the passwd lookup alone is half of it. Options: restate the bar as airlock's own work before spawn (now about 1.2 ms, the part airlock controls), or keep the bar for Linux only and publish the macOS number as measured. No code changed in this round
- **Release build time:** with `lto = "fat"` + `codegen-units = 1` (REL-BLD-003), the final link of `airlock` took about 20 min on this Mac under load. CI release jobs will be slow; consider a separate `profile.bench` (thin LTO) for `make bench` and local runs, keeping fat LTO for tagged releases
- **Batch 4 Phase 6 (CLI + REL) code complete, awaiting review** (decisions under *Waiting on the user*). CLI: every command implemented; `cli_session` 7/8 on macOS, al-k515 and al-k68 (CLI-PERF-002 open). REL: release/CI/nightly/CLA workflows, `install.sh`, Homebrew formula template, `cargo xtask` (spec-check, size-check, bench-check, compat, compat-report), compat scenarios, `make bench`, repository documents and README; `rel_checks` 5/5, `rel_install` 7/7, `rel_repo` 34/34. CLI 74/78 and REL 40/41 specs `[x]`
- Batch 3 Phase 6 code complete: CRED 43/43, GATE 59/59, EGR 77/80 [x]; awaiting review of the items under *Waiting on the user*

## Up next

- **EGR-MODE-002 test speed:** optional internal peek-timeout constructor for fast tests, keeping one integration test on the real 10 s default
- **Preset paths left out (CLI segment):** the `claude-code` preset's "npm global prefix" read and the `codex` preset's "codex install dir" read have no fixed path; the compiled-in presets omit them until the CLI defines how they are found
- **PSL coupling:** `crates/sandbox-core/data/psl-rules.txt` is the rule list of the pinned `psl`; `data/psl-version` records its version and `build.rs` fails the build if `Cargo.lock` links a different one. Bump all three together

- **Gate before Phase 5 EGR/CRED/CLI tests — still open:** github.com git smart-HTTP Bearer vs Basic (needs a real token); Claude Code custom-key approval keyed on key value (interactive); cursor-agent files and hosts (not installed); claude-code interactive-mode hosts. Settled 2026-12-10: codex root store, pip, httpx, cargo/libgit2, axios, rustls-native-certs, Keychain under Seatbelt, placeholder prefixes, `~/.claude.json` write method and `{}`, LibreSSL

- **Linux kernel checks — settled 2026-12-10** (Lima, 5.15 + 6.8): O_TRUNC truncation under ABI<3 confirmed (LNX-SC-010 required); stacked NEW_LISTENER refused by the kernel with EBUSY (LNX-SC-008 kept as defense in depth); CONFIG_PROC_CHILDREN on for Ubuntu (other distros via CI matrix; fallback exists). Lima VMs `al-k515` and `al-k68` are kept for Phase 5 Linux tests

- **Open obligations for Batch 4** (consumer LLD/spec must implement and cite):
  - POL-PROV-005 → CLI: detect preset hint from the wrapped command when no `airlock.toml` exists
  - D8 → CLI: own the "interactive" term (stdin && stdout TTY && !--non-interactive)
  - CRED → CLI: `airlock secret set <name>` (os-store format), `airlock secret reset-placeholders`; `airlock init` subscription-auth walkthrough (`claude setup-token` → `airlock secret set claude-oauth`) and agent credential-file warning
  - EGR → CLI: `airlock trust install|uninstall|refresh|rotate`
  - REL: compatibility matrix entries for proxy-ignoring clients (Node < 22.21 raw `http`, JVM), Keychain-only clients on intercepted hosts, ECH fallback
- **README/REL positioning (locked 2026-12-10, not yet written into `release.md`):** quote measured macOS Seatbelt timings (compile 3.7–5.6 ms, cached apply 14–23 µs, start-up target < 1.5 ms); stack auto-detection belongs only to `airlock init`, while `airlock run` detects only the agent command; OSS v1 claims stay limited to the `PolicyProvider`/`AuditSink` traits; publish no external comparison numbers about nono unless they are verified at release time
- **Pre-launch checklist — blocks only the first public tagged release (REL-SIGN-001/004), not Phase 5–7 work, which uses ad-hoc signing (REL-SIGN-006):**
  - claim the `airlock-sh` GitHub organization and create `airlock-sh/airlock` and `airlock-sh/homebrew-tap`
  - enroll `airlock-sh` in the Apple Developer Program ($99/yr) for Developer ID signing + notarization
  - check `airlock` / `airlock-cli` on crates.io and Homebrew; if `airlock` is taken, use crate `airlock-cli` with `[[bin]] name = "airlock"`
  - generate the release minisign key (CI secret + offline backup) and **replace the placeholder public key** (`RWRm7hZ0…`, random, no secret key exists) in `install.sh`, `README.md` and `SECURITY.md`
  - replace the placeholder Apple Team ID `AIRLOCKSH0` in `install.sh` (macOS codesign fallback requirement)
  - add the release secrets to the `release` environment: `APPLE_CERT_P12`, `APPLE_CERT_PASSWORD`, `APPLE_TEAM_ID`, `APPLE_NOTARY_KEY`/`_KEY_ID`/`_ISSUER`, `MINISIGN_KEY`, `MINISIGN_PASSWORD`, `TAP_TOKEN`; enable branch protection on `main`, private vulnerability reporting, and CLA Assistant
  - choose the reference benchmark hardware and fill the `TBD` cells in `docs/bench.md` (REL-BENCH-001 stays `[ ]` until then), then publish reference numbers in the README
  - have a lawyer look at `CLA.md`/`CCLA.md` (adapted from the ASF ICLA v2.2 / CCLA r190612, "the Project" = the maintainers)
  - none of the workflows has run on GitHub yet: expect a round of fixes on the first PR and the first tag (cross builds, `.dwp` paths, notarization of a bare Mach-O)

## Waiting on the user

- **Batch 4 Phase 6 decisions, for review:**
  - **macOS slot temp dir vs the protected state dir (cross-segment: MAC × POL):** MAC-SLOT-003 puts the agent's `TMPDIR` at `<state dir>/slots/<k>/tmp`, but POL-PROT-002 protects the state dir and POL-MERGE-004 rejects every grant beneath it, so every macOS session aborted. Applied: POL's resolver exempts exactly the session temp dir, only when it lies strictly inside the state dir, from the state dir's protection (no other deny entry, no other path); POL-MERGE-004 now states the exemption. Alternative: move the slot temp dir out of the state dir (MAC-SLOT-003, e.g. a per-user dir under `/private/tmp`), which needs squatting checks
  - **CLI-PERF-002 (1.5 ms) conflicts with AUD-WR-005/006 as measured:** the test times the whole session around `/usr/bin/true`, which includes the seal's `F_FULLFSYNC` (AUD-WR-005) and the sessions-dir fsync (AUD-WR-006): about 25 ms on this Mac by themselves. Measured now: 42 ms p50 total; the agent is spawned about 8 ms after start. Found and fixed on the way: guard shutdown waited out a 200 ms watcher poll (wake pipe added). Decide: measure start-up only up to the agent's `exec` (my recommendation; the seal is after the agent's work), or relax AUD durability at seal. Phase 7 then optimizes the pre-spawn path (writer start about 5 ms, sandbox preparation, policy resolution)
  - **`session.abort` reason `user_cancelled` added** (AUD-EVT-005, AUD LLD event table): CLI-RUN-007 cancels before spawn and needed a reason code
  - **Test corrections:** `cli_session`'s log helper counted AUD's `index.jsonl` as a session log (now skipped); `cli_session` sets umask 022 for its fixtures (Ubuntu's 002 made the config group-writable, which the integrity check rightly refuses); `cli_cmds` `grd_002` moves the old project dir aside instead of deleting it (ext4 reused its inode at once); `cli_cmds` `sec_002` checks `keychain_item(name, binary)` (a struct) in place of a `security add-generic-password` argv
  - **GATE-GRD-009 restore made atomic** (spec + LLD reworded, GATE segment): a hook with a file snapshot is no longer unlinked before the restored copy is renamed over it, so git never finds it missing. The old order made `gate_guard` `grd_006_009` flaky on Linux
  - **Read-only commands resolve with the session temp dir's placement** (`<state>/slots/0/tmp` on macOS, `/tmp/airlock-session` on Linux) rather than `/tmp`, which overlapped homes under `/tmp`
  - **One audit clock:** the session starts `audit::time::now_ns()` together with its wall-clock start and uses it for every record, as the proxy and GATE already did (records were out of order before)
  - **gnome-keyring installed in al-k515** (with `libsecret-tools`) for the Secret Service tests; the test skips when no provider is running or the keyring is locked
  - **Not wired yet:** `ttyname` fails inside the macOS sandbox (it enumerates `/dev`; MAC profile)
  - **REL choices:** the `[profile.release]` uses `split-debuginfo = "packed"` + `strip = "symbols"` so `.debug`/`.dSYM` ship separately; compat runs scenarios in-process from `cargo xtask compat` (no `compat/run.sh`); scenarios that need a server (git, npm, curl) run live only until local fixture servers exist; bench request latency reports `null` until `bench/latency.py` (TLS fixture client) exists; library crates are publishable with versioned path deps; README limitations kept under `### Security limitations` inside `## Threat model` so MAC-GAP-001 and REL-REPO-004 both hold; old clippy findings in test files fixed so CI's `-D warnings` passes

- **Batch 4 Phase 5 decisions (CLI + REL), for review:**
  - **CLI LLD base layer narrowed** (*Built-in base layer*): it now lists only what POL's `base_layer` holds. Platform base grants stay with LNX/MAC and built-in gate rules with GATE (`[builtin]`). This closes the cross-segment item from Batch 3
  - **`sessions` reads each log's `session.start` and `session.end`:** the audit index holds no project, command or exit code
  - **REL-INST-002 vs `publish = false`:** `cargo install airlock --locked` from crates.io needs `sandbox-core`, `egress`, `sandbox-linux` and `sandbox-macos` published too. Phase 6 would remove the `publish = false` added in Batch 3 and give every path dependency a version, which also keeps cargo-deny's wildcard check passing. Alternative: narrow REL-INST-002 to `cargo install --git`
  - **REL artefact paths the tests fix:**
    - `.github/workflows/{ci,nightly,release,cla}.yml`
    - `install.sh` at the repo root (published by Pages)
    - `packaging/homebrew/airlock.rb` (template the release workflow PRs to the tap)
    - `compat/scenarios.toml`: each scenario has `name`, `modes` (`fixture`/`live`); gate scenarios also carry `affects` (an LLD path) and `status`
    - `bench/run.sh` behind `make bench` / `make bench-check RELAX=N`
    - `docs/bench.md`, `docs/release-checklist.md`, `CLA.md` + `CCLA.md`, `demo/record.sh` + `demo/fake-agent.sh`, `about.toml` + `about.hbs`
    - an `xtask` crate run as `cargo xtask spec-check | size-check | bench-check | compat | compat-report`, which needs a `.cargo/config.toml` alias
  - **Release archive names:** `airlock-<target>.tar.gz`, with target `x86_64-unknown-linux-musl`, `aarch64-unknown-linux-musl` or `universal2-apple-darwin`. URLs are `releases/latest/download/…` or `releases/download/vX.Y.Z/…`
  - **Gate scenarios named:** `gate:github-git-auth`, `gate:claude-custom-key`, `gate:cursor-agent`, `gate:claude-interactive-hosts` (open), and `gate:landlock-otrunc`, `gate:stacked-listener`, `gate:proc-children` (Linux, already settled). The settled macOS client checks are not required as scenarios
  - **Session tests run sessions in a child copy of the test binary** (`--cli-session`) with an explicit environment snapshot and a temp home, so the production binary takes no test configuration (CLI-CMD-006). CLI-PERF-002 is measured the same way (session minus a direct `/usr/bin/true` from the same binary). It runs real sandboxes, so Linux results come from the Lima VMs
  - **Linux `secret set` needs a D-Bus Secret Service client.** The REL LLD requires pure Rust (no `libdbus`). Choice for Phase 6: `zbus` (larger, async internals) or a minimal hand-written D-Bus client for the four Secret Service calls. I lean towards the minimal client for start-up size

- **EGR implementation-time decisions, review requested:**
  - **HTTP/2 not bridged (EGR-TLS-003, EGR-TLS-006 left `[ ]`):** interception speaks HTTP/1.1 on both sides; `h2` is removed from the ALPN list passed upstream, so clients fall back to HTTP/1.1. The h2 header checks and `ENABLE_PUSH=0` settings exist as tested functions but aren't wired. Decide: bridge h2 (adds `tokio` + `h2`), or narrow the two specs to HTTP/1.1 for v1
  - **EGR-PERF-001 budget:** now 150 µs on Linux and 250 µs on macOS (spec, EGR LLD, PROC LLD's 1.5 ms sum, test). macOS measures 150–170 µs in a loaded debug run; the remaining cost is syscalls (stat/read of CA and trust files, listener thread spawn). Optimizations made: ring's SHA-256 for the fingerprint (the `sha2` crate is ~50 µs in debug), the fingerprint cached, the CA key read only at the first leaf, and a `ca.der` beside `ca.crt` to skip PEM decoding. al-k515 passes every run; al-k68 measures 81–148 µs and missed once in six full-workspace runs, so it stays `[ ]` until run on the reference hardware, like LNX-PERF-002
  - **Test change:** `egr_proxy`'s two perf tests now hold an exclusive lock that every other test in the file holds shared, so they don't measure while the file's other tests do TLS handshakes in parallel. Thresholds unchanged
  - **Error-response bodies:** a one-line body only on `403`, `421` and `503`. `400`, `407` and `502` carry their reason in `X-Airlock-Denied` only, as the tests require (a body would be read as the next response, or would keep a closing connection readable)
  - **Corporate proxy:** a chained `CONNECT` reaches the upstream proxy before airlock answers `200`, so its refusal or NTLM demand becomes the client's `502` (EGR-UP-006). Direct connections dial after the TLS peek
  - **`ProxyHooks`:** added `ws_scrubber` (default `None`) for upgraded intercepted connections; a `Scrubber` is called with an empty slice at the end of a body to flush what it holds back
  - **cargo-deny (REL-DEP-001):** `deny.toml` added and `cargo deny check` passes. Graph limited to the six shipped targets (`webpki-root-certs`, CDLA-Permissive-2.0, is wasm32-only). Internal crates marked `publish = false` (path dependencies). `ring` declares `Apache-2.0 AND ISC`, so it needs no clarification; its BoringSSL notices go into THIRD_PARTY_LICENSES. **RUSTSEC-2026-0009 (`time` < 0.3.47, RFC 2822 parsing) is ignored with a reason:** airlock never parses RFC 2822 and the fixed release needs a Rust newer than the 1.85 MSRV. Decide: keep the ignore, or raise the MSRV
  - **New dependencies:** `rustls` + `ring`, `rustls-platform-verifier`, `rustls-native-certs` (macOS keychain roots for the trust bundle), `rcgen`, `idna`, `base64`, `hex`, `getrandom`, `sha1` (`security -Z`), `time`. No `tokio`. `sandbox-core` now exports `audit::time` and `gate::guard::gitcfg` (EGR reuses the git-config parser)
  - **Not done (optional):** the fast peek-timeout constructor for EGR-MODE-002; the test uses the real 10 s
  - **Repo-wide `cargo fmt` applied:** the existing code had never been run through rustfmt, and the EGR commit runs it across the workspace (formatting only; every suite re-run green). It brings the tree in line with REL's per-PR `cargo fmt --check`. If you'd rather keep formatting out of this commit, it can be split off

- **Batch 3 implementation-time changes, review requested:**
  - GATE uses no git library: `gix` (approved in Phase 5) was replaced by an in-crate object reader (loose + pack, hash-verified) and an in-crate git-config reader/rewriter. Fewer dependencies, and the reader structurally can't consult the commit graph, grafts, replace refs or alternates. GATE LLD *Implementation Notes* updated; GATE-GRD-004 reworded from "parse git config with a library" to "parse git config without executing anything"
  - Two test corrections: `cred_core` `scr_004` now ends the false start with a space (`ghp_reX` is a valid, still-growing GitHub token run that must be held back); `gate_engine` `q_008_009` waits 50 ms before answering, so the duplicate request can attach while the prompt is pending (it raced the keypress)
  - Recorded in `gate.decision`: `wait_ms` is a JSON number (the test reads it as one), unlike the decimal-string u64 rule of AUD-REC-005
  - Not yet covered: guarding the *target* of a hook symlink that points inside the project (GATE-GRD-001, hooks bullet). The symlink itself is snapshotted and restored; edits to its in-project target are not watched

- **Supervisor restructure, review requested (LNX-NOTIF-004, LNX-FAIL-002 reworded):** the receiver thread plus 8-worker queue became 8 threads that each receive and handle a notification to completion (leader/follower). It removes a thread wake-up of about 11 µs p50. Trade-off: with all 8 threads stuck in slow connects, denials also wait (at most 5 s); before, denials were still answered. LLD also corrected: the 5 s connect bound uses `SO_SNDTIMEO`, not a signal
- **LNX-PERF-002 (p99) measured but not yet verified on reference hardware:** the probe now times each connect (`time <op>` in `airlock-testkit`); the test asserts p99(supervised) − p99(unsupervised) ≤ 50 µs over 1200 connects. al-k515: 34–41 µs (passes every run). al-k68: 13–97 µs, median about 42 µs; its unsupervised p99 alone swings 7–44 µs, so the tail is host scheduling noise on a 2-vCPU VM with host load 2–4.5. Adaptive spinning was tried and reverted: on 2 vCPUs it starved the agent and doubled the tail. Stays `[ ]` until run on the reference hardware (`docs/bench.md`, pre-launch checklist)
- **LNX-SELF-002 left open:** the sandbox layer never rewrites the supervisor's argv (tested), but the guarantee is about credentials, which arrive with CRED/CLI (Batch 3/4); mark it there

- Review two implementation-time spec refinements (Batch 2): LNX-SIG-001 lets thread-directed self-signals through with `CONTINUE` (process-directed `pidfd_send_signal` would break `pthread_kill`/Go preemption); MAC-BASE-001 wording (`(version 1)` precedes `(deny default)`, an SBPL requirement)
- MAC-GAP-001 needs a README security section; REL owns the README. A minimal `README.md` with that section will be added so the test passes; REL expands it later

## Done

- 2026-12-12: `[profile.bench]` (thin LTO, 16 codegen units; `make bench` builds in ~25 s). Timing-sensitive tests made condition-based: `track_005`, `EGR-PERF-001` (best of three rounds), `aud_writer` idle flush; `cli_session` `run_007` sent a process-directed signal another thread could take, hanging the run (now `pthread_kill`). Full green: workspace tests, clippy and fixture compat on macOS 15.6, Linux 5.15 and 6.8
- 2026-12-12: `airlock guard review` wired to GATE's stored state: the snapshot's `project` record, `quarantine/manifest` and `quarantine/resolved` (GATE-GRD-017..019, CLI-GRD-001..003); a developer's deny on a prompt records `user_cancelled` (GATE-CH-001). Test races fixed in `gate_guard` (`grd_006_009` hook written non-atomically, `grd_011` event after the write)
- 2026-12-12: Pre-launch macOS compat fixes: base layer reads git's global config (CLI-BASE-001); `kern.version`/`hw.machine` sysctls for `uname`/Node (MAC-BASE-009); read-only `xcrun_db` in the Darwin user temp dir (MAC-BASE-015); user-layer `[terminal] new_ptys` switch, off by default (POL-FILE-008, POL-MERGE-013, MAC-BASE-014, LNX-FS-010; MAC/LNX Open Q1 resolved); compat scenarios gain `expect_<os>` and `probe`, the multiprocessing scenario passes on macOS, and the runner writes its config 0700/0600. Fixture compat green on macOS 15.6, Linux 5.15 and 6.8
- 2026-12-12: Start-up bar restated as airlock's pre-spawn setup (`setup_ns`, CLI-PERF-002); end-to-end exec delta published in `docs/bench.md` and README
- 2026-12-11: Batch 3 Phase 6: EGR implemented (strict HTTP/1.1 proxy, tunnels and interception, DNS pool, corporate-proxy chaining, CA and leaf cache, trust files, `airlock trust` commands, agent environment); 77 of 80 EGR specs `[x]`

- 2026-12-11: Batch 3 Phase 5 approved (pipeline ordering function, library choices, EGR test seams, built-in gate rules in code); `491eaa3` and `1df0185` pushed
- 2026-12-11: Batch 3 Phase 5: CRED, GATE and EGR stubs and failing tests written (see In progress)

- 2026-12-11: Batch 2 review decisions applied: PROC-PERF-001 budget is 150 µs on Linux and 400 µs on macOS (macOS measures 355–364 µs; spec, LLD and test updated); LNX-PERF-002 keeps p99, with per-connect timing added to the probe; LNX-SIG-001, MAC-BASE-001 and the macOS implementation cascades approved; LNX-SELF-002 waits for CRED/CLI. Batch 2 commits pushed to `hmalladi3/airlock-dev`

- 2026-12-11: Batch 2 Phase 6: `sandbox-linux` implemented (seccomp assembler, Landlock child setup, listener handover with `SCM_RIGHTS`, notification supervisor with an 8-worker connect pool, pidfd-verified signal mediation for ABI < 6, tracker). Workspace suites green on macOS, al-k515 and al-k68; LNX-PERF-001 23 µs (budget 400), MAC-PERF-001 66 µs (budget 500). Implemented specs marked `[x]`; MAC-ESC-* annotated at `profile::generate`

- 2026-12-10: POL/AUD implementation approved (suffix bases, re-paced AUD-PERF-001 test, 1 ms writer batch window, deferred gate/base grants and preset paths). Follow-ups done: PSL version drift check (`data/psl-version` vs `Cargo.lock`, plus a unit test that every vendored rule is known to the linked `psl`); sealing unparks the writer so exit never waits out the batch window. Suite green on Linux 5.15 and 6.8 (Rust 1.99.0 installed in both Lima VMs)

- 2026-12-10: Phase 6, POL + AUD implemented in `sandbox-core`; all POL/AUD tests pass on macOS; spec markers set to `[x]`. Implementation-time spec change: "suffix base" (a domain with public suffixes beneath it, e.g. `amazonaws.com`) counts as a suffix for wildcard rules (POL-NET-004/005/010, LLD updated). AUD-PERF-001 test re-paced to its "writer is keeping up" precondition (it had measured a full queue)

- 2026-12-10: Review readings locked into the specs: session.end counts are events (AUD-EVT-004); export pseudonyms `host-N`/`ip-N`/`path-N` numbered from 1 in first-seen order, stable within one export, no salt (AUD-EXPORT-003); percent forms in either hex case with unreserved characters raw, and JSON escapes (AUD-SCRUB-002); argv secret names match case-insensitively as substrings; coalescing of ≥2 identical denials within 1 s, a run of 1 stays plain (AUD-FLOOD-001/004). Round-2 edge-case tests added (BOM rejected, CRLF and inline tables, atomic trust entries, minisign bit flips, scrub-before-truncate, flush-before-seal/cap, in-progress replay, `--since`, project-under-home export)

- 2026-12-10: Phase 5 started: Cargo workspace + `sandbox-core` API stubs; POL and AUD failing test suites written and checked to fail only at `todo!()`

- 2026-12-10: Linux kernel checks run in Lima (5.15, 6.8); results recorded in LNX and PROC LLDs; no spec changes

- 2026-12-10: F1 applied (`CLAUDE_CONFIG_DIR=~/.claude`, seed copy of `~/.claude.json`, state split documented: CLI-PRE-003/005/006, CLI-INIT-015, CLI-SEED-001); F2 applied (macOS codesign + spctl + SHA-256 fallback: REL-INST-005/007); Lima approved for Linux checks

- 2026-12-11: Batch 4 Phase 5 written: `crates/airlock` and `xtask` stubs; `cli_unit`, `cli_init`, `cli_cmds`, `cli_session`, `rel_checks`, `rel_repo` and `rel_install` test suites fail only at `todo!()` or at missing release files
- 2026-12-10: macOS empirical client checks run; results recorded in EGR (all six confirm design), CRED (Keychain unreachable under Seatbelt; placeholders accepted), CLI (`~/.claude.json` rename → F1; codex hosts/files), REL (LibreSSL can't verify → REL-INST-004 wording, F2)

- 2026-12-10: Phase 4 findings E1–E8 applied: single inherited-env snapshot (CLI-RUN-005), complete `session.start` (CLI-RUN-006), foreground-pgrp in the interactive definition (CLI-INT-001, cascaded to POL/PROC/GATE terms), signal-aware pre-spawn waits (CLI-RUN-007), preset recorded when break-glass creates `airlock.toml` (POL-PERSIST-006), seeds after the trust gate with canonicalization after seeding (CLI-SEED-001–003, POL-TRUST-009), `seed_dirs` (CLI-PRE-003), POSIX shm off with an `init` hint (CLI-PRE-004, CLI-INIT-014)

- 2026-12-10: Batch 4 (CLI, REL) approved and locked; README quickstart notes the `init` confirmation (REL-REPO-004); ad-hoc signing for non-release builds (REL-SIGN-006), pre-launch checklist scoped to public tagged releases

- 2026-12-10: Batch 4 decisions C1–C9 approved (exit 125; deferred interactive notices; `[session]`/`[audit]`/`[ipc] posix_shm`; `secret set` auto-binding; preset `seed_files`; Developer ID signing required; reference hardware; org `airlock-sh`; nested-session refusal)

- 2026-12-10: Batch 3 (EGR, CRED, GATE) and its POL/AUD/PROC cascades approved and locked; CGNAT-as-private, `package-publish` rule and Anthropic foreign-credential deny confirmed; CRED-CHK-004/005 added (Anthropic subscription hint in the 403 body and the session-end summary)

- 2026-12-10: Batch 3 decisions B3-1…B3-8 approved with the full EGR/CRED/GATE fix list; Batch 1–2 obligations for EGR (D1, LNX-NET-001, PROC-STOP-002, AUD-FAIL-003), CRED (D2, AUD-SCRUB-003, AUD-FAIL-003) and GATE (D7, PROC-PTY-003, POL-PERSIST-002, AUD-FAIL-003) satisfied in the rewritten LLDs/specs

- 2026-12-10: Batch 2 (LNX, MAC, PROC) approved and locked through Phase 4; D4 `/proc/self` (agent pid only) and D6 sensitive-port rejection confirmed — revisit `/proc` if REL matrix shows runtime breakage

- 2026-12-10: Batch 2 decisions D1–D9 applied; POL updated (D6 `network.loopback_ports` + sensitive-port list, D8 interactive term, POL-PATH-007 inert missing-path grants); HLD cascaded

- 2026-12-10: Batch 1 (POL, AUD) approved through Phase 4; AUD-FAIL-003 restructured as invariant + per-component obligations

- 2026-12-10: Phase 2 Batch 1 approved: POL + AUD LLDs revised with probe fixes; HLD cascaded (tamper-evidence, project-policy trust, truncate + signal isolation)

- 2026-12-10: HLD: flag renamed `--unsafe-no-kernel-sandbox`; `airlock.toml` + pty-relay break-glass (with non-interactive fail-closed) decided

- 2026-12-10: Phase 1 complete: Option A (unprivileged LSM) chosen; System Design + Key Design Decisions written into HLD
- 2026-12-09: Bootstrap approved; threat-model boundary, extension traits, Rust + naming locked into HLD
- 2026-12-09: LID bootstrap (Full mode): `CLAUDE.md`, `docs/high-level-design.md`, `docs/llds/`, `docs/specs/`, `docs/TODO.md`
