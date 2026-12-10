# TODO

## In progress

- Phase 4 edge audit, Batch 4 + cross-batch seams: findings E1–E8 reported; awaiting resolutions before empirical checks and Phase 5

## Up next

- **Gate before Phase 5 EGR/CRED tests — client behavior checks on real tools:** codex reqwest root store (webpki vs native); `PIP_CERT` vs pip ≥24.2 truststore; httpx 0.28 `SSL_CERT_FILE`; cargo libgit2 + `CARGO_HTTP_CAINFO` on macOS; github.com git smart-HTTP with Bearer vs Basic; axios HTTPS-over-proxy (absolute-form?); Claude Code custom-key approval keyed on key value; `rustls-native-certs` ≥0.7 honoring `SSL_CERT_FILE` on macOS; Claude Code macOS Keychain credential storage under Seatbelt; Claude Code / Anthropic SDK prefix validation of `sk-ant-` / `sk-ant-oat01-` placeholders; agent preset file and host lists (claude-code, codex, cursor-agent); Claude Code `~/.claude.json` write method (in place vs temp+rename) and `{}` initial content; macOS LibreSSL verifying minisign signatures in `install.sh`

- **Gate before Phase 5 Linux tests:** Linux empirical tests (need 5.15 + 6.x VMs): `open(O_RDONLY|O_TRUNC)` truncation under Landlock ABI<3; stacked seccomp `NEW_LISTENER` + `CONTINUE` bypass; `CONFIG_PROC_CHILDREN` availability on Ubuntu/Debian/RHEL/Fedora/Arch

- **Open obligations for Batch 4** (consumer LLD/spec must implement and cite):
  - POL-PROV-005 → CLI: detect preset hint from the wrapped command when no `airlock.toml` exists
  - D8 → CLI: own the "interactive" term (stdin && stdout TTY && !--non-interactive)
  - CRED → CLI: `airlock secret set <name>` (os-store format), `airlock secret reset-placeholders`; `airlock init` subscription-auth walkthrough (`claude setup-token` → `airlock secret set claude-oauth`) and agent credential-file warning
  - EGR → CLI: `airlock trust install|uninstall|refresh|rotate`
  - GATE → CLI: `airlock guard review <session>`
  - LNX/MAC Open Q1 → REL: measure new-pty (pexpect/node-pty) breakage; decide user-layer `/dev/pts` switch
  - REL: compatibility matrix entries for proxy-ignoring clients (Node < 22.21 raw `http`, JVM), Keychain-only clients on intercepted hosts, ECH fallback
- **Pre-launch checklist — blocks only the first public tagged release (REL-SIGN-001/004), not Phase 5–7 work, which uses ad-hoc signing (REL-SIGN-006):**
  - claim the `airlock-sh` GitHub organization and create `airlock-sh/airlock` and `airlock-sh/homebrew-tap`
  - enroll `airlock-sh` in the Apple Developer Program ($99/yr) for Developer ID signing + notarization
  - check `airlock` / `airlock-cli` on crates.io and Homebrew; if `airlock` is taken, use crate `airlock-cli` with `[[bin]] name = "airlock"`
  - generate the release minisign key (CI secret + offline backup)
  - record the reference benchmark hardware in `docs/bench.md`
  - repo hygiene before first external PR: `LICENSE`, `NOTICE`, `SECURITY.md`, CLA Assistant, `CONTRIBUTING.md`, `CODE_OF_CONDUCT.md`

## Waiting on the user

- Phase 4 findings (recommendation in parentheses):
  - E1: inherited env capture (EGR-UP-001 proxy creds, EGR-TRUST-003 CA paths) must precede CRED-ENV-007 zeroing (one capture step before the scrub)
  - E2: `session.start` needs kernel features + `policy_hash` but is buffered at sink open (move platform detection into the single-threaded phase; compose `session.start` when the writer starts)
  - E3: background process group is "interactive" by CLI-INT-001 but runs without a pty (PROC-PTY-002) (add "airlock is in the terminal's foreground process group" to CLI-INT-001)
  - E4: Ctrl-C cancelling pre-spawn review while SIGINT is blocked (PROC-SPAWN-001) (CLI waits on stdin and the signal fd together before spawn)
  - E5: "always allow" in a preset-hinted session creates `airlock.toml` without `extends`, losing the preset next run (POL persist writes `extends = [hint]` when it creates the file)
  - E6: seed files could be triggered by an unreviewed project `extends` (seed only after the trust gate; canonicalize preset grants after seeding)
  - E7: preset write dirs (`~/.claude`, `~/.npm`, `~/.cache/pip`, `~/.cargo/registry`) inert when missing (presets also declare `seed_dirs`, mode 0700)
  - E8: Python `multiprocessing` needs POSIX shm; no preset enables `[ipc] posix_shm` (keep off; `init` prints how to enable it in user config for Python projects)

## Done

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
