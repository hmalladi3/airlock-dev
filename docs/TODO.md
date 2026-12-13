# TODO

## In progress

- Nothing in progress; Steps 1–5 are done. Remaining work is the deferred pre-launch checklist and the x86_64 reference bench row (below)

## Up next

- **Agent-agnostic README claims, first nightly run:** the new live scenarios (OpenClaw starts; MCP servers via `npx` and `uvx` answer `initialize` over airlock's stdio) haven't run yet; the nightly job now installs `openclaw` and `uv`. Check `docs/compat.md` after the next nightly, and drop any example from the README whose scenario fails (REL LLD positioning rule). The fixture-mode custom Python and Node stdio agents pass on macOS and Linux
- **Step 5, CI shake-out on GitHub:** push and fix the CI matrix; give `release.yml` a dry-run path (`workflow_dispatch`, builds every target, skips signing, notarization, publish and the tap) so it can be exercised before the Apple and minisign secrets exist. Expect fixes on the first run (cross builds, `.dwp` paths, notarization of a bare Mach-O)
- **PSL coupling:** `crates/sandbox-core/data/psl-rules.txt` is the rule list of the pinned `psl`; `data/psl-version` records its version and `build.rs` fails the build if `Cargo.lock` links a different one. Bump all three together

## Waiting on the user

- **Review (decided 2026-12-13 to unblock CI, revisit if you disagree):** GitHub retired its macOS 13 and 14 runners, so REL-CI-004 now tests macOS 15 on x86_64 (`macos-15-intel`) and macOS 15 and 26 on arm64; macOS 13 stays the deployment target but is untested in CI. REL-CI-003's no-Landlock kernel is 6.8 booted with Landlock left out of `lsm=` rather than a kernel built without it
- **Real-account checks, still open:** github.com git smart-HTTP Bearer vs Basic (needs a real token); Claude Code custom-key approval keyed on key value (interactive); cursor-agent files and hosts (not installed); claude-code interactive-mode hosts. Settled 2026-12-10: codex root store, pip, httpx, cargo/libgit2, axios, rustls-native-certs, Keychain under Seatbelt, placeholder prefixes, `~/.claude.json` write method and `{}`, LibreSSL. Suggested: `curl -sI -H "Authorization: Bearer $TOKEN" https://github.com/<owner>/<private repo>.git/info/refs?service=git-upload-pack` (200 → Bearer accepted, 401 → Basic `x-access-token:<token>` needed); `airlock run -- claude` once interactively, then `airlock log` for the hosts it reached
- **Pre-launch checklist — blocks only the first public tagged release (REL-SIGN-001/004), not Phase 5–7 work, which uses ad-hoc signing (REL-SIGN-006). Deferred (decided 2026-12-12) until the rest of the repo is ready to move from `hmalladi3/airlock-dev` to `airlock-sh/airlock` for the public launch (Show HN). The release key is made locally with `minisign -G` (installed via Homebrew), password-protected, the developer typing the password in their own terminal:**
  - claim the `airlock-sh` GitHub organization and create `airlock-sh/airlock` and `airlock-sh/homebrew-tap`
  - enroll `airlock-sh` in the Apple Developer Program ($99/yr) for Developer ID signing + notarization
  - check the `airlock` name on Homebrew (nothing goes to crates.io in v1, REL-INST-002)
  - generate the release minisign key (CI secret + offline backup) and **replace the placeholder public key** (`RWRm7hZ0…`, random, no secret key exists) in `install.sh`, `README.md` and `SECURITY.md`
  - replace the placeholder Apple Team ID `AIRLOCKSH0` in `install.sh` (macOS codesign fallback requirement)
  - add the release secrets to the `release` environment: `APPLE_CERT_P12`, `APPLE_CERT_PASSWORD`, `APPLE_TEAM_ID`, `APPLE_NOTARY_KEY`/`_KEY_ID`/`_ISSUER`, `MINISIGN_KEY`, `MINISIGN_PASSWORD`, `TAP_TOKEN`; enable branch protection on `main`, private vulnerability reporting, and CLA Assistant
  - x86_64 reference hardware: run `make bench` on an x86_64 Linux host (kernel ≥ 6.8), record it in `docs/bench.md`'s hardware table and add its column to the results; REL-BENCH-001 stays `[ ]` until then (the Apple Silicon row is filled)
  - have a lawyer look at `CLA.md`/`CCLA.md` (adapted from the ASF ICLA v2.2 / CCLA r190612, "the Project" = the maintainers)
  - none of the workflows has run on GitHub yet: expect a round of fixes on the first PR and the first tag (cross builds, `.dwp` paths, notarization of a bare Mach-O)
- **LNX-PERF-002, EGR-PERF-001, REL-BENCH-001** stay `[ ]` until measured on the x86_64 reference host (checklist above)

## Done

- 2026-12-13: Step 5, CI shake-out. `ci.yml` green on `0f2047c` (19 jobs: checks, size, universal2-size, bench, compat on Ubuntu and macOS, macOS 15 Intel/15/26, kernels 5.13–6.12 and latest stable (7.3.8), no-Landlock); the `release.yml` dry run (REL-CI-006) green on `2dc948e`. Product fixes found along the way: musl `pthread_t`; `/etc/gitconfig` readable on Linux; an agent that exits before tracking starts is an exit, not an abort (macOS, PROC-TRACK-004); release builds ship split line-table debug info. CI fixes: virtme-ng invocation (runner user, toolchain paths, KVM, `lsm=` with Landlock, latest stable from kernel.org), retired macOS 13/14 runners, `AIRLOCK_PERF_RELAX` for timing budgets (3× hosted, 10× kernel VMs), a no-Landlock leg that runs `lnx_no_landlock`, and several timing-dependent tests made deterministic. The repo was made public to get Actions minutes
- 2026-12-12: Step 4, offline compat and bench fixtures. `xtask compat` starts a local HTTPS fixture server (`xtask/src/fixture.rs`: dumb-HTTP git repo, npm packument and tarball, PEP 503 index and wheel, cargo sparse registry, plain file) on the private IP, trusted through an inherited `SSL_CERT_FILE`; offline twins of the git, npm, pip, cargo and curl scenarios pass on macOS, al-k68 and al-k515 (npm: macOS only; the VMs have no npm). `make bench` measures `cargo build --offline` of `bench/fixtures/crate` and `npm ci --offline` of the project `bench/fixtures/npm/make.sh` writes (reference Mac: 3.5 % and 17.2 % overhead)
- 2026-12-12: Sandbox gaps found by the fixture suite. macOS: the slot temp dir and marker grants preceded the state-dir deny that POL protects and were shadowed, so `TMPDIR` was unwritable in real sessions and the marker unreadable; they now follow the denies (MAC-FS-005 reworded). macOS: `/private/etc/apache2/mime.types` readable (Python `mimetypes`, MAC-FS-003). Linux: OS-release files (`lsb-release`, `debian_version`, `redhat-release`, `system-release`, `alpine-release`) readable for pip's `distro` (LNX-FS-004)
- 2026-12-12: Step 3: HTTP/2 end to end on intercepted connections (EGR-TLS-003, EGR-TLS-006, EGR-H2-001..012): `h2` crate on a per-connection current-thread tokio runtime started only after `h2` is negotiated, stream-to-stream bridging, per-stream validation (pseudo-headers, `Host` vs `:authority`, no extended CONNECT), pipeline on the blocking pool, end-to-end flow control, per-stream scrubbing and audit. `egr_h2` 14 tests; `curl --http2` through airlock to github.com returns HTTP/2 200. `egr_proxy` `perf_002` made best of three (it failed once under a full parallel run on al-k515). The Lima VMs' disks had filled; their stale target dirs were cleared
- 2026-12-12: Step 2 gaps closed. macOS `ttyname` works under Seatbelt: it lists `/dev`, now allowed on the directory itself only (MAC-BASE-017). Found on the way: the compiled-profile cache was keyed by policy hash, so a new airlock or a host change kept applying old bytecode; it is now keyed by the profile text's SHA-256 (MAC-CACHE-001). `claude-code` and `codex` read npm global installs under nvm, volta, fnm, asdf, mise, bun and `~/.npm-global`, never all of `~/.local` (CLI-PRE-007). LNX-SELF-002 tested against the real binary (`/proc/<pid>/cmdline` and `environ` while the agent runs). EGR-MODE-002's proxy test uses a short peek timeout via `ProxyConfig.peek_timeout` (0.35 s instead of 10 s); a unit test pins the 10 s constant. README named `airlock policy show`, which doesn't exist (`policy explain`)
- 2026-12-12: Review backlog signed off: every Batch 2–4 implementation-time decision and test correction previously listed under *Waiting on the user* (slot temp dir exemption, `user_cancelled`, atomic GATE-GRD-009 restore, one audit clock, minimal D-Bus Secret Service client, EGR error bodies and corporate-proxy behaviour, `ProxyHooks.ws_scrubber`, no-`gix` GATE readers, leader/follower supervisor, LNX-SIG-001 and MAC-BASE-001 wording, repo-wide `cargo fmt`, REL artefact paths and archive names, gate scenario names)
- 2026-12-12: REL-INST-002 narrowed to `cargo install --locked --git https://github.com/airlock-sh/airlock airlock`; every crate `publish = false`. Workspace `rust-version` now repeats the pinned toolchain (1.99; the code already needed ≥ 1.88), `time` 0.3.55, RUSTSEC-2026-0009 ignore removed. README positioning rules written into the REL LLD
- 2026-12-12: `bench/latency.py` (egress `latency` example: real proxy, CA, substitution and scrubber against a local TLS fixture); `make bench` runs end to end and `make bench-check` passes at full bars on the M4 Mac. Found on the way: XDG paths with `//` (macOS `$TMPDIR/x`) made every session abort, now normalized (POL-LOC-008); `run.sh`'s `times` helper was shadowed by the shell builtin; hyperfine 2.0's JSON schema; a 0.3 ms setup regression from a per-session `confstr`, now cached (MAC-BASE-016)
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
