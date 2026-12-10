# Linux Sandbox

**EARS prefix:** `LNX` · **Crate:** `sandbox-linux` · **HLD:** System Design → Linux containment; Key Design Decisions (Option A, old kernels)

## Context and Design Philosophy

This LLD turns a `ResolvedPolicy` (POL) into kernel-enforced confinement for the agent and all its descendants on Linux. It runs **without root, user namespaces, or a daemon**, using only features an unprivileged process can apply to itself before `exec`:

- **Landlock**: filesystem access control.
- **seccomp-bpf**: syscall filtering.
- **seccomp user notification**: lets the supervisor decide on `connect()` and `bind()` calls.

The sandbox is applied in the forked child immediately before `exec`, is inherited by every descendant, and cannot be removed.

Guiding principles:

1. **Fail closed.** A missing required kernel feature aborts the session unless `--unsafe-no-kernel-sandbox` is given. A crash of the supervisor's notification handler makes trapped syscalls fail. It never lets them through.
2. **Same meaning as macOS.** Every policy rule must mean the same thing here as in MAC. Where Landlock is *more* capable for a given kernel ABI, the extra capability is used only to enforce existing semantics, never to add new ones.
3. **No time-of-check/time-of-use gaps for security decisions.** The supervisor never inspects an address and then lets the kernel re-read it. It performs the operation itself.
4. **Startup budget.** LNX's share of the < 1.5 ms startup: **≤ 400 µs** to detect features, build the Landlock ruleset, and install the seccomp filter.

## Kernel Feature Detection

At session start the supervisor probes, without privileges:

| Feature | Probe | Minimum kernel | Required? |
|---|---|---|---|
| Landlock ABI version | `landlock_create_ruleset(NULL, 0, LANDLOCK_CREATE_RULESET_VERSION)` | 5.13 (ABI 1) | **Required** |
| seccomp user notification | `seccomp(SECCOMP_GET_NOTIF_SIZES)` | 5.0 | **Required** |
| `pidfd_open` / `pidfd_getfd` | syscall returns other than `ENOSYS` | 5.6 | **Required** |
| ptrace access to descendants | Yama `ptrace_scope` ≤ 1 (or Yama absent) | — | **Required** (`pidfd_getfd` and `process_vm_readv` need `PTRACE_MODE_ATTACH` on the agent) |
| Landlock ABI ≥ 2 (`REFER`) | ABI version | 5.19 | Optional: lets files be renamed or hard-linked across directories |
| Landlock ABI ≥ 6 (scoping) | ABI version | 6.12 | Optional: adds a second layer of abstract-socket and signal isolation |

If any required row is missing, the session aborts with an error naming:
- the missing feature,
- the detected kernel version,
- the requirement (`Linux ≥ 5.13 with Landlock enabled`, Yama `ptrace_scope` ≤ 1),
- the escape hatch.

Landlock can be compiled in but missing from the active LSM list, so the probe tests the *effective* availability, not the kernel version.

### `--unsafe-no-kernel-sandbox`

The flag skips each unavailable layer instead of aborting. Layers that *are* available are still applied. The supervisor reports exactly which layers are off: to the CLI for its banner, and in `session.start` (AUD-EVT-002). Without seccomp user notification, egress is only *advisory*, meaning the proxy variables are set but nothing stops a direct connection. The banner says so in those words.

## Filesystem: Landlock

### Ruleset

- **Handled rights.** Every filesystem right the detected ABI supports is handled, so anything not explicitly granted is denied.
- **Rights per mode** (POL-PATH-006):
  - `read` → `EXECUTE | READ_FILE | READ_DIR`
  - `write` → every handled right
  - `deny` / `deny_write` need no rule of their own, because Landlock denies by default. POL's nesting rules (POL-MERGE-004/005) guarantee that no granted path contains a denied one.
- **Rule creation.** Each granted path is opened `O_PATH|O_CLOEXEC` and added with `LANDLOCK_RULE_PATH_BENEATH`.
- **Paths that don't exist yet** at session start cannot be granted, because Landlock needs an open handle. The rule is skipped and listed in `sandbox.applied`. A grant for a directory created later during the session (e.g. `~/.cache/foo` on first run) therefore doesn't apply until the next session. Presets should grant an existing parent.
- **Applying.** In the forked child: `prctl(PR_SET_NO_NEW_PRIVS, 1)`, then `landlock_restrict_self`, then the seccomp filter (see Order), then `exec`.

### Base grants (built-in, before policy)

A process needs a minimum view of the system to `exec` anything. These grants are part of the built-in base layer and are listed exactly in the specs:

| Path | Mode | Why |
|---|---|---|
| `/usr`, `/bin`, `/sbin`, `/lib`, `/lib64`, `/opt` (canonical forms) | read | Executables and shared libraries |
| `/etc` (selected entries: `ld.so.cache`, `ld.so.conf*`, `localtime`, `passwd`, `group`, `nsswitch.conf`, `hosts`, `resolv.conf`, `ssl/`, `ca-certificates/`, `pki/`, `alternatives/`, `os-release`) | read | Dynamic linking, user lookup, TLS roots |
| `/dev/null`, `/dev/zero`, `/dev/full`, `/dev/random`, `/dev/urandom`, `/dev/tty`, `/dev/ptmx`, `/dev/pts`, `/dev/shm` | write | Standard devices, ptys, POSIX shared memory |
| `/proc` curated entries (see below) | read | Runtime introspection |
| `/sys/fs/cgroup`, `/sys/devices/system/cpu` | read | CPU-count detection (Go, Rust, Node) |
| `{tmp}` | write | Per-session temp dir. `TMPDIR` points here. |

`/tmp` is **not** granted by default. It is shared between users, and a writable `/tmp` lets the agent plant files for host processes. Presets may add it.

### `/proc` exposure

`/proc/<pid>/environ` and `/proc/<pid>/cmdline` of **any** same-uid process can be read by any other same-uid process. Yama only restricts *attach*, not *read*.

That includes the developer's shell, which launched airlock and may hold `export GITHUB_TOKEN=…`. If `/proc` is granted as a tree, CRED's secret stripping is bypassed. Landlock grants are by directory hierarchy, so the sandbox can't grant "my own `/proc/<pid>` but not others'".

**Default: curated `/proc` only.** Only specific top-level, system-wide entries are granted: `cpuinfo`, `meminfo`, `stat`, `loadavg`, `uptime`, `version`, `filesystems`, `mounts`, `sys/kernel/*`, `sys/vm/overcommit_memory`. **No per-process directories are granted, including `/proc/self`.**

Effects:
- Tools that read `/proc/self/*` get `EACCES`. Most handle it: Python falls back from `/proc/self/fd` to `close_range`, and Rust `current_exe` uses `readlink`, which Landlock does not mediate.
- The toolchain compatibility matrix (REL) verifies this.

See Open Question 1 for the alternative.

In addition, the supervisor makes itself non-dumpable (`PR_SET_DUMPABLE 0`) at startup, before it reads any secret. That makes its own `/proc/<pid>/{environ,mem,fd}` inaccessible to same-uid processes, even with `/proc` fully granted.

### Landlock ABI 1 limitation: renaming across directories

Before ABI 2, Landlock denies every cross-directory `rename` and `link` with `EXDEV`, even inside granted trees. Most tools treat `EXDEV` as "different filesystem" and fall back to copy-and-delete (`mv`, npm's move helpers). Some do not.

Kernels 5.13–5.18 (e.g. stock Ubuntu 22.04 5.15) therefore carry a known compatibility risk. It is reported at session start, as a `sandbox.applied` warning plus one stderr line. See Open Question 2.

## Syscalls: seccomp-bpf

The filter is a BPF program installed with `SECCOMP_FILTER_FLAG_NEW_LISTENER`. Its first instruction checks `seccomp_data.arch`:
- On x86_64 hosts: native `AUDIT_ARCH_X86_64` only. i386 (`int 0x80`) is killed, and x32 syscall numbers (bit `0x40000000`) are denied.
- On aarch64 hosts: `AUDIT_ARCH_AARCH64` only.

### Denied outright (return `EPERM` unless noted)

| Syscalls | Why |
|---|---|
| `socket` for `AF_INET`/`AF_INET6` with `SOCK_DGRAM` or `SOCK_RAW`; `AF_PACKET`; `AF_NETLINK` except `NETLINK_ROUTE`; `AF_UNIX` with `SOCK_DGRAM`; any family other than `AF_UNIX`, `AF_INET`, `AF_INET6`, `AF_NETLINK` | Stops covert channels (UDP/DNS, raw packets) and sends to datagram unix sockets (which bypass `connect`). `socketpair` stays allowed. |
| `sendto`/`sendmsg` with `MSG_FASTOPEN` in flags | TCP Fast Open makes `sendto` behave like `connect`. |
| `io_uring_setup`, `io_uring_enter`, `io_uring_register` | io_uring performs `connect`/`openat` without going through seccomp. |
| `ptrace`, `process_vm_readv`, `process_vm_writev`, `kcmp` | Cross-process memory access. |
| `unshare`, `setns`; `clone` with any `CLONE_NEW*` flag | Namespace escapes and attack surface. |
| `clone3` (→ `ENOSYS`) | Its flags live in memory where BPF can't inspect them. Returning `ENOSYS` makes libc fall back to `clone`. |
| `pidfd_open`, `pidfd_send_signal`, `pidfd_getfd` (→ `ENOSYS`) | A pidfd for the supervisor would bypass signal filtering. Runtimes such as Go fall back to `kill`. |
| `kill`, `tkill`, `tgkill`, `rt_sigqueueinfo`, `rt_tgsigqueueinfo` where the target is the supervisor's pid, `-<supervisor pgid>`, or `-1` | The agent must not kill or stop airlock. Targets are compared as register values. |
| path-based `truncate` | Landlock mediates truncation only from ABI 3 (kernel 6.2). **Mandatory** for POL-PROT-003 `deny_write` on older kernels. Denied unconditionally for determinism. `ftruncate` and `open(O_TRUNC)` still require write access through Landlock. |
| `ioctl` with `TIOCSTI` or `TIOCLINUX` | Prevents injecting keystrokes into a terminal. |
| `keyctl`, `add_key`, `request_key` | The kernel keyring may hold the developer's secrets. |
| `bpf`, `perf_event_open`, `userfaultfd`, `open_by_handle_at`, `fanotify_init`, `mount`, `umount2`, `pivot_root`, `chroot`, `swapon`, `swapoff`, `reboot`, `kexec_load`, `init_module`, `finit_module`, `delete_module` | Attack surface, or privileged anyway. |

### Trapped (`SECCOMP_RET_USER_NOTIF`)

`connect` and `bind`, for every address family. Everything else is allowed.

### Order of installation

`NO_NEW_PRIVS`, then Landlock, then seccomp, all in the forked child. The listener fd that seccomp returns is passed to the supervisor over a pre-created `socketpair` with `SCM_RIGHTS`. The child then blocks on that socket until the supervisor confirms it has started handling notifications. Only then does it `exec`.

## Connect and Bind Supervision

### Mechanism (no TOCTOU)

For each notification:

1. Read the `seccomp_notif`: pid, syscall, and arguments (fd, address pointer, length).
2. Copy the `sockaddr` **once** from the agent's memory with `process_vm_readv`. Then check `SECCOMP_IOCTL_NOTIF_ID_VALID`, so the pid hasn't been recycled.
3. Decide from that private copy (rules below).
4. If allowed: duplicate the agent's socket with `pidfd_getfd`. This is the same open file description, so the agent's own socket options and `O_NONBLOCK` apply. Perform `connect`/`bind` on the duplicate using the private copy, close the duplicate, and return the syscall's result (`0`, or `-errno` such as `-EINPROGRESS`) to the agent.
5. If denied: return `-EACCES` without touching the socket. Record `net.connect` with the decision.

Every allowed destination is local (loopback or a unix socket), so `connect` on the duplicate completes immediately even for blocking sockets. Notifications are handled inline by one dedicated supervisor thread, with no thread pool.

**Failure mode.** If the supervisor's listener fd closes (supervisor crash), the kernel fails every subsequent trapped syscall with `ENOSYS`. Connections fail closed.

### `connect` decision rules

| Destination | Allowed when |
|---|---|
| The proxy's loopback address and port | Always. |
| Other loopback TCP (`127.0.0.0/8`, `::1`) | The port is listed as a loopback port in policy (see Open Question 3). |
| Non-loopback IP | **Never.** All external traffic goes through the proxy. |
| Unix socket path | The canonical path is in `network.unix_sockets`, or lies under a `write` grant (`{project}`, `{tmp}`). |
| Abstract unix socket | The name was bound by a session process (recorded at `bind`). |
| `AF_UNSPEC` (disconnect) | Always. |

When the audit state is degraded (AUD-FAIL-003), every `connect` is denied except `AF_UNSPEC`. Existing connections are not affected.

### `bind` decision rules

| Address | Allowed when |
|---|---|
| Loopback IP, any port | Always. Recorded as session-bound. |
| Wildcard (`0.0.0.0`, `::`) or non-loopback IP | **Never.** The agent can't open a listener on the LAN. Same rule as MAC. |
| Unix path | Under a `write` grant. |
| Abstract unix | Always. The name is recorded as session-bound. |

Session-bound loopback ports are kept for PROC's cleanup reporting and for the audit log. They do **not** by themselves authorize `connect` (see Open Question 3).

### Proxy client authentication

The proxy on loopback can be reached by any local process, including other users' processes. EGR therefore authenticates clients. This LLD contributes one mechanism: for each allowed connect to the proxy, the supervisor learns the **local port** of the agent's socket (`getsockname` on the duplicate after connect) and publishes it to EGR. EGR can then accept only connections whose peer port is in that set. This is an obligation for EGR, which also needs a mechanism that works on macOS.

## Decisions & Alternatives

| Decision | Chosen | Alternatives Considered | Rationale |
|----------|--------|------------------------|-----------|
| Connect enforcement | seccomp user notification + `pidfd_getfd` emulation | Landlock ABI 4 TCP port rules; `SECCOMP_USER_NOTIF_FLAG_CONTINUE`; `NOTIF_ADDFD` with a supervisor-created socket | Landlock net rules filter by port only, not address (needs 6.7). `CONTINUE` is open to TOCTOU. `ADDFD` loses the agent's socket options and non-blocking flag. |
| Datagram and raw sockets | Denied at `socket()` | Trap `sendto` | BPF can't inspect the address pointer. Denying creation is complete and cheap. This breaks QUIC/HTTP3, which clients fall back from to TCP. |
| `/proc` | Curated system entries, no per-process dirs | Grant `/proc` tree | A `/proc` tree grant exposes other processes' `environ`, including the parent shell's secrets. |
| `truncate` | Deny path-based unconditionally | Rely on Landlock ABI 3 where available | One behavior on every kernel, and required below 6.2. |
| `clone3`, pidfd syscalls | `ENOSYS` | `EPERM` | `ENOSYS` triggers libc and runtime fallbacks. `EPERM` breaks process spawning. |
| Unexpected arch / x32 | Kill / deny | Ignore | Classic seccomp bypass via the alternate syscall table. |
| `/tmp` | Not granted by default; `TMPDIR={tmp}` | Grant `/tmp` | Shared between users, and a place to plant files for host tools. |
| Denies inside `{project}` (POL Deferred 1) | **Not enforceable.** POL-MERGE-006 stays (reject). | Per-child grants; trap `openat` | A grant on a directory's inode applies to everything beneath it, so "create files in `{project}` but not in `.git/hooks`" can't be expressed. Per-child grants block creating files at the project root and in `.git/`, which breaks git. Trapping every `openat` costs ~20 µs × hundreds of thousands of opens per build. |

## Open Questions & Future Decisions

### Resolved
1. ✅ Path-based `truncate` denied via seccomp (user decision 2026-12-10).
2. ✅ The agent cannot signal or kill the supervisor (seccomp target filtering + `ENOSYS` pidfds, with Landlock ABI 6 scoping as a second layer).
3. ✅ Denies inside `{project}` can't be enforced by Landlock. POL-MERGE-006 stays. Git-escape protection must come from another mechanism (Open Question 4).

### Open (need user decision)
1. **`/proc` default.** Curated (recommended; closes the parent-shell `environ` leak, with some compatibility risk) or the full `/proc` tree (maximum compatibility, but leaks the environment of every same-uid process)? A middle option is a user-layer-only setting `linux.proc = "full"` for developers who hit breakage, plus a warning and an audit flag.
2. **Landlock ABI 1 (kernels 5.13–5.18).** Keep the 5.13 floor and document the `EXDEV` behavior on cross-directory renames (recommended; keeps stock Ubuntu 22.04), or raise the floor to 5.19?
3. **Loopback ports.** macOS Seatbelt can't follow dynamically bound ports. Parity therefore suggests that on **both** OSes, loopback `connect` is allowed only to the proxy and to ports listed in policy (a new `network.loopback_ports` key, e.g. `[3000, 5173]`). The alternative is to auto-allow session-bound ports on Linux and `localhost:*` on macOS. That is convenient, but the OSes would differ, and macOS would expose every local service (databases, other proxies, Ollama).
4. **Git-escape protection** (POL Deferred 2: `.git/hooks`, `.git/config`, `.envrc`, `.vscode/tasks.json`). Landlock can't deny these. Proposal: a cross-platform **project guard**.
   - It watches those files (inotify on Linux, kqueue/FSEvents on macOS).
   - New or changed hooks are quarantined immediately: execute bit cleared, file moved to `.git/hooks.airlock-quarantine/`.
   - Security-relevant `.git/config` keys (`core.fsmonitor`, `core.hooksPath`, `core.sshCommand`, `core.pager`, `core.editor`, `alias.*`, `filter.*`, `diff.external`, `credential.helper`, `include*.path`) are reverted immediately. Benign keys (remotes, branch tracking) are kept.
   - The developer reviews any quarantined changes at session end.
   - This keeps `git push -u` working. Which LLD should own it? I recommend **GATE**, since it is a developer approval flow.

### Deferred
1. Opt-in **cgroup v2** placement (when a delegated, writable cgroup is available) for `cgroup.kill` and resource limits (PROC).
2. **Landlock ABI 4 network rules** as a second layer under the connect supervisor on 6.7+ kernels.

## References

- HLD: Linux containment; Key Design Decisions
- POL: modes (POL-PATH-006), nesting (POL-MERGE-004/005/006), protected/persistence (POL-PROT-*)
- AUD: AUD-FAIL-003 (degraded), AUD-EVT-002/003 (protection and coverage reporting)
- PROC: spawn sequence, subreaper, pty
- EGR: proxy client authentication obligation
- Kernel docs: Landlock (`Documentation/userspace-api/landlock.rst`), seccomp user notification (`seccomp_unotify(2)`), `pidfd_getfd(2)`
