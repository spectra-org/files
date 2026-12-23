#!/usr/bin/env bash
# The system clipboard on a real compositor (F3): a Hyprland nested in a
# headless labwc, inside tools/sandbox and the shell's device jail (as dnd.sh;
# the nested-Hyprland rules of AGENTS.md). wl-copy and wl-paste run only
# against that nested compositor, never yours. No window: the commands go
# through `spectra-files run`. Prints CLIPBOARD OK, or CLIPBOARD FAIL lines.
#   nix develop -c tools/files-live/clipboard.sh <outdir> [spectra-files binary]
# Covers: Ctrl+C's types (what Nautilus and Dolphin read), a picture, text,
# files and a cut put there by another app and pasted by `paste`.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
repo=$(cd "$here/../.." && pwd)
shellrepo=${DND_SHELL:-$(cd "$repo/.." && pwd)/shell}
[ -f "$shellrepo/tools/demo/stage.sh" ] || {
    echo "clipboard: no spectra-org/shell checkout at $shellrepo (tools/workspace clone, or DND_SHELL)" >&2
    exit 1
}
if [ "${SPECTRA_SANDBOX:-}" != 1 ]; then
    DND_HYPRLAND=$(readlink -f "${DND_HYPRLAND:-$(command -v Hyprland)}")
    out=${1:?usage: clipboard.sh <outdir> [binary]}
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
    animations = { enabled = false },
    cursor = { no_hardware_cursors = 1 },
})
X
hypr_up "$rt" "$DND_HYPRLAND" "$rt/hyprland.lua"
export WAYLAND_DISPLAY=$HYPR_WL

w=$HOME/work
mkdir -p "$w/docs" "$w/dest"
printf 'a\n' >"$w/docs/a.txt"
printf 'b\n' >"$w/docs/b.txt"
cp "$bin" "$out/spectra-files"
export SPECTRA_FILES=$out/spectra-files PATH=$out:$PATH
spectra-files serve >"$out/service.log" 2>&1 &
pids+=($!)
for _ in $(seq 50); do
    spectra-files status >/dev/null 2>&1 && break
    sleep 0.1
done
assert_limited
fails=0
ok() { echo "ok   $1"; }
bad() {
    echo "CLIPBOARD FAIL $1"
    fails=$((fails + 1))
}
run() { spectra-files run "$@" >/dev/null; }
newest() { ls -1t "$w/dest" | head -n 1; }
sleep 0.5

# Ctrl+C: the types other apps read (a real client reads them back).
run 'cd ~/work/docs' 'yank --clipboard'
sleep 0.8
types=$(wl-paste -l)
for t in x-special/gnome-copied-files text/uri-list 'text/plain;charset=utf-8'; do
    grep -qxF "$t" <<<"$types" && ok "offers $t" || bad "no $t in: $(tr '\n' ' ' <<<"$types")"
done
[ "$(wl-paste -t x-special/gnome-copied-files)" = "copy
file://$w/docs/a.txt" ] && ok "gnome-copied-files names a.txt as a copy" || bad "gnome-copied-files: $(wl-paste -t x-special/gnome-copied-files)"

# Ctrl+V of what Files itself copied.
run 'cd ~/work/dest' paste
sleep 1
[ -f "$w/dest/a.txt" ] && ok "Files' own copy pasted" || bad "no a.txt in dest"

# A picture from another app (a screenshot tool): png and jpeg, png wins.
printf '\x89PNG\r\n\x1a\nfake' | wl-copy -t image/png
sleep 0.3
run paste
sleep 1
f=$(newest)
case "$f" in
"Pasted image "*.png) [ "$(head -c 4 "$w/dest/$f" | tail -c 3)" = PNG ] && ok "a picture became $f" || bad "$f is not the picture" ;;
*) bad "no pasted image, newest: $f" ;;
esac

# Text only.
printf 'hello clipboard' | wl-copy
sleep 0.3
run paste
sleep 1
f=$(newest)
case "$f" in
"Pasted text "*.txt) [ "$(cat "$w/dest/$f")" = "hello clipboard" ] && ok "text became $f" || bad "$f: $(cat "$w/dest/$f")" ;;
*) bad "no pasted text, newest: $f" ;;
esac

# Files and a cut from another file manager (Nautilus' format).
printf 'cut\nfile://%s/docs/b.txt' "$w" | wl-copy -t x-special/gnome-copied-files
sleep 0.3
run paste
sleep 1
if [ -f "$w/dest/b.txt" ] && [ ! -e "$w/docs/b.txt" ]; then ok "a cut from another app moved b.txt"; else bad "b.txt not moved"; fi
[ -z "$(wl-paste -l 2>/dev/null)" ] && ok "the clipboard is empty after a cut" || bad "clipboard still holds: $(wl-paste -l | tr '\n' ' ')"

# Nothing to paste (and nothing yanked): a notice, no new file.
n=$(ls "$w/dest" | wc -l)
run unyank paste
sleep 1
[ "$(ls "$w/dest" | wc -l)" = "$n" ] && ok "an empty clipboard pastes nothing" || bad "a file appeared"
[ "$fails" = 0 ] && echo "CLIPBOARD OK" || exit 1
