#!/usr/bin/env bash
# The path bar and pasting live check (shell decision 164): the real window
# on a private Xvfb with its own clipboard (xclip on that display only),
# keys by xdotool. Ctrl+L, a quoted file path pasted with Ctrl+V and Enter
# (its folder, the file hovered); `g Space` with a file:// URL pasted by
# Shift+Insert; Tab completing a folder; a path that is not there (the bar
# stays, the folder too); a middle click pasting the primary selection; a
# click beside the crumbs; Ctrl+A with Ctrl+V; a drag selecting the text.
# Inside tools/sandbox (private bus, runtime dir, /tmp, temp HOME and XDG
# dirs); the service is limited to the sandbox's folders. Never your
# clipboard: the sandbox has no Wayland and its own X display.
# Prints PATHBAR OK, or PATHBAR FAIL lines.
#   nix develop -c tools/files-live/pathbar.sh <outdir> [spectra-files binary]
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
. "$here/../lib/sandbox.sh"
sandbox_reexec "$0" "$@"
. "$here/limited.sh"

out=${1:?usage: pathbar.sh <outdir> [binary]}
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

w=$HOME/work
mkdir -p "$w/docs" "$w/pics/holiday 2026" "$w/music"
printf 'a\n' >"$w/docs/a.txt"
printf 'b\n' >"$w/docs/b.md"
printf 'x\n' >"$w/pics/holiday 2026/x.png"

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
unset WAYLAND_DISPLAY
qs -p "$shell/files-app.qml" >"$out/window.log" 2>&1 &
pids+=($!)
win=""
for _ in $(seq 100); do
    win=$(xdotool search --name '^Spectra Files$' 2>/dev/null | head -n 1 || true)
    [ -n "$win" ] && break
    sleep 0.1
done
[ -n "$win" ] || {
    echo "PATHBAR FAIL no window" >&2
    cat "$out/window.log" >&2
    exit 1
}
xdotool windowfocus --sync "$win"
sleep 1.5

keys() {
    for k in "$@"; do
        xdotool key --clearmodifiers "$k"
        sleep 0.15
    done
    sleep 0.5
}
clip() { printf '%s' "$2" | xclip -selection "$1"; }
check() {
    local what=$1 want=$2 got
    sleep 0.6
    got=$(spectra-files run noop)
    if [[ $got == *"$want"* ]]; then
        echo "ok   $what: $got"
    else
        echo "PATHBAR FAIL $what: got '$got', want '$want'"
        fails=$((fails + 1))
    fi
}

# 1. Ctrl+L, a file's path in quotes with a newline, Ctrl+V, Enter: its
#    folder with the file hovered.
clip clipboard "'$w/docs/b.md'
"
keys ctrl+l ctrl+v Return
check "Ctrl+L, Ctrl+V a quoted file path, Enter" "work/docs [2/2]"

# 2. g Space (yazi's cd --interactive), a file:// URL by Shift+Insert.
clip clipboard "file://$w/pics/holiday%202026"
keys g space shift+Insert Return
check "g Space, Shift+Insert a file:// URL" "pics/holiday 2026 ["

# 3. Ctrl+L, typing replaces the selected path, Tab completes mu → music/.
keys ctrl+l asciitilde slash w o r k slash m u Tab Return
check "Ctrl+L, ~/work/mu Tab Enter" "work/music ["

# 4. A path that is not there: an error, the folder kept, the bar open
#    with the text (Ctrl+U clears it, a path typed there goes).
keys ctrl+l n o p e Return
check "a missing path: the folder kept" "work/music ["
keys ctrl+u asciitilde slash w o r k slash d o c s Return
check "the bar stayed open after the error" "work/docs ["

# 5. A middle click in the bar pastes the primary selection.
keys ctrl+l ctrl+u
clip primary "$w/pics"
eval "$(xdotool getwindowgeometry --shell "$win")"
xdotool mousemove --window "$win" 260 24
sleep 0.2
xdotool click 2
sleep 0.4
keys Return
check "a middle click pastes the primary selection" "work/pics ["

# 6. A click beside the crumbs opens the bar; Esc gives them back.
xdotool mousemove --window "$win" 640 24 click 1
sleep 0.4
keys asciitilde slash w o r k slash m u s i c Return
check "a click beside the crumbs: the bar" "work/music ["
xdotool mousemove --window "$win" 640 24 click 1
sleep 0.4
keys Escape h
check "Esc: the crumbs again (h leaves)" "home/work ["

# 7. Like a desktop field: End drops the selection, Ctrl+A selects all
#    again, Ctrl+V replaces it.
clip clipboard "$w/music"
keys ctrl+l End ctrl+a ctrl+v Return
check "Ctrl+L, End, Ctrl+A, Ctrl+V" "work/music ["

# 8. A drag across the text selects it (from past its end to before its
#    start); typing replaces it. A short text, so its end is well inside
#    the field (from the Places button to the tools).
keys ctrl+l x x x x x x x x
xdotool mousemove --window "$win" 400 24 mousedown 1
sleep 0.2
xdotool mousemove --window "$win" 400 24
sleep 0.1
xdotool mousemove --window "$win" 100 24 mouseup 1
sleep 0.4
keys asciitilde slash w o r k slash d o c s Return
check "a drag selects, typing replaces it" "work/docs ["

grep -E "TypeError|ReferenceError|ERROR" "$out/window.log" | grep -vE "HYPRLAND|Hyprland|GlobalShortcut|global_shortcuts" || true
[ "$fails" = 0 ] && echo "PATHBAR OK" || {
    echo "PATHBAR FAILED $fails"
    exit 1
}
