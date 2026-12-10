# TODO

## In progress

- Phase 2 Batch 1: `docs/llds/policy-model.md` (POL) + `docs/llds/audit-replay.md` (AUD) drafted; LLD edge-case probe running

## Up next

- Phase 2 Batch 2 (LNX, MAC, PROC), then Batch 3 (EGR, CRED, GATE), then Batch 4 (CLI, REL)
- On AUD approval: cascade tamper-evidence decision (hash chain + seal) from AUD into HLD Key Design Decisions
- Batch 2 verifications (Landlock Unix-socket coverage, Seatbelt compile cost, seccomp-notify connect overhead)
- Before v0.1 publish: check `airlock` availability on crates.io and Homebrew; if crates.io squatted, use crate `airlock-cli` with `[[bin]] name = "airlock"`
- Repo hygiene before first external PR: `LICENSE` (Apache-2.0), `SECURITY.md`, CLA bot, standalone GitHub org

## Waiting on the user

## Done

- 2026-12-10: HLD: flag renamed `--unsafe-no-kernel-sandbox`; `airlock.toml` + pty-relay break-glass (with non-interactive fail-closed) decided

- 2026-12-10: Phase 1 complete: Option A (unprivileged LSM) chosen; System Design + Key Design Decisions written into HLD
- 2026-12-09: Bootstrap approved; threat-model boundary, extension traits, Rust + naming locked into HLD
- 2026-12-09: LID bootstrap (Full mode): `CLAUDE.md`, `docs/high-level-design.md`, `docs/llds/`, `docs/specs/`, `docs/TODO.md`
