#!/bin/sh
# Records the README demo (REL-REPO-005): asciinema rec of demo/fake-agent.sh under airlock run,
# in a scratch git repo with its own airlock config. Output: demo/airlock.cast.
set -eu

main() {
    here=$(cd "$(dirname "$0")" && pwd)
    command -v asciinema >/dev/null || { echo "needs asciinema" >&2; exit 1; }
    command -v airlock >/dev/null || { echo "needs airlock on PATH" >&2; exit 1; }
    work=$(mktemp -d "${TMPDIR:-/tmp}/airlock-demo.XXXXXX")
    git init -q "$work/repo"
    git -C "$work/repo" commit -q --allow-empty -m init
    git -C "$work/repo" remote add origin https://github.com/airlock-sh/demo.git
    cp "$here/fake-agent.sh" "$work/repo/agent.sh"
    cd "$work/repo"
    airlock init --yes >/dev/null 2>&1 || true
    asciinema rec --overwrite --idle-time-limit 2 --title "airlock demo" \
        --command "airlock run -- sh ./agent.sh" "$here/airlock.cast"
    echo "recorded $here/airlock.cast (scratch repo left in $work)"
}

main "$@"
