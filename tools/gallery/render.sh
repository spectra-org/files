#!/usr/bin/env bash
# Renders the files window's gallery pages to PNGs, off-screen, with fake
# data (no service): the main view and its states (153), to compare with
# docs mockup FilesApp FM1 (in the shell repo).
#   tools/gallery/render.sh <outdir> [filled|outlined|flat|all] [Page,Page]
# Pages: FilesWindow, FilesStates (previews of real files: previews.sh).
# Isolated as the shell's gallery: a private
# Xvfb (-nolisten unix, tools/lib/xvfb.sh), temporary XDG dirs, no D-Bus, no
# service (SPECTRA_SOCKET points nowhere; SPECTRA_FILES=false: the window
# never starts one, not even an installed spectra-files). GALLERY_SCALE=2
# renders at that device pixel ratio. Needs qs on PATH (nix develop).
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
repo=$(cd "$here/../.." && pwd)
out=${1:?usage: render.sh <outdir> [style|all] [pages]}
style=${2:-filled}
pages=${3:-}
qs=${QS:-$(command -v qs || true)}
[ -n "$qs" ] || {
    echo "render.sh: qs not found (run in nix develop or set QS)" >&2
    exit 1
}
# The fonts: SPECTRA_FONT_DIR, else the dev shell's link, else the kit's
# package of this flake's pin (never the system's fallback fonts).
fonts=${SPECTRA_FONT_DIR:-}
if [ -z "$fonts" ] && ls "$repo"/shell/assets/fonts/*.ttf >/dev/null 2>&1; then
    fonts=$repo/shell/assets/fonts
fi
if [ -z "$fonts" ]; then
    fonts=$(nix build --no-link --print-out-paths --inputs-from "$repo" kit#fonts 2>/dev/null) || {
        echo "render.sh: no fonts (set SPECTRA_FONT_DIR)" >&2
        exit 1
    }
fi
mkdir -p "$out"
out=$(cd "$out" && pwd)
[ "$style" = all ] && styles="filled outlined flat" || styles=$style
status=0
for s in $styles; do
    rt=$(mktemp -d "${TMPDIR:-/tmp}/files-gallery.XXXXXX")
    . "$here/../lib/xvfb.sh"
    xvfb_up 1920x1200x24 "$rt/xvfb.log" || exit 1
    xpid=$XVFB_PID
    rc=0
    log=$(env -i HOME="$rt" PATH="$PATH" LANG="${LANG:-C.UTF-8}" \
        XDG_RUNTIME_DIR="$rt" XDG_CACHE_HOME="$rt/cache" XDG_STATE_HOME="$rt/state" \
        DISPLAY="$XVFB_DISPLAY" QT_QPA_PLATFORM=xcb LIBGL_ALWAYS_SOFTWARE=1 \
        SPECTRA_SOCKET="$rt/no-service.sock" SPECTRA_FILES=false SPECTRA_FONT_DIR="$fonts" \
        GALLERY_OUT="$out" GALLERY_STYLE="$s" GALLERY_PAGES="$pages" GALLERY_TMP="$rt" \
        GALLERY_DATA="${GALLERY_DATA:-}" \
        ${GALLERY_SCALE:+QT_SCALE_FACTOR=$GALLERY_SCALE} \
        ${FONTCONFIG_FILE:+FONTCONFIG_FILE=$FONTCONFIG_FILE} \
        timeout "${GALLERY_TIMEOUT:-60}" "$qs" -p "$here/${GALLERY_ENTRY:-shell.qml}" 2>&1) || rc=$?
    [ "$rc" = 0 ] || status=$rc
    kill "$xpid" 2>/dev/null || true
    wait "$xpid" 2>/dev/null || true
    case $rt in */files-gallery.??????) rm -rf -- "$rt" ;; esac
    grep -E 'GALLERY (WROTE|FAIL)' <<<"$log" | sed 's/.*GALLERY/GALLERY/' || true
    problems=$(grep -E "GALLERY FAIL|ERROR|WARN|TypeError|ReferenceError" <<<"$log" |
        grep -vE "HYPRLAND_INSTANCE_SIGNATURE|DBus|wl_display|global_shortcuts|GlobalShortcut|Socket error|no-service.sock" || true)
    if [ -n "$problems" ]; then
        echo "$problems" >&2
        status=1
    fi
done
exit "$status"
