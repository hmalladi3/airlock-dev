# TODO

## In progress

- Phase 2 Batch 4: CLI (`docs/llds/cli.md`) and REL (`docs/llds/release.md`) drafted and self-reviewed; awaiting decisions C1–C9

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
- Before v0.1 publish: check `airlock` availability on crates.io and Homebrew; if crates.io squatted, use crate `airlock-cli` with `[[bin]] name = "airlock"`
- Repo hygiene before first external PR: `LICENSE` (Apache-2.0), `SECURITY.md`, CLA bot, standalone GitHub org

## Waiting on the user

- Batch 4 decisions:
  - C1: airlock's own pre-spawn failures exit 125
  - C2: post-spawn notices deferred to the session-end summary in interactive sessions; components emit notices instead of printing (wording cascade to CRED-WARN, EGR-GIT, GATE-GRD-008)
  - C3: POL schema for settings locked LLDs already reference: user-layer `[session] shutdown_grace`, `[audit]` retention + `internal_domains`, `[ipc] posix_shm` (cascade to POL/AUD/PROC/LNX/MAC)
  - C4: `airlock secret set <catalog-name>` also writes the user-layer `[[credentials]]` binding
  - C5: compiled-in preset ensure-files (e.g. `~/.claude.json` = `{}`)
  - C6: Apple Developer ID account under the standalone org for signing + notarization
  - C7: reference benchmark hardware (Apple Silicon Mac, latest macOS; x86_64 Linux, kernel ≥ 6.8), exact models to be recorded
  - C8: organization and Homebrew tap name
  - C9: refuse nested `airlock run` via `AIRLOCK_SESSION` (PROC-SPAWN-009 cascade)


## Done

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
