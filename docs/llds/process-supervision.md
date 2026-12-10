# Process Supervision

**EARS prefix:** `PROC` · **Crate:** `sandbox-core` (spawn contract, lifecycle state machine), `sandbox-linux` / `sandbox-macos` (tracking back-ends) · **HLD:** Goal 7 (toolchain compatibility incl. long-lived children), System Design → Linux/macOS containment (processes), Key Design Decisions (pty relay, macOS best-effort cleanup)

## Context and Design Philosophy

Coding agents spawn long-lived helpers: language servers, dev servers, file watchers, `cargo` build workers. When a session ends, none of them may outlive it, holding ports open or continuing to act. While the session runs, they must inherit the same sandbox, proxy settings and trust environment as the agent itself.

This LLD owns:
- the **spawn sequence**: pty, environment and sandbox application order;
- the **pty relay** between the developer's terminal and the agent, including the pause/overlay hook GATE uses;
- **signal handling and forwarding**;
- **descendant tracking** and **termination** at session end;
- the macOS **port sweep**;
- the **exit-code contract**.

Guiding principles:

1. **Nothing outlives the session.** On Linux this is guaranteed through the subreaper while the supervisor is alive. On macOS it is best-effort, backed by the port sweep (HLD).
2. **Children inherit everything automatically.** Inheritance is the OS default for environment, sandbox and pty. Nothing has to be re-applied per child.
3. **The terminal is always restored.** Raw mode, the alternate screen and cursor state are restored on every exit path, including panics and fatal signals that can be caught.
4. **Transparent exit status.** airlock exits with the agent's status, so `airlock run -- cmd` is a drop-in for `cmd` in scripts.

## Spawn Sequence

```
supervisor (main thread)
  1. resolve policy (POL); open audit (AUD); prctl(PR_SET_DUMPABLE,0) [Linux]; start proxy (EGR)
  2. Linux: prctl(PR_SET_CHILD_SUBREAPER, 1)
  3. if interactive: openpty(); set master non-blocking; copy the developer's termios and winsize to the slave
  4. socketpair() for the child→supervisor handshake
  5. fork()
     child:
       a. setsid(); if pty: ioctl(slave, TIOCSCTTY); dup2 slave → 0,1,2; close master
          else: keep the inherited stdin/stdout/stderr
       b. Linux: prctl(PR_SET_PDEATHSIG, SIGKILL); if getppid() != supervisor pid → _exit (the supervisor died before step a)
       c. apply sandbox (LNX: NO_NEW_PRIVS → Landlock → seccomp, send listener fd; MAC: sandbox_init)
       d. wait for the supervisor's "go" on the socketpair
       e. execve(agent, argv, env)   — on failure: write errno to the socketpair, _exit(127)
     supervisor:
       f. receive the listener fd (Linux), start the notification thread, send "go"
       g. read the socketpair: EOF (exec succeeded, CLOEXEC) or errno (exec failed → abort the session with that error)
  6. enter the run loop: relay I/O, handle signals, track descendants, wait for the agent to exit
```

- **`fork` happens on the main thread**, and that thread lives until cleanup finishes. `PR_SET_PDEATHSIG` fires when the *thread* that forked exits, not the process, so forking from a worker thread could kill the agent early.
- **Between `fork` and `exec`, the child is async-signal-safe only:** no allocation and no locks. Everything it needs, from paths and the profile text to the BPF program and the env array, is prepared before `fork`.
- **Environment.** The agent's environment is the supervisor's environment, minus the variables CRED strips, plus the variables EGR, CRED and LNX/MAC contribute: proxy variables, CA variables, `GIT_CONFIG_*`, placeholders and `TMPDIR`. PROC assembles the result but owns none of those variables.
- Children inherit the environment through normal `exec`. A child that clears its environment (`env -i`) loses the proxy variables. Its direct connections are then **denied** by the kernel layer, which is fail-closed, not a bypass.

## Interactivity and the Pty Relay

- A session is **interactive** when stdin **and** stdout are both TTYs and `--non-interactive` is not set. Only interactive sessions get a pty, and only they can show break-glass prompts (GATE).
- **Relay loop.** It uses a single `poll`/`kqueue` loop on the main thread:
  - developer's terminal (in raw mode) → pty master
  - pty master → developer's stdout
  - `SIGWINCH` → `TIOCSWINSZ` on the master
- **Pause and overlay hook (for GATE).**
  - `pause_output()` stops copying master → stdout, and buffers agent output up to 1 MiB. Beyond that, the relay stops reading the master and the agent's writes block.
  - `overlay()` hands the developer's terminal to GATE: raw input and output, cursor save and restore.
  - `resume()` flushes the buffer and restarts copying.

  Input from the developer goes to GATE, not the agent, while an overlay is active. GATE owns what is drawn.
- **Terminal restore.** On entry the relay saves the developer's termios. It restores it on normal exit, on error, on panic (through an unwind guard), and from the handlers for `SIGTERM`, `SIGINT` and `SIGHUP`. `SIGKILL` can't be handled, and the README documents `reset` for that case.
- **Non-interactive sessions** have no pty and no relay. The agent's stdio are the inherited file descriptors, with no copying overhead.

## Signals

| Signal to airlock | Interactive (pty) | Non-interactive |
|---|---|---|
| `SIGINT` (Ctrl-C) | Not received: in raw mode Ctrl-C is a byte that goes to the pty, and the kernel signals the agent's foreground process group. | Forwarded to the agent's process group. |
| `SIGTERM`, `SIGHUP`, `SIGQUIT` | Forwarded to the agent's process group, then session shutdown begins. | Same. |
| `SIGTSTP` / `SIGCONT` | Ctrl-Z is a byte to the pty, so the agent's own job control handles it. airlock is not suspended. | Forwarded. |
| `SIGWINCH` | Propagated to the pty. | n/a |
| `SIGPIPE` | Ignored. Write errors are handled as I/O errors. | Same. |

The agent can't signal airlock (LNX seccomp filtering, MAC `target same-sandbox`).

## Descendant Tracking

### Linux

- **Subreaper.** With `PR_SET_CHILD_SUBREAPER`, every orphaned descendant, including double-forked or `setsid()` daemons, is re-parented to the supervisor and can't escape to init while the supervisor lives. No polling is needed during the session.
- **Enumeration at cleanup.** Starting from the supervisor's pid, airlock walks `/proc/<pid>/task/<tid>/children` recursively. The supervisor itself is outside the sandbox, so it can read `/proc`.
- **Reaping.** A `SIGCHLD` handler (via `signalfd` or a self-pipe) reaps re-parented orphans during the session with `waitid(P_ALL, WNOHANG)`, so zombies don't build up. The agent's own exit status is captured when its pid is reaped.
- **If the supervisor itself dies** (SIGKILL, OOM): `PDEATHSIG` kills the agent, the direct child. Grandchildren are re-parented to init or the next subreaper and survive. With the connect supervisor gone, every trapped syscall returns `ENOSYS`, so the survivors are network-dead. Still, this is a **documented gap** (see Open Questions).

### macOS

- **Event tracking.** A kqueue `EVFILT_PROC` registration with `NOTE_FORK | NOTE_EXEC | NOTE_EXIT` is made on each known pid.
  - On `NOTE_FORK`, `proc_listchildpids(pid)` finds the new child. airlock registers it, then immediately enumerates its children recursively, to close the window in which a child forks before it is registered.
  - On `NOTE_EXIT`, the pid is removed.
- **Known escape.** A process that forks a grandchild and exits before the supervisor handles `NOTE_FORK` leaves that grandchild re-parented to launchd and untracked. The window is short but real (HLD: best-effort).
- **Listener ledger.** Every tracked pid's sockets are sampled with `proc_pidinfo(PROC_PIDLISTFDS)` + `proc_pidfdinfo(PROC_PIDFDSOCKETINFO)`:
  - on `NOTE_FORK` and `NOTE_EXEC`,
  - and on a 1 s timer while the session runs.

  Every TCP listening port seen is recorded with its pid and process start time.

### Suspected escapes (macOS)

At cleanup, airlock scans all processes (`proc_listallpids`) for ones that are:
- owned by the same uid,
- re-parented to launchd (ppid 1),
- started after the session began,
- reported as sandboxed by `sandbox_check(pid, NULL, SANDBOX_FILTER_NONE)`.

These are recorded as `proc.cleanup.suspected_escapes` in the audit log and named in a stderr notice. **They are not killed**, unless the port sweep identifies them (below), because the heuristic can match unrelated sandboxed apps.

## Session Shutdown

Triggers:
- the agent process exits;
- airlock receives `SIGTERM`, `SIGHUP` or `SIGQUIT`;
- the pty master reaches end-of-file (the terminal was closed).

Sequence:

1. **Stop accepting new work.** The proxy refuses new connections, and the connect supervisor denies new connects.
2. **Graceful phase.** `SIGTERM` goes to every tracked descendant and to the agent's process group. airlock waits up to the **grace period** (default 2 s, configurable in user config, between 0 and 30 s) for them to exit, reaping as they go.
3. **Forced phase.** `SIGKILL` goes to every survivor. On Linux, airlock re-enumerates and kills repeatedly until no descendants remain, capped at 50 rounds, because a process can fork between enumeration and kill. Where a delegated cgroup exists, it uses `cgroup.kill` instead (Deferred).
4. **macOS port sweep.** For each listener-ledger entry: if a process owned by the same uid, started after the session began, is still listening on that port, airlock kills it (`SIGTERM`, a 500 ms grace period, then `SIGKILL`). Matching on start time means a pre-existing host process is never killed, even one that later reused the same port.
5. **Report.** `proc.cleanup` (AUD) records every process terminated (pid, name, signal), every port-sweep kill, and suspected escapes.
6. **Hand-off.** Control passes to the CLI to restore the terminal, seal the audit log, and exit.

## Exit Status

- If the agent exited normally, airlock exits with the agent's status.
- If it was killed by a signal, airlock exits with `128 + signo`.
- If the agent could not be executed (step 5g), airlock exits with `127` for not found and `126` for not executable, matching shell conventions.
- Abort codes for airlock's own failures (policy, kernel, audit-seal) are owned by the CLI LLD, which must keep them separate from these codes.

## Decisions & Alternatives

| Decision | Chosen | Alternatives Considered | Rationale |
|----------|--------|------------------------|-----------|
| Linux containment of the process tree | Subreaper + `PDEATHSIG` + kill until none remain | PID namespace; cgroup v2 required | A PID namespace needs a user namespace (rejected in the HLD). Delegated cgroups aren't universally available (CI, containers, non-systemd). Kept as an optional extra. |
| macOS tracking | kqueue `NOTE_FORK` + immediate recursive enumeration + listener ledger + port sweep | Endpoint Security; private coalition APIs; polling only | ES needs an entitlement. Coalitions are private and launchd-managed. Polling alone misses short-lived forks. |
| Killing suspected escapes | Report only, unless the port sweep matches | Kill all heuristic matches | False positives would kill the developer's unrelated sandboxed apps. |
| Pty | Supervisor-owned pty, only when stdin and stdout are both TTYs | Always a pty; never a pty | Required for break-glass overlays (HLD). Skipping it when not interactive avoids overhead and pty side effects in CI pipes. |
| Grace period | 2 s default, 0–30 s configurable | Immediate `SIGKILL` | Lets dev servers and LSPs flush state. Bounded so exit stays quick. |
| Exit status | Pass through; `128 + signo`; `126`/`127` | Fixed airlock codes | Drop-in behavior for scripts and CI. |

## Open Questions & Future Decisions

### Open (need user decision)
1. **Definition of "interactive".** POL's specs define non-interactive as "`--non-interactive`, or stdin is not a TTY". The pty relay needs **both** stdin and stdout to be TTYs, so `airlock run -- claude -p … > out.txt` has no relay and therefore can't show a prompt. Proposal: define interactive in one place, as "stdin and stdout are TTYs and `--non-interactive` is not set". The CLI LLD would own the term, and POL's specs would be updated to match. This is a cross-segment change to Batch 1.
2. **Orphans when the supervisor itself dies** (Linux, no cgroup). Options:
   - accept and document it: survivors are network-dead because trapped syscalls return `ENOSYS`, but they can still write to the project;
   - add a sweep at the next session start for processes carrying a session marker;
   - require cgroup delegation when available.

   Recommendation: accept and document for v1. Adopt cgroups in v0.2.

### Deferred
1. **cgroup v2 placement.** When the supervisor's cgroup is writable and delegated (systemd user sessions), move the agent into a child cgroup to get atomic `cgroup.kill` and optional resource limits.

## References

- HLD: Goal 7; Linux/macOS containment; pty-relay decision
- LNX: `PDEATHSIG` handshake, listener fd hand-off, signal isolation, `ENOSYS` on supervisor death
- MAC: `sandbox_init` before `exec`; `target same-sandbox` signals
- GATE: pause/overlay hook consumer
- AUD: `proc.exit`, `proc.cleanup`
- CLI: abort exit codes, ownership of the "interactive" term
