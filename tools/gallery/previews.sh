#!/usr/bin/env bash
# Renders the preview column for every preview type (153) from real files:
# makes samples with the preview tools in a temp dir, runs `spectra-files
# preview` on each (the service's own code), and draws FilesPreview with
# the result, one PNG per type (FilesPreview-<type>-<style>.png).
#   tools/gallery/previews.sh <outdir> [style]
# Needs the dev shell (qs, ffmpeg, poppler, 7zz, resvg, magick, exiftool)
# and a built spectra-files (SPECTRA_FILES, else cargo's target dir).
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
out=${1:?usage: previews.sh <outdir> [style]}
style=${2:-filled}
bin=${SPECTRA_FILES:-${CARGO_TARGET_DIR:-$here/../../target}/debug/spectra-files}
[ -x "$bin" ] || {
    echo "previews.sh: no spectra-files at $bin (cargo build, or set SPECTRA_FILES)" >&2
    exit 1
}
mkdir -p "$out"
out=$(cd "$out" && pwd)
work=$(mktemp -d "${TMPDIR:-/tmp}/files-previews.XXXXXX")
trap 'case $work in */files-previews.??????) rm -rf -- "$work" ;; esac' EXIT
d=$work/samples
mkdir -p "$d/pics" "$d/in/src" "$d/in/docs"
cd "$d"

cat >main.rs <<'RS'
//! A tiny server: answers every line with its length.
use std::io::{BufRead, Write};

/// How many bytes a reply may have.
const MAX: usize = 4096;

fn main() -> std::io::Result<()> {
    let stdin = std::io::stdin();
    let mut out = std::io::stdout();
    for line in stdin.lock().lines() {
        let line = line?;
        let n = line.len().min(MAX);
        writeln!(out, "{n} bytes: {:?}", &line[..n])?;
    }
    Ok(())
}
RS
magick -size 1200x800 gradient:'#f5a97f'-'#8aadf4' -fill '#eed49f' -draw 'circle 600,330 600,230' photo.jpg
exiftool -q -overwrite_original -Make=Fujifilm -Model=X100V -FNumber=2.8 -ISO=400 \
    -ExposureTime=1/250 -FocalLength=23 -DateTimeOriginal='2026:07:14 19:42:10' photo.jpg
ffmpeg -v error -f lavfi -i testsrc2=size=1280x720:rate=25 -f lavfi -i sine=frequency=440 \
    -t 12 -pix_fmt yuv420p -c:a aac -shortest clip.mp4
ffmpeg -v error -f lavfi -i sine=frequency=330 -t 95 song.flac
magick -size 595x842 xc:'#eff1f5' -fill '#8aadf4' -draw 'rectangle 60,80 535,160' \
    -fill '#a6da95' -draw 'rectangle 60,200 380,230' -fill '#c6a0f6' -draw 'rectangle 60,260 480,290' map.pdf
printf 'fn a() {}\n' >in/src/lib.rs
printf '# Notes\n' >in/docs/notes.md
head -c 20000 /dev/zero >in/docs/blank.img
(cd in && 7zz a -bd -bso0 ../project.zip ./*)
cat >logo.svg <<'SVG'
<svg xmlns="http://www.w3.org/2000/svg" width="240" height="160"><rect width="240" height="160" rx="24" fill="#8aadf4"/><circle cx="120" cy="80" r="46" fill="#eed49f"/><path d="M40 140 L120 60 L200 140 Z" fill="#a6da95" opacity="0.8"/></svg>
SVG
magick -size 800x600 -seed 7 plasma:'#c6a0f6'-'#8bd5ca' -blur 0x2 pic.heic
magick -size 800x600 -seed 3 plasma:'#f5a97f'-'#ed8796' -blur 0x2 pic.avif
cp "$here/../../shell/assets/fonts/Inter.ttf" Inter.ttf 2>/dev/null ||
    cp "${SPECTRA_FONT_DIR:?no fonts}/Inter.ttf" Inter.ttf
head -c 3000 /dev/urandom >firmware.bin

# type  file  row kind
list="code main.rs code
image photo.jpg image
video clip.mp4 video
audio song.flac audio
pdf map.pdf pdf
archive project.zip archive
svg logo.svg image
heic pic.heic image
avif pic.avif image
font Inter.ttf font
card firmware.bin file"
data=$work/previews.json
{
    echo "["
    first=1
    while read -r type file kind; do
        [ $first = 1 ] || echo ","
        first=0
        size=$(stat -c %s "$file")
        mtime=$(stat -c %Y "$file")
        printf '{"type":"%s","row":{"n":"%s","k":"%s","s":%s,"m":%s},"preview":' "$type" "$file" "$kind" "$size" "$mtime"
        "$bin" preview "$d/$file" "$d/pics"
        printf '}'
    done <<<"$list"
    echo "]"
} >"$data"
GALLERY_ENTRY=previews.qml GALLERY_DATA=$data "$here/render.sh" "$out" "$style"
