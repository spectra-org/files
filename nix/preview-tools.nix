# The preview tools (153): video frames, PDF pages, archives, SVG,
# HEIC/AVIF/JXL. The package's `previewTools` puts them on PATH; the dev
# shell and the test check have them for the preview tests.
pkgs:
with pkgs; [
    ffmpeg-headless
    poppler-utils
    _7zz
    resvg
    imagemagick
]
