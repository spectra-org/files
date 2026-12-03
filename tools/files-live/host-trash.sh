#!/usr/bin/env bash
# The live check of the roots guard: tools/sandbox keeps the host's mounts
# visible, so a check's service is limited to the sandbox's own folders.
# A FAKE host drive stands in for a real one: a folder on the sandbox's
# private /tmp (gone with it, outside the roots) with a trash
# (.Trash-$UID) and a file, "mounted" by the fake udisks2 monitor
# (fake-udisks.py). Never a real drive, trash or mount.
#   nix develop -c tools/files-live/host-trash.sh <outdir> [spectra-files binary]
# 1. The stick outside the roots: not in Places (nor "File system"), its
#    trash not in `g t`; U and E there do nothing.
# 2. A home trash entry whose origin is on it: listed, its restore refused.
# 3. Delete, trash, paste and rename aimed at it: refused, logged.
# 4. Nothing on the fake host changed (a checksum of the whole tree).
# 5. Control: the same stick under $HOME is listed with its trash.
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

out=${1:?usage: host-trash.sh <outdir> [binary]}
bin=${2:-${CARGO_TARGET_DIR:-$here/../../target}/debug/spectra-files}
mkdir -p "$out"
cp "$bin" "$out/spectra-files"
export PATH=$out:$PATH GIO_EXTRA_MODULES=$GVFS/lib/gio/modules
uid=$(id -u)

# The fake host: on the sandbox's own /tmp, never a host path.
host=$(mktemp -d /tmp/fake-host.XXXXXX)
case $host in /tmp/claude-*) echo "ABORT: $host is bound from the host" >&2 && exit 1 ;; esac
[ "$(stat -f -c %T "$host")" = tmpfs ] || {
    echo "ABORT: $host is not on the sandbox's tmpfs" >&2
    exit 1
}
stick=$host/STICK
mkdir -p "$stick/.Trash-$uid/files" "$stick/.Trash-$uid/info" "$stick/games"
printf 'host\n' >"$stick/.Trash-$uid/files/host-secret.txt"
printf '[Trash Info]\nPath=games/host-secret.txt\nDeletionDate=2026-12-01T10:00:00\n' \
    >"$stick/.Trash-$uid/info/host-secret.txt.trashinfo"
printf 'data\n' >"$stick/data.txt"
sum() { (cd "$host" && find . -printf '%p %s %m\n' | sort && find . -type f -exec sha256sum {} + | sort); }
before=$(sum)

# The home trash has one of its own, and one that came from the fake host.
w=$HOME/work
mkdir -p "$w" "$XDG_DATA_HOME/Trash/files" "$XDG_DATA_HOME/Trash/info"
printf 'mine\n' >"$w/mine.txt"
printf 'old\n' >"$XDG_DATA_HOME/Trash/files/from-host.txt"
printf '[Trash Info]\nPath=%s/games/from-host.txt\nDeletionDate=2026-12-01T10:00:00\n' "$stick" \
    >"$XDG_DATA_HOME/Trash/info/from-host.txt.trashinfo"

pids=()
cleanup() { for p in "${pids[@]}"; do kill "$p" 2>/dev/null || true; done; }
trap cleanup EXIT
start_fake() {
    "$PY/bin/python3" -I -W ignore "$here/fake-udisks.py" "$1" >"$out/fake-udisks-$2.log" 2>&1 &
    fake=$!
    pids+=("$fake")
    for _ in $(seq 50); do
        grep -q "on the bus" "$out/fake-udisks-$2.log" && break
        sleep 0.1
    done
}
start_fake "$stick" host
spectra-files serve >"$out/service.log" 2>&1 &
pids+=($!)
for _ in $(seq 50); do
    spectra-files status >/dev/null 2>&1 && break
    sleep 0.1
done
assert_limited
echo "$(spectra-files status | sed -n 2p)"
ok() { echo "OK   $*"; }
bad() {
    echo "FAIL $*"
    fails=$((fails + 1))
}
fails=0
rows() { spectra-files run --rows "$@" | tail -n +2; }

echo "== 1. a stick outside the roots"
kill -HUP "$fake"
sleep 1.5
places=$(rows places)
if grep -qF FAKESTICK <<<"$places" || grep -qF 'File system' <<<"$places"; then bad "Places lists it: $places"; else ok "not in Places ($(wc -l <<<"$places") rows)"; fi
spectra-files run 'cd ~/work' 'reveal '"$w"'/mine.txt' 'remove --force' >/dev/null
sleep 0.5
trash=$(rows 'plugin trash')
if grep -qF host-secret <<<"$trash"; then bad "g t lists the host trash: $trash"; else ok "g t: $(tr '\n' ' ' <<<"$trash" | tr -s ' \t' ' ')"; fi
grep -qF mine.txt <<<"$trash" || bad "g t lacks the home trash's mine.txt"
spectra-files run "cd '$stick'" unmount eject >/dev/null
sleep 0.5
if grep -q MountUnmount "$out/fake-udisks-host.log"; then bad "unmounted"; else ok "U, E: nothing sent"; fi

echo "== 2. restore to the fake host"
spectra-files run 'plugin trash' 'arrow top' >/dev/null
i=$(awk -F'\t' '$1 ~ /from-host.txt/ { print NR; exit }' <<<"$trash")
if [ -n "$i" ]; then
    spectra-files run 'plugin trash' 'arrow top' "arrow $((i - 1))" trash_restore >/dev/null
    sleep 0.3
    [ -e "$stick/games/from-host.txt" ] && bad "restored onto the host" || ok "restore refused"
    [ -f "$XDG_DATA_HOME/Trash/files/from-host.txt" ] || bad "the trashed file went away"
else
    bad "from-host.txt not in g t: $trash"
fi

echo "== 3. writes aimed at it"
spectra-files run "cd '$stick/data.txt'" 'remove --permanently --force' >/dev/null
spectra-files run "cd '$stick/data.txt'" 'remove --force' >/dev/null
printf 'mine2\n' >"$w/mine2.txt"
spectra-files run "cd '$w/mine2.txt'" yank "cd '$stick'" paste >/dev/null
spectra-files run "cd '$stick/.Trash-$uid/files/host-secret.txt'" 'remove --permanently --force' >/dev/null
sleep 1
n=$(grep -c REFUSED "$out/service.log" || true)
[ "$n" -ge 4 ] && ok "$n refusals logged" || bad "only $n refusals logged"
grep REFUSED "$out/service.log" | sed 's/^/  /'

echo "== 4. the fake host is unchanged"
[ "$(sum)" = "$before" ] && ok "every file and mode as before" || {
    bad "the fake host changed"
    diff <(echo "$before") <(sum) || true
}

echo '== 5. control: the stick under $HOME is listed'
kill "$fake"
sleep 0.5
mine=$HOME/stick
mkdir -p "$mine/.Trash-$uid/files" "$mine/.Trash-$uid/info"
printf 'own\n' >"$mine/.Trash-$uid/files/stick-own.txt"
printf '[Trash Info]\nPath=stick-own.txt\nDeletionDate=2026-12-01T10:00:00\n' >"$mine/.Trash-$uid/info/stick-own.txt.trashinfo"
start_fake "$mine" home
kill -HUP "$fake"
sleep 1.5
grep -qF FAKESTICK <<<"$(rows places)" && ok "in Places" || bad 'the stick under $HOME is not in Places'
grep -qF stick-own <<<"$(rows 'plugin trash')" && ok "its trash in g t" || bad "its trash is not in g t"

[ "$fails" = 0 ] && echo "HOST-TRASH OK" || {
    echo "HOST-TRASH FAILED: $fails"
    exit 1
}
