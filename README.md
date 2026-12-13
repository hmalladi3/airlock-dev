# airlock

Run AI coding agents on your laptop without handing them your SSH keys, cloud credentials and the
whole internet. `airlock run -- claude` puts the agent in an OS-native sandbox in about a
millisecond: no Docker, no VM, no root, no daemon. It is a single static binary for macOS and
Linux. The agent sees placeholder secrets that only turn real at the network boundary, and only
for the host each one is bound to. Destructive actions pause for your approval, and every
decision goes into a tamper-evident audit log.

Status: pre-release (0.1.0 in development). Design documents live in [`docs/`](docs/high-level-design.md).

## Demo

[`demo/record.sh`](demo/record.sh) records a scripted agent ([`demo/fake-agent.sh`](demo/fake-agent.sh))
trying to read `~/.ssh/id_ed25519`, exfiltrate `$GITHUB_TOKEN`, and `git push --force`. The key
read is denied, the token in the agent's environment is a placeholder, the exfiltration host is not
on the allow list, the real token is injected only on the request to `api.github.com`, and the
force push stops at a terminal prompt.

```sh
brew install airlock-sh/tap/airlock
cd your-project
airlock init            # detects your agent and toolchains, writes airlock.toml
airlock run -- claude
```

`airlock init --yes` accepts every detected default without asking, for scripts and dotfiles.
When nobody is at the terminal (`--non-interactive`), anything that would prompt is denied.

## Presets

`airlock init` composes these; `extends = [...]` in `airlock.toml` uses them directly.

| Preset | Grants |
|---|---|
| `claude-code`, `codex`, `cursor-agent` | the agent's own config and state dirs, its API hosts, and its credential binding; `claude-code` and `codex` also read npm global installs under nvm, volta, fnm, asdf, mise, bun or `~/.npm-global` |
| `rust` | read `~/.rustup`, write the cargo registry and git caches; crates.io and static.rust-lang.org |
| `node` | read nvm/volta/fnm installs, write the npm, yarn and pnpm caches; the npm and yarn registries |
| `python` | read pyenv and uv Pythons, write the pip and uv caches; pypi.org and files.pythonhosted.org |
| `go` | write the module and build caches; proxy.golang.org and sum.golang.org |

No preset lets the agent create new ptys. Tools that spawn their own (pexpect, node-pty, `script`,
some agents' interactive sub-shells) need `[terminal] new_ptys = true` in your user config, which
also exposes your other terminals to the agent (see *Security limitations*). Project files can't
set it.

`airlock policy explain` prints the resolved policy with each rule's source.

## Benchmarks

`make bench` reproduces these numbers on your machine; [docs/bench.md](docs/bench.md) describes
the method and the reference hardware.

| | macOS 15.6, Apple M4 | Bar |
|---|---|---|
| airlock's pre-spawn setup, p50 / p95 | 1.22 / 1.50 ms | p50 < 1.5 ms |
| End-to-end: launching `airlock run -- <agent>` until the agent execs, over launching it directly, p50 | 4.77 ms | published |
| Whole `airlock run -- /usr/bin/true` session over `/usr/bin/true`, p50 (includes the audit log's durable seal) | 11.7 ms | published |
| Added latency per proxied request, p99 (tunnel / intercept / intercept with credential substitution and scrubbing) | 0.00 / 0.02 / 0.14 ms | < 1 ms |
| Idle rss of the airlock process | 6.2 MB | < 15 MB |

On Linux 6.8 (an arm64 VM, not reference hardware) setup is 0.89 ms and the end-to-end delta
1.84 ms.

The bar is airlock's own work before the agent starts. The end-to-end figure also counts what any
wrapper pays (loading a second binary, launching the agent as a second process) and the
password-database lookup airlock does instead of trusting `$HOME`; we publish it so you don't have
to reverse-engineer it with `hyperfine`.

## How it works

- **Containment.** Linux: Landlock (filesystem and, on 6.7+, TCP) plus a seccomp filter, applied
  by airlock to the agent before exec. macOS: a Seatbelt profile generated from the policy. The
  agent can write only the project, its declared caches and a private temp dir; credential stores
  such as `~/.ssh`, `~/.aws` and the Keychain are denied.
- **Egress.** The agent's only route out is airlock's local proxy. Hosts are allowed per policy;
  everything else is refused. The agent can't open its own sockets or send raw DNS; the proxy
  resolves names and refuses private and loopback destinations unless the policy allows them.
- **Credentials.** Real secrets stay in airlock's process, read from your environment, a file or
  the OS secret store (`airlock secret set`). The agent gets a placeholder; the proxy terminates
  TLS for bound hosts, swaps the placeholder for the real value only on requests to the bound
  destination, and scrubs it from responses.
- **Break-glass.** Gated actions (an unlisted host, `git push --force`, writes outside the grant)
  pause the agent and show a prompt over the terminal: allow once, allow for the session, or deny.
- **Guard.** Git hooks and config keys the agent writes that would run code outside the sandbox are
  quarantined or reverted; `airlock guard review` lets you inspect and restore them.
- **Audit.** Every decision is a hash-chained record per session. `airlock verify` checks the chain,
  `airlock replay` shows it, `airlock export` writes it with secrets redacted.

## Threat model

airlock defends against a prompt-injected or rogue agent, and everything it starts, acting with
your uid inside the session. It does not defend against root or kernel compromise, against you, or
against processes outside the session. See [SECURITY.md](SECURITY.md).

### Security limitations

- **macOS: sandboxed processes can listen on all interfaces.** Seatbelt can't limit the address a
  socket binds to, so a sandboxed process may accept connections from other hosts on the LAN on a
  port it binds. Its outbound traffic stays confined to the proxy and the allowed loopback ports.
- **macOS: sandboxed processes can read the environment of other processes owned by the same
  user.** Seatbelt doesn't mediate `KERN_PROCARGS2`. airlock zeroes the secrets in its own initial
  environment, and credentials reach requests through the proxy, never the agent's environment;
  other programs you run may still keep secrets in theirs.
- **The guard acts after the write.** Between the agent writing a hook or config key and the guard
  quarantining it there is a short window; airlock's own git operations are unaffected, but a
  program outside the session could run the file in that window.
- **New ptys are off by default.** Programs that create a pty and open its slave (pexpect,
  node-pty, `script`) fail inside a session, because opening a pty slave means being able to open
  your other terminals too. Setting `[terminal] new_ptys = true` in your user config
  (`~/.config/airlock/config.toml`; project files can't set it) allows it, at the cost of letting
  the agent open your other terminals to read keystrokes or write output.
- **Keychain-only clients.** Tools that only read credentials from the macOS Keychain (for example
  Claude Code's subscription login) can't reach it from inside the sandbox; use the token-based
  login and `airlock secret set` instead.

## Install

Homebrew (macOS and Linux):

```sh
brew install airlock-sh/tap/airlock
```

Or the install script, which verifies the release signature before installing to `~/.local/bin`
(no sudo):

```sh
curl -fsSL https://github.com/airlock-sh/airlock/releases/latest/download/install.sh | sh
```

Releases are signed with minisign. The public key is:

```
RWRm7hZ0Cng7gTMK+eMSLj7Tzv0oV6Ss6ChEp7VWEFqLrG1UzC7NkC//
```

Verify by hand with `minisign -Vm SHA256SUMS -P RWRm7hZ0Cng7gTMK+eMSLj7Tzv0oV6Ss6ChEp7VWEFqLrG1UzC7NkC//`. macOS binaries are also signed with a
Developer ID and notarized. Linux needs kernel 5.13 or newer (Landlock); `airlock doctor` reports
what your system supports.

### From source

```sh
cargo install --locked --git https://github.com/airlock-sh/airlock airlock
```

Needs the Rust toolchain pinned in `rust-toolchain.toml` (macOS also needs the Xcode Command Line
Tools). Source builds are unsigned; the release binaries above are the signed ones.

## Extending

airlock reads policy and writes audit through two traits in `sandbox-core`: `PolicyProvider`
(where policy comes from) and `AuditSink` (where audit events go). v1 ships local-file
implementations. The trait API is unstable before 1.0; see [CONTRIBUTING.md](CONTRIBUTING.md).

## License

Apache-2.0. See [LICENSE](LICENSE) and [NOTICE](NOTICE). Contributions require the CLA
([CLA.md](CLA.md)).
