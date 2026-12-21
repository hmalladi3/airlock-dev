#!/bin/bash
# Competitive benchmark, suite 1: start-up, idle memory, parallel sessions.
#
#   BENCH_THROWAWAY=1 bench/competitive/perf.sh [tool ...]
#
# Runs after run.sh (same VM, same setup) and launches each tool exactly as run.sh does.
# Writes TSV to stdout: tool, metric, value, unit, note.
#   startup_p50/p90  wall time of `<tool> -- true`, ms (30 runs; 10 for container and VM tools)
#   idle_mem         memory a session holds while its agent sleeps, MiB (Linux: drop in
#                    MemAvailable, which counts VMs and containers; macOS: RSS of the tool's
#                    process tree), median of 3
#   parallel_N       wall time for N concurrent sessions each running the same short trace, s,
#                    and how many finished with exit 0
set -u
BENCH_LIB=1 . "$(cd "$(dirname "$0")" && pwd)/run.sh"
TRACE='git --no-optional-locks status >/dev/null && d=$(mktemp -d ./perf.XXXXXX) && cd "$d" && python3 -c "import json, hashlib; print(hashlib.sha256(b\"x\" * 1000000).hexdigest())" >/dev/null && for i in $(seq 50); do echo $i > .t$i; done && cd .. && rm -rf "$d" && ls -R . >/dev/null'
heavy() { case $1 in leash*|mkairlock*) return 0 ;; *) return 1 ;; esac; }
ms() { perl -MTime::HiRes=time -e 'printf "%d", time*1000'; }
pct() { sort -n | awk -v p="$1" '{a[NR]=$1} END {i=int((NR-1)*p+0.5)+1; print a[i]}'; }
avail_kib() { awk '/^MemAvailable:/{print $2}' /proc/meminfo; }

startup() {
  local tool=$1 n=30 i t0 out=()
  heavy "$tool" && n=10
  run_tool "$tool" true >/dev/null 2>&1 </dev/null # warm caches
  for ((i = 0; i < n; i++)); do
    t0=$(ms); run_tool "$tool" true >/dev/null 2>&1 </dev/null; out+=($(($(ms) - t0)))
  done
  printf '%s\tstartup_p50\t%s\tms\tn=%s\n' "$tool" "$(printf '%s\n' "${out[@]}" | pct 0.5)" "$n"
  printf '%s\tstartup_p90\t%s\tms\tn=%s\n' "$tool" "$(printf '%s\n' "${out[@]}" | pct 0.9)" "$n"
}

idle_mem() {
  local tool=$1 i vals=() pid
  for i in 1 2 3; do
    if [ "$os" = Linux ]; then
      sync; echo 3 | sudo tee /proc/sys/vm/drop_caches >/dev/null; sleep 1
      local before; before=$(avail_kib)
      run_tool "$tool" 'sleep 12' >/dev/null 2>&1 </dev/null &
      pid=$!; sleep 9
      vals+=($(( (before - $(avail_kib)) / 1024 )))
      wait $pid 2>/dev/null
    else
      run_tool "$tool" 'sleep 12' >/dev/null 2>&1 </dev/null &
      pid=$!; sleep 9
      # RSS of every descendant of the launcher, the agent's `sleep` included.
      local tree=$pid kids
      kids=$pid
      while [ -n "$kids" ]; do kids=$(pgrep -P "$(echo $kids | tr ' ' ',')" 2>/dev/null | tr '\n' ' '); tree="$tree $kids"; done
      vals+=($(ps -o rss= -p "$(echo $tree | tr ' ' ',')" 2>/dev/null | awk '{s+=$1} END {print int(s/1024)}'))
      wait $pid 2>/dev/null
    fi
  done
  printf '%s\tidle_mem\t%s\tMiB\truns=%s\n' "$tool" "$(printf '%s\n' "${vals[@]}" | pct 0.5)" "${vals[*]}"
}

parallel() {
  local tool=$1 n=$2 i t0 ok=0 pids=()
  t0=$(ms)
  for ((i = 0; i < n; i++)); do
    case $tool in
      # Distinct container names: leash names them after the directory.
      leash*) TARGET_CONTAINER=work-p$i run_tool "$tool" "$TRACE" >/dev/null 2>&1 </dev/null & ;;
      # airlock's way to run more commands in one project: `exec` into the running sandbox.
      mkairlock*) if [ "$i" = 0 ]; then run_tool "$tool" "$TRACE" >/dev/null 2>&1 </dev/null &
                  else (sleep 1; cd "$W" && kvm_sg timeout $ROW_TIMEOUT "$mkairlock" exec -- bash -c "$TRACE") >/dev/null 2>&1 </dev/null & fi ;;
      *) run_tool "$tool" "$TRACE" >/dev/null 2>&1 </dev/null & ;;
    esac
    pids+=($!)
  done
  for p in "${pids[@]}"; do wait "$p" && ok=$((ok + 1)); done
  local el; el=$(perl -e 'printf "%.2f", ($ARGV[0] - $ARGV[1]) / 1000' "$(ms)" "$t0")
  printf '%s\tparallel_%s\t%s\ts\tok=%s/%s\n' "$tool" "$n" "$el" "$ok" "$n"
}

setup >/dev/null 2>&1
for tool in "${tools[@]}"; do
  cd "$B" && reset_row "$tool"
  prime_tool "$tool"
  startup "$tool"
  idle_mem "$tool"
  for n in 1 5 10 20; do
    heavy "$tool" && [ "$n" -gt 10 ] && { printf '%s\tparallel_%s\t-\ts\tnot run: %s\n' "$tool" "$n" "4 GiB VM"; continue; }
    cd "$B" && reset_row "$tool"
    parallel "$tool" "$n"
  done
done
