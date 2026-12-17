# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project
adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.0] - 2026-12-17

### Added

- `airlock run`: kernel-enforced sandbox (Landlock + seccomp on Linux, Seatbelt on macOS), egress
  proxy with per-host allow lists, out-of-process credential injection, break-glass prompts for
  gated actions, git hook and config guard, tamper-evident session audit.
- `airlock init`, `secret`, `trust`, `policy`, `sessions`, `replay`, `verify`, `export`,
  `guard review`, `doctor`, `completions`, `version`.

[0.1.0]: https://github.com/airlock-sh/airlock/releases/tag/v0.1.0
