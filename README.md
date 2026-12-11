# airlock

A single static binary that sandboxes local AI coding agents (`claude`, `codex`, custom MCP scripts) on macOS and Linux. It provides OS-level containment, out-of-process credential injection, exfiltration guardrails, break-glass approvals, and a tamper-evident session audit.

Status: in development. Design documents live in [`docs/`](docs/high-level-design.md).

## Security

airlock confines the agent with the operating system's own mechanisms: Landlock and seccomp on Linux, Seatbelt on macOS. These are known limitations of that containment.

### macOS

- **Sandboxed processes can listen on all interfaces.** Seatbelt can't limit the address a socket binds to. A sandboxed process may accept connections from other hosts on a port it binds, but its outbound traffic stays confined to the proxy and the allowed loopback ports.
- **Sandboxed processes can read the environment of other processes owned by the same user.** Seatbelt doesn't mediate `KERN_PROCARGS2`. airlock scrubs its own initial environment, and credentials are injected by the out-of-process proxy, not through the agent's environment. Other programs you run may still keep secrets in theirs.

## License

Apache-2.0. See [LICENSE](LICENSE).
