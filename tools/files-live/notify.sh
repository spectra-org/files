#!/usr/bin/env bash
# The live check of desktop notifications (155 round 3) inside tools/sandbox:
# a fake notification server (fake-notifyd.py) owns
# org.freedesktop.Notifications on the private bus, the fake udisks2 monitor
# (fake-udisks.py) brings a stick; the service notifies through zbus.
# Never the session's notification server or bus.
#   nix develop -c tools/files-live/notify.sh <outdir> [spectra-files binary]
# 1. The stick is plugged and automounted: "FAKESTICK mounted".
# 2. U in its folder (GVfs asks the fake to unmount): "FAKESTICK can be removed".
# 3. A copy with no window looking ([notify] task_secs = 0 here): "Copy finished".
# 4. A copy into a read-only folder: "… failed".
# 5. [notify] mounted = false: plugging again tells nothing.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
repo=$(cd "$here/../.." && pwd)
if [ "${SPECTRA_SANDBOX:-}" != 1 ]; then
    store() { nix build --no-link --print-out-paths --inputs-from "$repo" "nixpkgs#$1" | grep -v -- '-man$' | tail -n 1; }
    py=$(nix build --no-link --print-out-paths --impure --expr \
        "(builtins.getFlake \"git+file://$repo\").inputs.nixpkgs.legacyPackages.\${builtins.currentSystem}.python3.withPackages (p: [ p.pygobject3 ])")
    SANDBOX_OPTS=(--env "GVFS=$(store gvfs)" --env "PY=$py")
fi
. "$here/../lib/sandbox.sh"
sandbox_reexec "$0" "$@"
. "$here/limited.sh"

out=${1:?usage: notify.sh <outdir> [binary]}
bin=${2:-${CARGO_TARGET_DIR:-$here/../../target}/debug/spectra-files}
mkdir -p "$out"
cp "$bin" "$out/spectra-files"
stick=$HOME/stick
mkdir -p "$stick" "$HOME/work" "$HOME/locked"
printf 'x%.0s' $(seq 2000) >"$HOME/work/report.txt"
chmod 555 "$HOME/locked"
export SPECTRA_FILES_CONFIG=$HOME/files.toml
printf '[notify]\ntask_secs = 0\n' >"$SPECTRA_FILES_CONFIG"
export PATH=$out:$PATH GIO_EXTRA_MODULES=$GVFS/lib/gio/modules
pids=()
cleanup() { for p in "${pids[@]}"; do kill "$p" 2>/dev/null || true; done; }
trap cleanup EXIT
"$PY/bin/python3" -I -W ignore "$here/fake-notifyd.py" >"$out/notifications.log" 2>&1 &
pids+=($!)
"$PY/bin/python3" -I -W ignore "$here/fake-udisks.py" "$stick" >"$out/fake-udisks.log" 2>&1 &
fake=$!
pids+=("$fake")
for _ in $(seq 50); do
    grep -q "on the bus" "$out/fake-udisks.log" && grep -q "on the bus" "$out/notifications.log" && break
    sleep 0.1
done
spectra-files serve >"$out/service.log" 2>&1 &
pids+=($!)
for _ in $(seq 50); do
    spectra-files status >/dev/null 2>&1 && break
    sleep 0.1
done
assert_limited
sleep 1
ok() { echo "OK   $*"; }
bad() {
    echo "FAIL $*"
    fails=$((fails + 1))
}
fails=0
# Waits for a notification whose line contains $1.
told() {
    for _ in $(seq 50); do
        grep -qF -- "$1" "$out/notifications.log" && return 0
        sleep 0.1
    done
    return 1
}
settle() {
    for _ in $(seq 100); do
        spectra-files tasks | grep -qE ' (waiting|[0-9]+%) ' || return 0
        sleep 0.1
    done
}

echo "== 1. plugged and automounted"
kill -HUP "$fake"
told "| FAKESTICK mounted |" && ok "told: FAKESTICK mounted" || bad "no mounted notification"

echo "== 2. U on the stick's folder"
spectra-files run "cd ~/stick" unmount >/dev/null
told "| FAKESTICK can be removed |" && ok "told: FAKESTICK can be removed" || bad "no safe-to-remove notification"

echo "== 3. a copy, no window looking"
spectra-files run "cd ~/work/report.txt" yank "cd ~" paste >/dev/null
settle
told "| Copy finished |" && ok "told: Copy finished" || bad "no task notification"

echo "== 4. a copy that fails"
spectra-files run "cd ~/work/report.txt" yank "cd ~/locked" paste >/dev/null
settle
told " failed |" && ok "told: the copy failed" || bad "no failure notification"

echo "== 5. [notify] mounted = false"
printf '[notify]\ntask_secs = 0\nmounted = false\n' >"$SPECTRA_FILES_CONFIG"
for _ in $(seq 30); do
    grep -q "config reloaded" "$out/service.log" && break
    sleep 0.1
done
kill -USR2 "$fake"
sleep 0.5
before=$(grep -c "FAKESTICK mounted" "$out/notifications.log")
kill -HUP "$fake"
sleep 1.5
after=$(grep -c "FAKESTICK mounted" "$out/notifications.log")
[ "$before" = "$after" ] && ok "mounted = false: nothing told" || bad "told although mounted = false"
echo "notifications:"
sed 's/^/  /' "$out/notifications.log"
[ "$fails" = 0 ] && echo "NOTIFY OK" || {
    echo "NOTIFY FAILED: $fails"
    sed 's/^/  service: /' "$out/service.log" | tail -n 20
    exit 1
}
