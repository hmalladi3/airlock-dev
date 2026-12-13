# Benchmarks (REL-BENCH-002..004). `make bench` measures and writes bench/results/<host>-<date>.json;
# `make bench-check` compares the newest result with the HLD bars (RELAX=N relaxes them N times).
RELAX ?= 1

.PHONY: bench bench-check

bench:
	cargo build --profile bench --locked -p airlock
	cargo build --profile bench --locked -p egress --example latency
	sh bench/run.sh

bench-check:
	cargo xtask bench-check "$$(ls -t bench/results/*.json | head -n 1)" --relax $(RELAX)
