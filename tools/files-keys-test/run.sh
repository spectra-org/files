#!/usr/bin/env bash
# Runs the files window's key tests in qs, off-screen and isolated (no
# Wayland, D-Bus or service): yazi's notation, sequences and the which
# list, the cursor and selection moving at once, the input line's vi
# editing, and that the window runs every command the table gives it
# (keymap.json, written by the Rust parity test).
# nix develop -c tools/files-keys-test/run.sh
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
qs=${QS:-$(command -v qs || true)}
[ -n "$qs" ] || {
    echo "run.sh: qs not found (run in nix develop or set QS)" >&2
    exit 1
}
rt=$(mktemp -d "${TMPDIR:-/tmp}/spectra-files-keys.XXXXXX")
trap 'rm -r "$rt"' EXIT
mkdir -p "$rt/cfg"
cp "$here/shell.qml" "$here/keymap.json" "$rt/cfg/"
cp -rL "$here/../../shell" "$rt/cfg/shell"
chmod -R u+w "$rt/cfg"
log=$(env -i HOME="$rt" PATH="$PATH" XDG_RUNTIME_DIR="$rt" SPECTRA_SOCKET="$rt/none" QT_QPA_PLATFORM=offscreen \
    timeout 30 "$qs" -p "$rt/cfg/shell.qml" 2>&1) || true
grep -E "KEYS|ERROR|TypeError|ReferenceError|SyntaxError" <<<"$log" | sed 's/.*KEYS/KEYS/'
grep -q "KEYS OK" <<<"$log"
