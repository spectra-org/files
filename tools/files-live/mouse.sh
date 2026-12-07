#!/usr/bin/env bash
# The mouse probe (153 round 4): the service and the real window on a temp
# folder tree inside tools/sandbox (private bus, runtime dir, temp HOME, a
# private Xvfb with -nolisten unix), the pointer driven by xdotool. Every
# step is checked against the service's own state (`spectra-files run
# noop`: the folder, the cursor, the selection, the tabs), so a click is
# proven to go through the service. Prints MOUSE OK, or MOUSE FAIL lines.
#   nix develop -c tools/files-live/mouse.sh <outdir> [spectra-files binary]
# Covers: click, Ctrl+click, Shift+click, a click on empty space, a double
# click into a folder, the back button, the toolbar (156: ← → ↑, Places and
# its popup (a right click) into a place, View: a sort and hidden files, Tasks, ⋯ → Connect and
# New tab, New → New folder, Move to… with the bar's Move here, a tab's ×),
# the search field (its mode, the chip's menu: search contents), the
# wheel (the cursor comes along), a breadcrumb, middle click (a tab
# behind), the right-click menu (Copy, then Paste, New folder and Undo on
# the empty space; ⋯ → Redo), a drag of a file grabbed beside its name onto a folder (a
# move task), a rubber band from the empty space, the picker window (a
# double click picks, the Open button). A drag to or from other apps:
# tools/files-live/dnd.sh (a nested Hyprland).
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
. "$here/../lib/sandbox.sh"
sandbox_reexec "$0" "$@"
. "$here/limited.sh"

out=${1:?usage: mouse.sh <outdir> [binary]}
bin=${2:-${CARGO_TARGET_DIR:-$here/../../target}/debug/spectra-files}
mkdir -p "$out"
cp "$bin" "$out/spectra-files"
bin=$out/spectra-files
shell=$(cd "$here/../../shell" && pwd)
export SPECTRA_FILES=$bin SPECTRA_FILES_SHELL_DIR=$shell PATH=$out:$PATH
pids=()
cleanup() { for p in "${pids[@]}"; do kill "$p" 2>/dev/null || true; done; }
trap cleanup EXIT

w=$HOME/work
mkdir -p "$w/alpha" "$w/beta" "$w/docs" "$HOME/many" "$XDG_DATA_HOME"
printf 'a\n' >"$w/docs/a.txt"
for f in c d e f; do printf '%s\n' "$f" >"$w/$f.txt"; done
for i in $(seq -w 1 80); do : >"$HOME/many/n$i.txt"; done
# Rows: alpha beta docs c.txt d.txt e.txt f.txt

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
    echo "MOUSE FAIL no window" >&2
    cat "$out/window.log" >&2
    exit 1
}
xdotool windowfocus --sync "$win"
sleep 1.5
eval "$(xdotool getwindowgeometry --shell "$win")"
# FM1's layout (FilesLook): header 48, pad 16, gap 12, card pad 8, rows 32,
# ratio 1:4:3.
unit=$(((WIDTH - 32 - 24) / 8))
cx=$((16 + unit + 12 + 40))
row() { echo $((48 + 8 + 32 * $1 + 16)); }
# The header's toolbar (156): 32 px buttons 4 apart from 12 px in; at the
# left ← → ↑, a 4 px space, Places, then the crumbs; at the right ⋯,
# Tasks, View, New. A toolbar menu opens 4 px under its button; item(i):
# the i-th row's middle (sections' names are 24 px more each).
back=28 fwd=64 up=100 placesb=144 crumb=182
more=$((WIDTH - 28)) tasksb=$((WIDTH - 64)) viewb=$((WIDTH - 100)) newb=$((WIDTH - 136))
item() { echo $((44 + 4 + 32 * $1 + 16)); }
fails=0
state() { spectra-files run noop; }
check() {
    local what=$1 want=$2 got
    sleep 0.6
    got=$(state)
    if [[ $got == *"$want"* ]]; then
        echo "ok   $what: $got"
    else
        echo "MOUSE FAIL $what: got '$got', want '$want'"
        fails=$((fails + 1))
    fi
}
at() { xdotool mousemove --window "$win" "$1" "$2"; }
click() {
    at "$1" "$2"
    sleep 0.15
    xdotool click "${3:-1}"
    sleep 0.3
}

click "$cx" "$(row 4)"
check "click d.txt" "work [5/7]"
xdotool keydown ctrl
click "$cx" "$(row 5)"
xdotool keyup ctrl
check "ctrl+click e.txt (d.txt kept)" "[6/7] 2 selected"
xdotool keydown shift
click "$cx" "$(row 6)"
xdotool keyup shift
check "shift+click f.txt" "[7/7] 2 selected"
click "$cx" "$(row 9)"
state | grep -q selected && {
    echo "MOUSE FAIL a click on empty space keeps the selection"
    fails=$((fails + 1))
} || echo "ok   a click on empty space drops the selection"
at "$cx" "$(row 2)"
sleep 0.15
xdotool click --repeat 2 --delay 80 1
check "double click docs" "work/docs [1/1]"
click "$cx" "$(row 0)" 8
check "the back button" "work [3/7]"

# The header's toolbar (156, MS1): ← → ↑, Places, View, Tasks, ⋯.
click "$fwd" 24
check "toolbar →" "work/docs [1/1]"
click "$back" 24
check "toolbar ←" "work [3/7]"
click "$up" 24
check "toolbar ↑" "$HOME [2/"
spectra-files run 'cd ~/work/docs' >/dev/null
sleep 0.5
# The Places button: Places (g p); a right click: its popup, whose first
# row (under the section's name) is Home.
click "$placesb" 24
check "the Places button: Places" "places: ["
spectra-files run 'cd ~/work/docs' >/dev/null
sleep 0.5
click "$placesb" 24 3
sleep 0.6
click 200 $(($(item 0) + 24))
check "the Places popup (right click): Home" "$HOME ["
spectra-files run 'cd ~/work' 'arrow top' >/dev/null
sleep 0.5
# View: Modified (the second row under "Sort by"), then Hidden files (the
# last row: Sort by, 5 sorts, a line, reverse, folders first, group by
# date, the folder's default, a line, "Shown beside", 6 linemodes, a line).
click "$viewb" 24
sleep 0.4
click $((WIDTH - 220)) $(($(item 1) + 24))
check "View: sort by modified" "sort mtime"
# Back to this folder's default (157): the 9th row, after one line.
click "$viewb" 24
sleep 0.4
click $((WIDTH - 220)) $(($(item 8) + 24 + 9))
sleep 0.6
got=$(state)
if [[ $got != *kept* && $got != *"sort mtime"* ]]; then
    echo "ok   View: back to this folder's default: $got"
else
    echo "MOUSE FAIL View: back to this folder's default: $got"
    fails=$((fails + 1))
fi
click "$viewb" 24
sleep 0.4
click $((WIDTH - 220)) $(($(item 15) + 24 + 24 + 27))
check "View: hidden files" "hidden"
spectra-files run 'sort alphabetical --reverse=no' 'hidden hide' 'arrow top' >/dev/null
sleep 0.5
# Tasks: the task list takes the keys (j does not move the cursor), Esc
# closes it (then j does).
click "$tasksb" 24
sleep 0.4
xdotool key j
check "Tasks: the list is open" "work [1/7]"
xdotool key Escape
sleep 0.3
xdotool key j
check "Tasks: closed" "work [2/7]"
spectra-files run 'arrow top' >/dev/null
# ⋯ → Connect to server… (after Undo, Redo and a line): its input takes
# the keys (j types, the cursor stays), Esc twice cancels.
click "$more" 24
sleep 0.4
click $((WIDTH - 160)) $(($(item 3) + 9))
sleep 0.4
xdotool key j
check "⋯ Connect to server: its input is open" "work [1/7]"
xdotool key Escape
sleep 0.2
xdotool key Escape
sleep 0.3
xdotool key j
check "Connect cancelled" "work [2/7]"
# The search field (left of New, 220 px; its mode chip at its right end):
# a click starts its mode (filter: j filters to nothing), the chip's menu
# "Search inside files" (the 4th item) asks rg's pattern and sets the mode,
# so the next click on the field asks it again.
spectra-files run 'arrow top' >/dev/null
fieldx=$((WIDTH - 300)) chipx=$((WIDTH - 188))
click "$fieldx" 24
sleep 0.4
xdotool key j
check "the search field: filter as typed" "work [1/0]"
xdotool key Escape
sleep 0.2
xdotool key Escape
check "the filter cancelled" "work [1/7]"
click "$chipx" 24
sleep 0.4
click "$fieldx" "$(item 3)"
sleep 0.4
xdotool type --delay 40 c
xdotool key Return
check "the field's menu: search inside files" 'search rg "c"'
xdotool key Escape
check "Esc leaves the search" "work [1/7]"
click "$fieldx" 24
sleep 0.4
xdotool type --delay 40 d
xdotool key Return
check "the field now searches contents" 'search rg "d"'
xdotool key ctrl+s
check "Ctrl+s leaves it" "work [1/7]"
# New → New folder…, a name typed.
click "$newb" 24
sleep 0.4
click $((WIDTH - 260)) "$(item 0)"
sleep 0.5
xdotool type --delay 40 fromnew
xdotool key Return
sleep 1
[ -d "$w/fromnew" ] && echo "ok   New → New folder: fromnew/" || {
    echo "MOUSE FAIL New folder: $(ls "$w" | tr '\n' ' ')"
    fails=$((fails + 1))
}
rmdir "$w/fromnew" 2>/dev/null || true
# Move to…: right click e.txt (rows: alpha beta docs c d e f), Move to…
# (6th item, a line before Cut), into alpha, then the bar's Move here.
spectra-files run 'arrow top' >/dev/null
sleep 0.6
click "$cx" "$(row 5)" 3
sleep 0.4
my=$(row 5)
click $((cx + 40)) $((my + 4 + 32 * 5 + 9 + 16))
check "Move to…: carrying" "carrying 1"
at "$cx" "$(row 0)"
sleep 0.15
xdotool click --repeat 2 --delay 80 1
check "Move to…: into alpha" "work/alpha"
click $((WIDTH - 16 - 55)) $((HEIGHT - 28))
sleep 1
[ -f "$w/alpha/e.txt" ] && [ ! -f "$w/e.txt" ] && echo "ok   Move to… → Move here: e.txt in alpha" || {
    echo "MOUSE FAIL Move to: work: $(ls "$w" | tr '\n' ' ') alpha: $(ls "$w/alpha" | tr '\n' ' ')"
    fails=$((fails + 1))
}
mv "$w/alpha/e.txt" "$w/e.txt" 2>/dev/null || true
spectra-files run 'cd ~/work' 'arrow 2' >/dev/null
sleep 0.8

spectra-files run 'cd ~/many' >/dev/null
sleep 0.8
at "$cx" "$(row 3)"
xdotool click --repeat 6 --delay 40 5
sleep 1
got=$(state)
n=$(sed -n 's/.*\[\([0-9]*\)\/80\].*/\1/p' <<<"$got")
if [ -n "$n" ] && [ "$n" -gt 6 ]; then
    echo "ok   the wheel scrolls, the cursor comes along: $got"
else
    echo "MOUSE FAIL wheel: $got"
    fails=$((fails + 1))
fi
# The breadcrumb "~/" (after ← → ↑ and the Places button): home.
click "$crumb" 24
check "the ~ crumb" "$HOME ["
spectra-files run 'cd ~/work' 'arrow top' >/dev/null
sleep 0.8

click "$cx" "$(row 0)" 2
check "middle click alpha: a tab behind" "work [1/7] tab 1/2"
# ⋯ → New tab (after Undo, Redo and a line): work, work, alpha.
click "$more" 24
sleep 0.3
click $((WIDTH - 160)) $(($(item 2) + 9))
check "⋯ New tab: a new tab here" "work [1/7] tab 2/3"
# The rightmost tab (alpha), left of the search field: its × on hover.
at $((WIDTH - 400 - 30)) 24
sleep 0.3
click $((WIDTH - 400 - 18)) 24
check "a tab's ×" "work [1/7] tab 2/2"
spectra-files run 'tab_close' >/dev/null
sleep 0.8

# The menu: right click c.txt, Copy (4th item, after a line).
click "$cx" "$(row 3)" 3
sleep 0.4
my=$(row 3)
click $((cx + 40)) $((my + 4 + 32 * 3 + 9 + 16))
# The empty space's menu: Paste (4th item, after New folder, New file,
# Several files).
ey=$(row 9)
click "$cx" "$ey" 3
sleep 0.4
click $((cx + 40)) $((ey + 4 + 32 * 3 + 16))
sleep 1
[ -f "$w/c_1.txt" ] && echo "ok   menu Copy, then Paste on the empty space: c_1.txt" || {
    echo "MOUSE FAIL menu copy and paste: $(ls "$w" | tr '\n' ' ')"
    fails=$((fails + 1))
}
# New folder: the empty space's first item, a name typed.
click "$cx" "$ey" 3
sleep 0.4
click $((cx + 40)) $((ey + 4 + 16))
sleep 0.5
xdotool type --delay 40 made
xdotool key Return
sleep 1
[ -d "$w/made" ] && echo "ok   menu New folder: made/" || {
    echo "MOUSE FAIL menu new folder: $(ls "$w" | tr '\n' ' ')"
    fails=$((fails + 1))
}
# Undo (153): the empty space's menu has it after Paste and a line; the
# new folder goes to the trash. ⋯ → Redo (its 2nd item) brings it back.
click "$cx" "$ey" 3
sleep 0.4
click $((cx + 40)) $((ey + 4 + 32 * 4 + 9 + 16))
sleep 1
[ ! -e "$w/made" ] && echo "ok   menu Undo: made/ trashed" || {
    echo "MOUSE FAIL menu undo: $(ls "$w" | tr '\n' ' ')"
    fails=$((fails + 1))
}
click "$more" 24
sleep 0.4
click $((WIDTH - 160)) "$(item 1)"
sleep 1
[ -d "$w/made" ] && echo "ok   ⋯ Redo: made/ back" || {
    echo "MOUSE FAIL ⋯ redo: $(ls "$w" | tr '\n' ' ')"
    fails=$((fails + 1))
}

# A drag: f.txt, grabbed beside its name (the whole row drags, as in
# Nautilus), onto beta (a move task). Rows now: alpha beta docs made c c_1 d e f.
spectra-files run 'arrow top' >/dev/null
sleep 0.6
at $((cx + 200)) "$(row 8)"
xdotool mousedown 1
for d in 4 8 16 32 64 96 128 160 192 220; do
    at $((cx + 200 - d)) $(($(row 8) - d))
    sleep 0.08
done
at "$cx" "$(row 1)"
sleep 0.4
at $((cx + 6)) "$(row 1)"
sleep 0.4
xdotool mouseup 1
sleep 1.5
[ -f "$w/beta/f.txt" ] && [ ! -f "$w/f.txt" ] && echo "ok   a drag onto beta moved f.txt" || {
    echo "MOUSE FAIL drag: work: $(ls "$w" | tr '\n' ' ') beta: $(ls "$w/beta" | tr '\n' ' ')"
    fails=$((fails + 1))
}

# A rubber band from the empty space below the rows, up over d and e
# (rows now: alpha beta docs made c c_1 d e).
at $((cx + 200)) "$(row 10)"
xdotool mousedown 1
for y in 9 8 7 6; do
    at $((cx + 150)) "$(row "$y")"
    sleep 0.1
done
xdotool mouseup 1
check "a band from the empty space selects d and e" "2 selected"

# The picker window (the portal, a real files-pick.qml): a double click
# picks; then a click on a row and the Open button.
: >"$HOME/pick.txt"
SPECTRA_QS=$(command -v qs) spectra-files portal >"$out/portal.log" 2>&1 &
pids+=($!)
sleep 1
pick() {
    local title=$1
    gdbus call --session --timeout 20 --dest org.freedesktop.impl.portal.desktop.spectra.files \
        --object-path /org/freedesktop/portal/desktop \
        --method org.freedesktop.impl.portal.FileChooser.OpenFile \
        "/org/freedesktop/portal/desktop/request/1_1/m$RANDOM" org.example.App "" "$title" "{}" >"$out/pick.txt" 2>&1 &
    asker=$!
    pw=""
    for _ in $(seq 100); do
        pw=$(xdotool search --name "^$title\$" 2>/dev/null | head -n 1 || true)
        [ -n "$pw" ] && break
        sleep 0.1
    done
    [ -n "$pw" ] || return 1
    xdotool windowfocus --sync "$pw"
    sleep 1.5
    eval "$(xdotool getwindowgeometry --shell "$pw")"
    punit=$(((WIDTH - 32 - 24) / 8))
    px=$((16 + punit + 12 + 40))
}
# Home: many, work, pick.txt (the last pick's folder: home).
if pick "Pick one"; then
    xdotool mousemove --window "$pw" "$px" "$(row 2)"
    sleep 0.15
    xdotool click --repeat 2 --delay 80 1
    wait "$asker" || true
    grep -q 'pick.txt' "$out/pick.txt" && echo "ok   picker: a double click picks: $(cat "$out/pick.txt")" || {
        echo "MOUSE FAIL picker double click: $(cat "$out/pick.txt")"
        fails=$((fails + 1))
    }
else
    echo "MOUSE FAIL no picker window"
    fails=$((fails + 1))
fi
if pick "Pick again"; then
    xdotool mousemove --window "$pw" "$px" "$(row 2)"
    xdotool click 1
    sleep 0.4
    # The foot's buttons at the right: Open last (Button sm, ~70 px).
    xdotool mousemove --window "$pw" $((WIDTH - 16 - 30)) $((HEIGHT - 28))
    xdotool click 1
    wait "$asker" || true
    grep -q 'pick.txt' "$out/pick.txt" && echo "ok   picker: a row, then the Open button" || {
        echo "MOUSE FAIL picker Open button: $(cat "$out/pick.txt")"
        fails=$((fails + 1))
    }
fi
echo "tasks:"
spectra-files tasks
errs=$(grep -E "TypeError|ReferenceError|ERROR|Cannot" "$out/window.log" | grep -vE "HYPRLAND|Hyprland|GlobalShortcut|global_shortcuts" || true)
if [ -n "$errs" ]; then
    echo "MOUSE FAIL window log:"
    echo "$errs"
    fails=$((fails + 1))
fi
[ "$fails" = 0 ] && echo "MOUSE OK" || echo "MOUSE FAILED $fails"
