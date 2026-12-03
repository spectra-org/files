#!/usr/bin/env bash
# The build check (108 in Files): a window of a new build must not use a
# service of an old one. Inside tools/sandbox: an "old" service runs from
# one copy of the binary, then `app open` of another copy (another path:
# another install, as a new store path) starts its window (a fake qs that
# only records its start); the old service gives up its socket and stops,
# and the new build's service answers.
#   nix develop -c tools/files-live/handover.sh <outdir> [spectra-files binary]
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
. "$here/../lib/sandbox.sh"
sandbox_reexec "$0" "$@"
. "$here/limited.sh"

out=${1:?usage: handover.sh <outdir> [binary]}
bin=${2:-${CARGO_TARGET_DIR:-$here/../../target}/debug/spectra-files}
mkdir -p "$out/old" "$out/new"
cp "$bin" "$out/old/spectra-files"
cp "$bin" "$out/new/spectra-files"
shell=$(cd "$here/../../shell" && pwd)
unset SPECTRA_FILES
pids=()
cleanup() { for p in "${pids[@]}"; do kill "$p" 2>/dev/null || true; done; }
trap cleanup EXIT

# The window, faked: `qs ipc …` finds none running; a start is recorded.
printf '%s\n' '#!/bin/sh' '[ "$1" = ipc ] && exit 1' '[ "$1" = list ] && exit 1' \
    "echo \"window started with SPECTRA_FILES=\$SPECTRA_FILES\" >>'$out/window.log'" 'sleep 5' >"$out/fake-qs"
chmod +x "$out/fake-qs"

"$out/old/spectra-files" serve >"$out/old.log" 2>&1 &
old=$!
pids+=("$old")
for _ in $(seq 50); do
    "$out/old/spectra-files" status >/dev/null 2>&1 && break
    sleep 0.1
done
assert_limited "$out/old/spectra-files"
echo "before: $("$out/old/spectra-files" status | head -n 1)"

"$out/new/spectra-files" app open --qs "$out/fake-qs" --shell-dir "$shell" 2>&1 | sed 's/^/app: /'
for _ in $(seq 50); do
    "$out/new/spectra-files" status >/dev/null 2>&1 && break
    sleep 0.1
done
assert_limited "$out/new/spectra-files"
after=$("$out/new/spectra-files" status | head -n 1)
echo "after: $after"
sleep 0.5
if kill -0 "$old" 2>/dev/null; then echo "the old service still runs"; else echo "the old service stopped"; fi
echo "old service's log:"
sed 's/^/  /' "$out/old.log"
cat "$out/window.log" 2>/dev/null || true
case $after in *"$out/new/"*) echo "HANDOVER OK" ;; *) echo "HANDOVER FAIL" && exit 1 ;; esac
# The same build again: nothing replaced.
"$out/new/spectra-files" app open --qs "$out/fake-qs" --shell-dir "$shell" 2>&1 | sed 's/^/app again: /'
echo "again: $("$out/new/spectra-files" status | head -n 1)"
"$out/new/spectra-files" quit
