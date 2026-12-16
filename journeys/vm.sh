#!/bin/bash
# Run the end-user journeys (REL-JOUR) in a throwaway Lima VM. Never on this machine.
#
#   journeys/vm.sh <lima-vm> [--only <text>]
#
# macOS guests get binaries built here (they have no Rust toolchain): a release build, a second
# release build that differs only in its commit stamp (the "reinstalled from source" journey), and
# xtask. Linux guests build from a synced copy of the tree. The guest then gets: the journey marker,
# a stand-in github.com on port 443 with a throwaway CA in its system trust store, and the suite,
# run as root, each journey as a fresh OS user.
set -euo pipefail
vm=$1; shift
repo=$(cd "$(dirname "$0")/.." && pwd)
TOKEN=ghp_Journey000000000000000000000000000000
os=$(limactl shell "$vm" -- uname -s)
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
mkdir -p "$stage/src"
cp -R "$repo/journeys" "$stage/src/"
if [ "$os" = Darwin ]; then
  (cd "$repo" && cargo build -q --release -p airlock && \
    AIRLOCK_BUILD_COMMIT=journey-rebuilt cargo build -q --release -p airlock --target-dir target/journey-alt && \
    cargo build -q -p xtask)
  cp "$repo/target/release/airlock" "$stage/airlock-release"
  cp "$repo/target/journey-alt/release/airlock" "$stage/airlock-rebuilt"
  cp "$repo/target/debug/xtask" "$stage/journey-xtask"
  limactl shell "$vm" -- rm -rf /tmp/journey-stage
  limactl copy -r "$stage" "$vm:/tmp/journey-stage"
else
  (cd "$repo" && git ls-files -co --exclude-standard -z | COPYFILE_DISABLE=1 tar --null -T - --no-xattrs -czf - 2>/dev/null) \
    | limactl shell "$vm" -- bash -c 'mkdir -p ~/airlock && tar -xzf - -C ~/airlock 2>/dev/null' 
  limactl shell "$vm" -- bash -lc 'cd ~/airlock && cargo build -q -p airlock -p xtask'
  limactl shell "$vm" -- bash -c "rm -rf /tmp/journey-stage && mkdir -p /tmp/journey-stage/src && cp -R ~/airlock/journeys /tmp/journey-stage/src/ && cp ~/airlock/target/debug/airlock /tmp/journey-stage/airlock-release && cp ~/airlock/target/debug/airlock /tmp/journey-stage/airlock-rebuilt && cp ~/airlock/target/debug/xtask /tmp/journey-stage/journey-xtask"
fi
limactl shell "$vm" -- sudo bash -s -- "$TOKEN" "$@" <<'GUEST'
set -euo pipefail
TOKEN=$1; shift
S=/tmp/journey-stage
R=/var/airlock-journeys
echo "airlock end-user journey VM: OS users, /etc/hosts and system trust here are disposable" > /etc/airlock-journey-vm
install -d -m 755 /usr/local/libexec /usr/local/bin "$R"
install -m 755 "$S/airlock-release" /usr/local/libexec/airlock-release
install -m 755 "$S/airlock-rebuilt" /usr/local/libexec/airlock-rebuilt
install -m 755 "$S/journey-xtask" /usr/local/bin/journey-xtask
rm -rf "$R/src" && cp -R "$S/src" "$R/src"
if [ "$(uname -s)" = Linux ] && ! { command -v gh && command -v gnome-keyring-daemon && command -v dbus-run-session; } >/dev/null; then
  DEBIAN_FRONTEND=noninteractive apt-get install -y -qq gh gnome-keyring dbus >/dev/null
fi
# The stand-in GitHub: restart it, then trust its fresh CA and point the names at it.
pkill -f 'journey-xtask journey-github' 2>/dev/null || true
rm -f "$R/ca.pem" "$R/requests.log"
nohup /usr/local/bin/journey-xtask journey-github "$R" "$TOKEN" > "$R/server.log" 2>&1 &
for _ in $(seq 50); do [ -s "$R/ca.pem" ] && [ -s "$R/ip" ] && break; sleep 0.2; done
[ -s "$R/ca.pem" ] || { cat "$R/server.log"; exit 1; }
ip=$(cat "$R/ip")
sed -i.bak '/# airlock-journey$/d' /etc/hosts
echo "$ip github.com api.github.com codeload.github.com # airlock-journey" >> /etc/hosts
if [ "$(uname -s)" = Darwin ]; then
  # macOS changes certificate trust only after a password dialog, which a headless VM can't
  # show (and SIP keeps the authorization rules as they are). So the VM's tools trust the stand-in
  # through SSL_CERT_FILE / GIT_SSL_CAINFO, which airlock also honors upstream (EGR-TRUST-003),
  # and `airlock trust install` can't complete here: that dialog is a manual check.
  chmod 644 "$R/ca.pem"
  touch "$R/ca-env"
  dscacheutil -flushcache; killall -HUP mDNSResponder 2>/dev/null || true
else
  rm -f "$R/ca-env"
  cp "$R/ca.pem" /usr/local/share/ca-certificates/airlock-journey.crt
  update-ca-certificates --fresh >/dev/null 2>&1
fi
cd /
AIRLOCK_REPO="$R/src" /usr/local/bin/journey-xtask journeys "$@"
GUEST
