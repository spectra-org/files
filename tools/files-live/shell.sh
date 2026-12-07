#!/usr/bin/env bash
# The phase 2 live check (153): shell commands, a bulk rename, the trash
# view, with the service and the real window on a temp folder tree inside
# tools/sandbox (private bus, runtime dir, temp HOME and XDG dirs, a private
# Xvfb with -nolisten unix). The terminal and $EDITOR are fake scripts in
# the output dir: nothing opens for real, every command runs in the temp
# tree. Keys typed with xdotool; each step checked on disk or with the CLI.
# Prints SHELL OK, or SHELL FAIL lines.
#   nix develop -c tools/files-live/shell.sh <outdir> [spectra-files binary]
# 1. `;` echo … > out.txt (a task; its output in `spectra-files tasks`).
# 2. `:` touch blocked.txt (in the fake terminal).
# 3. `r` on two selected files: the fake editor renames one, `y` confirms.
# 4. A file trashed, `g t` lists it, `trash_restore` puts it back.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
. "$here/../lib/sandbox.sh"
sandbox_reexec "$0" "$@"
. "$here/limited.sh"

out=${1:?usage: shell.sh <outdir> [binary]}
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
    echo "SHELL FAIL $1"
    fails=$((fails + 1))
}

# The fake terminal runs its command and notes it; the fake editor
# renames a.txt to alpha.txt in the list it is given.
printf '%s\n' '#!/bin/sh' 'echo "$*" >>"$FAKE_DIR/terminal.log"' 'exec "$@"' >"$out/fake-term"
printf '%s\n' '#!/bin/sh' 'echo "$*" >>"$FAKE_DIR/editor.log"' 'sed -i "s/^a\.txt\$/alpha.txt/" "$1"' >"$out/fake-editor"
chmod +x "$out/fake-term" "$out/fake-editor"
printf 'terminal = ["%s"]\n' "$out/fake-term" >"$out/files.toml"
export FAKE_DIR=$out EDITOR=$out/fake-editor SPECTRA_FILES_CONFIG=$out/files.toml
SHELL=$(command -v bash)
export SHELL

w=$HOME/work
mkdir -p "$w/docs" "$XDG_DATA_HOME"
printf 'a\n' >"$w/docs/a.txt"
printf 'b\n' >"$w/docs/b.md"
printf 'old\n' >"$w/old.txt"
cd "$w"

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

echo "== 1. ; a command as a task"
keys semicolon
typed 'echo shell-said-hi; echo %h > out.txt'
keys Return
sleep 1
if grep -q "$w/docs" "$w/out.txt" 2>/dev/null; then ok "; wrote out.txt: $(cat "$w/out.txt")"; else fail "; out.txt: $(cat "$w/out.txt" 2>&1)"; fi
if spectra-files tasks | grep -q shell-said-hi; then ok "its output in the task list"; else fail "no output in tasks: $(spectra-files tasks)"; fi

echo "== 2. : blocking, in the terminal"
keys colon
typed 'touch blocked.txt'
keys Return
sleep 1
if [ -f "$w/blocked.txt" ] && grep -q 'touch blocked.txt' "$out/terminal.log"; then ok ": ran in the terminal: $(cat "$out/terminal.log")"; else fail ": $(ls "$w") / $(cat "$out/terminal.log" 2>&1)"; fi

echo "== 3. r on several: the editor, then y"
spectra-files run 'cd ~/work/docs' 'toggle_all --state=on' >/dev/null
sleep 0.5
keys r
sleep 1.5
keys y
sleep 0.5
if [ -f "$w/docs/alpha.txt" ] && [ ! -e "$w/docs/a.txt" ] && [ -f "$w/docs/b.md" ]; then ok "renamed: $(ls "$w/docs" | tr '\n' ' ')"; else fail "rename: $(ls "$w/docs" | tr '\n' ' ') editor: $(cat "$out/editor.log" 2>&1)"; fi

echo "== 4. the trash view: g t, restore"
spectra-files run 'escape' 'cd ~/work' "reveal $w/old.txt" 'remove --force' >/dev/null
sleep 1
[ ! -e "$w/old.txt" ] && ok "trashed" || fail "not trashed"
keys g t
got=$(spectra-files run --rows noop)
if [[ $got == "trash: ["* ]] && [[ $got == *old.txt* ]]; then ok "g t lists it: $(head -1 <<<"$got")"; else fail "g t: $got"; fi
# The service is limited to the sandbox's folders (no host drive's trash
# is listed); still, the cursor goes to old.txt by its row and is checked
# to be there before anything is restored.
i=$(tail -n +2 <<<"$got" | awk '$1 == "old.txt" { print NR; exit }')
here_now=$(spectra-files run 'arrow top' "arrow $((i - 1))" --rows noop)
if [[ $here_now == "trash: [$i/"* ]]; then
    spectra-files run 'trash_restore' >/dev/null
else
    fail "the cursor is not on old.txt: $here_now"
fi
sleep 0.5
if [ -f "$w/old.txt" ] && [ -z "$(ls "$XDG_DATA_HOME/Trash/files")" ]; then ok "restored"; else fail "restore: $(ls "$w") / $(ls "$XDG_DATA_HOME/Trash/files")"; fi

grep -E "TypeError|ReferenceError|ERROR" "$out/window.log" | grep -vE "HYPRLAND|Hyprland|GlobalShortcut|global_shortcuts" && fails=$((fails + 1)) || true
[ "$fails" = 0 ] && echo "SHELL OK" || echo "SHELL FAILED $fails"
[ "$fails" = 0 ]
