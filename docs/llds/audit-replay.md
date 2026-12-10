# Audit & Replay

**EARS prefix:** `AUD` · **Crate:** `sandbox-core` (event model, chain, `AuditSink`, local sink), CLI (`replay`/`export` rendering) · **HLD:** Approach §4, Goal 5, Key Design Decisions (open: tamper-evidence mechanism)

## Context and Design Philosophy

Every session produces one audit log. It is the developer's answer to "what did the agent try, and what did airlock do about it?" It is also the raw material an enterprise layer will stream to SIEMs.

This LLD owns:
- the event model,
- the tamper-evidence chain,
- the writer and its failure semantics,
- the `AuditSink` extension seam,
- local storage and retention,
- `replay`, `verify`, and redacted `export`.

Producers are the egress proxy, the connect supervisor, the credential broker, gating, the process tracker, the sandbox setup, and POL. They hand structured events to the audit writer and never format or write log lines themselves.

Guiding principles:

1. **Secret-free by construction.** No raw credential value is ever written, even to the local log. Redaction at export is about *other* sensitive context (paths, usernames, internal hosts), not secrets.
2. **Complete or closed.** If airlock cannot record a decision, it stops making permissive decisions. Silent gaps in an audit log are worse than a paused agent.
3. **Off the hot path.** Recording an event must not add measurable latency to proxy requests or `connect()` decisions. Disk I/O happens on a dedicated writer thread.
4. **Offline and dependency-free.** `replay`, `verify` and `export` work with no network and no running session.
5. **Tamper-evident, scoped to the threat model.** The agent cannot write the audit directory (it is a protected path, POL). The chain exists to detect corruption, truncation and later edits, and to make remote copies verifiable. It does not defend against the developer, who is trusted (HLD threat model).

## Event Model

Each session log is a sequence of **records**. Record 0 is the session header, and the last record is the seal.

### Record envelope

| Field | Type | Meaning |
|---|---|---|
| `v` | int | Event schema version (starts at 1). |
| `seq` | u64 | Monotonic, gap-free, starting at 0. Assigned by the writer. |
| `ts` | string | Wall-clock time, RFC 3339 with nanoseconds, UTC. |
| `mono_ns` | u64 | Monotonic nanoseconds since session start, for ordering and latency analysis independent of clock changes. |
| `type` | string | Event type (below). |
| `data` | object | Type-specific payload. |
| `prev` | hex | `hash` of record `seq-1`. For record 0, the session nonce. |
| `hash` | hex | `SHA-256(prev ‖ canonical_json(record without hash))`. |

Canonical JSON means sorted keys, no insignificant whitespace, and UTF-8. It is the same algorithm in the writer and the verifier, both living in `sandbox-core`.

### Event types (v1)

| Type | Producer | Payload highlights |
|---|---|---|
| `session.start` | supervisor | session id, airlock version, OS/arch/kernel, kernel features detected, the protections in force (and which are off under `--unsafe-no-kernel-sandbox`), project root, argv (scrubbed), `policy_hash`, provider ids |
| `policy.loaded` | POL | layers with source and hash, trust-gate outcome (trusted / newly approved), resolved rule counts |
| `sandbox.applied` | LNX / MAC | mechanisms applied, paths skipped (e.g. nonexistent), warnings |
| `net.connect` | LNX connect supervisor | destination (ip:port or unix path), decision, matched rule + provenance |
| `net.request` | EGR | host, port, mode (`tunnel` / `intercept`), method + path when intercepted (query values dropped, keys kept), decision, rule provenance, upstream status, bytes in/out, latency |
| `dns.resolve` | EGR | hostname, decision, answer count (not addresses for denied names) |
| `cred.inject` | CRED | credential **name**, destination host, decision. **Never the value.** |
| `cred.withheld` | CRED | credential name, attempted destination, reason (destination mismatch) |
| `gate.decision` | GATE | action class, matched rule, outcome (`allow`, `deny`, `approve_once`, `allowlist`, `denied_noninteractive`, `timeout`), time the prompt waited |
| `policy.persisted` | POL | file written, entry added, new trust hash |
| `proc.exit` | PROC | the top-level agent's exit status |
| `proc.cleanup` | PROC | processes terminated at exit (pid, name, signal), port-sweep kills, suspected escapes |
| `sandbox.violation` | LNX / MAC | a denial observed by the supervisor, where the platform makes it observable (see Coverage) |
| `audit.degraded` | writer | a failed required sink and the fail-closed transition |
| `session.end` | supervisor | exit code, duration, counts by type and decision. This is the **seal** (final record). |

### Coverage by platform

| Denial kind | Linux v1 | macOS v1 |
|---|---|---|
| Network (proxy, DNS, `connect()`) | Full: the supervisor makes the decision | Proxy and DNS: full. A direct `connect()` refused by Seatbelt is not observed by the supervisor. |
| Filesystem | **Not observable.** Landlock denials return `EACCES` to the agent and are invisible to an unprivileged supervisor. | Not observed in v1. Seatbelt logs violations to the unified log, but reading it costs more than the budget allows (see Open Questions). |
| Credential / gating | Full | Full |

The brief asks for "every blocked syscall". Filesystem denials and macOS direct-connect denials are a **known, documented v1 gap**. Enforcement is unaffected. Only the *record* of these denials is missing. `session.start` records which coverage applies, so a reader of the log knows what is absent.

## Tamper-Evidence

- **Hash chain.** Every record commits to its predecessor. Changing, inserting, deleting or reordering any record breaks verification from that point on.
- **Seal.** `session.end` is the final record. A log without a seal is reported as **unsealed**: airlock crashed, was killed, or the log was truncated. A log whose chain breaks is reported as **broken at seq N**.
- **Session nonce.** 32 random bytes in `session.start` serve as the chain's `prev` seed. Logs therefore cannot be spliced across sessions.
- **No signing in the OSS default.** A per-session signing key would sit next to the log, so it adds nothing against the v1 threat model (the agent cannot write the audit directory, and the developer is trusted). Signing with an org key belongs in an `AuditSink` implementation. Sinks receive already-chained records, so they can sign the seal or anchor it remotely.

SHA-256 rather than BLAKE3: it can be verified with standard tools and is what SIEM and compliance tooling expects. At about 1 µs per record, cost is irrelevant at audit event rates.

## Writer and Sinks

```
producers ──(bounded MPSC, 4096 records)──▶ writer thread ──assign seq, ts, chain──▶ sinks[0..n]
                                                                                    ├─ LocalFileSink (always present, required)
                                                                                    └─ extra sinks (configured; each required or optional)
```

- **Single writer thread.** It owns `seq`, the chain state and every sink. Producers never block on disk. They block only if the queue is full, which is back-pressure, not loss. Order of records = order of arrival at the writer.
- **Scrubber.** Before chaining, every string field passes through an Aho–Corasick matcher built from the credential broker's **redaction set**: each real secret value, plus its base64, base64url and percent-encoded forms. Matches become `[REDACTED:<credential-name>]`. This is defense in depth. Producers already avoid emitting secret values.

### `AuditSink` trait

```rust
pub trait AuditSink: Send {
    fn id(&self) -> &str;
    /// Required sinks fail the session closed on error; optional sinks are disabled with a warning.
    fn required(&self) -> bool;
    fn open(&mut self, header: &SealedRecord) -> Result<(), AuditError>;
    fn write(&mut self, rec: &SealedRecord) -> Result<(), AuditError>;
    /// Called with the seal; flush and make durable.
    fn close(&mut self, seal: &SealedRecord) -> Result<(), AuditError>;
}
```

- Sinks receive `SealedRecord`s, which are already scrubbed and chained. The chain is computed once in core, so every copy (local, SIEM, S3) verifies the same way.
- v1 ships `LocalFileSink` only. Extra sinks are supplied by building a different sink list. This is the same seam pattern as `PolicyProvider`, and core is untouched. The enterprise SIEM streamer is one such sink.
- A sink must not block the writer for long. Sinks that do network I/O buffer internally. A slow sink is the sink's problem, but a *required* sink that falls behind its own buffer bound counts as failed.

### Failure semantics (fail closed)

If a **required** sink fails (disk full, I/O error, permission error):

1. The writer records `audit.degraded` to every sink that is still working.
2. It flips a session-wide **degraded** flag.
3. While degraded:
   - EGR denies new requests,
   - the connect supervisor denies new connects,
   - CRED injects nothing,
   - GATE denies every gated action.

   The agent keeps running. It is not killed, so the developer can save work. A single notice goes to stderr through the pty relay.
4. Degraded is not reversible within the session.

If an **optional** sink fails, it is disabled for the rest of the session and an `audit.degraded` record notes it. No fail-closed transition happens.

### Durability

- `LocalFileSink` writes one JSON line per record with buffered I/O and an `fsync` at most every 1 s. It always `fsync`s on the seal.
- A crash loses at most about 1 s of records. The surviving prefix still verifies, and the log shows as unsealed.

## Storage and Retention

- **Location:** `$XDG_STATE_HOME/airlock/sessions/` (default `~/.local/state/airlock/sessions/`) on both OSes. The directory is created `0700`, and files `0600`. It is a protected path (POL).
- **File:** `<session-id>.jsonl`. The session id is a **ULID**: time-sortable, 26 characters. CLI commands accept any unique prefix and the alias `last`.
- **Retention:** sessions older than 30 days, or beyond a 1 GiB directory total, are pruned oldest first. Pruning runs **after** the session's seal is written, never at startup (startup budget). Both limits are configurable in the user config. Pruning never deletes the current session.

## Replay, Verify, Export

All three are offline, read-only operations over a log file. They are implemented in `sandbox-core`, with presentation in the CLI.

- **`airlock replay <id>`** renders a timeline in the terminal: one line per record, colored by decision, with filters (`--type`, `--denied`, `--since`). It **verifies the chain first** and shows the result in a header: ✓ intact and sealed / ⚠ unsealed / ✗ broken at seq N. On a broken chain it still renders the records, marking those after the break as unverified.
- **`airlock verify <id>`** runs the chain check only, with an exit code (0 intact, 1 broken, 2 unsealed) for scripts and CI.
- **`airlock export <id>`** produces a shareable copy for issue trackers:
  - The output is JSONL (default) or a Markdown summary (`--format md`).
  - Redaction is on by default: the home directory becomes `~`, the username `<user>`, and the project root `{project}`. `--redact-hosts` replaces non-public hostnames (no public suffix, or on an allowlist) with stable pseudonyms (`host-1`, `host-2`). The argv redaction rules apply as well.
  - The export has its **own** chain (redaction changes record contents) and a header that carries the source log's final hash and verification status. Anyone holding the original can confirm the export derives from it.
  - Secret values are absent already. Export re-runs the scrubber anyway, as a second pass, in case the session's redaction set was incomplete.

## Decisions & Alternatives

| Decision | Chosen | Alternatives Considered | Rationale |
|----------|--------|------------------------|-----------|
| Tamper-evidence | SHA-256 hash chain + seal + per-session nonce | Per-session Ed25519 signature; Merkle tree; none | Detects edits, truncation and splicing. A local signature adds nothing against the v1 threat model. Signing and remote anchoring belong to `AuditSink` implementations. Resolves HLD open item. |
| Format | JSON Lines | CBOR/binary; SQLite | Greppable, streamable, survives crashes line by line, and SIEMs ingest it directly. Size is not a concern at audit rates. |
| Writer model | Single writer thread + bounded queue with back-pressure | Write inline from producers; lossy ring buffer | Keeps disk I/O off the proxy hot path. Back-pressure instead of dropping preserves completeness. |
| Audit failure | Fail closed: degraded mode denies new actions, agent keeps running | Kill agent; continue unaudited | Fail closed per HLD, without losing the developer's work. |
| Secret handling | Never written; scrubber as a second line | Record then redact at export | A local log holding raw tokens is itself a credential store the agent's descendants could target. |
| FS denial auditing (Linux) | Documented gap in v1 | `LD_PRELOAD` shim; seccomp notify on `open*`; Landlock audit (kernel ≥ 6.15, needs root to read) | A shim is bypassed by static binaries (Go). Notify on every `open` would break the per-request budget. Landlock audit needs privileges. |
| Storage path | XDG state dir on both OSes | `~/Library/Logs` on macOS | One documented path, matching POL's choice. |
| Session id | ULID | UUIDv4; timestamp + counter | Sorts by time, and a short prefix is enough to address a session. |

## Open Questions & Future Decisions

### Resolved
1. ✅ Tamper-evidence mechanism: hash chain + seal, with signing delegated to sinks. Resolves the HLD open item; cascade to the HLD on approval.

### Deferred
1. **macOS filesystem denial auditing** via a filtered unified-log stream (`sandboxd` violation messages) on a background thread. Feasibility and cost to be measured in the macOS sandbox LLD (Batch 2).
2. **Replay against a different policy** (`airlock replay <id> --against airlock.toml`). Policy evaluation is pure (POL), so past network and gating decisions could be re-evaluated to show what a policy change *would* have allowed or blocked. Cheap to build, but it adds scope. v1 or v0.2?
3. **Retention defaults** (30 days / 1 GiB). Revisit if heavy sessions turn out to produce large logs.

## References

- HLD: `docs/high-level-design.md` — Approach §4–5, Goal 5, Key Design Decisions
- Policy model (POL): protected paths, `policy_hash`, provenance
- Producers: EGR, CRED, GATE, PROC, LNX, MAC
- ULID spec; minisign; RFC 8785 (JSON canonicalization) as reference for canonical form
