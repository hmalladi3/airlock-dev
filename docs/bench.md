# Benchmarks

`make bench` measures every bar in the HLD's non-functional table and writes a JSON result to
`bench/results/`; `make bench-check` compares the newest result with the bars (REL-BENCH-002,
REL-BENCH-003). The numbers published in the README come from the two reference machines below
(REL-BENCH-001). CI runs the same suite on shared runners with the bars relaxed three times
(`make bench-check RELAX=3`, REL-BENCH-004); only reference-hardware results are published.

## Reference hardware

The two machines are chosen before launch (docs/TODO.md); fill in this table then.

| | Apple Silicon (macOS) | x86_64 (Linux) |
|---|---|---|
| Model | TBD | TBD |
| CPU | TBD (Apple M-series) | TBD (x86_64) |
| Memory | TBD | TBD |
| OS build | macOS 15, exact `sw_vers -buildVersion` | Ubuntu 24.04, kernel 6.8, exact `uname -r` |
| Power | on AC, Low Power Mode off | on AC, `performance` governor |

Record the exact OS build with each published result. A result taken on other hardware is
labelled with its machine and never replaces a reference number.

## What is measured

| Measurement | How | Bar |
|---|---|---|
| Start-up overhead, warm | hyperfine, `airlock run -- /usr/bin/true` minus `/usr/bin/true`, p50 and p95 | p50 < 1.5 ms |
| Start-up overhead, cold | fresh state and cache dirs per run | reported |
| Comparison | `docker run --rm alpine true`; `limactl shell` (macOS) or Firecracker (Linux) | reported |
| Added request latency | tunnel, intercept, intercept with substitution and scrubbing | p99 < 1 ms |
| Idle rss | airlock's rss 5 s into a `sleep 30` agent | < 15 MB |
| Workloads | `cargo build` and `npm ci` on offline fixtures, with and without airlock | reported |
| Fork storm (macOS) | 200 short-lived children | reported |
