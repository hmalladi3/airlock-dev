# Credential Broker

**EARS prefix:** `CRED` · **Crate:** `sandbox-core` (model, substitution, scrubbing), platform crates (OS secret stores) · **HLD:** Approach §2; Goal 3; System Design → Components (credential broker)

## Context and Design Philosophy

The agent must be able to *use* the developer's API keys and tokens without ever *holding* them. This LLD owns:

- where real secrets come from (sources);
- which environment variables are stripped and what placeholders replace them;
- the binding of each secret to its permitted destinations;
- substituting the real value into outgoing requests;
- scrubbing real values out of responses;
- registering secrets with the audit scrubber;
- the macOS ancestor-environment warning (D2).

Guiding principles:

1. **The agent never holds a real value.** It never appears in the agent's environment or memory, in any file the agent can read, or in any response the agent receives.
2. **Destination-bound, headers only, TLS only.** A real value is written only into **request headers** of **TLS-intercepted** requests whose host matches the credential's **destinations**. Never into URLs, query strings or bodies. Never over plain HTTP. Never to any other host.
3. **Fail closed.** A secret that can't be resolved is never silently skipped: the request it was needed for is denied.
4. **Lazy resolution.** Secrets from slow sources (OS stores) are resolved on first use, not at startup, so they cost nothing against the startup budget.

## Credential Model

`[[credentials]]` entries are allowed in the built-in, managed and user layers only (POL-PROJ-001):

```toml
[[credentials]]
name         = "github"                       # unique id; audit + redaction label
source       = "env:GITHUB_TOKEN"             # where the real value comes from
placeholder_env = ["GITHUB_TOKEN", "GH_TOKEN"]  # env vars the agent sees, set to the placeholder
destinations = ["github.com", "api.github.com", "codeload.github.com", "uploads.github.com", "raw.githubusercontent.com"]
inject       = { header = "Authorization", scheme = "bearer" }   # used when the request carries no placeholder
```

| Field | Rule |
|---|---|
| `name` | Required, unique across the resolved policy (POL-MERGE-003). LDH characters only. |
| `source` | Required. One of: `env:<NAME>`, `file:<path>`, `os-store:<service>/<account>`. |
| `placeholder_env` | Optional list of environment variable names set in the agent's environment to this credential's placeholder. |
| `destinations` | Required, non-empty. Uses the POL domain grammar (POL-NET-001…007). Wildcards are allowed in trusted layers. A wildcard on a private-section public suffix is **rejected** here in every layer: a credential must never go to `*.githubusercontent.com`-style shared hosting. |
| `inject` | Optional. Either `{ header = "<Name>", scheme = "bearer" \| "raw" \| "token" }`, or `{ basic_user = "<user>" }` for HTTP Basic auth with the secret as the password. |

Every credential destination must also be reachable: CRED adds its destinations to `network.allow` implicitly. Credentials with **request-signing schemes** (AWS SigV4, HMAC-signed webhooks, OAuth 1.0a) **can't be supported by substitution**, because the client signs with the secret itself. They are documented as unsupported in v1; the enterprise tier's short-lived credentials are the path for them.

### Built-in credential catalog

The built-in base layer ships entries for well-known variables, so common tools work with no configuration. A catalog entry is active only when its source variable is present in the launching environment:

| Catalog `name` | `source` | Destinations |
|---|---|---|
| `anthropic` | `env:ANTHROPIC_API_KEY` | `api.anthropic.com` |
| `openai` | `env:OPENAI_API_KEY` | `api.openai.com` |
| `github` | `env:GITHUB_TOKEN`, then `env:GH_TOKEN` | `github.com`, `api.github.com`, `codeload.github.com`, `uploads.github.com`, `raw.githubusercontent.com`, `objects.githubusercontent.com` |
| `gitlab` | `env:GITLAB_TOKEN` | `gitlab.com` |
| `npm` | `env:NPM_TOKEN` | `registry.npmjs.org` |
| `huggingface` | `env:HF_TOKEN` | `huggingface.co` |

The user layer may replace any catalog entry by `name`, for example to change the source to `os-store:` or to add an enterprise GitHub host. Presets still contain no credentials (POL-FILE-007): the catalog lives in the built-in base, and its destinations are fixed by airlock.

### Sources

| Source | Resolution | Notes |
|---|---|---|
| `env:<NAME>` | Read from the supervisor's launching environment **at startup** (needed for stripping). | The value lives in the developer's shell. See *Ancestor-environment warning*. |
| `file:<path>` | Read lazily on first use. | The path must be absolute and must lie outside every `read`/`write` grant (otherwise the agent could read it directly). It must be owned by the uid, not group- or world-readable, and not a symlink. A violation aborts session start. Trailing newlines are stripped. |
| `os-store:<service>/<account>` | Read lazily on first use. macOS: a Keychain generic-password item (`SecItemCopyMatching`). Linux: Secret Service over D-Bus (`org.freedesktop.secrets`), by `service`/`account` attributes. | `airlock secret set <name>` (CLI LLD) writes items in this format. On Linux without a Secret Service provider, the credential fails at first use with a clear error. |

**Resolution failure.** If a source is missing, empty, unreadable, or the OS store refuses (e.g. the user dismisses a Keychain prompt), the credential is **unavailable for the session**. Requests that need it are denied with `403` reason `credential_unavailable` (EGR), and `cred.withheld` is recorded once per credential.

**Memory hygiene.** Real values are held in zeroize-on-drop buffers, locked with `mlock` where `RLIMIT_MEMLOCK` allows, and never logged. The supervisor is non-dumpable on Linux (LNX-SELF-001). On macOS it sets `RLIMIT_CORE` to 0.

## Environment Stripping and Placeholders

At startup, CRED computes the agent's credential-related environment (PROC-SPAWN-009):

1. **Strip** every variable named by an active credential's `env:` source.
2. **Strip** every variable whose name matches the **secret-name heuristic**: the suffixes `_TOKEN`, `_SECRET`, `_API_KEY`, `_APIKEY`, `_PASSWORD`, `_PASSWD`, `_ACCESS_KEY`, `_PRIVATE_KEY`, `_CREDENTIALS`, plus `AWS_SECRET_ACCESS_KEY`, `AWS_SESSION_TOKEN`, `GOOGLE_APPLICATION_CREDENTIALS`, `AZURE_CLIENT_SECRET`. Exception: names listed in `[env] pass` (user and managed layers only).
3. **Set** each `placeholder_env` name to that credential's **placeholder**.
4. **Notice.** Print one stderr line listing stripped variables that have no binding. Example: `airlock: withheld 2 env vars with no credential binding: STRIPE_SECRET_KEY, FOO_TOKEN (see airlock.toml / [env] pass)`.

### Placeholder format

`airlock_<name>_<22 base62 chars>`: 128 random bits, generated per session.

- It is recognizably fake in logs and to humans.
- It is long enough that it never appears by accident.
- It contains no characters that need escaping in headers, URLs or JSON.
- Clients that validate token *prefixes* (rare) may reject it. That is documented, and such credentials can use `inject` instead.

## Substitution (on intercepted requests)

EGR calls CRED for each request on an intercepted connection, after GATE has allowed it.

**If the request's host matches a credential's `destinations`:**
- For each header in the **substitution set** (`Authorization`, `Proxy-Authorization` is never touched, `X-Api-Key`, `Api-Key`, `X-Auth-Token`, `Private-Token`, `X-GitHub-Token`, plus any `inject.header`):
  - replace every occurrence of that credential's placeholder with the real value;
  - for `Authorization: Basic <b64>`, decode, replace inside `user:password`, and re-encode.
- If no header carried the placeholder and `inject` is set, add the header. For `bearer` it reads `Bearer <secret>`, for `token` it reads `token <secret>`, for `raw` it is `<secret>`, and for `basic_user` it is `Basic b64(user:secret)`. An `Authorization` header the client already set (without a placeholder) is **left untouched**.
- Request `Accept-Encoding` is rewritten to `identity`, so the response can be scrubbed (below).
- Record `cred.inject` with the credential name and host. Never the value.

**If a placeholder of any credential appears in a request to a host that is not one of that credential's destinations,** in a header, URL or (when buffered) body:
- the placeholder is **not** substituted, so it is forwarded unchanged and is harmless;
- `cred.withheld` is recorded with reason `destination_mismatch`. This is the signature of a prompt-injected exfiltration attempt;
- GATE is notified so the event can be shown (GATE decides whether to prompt).

**Placeholders in URLs, query strings or bodies, even to a bound host,** are never substituted. Recorded as `cred.withheld` with reason `position_not_header`.

**Plain HTTP** (absolute-form forward requests) never receives a real value. Recorded as `cred.withheld` with reason `plaintext`.

**Degraded** (AUD-FAIL-003): no substitution and no injection. EGR already denies new requests, and any request that still reaches CRED is withheld.

## Response Scrubbing (intercepted connections to bound hosts)

An upstream could reflect a real credential back: echo endpoints, error pages quoting the `Authorization` header, token-introspection APIs. Responses on intercepted connections to a credential's destinations are therefore scrubbed:

- Every **response header value** and the **response body** pass through a streaming Aho–Corasick matcher. The matcher keeps state across chunk boundaries, holding back at most `max_secret_len − 1` bytes.
- It covers each real value bound to that host, in raw, base64 (all three alignments), hex and percent-encoded forms (the AUD-SCRUB-002 variant set).
- Each match is replaced with the credential's placeholder, so a reflected value round-trips as the placeholder.
- When a substitution changes the body length, `Content-Length` responses switch to chunked transfer encoding (HTTP/1.1) or have their length adjusted (HTTP/2).
- Upstream responses that are compressed anyway, despite `identity` being requested, are decompressed before scrubbing for `gzip`, `deflate` and `br`. Any other content encoding gets `502`, reason `unscrubbable_encoding`.

## Audit Integration

- **Redaction set (AUD-SCRUB-003).** When a secret's value is resolved, at startup for `env:` and at first use for others, CRED registers it with the audit writer **before** the first request that uses it is forwarded. The same applies to the EGR proxy token (via EGR) and any value refreshed later.
- **Events.** `cred.inject` and `cred.withheld` carry the credential name, destination host and reason, never values (AUD-EVT-007).

## Ancestor-Environment Warning (macOS, D2)

On macOS, any same-uid process can read another's environment (`KERN_PROCARGS2`), and Seatbelt can't block it. So when an `env:`-sourced credential is active, the real value is readable by the agent from the developer's shell.

- **After** spawning the agent (off the startup critical path), CRED walks the supervisor's ancestors up to launchd. It reads each ancestor's environment and checks whether it contains the value of any active credential.
- For each credential found, it prints one stderr notice per session. Example: `airlock: GITHUB_TOKEN is exported in your shell (zsh, pid 1234). On macOS, sandboxed processes can still read it there. Move it to the Keychain: airlock secret set github`. It is also recorded in `sandbox.applied` with the credential name only.
- The notice can be silenced per credential in user config with `[credentials.warnings] ancestor_env = false`.
- **On Linux** this check is unnecessary: the sandbox can't read other processes' environments (LNX-FS-006), so nothing is printed.

## Decisions & Alternatives

| Decision | Chosen | Alternatives Considered | Rationale |
|----------|--------|------------------------|-----------|
| Where secrets go | Request headers only, intercepted TLS only, bound hosts only | Also URL/query/body | Headers are the standard auth carrier. URLs and bodies get logged, cached and reflected far more often. |
| Substitution trigger | Placeholder in the substitution header set, with optional `inject` fallback | Always inject; only inject | Clients choose their own auth header (Anthropic uses `x-api-key`, GitHub `Authorization`). `inject` covers clients with no credential configured (git). |
| Response scrubbing | Streaming, variant-aware, `identity` encoding requested | None | Reflection would hand the real value to the agent. |
| Built-in catalog | In the built-in base layer, active when its env var exists | In presets; no catalog | Works with no configuration for the common tools. Presets stay credential-free (POL-FILE-007). Destinations are fixed by airlock. |
| Unbound secret-like env vars | Stripped by default, `[env] pass` to keep | Pass through | Fail closed: an unbound token in the agent's environment is exactly what airlock exists to prevent. |
| Resolution timing | `env:` at startup; `file:`/`os-store:` lazily | All at startup | OS-store reads can take tens of ms or prompt the user. Lazy keeps startup in budget. |
| Signing schemes | Unsupported in v1 | Proxy-side re-signing | Re-signing needs request-semantic knowledge per API (SigV4 canonical requests, payload hashing), which is enterprise-grade work. Documented. |

## Open Questions & Future Decisions

### Cascade needed (POL, Batch 1)
1. **`[env]` table** with `pass = [...]`, user and managed layers only. Not in POL's schema yet, so POL-FILE-001 would reject it.
2. **`[credentials.warnings]`** table in the user layer.
3. **Private-suffix wildcard ban on credential `destinations`** in every layer (POL currently bans these only in the project layer, for `network.allow`).
4. **Catalog entries are conditional** (active only when the env var exists). POL's merge has no notion of "conditional entry". Proposal: the built-in provider emits only the catalog entries whose variables are present (resolved at load time).

### Deferred
1. Query-parameter injection (`?key=`) for APIs that require it.
2. Command sources (`cmd:op read …`) for 1Password and similar CLIs.
3. Short-lived token vending (enterprise).

## References

- HLD: Approach §2; Goal 3; macOS gap mitigations
- POL: `[[credentials]]` shape, POL-PROJ-001, POL-MERGE-003, POL-FILE-007
- EGR: interception, request pipeline, `credential_unavailable` responses
- GATE: `destination_mismatch` notification
- AUD: AUD-SCRUB-002/003, AUD-EVT-007, AUD-FAIL-003
- MAC: Platform Differences (environment exposure); LNX-FS-006
- PROC: PROC-SPAWN-009
