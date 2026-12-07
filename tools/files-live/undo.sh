#!/usr/bin/env bash
# The undo live check (153 undo): six operations on a temp tree, then `u`
# through all of them and Ctrl+r through some, typed in the real window,
# the whole tree compared after every step; then an undo refused because a
# copy was written to since. Inside tools/sandbox (private bus, runtime
# dir, temp HOME and XDG dirs, a private Xvfb with -nolisten unix); the
# service is limited to the sandbox's folders; $EDITOR is a fake script.
# Prints UNDO OK, or UNDO FAIL lines.
#   nix develop -c tools/files-live/undo.sh <outdir> [spectra-files binary]
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
. "$here/../lib/sandbox.sh"
sandbox_reexec "$0" "$@"
. "$here/limited.sh"

out=${1:?usage: undo.sh <outdir> [binary]}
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
    echo "UNDO FAIL $1"
    fails=$((fails + 1))
}

# The fake editor renames a2.txt to alpha.txt in the bulk list.
printf '%s\n' '#!/bin/sh' 'sed -i "s/^a2\.txt\$/alpha.txt/" "$1"' >"$out/fake-editor"
printf '%s\n' '#!/bin/sh' 'exec "$@"' >"$out/fake-term"
chmod +x "$out/fake-editor" "$out/fake-term"
printf 'terminal = ["%s"]\n' "$out/fake-term" >"$out/files.toml"
export EDITOR=$out/fake-editor SPECTRA_FILES_CONFIG=$out/files.toml

w=$HOME/work
mkdir -p "$w/docs" "$XDG_DATA_HOME"
printf 'a\n' >"$w/docs/a.txt"
printf 'b\n' >"$w/docs/b.md"
printf 'old\n' >"$w/old.txt"

# The tree: every path under work with a file's text.
tree() {
    (cd "$w" && find . -mindepth 1 | LC_ALL=C sort | while read -r p; do
        if [ -L "$p" ]; then
            echo "$p -> $(readlink "$p")"
        elif [ -d "$p" ]; then
            echo "$p/"
        else
            echo "$p: $(cat "$p")"
        fi
    done | tr '\n' ' ')
}

spectra-files serve >"$out/service.log" 2>&1 &
pids+=($!)
for _ in $(seq 50); do
    spectra-files status >/dev/null 2>&1 && break
    sleep 0.1
done
assert_limited
spectra-files run 'cd ~/work' 'arrow top' >/dev/null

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
    sleep 1
}
typed() {
    xdotool type --delay 40 "$1"
    sleep 0.3
}
# The input the service asked the window for: cleared, then typed.
answer() {
    sleep 0.5
    keys ctrl+u
    typed "$1"
    keys Return
}

declare -a S
S[0]=$(tree)
step() { # n what
    S[$1]=$(tree)
    if [ "${S[$1]}" != "${S[$(($1 - 1))]}" ]; then ok "$2: ${S[$1]}"; else fail "$2 changed nothing: ${S[$1]}"; fi
}

echo "== six operations"
spectra-files run 'cd ~/work/docs' 'arrow top' 'rename' >/dev/null
answer a2.txt
step 1 "rename a.txt → a2.txt"
spectra-files run "reveal $w/docs/b.md" 'yank --cut' 'cd ~/work' 'paste' >/dev/null
sleep 1
step 2 "move b.md up"
spectra-files run "reveal $w/old.txt" 'yank' 'cd ~/work/docs' 'paste' >/dev/null
sleep 1
step 3 "copy old.txt into docs"
spectra-files run 'cd ~/work' "reveal $w/old.txt" 'remove --force' >/dev/null
sleep 1
step 4 "trash old.txt"
spectra-files run 'create' >/dev/null
answer new.txt
step 5 "create new.txt"
spectra-files run 'cd ~/work/docs' 'toggle_all --state=on' 'rename' >/dev/null
sleep 1.5
keys y
step 6 "bulk rename a2.txt → alpha.txt"
spectra-files run 'escape' 'cd ~/work' >/dev/null

echo "== u six times"
for i in 5 4 3 2 1 0; do
    keys u
    sleep 0.5
    now=$(tree)
    if [ "$now" = "${S[$i]}" ]; then ok "u → state $i"; else fail "u → state $i: $now (want ${S[$i]})"; fi
done
keys u
[ "$(tree)" = "${S[0]}" ] && ok "u at the oldest change does nothing" || fail "u past the start: $(tree)"
if spectra-files tasks | grep -q "Undo rename of a.txt → a2.txt"; then ok "the undos are tasks"; else fail "no undo task: $(spectra-files tasks)"; fi

echo "== Ctrl+r three times"
for i in 1 2 3; do
    keys ctrl+r
    sleep 0.5
    now=$(tree)
    if [ "$now" = "${S[$i]}" ]; then ok "Ctrl+r → state $i"; else fail "Ctrl+r → state $i: $now (want ${S[$i]})"; fi
done

echo "== a changed copy is not trashed"
printf 'mine\n' >"$w/docs/old.txt"
keys u
sleep 0.5
if [ -f "$w/docs/old.txt" ] && [ "$(cat "$w/docs/old.txt")" = mine ]; then ok "refused: the copy stays"; else fail "the copy: $(tree)"; fi
if spectra-files tasks | grep -i "undo copy of old.txt" | grep -qi "fail"; then ok "the task says it failed"; else fail "tasks: $(spectra-files tasks)"; fi
# The older operations stay undoable.
keys u
sleep 0.5
if [ ! -e "$w/b.md" ] && [ -f "$w/docs/b.md" ]; then ok "u goes on with the move"; else fail "after the refusal: $(tree)"; fi

grep -E "REFUSED" "$out/service.log" && fail "the guard refused a write" || true
grep -E "TypeError|ReferenceError|ERROR" "$out/window.log" | grep -vE "HYPRLAND|Hyprland|GlobalShortcut|global_shortcuts" && fails=$((fails + 1)) || true
[ "$fails" = 0 ] && echo "UNDO OK" || echo "UNDO FAILED $fails"
[ "$fails" = 0 ]
