# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project
adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.2] - 2026-12-18

### Added

- The `registries` preset: package downloads from npm, yarn, PyPI, crates.io and the Go proxy,
  network only. It applies with the agent preset, so installs don't prompt; `airlock init` writes
  it into `extends`, and deleting it there makes every registry ask again. Publishing stays gated.

### Fixed

- The agent can reach the dev servers it starts (`uvicorn`, `vite`, `npm run dev`) at `localhost`
  without listing their ports. airlock checks at connect time that the listener belongs to the
  session, so services already running on your machine stay out of reach. On macOS this works for
  clients that honor `HTTP_PROXY`; Go's `net/http` still needs `network.loopback_ports`.
- The session summary lists loopback refusals with the `network.loopback_ports` fix, instead of
  suggesting `network.allow`.

### Changed

- `airlock init` ends by saying to commit `airlock.toml` (it holds no secrets) and where personal
  changes go.
- The startup line lists every applied preset (`presets claude-code, registries`), not just the
  first.

## [0.1.1] - 2026-12-17

### Fixed

- Pre-spawn setup is back under its 1.5 ms bar on macOS (about 1.6 ms in 0.1.0): the per-session
  `gh` and `uv` dirs are made off the critical path, and a session slot's temp dir is emptied
  when the session ends instead of at the next start.
- `airlock version` reports `signed release: yes` for release builds.
- The release workflow opens the Homebrew tap pull request itself.

### Changed

- `make bench` records the airlock version, commit, hardware model, chip and OS in its result,
  never the host name.

## [0.1.0] - 2026-12-17

### Added

- `airlock run`: kernel-enforced sandbox (Landlock + seccomp on Linux, Seatbelt on macOS), egress
  proxy with per-host allow lists, out-of-process credential injection, break-glass prompts for
  gated actions, git hook and config guard, tamper-evident session audit.
- `airlock init`, `secret`, `trust`, `policy`, `sessions`, `replay`, `verify`, `export`,
  `guard review`, `doctor`, `completions`, `version`.

[0.1.1]: https://github.com/airlock-sh/airlock/releases/tag/v0.1.1
[0.1.0]: https://github.com/airlock-sh/airlock/releases/tag/v0.1.0
