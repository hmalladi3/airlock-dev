# Egress Proxy & DNS

**EARS prefix:** `EGR` · **Crate:** `egress` · **HLD:** Approach §1–2; System Design → Egress and trust model; Key Design Decisions (explicit proxy, selective interception, macOS trust, git SSH rewrite)

## Context and Design Philosophy

The kernel layer (LNX/MAC) makes the supervisor's loopback proxy the agent's **only** route to the outside world. This LLD owns that proxy:

- listening and client authentication;
- the HTTP `CONNECT` and forward-proxy protocol;
- enforcing the domain allowlist;
- DNS resolution and checks on resolved destination addresses;
- deciding between an opaque tunnel and TLS interception;
- the airlock CA and runtime trust configuration;
- `airlock trust install/uninstall`;
- the git SSH→HTTPS rewrite;
- the proxy-related environment variables given to the agent.

It does **not** own:
- **credential substitution** (CRED), which runs inside intercepted requests;
- **action classification and prompts** (GATE). EGR calls GATE with a request descriptor and acts on its verdict.

Guiding principles:

1. **Fail closed.** Any error in parsing, resolution, policy lookup, TLS or upstream verification ends in a denial with a reason. Traffic is never forwarded unchecked.
2. **Tunnel by default; intercept only where needed.** Interception happens only for destinations that have a credential binding (CRED) or a gate rule that inspects requests (GATE). Everything else is an opaque byte tunnel. That keeps TLS breakage and latency confined to those destinations.
3. **Never weaken upstream TLS.** On intercepted connections, airlock verifies the upstream certificate at least as strictly as the client would.
4. **Budgets:**
   - startup share **≤ 150 µs**;
   - added latency per request **≤ 1 ms at p99**, excluding upstream network time;
   - the whole airlock process **< 15 MB** RSS at idle.

## Listener and Client Authentication

| Platform | Listener |
|---|---|
| Linux | A fresh socket bound to `127.0.0.1:0`, so the port is ephemeral. |
| macOS | The **slot's pre-bound socket**, handed over by MAC (MAC-SLOT-001). Rebinding would let another process grab the port in between, so the socket is never re-bound. |

Every client must pass **all** applicable checks. Otherwise the proxy responds `407 Proxy Authentication Required` (token missing or wrong) or closes the connection (peer-port check), and records `net.request` with reason `client_unauthenticated`.

1. **Per-session token** (both OSes). A 256-bit random value, sent as `Proxy-Authorization: Basic base64("airlock:<token>")` on every `CONNECT` and forward request. The agent receives it through the userinfo of the proxy URLs (*Environment*).
   - It is registered with the audit scrubber like a secret (AUD-SCRUB-003), so it never appears in logs.
   - It changes every session. A process from an earlier or crashed session can reach a reused slot port but can't use the proxy (D1).
2. **Published peer port** (Linux only). The connection's peer port must be one the connect supervisor published for an allowed proxy connect (LNX-NET-001). A process outside the session, whether another user or an unsandboxed process of the same user, can't get past this even if the token leaks.

## Request Handling

### Supported forms

| Form | Handling |
|---|---|
| `CONNECT host:port` | Tunnel or intercept, see *Mode*. |
| Absolute-form plain HTTP (`GET http://host/path HTTP/1.1`) | Forwarded after the same checks. Port 80 must be allowed explicitly (POL-NET-002). Credentials are **never** substituted into plain HTTP (CRED). |
| Origin-form requests, or any other method or scheme | `400`, recorded. |

The proxy speaks HTTP/1.1 to clients. HTTP/2 to the proxy itself (h2c) is not supported. Inside an intercepted TLS session, ALPN offers `h2` and `http/1.1`, mirroring what the upstream accepts.

### Decision pipeline (per request)

```
authenticate client ─▶ parse target (host, port) ─▶ normalize host (POL-NET-003 rules)
  ─▶ degraded? ─yes─▶ 503 (AUD-FAIL-003)
  ─▶ allowlist match (network.allow)?
        no  ─▶ GATE.network_access(descriptor) ─▶ allow_once | allow_session | allowlist | deny
        yes ─▶ continue
  ─▶ resolve (DNS) ─▶ destination address check ─▶ choose mode (tunnel | intercept)
  ─▶ tunnel: connect upstream, splice bytes
  ─▶ intercept: TLS-terminate with an airlock leaf cert ─▶ per HTTP request:
        GATE.evaluate(request descriptor) ─▶ CRED.substitute(request) ─▶ forward ─▶ CRED.scrub(response)
  ─▶ record net.request
```

### Host and port rules

- A `CONNECT` host is normalized like policy patterns: lowercase, IDNA → punycode, trailing dot stripped. A host that fails normalization gets `400`.
- An IP-literal `CONNECT` target must match an IP-literal allow entry exactly. A hostname allow entry never covers an IP-literal request.
- No allow entry and no GATE approval: `403` with header `X-Airlock-Denied: <reason>` and a one-line plain-text body naming the host and how to allow it (`airlock.toml` `network.allow`).

### DNS resolution and destination checks

- Resolution goes through the platform resolver (`getaddrinfo` on a dedicated resolver pool), so `/etc/hosts`, VPN split DNS, and corporate resolvers behave exactly as they do outside the sandbox.
- Results are cached in memory for 30 s per host. No negative caching beyond 5 s.
- **Resolved-address checks, after an allow decision.** The proxy refuses to connect to:
  - loopback (`127.0.0.0/8`, `::1`);
  - unspecified (`0.0.0.0`, `::`);
  - link-local (`169.254.0.0/16`, `fe80::/10`);
  - cloud metadata (`169.254.169.254`, `fd00:ec2::254`);
  - multicast and broadcast.

  These are checked on every resolved address. Addresses that fail are dropped, and if none remain the request gets `403` with reason `destination_address_blocked`. This blocks DNS rebinding through an allowed name to local services and metadata endpoints. Loopback access goes only through `network.loopback_ports`, which the kernel enforces.
- **Private addresses** (RFC 1918, `fc00::/7`) are allowed when the host matched an allow entry. Corporate internal hosts commonly resolve there.
- Upstream connections try the resolved addresses in resolver order, with a 250 ms stagger between address families (Happy Eyeballs v2). The connect timeout is 10 s.
- Every resolution is recorded as `dns.resolve`.

### Mode: tunnel vs intercept

A `CONNECT` is **intercepted** when either is true:
- a credential binding's destination matches the host (CRED); or
- a gate rule that needs request inspection (method, path or body) matches the host (GATE).

Otherwise it is **tunneled**: airlock connects to the upstream and copies bytes both ways without parsing them.

A `CONNECT` to a port other than 443 that would be intercepted is intercepted only if the upstream speaks TLS. airlock peeks for a TLS ClientHello from the client. If there isn't one, the request is denied with `intercept_requires_tls`, never tunneled as plaintext with credentials.

### TLS interception

- **Client side.** airlock presents a leaf certificate for the `CONNECT` host, signed by the airlock CA (*CA*):
  - ECDSA P-256;
  - valid from 1 h before now to 24 h after;
  - SAN set to the host.

  Leaf certificates are minted on first use per host and cached in memory for the session. The client's SNI must equal the `CONNECT` host. A mismatch is closed with `sni_mismatch`.
- **Upstream side.** airlock does its own TLS handshake, verifying against the **platform verifier**: the system trust store, including enterprise-installed roots, with standard hostname verification and revocation where the platform does it. A verification failure is answered to the client as `502` with `upstream_tls_invalid`. **No option disables upstream verification.**
- **HTTP handling.** Each request inside the intercepted session is parsed, run through GATE and CRED, and forwarded. Bodies stream through, except that GATE may require a request body to be buffered up to 64 KiB (GATE owns when). Responses stream back through CRED's scrubber.
- **Upgrades.** WebSocket and other `Upgrade` requests are evaluated by GATE and CRED at the handshake. After a successful upgrade, frames are copied opaquely.
- **Certificate-pinning clients** fail on intercepted hosts. This is documented. The remedy is to not bind credentials or inspection rules to that host.

### Degraded and shutdown behavior

- **Degraded** (AUD-FAIL-003): new requests get `503` with reason `audit_degraded`, and every open tunnel and intercepted connection is closed immediately.
- **Shutdown** (PROC-STOP-002): the listener stops accepting connections. Open connections are closed when PROC's forced phase ends.

## Certificate Authority and Runtime Trust

### The airlock CA

- **One CA per user, not per session.** `airlock trust install` must add a stable certificate to the macOS Keychain, and a per-session CA can't be trusted that way.
  - It is an ECDSA P-256 root with `CA:TRUE, pathlen:0` and a 10-year validity, generated on first use.
  - Subject: `CN=airlock local interception CA (<username>@<hostname>)`.
- **Storage.** `<state dir>/ca/ca.pem` (certificate) and `<state dir>/ca/ca.key` (key, `0600`). The state dir is a protected path (POL-PROT-002) and is integrity-checked (POL-LOC-005), so the agent can never read the key.
- **Rotation.** `airlock trust rotate` generates a new CA. If the old one was installed in the Keychain, it is removed and the new one is installed in its place.
- **Risk.** Once the CA is trusted in the Keychain, anyone holding the key can intercept that user's TLS in *any* application that trusts the login keychain. Protecting the key is therefore critical. `trust install` is opt-in, and its prompt states this risk.

### Trust bundle

Clients configured through `SSL_CERT_FILE`-style variables *replace* their default roots. A bundle holding only the airlock CA would break every tunneled TLS connection. The agent therefore gets a **combined bundle**: platform roots plus the airlock CA.

- **Linux:** the distro bundle (the first that exists of `/etc/ssl/certs/ca-certificates.crt`, `/etc/pki/tls/certs/ca-bundle.crt`, `/etc/ssl/ca-bundle.pem`, `/etc/ssl/cert.pem`), followed by the airlock CA.
- **macOS:** the anchors from the System, SystemRoots, admin and login keychains, exported through Security.framework, followed by the airlock CA.
- **Caching.** The bundle is built once and cached at `<state dir>/ca/bundle-<sha256>.pem`. It is rebuilt when the source file's hash changes (Linux), when it is more than 24 h old (macOS), or on `airlock trust refresh`. Startup only reads the cached path, so it fits the budget.
- Building the bundle never blocks startup when a valid cached bundle exists. A stale cache is used and rebuilt in the background. With no bundle at all (first run), it is built synchronously, as a one-time cost.

### Environment for runtimes

| Variable | Value | Covers |
|---|---|---|
| `SSL_CERT_FILE` | combined bundle | OpenSSL-based clients (Python `ssl`, Ruby, curl with OpenSSL), Go on Linux, `rustls-native-certs` on Linux |
| `REQUESTS_CA_BUNDLE`, `CURL_CA_BUNDLE`, `PIP_CERT`, `GIT_SSL_CAINFO`, `CARGO_HTTP_CAINFO`, `AWS_CA_BUNDLE`, `NIX_SSL_CERT_FILE`, `DENO_CERT`, `HEX_CACERTS_PATH` | combined bundle | requests, curl, pip, git, cargo, AWS SDKs, Nix, Deno, Hex |
| `NODE_EXTRA_CA_CERTS` | airlock CA only (additive) | Node.js, npm, yarn, pnpm |

**macOS Keychain-only clients** (Go ≥ 1.18, `rustls-platform-verifier`/`native-certs` on macOS, Security.framework-based `curl`) ignore these variables:
- On **tunneled** hosts they work unchanged.
- On **intercepted** hosts they fail TLS until `airlock trust install`. This is documented, and the `net.request` audit records the client-side handshake failure as `client_tls_untrusted`.

### `airlock trust install` / `uninstall` (macOS)

- **install:** `security add-trusted-cert -r trustRoot -p ssl -k ~/Library/Keychains/login.keychain-db <ca.pem>`. This is user-domain trust and shows one native authorization prompt. It is limited to the SSL policy.
- **uninstall:** `security delete-certificate -Z <sha1>` on the login keychain, plus removal of the trust settings for it.
- **On Linux** both commands print that no installation is needed (variables cover all supported runtimes) and exit 0.

## Agent Environment Contributions

EGR contributes these variables (PROC-SPAWN-009). Inherited values of the same variables are **overwritten**:

| Variable | Value |
|---|---|
| `HTTP_PROXY`, `HTTPS_PROXY`, `ALL_PROXY`, and lowercase `http_proxy`, `https_proxy`, `all_proxy` | `http://airlock:<token>@127.0.0.1:<port>` |
| `NO_PROXY`, `no_proxy` | `localhost,127.0.0.1,::1`. Loopback goes direct, where the kernel enforces `network.loopback_ports`. Any inherited `NO_PROXY` hosts are dropped: they would only cause direct connections that the kernel denies. |
| `npm_config_proxy`, `npm_config_https_proxy` | same proxy URL (npm reads its own config keys) |
| `NODE_USE_ENV_PROXY` | `1` (Node ≥ 24 built-in `fetch` and `http` honor the proxy variables) |
| Trust variables | see table above |
| `GIT_CONFIG_COUNT`, `GIT_CONFIG_KEY_<n>`, `GIT_CONFIG_VALUE_<n>` | Appended after any inherited entries, which keep their indices. The count is updated. Entries: see *Git over SSH*. |

Clients that ignore proxy variables (e.g. Node < 24 code using raw `http` without an agent, or JVM tools without `-Dhttps.proxyHost`) can't reach the network. Their direct connections are denied by the kernel. This is documented in the compatibility matrix (REL).

## Git over SSH

For every **exact** hostname in `network.allow` (wildcards excluded), EGR appends `GIT_CONFIG_*` entries:

- `url.https://<host>/.insteadOf = git@<host>:`
- `url.https://<host>/.insteadOf = ssh://git@<host>/`

`git` then fetches and pushes over HTTPS through the proxy, where CRED substitutes the bound token. Requires git ≥ 2.31 (`GIT_CONFIG_COUNT`). Older git uses SSH, which fails because `~/.ssh` is protected and port 22 isn't reachable. airlock detects `git --version` lazily, only when it is first needed, and warns once.

## Decisions & Alternatives

| Decision | Chosen | Alternatives Considered | Rationale |
|----------|--------|------------------------|-----------|
| Client auth | Per-session token in the proxy URL + published peer port on Linux | Token only; peer port only; unix-socket proxy | Most clients send userinfo from the proxy URL. Peer-port checks add defense in depth where available. Most clients can't use a unix-socket proxy. |
| macOS listener | Adopt the slot's pre-bound socket | Bind in EGR | No race to rebind the stable slot port. |
| CA lifetime | Per user, persistent, rotatable | Per session | `trust install` needs a stable root. The per-session approach in the HLD is superseded (cascade). |
| Trust bundle | Platform roots + airlock CA, cached | airlock CA only | Replacement-style variables would otherwise break every tunneled host. |
| Upstream verification | Platform verifier, never disableable | webpki roots; opt-out flag | Matches what the client would accept, including enterprise roots. No foot-gun. |
| Destination checks | Block loopback, link-local, metadata, multicast; allow private ranges for allowed hosts | Block private too; no checks | Stops DNS-rebinding into local services and metadata without breaking corporate internal hosts. |
| `NO_PROXY` | Fixed to loopback | Inherit the user's | Inherited exclusions only produce kernel-denied direct connects. Loopback must go direct to reach `loopback_ports`. |
| Unknown domains | Delegate to GATE (prompt or deny) | Always deny | The brief's break-glass requirement. |
| HTTP/3 / QUIC | Not supported (UDP denied by kernel) | — | Clients fall back to TCP. |

## Open Questions & Future Decisions

### Cascade needed (HLD)
1. The HLD says "per-session CA". This LLD makes it **per user, persistent**, because `trust install` needs a stable root. The HLD text needs updating on approval.

### Deferred
1. SOCKS5 support for clients that only speak SOCKS.
2. JVM proxy configuration via `JAVA_TOOL_OPTIONS`.
3. h2c (HTTP/2 to the proxy itself).

## References

- HLD: Egress and trust model; Key Design Decisions
- POL: domain grammar (POL-NET-*), `network.loopback_ports`
- LNX: LNX-NET-001 (published peer ports), proxy reachability
- MAC: MAC-SLOT-001 (pre-bound slot socket)
- PROC: PROC-SPAWN-009 (environment assembly), PROC-STOP-002 (shutdown)
- CRED: substitution, response scrubbing, binding lookup
- GATE: network-access prompts, request evaluation
- AUD: `net.request`, `dns.resolve`, AUD-FAIL-003, AUD-SCRUB-003
