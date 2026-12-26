# muzzle dash — EARS Specs

**LLD:** `docs/llds/dash.md` · **Prefix:** `DASH`

Terms used throughout:
- **Run dir**: `<state dir>/run/`, or the fallback chosen under DASH-REG-002.
- **Client**: a process connected to a session's control socket that has passed DASH-SEC-001..004.
- **Connected dash**: an accepted client of this session that is still connected.
- **Live session**: a session whose `<id>.lock` can't be locked by another process.
- **Model hosts**: the hosts the agent's preset names as its model API (`claude-code`: `api.anthropic.com`; `codex`: `api.openai.com`, `chatgpt.com`).

## Registration

- [x] **DASH-REG-001**: Before spawning the agent, the system shall create the run dir with mode `0700` if it is missing, then make the session's entries so that each appears complete, in this order: `<run dir>/<session id>.lock`, created under a temporary name, locked with an exclusive close-on-exec `flock` held for the session's lifetime, and renamed into place; `<run dir>/<session id>.json`, through an exclusively created temp file renamed into place; and the control socket, bound under a temporary name, set to mode `0600` and listening before it is renamed to `<run dir>/<session id>.sock`. A visible lock is always held, and a visible socket always has its facts and accepts connections.
- [x] **DASH-REG-002**: When `<state dir>/run/<session id>.sock` would exceed the platform's `sun_path` length (104 bytes on macOS, 108 on Linux), the system shall use `<Darwin user temp dir>/muzzle-run/` on macOS, or `$XDG_RUNTIME_DIR/muzzle/` on Linux when `$XDG_RUNTIME_DIR` is set, owned by the user and mode `0700`, and write the chosen path to `<state dir>/run-dir`.
- [x] **DASH-REG-003**: If no run dir under DASH-REG-002 gives a short enough path, or binding fails, then the system shall start the session without a control socket, print one warning naming the cause, and record it in `sandbox.applied`.
- [x] **DASH-REG-004**: The system shall write to `<id>.json` exactly: session ID, sigil, name, description, project path, the agent command's `argv[0]` basename, its argument count, supervisor pid, start time, and whether the session is interactive. It shall never write the agent's arguments.
- [x] **DASH-REG-005**: When the session shuts down, after the audit log is sealed, the system shall remove its `.sock`, `.json` and `.lock` entries.
- [x] **DASH-REG-006**: When a starting session or a dash finds entries (`.sock`, `.json` or `.lock`) of a session whose `.lock` it can lock or that has no `.lock`, the system shall remove that session's entries and its temporary files (names starting `.<session id>.`), and shall remove a temporary file whose session has no entries once it is older than 60 s. It shall not remove the entries or temporary files of a live session, even when connecting to its socket fails.

## Names

- [x] **DASH-NAME-001**: The system shall name a session, by default, after its project directory's basename; when another live session already has that name, it shall append `·` and the session sigil.
- [x] **DASH-NAME-002**: `muzzle run` shall accept `--name <text>` (1–40 characters) and `--desc <text>` (0–120 characters). If a value is outside its length range, then the system shall print usage and exit 2.
- [x] **DASH-NAME-003**: The system shall store and send names and descriptions with control, bidi and zero-width characters escaped as `\u{…}` (GATE overlay sanitizing), and count their length after escaping.
- [x] **DASH-NAME-004**: When a client sends `rename`, the system shall apply DASH-NAME-002's length rules (answering `error {code: "invalid"}` when they fail), rewrite `<id>.json` through an exclusive temp file renamed into place, record `session.renamed` with the old and new name and description, and send `renamed` to every client.
- [x] **DASH-NAME-005**: The system shall include the session's final name and description in its `sessions/index.jsonl` entry (AUD-ANCHOR-002), and `muzzle sessions` shall show the name.

## Protocol

- [x] **DASH-PROTO-001**: The system shall accept from clients the types `hello`, `answer`, `rename`, `ack` and `flood_override`, and exchange messages on the control socket as UTF-8 JSON objects, one per line, each with a `type` field. If a line exceeds 64 KiB, is not a JSON object, or has an unknown `type`, then the system shall send `error {code: "protocol"}` and close the connection.
- [x] **DASH-PROTO-002**: If a client's first message is not `hello`, or doesn't arrive within 2 s of connecting, then the system shall close the connection and record `dash.refused` with reason `protocol` or `timeout`.
- [x] **DASH-PROTO-003**: If a client's `hello` carries a protocol major version different from the session's, then the system shall send `error {code: "version"}` naming both versions, close the connection, and record `dash.refused` with reason `version`.
- [x] **DASH-PROTO-004**: When a client is accepted, the system shall send `welcome` with the session's `<id>.json` facts, its status (DASH-STAT-001), every queued and shown prompt, its unacknowledged attention items, and its last 50 feed entries, before any other message.
- [x] **DASH-PROTO-005**: While a client is connected, the system shall send `prompt.open` when a prompt is queued, `prompt.close` with its outcome and `via` when it resolves, `feed` for each denial and guard event, `status` when the section or detail changes, and `ended` with the exit status and summary counts when the session ends.
- [x] **DASH-PROTO-006**: The system shall send in `prompt.open` the prompt's ID, kind, class, rule ids, host, port, method, path, reasons and details with the same sanitizing and caps as the terminal overlay (GATE overlay rules, GATE-CH-008), and the milliseconds remaining until its deadline at the time of sending; never a wall-clock deadline.

## Security of the Channel

- [x] **DASH-SEC-001**: The system shall keep the run dir and every fallback under DASH-REG-002 unreadable, unlistable and unconnectable from inside every session's sandbox, on macOS by the Seatbelt profile and on Linux by Landlock and the connect supervisor.
- [x] **DASH-SEC-002**: When accepting a connection, the system shall read the peer's uid and pid from the socket (`getpeereid` and `LOCAL_PEERPID` on macOS, `SO_PEERCRED` on Linux) and refuse a peer whose uid differs from the session's, recording `dash.refused` with reason `uid`.
- [x] **DASH-SEC-003**: When accepting a connection, the system shall refuse a peer that is sandboxed (macOS: `sandbox_check(pid, NULL, 0)` reports a sandbox; Linux: `/proc/<pid>/status` shows `Seccomp: 2` or `NoNewPrivs: 1`), or whose status can't be read, recording `dash.refused` with reason `sandboxed`, after sending `error {code: "sandboxed"}`; the dash shall then print that it runs under a sandbox (on Linux naming seccomp or no-new-privileges) and must be started from an ordinary terminal. On Linux the check sees the process that called `connect()`: a connect the session's connect supervisor makes on an agent's behalf names the supervisor, so such a peer is refused by the token (DASH-SEC-004), not by this check.
- [x] **DASH-SEC-004**: When a `hello` arrives, the system shall read `<state dir>/run/dash.token` and compare it with the `hello` token in constant time. If the file is missing, isn't 32 bytes, or doesn't match, then the system shall close the connection and record `dash.refused` with reason `token`.
- [x] **DASH-SEC-005**: When `muzzle dash` starts and `dash.token` is missing, the system shall create it with `O_CREAT|O_EXCL|O_NOFOLLOW`, mode `0600`, holding 32 bytes from the OS random source. When the exclusive create fails with `EEXIST`, it shall read the existing file, retrying for up to 1 s while it holds fewer than 32 bytes.
- [x] **DASH-SEC-006**: The system shall never put the dash token, the run dir path or the control socket path in any agent's environment, argument list or a file the sandbox can read.
- [x] **DASH-SEC-007**: The system shall record `dash.connected` when it accepts a client and `dash.disconnected` with reason `closed`, `slow` or `shutdown` when one leaves.

## Prompts from the Dash

- [x] **DASH-PR-001**: When a client sends `answer` for a queued or shown prompt, the system shall resolve that prompt with the choice (`approve_once`, `allow_session`, `allowlist`, `deny`) with the same effects as the same choice at the terminal (GATE choices), including a `deny` counting toward GATE-Q-007's repeated-denial rule, and record `via: "dash"` in its `gate.decision`.
- [x] **DASH-PR-002**: The system shall resolve each prompt with the first answer it receives from the terminal or any client, send `prompt.close` to every client, and answer a later `answer` for it with `error {code: "closed"}`.
- [x] **DASH-PR-003**: When a dash answer resolves the prompt shown on the terminal, the system shall close the overlay as for a terminal decision and show the next queued prompt.
- [x] **DASH-PR-004**: If a client sends `answer` with `allowlist` for an action prompt, then the system shall send `error {code: "invalid"}` and leave the prompt open.
- [x] **DASH-PR-005**: While at least one dash is connected to a non-interactive session, the system shall queue a request that would prompt and wait for an answer, instead of denying it with `denied_noninteractive`.
- [x] **DASH-PR-006**: When a prompt is queued while at least one dash is connected, the system shall set its deadline to `[dash] prompt_timeout` after that moment (default 300 s, 10–3600 s, user config only), and the terminal overlay shall count down to that deadline. A dash connecting later shall not change the deadline of a prompt already queued.
- [x] **DASH-PR-007**: When the last connected dash disconnects while prompts are queued or shown, the system shall, in a non-interactive session, deny each with reason `dash_disconnected`; in an interactive session, give the prompt shown on the terminal a deadline of `[gating] prompt_timeout` after it was shown, denying it at once with reason `timeout` if that has passed, and give each queued prompt GATE's timeout from when it is shown.
- [x] **DASH-PR-008**: While a dash is connected, the system shall keep a prompt's deadline unchanged across `SIGTSTP` and `SIGCONT`.
- [x] **DASH-PR-009**: The system shall record `via` in every prompt's `gate.decision`: `terminal` for a terminal decision, `dash` for a client's, and `system` for `timeout`, `shutdown`, `audit_degraded`, `cancelled` and `dash_disconnected`.
- [x] **DASH-PR-010**: The plain reason for `dash_disconnected` in text the agent reads shall be `the dashboard closed before anyone answered`.
- [x] **DASH-PR-011**: When a client sends `flood_override` while the flood guard is active, the system shall end the auto-deny period as GATE-Q-009 does for `k`, and record `gate.decision` with outcome `flood_override` and `via: "dash"`.

- [x] **DASH-PR-012**: The system shall count a prompt queued while a dash is connected as shown for GATE-Q-008's flood guard, whether or not the terminal showed it.
- [x] **DASH-PR-013**: While the session is degraded (AUD-FAIL-003), the system shall still accept clients, put the session in Needs attention with the detail `audit log failing`, and answer every `answer` with `error {code: "degraded"}`; it shall not record `dash.connected` or `dash.disconnected` while it can't write its log.

## Status

- [x] **DASH-STAT-001**: The system shall put a live session in **Needs attention** while it has a queued or shown prompt, an unacknowledged denial burst, an unresolved guard item of its own, an active flood guard, or a degraded audit log; otherwise in **Working** while, within the last 10 s, a request to a model host was in flight, any request went through the proxy, or its process tree used more than 2 % of one CPU on average, counting the CPU of descendants that have already exited and been reaped; otherwise in **Idle**.
- [x] **DASH-STAT-002**: The system shall treat a request to a model host as in flight from the moment its request headers are forwarded until its response body ends or its connection closes, and shall count tunneled connections only as requests.
- [x] **DASH-STAT-003**: The system shall set the status detail to `thinking` while a model request is in flight; otherwise, while a descendant process started after the last model request is alive, to `running: <name> (<age>)` for the newest such process, with the name sanitized and at most 40 characters; otherwise empty.
- [x] **DASH-STAT-004**: While a dash is connected, the system shall sample the process tree's CPU time once a second (`proc_pid_rusage` on macOS, `/proc/<pid>/stat` on Linux). While none is connected, it shall not sample.
- [x] **DASH-STAT-005**: The system shall raise a denial burst when 3 or more denials with the same rule id (action denials) or the same host (network denials) occur within 60 s. When a client sends `ack` for it, the system shall clear it and count toward a new burst for that rule or host only denials after the acknowledgment.

## The Dash Process

- [x] **DASH-UI-001**: If `muzzle dash` is started inside a muzzle session, then the system shall print a one-line reason and exit 2.
- [x] **DASH-UI-002**: The dash shall watch the run dir (kqueue on macOS, inotify on Linux) and rescan it every 2 s, connect to every live session's socket, and show a session started after the dash within 2 s of its socket being bound.
- [x] **DASH-UI-003**: When a connection to a live session drops, the dash shall reconnect with backoff starting at 100 ms and doubling to at most 5 s, until the session is no longer live.
- [x] **DASH-UI-004**: The dash shall list sessions in three sections in this order: Needs attention, Working, Idle, then ended sessions dimmed with their exit status and summary counts (`1 prompt`, `2 prompts`) until dismissed with `x` or the dash exits. Within a section, it shall order sessions by the time they entered it, oldest first.
- [x] **DASH-UI-005**: The dash shall show for each session its name, agent command name, section, status detail (none on Idle rows), sigil and age, and for the selected session its queued and shown prompts in full and its last 50 feed entries.
- [x] **DASH-UI-006**: The dash shall answer the selected prompt with `o` (`approve_once`), `s` (`allow_session`), `a` followed by `Enter` (`allowlist`, network prompts only; any other key cancels) and `d` (`deny`). It shall ignore those keys for a prompt until it has been visible and selected for 400 ms, and shall never send an answer for a prompt other than the one selected and visible when the key was pressed.
- [x] **DASH-UI-007**: The dash shall bind `↑`/`↓` and `k`/`j` to session selection, `Tab` to cycling the selected session's prompts, `r` to rename, `e` to edit the description, `x` to acknowledge or dismiss, `F` (shift-f) to sending `flood_override` for the selected session while its flood guard is active (after the 400 ms guard of DASH-UI-006), `?` to help, and `q` to quit. `x` on a guard item hides it in this dash only and doesn't resolve it. When `q` is pressed while any session has a queued or shown prompt, the dash shall ask for confirmation.
- [x] **DASH-UI-008**: The dash shall use the alternate screen and raw mode, and restore the terminal on every exit path, including a panic and `SIGINT`, `SIGTERM` and `SIGHUP`.
- [x] **DASH-UI-009**: The dash shall draw every session-supplied string with control, bidi and zero-width characters escaped, whatever the session sent.
- [x] **DASH-UI-010**: When a session opens a prompt (`prompt_open`, or a `welcome` carrying prompts) while the selected session has no open prompt and no rename, description or confirmation is in progress, the dash shall select that session and its first prompt, starting the 400 ms guard of DASH-UI-006 from the move; otherwise the selection shall stay where it is.

## Event Stream

- [x] **DASH-EVT-001**: The system shall hand events to clients through a fan-out that never blocks the proxy, GATE or the guard, with a queue of at most 1 024 messages per client. When a client's queue is full, it shall disconnect that client with reason `slow`.
- [x] **DASH-EVT-002**: If a ninth client connects while 8 are connected, then the system shall send `error {code: "busy"}` and close the connection.
- [x] **DASH-EVT-003**: While no client is connected, the system shall buffer no events for clients.

## Non-Functional

- [ ] **DASH-PERF-001**: A prompt queued in a session shall appear in a connected dash within 100 ms at the median of 50 prompts, end to end, on the reference benchmark hardware.
- [ ] **DASH-PERF-002**: With 100 live sessions and no events, the dash shall use under 1 % of one CPU averaged over 60 s and under 30 MB RSS.
- [ ] **DASH-PERF-003**: With one dash connected, the proxy's per-request latency at the median shall rise by no more than 5 % against the same session with none, over 1 000 requests through the bench's request loop.
- [ ] **DASH-PERF-004**: With no dash connected, a session's idle RSS shall stay under the HLD's 15 MB.
