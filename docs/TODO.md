# TODO

## In progress

- Phase 2 Batch 2: LNX/MAC/PROC drafted, probed, macOS empirically spiked (2026-12-10); awaiting user decisions D1–D9 before applying fixes

## Up next

- Linux empirical tests (need 5.15 + 6.x VMs): `open(O_RDONLY|O_TRUNC)` truncation under Landlock ABI<3; stacked seccomp `NEW_LISTENER` + `CONTINUE` bypass; `CONFIG_PROC_CHILDREN` availability on Ubuntu/Debian/RHEL/Fedora/Arch

- Phase 2 Batch 2 (LNX, MAC, PROC), then Batch 3 (EGR, CRED, GATE), then Batch 4 (CLI, REL)
- **Binding interface obligations from Batch 1** (each consumer LLD/spec must implement and cite):
  - AUD-FAIL-003 → EGR, LNX (connect supervisor), CRED, GATE each spec their own degraded-state denial
  - POL-PERSIST-002 → GATE: refused permanent allowlist degrades to approve-once and shows the diff
  - AUD-SCRUB-003 → CRED: push interface for new/rotated secret values to the audit scrubber
  - POL-PROV-005 → CLI: detect preset hint from the wrapped command when no `airlock.toml` exists
- Batch 2 (LNX/MAC) must cover: seccomp deny of path-based `truncate(2)` — **mandatory on Linux < 6.2** to uphold POL-PROT-003 `deny_write` (Landlock ABI v1/v2 can't block truncate of `~/.bashrc`, `~/.cargo/bin/*`); block agent signals to supervisor; decide denies inside `{project}` (POL Deferred 1) and `.git/hooks`/`.git/config` default (POL Deferred 2)
- Batch 2 verifications (Landlock Unix-socket coverage, Seatbelt compile cost, seccomp-notify connect overhead)
- Before v0.1 publish: check `airlock` availability on crates.io and Homebrew; if crates.io squatted, use crate `airlock-cli` with `[[bin]] name = "airlock"`
- Repo hygiene before first external PR: `LICENSE` (Apache-2.0), `SECURITY.md`, CLA bot, standalone GitHub org

## Waiting on the user

## Done

- 2026-12-10: Batch 1 (POL, AUD) approved through Phase 4; AUD-FAIL-003 restructured as invariant + per-component obligations

- 2026-12-10: Phase 2 Batch 1 approved: POL + AUD LLDs revised with probe fixes; HLD cascaded (tamper-evidence, project-policy trust, truncate + signal isolation)

- 2026-12-10: HLD: flag renamed `--unsafe-no-kernel-sandbox`; `airlock.toml` + pty-relay break-glass (with non-interactive fail-closed) decided

- 2026-12-10: Phase 1 complete: Option A (unprivileged LSM) chosen; System Design + Key Design Decisions written into HLD
- 2026-12-09: Bootstrap approved; threat-model boundary, extension traits, Rust + naming locked into HLD
- 2026-12-09: LID bootstrap (Full mode): `CLAUDE.md`, `docs/high-level-design.md`, `docs/llds/`, `docs/specs/`, `docs/TODO.md`
