#!/usr/bin/env bash
# The live check (153): the service, the real window and the FileChooser
# portal on a temp folder tree, inside tools/sandbox (private bus with no
# service activation, private runtime dir, temp HOME and XDG dirs, a private
# Xvfb with -nolisten unix): nothing reaches your session, files, trash,
# portal or services.
#   nix develop -c tools/files-live/run.sh <outdir> [spectra-files binary]
# 1. The window, keys typed with xdotool: j j y G p, then d y (trash), then
#    D y (delete) on the pasted copy; the tree, the trash and the tasks after.
# 2. The portal: OpenFile through gdbus on the private bus, the picker
#    window faked by SPECTRA_QS (a script that drives the pick session with
#    `spectra-files run`): a chosen file, and a cancelled pick.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
. "$here/../lib/sandbox.sh"
sandbox_reexec "$0" "$@"
. "$here/limited.sh"

out=${1:?usage: run.sh <outdir> [binary]}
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
mkdir -p "$w/docs" "$w/pics" "$XDG_DATA_HOME"
printf 'a\n' >"$w/docs/a.txt"
printf 'b\n' >"$w/docs/b.md"
printf 'notes\n' >"$w/notes.txt"
printf '{"x": 1}\n' >"$w/z.json"
cd "$w"

spectra-files serve >"$out/service.log" 2>&1 &
pids+=($!)
for _ in $(seq 50); do
    spectra-files status >/dev/null 2>&1 && break
    sleep 0.1
done
assert_limited
spectra-files run 'cd ~/work' >/dev/null

echo "== 1. the window, keys by xdotool"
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
    sleep 0.8
}
echo "list: $(ls "$w" | tr '\n' ' ')"
# docs, pics, notes.txt, z.json: j j on notes.txt, yank, G (z.json), paste.
keys j j y G p
echo "after j j y G p: $(ls "$w" | tr '\n' ' ')"
# The pasted notes_1.txt: find it, trash it (d, y).
keys slash n o t e s underscore Return d y
echo "after / notes_ d y: $(ls "$w" | tr '\n' ' ')"
echo "trash: $(ls "$XDG_DATA_HOME/Trash/files" 2>/dev/null | tr '\n' ' ')"
# z.json for good: G D y.
keys G D y
echo "after G D y: $(ls "$w" | tr '\n' ' ')"
# a new folder and a file: a new/ Enter, a new/x.txt Enter.
keys a n e w slash Return a n e w slash x period t x t Return
echo "after a new/ and a new/x.txt: $(ls "$w" | tr '\n' ' ') new: $(ls "$w/new" | tr '\n' ' ')"
echo "tasks:"
spectra-files tasks
grep -E "TypeError|ReferenceError|ERROR" "$out/window.log" | grep -vE "HYPRLAND|Hyprland|GlobalShortcut|global_shortcuts" || true

echo "== 2. the portal on the private bus"
printf '%s\n' '#!/bin/sh' \
    '# The picker window, faked: drives the pick session with the CLI, one command per line of $FAKE_KEYS.' \
    'set --; while IFS= read -r l; do set -- "$@" "$l"; done <"$FAKE_KEYS"' \
    'exec spectra-files run --session "$SPECTRA_FILES_SESSION" "$@" >>"$FAKE_LOG" 2>&1' >"$out/fake-qs"
chmod +x "$out/fake-qs"
export SPECTRA_QS=$out/fake-qs FAKE_LOG=$out/fake-qs.log FAKE_KEYS=$out/fake-keys
call() {
    gdbus call --session --timeout 20 --dest org.freedesktop.impl.portal.desktop.spectra.files \
        --object-path /org/freedesktop/portal/desktop \
        --method "org.freedesktop.impl.portal.FileChooser.$1" \
        "/org/freedesktop/portal/desktop/request/1_1/t$RANDOM" org.example.App "" "$2" "$3"
}
spectra-files portal >"$out/portal.log" 2>&1 &
pids+=($!)
sleep 1
printf '%s\n' "cd ~/work/docs" "arrow next" open >"$FAKE_KEYS"
echo "OpenFile, Enter on b.md: $(call OpenFile "Pick one" "{'multiple': <true>}")"
printf '%s\n' "cd ~/work/docs" visual_mode "arrow next" open >"$FAKE_KEYS"
echo "OpenFile, v j Enter: $(call OpenFile "Pick some" "{'multiple': <true>}")"
printf '%s\n' "cd ~/work" "arrow 1" pick_accept >"$FAKE_KEYS"
echo "OpenFile, the folder you are in (Ctrl+Enter): $(call OpenFile "Pick a folder" "{'directory': <true>}")"
printf '%s\n' quit >"$FAKE_KEYS"
echo "OpenFile, q: $(call OpenFile "Pick one" "{}")"
printf '%s\n' "cd ~/work/docs" pick_filter open >"$FAKE_KEYS"
echo "OpenFile, filters (F for Markdown, Enter): $(call OpenFile "Pick" "{'filters': <[('Text', [(uint32 0, '*.txt')]), ('Markdown', [(uint32 1, 'text/markdown')])]>}")"
echo "== 3. the real picker window (files-pick.qml), keys by xdotool"
kill "${pids[-1]}" 2>/dev/null || true
sleep 0.5
SPECTRA_QS=$(command -v qs) spectra-files portal >"$out/portal2.log" 2>&1 &
pids+=($!)
sleep 1
call OpenFile "Upload a photo" "{'multiple': <true>}" >"$out/real-pick.txt" 2>&1 &
asker=$!
pick=""
for _ in $(seq 100); do
    pick=$(xdotool search --name '^Upload a photo$' 2>/dev/null | head -n 1 || true)
    [ -n "$pick" ] && break
    sleep 0.1
done
if [ -n "$pick" ]; then
    xdotool windowfocus --sync "$pick"
    sleep 1
    keys j Return
    wait "$asker" || true
    echo "OpenFile in the real picker, j Enter: $(cat "$out/real-pick.txt")"
else
    echo "no picker window" >&2
fi
echo "status: $(spectra-files status)"
echo "picker log:"
cat "$FAKE_LOG"
echo "DONE"
