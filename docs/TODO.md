# TODO

## In progress

- Phase 3 Batch 1: EARS specs drafted in `docs/specs/policy-model-specs.md` (POL) + `docs/specs/audit-replay-specs.md` (AUD); awaiting review, then Phase 4 edge audit

## Up next

- Phase 2 Batch 2 (LNX, MAC, PROC), then Batch 3 (EGR, CRED, GATE), then Batch 4 (CLI, REL)
- Phase 4 (Batch 1) cross-segment items to resolve: AUD-FAIL-003 (degraded behavior implemented in EGR/LNX/CRED/GATE), POL-PERSIST-002 → GATE approve-once downgrade, AUD-SCRUB-003 ← CRED push interface, POL-PROV-005 ← CLI preset hint
- Batch 2 (LNX/MAC) must cover: seccomp deny path-based `truncate`; block agent signals to supervisor (`kill`/`tgkill`/`pidfd_*`, pgid, `-1`; Seatbelt signal target); decide denies inside `{project}` (POL Deferred 1) and `.git/hooks`/`.git/config` default (POL Deferred 2)
- Batch 2 verifications (Landlock Unix-socket coverage, Seatbelt compile cost, seccomp-notify connect overhead)
- Before v0.1 publish: check `airlock` availability on crates.io and Homebrew; if crates.io squatted, use crate `airlock-cli` with `[[bin]] name = "airlock"`
- Repo hygiene before first external PR: `LICENSE` (Apache-2.0), `SECURITY.md`, CLA bot, standalone GitHub org

## Waiting on the user

## Done

- 2026-12-10: Phase 2 Batch 1 approved: POL + AUD LLDs revised with probe fixes; HLD cascaded (tamper-evidence, project-policy trust, truncate + signal isolation)

- 2026-12-10: HLD: flag renamed `--unsafe-no-kernel-sandbox`; `airlock.toml` + pty-relay break-glass (with non-interactive fail-closed) decided

- 2026-12-10: Phase 1 complete: Option A (unprivileged LSM) chosen; System Design + Key Design Decisions written into HLD
- 2026-12-09: Bootstrap approved; threat-model boundary, extension traits, Rust + naming locked into HLD
- 2026-12-09: LID bootstrap (Full mode): `CLAUDE.md`, `docs/high-level-design.md`, `docs/llds/`, `docs/specs/`, `docs/TODO.md`
