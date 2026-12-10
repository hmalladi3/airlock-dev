# TODO

## In progress

- Phase 1 (HLD): architecture options presented (A: unprivileged LSM, B: namespaces-first, C: microVM) → on selection, fill `docs/high-level-design.md` § System Design and § Key Design Decisions

## Up next

- Before v0.1 publish: check `airlock` availability on crates.io and Homebrew; if crates.io squatted, use crate `airlock-cli` with `[[bin]] name = "airlock"`
- Phase 2: decide LLD decomposition (candidates: CLI/init+presets, sandbox-macos, sandbox-linux, egress proxy + DNS, credential broker, action gating + break-glass, audit/replay, policy model + extension seams, process supervision, distribution/release)
- Repo hygiene before first external PR: `LICENSE` (Apache-2.0), `SECURITY.md`, CLA bot, standalone GitHub org

## Waiting on the user

- Phase 1: choose architecture option (recommendation: A) and answer the open questions listed with the options

## Done

- 2026-12-09: Bootstrap approved; threat-model boundary, extension traits, Rust + naming locked into HLD
- 2026-12-09: LID bootstrap (Full mode): `CLAUDE.md`, `docs/high-level-design.md`, `docs/llds/`, `docs/specs/`, `docs/TODO.md`
