# Benchmarks

`make bench` measures every bar in the HLD's non-functional table and writes a JSON result to
`bench/results/`; `make bench-check` compares the newest result with the bars (REL-BENCH-002,
REL-BENCH-003). The numbers published in the README come from the two reference machines below
(REL-BENCH-001). CI runs the same suite on shared runners with the bars relaxed three times
(`make bench-check RELAX=3`, REL-BENCH-004); only reference-hardware results are published.

## Reference hardware

| | Apple Silicon (macOS) | x86_64 (Linux) |
|---|---|---|
| Model | `Mac16,13` (MacBook Air, Apple M4) | TBD |
| CPU | Apple M4, 10 cores | TBD (x86_64) |
| Memory | 24 GB | TBD |
| OS build | macOS 15.6 (24G84), Darwin 24.6.0 | Ubuntu 24.04, kernel 6.8 or newer, exact `uname -r` |
| Power | on AC, Low Power Mode off | on AC, `performance` governor |

The x86_64 Linux machine is still to be chosen (REL-BENCH-001). Until then Linux figures come from
the arm64 Lima VMs used for development and are labelled as such; they never stand in for a
reference number. Record the exact OS build with each published result.

## What is measured

| Measurement | How | Bar |
|---|---|---|
| Pre-spawn setup, warm | `setup_ns` from each session's `session.end`: airlock's own work from entering `run` orchestration (after argument parsing and the password-database lookup) to just before the agent is spawned; p50 and p95 of 100 sessions | p50 < 1.5 ms |
| Pre-spawn setup, cold | the same, each run with fresh state and cache dirs (CA, trust files and profile cache built) | reported |
| End-to-end delta to `exec` | a tiny agent (`bench/stamp.c`) prints the wall clock as it starts; launch-to-stamp through `airlock run` minus the same launched directly; p50 and p95 | published |
| Whole session | hyperfine, `airlock run -- /usr/bin/true` minus `/usr/bin/true` | published |
| Comparison | `docker run --rm alpine true`; `limactl shell` (macOS) or Firecracker (Linux) | reported |
| Added request latency | tunnel, intercept, intercept with substitution and scrubbing | p99 < 1 ms |
| Idle rss | airlock's rss 5 s into a `sleep 30` agent | < 15 MB |
| Workloads | `cargo build` and `npm ci` on offline fixtures, with and without airlock | reported |
| Fork storm (macOS) | 200 short-lived children | reported |

### Why the end-to-end number is larger

The bar covers the part of start-up airlock controls. The end-to-end delta also counts costs any
wrapper pays or that the design requires, measured on the Apple Silicon machine above:

| Part | Time |
|---|---|
| Loading the airlock binary, over a trivial C program | about 1.0 ms, 0.5 ms of it Security.framework + CoreFoundation (upstream TLS verification, Keychain) |
| Home directory from the password database (`getpwuid`; `$HOME` is agent-influenced, so it isn't trusted) | 0.75–1.0 ms on macOS |
| Pre-spawn setup (the bar) | about 1.2 ms |
| Forking the agent and its sandboxed `exec`: a second process launch | about 1.5 ms |

At session end the audit seal makes the log durable (`F_FULLFSYNC`, about 5 ms on macOS), and on
Linux closing the guard's inotify instance waits for an SRCU grace period (about 16 ms on 5.15,
much less on 6.8). Both happen after the agent has exited.

## Results

Measured 2026-12-12 on `main` (0.1.0 in development). macOS: the fat-LTO release build on the
Apple Silicon machine above, in a `git init` project. Linux: thin-LTO release builds in the arm64
Lima development VMs; these are **not** reference numbers.

| | macOS 15.6, M4 | Linux 6.8 (arm64 VM) | Linux 5.15 (arm64 VM) |
|---|---|---|---|
| Pre-spawn setup p50 / p95, warm (bar < 1.5 ms) | 1.22 / 1.50 ms | 0.89 ms p50 | 1.74 ms p50 |
| Pre-spawn setup p50, cold | 146 ms | | |
| End-to-end delta to the agent's `exec`, p50 / p95 | 4.77 / 5.12 ms | 1.84 / 2.50 ms | 2.87 / 7.56 ms |
| Whole session over `/usr/bin/true`, p50 | 11.7 ms | | |
| Added latency per request, p50 / p99: tunnel (bar p99 < 1 ms) | 0.014 / 0.000 ms | 0.050 / 0.037 ms | 0.033 / 0.046 ms |
| … intercept | 0.016 / 0.020 ms | 0.039 / 0.043 ms | 0.038 / 0.100 ms |
| … intercept with credential substitution and scrubbing | 0.125 / 0.138 ms | 0.142 / 0.153 ms | 0.144 / 0.227 ms |
| Idle rss of the airlock process (bar < 15 MB) | 6.2 MB | | |

On Linux 5.15 the largest single step is the sessions-directory `fsync` when the log is created
(AUD-WR-006), about 0.57 ms on ext4 there; 5.15 is outside the reference (kernel ≥ 6.8). The cold
figure is dominated by creating the session CA and the trust files, once per machine. Latency is
the in-process harness `bench/latency.py` describes (10 000 keep-alive requests per mode); a p99
of 0.000 means the proxied p99 fell within the direct run's noise. The macOS latency and rss rows
come from a full `make bench` (bench profile, thin LTO), which passed `make bench-check` at full
bars. Workloads and the Docker/VM comparisons were skipped on this machine (no fixtures, Docker or
default Lima instance).
