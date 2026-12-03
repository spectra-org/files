#!/usr/bin/env bash
# The apps of dnd.sh on the nested Hyprland: with DND_PORTAL=1 the document
# portal first (a desktop has one: Qt then sends files through it), Files'
# window and the three targets. One user namespace with this user's own uid
# and kept capabilities, so the portal can mount its FUSE and open its
# callers' /proc/<pid>/root.
#   apps.sh <out> <files shell dir> <home file to offer>
set -u
out=$1 shell=$2 offer=$3
here=$(cd "$(dirname "$0")" && pwd)
if [ "${DND_PORTAL:-1}" = 1 ]; then
    "$DND_XDP/xdg-permission-store" --replace >"$out/permission-store.log" 2>&1 &
    "$DND_XDP/xdg-document-portal" --replace --verbose >"$out/document-portal.log" 2>&1 &
    sleep 1.5
fi
export QT_QPA_PLATFORM=wayland QT_LOGGING_RULES="qt.qpa.wayland.*=true;qt.qpa.portalfiletransfer=true"
qs -p "$shell/files-app.qml" >"$out/window.log" 2>&1 &
sleep 3
GDK_BACKEND=wayland python3 "$here/gtk4.py" "$out/gtk4.log" "$offer" >"$out/gtk4.out" 2>&1 &
GDK_BACKEND=wayland python3 "$here/gtk3.py" "$out/gtk3.log" >"$out/gtk3.out" 2>&1 &
QT_LOGGING_RULES= qs -p "$here/qt/shell.qml" >"$out/qt.log" 2>&1 &
wait
