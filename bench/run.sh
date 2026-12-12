#!/bin/sh
# make bench (REL-BENCH-002): prints a Markdown table and writes bench/results/<host>-<date>.json.
# Needs hyperfine and python3. Comparisons (Docker, Lima, Firecracker) and workloads run when
# available and are reported as skipped otherwise. Every run uses its own XDG dirs inside a
# private temp dir, so the developer's airlock state is never touched.
set -eu

main() {
    root=$(cd "$(dirname "$0")/.." && pwd)
    airlock="$root/target/release/airlock"
    [ -x "$airlock" ] || { echo "build first: cargo build --release -p airlock" >&2; exit 1; }
    command -v hyperfine >/dev/null || { echo "make bench needs hyperfine" >&2; exit 1; }
    work=$(mktemp -d "${TMPDIR:-/tmp}/airlock-bench.XXXXXX")
    trap 'rm -rf -- "$work"' EXIT
    mkdir -p "$work/proj" "$root/bench/results"
    export XDG_CONFIG_HOME="$work/warm/config" XDG_STATE_HOME="$work/warm/state" XDG_CACHE_HOME="$work/warm/cache"
    cd "$work/proj"
    host=$(uname -n | cut -d. -f1)
    out="$root/bench/results/$host-$(date +%Y%m%d-%H%M%S).json"

    # Start-up overhead, warm: p50/p95 of (airlock run -- true) minus (true).
    base=$(timings /usr/bin/true)
    warm=$(timings "$airlock run --non-interactive --quiet -- /usr/bin/true")
    warm_p50=$(diff_ms "$warm" "$base" 0.50)
    warm_p95=$(diff_ms "$warm" "$base" 0.95)
    # Cold: each run starts from empty airlock dirs (no trust files, no profile cache).
    cold=$(cold_timings)
    cold_p50=$(diff_ms "$cold" "$base" 0.50)

    # Comparisons.
    docker_ms=skipped
    if command -v docker >/dev/null && docker info >/dev/null 2>&1; then
        docker_ms=$(median_ms "docker run --rm alpine true")
    fi
    vm_ms=skipped
    if [ "$(uname -s)" = Darwin ] && command -v limactl >/dev/null; then
        vm_ms=$(median_ms "limactl shell default true")
    elif command -v firecracker >/dev/null && [ -n "${FIRECRACKER_TRUE:-}" ]; then
        vm_ms=$(median_ms "$FIRECRACKER_TRUE")
    fi

    # Per-request latency against a local TLS fixture: tunnel, intercept, and intercept with
    # substitution + scrubbing. Not measured until bench/latency.py exists (null in the JSON).
    lat_tunnel=$(request_latency tunnel)
    lat_intercept=$(request_latency intercept)
    lat_scrub=$(request_latency intercept_scrub)

    # Idle rss of the airlock process 5 s after a `sleep 30` agent started.
    "$airlock" run --non-interactive --quiet -- sleep 30 >/dev/null 2>&1 &
    pid=$!
    sleep 5
    rss_kb=$(ps -o rss= -p "$pid" | tr -d ' ')
    kill "$pid" 2>/dev/null || true
    wait "$pid" 2>/dev/null || true
    rss_mb=$(awk -v k="$rss_kb" 'BEGIN { printf "%.1f", k / 1024 }')

    # Real workloads on offline fixtures, with and without airlock.
    cargo_pct=$(workload cargo "$root/bench/fixtures/crate" "cargo build --offline -q")
    npm_pct=$(workload npm "$root/bench/fixtures/npm" "npm ci --offline -q")

    # macOS: process-tracking cost under a fork storm.
    fork_ms=skipped
    if [ "$(uname -s)" = Darwin ]; then
        fork_ms=$(median_ms "$airlock run --non-interactive --quiet -- sh -c 'i=0; while [ \$i -lt 200 ]; do (true &); i=\$((i+1)); done; wait'")
    fi

    cat >"$out" <<JSON
{"host": "$host", "os": "$(uname -sr)",
 "startup": {"warm": {"p50_ms": $warm_p50, "p95_ms": $warm_p95}, "cold": {"p50_ms": $cold_p50}},
 "comparison": {"docker_ms": "$docker_ms", "vm_ms": "$vm_ms"},
 "latency": {$lat_tunnel, $lat_intercept, $lat_scrub},
 "idle_rss_mb": $rss_mb,
 "workload": {"cargo_build_overhead_pct": "$cargo_pct", "npm_ci_overhead_pct": "$npm_pct"},
 "fork_storm_ms": "$fork_ms"}
JSON
    echo "| Benchmark | Result | Bar |"
    echo "|---|---|---|"
    echo "| start-up p50 (warm) | ${warm_p50} ms | < 1.5 ms |"
    echo "| start-up p95 (warm) | ${warm_p95} ms | |"
    echo "| start-up p50 (cold) | ${cold_p50} ms | |"
    echo "| docker run --rm alpine true | ${docker_ms} ms | reported |"
    echo "| VM (Lima / Firecracker) true | ${vm_ms} ms | reported |"
    echo "| added latency (tunnel, intercept, scrub) | {$lat_tunnel, $lat_intercept, $lat_scrub} | p99 < 1 ms |"
    echo "| idle rss | ${rss_mb} MB | < 15 MB |"
    echo "| cargo build overhead | ${cargo_pct} % | reported |"
    echo "| npm ci overhead | ${npm_pct} % | reported |"
    echo "| fork storm (macOS) | ${fork_ms} ms | reported |"
    echo "written: $out"
}

# hyperfine run times of one command, in seconds, one per line.
timings() {
    hyperfine --warmup 5 --runs 100 -N --export-json "$work/h.json" -- "$1" >/dev/null 2>&1
    times "$work/h.json"
}

times() {
    python3 -c 'import json,sys; [print(t) for t in json.load(open(sys.argv[1]))["results"][0]["times"]]' "$1"
}

# Cold start-up: a fresh set of XDG dirs for each of 10 runs.
cold_timings() {
    hyperfine --runs 10 -N \
        --prepare "mktemp -d $work/cold.XXXXXX" \
        --export-json "$work/c.json" \
        -- "sh -c 'd=\$(ls -td $work/cold.* | head -n 1); XDG_CONFIG_HOME=\$d/c XDG_STATE_HOME=\$d/s XDG_CACHE_HOME=\$d/k exec $airlock run --non-interactive --quiet -- /usr/bin/true'" \
        >/dev/null 2>&1
    times "$work/c.json"
}

# The q-quantile of (a) minus the q-quantile of (b), in ms.
diff_ms() {
    printf '%s\n' "$1" >"$work/a"
    printf '%s\n' "$2" >"$work/b"
    python3 - "$work/a" "$work/b" "$3" <<'PY'
import sys
a = sorted(float(x) for x in open(sys.argv[1]) if x.strip())
b = sorted(float(x) for x in open(sys.argv[2]) if x.strip())
q = float(sys.argv[3])
pick = lambda v: v[min(len(v) - 1, int(q * len(v)))]
print(f"{(pick(a) - pick(b)) * 1000:.3f}")
PY
}

median_ms() {
    hyperfine --warmup 1 --runs 10 -N --export-json "$work/m.json" -- "$1" >/dev/null 2>&1 || { echo skipped; return; }
    python3 -c 'import json,sys; print(f"{json.load(open(sys.argv[1]))["results"][0]["median"]*1000:.1f}")' "$work/m.json"
}

# "<mode>": {"added_p50_ms": …, "added_p99_ms": …}
request_latency() {
    mode=$1
    if [ -f "$root/bench/latency.py" ]; then
        python3 "$root/bench/latency.py" "$mode" "$airlock" "$work" && return
    fi
    printf '"%s": {"added_p50_ms": null, "added_p99_ms": null}' "$mode"
}

# Overhead in percent of a workload under airlock, or "skipped" when its fixture is missing.
workload() {
    tool=$1 dir=$2 cmd=$3
    if [ ! -d "$dir" ] || ! command -v "$tool" >/dev/null; then echo skipped; return; fi
    plain=$(cd "$dir" && median_ms "sh -c '$cmd'")
    boxed=$(cd "$dir" && median_ms "$airlock run --non-interactive --quiet -- sh -c '$cmd'")
    awk -v p="$plain" -v b="$boxed" 'BEGIN { printf "%.1f", (b - p) / p * 100 }'
}

main "$@"
