#!/bin/bash
# Run the end-user journeys (REL-JOUR) in a throwaway Lima VM. Never on this machine.
#
#   journeys/vm.sh <lima-vm> [--only <text>]
#
# macOS guests get binaries built here (they have no Rust toolchain): airlock, a second build that
# differs only in its commit stamp (the "reinstalled from source" journey), and
# xtask. Linux guests build from a synced copy of the tree. journeys/guest.sh then sets the guest up
# and runs the suite, as CI does on GitHub's runners.
set -euo pipefail
vm=$1; shift
repo=$(cd "$(dirname "$0")/.." && pwd)
os=$(limactl shell "$vm" -- uname -s)
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
mkdir -p "$stage/src"
cp -R "$repo/journeys" "$stage/src/"
if [ "$os" = Darwin ]; then
  # The same builds as CI's journeys job.
  (cd "$repo" && cargo build -q -p airlock -p xtask && \
    AIRLOCK_BUILD_COMMIT=journey-rebuilt cargo build -q -p airlock --target-dir target/journey-alt)
  cp "$repo/target/debug/airlock" "$stage/airlock-release"
  cp "$repo/target/journey-alt/debug/airlock" "$stage/airlock-rebuilt"
  cp "$repo/target/debug/xtask" "$stage/journey-xtask"
  limactl shell "$vm" -- rm -rf /tmp/journey-stage
  limactl copy -r "$stage" "$vm:/tmp/journey-stage"
else
  (cd "$repo" && git ls-files -co --exclude-standard -z | COPYFILE_DISABLE=1 tar --null -T - --no-xattrs -czf - 2>/dev/null) \
    | limactl shell "$vm" -- bash -c 'mkdir -p ~/airlock && tar -xzf - -C ~/airlock 2>/dev/null' 
  limactl shell "$vm" -- bash -lc 'cd ~/airlock && cargo build -q -p airlock -p xtask'
  limactl shell "$vm" -- bash -c "rm -rf /tmp/journey-stage && mkdir -p /tmp/journey-stage/src && cp -R ~/airlock/journeys /tmp/journey-stage/src/ && cp ~/airlock/target/debug/airlock /tmp/journey-stage/airlock-release && cp ~/airlock/target/debug/airlock /tmp/journey-stage/airlock-rebuilt && cp ~/airlock/target/debug/xtask /tmp/journey-stage/journey-xtask"
fi
limactl copy "$repo/journeys/guest.sh" "$vm:/tmp/journey-guest.sh"
limactl shell "$vm" -- sudo JOURNEY_THROWAWAY=1 bash /tmp/journey-guest.sh /tmp/journey-stage "$@"
