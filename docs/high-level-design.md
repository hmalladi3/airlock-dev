# High-Level Design: airlock

> Bootstrap state: Problem, Target Users, Goals, Non-Goals and Success Metrics are filled from the product brief. System Design and Key Design Decisions are intentionally left open until the Phase 1 trade-off sketch is reviewed (see `docs/TODO.md`).

## Problem

Developers now run autonomous AI coding agents (`claude`, `codex`, `cursor-agent`, custom Python/Node MCP scripts) directly on their work laptops with the developer's full ambient authority: every file in `$HOME`, SSH keys, cloud credentials, browser profiles, password stores, and unrestricted outbound network. One prompt injection (a poisoned README, issue, web page, or MCP tool response) can turn the agent into an exfiltration or destruction tool.

Existing mitigations don't fit how developers work:
- **Docker/VM sandboxes** are heavy (seconds to start, a daemon to run, often root), break toolchain ergonomics, and frequently need procurement or InfoSec approval.
- **Agent-internal permission prompts** live inside the process being defended. A compromised agent holds the raw secrets in its own memory and environment.
- **Nothing gives per-destination credential binding.** A GitHub token held by the agent can be sent to any host.

## Approach

A single self-contained static binary wraps any agent with a one-word prefix (`airlock run -- <command>`) and places it in an OS-native sandbox:

1. **OS-level containment.** The filesystem is limited to the project directory plus the toolchains it needs, and credential stores are denied. Network egress is forced through airlock's own inspection layer, with no direct sockets, raw DNS, or local service escapes.
2. **Out-of-process credentials.** The agent only ever sees placeholder secrets. airlock swaps in the real credential at the network boundary, and only when the request goes to that credential's bound destination.
3. **Action-level guardrails with break-glass.** Destructive or unapproved actions are paused, not crashed. The developer gets an instant terminal prompt: approve once, allowlist, or deny.
4. **Tamper-evident audit.** Every policy decision is recorded per session, can be replayed offline, and can be exported with secrets redacted.
5. **Extension seams for an enterprise layer.** Two traits in `sandbox-core` — `PolicyProvider` (where policy comes from) and `AuditSink` (where audit events go) — with default local-file implementations in v1. A future closed-source control plane supplies its own implementations without touching core CLI code.

## Target Users

- **Individual engineers at large companies and frontier AI labs** who want to run coding agents safely on a work laptop today, without filing a procurement or InfoSec ticket. They need install-to-protected in under 60 seconds, no daemon, no root, and no broken `git`/`cargo`/`npm`/`pip`.
- **Security-minded OSS developers and skeptical reviewers** (the Hacker News audience) who will read the code, run `make bench`, and try to break the sandbox. They need verifiable claims, a fail-closed posture, and a credible `SECURITY.md`.
- **(Indirect) Platform/security teams**, who are not served by v1 but must find a clean seam to manage airlock centrally later.

## Goals

1. **Drop-in wrapping**: any agent runs under `airlock run -- <cmd>` with zero source changes. `airlock init` auto-detects the environment and writes a working policy for popular agents in under 30 s.
2. **Blast-radius containment**: by default, filesystem access is limited to the project directory plus required toolchains, credential directories are denied, and all egress goes through airlock.
3. **Credential isolation**: the agent process never holds real secrets in memory or env. Each real secret is injected only for requests to its bound destination. Standard runtimes (Python, Node, Go, Rust, Git) trust the inspection proxy automatically.
4. **Exfiltration and destruction guardrails**: covert channels (unauthorized DNS, raw sockets) are blocked. Read and write/destructive actions are distinguished. Interactive break-glass approval never crashes the agent session.
5. **Deterministic audit**: each session produces a tamper-evident log, and `airlock replay <id>` plus sanitized export work fully offline.
6. **Enterprise-ready extension points**: airlock can load signed, externally managed policy, and its audit-sink interface lets an external system consume events, with no change to the OSS CLI interface.
7. **Toolchain compatibility**: `git`, `cargo`, `npm`, `pip`, `pytest` and `curl` keep working inside allowed boundaries. This includes long-lived child processes (language servers, dev servers, build workers), which inherit the proxy and trust environment automatically and are cleanly terminated as a process group on exit, leaving no orphans holding ports.

### Non-functional bars

| Bar | Target |
|---|---|
| Wrapper startup overhead | < 1.5 ms (target ~0.3–0.8 ms) |
| Per-request proxy + substitution latency | < 1 ms |
| Idle RSS | < 15 MB |
| Distribution | Single static binary; no Docker, no root service, no Python/Node runtime on host |
| Platforms | macOS (Apple Silicon + Intel), Linux (Ubuntu/Debian/RHEL), with identical CLI and policy syntax |
| Failure posture | Fail closed: a proxy, DNS filter, or policy parser error blocks rather than allows |

### Launch and legal requirements

- Apache-2.0 license, a CLA bot configured before the first external PR, `SECURITY.md` from day 1, and a standalone GitHub org with zero employer contamination.
- Install via Homebrew, `cargo install`, and a verified `curl | sh` installer for GitHub Release binaries. Signed cross-platform binaries are built by CI on every version tag.
- README: a 15 s exploit-and-block demo at the top, a reproducible `make bench` comparison against Docker/VM, a 3-line quickstart (`install → init → run`), and presets for `claude-code`, `codex`, and `cursor-agent`.

## Non-Goals

**Enterprise Control Plane: never in this repo.** These belong to the closed-source product and only *extension points* for them live here:
- Centralized fleet policy rollout, central web console, and locking out local overrides
- Short-lived OIDC / zero-static-secret vending (Okta, AWS IAM Identity Center, Vault, GitHub Apps)
- Org-wide audit aggregation and SIEM streaming (Splunk, Datadog, CrowdStrike, S3) and compliance retention
- Org-wide threat intel and a global kill-switch
- SSO / SCIM / RBAC and identity-bound approvals

**Deferred to v0.2+:**
- Windows support
- Web dashboards or any local GUI
- Multi-machine sync
- Deep AST / semantic inspection of agent actions

### Threat model boundary

airlock defends against **prompt-injected or rogue agents acting inside a developer's session**: an agent process (and all its descendants) running with the developer's uid that tries to read secrets, exfiltrate data, escape its filesystem/network boundary, or perform destructive actions.

airlock does **not** defend against:
- a root or kernel compromise (including kernel exploits launched from inside the sandbox — kernel hardening is the OS's job);
- a malicious host user (the developer can always edit policy, approve break-glass prompts, or run the agent without airlock);
- other processes on the host outside the airlock session.

## System Design

*(not yet specified — pending Phase 1 trade-off sketch.)*

## Key Design Decisions

*(not yet specified — pending Phase 1 trade-off sketch.)*

Locked decisions:
- **Language: Rust.** Required by `cargo install` distribution; also fits the static-binary, sub-ms startup, and memory bars.
- **Names:** binary `airlock` (`airlock run -- <cmd>`). Crate `airlock`, falling back to `airlock-cli` with `[[bin]] name = "airlock"` if squatted on crates.io.
- **Extension traits:** `PolicyProvider` and `AuditSink` live in `sandbox-core` with local-file defaults (see Approach §5).

Constraints the open decisions must satisfy: single static binary, macOS+Linux parity, fail-closed, sub-1.5 ms startup, no root or daemon.

## Success Metrics

- **Speed**: `make bench` shows startup < 1.5 ms and idle RSS < 15 MB on reference macOS and Linux hardware, and the results are reproducible by third parties. Falsified if a reviewer's reproduction misses either bar.
- **Containment**: the README demo attack (a prompt-injected agent reads `~/.ssh` / `~/.aws` and exfiltrates via HTTPS or DNS) is blocked on both platforms in CI. Falsified by any working bypass of the default policy.
- **Compatibility**: a CI matrix runs `git`, `cargo`, `npm`, `pip`, `pytest` and `curl` workflows, including a spawned language server or dev server, under the default preset, with no orphaned processes after exit.
- **Adoption**: time-to-protected under 60 s from a clean machine. Proxy signals: GitHub stars and HN front page at launch.
- **Extensibility**: a stub external policy source and a stub audit sink can be added without modifying CLI command definitions.

## References

- Product brief (strategic intent, functional/non-functional/launch requirements) and the enterprise capability split, supplied by the user at project bootstrap (2026-12-09).
