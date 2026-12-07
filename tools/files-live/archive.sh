#!/usr/bin/env bash
# The archives live check (shell decision 165, yazi's `extract`): archives
# made here by 7zz in a temp tree, extracted through the service ("Extract
# here", Enter on an archive) and the real window: a zip of several items,
# a 7z of one folder, a .tar.gz, a name taken; an encrypted zip asks its
# password in the window, again after a wrong one, and the password never
# shows on a command line (`/proc/*/cmdline` read while 7-Zip runs); Esc
# makes nothing; `u` puts an extraction in the trash. Inside tools/sandbox
# (private bus, runtime dir, temp HOME and XDG dirs, a private Xvfb with
# -nolisten unix); the service is limited to the sandbox's folders.
# Prints ARCHIVE OK, or ARCHIVE FAIL lines.
#   nix develop -c tools/files-live/archive.sh <outdir> [spectra-files binary]
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
. "$here/../lib/sandbox.sh"
sandbox_reexec "$0" "$@"
. "$here/limited.sh"

out=${1:?usage: archive.sh <outdir> [binary]}
bin=${2:-${CARGO_TARGET_DIR:-$here/../../target}/debug/spectra-files}
mkdir -p "$out"
out=$(cd "$out" && pwd)
cp "$bin" "$out/spectra-files"
bin=$out/spectra-files
shell=$(cd "$here/../../shell" && pwd)
export SPECTRA_FILES=$bin SPECTRA_FILES_SHELL_DIR=$shell PATH=$out:$PATH
pids=()
cleanup() { for p in "${pids[@]}"; do kill "$p" 2>/dev/null || true; done; }
trap cleanup EXIT
fails=0
ok() { echo "ok   $1"; }
fail() {
    echo "ARCHIVE FAIL $1"
    fails=$((fails + 1))
}

w=$HOME/work
src=$HOME/src
mkdir -p "$w" "$src/photos/2026" "$XDG_DATA_HOME"
printf 'a\n' >"$src/photos/a.txt"
printf 'b\n' >"$src/photos/2026/b.txt"
pw=hunter2-live
z() { (cd "$src/photos" && 7zz a -bso0 -bsp0 "$@" >/dev/null); }
z "$w/several.zip" a.txt 2026
(cd "$src" && 7zz a -bso0 -bsp0 "$w/one.7z" photos >/dev/null)
tar czf "$w/src.tar.gz" -C "$src/photos" a.txt 2026
mkdir "$w/several"
# Big enough that 7-Zip runs a while (the command lines are read meanwhile).
truncate -s 200M "$src/photos/zeros.bin"
z "-p$pw" -mx1 "$w/locked.zip" a.txt zeros.bin
rm "$src/photos/zeros.bin"
printf '%s\n' "$pw" >"$out/pattern"

spectra-files serve >"$out/service.log" 2>&1 &
pids+=($!)
for _ in $(seq 50); do
    spectra-files status >/dev/null 2>&1 && break
    sleep 0.1
done
assert_limited

. "$here/../lib/xvfb.sh"
xvfb_up 1400x900x24 "$out/xvfb.log"
pids+=("$XVFB_PID")
export DISPLAY=$XVFB_DISPLAY QT_QPA_PLATFORM=xcb LIBGL_ALWAYS_SOFTWARE=1
qs -p "$shell/files-app.qml" >"$out/window.log" 2>&1 &
pids+=($!)
win=""
for _ in $(seq 100); do
    win=$(xdotool search --name '^Spectra Files$' 2>/dev/null | head -n 1 || true)
    [ -n "$win" ] && break
    sleep 0.1
done
[ -n "$win" ] || {
    echo "no window" >&2
    cat "$out/window.log" >&2
    exit 1
}
xdotool windowfocus --sync "$win"
sleep 1
keys() {
    for k in "$@"; do
        xdotool key --clearmodifiers "$k"
        sleep 0.15
    done
    sleep 0.5
}
# A task's line while it runs: its share done ("  3  42%  Extract a.zip").
running() { spectra-files tasks | grep -E '^ *[0-9]+ +[0-9]+% ' | grep -q "${1:-}"; }
# Waits until no task runs.
settle() {
    for _ in $(seq 100); do
        running || return 0
        sleep 0.1
    done
}
extract() { # archive
    spectra-files run 'cd ~/work' "reveal $w/$1" 'open' >/dev/null
    sleep 0.3
    settle
}

echo "== Extract here"
extract several.zip
[ -f "$w/several_1/a.txt" ] && [ -f "$w/several_1/2026/b.txt" ] && ok "several items: a folder named after it (taken: several_1)" || fail "several.zip: $(ls -R "$w")"
extract one.7z
[ -f "$w/photos/a.txt" ] && [ ! -e "$w/one" ] && ok "one folder: moved up, not nested" || fail "one.7z: $(ls "$w")"
extract src.tar.gz
[ -f "$w/src/2026/b.txt" ] && [ ! -e "$w/src.tar" ] && ok ".tar.gz: the tar unpacked in turn" || fail "src.tar.gz: $(ls -R "$w/src" 2>&1)"
ls -a "$w" | grep -q '^\.tmp_extract' && fail "a temp folder is left: $(ls -a "$w")" || ok "no temp folder left"
spectra-files tasks | grep -q "Extract src.tar.gz" && ok "each is a task" || fail "tasks: $(spectra-files tasks | tr "\n" "|")"
spectra-files run 'cd ~/work' 'arrow top' >/dev/null
keys u
settle
[ ! -e "$w/src" ] && ok "u trashes the extraction" || fail "after u: $(ls "$w")"
ls "$XDG_DATA_HOME/Trash/files" | grep -q '^src' && ok "it is in the trash" || fail "trash: $(ls "$XDG_DATA_HOME/Trash/files" 2>&1)"

echo "== a password"
before=$(ls "$w" | tr '\n' ' ')
spectra-files run 'cd ~/work' "reveal $w/locked.zip" 'open' >/dev/null
sleep 1.5
xdotool type --delay 30 "wrong"
keys Return
sleep 1.5
running "Extract locked.zip" && ok "a wrong password: asked again, the task waits" || fail "after a wrong one: $(spectra-files tasks | tr "\n" "|")"
xdotool type --delay 30 "$pw"
xdotool key --clearmodifiers Return
seen=0 ran=0
end=$((SECONDS + 15))
# Every command line in the sandbox, as fast as it can (this shell holds
# the password in memory only, never in an argv), until the result is there.
while [ ! -e "$w/locked" ] && [ "$SECONDS" -lt "$end" ]; do
    for c in /proc/[0-9]*/cmdline; do
        l=$(tr "\0" " " <"$c" 2>/dev/null) || continue
        case $l in
        *"$pw"*) seen=1 ;;
        *7zz*" x "*locked.zip*) ran=1 ;;
        esac
    done
done
[ "$ran" = 1 ] && ok "7-Zip seen running" || fail "7-Zip never seen running (too quick to check)"
[ "$seen" = 0 ] && ok "the password is on no command line" || fail "the password shows in a command line"
settle
[ -f "$w/locked/a.txt" ] && ok "extracted with the right one" || fail "locked.zip: $(ls "$w")"
grep -qF -f "$out/pattern" "$out/service.log" "$out/window.log" && fail "the password is in a log" || ok "the password is in no log"
rm -r "$w/locked"

echo "== Esc"
spectra-files run 'cd ~/work' "reveal $w/locked.zip" 'open' >/dev/null
sleep 1.5
# The input is vi-like (yazi's): Esc leaves insert mode, the second cancels.
keys Escape Escape
sleep 0.5
settle
[ "$(ls "$w" | tr '\n' ' ')" = "$before" ] && ok "Esc makes nothing" || fail "after Esc: $(ls "$w")"
spectra-files tasks | grep -i "Extract locked.zip" | grep -qi cancelled && ok "the task says cancelled" || fail "tasks: $(spectra-files tasks | tr "\n" "|")"

grep -E "REFUSED" "$out/service.log" && fail "the guard refused a write" || true
grep -E "TypeError|ReferenceError|ERROR" "$out/window.log" | grep -vE "HYPRLAND|Hyprland|GlobalShortcut|global_shortcuts" && fails=$((fails + 1)) || true
[ "$fails" = 0 ] && echo "ARCHIVE OK" || echo "ARCHIVE FAILED $fails"
[ "$fails" = 0 ]
