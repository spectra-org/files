#!/usr/bin/env bash
# The screen share check (153, 155 round 3): while the screen is shared a
# file's preview is not made or shown at all ("hidden while sharing"; no
# image path goes to the window), names and columns stay, and the preview
# comes back on the same cursor after; without Spectra's shell. Inside tools/sandbox (as run.sh): a fake
# Hyprland event socket (socat, fed from a fifo) and a fake pw-dump (the
# stream count from a file) say a share starts, Hyprland's early "stop"
# comes while the stream still runs, then the stream ends. The real window
# on a private Xvfb; a screenshot and the window's view at each step.
#   nix develop -c tools/files-live/share.sh <outdir> [spectra-files binary]
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
. "$here/../lib/sandbox.sh"
sandbox_reexec "$0" "$@"
. "$here/limited.sh"

out=${1:?usage: share.sh <outdir> [binary]}
bin=${2:-${CARGO_TARGET_DIR:-$here/../../target}/debug/spectra-files}
mkdir -p "$out"
cp "$bin" "$out/spectra-files"
shell=$(cd "$here/../../shell" && pwd)
export SPECTRA_FILES=$out/spectra-files SPECTRA_FILES_SHELL_DIR=$shell PATH=$out:$PATH
unset HYPRLAND_INSTANCE_SIGNATURE
pids=()
cleanup() { for p in "${pids[@]}"; do kill "$p" 2>/dev/null || true; done; }
trap cleanup EXIT

w=$HOME/work
mkdir -p "$w"
magick -size 900x600 gradient:'#f5a97f'-'#8aadf4' -fill '#eed49f' -draw 'circle 450,250 450,170' "$w/beach.png"
printf 'secret plans\n' >"$w/plans.txt"

# The fake Hyprland and pw-dump.
hypr=$XDG_RUNTIME_DIR/hypr/fake
mkdir -p "$hypr"
mkfifo "$out/events"
socat -u PIPE:"$out/events" UNIX-LISTEN:"$hypr/.socket2.sock" &
pids+=($!)
exec 3<>"$out/events"
echo 0 >"$out/streams"
cat >"$out/pw-dump" <<SH
#!/bin/sh
if [ "\$(cat '$out/streams')" = 1 ]; then
  echo '[{"id":1,"type":"PipeWire:Interface:Node","info":{"props":{"media.class":"Video/Source","node.name":"xdph-streaming-1"}}}]'
else
  echo '[]'
fi
SH
chmod +x "$out/pw-dump"
sleep 0.3

spectra-files serve >"$out/service.log" 2>&1 &
pids+=($!)
for _ in $(seq 50); do
    spectra-files status >/dev/null 2>&1 && break
    sleep 0.1
done
assert_limited
spectra-files run 'cd ~/work' 'arrow top' >/dev/null

. "$here/../lib/xvfb.sh"
xvfb_up 1200x760x24 "$out/xvfb.log"
pids+=("$XVFB_PID")
export DISPLAY=$XVFB_DISPLAY QT_QPA_PLATFORM=xcb LIBGL_ALWAYS_SOFTWARE=1
qs -p "$shell/files-app.qml" >"$out/window.log" 2>&1 &
pids+=($!)
for _ in $(seq 100); do
    xdotool search --name '^Spectra Files$' >/dev/null 2>&1 && break
    sleep 0.1
done
sleep 2

fails=0
# What a window client of its own gets: the share state, the cursor, the
# preview's kind and whether it names an image (stdin stays open a moment:
# EOF is "gone").
view() {
    local all
    all=$({
        printf '{"type":"hello","client":"window","role":"window"}\n'
        sleep 1
    } | timeout 3 socat - UNIX-CONNECT:"$SPECTRA_SOCKET-files")
    v=$(grep '"type":"view"' <<<"$all" | tail -n 1)
    p=$(grep '"type":"preview"' <<<"$all" | tail -n 1)
    sharing=$(grep -o '"sharing":[a-z]*' <<<"$v" | cut -d: -f2)
    cursor=$(grep -o '"cursor":[0-9]*' <<<"$v" | cut -d: -f2)
    kind=$(grep -o '"kind":"[a-z]*"' <<<"$p" | head -n 1 | cut -d\" -f4)
    image=no
    grep -q '"image":"' <<<"$p" && image=yes
    echo "sharing=$sharing cursor=$cursor preview=$kind image=$image"
}
# expect <shot> <sharing> <preview kind>
expect() {
    case "$(view)" in
    "sharing=$2 "*"preview=$3 image="*) ;;
    *)
        echo "FAIL $1: $(view), wanted sharing=$2 preview=$3"
        fails=$((fails + 1))
        return
        ;;
    esac
    if [ "$2" = true ] && [[ "$(view)" == *"image=yes"* ]]; then
        echo "FAIL $1: an image path went out during the share"
        fails=$((fails + 1))
    else
        echo "OK   $1: $(view)"
    fi
}
shot() {
    sleep 1.5
    import -window root "$out/share-$1.png"
    echo "$1: share-$1.png"
}
shot 1-off
expect 1-off false image
echo 'screencast>>1,0' >&3
echo 'screencastv2>>1,monitor,DP-1' >&3
echo 1 >"$out/streams"
shot 2-on
expect 2-on true hidden
echo 'screencast>>0,0' >&3
echo 'screencastv2>>0,monitor,DP-1' >&3
shot 3-early-stop-stream-left
expect 3-early-stop true hidden
echo 0 >"$out/streams"
shot 4-stream-gone
expect 4-stream-gone false image
spectra-files run 'arrow next' >/dev/null
echo 'screencastv2>>1,window,plans' >&3
shot 5-text-on
expect 5-text-on true hidden
echo 'screencastv2>>0,window,plans' >&3
shot 6-text-off
expect 6-text-off false text
grep -E "TypeError|ReferenceError|ERROR" "$out/window.log" | grep -vE "HYPRLAND|Hyprland|GlobalShortcut|global_shortcuts" || true
[ "$fails" = 0 ] && echo "SHARE OK" || {
    echo "SHARE FAILED: $fails"
    exit 1
}
