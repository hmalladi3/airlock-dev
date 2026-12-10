# macOS Sandbox

**EARS prefix:** `MAC` · **Crate:** `sandbox-macos` · **HLD:** System Design → macOS containment; Key Design Decisions (Option A, macOS trust)

## Context and Design Philosophy

This LLD turns a `ResolvedPolicy` (POL) into a **Seatbelt** (SBPL) profile and applies it to the agent before `exec`. It needs no root, no entitlements, no System Extension and no Endpoint Security. Seatbelt is the same kernel sandbox (`Sandbox.kext`) that Apple uses for its own services, and Chrome, Bazel and Codex use it for theirs. The profile is inherited by every descendant and can't be removed.

Guiding principles:

1. **Deny by default.** The profile starts with `(deny default)` and grants only what policy and the base require.
2. **Same meaning as Linux.** Seatbelt can express more than Landlock: denies inside allowed trees, per-operation filters, Mach services. The extra expressiveness is used only to (a) enforce POL semantics and (b) close macOS-only escape channels that have no Linux equivalent, such as Apple Events, LaunchServices and the pasteboard. It is never used to give policy rules a different meaning.
3. **Fail closed.** If generating or applying the profile fails, the session aborts.
4. **Startup budget.** MAC's share: **≤ 500 µs** to generate, compile and apply the profile. This must be measured early (see Open Question 1).

## Supported Platforms

macOS **13 (Ventura) and later**, on Apple Silicon and Intel. That is the oldest release Homebrew supports, and it has the Seatbelt operations this profile uses. Older releases abort at startup with an error naming the requirement.

## Applying the Profile

- The supervisor generates SBPL text from the resolved policy. Every path is emitted as an escaped string literal. No user-controlled text is ever spliced into SBPL syntax unescaped.
- In the forked child (after the pty is set up, PROC), `sandbox_init(profile, 0, &err)` is called, then `exec`. A non-zero return, or a non-null `err`, aborts the child. The supervisor reports the error and aborts the session.
- `sandbox_init` is deprecated in the SDK but remains functional and ABI-stable. Spawning `/usr/bin/sandbox-exec -p` is the alternative, at the cost of an extra `exec` (~1 ms, which breaks the budget). See Open Question 1 for compiled-profile caching.

## Profile Structure

```scheme
(version 1)
(deny default)
; --- process ---
(allow process-fork)
(allow process-exec (subpath ...read grants...))
(allow signal (target same-sandbox))
(allow process-info* (target self))
(allow process-info-pidinfo (target same-sandbox))
; --- filesystem ---
(allow file-read-metadata)                     ; stat/realpath anywhere: Landlock doesn't mediate stat either
(allow file-read* (subpath "...") ...)         ; read grants
(allow file-read* file-write* (subpath "...")) ; write grants
(deny file-write* file-write-unlink (literal "...persistence...") (subpath "...persistence..."))   ; belt and braces
(deny file-read* file-write* (subpath "...protected..."))                                         ; belt and braces
; --- network ---
(allow network-outbound (remote ip "localhost:<proxy-port>"))
(allow network-outbound (remote ip "localhost:<listed-port>") ...)
(allow network-bind network-inbound (local ip "localhost:*"))
(allow network-outbound (remote unix-socket (path-literal "...")) ...)
; --- system services ---
(allow mach-lookup (global-name "...curated list..."))
(allow sysctl-read (sysctl-name "...") ...)
(allow ipc-posix-shm* ...)
```

**Explicit denies for protected and persistence paths.** Because of POL's nesting rules, no allow can contain those paths, so the explicit deny rules are redundant on purpose. Placed last, they win against any future rule-generation bug.

### Filesystem

- **Grants follow POL modes:**
  - `read` → `file-read*` and `process-exec`
  - `write` → `file-read*`, `file-write*`, and `process-exec`
- **Paths** are POL's canonical forms. For example, `/tmp` arrives already resolved to `/private/tmp`, so Seatbelt's resolved-path matching works. Rules for paths that don't exist yet are emitted with `subpath` as they are. Seatbelt, unlike Landlock, honors them once the path is created. This is a capability difference that doesn't change semantics: the grant was in policy either way.
- **`file-read-metadata` is allowed everywhere**, matching Linux, where `stat` and `readlink` are not mediated.
- **Base grants (built-in):**
  - read: `/usr`, `/bin`, `/sbin`, `/System`, `/Library/Apple`, `/private/etc` (selected entries), `/private/var/db/timezone`, the `dyld` shared cache paths, `/opt/homebrew` (`/usr/local` on Intel)
  - write: `/dev/null`, `/dev/zero`, `/dev/random`, `/dev/urandom`, `/dev/tty`, `/dev/ptmx`, `/dev/ttys*`, `{tmp}`

  `TMPDIR={tmp}`. The per-user `/private/var/folders/...` dir is **not** granted.
- `/private/tmp` is not granted by default, the same rule as Linux.

### Network

- **Outbound** is allowed only to the proxy port on localhost, to loopback ports listed in policy (pending LNX Open Question 3), and to unix-socket paths that are allowlisted or under write grants.
- Seatbelt's `remote ip` filter accepts only `localhost` or `*` as the host, so there is no way to express a non-loopback address. That matches LNX's "never connect directly to non-loopback IPs".
- **Bind and inbound** are allowed only on `localhost`. A bind on a wildcard or LAN address is refused, the same rule as LNX.
- **DNS:** there is no `mach-lookup` for `com.apple.dnssd.service` or `com.apple.mDNSResponder`, and no UDP. Name resolution inside the sandbox fails, and the proxy resolves on the agent's behalf.

### Mach services (the macOS-only escape surface)

With `(deny default)`, every `mach-lookup` is denied unless listed. The allowlist (exact list in specs) is limited to services that ordinary CLI toolchains need and that can't be used to act outside the sandbox:

- `com.apple.system.opendirectoryd.libinfo` and `com.apple.system.opendirectoryd.membership`: `getpwuid`, group lookup
- `com.apple.system.notification_center`, `com.apple.system.logger`, `com.apple.logd`: notifications, logging
- `com.apple.trustd`, `com.apple.trustd.agent`: certificate evaluation for clients that use Security.framework (Go, Rust `native-certs`, `curl` on macOS)
- `com.apple.cfprefsd.daemon`, `com.apple.cfprefsd.agent`: preferences reads
- `com.apple.diagnosticd`, `com.apple.analyticsd`: denial is harmless, but some runtimes log noise without them. Exclude unless the compatibility matrix shows breakage.

**Explicitly never allowed**, because each one is a sandbox escape or a secret source:

| Service | Why it's denied |
|---|---|
| `com.apple.coreservices.launchservicesd`, `com.apple.coreservices.appleevents`, `com.apple.lsd.*` | `open -a Terminal script.sh` or Apple Events would run code outside the sandbox |
| `com.apple.pasteboard.1` | Clipboard read and write |
| `com.apple.SecurityServer`, `com.apple.securityd.xpc` | Keychain item access |
| `com.apple.windowserver.*`, `com.apple.tccd` | GUI and TCC |
| `com.apple.xpc.launchd.domain.*`, launchd job submission | `launchctl submit` or bootstrap would start persistent jobs outside the sandbox |

### Process information

`KERN_PROCARGS2` (`sysctl`) and `proc_pidinfo` let a same-uid process read another's argv and **environment**. That includes the developer's shell, and the supervisor's initial environment block.

The profile allows `process-info*` only for `self` and processes in the same sandbox, and does not allow `kern.procargs2` / `kern.procargs` `sysctl-read` for other processes (see Open Question 2). Same threat as LNX `/proc` exposure, same intent.

### Signals

`(allow signal (target same-sandbox))`: the agent can signal its own descendants but not the supervisor, the developer's shell, or other apps.

## Decisions & Alternatives

| Decision | Chosen | Alternatives Considered | Rationale |
|----------|--------|------------------------|-----------|
| Mechanism | Seatbelt via `sandbox_init` in-process before `exec` | `sandbox-exec -p`; App Sandbox entitlements; Endpoint Security; NetworkExtension | No entitlements, no admin approval, no extra `exec`. App Sandbox needs a signed app bundle. ES and NE need Apple-granted entitlements and user approval in System Settings. |
| Base stance | `(deny default)` with curated allows | `(allow default)` with denies | Mach services are an open-ended escape surface. Denying by default is the only safe stance. |
| Protected and persistence paths | Explicit trailing denies, redundant with POL nesting | Rely on POL nesting only | Defense in depth against bugs in profile generation. Doesn't change semantics. |
| `stat` everywhere | Allowed | Restrict to granted paths | Parity with Landlock, which doesn't mediate `stat`. Many tools `realpath` through ungranted parents. |
| Minimum macOS | 13 | 11 / 12 | Matches Homebrew's support window, and narrows the Seatbelt behaviors to test. |
| Profile caching | Not in v1 unless measurement requires it | Cache compiled bytecode (private `sandbox_compile_*` / `sandbox_apply`) keyed by `policy_hash` | Private APIs add risk. Adopt only if compile time breaks the budget. |

## Open Questions & Future Decisions

### Open (need measurement or user decision)
1. **Profile compile cost.** `sandbox_init` compiles SBPL on every call. If a typical profile (about 100 rules) takes more than ~400 µs, the options are (a) compiling and caching through the private `sandbox_compile_string` / `sandbox_apply` APIs, or (b) accepting a higher macOS startup figure. To be measured in the first spike, before tests are written.
2. **Blocking `kern.procargs2` for non-sandbox targets.** Verify whether Seatbelt's `process-info*` target filters cover `KERN_PROCARGS2`, or whether a `sysctl-read` rule is needed, and whether that rule can be scoped by target. If it can't be blocked, the supervisor overwrites its own initial environment block in place after reading secrets. The developer's shell would stay exposed, which would be a documented gap.
3. **Loopback ports:** shared with LNX Open Question 3.

### Deferred
1. **Filesystem-denial auditing** via a filtered `log stream` of `sandboxd` violations (AUD Deferred 1). Measure the cost once the profile is stable.

## References

- HLD: macOS containment; Key Design Decisions
- POL: modes, canonicalization (`/private` mapping), protected/persistence
- LNX: parity counterparts (`/proc` exposure ↔ process info, loopback rules, bind rules)
- PROC: spawn sequence, process tracking
- Apple Sandbox Guide (SBPL reference, community-maintained); Chromium and Codex Seatbelt profiles as prior art
