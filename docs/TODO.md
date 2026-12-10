# TODO

## In progress

- Phase 3 Batch 3: EGR/CRED/GATE LLDs rewritten with B3-1…B3-8 and the probe fix list; EARS specs written (EGR 80, CRED 48, GATE 71); POL/AUD/PROC/HLD cascaded — awaiting review before the Phase 4 edge audit

## Up next

- **Gate before Phase 5 EGR/CRED tests — client behavior checks on real tools:** codex reqwest root store (webpki vs native); `PIP_CERT` vs pip ≥24.2 truststore; httpx 0.28 `SSL_CERT_FILE`; cargo libgit2 + `CARGO_HTTP_CAINFO` on macOS; github.com git smart-HTTP with Bearer vs Basic; axios HTTPS-over-proxy (absolute-form?); Claude Code custom-key approval keyed on key value; `rustls-native-certs` ≥0.7 honoring `SSL_CERT_FILE` on macOS; Claude Code macOS Keychain credential storage under Seatbelt; Claude Code / Anthropic SDK prefix validation of `sk-ant-` / `sk-ant-oat01-` placeholders

- **Gate before Phase 5 Linux tests:** Linux empirical tests (need 5.15 + 6.x VMs): `open(O_RDONLY|O_TRUNC)` truncation under Landlock ABI<3; stacked seccomp `NEW_LISTENER` + `CONTINUE` bypass; `CONFIG_PROC_CHILDREN` availability on Ubuntu/Debian/RHEL/Fedora/Arch

- Phase 4 edge audit for Batch 3, then Batch 4 (CLI, REL)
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

- Review Batch 3 (EGR, CRED, GATE LLDs + specs; POL/AUD/PROC/HLD cascades). Flagged for confirmation: `100.64.0.0/10` (CGNAT/Tailscale) classed as private (exact-host only) rather than blocked; built-in `package-publish` prompt rule; foreign-credential denial on `api.anthropic.com` when an Anthropic key is bound

## Done

- 2026-12-10: Batch 3 decisions B3-1…B3-8 approved with the full EGR/CRED/GATE fix list; Batch 1–2 obligations for EGR (D1, LNX-NET-001, PROC-STOP-002, AUD-FAIL-003), CRED (D2, AUD-SCRUB-003, AUD-FAIL-003) and GATE (D7, PROC-PTY-003, POL-PERSIST-002, AUD-FAIL-003) satisfied in the rewritten LLDs/specs

- 2026-12-10: Batch 2 (LNX, MAC, PROC) approved and locked through Phase 4; D4 `/proc/self` (agent pid only) and D6 sensitive-port rejection confirmed — revisit `/proc` if REL matrix shows runtime breakage

- 2026-12-10: Batch 2 decisions D1–D9 applied; POL updated (D6 `network.loopback_ports` + sensitive-port list, D8 interactive term, POL-PATH-007 inert missing-path grants); HLD cascaded

- 2026-12-10: Batch 1 (POL, AUD) approved through Phase 4; AUD-FAIL-003 restructured as invariant + per-component obligations

- 2026-12-10: Phase 2 Batch 1 approved: POL + AUD LLDs revised with probe fixes; HLD cascaded (tamper-evidence, project-policy trust, truncate + signal isolation)

- 2026-12-10: HLD: flag renamed `--unsafe-no-kernel-sandbox`; `airlock.toml` + pty-relay break-glass (with non-interactive fail-closed) decided

- 2026-12-10: Phase 1 complete: Option A (unprivileged LSM) chosen; System Design + Key Design Decisions written into HLD
- 2026-12-09: Bootstrap approved; threat-model boundary, extension traits, Rust + naming locked into HLD
- 2026-12-09: LID bootstrap (Full mode): `CLAUDE.md`, `docs/high-level-design.md`, `docs/llds/`, `docs/specs/`, `docs/TODO.md`
