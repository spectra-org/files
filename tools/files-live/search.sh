#!/usr/bin/env bash
# The search check (153 phase 2): the service and the real window on a temp
# folder tree (a git repo with an ignored folder and a hidden one) inside
# tools/sandbox (private bus, runtime dir, temp HOME and XDG dirs, a private
# Xvfb with -nolisten unix), keys typed with xdotool, each step checked
# against the service (`spectra-files run --rows noop`). zoxide gets its own
# throwaway database (`_ZO_DATA_DIR` in the temp HOME), never yours.
# Prints SEARCH OK, or SEARCH FAIL lines; screenshots in <outdir>.
#   nix develop -c tools/files-live/search.sh <outdir> [spectra-files binary]
# 1. s note Enter: fd's hits as the tab's rows (no ignored, no hidden
#    ones); d y trashes one, it leaves the list; Esc back to the folder.
# 2. S hello Enter: rg's hits with their matching line; Esc.
# 3. Z deep Enter: a jump from the fake zoxide list; the folders entered
#    went to that list (`zoxide add`).
# 4. z bnote Enter: a file under the folder revealed.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
. "$here/../lib/sandbox.sh"
sandbox_reexec "$0" "$@"
. "$here/limited.sh"

out=${1:?usage: search.sh <outdir> [binary]}
bin=${2:-${CARGO_TARGET_DIR:-$here/../../target}/debug/spectra-files}
mkdir -p "$out"
cp "$bin" "$out/spectra-files"
bin=$out/spectra-files
shell=$(cd "$here/../../shell" && pwd)
export SPECTRA_FILES=$bin SPECTRA_FILES_SHELL_DIR=$shell PATH=$out:$PATH
export _ZO_DATA_DIR=$HOME/zoxide
pids=()
cleanup() { for p in "${pids[@]}"; do kill "$p" 2>/dev/null || true; done; }
trap cleanup EXIT
for t in fd rg zoxide; do command -v "$t" >/dev/null || {
    echo "SEARCH FAIL: needs $t (nix develop)"
    exit 1
}; done

w=$HOME/work
mkdir -p "$w/.git" "$w/docs/deep" "$w/pics" "$w/skip" "$w/.hid" "$_ZO_DATA_DIR" "$XDG_DATA_HOME"
printf 'skip/\n' >"$w/.gitignore"
printf 'first line\nhello world\n' >"$w/docs/a-note.txt"
printf 'nothing to see\n' >"$w/docs/deep/b-note.md"
printf 'hello again\n' >"$w/pics/hello-note.txt"
printf 'hello ignored\n' >"$w/skip/ignored-note.txt"
printf 'hello hidden\n' >"$w/.hid/hidden-note.txt"
# The fake zoxide list: two folders, deep/ the better one.
zoxide add "$w/pics"
zoxide add "$w/docs/deep" "$w/docs/deep" "$w/docs/deep"

spectra-files serve >"$out/service.log" 2>&1 &
pids+=($!)
for _ in $(seq 50); do
    spectra-files status >/dev/null 2>&1 && break
    sleep 0.1
done
assert_limited
spectra-files run 'cd ~/work' >/dev/null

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
    echo "SEARCH FAIL: no window"
    cat "$out/window.log"
    exit 1
}
xdotool windowfocus --sync "$win"
sleep 1
keys() {
    for k in "$@"; do
        xdotool key --clearmodifiers "$k"
        sleep 0.15
    done
    sleep 1
}
type_() {
    xdotool type --delay 60 "$1"
    sleep 0.6
}
shot() { import -window root "$out/$1.png" 2>/dev/null || true; }
fails=0
state() { spectra-files run --rows noop; }
check() {
    local what=$1 want=$2 got
    got=$(state)
    if grep -qE -- "$want" <<<"$got"; then
        echo "ok: $what"
    else
        echo "SEARCH FAIL: $what: want /$want/ in:"
        sed 's/^/  /' <<<"$got"
        fails=$((fails + 1))
    fi
}
lacks() {
    local what=$1 not=$2 got
    got=$(state)
    if grep -qE -- "$not" <<<"$got"; then
        echo "SEARCH FAIL: $what: /$not/ in:"
        sed 's/^/  /' <<<"$got"
        fails=$((fails + 1))
    else
        echo "ok: $what"
    fi
}

echo "== 1. s: by name"
keys s
type_ note
keys Return
shot search-fd
check "s note: a search folder" 'search fd "note"'
check "s note: the hits by path" 'docs/deep/b-note\.md'
lacks "s note: no ignored or hidden hits" 'ignored-note|hidden-note'
# The rows: docs/a-note.txt, docs/deep/b-note.md, pics/hello-note.txt.
keys g g d y
sleep 1
check "d y on a hit: trashed" '\[1/2\]'
lacks "d y on a hit: it left the list" 'docs/a-note\.txt'
[ -e "$XDG_DATA_HOME/Trash/files/a-note.txt" ] && echo "ok: in the trash" || {
    echo "SEARCH FAIL: a-note.txt not in the trash"
    fails=$((fails + 1))
}
keys Escape
lacks "Esc: back to the folder" 'search fd'
check "Esc: the folder's rows" '^  docs'

echo "== 2. S: by content"
keys S
type_ hello
keys Return
shot search-rg
check "S hello: the line" 'pics/hello-note\.txt.*1: hello again'
lacks "S hello: no ignored or hidden hits" 'ignored-note|hidden-note'
keys ctrl+s
lacks "Ctrl+s leaves" 'search rg'

echo "== 3. Z: zoxide"
keys Z
type_ deep
shot jump-zoxide
keys Return
check "Z deep Enter: the folder" "^$w/docs/deep "
zoxide query --list >"$out/zoxide.txt"
grep -qx "$w" "$out/zoxide.txt" && echo "ok: zoxide learned ~/work" || {
    echo "SEARCH FAIL: zoxide add: $(tr '\n' ' ' <"$out/zoxide.txt")"
    fails=$((fails + 1))
}

echo "== 4. z: a file under the folder"
spectra-files run 'cd ~/work' >/dev/null
sleep 0.5
keys z
type_ bnote
shot jump-fzf
keys Return
check "z bnote Enter: revealed" "^$w/docs/deep \[1/1\]"

grep -E "TypeError|ReferenceError|ERROR" "$out/window.log" | grep -vE "HYPRLAND|Hyprland|GlobalShortcut|global_shortcuts" && fails=$((fails + 1))
[ "$fails" = 0 ] && echo "SEARCH OK" || {
    echo "SEARCH FAIL: $fails"
    exit 1
}
