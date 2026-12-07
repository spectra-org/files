#!/usr/bin/env bash
# The sort live check (157): a temp Downloads whose files arrived one after
# another (birth times) with their modified times the other way round, and
# a folder of files modified over the last years with a rule grouping it by
# date. Checks, in the real window: Downloads newest first by birth time,
# the date groups and their labels, the top group's label pinned while
# scrolled (screenshots), j/k, counts, G and a visual range that never land
# on a label, clicks on labels that change nothing, a , sort kept across a
# restart of the service (sort.json) and `sort --reset`. Inside
# tools/sandbox (private bus, runtime dir, temp HOME and XDG dirs, a
# private Xvfb with -nolisten unix); the service is limited to the
# sandbox's folders. Prints SORT OK, or SORT FAIL lines.
#   nix develop -c tools/files-live/sort.sh <outdir> [spectra-files binary]
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
. "$here/../lib/sandbox.sh"
sandbox_reexec "$0" "$@"
. "$here/limited.sh"

out=${1:?usage: sort.sh <outdir> [binary]}
bin=${2:-${CARGO_TARGET_DIR:-$here/../../target}/debug/spectra-files}
mkdir -p "$out"
out=$(cd "$out" && pwd)
cp "$bin" "$out/spectra-files"
bin=$out/spectra-files
shell=$(cd "$here/../../shell" && pwd)
export SPECTRA_FILES=$bin SPECTRA_FILES_SHELL_DIR=$shell PATH=$out:$PATH
pids=()
service=""
cleanup() { for p in "${pids[@]}" $service; do kill "$p" 2>/dev/null || true; done; }
trap cleanup EXIT
fails=0
ok() { echo "ok   $1"; }
fail() {
    echo "SORT FAIL $1"
    fails=$((fails + 1))
}
expect() { # what, got, pattern
    case $2 in
    $3) ok "$1: $2" ;;
    *) fail "$1: $2 (want $3)" ;;
    esac
}

# Downloads is found by its English name (no user-dirs.dirs); the second
# rule groups ~/dated by its modified times.
cat >"$out/files.toml" <<'EOF'
[[sort.folder]]
path = "download"
by = "btime"
reverse = true
dir_first = false
linemode = "btime"
groups = "date"

[[sort.folder]]
path = "~/dated"
by = "mtime"
reverse = true
linemode = "mtime"
groups = "date"
EOF
export SPECTRA_FILES_CONFIG=$out/files.toml

dl=$HOME/Downloads
mkdir -p "$dl" "$HOME/dated" "$XDG_DATA_HOME"
# Arrived f1 first, f5 last; their modified times say the opposite (a
# server's Last-Modified kept by the download).
for i in 1 2 3 4 5; do
    printf '%s\n' "$i" >"$dl/f$i.txt"
    touch -d "$((2020 + 6 - i))-06-01 12:00" "$dl/f$i.txt"
    sleep 1.1
done
# ~/dated: 6 files a group, from today back over the years.
n=0
for when in "now" "1 day ago" "40 days ago" "400 days ago" "800 days ago" "1200 days ago"; do
    for k in 1 2 3 4 5 6; do
        n=$((n + 1))
        f=$(printf '%s/dated/d%02d.txt' "$HOME" "$n")
        printf '%s\n' "$n" >"$f"
        touch -d "$when - $k minutes" "$f"
    done
done

start_service() {
    spectra-files serve >>"$out/service.log" 2>&1 &
    service=$!
    for _ in $(seq 50); do
        spectra-files status >/dev/null 2>&1 && break
        sleep 0.1
    done
    assert_limited
}
start_service
state() { spectra-files run noop; }
rows() { spectra-files run --rows "$@" | tail -n +2 | awk '{print $1}' | tr '\n' ' '; }

echo "== Downloads: newest first by birth time"
line=$(spectra-files run "cd $dl" 'arrow top')
expect "Downloads sorts by birth time, newest first, grouped" "$line" "*sort btime reversed groups \[Today@1\]*"
expect "the arrival order, not the modified one" "$(rows noop)" "f5.txt f4.txt f3.txt f2.txt f1.txt "

echo "== ~/dated: date groups"
line=$(spectra-files run "cd $HOME/dated" 'arrow top')
expect "groups by modified time" "$line" "*groups \[Today@1, Yesterday@7, *@13, *@19, *@25, *@31\]*"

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
sleep 1.5
keys() {
    for k in "$@"; do
        xdotool key --clearmodifiers "$k"
        sleep 0.12
    done
    sleep 0.8
}
shot() { import -window root "$out/$1.png" 2>/dev/null || true; }
eval "$(xdotool getwindowgeometry --shell "$win")"
wx=$X wy=$Y
echo "window at $wx,$wy ${WIDTH}x$HEIGHT"
# FM1's geometry (FilesLook): the header 48, a card's padding 8, rows 32;
# the current column's middle.
row_y() { echo $((wy + 48 + 8 + 32 + $1 * 32 + 16)); } # list item → y (below the pinned label)
cx=$((wx + WIDTH * 5 / 16))

echo "== keys land on rows only"
shot dated-top
keys j j j j j j
expect "6 j from the top: row 7 (Yesterday's first, past its label)" "$(state)" "*\[7/36\]*"
keys k
expect "k back over the label: row 6" "$(state)" "*\[6/36\]*"
keys ctrl+d
expect "half a page (Ctrl+d) from row 6 counts rows, not labels" "$(state)" "*\[1[0-9]/36\]*"
keys G
expect "G: the last row" "$(state)" "*\[36/36\]*"
shot dated-bottom
keys g g
expect "gg: the first row" "$(state)" "*\[1/36\]*"
keys j j j j v j j j j
expect "a visual range over a label: 5 rows" "$(spectra-files run noop)" "*\[9/36\]*"
sel=$(spectra-files run 'visual_mode')
expect "applied, 5 selected (no label)" "$sel" "*5 selected*"
spectra-files run 'escape' 'escape' 'arrow top' >/dev/null
sleep 0.5

echo "== clicks on labels change nothing"
# Item 6 is Yesterday's label (rows 0-5 are items 0-5).
xdotool mousemove "$cx" "$(row_y 6)" click 1
sleep 0.6
expect "a click on an inline label" "$(state)" "*\[1/36\]*"
xdotool mousemove "$cx" "$((wy + 48 + 8 + 16))" click 1
sleep 0.6
expect "a click on the pinned label" "$(state)" "*\[1/36\]*"
xdotool mousemove "$cx" "$(row_y 7)" click 1
sleep 0.6
expect "a click on the row after the label: row 7" "$(state)" "*\[7/36\]*"
xdotool mousemove "$((wx + WIDTH - 20))" "$((wy + HEIGHT - 20))"
spectra-files run 'arrow 20' >/dev/null
sleep 1
shot dated-scrolled

echo "== a , sort is kept across a restart"
spectra-files run "cd $dl" 'arrow top' >/dev/null
sleep 0.8
keys comma s
expect '`, s` in the window sorts Downloads by size, kept' "$(state)" "*sort size kept*"
if grep -q '"size"' "$XDG_STATE_HOME/spectra/files/sort.json" 2>/dev/null ||
    grep -rqs '"size"' "$XDG_STATE_HOME"; then ok "sort.json has it"; else fail "no sort.json under $XDG_STATE_HOME"; fi
kill "$service"
wait "$service" 2>/dev/null || true
service=""
sleep 0.5
start_service
expect "a new service sorts Downloads by size" "$(spectra-files run "cd $dl")" "*sort size kept*"
expect "home keeps its own sort" "$(spectra-files run 'cd ~')" "$HOME \[*\]"
expect "Back to this folder's default" "$(spectra-files run "cd $dl" 'sort --reset')" "*sort btime reversed groups \[Today@1\]"
if grep -rqs '"size"' "$XDG_STATE_HOME"; then fail "the kept sort is still on disk"; else ok "dropped from sort.json"; fi
sleep 1.5
shot downloads

grep -E "TypeError|ReferenceError|ERROR" "$out/window.log" && fail "window errors (window.log)"
if [ "$fails" = 0 ]; then echo "SORT OK"; else
    echo "SORT FAIL: $fails"
    exit 1
fi
