# TODO

## In progress

- Phase 2: propose LLD decomposition and draft LLDs

## Up next

- Phase 2 open questions (from HLD § Key Design Decisions → Open): break-glass terminal ownership (pty relay vs. `airlock approve`), audit tamper-evidence mechanism, kernel/OS verifications (Landlock Unix-socket coverage, Seatbelt compile cost, seccomp-notify connect overhead)
- Before v0.1 publish: check `airlock` availability on crates.io and Homebrew; if crates.io squatted, use crate `airlock-cli` with `[[bin]] name = "airlock"`
- Repo hygiene before first external PR: `LICENSE` (Apache-2.0), `SECURITY.md`, CLA bot, standalone GitHub org

## Waiting on the user

## Done

- 2026-12-10: Phase 1 complete: Option A (unprivileged LSM) chosen; System Design + Key Design Decisions written into HLD
- 2026-12-09: Bootstrap approved; threat-model boundary, extension traits, Rust + naming locked into HLD
- 2026-12-09: LID bootstrap (Full mode): `CLAUDE.md`, `docs/high-level-design.md`, `docs/llds/`, `docs/specs/`, `docs/TODO.md`
