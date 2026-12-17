#!/bin/sh
# Build the official public repository (github.com/airlock-sh/airlock) from this development
# repository's committed HEAD: one fresh commit, no history.
#
#   scripts/export-official.sh <dest>      dest must not exist yet
#
# Left out: docs/TODO.md (the internal backlog), redundant .gitkeep files and this script.
# CLAUDE.md loses the lines that point at docs/TODO.md or at the maintainer's other projects.
# The export fails if a private string remains anywhere in it.
set -eu

dest=${1:?usage: scripts/export-official.sh <dest>}
repo=$(cd "$(dirname "$0")/.." && pwd)
[ ! -e "$dest" ] || { echo "export: $dest already exists; remove it first" >&2; exit 1; }
git -C "$repo" diff --quiet HEAD || { echo "export: uncommitted changes; commit them first" >&2; exit 1; }
version=$(sed -n 's/^version = "\(.*\)"/\1/p' "$repo/Cargo.toml" | head -1)

mkdir -p "$dest"
git -C "$repo" archive --format=tar HEAD | tar -xf - -C "$dest"
rm -f "$dest/docs/TODO.md" "$dest/docs/llds/.gitkeep" "$dest/docs/specs/.gitkeep" \
      "$dest/scripts/export-official.sh"
rmdir "$dest/scripts" 2>/dev/null || true

# CLAUDE.md: drop the internal backlog instructions and the line about the parent directory, and
# word the maintainer's tooling instructions for any contributor.
grep -v -e 'docs/TODO.md' -e 'parent directory' "$repo/CLAUDE.md" | cat -s |
    sed -e 's|^\*\*Consult the `linked-intent-dev` skill for ALL code changes\.\*\* |**Every change follows the linked-intent workflow described in `CONTRIBUTING.md`.** |' \
        -e 's|^Stop after each phase for user review\. |Get each phase reviewed before starting the next. |' \
    > "$dest/CLAUDE.md"
for gone in 'linked-intent-dev` skill' 'for user review'; do
    if grep -q "$gone" "$dest/CLAUDE.md"; then
        echo "export: CLAUDE.md still says \"$gone\"; update the rewrite above" >&2
        exit 1
    fi
done

# Nothing private or internal may remain.
private='harimalladi|proton\.me|/Users/hari|/home/hari|Hari Malladi|TODO\.md|airlock-dev|HFT|kalshi|ridley|a4kcapital'
if grep -rIl -i -E "$private" "$dest" --exclude-dir=.git; then
    echo "export: the files above contain private or internal text" >&2
    exit 1
fi

cd "$dest"
git init -q -b main
git -c user.name=hmalladi3 -c user.email=44916728+hmalladi3@users.noreply.github.com \
    add -A
git -c user.name=hmalladi3 -c user.email=44916728+hmalladi3@users.noreply.github.com \
    commit -q -m "airlock v$version"
git remote add origin git@github.com:airlock-sh/airlock.git
echo "exported airlock v$version to $dest ($(git ls-files | wc -l | tr -d ' ') files, commit $(git rev-parse --short HEAD))"
