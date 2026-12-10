# TODO

## In progress

- Phase 2 Batch 3: EGR/CRED/GATE drafted and probed; awaiting user decisions B3-1…B3-8 before applying fixes

## Up next

- **Gate before Phase 5 EGR/CRED tests — client behavior checks on real tools:** codex reqwest root store (webpki vs native); `PIP_CERT` vs pip ≥24.2 truststore; httpx 0.28 `SSL_CERT_FILE`; cargo libgit2 + `CARGO_HTTP_CAINFO` on macOS; github.com git smart-HTTP with Bearer vs Basic; axios HTTPS-over-proxy (absolute-form?); Claude Code custom-key approval keyed on key value; `rustls-native-certs` ≥0.7 honoring `SSL_CERT_FILE` on macOS; Claude Code macOS Keychain credential storage under Seatbelt

- **Gate before Phase 5 Linux tests:** Linux empirical tests (need 5.15 + 6.x VMs): `open(O_RDONLY|O_TRUNC)` truncation under Landlock ABI<3; stacked seccomp `NEW_LISTENER` + `CONTINUE` bypass; `CONFIG_PROC_CHILDREN` availability on Ubuntu/Debian/RHEL/Fedora/Arch

- Phase 2 Batch 2 (LNX, MAC, PROC), then Batch 3 (EGR, CRED, GATE), then Batch 4 (CLI, REL)
- **Binding interface obligations from Batch 1** (each consumer LLD/spec must implement and cite):
  - AUD-FAIL-003 → EGR, LNX (connect supervisor), CRED, GATE each spec their own degraded-state denial
  - POL-PERSIST-002 → GATE: refused permanent allowlist degrades to approve-once and shows the diff
  - AUD-SCRUB-003 → CRED: push interface for new/rotated secret values to the audit scrubber
  - POL-PROV-005 → CLI: detect preset hint from the wrapped command when no `airlock.toml` exists
  - D1 → EGR: per-session proxy token in `HTTP(S)_PROXY` userinfo; on macOS accept the pre-bound slot proxy socket from MAC (no re-bind race)
  - LNX-NET-001 → EGR: accept only proxy clients whose peer port was published by the Linux connect supervisor (plus the token)
  - PROC-STOP-002 → EGR: stop accepting new connections at shutdown
  - D2 → CRED: warn at startup when a managed secret value is present in an ancestor process's environment; support non-env secret sources (macOS Keychain, files)
  - D7 → GATE: project guard (quarantine new `.git/hooks/*`, revert dangerous `.git/config` keys, end-of-session review)
  - PROC-PTY-003 → GATE: consume pause/overlay/resume for break-glass prompts
  - D8 → CLI: own the "interactive" term (stdin && stdout TTY && !--non-interactive)
  - LNX/MAC Open Q1 → REL: measure new-pty (pexpect/node-pty) breakage; decide user-layer `/dev/pts` switch
- Batch 2 (LNX/MAC) must cover: seccomp deny of path-based `truncate(2)` — **mandatory on Linux < 6.2** to uphold POL-PROT-003 `deny_write` (Landlock ABI v1/v2 can't block truncate of `~/.bashrc`, `~/.cargo/bin/*`); block agent signals to supervisor; decide denies inside `{project}` (POL Deferred 1) and `.git/hooks`/`.git/config` default (POL Deferred 2)
- Batch 2 verifications (Landlock Unix-socket coverage, Seatbelt compile cost, seccomp-notify connect overhead)
- Before v0.1 publish: check `airlock` availability on crates.io and Homebrew; if crates.io squatted, use crate `airlock-cli` with `[[bin]] name = "airlock"`
- Repo hygiene before first external PR: `LICENSE` (Apache-2.0), `SECURITY.md`, CLA bot, standalone GitHub org

## Waiting on the user

## Done

- 2026-12-10: Batch 2 (LNX, MAC, PROC) approved and locked through Phase 4; D4 `/proc/self` (agent pid only) and D6 sensitive-port rejection confirmed — revisit `/proc` if REL matrix shows runtime breakage

- 2026-12-10: Batch 2 decisions D1–D9 applied; POL updated (D6 `network.loopback_ports` + sensitive-port list, D8 interactive term, POL-PATH-007 inert missing-path grants); HLD cascaded

- 2026-12-10: Batch 1 (POL, AUD) approved through Phase 4; AUD-FAIL-003 restructured as invariant + per-component obligations

- 2026-12-10: Phase 2 Batch 1 approved: POL + AUD LLDs revised with probe fixes; HLD cascaded (tamper-evidence, project-policy trust, truncate + signal isolation)

- 2026-12-10: HLD: flag renamed `--unsafe-no-kernel-sandbox`; `airlock.toml` + pty-relay break-glass (with non-interactive fail-closed) decided

- 2026-12-10: Phase 1 complete: Option A (unprivileged LSM) chosen; System Design + Key Design Decisions written into HLD
- 2026-12-09: Bootstrap approved; threat-model boundary, extension traits, Rust + naming locked into HLD
- 2026-12-09: LID bootstrap (Full mode): `CLAUDE.md`, `docs/high-level-design.md`, `docs/llds/`, `docs/specs/`, `docs/TODO.md`
