#!/bin/sh
# SPDX-License-Identifier: GPL-3.0-or-later
# Render CachyPlay's images with Blender (4.0 or newer) into assets/renders/out/. They're committed,
# so building CachyPlay never needs Blender; run this only after changing a scene.
#   sh assets/renders/render.sh
set -eu
here=$(cd "$(dirname "$0")" && pwd)
out="$here/out"
mkdir -p "$out"
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
b() { s=$1; shift; blender -b -noaudio --python "$here/$s.py" -- "$@" >/dev/null 2>&1; }
for theme in dark light; do
    # Covers: six arrangements; a game without art gets one by its ID. Rendered at twice the size
    # they're shown and scaled down, which also smooths the render's grain.
    for seed in 0 1 2 3 4 5; do
        b cover --theme "$theme" --seed "$seed" --out "$tmp/cover.png"
        convert "$tmp/cover.png" -resize 300x450 -quality 84 "$out/cover-$theme-$seed.jpg"
    done
    b hero --theme "$theme" --out "$tmp/hero.png"
    convert "$tmp/hero.png" -quality 82 "$out/hero-$theme.jpg"
    b about --theme "$theme" --out "$tmp/about.png"
    convert "$tmp/about.png" -resize 1200x240 -quality 84 "$out/about-$theme.jpg"
    b empty --theme "$theme" --out "$tmp/empty.png"
    convert "$tmp/empty.png" -resize 240x160 "$out/empty-$theme.png"
done
ls -la "$out"
