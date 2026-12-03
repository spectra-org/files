#!/usr/bin/env bash
# Drag and drop with other apps on a real compositor: Files' window and
# three targets (GTK4 as Nautilus, GTK3 as Firefox, Qt) on a Hyprland nested
# in a headless labwc, inside tools/sandbox and the shell's device jail
# (spectra-org/shell: tools/demo/stage.sh; the nested-Hyprland rules of
# AGENTS.md), with the document portal on the private bus (DND_PORTAL=0: none).
# A virtual pointer (wlr-virtual-pointer) drags. Prints DND OK, or DND FAIL lines.
#   nix develop -c tools/files-live/dnd.sh <outdir> [spectra-files binary]
# Needs the shell checkout beside this one (tools/workspace clone) and
# Hyprland 0.57 or newer (DND_HYPRLAND, else the one on PATH).
# Covers: a row dragged out by its name and by the space beside it, the
# selection (two files), a file dragged in from GTK onto a folder (a copy).
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
repo=$(cd "$here/../.." && pwd)
shellrepo=${DND_SHELL:-$(cd "$repo/.." && pwd)/shell}
[ -f "$shellrepo/tools/demo/stage.sh" ] || {
    echo "dnd: no spectra-org/shell checkout at $shellrepo (tools/workspace clone, or DND_SHELL)" >&2
    exit 1
}
if [ "${SPECTRA_SANDBOX:-}" != 1 ]; then
    # Found and built before the sandbox (it drops the profiles from PATH, and the network).
    DND_HYPRLAND=$(readlink -f "${DND_HYPRLAND:-$(command -v Hyprland)}")
    out=${1:?usage: dnd.sh <outdir> [binary]}
    mkdir -p "$out"
    nix-build "$here/dnd/env.nix" --arg flake "$repo" -o "$out/env" >/dev/null
    DND_ENV=$(readlink -f "$out/env")
    export DND_HYPRLAND DND_ENV
fi
. "$shellrepo/tools/lib/sandbox.sh"
sandbox_reexec "$0" "$@"
. "$here/limited.sh"
[ "${DND_IN_ENV:-}" = 1 ] || exec env DND_IN_ENV=1 "$DND_ENV/bin/dnd-env" "$0" "$@"
node=
for n in /dev/dri/renderD*; do [ -e "$n" ] && node=$n && break; done
. "$shellrepo/tools/demo/stage.sh"
jail_reexec "$node" "$(readlink -f "$0")" "$@"

out=$1
bin=${2:-${CARGO_TARGET_DIR:-$repo/target}/debug/spectra-files}
rt=$XDG_RUNTIME_DIR
pids=()
cleanup() {
    cp "$rt"/*.log "$out/" 2>/dev/null || true
    for p in "${pids[@]}"; do kill "$p" 2>/dev/null || true; done
}
trap cleanup EXIT

host_up "$rt" "$node"
cat >"$rt/hyprland.lua" <<'X'
hl.monitor({ output = "WAYLAND-1", mode = "1920x1080", position = "0x0", scale = "1" })
hl.config({
    xwayland = { enabled = false },
    ecosystem = { no_update_news = true, no_donation_nag = true },
    misc = { disable_hyprland_logo = true, disable_splash_rendering = true, force_default_wallpaper = 0 },
    general = { gaps_in = 0, gaps_out = 0, border_size = 0 },
    decoration = { rounding = 0, shadow = { enabled = false } },
    animations = { enabled = false },
    cursor = { no_hardware_cursors = 1 },
})
hl.window_rule({ match = { class = "spectra-files" }, float = true, move = "0 0" })
hl.window_rule({ match = { class = "org.spectra.dndtarget" }, float = true, size = "700 500", move = "1220 0" })
hl.window_rule({ match = { title = "gtk3target" }, float = true, size = "700 300", move = "1220 540" })
hl.window_rule({ match = { title = "qttarget" }, float = true, size = "1200 300", move = "0 760" })
X
hypr_up "$rt" "$DND_HYPRLAND" "$rt/hyprland.lua"
export WAYLAND_DISPLAY=$HYPR_WL

mkfifo "$rt/ptr"
python3 "$here/dnd/pointer.py" "$rt/ptr" "$DND_VPTR_XML" 1920 1080 2>"$out/pointer.log" &
pids+=($!)
exec 7<>"$rt/ptr"
p() {
    echo "$*" >&7
    sleep "${PSLEEP:-0.15}"
}
# A drag as a hand does it: press, a short move, out, release.
drag() {
    p move "$1" "$2"
    PSLEEP=0.05 p press
    PSLEEP=0.05 p glide $(($1 + 15)) "$2" 60
    PSLEEP=0.05 p glide "$3" "$4" 400
    sleep 0.4
    p release
    sleep 1.2
}

w=$HOME/work
mkdir -p "$w/alpha" "$w/beta" "$w/docs"
for f in c d e f; do printf '%s\n' "$f" >"$w/$f.txt"; done
printf 'from gtk\n' >"$HOME/gtk-file.txt"
cp "$bin" "$out/spectra-files"
export SPECTRA_FILES=$out/spectra-files SPECTRA_FILES_SHELL_DIR=$repo/shell PATH=$out:$PATH
spectra-files serve >"$out/service.log" 2>&1 &
pids+=($!)
for _ in $(seq 50); do
    spectra-files status >/dev/null 2>&1 && break
    sleep 0.1
done
assert_limited
spectra-files run 'cd ~/work' >/dev/null
unshare --user --map-user="$(id -u)" --map-group="$(id -g)" --mount --keep-caps -- \
    bash "$here/dnd/apps.sh" "$out" "$repo/shell" "$HOME/gtk-file.txt" &
pids+=($!)
sleep 8
hyprctl -i "$HYPR_SIG" -j clients >"$out/clients.json"
grim "$out/0-start.png" || true
geo() { python3 -c 'import json,sys; c=[c for c in json.load(open(sys.argv[1])) if c[sys.argv[2]]==sys.argv[3]][0]; print(*c["at"], *c["size"])' "$out/clients.json" "$1" "$2"; }
read -r fx fy fw _ < <(geo class spectra-files)
read -r gx gy gw gh < <(geo class org.spectra.dndtarget)
read -r tx ty tw th < <(geo title gtk3target)
read -r qx qy qw qh < <(geo title qttarget)
# FM1's layout (FilesLook): header 48, pad 16, gap 12, card pad 8, rows 32, ratio 1:4:3.
unit=$(((fw - 56) / 8))
cx=$((fx + 16 + unit + 12 + 40))
row() { echo $((fy + 48 + 8 + 32 * $1 + 16)); }
fails=0
want() {
    if grep -qF -- "$3" "$2" 2>/dev/null; then
        echo "ok   $1"
    else
        echo "DND FAIL $1: no '$3' in $(basename "$2")"
        fails=$((fails + 1))
    fi
}
# Rows: alpha beta docs c d e f.
drag "$cx" "$(row 3)" $((gx + gw / 4)) $((gy + gh / 2))
want "c.txt by its name to GTK4" "$out/gtk4.log" "uris: file://$w/c.txt"
drag $((cx + 250)) "$(row 4)" $((tx + tw / 2)) $((ty + th / 2))
want "d.txt from beside its name to GTK3" "$out/gtk3.log" "uris: file://$w/d.txt"
spectra-files run 'arrow 5' >/dev/null
spectra-files run toggle >/dev/null
spectra-files run 'arrow 1' >/dev/null
spectra-files run toggle >/dev/null
sleep 0.8
drag $((cx + 100)) "$(row 6)" $((qx + qw / 2)) $((qy + qh / 2))
grim "$out/1-dropped.png" || true
want "the selection (e.txt, f.txt) to Qt" "$out/qt.log" "urls: [file://$w/e.txt,file://$w/f.txt]"
drag $((gx + 3 * gw / 4)) $((gy + gh / 2)) "$cx" "$(row 0)"
if [ -f "$w/alpha/gtk-file.txt" ] && [ -f "$HOME/gtk-file.txt" ]; then
    echo "ok   a GTK4 file dropped on alpha (a copy)"
else
    echo "DND FAIL drop in: alpha: $(ls "$w/alpha" | tr '\n' ' ')"
    fails=$((fails + 1))
fi
[ "$fails" = 0 ] && echo "DND OK" || exit 1
