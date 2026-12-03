#!/usr/bin/env bash
# The live check of drives in Places (155 round 3): a stick plugged in or
# pulled shows within a second, through GIO's real path, without udisks.
# Inside tools/sandbox (private bus, no service activation): a fake GVfs
# udisks2 volume monitor (fake-udisks.py) owns its bus name; the service
# loads GVfs' real proxy module (GIO_EXTRA_MODULES), which hears the fake's
# D-Bus signals and emits the GVolumeMonitor signals from g_idle_add on
# GLib's default context, as with a real stick. Nothing is mounted.
#   nix develop -c tools/files-live/devices.sh <outdir> [spectra-files binary]
# 1. In home: plug; `g p` lists FAKESTICK at once.
# 2. In Places: pull it; the list drops it with no command (within 1 s).
# 3. In Places: plug again; it is back within 1 s.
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

out=${1:?usage: devices.sh <outdir> [binary]}
bin=${2:-${CARGO_TARGET_DIR:-$here/../../target}/debug/spectra-files}
mkdir -p "$out"
cp "$bin" "$out/spectra-files"
export PATH=$out:$PATH GIO_EXTRA_MODULES=$GVFS/lib/gio/modules
pids=()
cleanup() { for p in "${pids[@]}"; do kill "$p" 2>/dev/null || true; done; }
trap cleanup EXIT
"$PY/bin/python3" -I -W ignore "$here/fake-udisks.py" >"$out/fake-udisks.log" 2>&1 &
fake=$!
pids+=("$fake")
for _ in $(seq 50); do
    grep -q "on the bus" "$out/fake-udisks.log" && break
    sleep 0.1
done
spectra-files serve >"$out/service.log" 2>&1 &
pids+=($!)
for _ in $(seq 50); do
    spectra-files status >/dev/null 2>&1 && break
    sleep 0.1
done
assert_limited
count() { spectra-files run "$@" | sed -n 's/.*\/\([0-9]*\)\]$/\1/p'; }
ms() { echo $((($(date +%s%N) - $1) / 1000000)); }
ok() { echo "OK   $*"; }
bad() {
    echo "FAIL $*"
    fails=$((fails + 1))
}
fails=0
# Until the monitor's first list is in.
sleep 1
empty=$(count places)
spectra-files run 'cd ~' >/dev/null

echo "== 1. in home: plug"
kill -USR1 "$fake"
t=$(date +%s%N)
n=$empty
while [ "$(ms "$t")" -lt 5000 ]; do
    n=$(count places)
    [ "$n" -gt "$empty" ] && break
    spectra-files run 'cd ~' >/dev/null
    sleep 0.05
done
[ "$n" -gt "$empty" ] && ok "g p lists the stick $(ms "$t") ms after it came" || bad "not in Places after 5 s ($n rows, $empty before)"

echo "== 2. in Places: pull"
spectra-files run places >/dev/null
kill -USR2 "$fake"
t=$(date +%s%N)
while [ "$(ms "$t")" -lt 5000 ]; do
    n=$(count noop)
    [ "$n" -eq "$empty" ] && break
    sleep 0.05
done
el=$(ms "$t")
[ "$n" -eq "$empty" ] && [ "$el" -lt 1000 ] && ok "gone from Places in $el ms, no command" || bad "still listed after $el ms ($n rows)"

echo "== 3. in Places: plug again"
kill -USR1 "$fake"
t=$(date +%s%N)
while [ "$(ms "$t")" -lt 5000 ]; do
    n=$(count noop)
    [ "$n" -gt "$empty" ] && break
    sleep 0.05
done
el=$(ms "$t")
[ "$n" -gt "$empty" ] && [ "$el" -lt 1000 ] && ok "back in Places in $el ms" || bad "not back after $el ms"
echo "fake monitor:"
sed 's/^/  /' "$out/fake-udisks.log"
[ "$fails" = 0 ] && echo "DEVICES OK" || {
    echo "DEVICES FAILED: $fails"
    exit 1
}
