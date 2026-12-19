#!/bin/sh
# Build the official public repository (github.com/muzzle-sh/muzzle) from this development
# repository's committed HEAD.
#
#   scripts/export-official.sh <dest>                a new repo: one fresh commit, no history
#   scripts/export-official.sh <dest> "<message>"    dest is the official repo: replace its files
#                                                    with a fresh export, as one commit on top
#
# Left out: docs/TODO.md (the internal backlog), redundant .gitkeep files and this script.
# CLAUDE.md loses the lines that point at docs/TODO.md or at the maintainer's other projects.
# The export fails if a private string remains anywhere in it.
set -eu

dest=${1:?usage: scripts/export-official.sh <dest> [<commit message>]}
message=${2:-}
repo=$(cd "$(dirname "$0")/.." && pwd)
git -C "$repo" diff --quiet HEAD || { echo "export: uncommitted changes; commit them first" >&2; exit 1; }
version=$(sed -n 's/^version = "\(.*\)"/\1/p' "$repo/Cargo.toml" | head -1)
if [ -e "$dest" ]; then
    [ -n "$message" ] || { echo "export: $dest exists; give a commit message to update it" >&2; exit 1; }
    [ "$(git -C "$dest" remote get-url origin 2>/dev/null)" = git@github.com:muzzle-sh/muzzle.git ] \
        || { echo "export: $dest is not the official repository" >&2; exit 1; }
    [ -z "$(git -C "$dest" status --porcelain)" ] || { echo "export: $dest has uncommitted changes" >&2; exit 1; }
fi

# Stage the export, then check it, then move it into place.
out=$(mktemp -d)
trap 'rm -rf "$out"' EXIT
real_dest=$dest
dest=$out
git -C "$repo" archive --format=tar HEAD | tar -xf - -C "$dest"
# docs/internal and bench/competitive: the unpublished competitive survey and its harness,
# never exported until the comparison is published.
rm -rf "$dest/docs/internal" "$dest/bench/competitive"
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

as_maintainer() {
    git -c user.name=hmalladi3 -c user.email=44916728+hmalladi3@users.noreply.github.com "$@"
}
if [ -e "$real_dest" ]; then
    # Update: the tree becomes exactly the new export (files removed in dev disappear too).
    cd "$real_dest"
    git ls-files -z | xargs -0 rm -f
    cp -R "$out/." .
    git add -A
    if git diff --cached --quiet; then echo "export: no changes"; exit 0; fi
    as_maintainer commit -q -m "$message"
else
    mkdir -p "$real_dest"
    cp -R "$out/." "$real_dest"
    cd "$real_dest"
    git init -q -b main
    git add -A
    as_maintainer commit -q -m "muzzle v$version"
    git remote add origin git@github.com:muzzle-sh/muzzle.git
fi
echo "exported muzzle v$version to $real_dest ($(git ls-files | wc -l | tr -d ' ') files, commit $(git rev-parse --short HEAD))"
