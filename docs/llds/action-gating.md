# Action Gating, Break-Glass & Project Guard

**EARS prefix:** `GATE` · **Crate:** `sandbox-core` (rules, decisions, guard logic), CLI (overlay rendering) · **HLD:** Approach §3; Goal 4; Key Design Decisions (pty relay break-glass, non-interactive fail-closed)

## Context and Design Philosophy

Containment answers *where* the agent can reach. GATE answers *what it may do there* and *who decides when policy doesn't say*. This LLD owns:

1. **Network access decisions** for hosts not in the allowlist (break-glass).
2. **Action classification and gate rules** for requests on intercepted connections (read vs write vs destructive).
3. **The break-glass prompt**: when it appears, what it shows, the choices, timeouts, queuing and rate limits. It is drawn through PROC's pty-relay hook.
4. **The project guard** (D7): protects files that would run code *outside* the sandbox later, such as git hooks and git config.

Guiding principles:

1. **Policy decides first; the human decides the rest; silence means no.** Explicit `deny` is final. Unknown cases ask an interactive developer, and are denied when there is no developer to ask or no answer comes.
2. **Never crash the agent.** A denial is an ordinary HTTP error the agent can read (`403` with a reason). A paused request simply waits.
3. **Prompts can't be forged or forced.** Only airlock draws them, input goes only to airlock while one is open, and an agent can't flood the developer into approving.
4. **No execution of agent-controlled content by the supervisor.** The guard parses git files with a library. It never runs `git`.

## Network Access Decisions

When a `CONNECT` or forward request targets a host with no matching `network.allow` entry, EGR calls `GATE.network_access(descriptor)`. The descriptor holds:
- host and port;
- the requesting process name and pid where known (Linux: from the connect supervisor's published-port record; macOS: unknown);
- whether a credential placeholder was seen (`destination_mismatch`, CRED).

| Situation | Decision |
|---|---|
| Session degraded (AUD-FAIL-003) | `deny` (`audit_degraded`) |
| `network.unknown = "deny"` in policy | `deny` (`not_allowlisted`) |
| Non-interactive session | `deny` (`denied_noninteractive`) |
| The host is on the session overlay (approved earlier in this session) | `allow` |
| Otherwise | **Prompt** (see *Break-Glass Prompt*) |

`network.unknown` defaults to `"prompt"`. **The project layer may set only `"deny"`**, so a repo can make policy stricter but never turn prompting into silent allowing.

## Gate Rules and Action Classification

### Rule schema (`[[gate]]`)

```toml
[[gate]]
id      = "github-delete"
match   = { host = "api.github.com", methods = ["DELETE"] }
class   = "destructive"            # read | write | destructive
action  = "prompt"                 # allow | prompt | deny
reason  = "Deleting GitHub resources"
```

| `match` field | Meaning |
|---|---|
| `host` | Required. POL domain grammar. |
| `methods` | Optional list of HTTP methods. Omitted means any method. |
| `path` | Optional glob over the URL path (`*` within one segment, `**` across segments). |
| `graphql` | Optional `"mutation"` or `"query"`. Requires the request body to be buffered (up to 64 KiB) to read the GraphQL operation type. |
| `git_push` | Optional: `"delete"`, `"protected_ref"` or `"non_fast_forward"` (see *Git push classification*). |

A gate rule matching a host makes EGR **intercept** that host (EGR *Mode*). A rule whose `match` uses `graphql` or `git_push` makes GATE ask EGR to buffer the request body, up to 64 KiB. A body larger than that with such a rule pending is treated as matching (fail closed).

### Evaluation

For each request on an intercepted connection, EGR calls `GATE.evaluate(request)` before CRED substitution:
1. Collect **all** rules whose `match` fits.
2. Pick the most restrictive action: **deny > prompt > allow**.
3. If no rule matches, the request is **allowed**. Gating is opt-in per action. Classification comes from rules, and an unmatched request is unclassified.
4. Apply the session overlay. An `approve_once` or `allow_session` grant for the same (rule id, host, method, path template) lifts `prompt` to `allow`. **Nothing lifts `deny`.**
5. Act: `allow` forwards; `deny` returns `403` with reason `gate_denied:<id>`; `prompt` opens a break-glass prompt.

Every decision is recorded as `gate.decision` (AUD), with rule id, class, outcome and wait time.

### Built-in rules (base layer)

| `id` | Match | Class | Action |
|---|---|---|---|
| `github-rest-delete` | `api.github.com`, `DELETE` | destructive | prompt |
| `github-graphql-mutation` | `api.github.com`, path `/graphql`, `graphql = "mutation"` | write | prompt |
| `git-push-delete` | git hosts, `git_push = "delete"` | destructive | prompt |
| `git-push-protected` | git hosts, `git_push = "protected_ref"` | destructive | prompt |
| `git-push-force` | git hosts, `git_push = "non_fast_forward"` | destructive | prompt |
| `chat-webhooks` | `hooks.slack.com`, `discord.com` path `/api/webhooks/**`, `api.telegram.org`; `POST` | write | prompt |

"Git hosts" are `github.com`, `gitlab.com`, `bitbucket.org`, plus any exact host the user layer adds under `[gate.git] hosts`. Protected refs default to `refs/heads/main`, `refs/heads/master` and `refs/heads/release/**`, configurable in `[gate.git] protected`.

### Git push classification

A git smart-HTTP push is `POST <repo>/git-receive-pack`. The request body begins with pkt-lines `<old-oid> <new-oid> <ref>`. GATE buffers and parses only that command section, which is bounded by the first flush packet and capped at 64 KiB:

- **`delete`:** new-oid is all zeros.
- **`protected_ref`:** the ref matches a protected pattern.
- **`non_fast_forward`:** the old oid is not an ancestor of the new oid. Checked by reading the **local repository** of `{project}` with a git library (read-only object access, no `git` binary, no config-driven execution). If either object is missing locally, or the read fails, the push is treated as `non_fast_forward` (fail closed).

## Break-Glass Prompt

### Presentation (through the PROC pty-relay hook)

1. `pause_output()`, then `overlay()` (PROC-PTY-003).
2. Save the cursor, then draw a framed box at the bottom of the screen:

```
┌─ airlock [K7QF] ───────────────────────────────────────────────┐
│ node (pid 4121) wants to reach  api.example.com:443            │
│ reason: domain not in allowlist                                │
│                                                                │
│ [o] allow once   [s] allow for session   [a] always allow      │
│ [d] deny (default in 60s)                                      │
└────────────────────────────────────────────────────────────────┘
```

   For action prompts, the body shows the class, method, host and path template, and the rule's `reason`. For example: `destructive: DELETE api.github.com/repos/{owner}/{repo}`, with reason `Deleting GitHub resources`.
3. `[K7QF]` is the **session sigil**: 4 random characters, also printed in airlock's startup line. Text the agent printed earlier can't carry the right sigil, so a box without it isn't an airlock prompt.
4. Read **one key** from the developer's terminal (overlay input). Other keys are ignored. After the decision, restore the cursor, call `resume()`, then send `SIGWINCH` to the agent's foreground process group so full-screen agents redraw over the box.

### Choices

| Key | Network access prompt | Action (gate rule) prompt |
|---|---|---|
| `o` | `approve_once`: this request only | `approve_once`: this request only |
| `s` | `allow_session`: host added to the session overlay | `allow_session`: (rule id, host, method, path template) added to the session overlay |
| `a` | `allowlist`: persist `host` (with port, if not 443) to the project's `network.allow` through POL's writer. If POL refuses (POL-PERSIST-002: the file changed since it was trusted), the grant falls back to `allow_session`, and a second overlay shows the diff and the reason. | **Not offered.** A rule's prompt can't be removed from the project layer (most-restrictive-wins), and allowing destructive actions permanently is a policy edit, not a break-glass choice. |
| `d`, `Esc`, `Ctrl-C`, timeout | `deny` | `deny` |

- **Timeout:** 60 s by default, configurable in user config (10–600 s).
- **Waiting.** While a prompt is open, the request waits. EGR holds the client connection, and the agent's client sees latency, not an error.

### Queuing, deduplication and rate limits

- **One prompt at a time.** Further prompts queue in arrival order.
- **Deduplication.** Requests with the same decision key arrive while a prompt for that key is pending or queued: the host for network prompts, (rule id, host, method, path template) for action prompts. They all wait on that one prompt and receive its decision.
- **Repeated denials.** After the developer denies the same key twice in a session, later requests for it are denied without prompting (`auto_denied_repeat`).
- **Flood guard.** More than **10 prompts in 60 s** switches the session to automatic denial of everything that would prompt, for the next 5 minutes, with one notice on the overlay: `airlock: too many requests needing approval; auto-denying for 5 min`. A prompt-injected agent can't wear the developer down with a flood of approvals.
- **Queue cap.** At most 32 queued keys. Beyond that, new prompt-requiring requests are denied with `prompt_queue_full`.

### Non-interactive sessions

Every request that would prompt is denied immediately with reason `denied_noninteractive`. The `403` body names the host or rule and how to allow it in policy.

## Project Guard (D7)

### Why

The agent can write anywhere in `{project}`, and Landlock can't deny paths inside it (LNX). Some project files cause code to run **outside** the sandbox the next time the developer acts: a git hook when they commit, a `core.fsmonitor` command on their next `git status`. The guard turns those writes into reviewed changes.

### Guarded files

| Category | Paths | On change |
|---|---|---|
| **Git hooks** | The effective hooks directory: `core.hooksPath` if it resolves inside `{project}` (e.g. `.husky/`), otherwise `<gitdir>/hooks/`. Every file in it. | **Quarantine immediately.** |
| **Git config** | `<gitdir>/config`, plus every file pulled in through `include.path`/`includeIf.*.path` that resolves inside `{project}`. | **Revert dangerous keys immediately.** |
| **Run-on-open files** | `.vscode/tasks.json`, `.vscode/settings.json`, `.envrc`, `.idea/workspace.xml` | **Review at session end** (not reverted during the session). |

`<gitdir>` is resolved at session start. If `.git` is a file (worktree or submodule) and points outside `{project}` into a location the agent can't write, the hooks and config there need no guard. If no git repository exists, only run-on-open files are guarded.

**Dangerous git config keys:**
- `core.fsmonitor`, `core.hooksPath`, `core.sshCommand`, `core.pager`, `core.editor`, `core.askPass`, `core.gitProxy`
- `sequence.editor`, `diff.external`, `credential.helper`, `gpg.program`, `gpg.*.program`
- `include.path`, `includeIf.*.path`
- every key under `alias.*`, `filter.*.*`, `diff.*.textconv`, `diff.*.command`, `merge.*.driver`, `remote.*.uploadpack`, `remote.*.receivepack`, `url.*.insteadOf`, `url.*.pushInsteadOf`

Other keys pass, so `git remote add` and `git push -u` keep working. Examples: `remote.*.url`, `remote.*.fetch`, `branch.*.remote`, `branch.*.merge`, `user.*`, `core.autocrlf`.

### Mechanism

- **Snapshot at session start.** For each guarded file, record its bytes (hooks and config) or its hash (run-on-open files), plus mode and inode. Snapshots of hook and config bytes are copied to `<state dir>/guard/<session>/`. Parsing uses a git-config library: no execution, no includes resolved outside `{project}`.
- **Watching.**
  - Linux: inotify on the hooks dir, `<gitdir>`, the dirs of included config files, `.vscode/` and `{project}` (watching `IN_CREATE`, `IN_MODIFY`, `IN_ATTRIB`, `IN_MOVED_TO`, `IN_CLOSE_WRITE`).
  - macOS: kqueue `EVFILT_VNODE` on the same directories and files. Directory watches catch atomic rename-over writes, such as git's `config.lock` → `config`.
- **Quarantining a hook.** When a hook file appears, changes content, or gains an execute bit:
  1. Move it to `<gitdir>/airlock-quarantine/<session>/<name>` without following symlinks.
  2. Restore the snapshot version, if there was one, with its original mode.
  3. Record a `guard.quarantine` audit event.
- **Reverting config.** When a guarded config file changes:
  1. Parse the new content.
  2. If any dangerous key was added, removed or changed relative to the snapshot, rewrite the file with those keys restored to their snapshot values. Benign changes in the same write are kept, and formatting outside the reverted keys is preserved. The write is atomic (temp file plus rename).
  3. Record `guard.revert` with the key names. Values are not recorded, because they may hold credentials such as `credential.helper` arguments.
- **Final sweep.** At shutdown, before PROC restores the terminal, every guarded file is compared against its snapshot again and the same actions are applied. Changes missed by the watcher are still caught.
- **Leftovers from a crash.** At session start, if `airlock-quarantine/` holds items from a session with no seal (a crash), the developer is told how many items and how to run `airlock guard review <session>`.

**Residual window.** Between the agent's write and the watcher's reaction (milliseconds), a developer running `git commit` in *another* terminal could execute the new hook. This is documented. Closing it would need a deny inside `{project}`, which Landlock can't express.

### Session-end review

**Interactive:** after the final sweep, if anything was quarantined, reverted, or a run-on-open file changed, an overlay lists each item with a short diff:
- **Quarantined hooks and reverted keys** default to **keep blocked**. The developer can restore the agent's version item by item (`r`), which writes it back and records `guard.restored`.
- **Run-on-open files** default to **keep** (they weren't reverted). The developer can revert to the snapshot (`v`).

**Non-interactive:** no overlay. The stderr summary names the counts and `airlock guard review <session>`, and items stay blocked.

## Decisions & Alternatives

| Decision | Chosen | Alternatives Considered | Rationale |
|----------|--------|------------------------|-----------|
| Unknown hosts | Prompt (interactive), deny (non-interactive); `network.unknown` may only tighten in the project layer | Always deny | The break-glass requirement, without letting a repo relax it. |
| Rule conflicts | Most restrictive wins; nothing lifts `deny` | First match wins | Order-independent and safe under layer merging. |
| Unmatched intercepted requests | Allow | Prompt all writes | Prompting every POST to an LLM API would make the tool unusable. Gating is explicit, by rules. |
| "Always" for action prompts | Not offered | Persist an allow rule | Can't override a higher-layer prompt rule. Permanent destructive approval belongs in policy, not a keypress. |
| Prompt integrity | Session sigil, input captured by the overlay, flood guard, repeat auto-deny | None | Prevents spoofing and approval fatigue. |
| Force-push detection | Local ancestry check via a git library; missing objects mean `non_fast_forward` | Server-side only; skip | The only signal available at the proxy. Fail closed. |
| Guard enforcement | Watch + immediate quarantine/revert + final sweep + review | Deny inside `{project}`; review only at end | Landlock can't deny there. Reverting immediately shrinks the window for unsandboxed execution to milliseconds. |
| Config revert granularity | Dangerous keys only | Whole file | Keeps legitimate `git remote add` and `push -u` working. |

## Open Questions & Future Decisions

### Cascade needed (POL, AUD)
1. **POL schema:**
   - `network.unknown` (`"prompt"` | `"deny"`; project layer `"deny"` only);
   - the `[[gate]]` `match` fields above;
   - `[gate.git]` (`hosts`, `protected`);
   - prompt timeout and guard settings in the user layer.
2. **AUD event types:** `guard.quarantine`, `guard.revert`, `guard.restored`, and `guard.review` (outcome per item). These aren't in AUD-EVT-008 yet.

### Deferred
1. Rule packs for cloud CLIs (GCP and Azure REST deletes). AWS needs SigV4-aware parsing, which also blocks credential substitution (CRED).
2. GraphQL inspection beyond the operation type, such as specific mutation names.
3. Gating local destructive actions (e.g. `rm -rf` outside git). Deep AST inspection is a v0.2+ non-goal.

## References

- HLD: Approach §3; Goal 4; Key Design Decisions
- PROC: PROC-PTY-003 (pause/overlay/resume), shutdown ordering
- EGR: network-access and evaluate call points, interception trigger, body buffering
- CRED: `destination_mismatch` signal
- POL: POL-PERSIST-001/002 (allowlist persistence and fallback), `[[gate]]` shape, named-entry merge
- AUD: `gate.decision`, AUD-FAIL-003
- LNX: inability to deny inside `{project}` (motivation for the guard)
