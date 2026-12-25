# muzzle dash: requirements (input to the HLD/LLD pass)

Extracted 2026-12-25 from the user's product discussion. Input only: once the HLD and an LLD carry these, this file is deleted.

## Positioning
- R0. A security and runtime lens over every muzzled agent (Claude Code, Codex, scripts, anything run under `muzzle run`). It is independent of `claude agents`: people use either, both or neither. It doesn't dispatch tasks, show transcripts or reply to agents.

## Session identity
- R1. Every session registers locally with a default name (from its project or worktree directory plus a short ID), the agent command and the project path.
- R2. `muzzle run --name <name> --desc <purpose>` sets them. The dash can rename a session and edit its description live, and the change persists.

## Layout
- R3. Three sections, re-sorted live: Needs attention, Cooking, Idle.
- R4. Needs attention: a pending prompt (rule, target, time left before it fails closed), unresolved guard items, and bursts of denials.
- R5. Cooking: inferred only from what muzzle observes (proxy traffic, the process tree, recent activity), with no transcript reading and no model calls. The statuses asked for: cooking, waiting on a shell, watching a shell command, asking for permission.
- R6. Idle: alive, with no prompt, no running child command and no recent activity.

## Detail panel (selected session)
- R7. Pending prompt detail: rule ID, host, repo and ref, changed CI paths with line counts, and the `git diff` command.
- R8. A live feed of the session's denials and guard events, with plain reasons.

## Approvals
- R9. `a` approves once, `s` approves for the session and `d` denies, answered from the dash. The first answer wins, from the dash or from the session's own terminal, and the other one is dismissed.
- R10. One approval inbox across all sessions. This replaces the "minimal local approval queue" item in the TODO.
- R11. Only a human approves. Approval is never exposed over MCP or to any agent.

## Architecture
- R12. The dash is a thin client over a per-user local socket and event stream, separate from the renderer.
- R13. Later: a read-only `muzzle mcp` (`list_sessions`, `get_denials`, `get_pending_gates`).

## Docs
- R14. The guide explains that wrapping `claude agents` puts all its sessions in one sandbox, and that one `muzzle run` per agent gives each its own. It also shows the dash used next to `claude agents`.

## Not in open source
- Enterprise (closed, HLD Non-Goals): fleet policy, approval routing to other people (Slack, Teams, PagerDuty), SIEM, SSO/SCIM/RBAC, org dashboards, DLP, anomaly detection.
- Pro / B2C (closed, not yet in the HLD): approvals from a phone, Slack or Discord; a hosted relay; sync across one person's machines; long-term history and analytics.
- Never: embedding or multiplexing agents' terminals, web or GUI dashboards.

## Open questions (for the HLD pass)
- Q1. Name: `muzzle dash` or `muzzle ui`.
- Q2. Sessions with no terminal (background, `claude --bg`): today they deny at once. While a dash is running, should they wait for its answer instead? That is the main throughput gain.
- Q3. Prompt timeout: keep 60 s, or allow longer while a dash is watching.
- Q4. The socket must be out of every agent's reach, or an agent could approve its own prompts. Where should it live, and how is a client checked (same user, not sandboxed)?
- Q5. Can "waiting on a shell" and "watching a shell command" be told apart from the process tree alone? Needs a spike.
- Q6. What counts as a denial burst.
- Q7. Should the HLD list the Pro / B2C exclusions next to Enterprise?
