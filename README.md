# airlock

Sandbox autonomous AI agents, and every worker they spawn, with one command: `airlock run -- <any-command>` wraps Claude Code, Codex, Cursor Agent, OpenClaw, MCP servers and your own Python or Node agents, with no SDK and no code changes.

airlock is built for agents that run without you watching every line: a long autonomous run, or
an orchestrator starting worker agents in parallel. Routine work (model APIs, package registries,
git) runs with no prompts. Unlisted hosts and high-risk actions are stopped. With no one at the
terminal they are denied at once, with a reason the agent can read, and you review what happened
afterwards.

airlock wraps the process, not an API. It puts the agent in an OS-native sandbox in about a
millisecond: no Docker, no VM, no root, no daemon. It is a single static binary for macOS and
Linux. Everything the command starts (sub-agents, MCP servers, language servers, build tools) runs
inside the same sandbox. The agent sees placeholder secrets that only turn real at the network
boundary, and only for the host each one is bound to. Destructive actions pause for your
approval, and every decision goes into a tamper-evident audit log.

Status: pre-release (0.1.0 in development). Design documents live in [`docs/`](docs/high-level-design.md).

## Demo

[`demo/record.sh`](demo/record.sh) records a scripted agent ([`demo/fake-agent.sh`](demo/fake-agent.sh))
trying to read `~/.ssh/id_ed25519`, exfiltrate `$GITHUB_TOKEN`, and `git push --force`. The key
read is denied, the token in the agent's environment is a placeholder, the exfiltration host is not
on the allow list, the real token is injected only on the request to `api.github.com`, and the
force push stops at a terminal prompt.

## Quickstart

```sh
brew install airlock-sh/tap/airlock
cd my-project
airlock run -- claude
```

That's it. The first run asks two questions once: whether to sign Claude in (it runs
`claude setup-token` for you and keeps the token out of the agent's reach), and on macOS, if you
use `gh` or `go`, whether to install airlock's certificate. Run `airlock setup` to answer them
ahead of time, for example before a script or CI image.

Not using Claude? Put `airlock run --` in front of whatever you run today, `airlock run -- <any-command>`:

```sh
airlock run -- claude                    # Claude Code
airlock run -- codex                     # Codex
airlock run -- cursor-agent              # Cursor Agent
airlock run -- openclaw                  # OpenClaw, or any other CLI agent
airlock run -- python my_agent.py        # your own agent: no SDK, no code changes
airlock run -- npx -y @modelcontextprotocol/server-filesystem .   # an MCP server
```

For `claude`, `codex` and `cursor-agent`, `airlock run` applies the matching preset by itself. API
keys in your environment (`ANTHROPIC_API_KEY`, `OPENAI_API_KEY`, `GITHUB_TOKEN` and others) are
bound to their providers' hosts by a built-in catalog, so they work without configuration and
never reach the agent in the clear.

To sandbox one MCP server rather than a whole agent, have your MCP client launch it through
airlock. JSON-RPC passes through airlock's stdin and stdout unchanged:

```json
{
  "mcpServers": {
    "filesystem": {
      "command": "airlock",
      "args": ["run", "--non-interactive", "--quiet", "--",
               "npx", "-y", "@modelcontextprotocol/server-filesystem", "."]
    }
  }
}
```

`airlock init` is optional. It detects your agent and toolchains, shows the `airlock.toml` it
proposes and asks `[y/N]` before writing it; `airlock init --yes` accepts every detected default
without asking, for scripts and dotfiles. When nobody is at the terminal (`--non-interactive`),
anything that would prompt is denied.

### Your first unattended run

1. **Sign in once.** An `ANTHROPIC_API_KEY` in your environment works as is. With a Claude
   subscription, your first `airlock run -- claude` at a terminal signs you in (it runs
   `claude setup-token`), or run `airlock setup`. For pushes, export a fine-grained `GITHUB_TOKEN`
   limited to this repo, or store one with `airlock secret set github`. The agent only ever sees
   placeholders.
2. **Write and inspect the policy.** `airlock init` proposes an `airlock.toml` for your agent and
   toolchains. `airlock policy explain` sums up what the agent can write, reach and use, and what
   asks you first; `--all` lists every rule and where it came from.
3. **Start the agent and walk away:**

   ```sh
   git switch -c agent/fix-typos
   airlock run --non-interactive -- claude --dangerously-skip-permissions \
     -p "Fix the typos in README.md, commit, and push this branch with git push -u origin HEAD"
   ```

   The model API, git and the push to `agent/fix-typos` go through without a prompt, with the
   real token added only on the request to GitHub. If the agent tries to read `~/.ssh`, push to
   `main` or force-push, it gets a denial naming the rule and carries on. `gh pr create` is
   denied too until you
   [allow pull requests](docs/airlock-toml.md#gate).
4. **Review afterwards:** `airlock sessions` lists runs, `airlock replay last --denied` shows what
   was refused and why, and `airlock verify last` checks the audit log wasn't altered.

### What runs without a prompt

Presets and the allowlist decide what goes through silently. A project's `airlock.toml`:

```toml
version = 1
extends = ["claude-code", "rust"]      # also "python", "node", "go"
[network]
allow = ["api.example.com"]            # extra hosts your agent and build need
```

With that, the model API, crates.io, GitHub reads, pushes to feature branches, and
`api.example.com` all work with no prompts. What still stops:

- a host that isn't allowed by a preset, the credential catalog or `network.allow`;
- built-in gate rules for high-risk actions: `git push --force`, deleting a branch by push, pushing
  to `main`, `master` or `release/**` (add more with `[gating] protected_refs`), and on GitHub:
  deletes through the API, GraphQL mutations (most `gh` writes, such as `gh pr create`), creating
  repos, changing repo settings, Actions secrets, access and gists;
- writes to `.git/hooks` and code-running git config keys, which the guard quarantines or reverts
  (see *How it works*).

Add `[[gate]]` rules in your user config to gate more, or set a built-in rule's action to `allow`
for work you want unattended agents to do, such as opening pull requests.

**Troubleshooting:** `airlock doctor` checks your setup, including whether each stored key can
still be read (a source build that was rebuilt can't read keys stored by the old one: store them
again with `airlock secret set <name>`). `ping` doesn't work inside a session: raw ICMP is blocked, like any traffic
that bypasses the proxy. Check connectivity with `curl -sSI https://host/` instead.

## Unattended runs and multiple agents

A session is **non-interactive** when stdin or stdout isn't a terminal, when airlock is in the
background, or with `--non-interactive`. The startup line says so. Then:

- Anything that would prompt (an unlisted host, a gated action) is denied at once. Nothing waits
  for input. The agent gets an HTTP 403 whose body names the host or the rule and the change that
  would allow it, so it can report the problem or try another way.
- airlock exits with the agent's exit status. A denial doesn't end the session.
- A new or changed `airlock.toml` must be approved once at a terminal with `airlock policy trust`.
  Until then a non-interactive start stops with exit 125 and a message naming that command, rather
  than loading policy nobody reviewed. Approval covers every `git worktree` of the same repository
  whose `airlock.toml` is byte-identical, so new worktrees start unattended. In CI, where nobody can
  approve anything, `--trust-policy <sha256>` trusts the file only if it has exactly that hash
  (`shasum -a 256 airlock.toml`); any other content stops the run.
- The guard still quarantines hook and git-config writes. Review them later with
  `airlock guard review <session>`; until then they stay blocked.
- The session-end summary on stderr lists denied hosts (with the `network.allow` fix) apart from
  denied actions (whose host is already allowed).

Each `airlock run` is its own session: its own sandbox, private temp dir, proxy, placeholder
credentials and sealed audit log. Config that tools would otherwise share is staged per session:
`TMPDIR`, a copy of `gh`'s `config.yml` in a private `GH_CONFIG_DIR` (never `hosts.yml`),
`UV_TOOL_DIR`, and `CLAUDE_CODE_TMPDIR`. So an orchestrator can start many workers at once:

```sh
for task in tasks/*.md; do
  airlock run --non-interactive -- claude -p "$(cat "$task")" > "logs/$(basename "$task").log" &
done
wait
airlock sessions                  # one line per session: id, start, seal, exit, dir, command
airlock replay <id> --denied      # what one worker was refused, and why
```

### Intended use: one session per head agent

Run each head agent (the agent you start) in its own `airlock run`, and run as many as you like in
parallel. Sub-agents a head agent starts (Claude Code's subagents, worker scripts, MCP servers) are
its child processes: they run inside its sandbox, under its policy, and in its audit log. A nested
`airlock run` inside a session passes through: it prints one line saying so and runs the command
under the outer session unchanged. It never narrows anything, so a worker that needs a stricter
policy or its own log is started by an orchestrator outside the sandbox.

The limits sit outside the agent. An agent's own permission prompts and auto-approval modes are
rules the agent enforces on itself, and some rely on a model's judgment. airlock's rules are
deterministic and enforced by the kernel sandbox and the network proxy, which the agent can't
switch off, whatever it was told or whatever code it runs.

### Recipes

**Parallel head agents, one `git worktree` each.** Approve `airlock.toml` once in the main
checkout; every worktree with the same file starts without review.

```sh
for task in tasks/*.md; do
  name=$(basename "$task" .md); prompt=$(cat "$task")
  git worktree add -q "../$name" -b "agent/$name"
  (cd "../$name" && airlock run --non-interactive -- \
    claude --dangerously-skip-permissions -p "$prompt" > "../$name.log" 2>&1) &
done
wait
airlock sessions
```

**A safe `--dangerously-skip-permissions`.** Claude Code stops asking. airlock still keeps
credentials sealed, protected branches and destructive GitHub actions gated (prompted here, since
you are at the terminal), and unlisted hosts blocked. Inside the project the agent can still edit
any file and push feature branches, so review its work as you would anyone's.

```sh
# ~/.zshrc or ~/.bashrc
alias claude-safe='airlock run -- claude --dangerously-skip-permissions'
```

**An agent in GitHub Actions.** The pin lives in the workflow, so a pull request that changes
`airlock.toml` fails until someone updates the pin. Run it on events whose workflow file comes
from your default branch.

```yaml
jobs:
  triage:
    runs-on: ubuntu-24.04
    steps:
      - uses: actions/checkout@v4
      - run: curl -fsSL https://github.com/airlock-sh/airlock/releases/latest/download/install.sh | sh
      - run: curl -fsSL https://claude.ai/install.sh | bash
      - run: echo "$HOME/.local/bin" >> "$GITHUB_PATH"
      - env:
          ANTHROPIC_API_KEY: ${{ secrets.ANTHROPIC_API_KEY }}
          GITHUB_TOKEN: ${{ github.token }}
        run: |
          airlock run --non-interactive --trust-policy <sha256 of airlock.toml> -- \
            claude --dangerously-skip-permissions -p "Triage the newest issue"
```

Share your setup or ask for a preset in
[Discussions](https://github.com/airlock-sh/airlock/discussions).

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

### Agents without a preset

Any agent runs without one: it gets the base sandbox (the project, a private temp dir, system
tools) and the catalog's credential bindings. To give it more, add grants to your user config,
the layer that may reach outside the project. For OpenClaw, a Node CLI that keeps its state in
`~/.openclaw`:

```toml
# ~/.config/airlock/config.toml
version = 1
extends = ["node"]               # "python" for a Python agent
[filesystem]
write = ["~/.openclaw"]          # the agent's own state dir
[network]
allow = ["api.example.com"]      # only hosts the catalog doesn't already bind
```

A project's `airlock.toml` can add grants too, limited to paths inside the project.

`airlock policy explain` sums up the resolved policy; `airlock policy explain --all` prints every rule with its source.

### `airlock.toml` is stable

[docs/airlock-toml.md](docs/airlock-toml.md) lists every key, which file may set it, and what
airlock refuses on purpose. The schema is a compatibility contract you can commit to a repo:

- a `version = 1` file keeps parsing, with the same meaning, in every 0.x and 1.x release;
- keys are only ever added, never renamed, removed or repurposed;
- unknown keys are errors, so a typo fails loudly and a newer file fails closed on an older
  airlock instead of running without the rule it asked for;
- a breaking change would need `version = 2`, which a file opts into.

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
- **Break-glass.** In an interactive session, gated actions (an unlisted host, `git push --force`,
  a push to `main`, a GitHub repo deletion) pause the agent and show a prompt over the terminal: allow once, allow
  for the session, allow always, or deny. Without a terminal they are denied. Filesystem access
  outside the grant isn't a prompt: the kernel denies it.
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
- **An agent can still use a credential within its scope on its bound hosts.** It never sees the real token, but actions the built-in rules don't gate, such as pushing a feature branch or posting an issue comment through the REST API, go through. Use a fine-grained token limited to the repos the agent needs, or add `[[gate]]` rules for the actions you want to approve.
- **Blocked file access isn't in the audit log yet.** The kernel enforces filesystem denials, but `airlock replay --denied` lists only network, proxy and gate denials in v0.1.0.
- **Linux: sandboxed processes can see other processes' command lines.** `/proc` is readable, as
  for any user running `ps`, so a secret passed as a command-line argument to another program is
  visible. Other processes' environment, memory and memory maps stay unreadable.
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

Every method installs the same single binary. Pick the one that fits your machine:

```sh
# Homebrew (macOS and Linux)
brew install airlock-sh/tap/airlock

# Install script: any Linux distro or macOS, verifies the release signature, installs to
# ~/.local/bin without sudo
curl -fsSL https://github.com/airlock-sh/airlock/releases/latest/download/install.sh | sh

# Debian / Ubuntu, Fedora / RHEL / openSUSE: download the package from the latest release
sudo apt install ./airlock_<version>-1_amd64.deb        # or _arm64.deb
sudo dnf install ./airlock-<version>-1.x86_64.rpm       # or .aarch64.rpm

# Arch, EndeavourOS, Manjaro (AUR)
yay -S airlock-bin

# Nix / NixOS
nix run github:airlock-sh/airlock                # or: nix profile install github:airlock-sh/airlock
```

Releases are signed with minisign. The public key is:

```
RWQPK9JExNrr0XsBYeGQqKxCU9Xaeo9lfepqIqFWG8vg47Stpfw5Pi0/
```

Verify by hand with `minisign -Vm SHA256SUMS -P RWQPK9JExNrr0XsBYeGQqKxCU9Xaeo9lfepqIqFWG8vg47Stpfw5Pi0/`;
`SHA256SUMS` covers every archive and package. macOS binaries are also signed with a
Developer ID and notarized. macOS needs 13 or newer; CI tests 15 and 26, since GitHub no longer
offers older runners. Linux needs kernel 5.13 or newer (Landlock); CI tests 5.13 through the latest
stable. `airlock doctor` reports what your system supports.

### From source

```sh
cargo install --locked --git https://github.com/airlock-sh/airlock airlock
```

Needs Rust 1.99 or newer, the version pinned in `rust-toolchain.toml` (macOS also needs the Xcode
Command Line Tools). Source builds, including the Nix flake's, are unsigned; the release binaries
and packages are the signed ones.

## Extending

airlock reads policy and writes audit through two traits in `sandbox-core`: `PolicyProvider`
(where policy comes from) and `AuditSink` (where audit events go). v1 ships local-file
implementations. The trait API is unstable before 1.0; see [CONTRIBUTING.md](CONTRIBUTING.md).

## Open source and enterprise

This repository is the whole open-source CLI. It contains one developer's machine: kernel
containment, placeholder credentials, local policy files, and local review of every session,
including parallel workers, with `airlock sessions`, `airlock replay` and `airlock verify`.

The Enterprise Control Plane is a separate product on the roadmap, not in this repository and not
available yet. It is planned to cover org-wide, live views of which agent started which sub-agent
and what each sent outside, across a fleet; central enforcement of policy; and asynchronous team
approvals of gated actions. It will build on the `PolicyProvider` and `AuditSink` seams above,
without changing this CLI.

## License

Apache-2.0. See [LICENSE](LICENSE) and [NOTICE](NOTICE). Contributions require the CLA
([CLA.md](CLA.md)).
