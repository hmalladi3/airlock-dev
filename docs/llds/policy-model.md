# Policy Model & Providers

**EARS prefix:** `POL` · **Crate:** `sandbox-core` · **HLD:** System Design → Components (`sandbox-core`), Key Design Decisions (policy file, extension traits)

## Context and Design Philosophy

Policy is the only input that says what a session may do. Every other component consumes one immutable `ResolvedPolicy` value: the sandboxes, the egress proxy, the credential broker, gating and audit. None of them reads files or flags of its own. This LLD owns:

- where policy comes from (providers),
- how layers combine (resolution),
- the file syntax framework and its validation,
- the trust model for policy files,
- the `PolicyProvider` extension seam.

It does **not** own the meaning of each section. `[filesystem]` and `[network]` are interpreted by the sandbox and egress LLDs, `[[credentials]]` by CRED, and `[[gate]]` by GATE. POL parses, validates the shape, merges, and records where every rule came from. Each consumer LLD defines what its section means.

Guiding principles:

1. **Fail closed.** Any error in reading, parsing, validating, verifying or trusting a policy is fatal to session start. There is no partial policy and no "best effort" layer skipping.
2. **Same syntax, same meaning on both OSes.** A rule either means the same thing on macOS and Linux, or it is rejected on both.
3. **A cloned repository is untrusted input.** A project's `airlock.toml` arrives with whatever repo the developer cloned. The agent can also write to it, because it sits inside the writable project directory. Policy from the project layer must be reviewed before use, and it is barred from the most dangerous grants.
4. **Pure resolution.** Resolution is a pure function from the layers to a `ResolvedPolicy`. That makes it testable, explainable (`provenance`), and replayable against past audit logs.
5. **Startup budget.** POL's share of the < 1.5 ms startup is **≤ 200 µs** for a typical policy (built-ins, one preset, user config, project file). It does no network I/O and spawns no subprocesses.

## Layers and Providers

A session's policy is the merge of ordered **layers**. Each layer is produced by a `PolicyProvider`:

| Order | Layer | Provider (v1 default) | Source | Trust class |
|---|---|---|---|---|
| 0 | Built-in base | `BuiltinProvider` | Compiled into the binary | trusted |
| 1 | Presets | `BuiltinProvider` | Compiled-in named presets referenced via `extends` | trusted |
| 2 | Managed | `SignedFileProvider` (opt-in) | Signed policy bundle file, configured in user config | trusted (signature-verified) |
| 3 | User | `UserFileProvider` | `$XDG_CONFIG_HOME/airlock/config.toml` (default `~/.config/airlock/config.toml`, on both OSes) | trusted |
| 4 | Project | `ProjectFileProvider` | `airlock.toml` at the project root | **untrusted until reviewed** |

Runtime flags such as `--non-interactive` and `--unsafe-no-kernel-sandbox` are **not policy**. They are session options owned by the CLI LLD and never appear in a `ResolvedPolicy`.

### `PolicyProvider` trait

```rust
pub trait PolicyProvider: Send + Sync {
    /// Stable identifier, recorded in provenance and audit (e.g. "builtin", "user-file", "acme-cloud").
    fn id(&self) -> &str;
    /// Trust class of the layers this provider yields.
    fn trust(&self) -> TrustClass;           // Trusted | Untrusted
    /// Produce zero or more layers. Errors are fatal to session start.
    fn load(&self, ctx: &LoadContext) -> Result<Vec<PolicyLayer>, PolicyError>;
}
```

- `LoadContext` carries the project root, home directory, platform, and the chosen preset hint from the CLI. It is read-only.
- `PolicyLayer` is the parsed, shape-validated, path-normalized content of one source, with provenance (`provider id`, `source path or URI`, and a `line:col` for each rule).
- The resolver receives an ordered `Vec<Box<dyn PolicyProvider>>`. The CLI builds the default list. An enterprise build adds or replaces providers by building a different list. Core resolution code is untouched. That is the whole extension seam.
- Providers may not perform blocking network I/O during `load` in v1 (startup budget). A remote provider must serve from a local cache it refreshes out of band. That refresh mechanism is enterprise territory.

### Project root discovery

`{project}` is resolved once, at session start:

1. Walk up from the current directory looking for `airlock.toml`. Stop *before* `$HOME`, and at the filesystem root.
2. Otherwise, walk up looking for a `.git` entry (directory or file), with the same bounds.
3. Otherwise, use the current directory.

If the result is `$HOME` itself, `/`, or an ancestor of `$HOME`, resolution fails. airlock refuses to treat the home directory as a project.

## File Syntax

TOML, `deny_unknown_fields` everywhere. Example:

```toml
version = 1
extends = ["claude-code"]

[filesystem]
read  = ["~/.rustup/toolchains", "/opt/homebrew"]
write = ["{project}", "~/.cargo/registry", "{tmp}"]
deny  = ["{project}/.env.production"]

[network]
allow = ["github.com", "*.githubusercontent.com", "registry.npmjs.org", "pypi.org:443"]
unix_sockets = []

[[credentials]]          # user / managed layers only — see Trust Model
name = "github"
# ...remaining fields owned by CRED

[[gate]]
# ...fields owned by GATE
```

### Top-level keys

| Key | Type | Rule |
|---|---|---|
| `version` | integer | Optional, default `1`. Any other value is an error. Schema changes bump it, and old versions stay readable. |
| `extends` | array of preset names | Each name must be a compiled-in preset. Unknown names are an error. Presets cannot `extends` other presets. |
| `[filesystem]`, `[network]`, `[[credentials]]`, `[[gate]]` | sections | Shape owned here; semantics owned by the consumer LLDs. |

### Path grammar (`[filesystem]`)

- Tokens: `~` and `{home}` mean the home directory, `{project}` the resolved project root, and `{tmp}` the per-session temp directory created by the supervisor. Environment-variable expansion is **not** supported, because it would make policy depend on ambient state.
- Paths must be absolute after token expansion. A relative path is an error.
- **Canonicalization.** Existing paths have symlinks resolved, and the *canonical* path is what gets checked and granted. A path that doesn't exist at session start is kept literally. The sandbox LLDs decide how they handle it, because Landlock requires an open handle and Seatbelt does not.
- Modes: `read` covers read and execute, `write` covers read, write, create and delete. `deny` removes access.

### Domain grammar (`[network]`)

- `host` matches that exact host. `*.host` matches subdomains at any depth but **not** the apex. A bare `*` is an error.
- `:port` is optional. The default allows port 443 only. Port 80 and other ports must be listed explicitly.
- Hosts are lowercased, IDNA-encoded to punycode, and stripped of a trailing dot before matching.
- IP literals are allowed only as exact entries. CIDR ranges are not supported in v1.

### Merge semantics

- **Allows are a union** across layers: `filesystem.read`, `filesystem.write`, `network.allow`, `network.unix_sockets`.
- **Denies are a union and always win** over allows, whatever layer they come from.
- `[[credentials]]` and `[[gate]]` entries are concatenated in layer order. A later entry with the same `name` (credentials) or the same rule `id` (gate) replaces the earlier one. Consumer LLDs define evaluation order beyond that.
- **The deny/allow nesting rule (parity).** Landlock can only allow, so an allow whose subtree contains a denied or protected path cannot be enforced on Linux. Resolution therefore **rejects** any resolved `read` or `write` path that is an ancestor of, or equal to, a denied or protected path, on **both** platforms.
  - Exception: a `deny` inside `{project}` (e.g. `{project}/.env.production`) is accepted. The Linux sandbox LLD must show it can enforce it. Otherwise this exception is removed (see Open Questions).

### Protected paths (built-in, non-removable)

The built-in base declares a set of **protected paths**: denies that no layer can lift. Categories, with the exact list owned by the EARS specs:

- SSH and GPG: `~/.ssh`, `~/.gnupg`
- Cloud credentials: `~/.aws`, `~/.config/gcloud`, `~/.azure`, `~/.kube`, `~/.docker/config.json`, `~/.oci`
- Tool tokens: `~/.netrc`, `~/.git-credentials`, `~/.npmrc`, `~/.pypirc`, `~/.cargo/credentials.toml`, `~/.config/gh`
- Password stores and keychains: `~/.password-store`, `~/Library/Keychains`
- Browser profiles: Chrome, Firefox, Safari and Brave profile directories on both OSes
- **airlock's own state:** `~/.config/airlock`, the trust store and the audit directory. The agent must never be able to rewrite its own policy, trust, or audit trail.

## Trust Model for Project Policy

`airlock.toml` lives in the project directory, which the agent can write to. It also arrives with cloned repositories. Two hazards follow:

1. A malicious repository can ship a permissive `airlock.toml`.
2. A prompt-injected agent can edit `airlock.toml` to widen its *next* session.

Landlock cannot protect a single file inside a writable tree, so on Linux the file cannot be made read-only to the agent. The defense is therefore **review-before-use**, as in `direnv allow`, and it works the same way on both OSes:

- The **trust store**, at `$XDG_STATE_HOME/airlock/trust.toml` (default `~/.local/state/airlock/`, and a protected path), records `(canonical airlock.toml path, SHA-256 of its contents)` pairs the developer has approved.
- At session start, if the project file's hash is in the trust store, it loads. Otherwise:
  - **Interactive:** airlock shows the file, or a diff against the last trusted version when one is recorded, and asks the developer to trust it (yes or no). Yes records the hash. No aborts the session.
  - **Non-interactive** (`--non-interactive` or no TTY on stdin): the session aborts with an error naming `airlock policy trust`.
- **Restrictions that apply even after review.** Project-layer policy may **not**:
  - (a) declare `[[credentials]]`, so a repo cannot bind your token to its chosen destination,
  - (b) lift or override protected paths, which no layer may do anyway, or
  - (c) declare a managed-policy source.

  Each of these is an error, not a silent drop.
- When airlock itself writes `airlock.toml`, through `airlock init` or a break-glass "allowlist permanently", it updates the trust store in the same operation. The developer is not re-prompted for airlock's own writes.
- A change made to `airlock.toml` **during** a session has no effect on that session, which resolved its policy at start. It surfaces at the next session start as "changed since last trusted" and is shown as a diff.

## Signed Managed Policy

The brief requires remote-policy ingestion to be possible in the OSS binary. v1 ships `SignedFileProvider`:

- It is configured only in the user layer:

  ```toml
  [managed]
  path = "/path/bundle.toml"
  pubkey = "<minisign ed25519 public key>"
  ```
- The bundle is an ordinary policy file plus a detached **minisign** (Ed25519) signature at `<path>.minisig`. Verification costs about 50 µs.
- A missing bundle, a missing signature, a bad signature, or an untrusted key: the session fails closed.
- Merge rules are the same as for other layers: union of allows, and denies win. So in v1 a managed layer can *add* allows and denies, but cannot *restrict* the user's or project's allows. Ceiling or lock semantics for fleet governance are left to the enterprise layer (see Open Questions).

## Resolution Pipeline

```
providers ──load──▶ layers (parsed, shape-valid, tokens expanded, canonicalized, provenance attached)
          ──trust gate──▶ project layer approved or session aborted
          ──layer restrictions──▶ project-layer bans enforced
          ──merge──▶ union allows, union denies, concat credentials/gates
          ──validate──▶ nesting rule, protected-path rule, cross-reference checks
          ──▶ ResolvedPolicy { rules + provenance, policy_hash }
```

- `policy_hash` is the SHA-256 of a canonical serialization of the `ResolvedPolicy`. It is recorded in the audit session header.
- Every rule in `ResolvedPolicy` keeps its provenance (`provider`, `source`, `line:col`). Consumers include it when they emit audit events. `airlock policy explain` (owned by the CLI LLD) prints the resolved policy with provenance.
- Errors point to `file:line:col` and name the rule violated.

## Persisting Break-Glass Allowlists

When the developer chooses "allowlist permanently" in a break-glass prompt (GATE), POL's writer:

1. Adds the entry to the **project** `airlock.toml`, creating the file if absent, using a format-preserving TOML editor so comments and ordering survive.
2. Writes atomically (temp file plus rename).
3. Updates the trust store with the new hash.
4. Emits an audit event.

The *running* session receives the grant through GATE's in-memory session overlay, not by re-resolving policy.

## Decisions & Alternatives

| Decision | Chosen | Alternatives Considered | Rationale |
|----------|--------|------------------------|-----------|
| Format | TOML, `deny_unknown_fields` | YAML; JSON; Rego/CEL | TOML is the Rust-ecosystem norm (`Cargo.toml`), and strict unknown-key rejection is fail-closed. A policy language is overkill for v1 and slows startup. |
| Layer merge | Union of allows; denies win; credentials/gates concatenated with replace-by-name | Last-layer-wins override; full per-key override | Least surprise, and denies can only tighten. Matches how security teams reason about deny-lists. |
| Allow containing a deny | Rejected on both OSes (except denies inside `{project}`, pending proof) | Allow on macOS only; emulate on Linux | Landlock can only allow, and the parity requirement forbids OS-specific meaning. |
| Project file integrity | Review-before-use trust store (direnv model), plus project-layer bans | Make file read-only in sandbox; ignore project files | Read-only is impossible with Landlock inside a writable tree. Ignoring project files breaks the team-shared-config story. |
| Credentials in project layer | Forbidden | Allowed with review | A wrong review of a credential binding lets a repo send your token anywhere. That is the worst failure in the product, so remove the possibility. |
| Managed policy signature | minisign (Ed25519) detached signature | X.509/PKCS#7; Sigstore | Tiny verification code, fast, and a well-known format. Sigstore needs network access and is enterprise-grade machinery. |
| Env var expansion in paths | Not supported | `$VAR` / `${VAR}` | Keeps policy independent of ambient state, and avoids surprises from repo-supplied files. |
| Hot reload | None. Policy is fixed for the session | Watch files and re-resolve | Simpler reasoning, no TOCTOU between sandbox and proxy views. Break-glass covers in-session changes. |
| Config location on macOS | `~/.config/airlock` (XDG) on both OSes | `~/Library/Application Support/airlock` | One documented path for both platforms, which helps CLI parity. |

## Open Questions & Future Decisions

### Resolved
1. ✅ Policy file name and location: `airlock.toml` at the project root, plus `~/.config/airlock/config.toml` (HLD).
2. ✅ Extension seam: an ordered list of `PolicyProvider`s, with local-file defaults (HLD).

### Deferred
1. **Denies inside `{project}` on Linux.** Landlock cannot revoke a file inside a granted tree. Options: (a) grant `{project}` as a set of per-child rules that skip denied entries, (b) enforce via the connect/seccomp path, or (c) drop the exception and reject. To be decided in the Linux sandbox LLD (Batch 2).
2. **Allow ceilings for managed layers** ("org says only these domains, regardless of local allows"). Left out of v1 merge. Needed if enterprise lockout is to be a provider-only change. Otherwise the enterprise build needs its own resolver strategy.
3. **Presets referencing presets** (`extends` chains). Disallowed in v1 to keep resolution flat.
4. **Delayed escape through files written in the project.** The agent can write files that run code *outside* the sandbox later, when the developer acts:
   - `.git/hooks/*`
   - `.git/config` (`core.fsmonitor`, `core.hooksPath`, `core.sshCommand`, aliases)
   - `.envrc`
   - `.vscode/tasks.json`

   Should the built-in base deny writes to `{project}/.git/hooks` and `{project}/.git/config` by default? Legitimate costs: `git push -u` and `git remote add` write `.git/config`. This depends on Deferred #1, because it is a deny inside `{project}`.

## References

- HLD: `docs/high-level-design.md` — Approach §5, Threat model boundary, Key Design Decisions
- Consumers: Linux sandbox (LNX), macOS sandbox (MAC), Egress (EGR), Credential broker (CRED), Action gating (GATE), Audit (AUD), CLI (CLI)
- direnv `allow` model; minisign signature format
