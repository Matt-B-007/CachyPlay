#!/bin/sh
# SPDX-License-Identifier: GPL-3.0-or-later
# Render CachyPlay's images with Blender (4.0 or newer) into assets/renders/out/. They're committed,
# so building CachyPlay never needs Blender; run this after changing a scene or the accent colour
# in Colors.qml (a test fails until you do).
#   sh assets/renders/render.sh            everything
#   sh assets/renders/render.sh hero about only those scenes (cover, hero, about, empty)
set -eu
here=$(cd "$(dirname "$0")" && pwd)
out="$here/out"
mkdir -p "$out"
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
scenes=${*:-cover hero about empty}
want() { case " $scenes " in *" $1 "*) return 0 ;; esac; return 1; }
# ImageMagick 7 is `magick`; `convert` is its old name (and warns on Arch).
if command -v magick >/dev/null 2>&1; then im=magick; else im=convert; fi
# Blender exits with 0 even when a scene's script fails, unless told otherwise: then the log is
# shown and the render stops, instead of leaving an old or half-made image looking fine.
b() {
    s=$1
    shift
    if ! blender -b -noaudio --python-exit-code 1 --python "$here/$s.py" -- "$@" >"$tmp/blender.log" 2>&1; then
        tail -n 40 "$tmp/blender.log" >&2
        printf 'render.sh: the %s scene failed (Blender log above)\n' "$s" >&2
        exit 1
    fi
}
for theme in dark light; do
    if want cover; then
        # Covers: six arrangements; a game without art gets one by its ID. Rendered at twice the
        # size they're shown and scaled down, which also smooths the render's grain.
        for seed in 0 1 2 3 4 5; do
            b cover --theme "$theme" --seed "$seed" --out "$tmp/cover.png"
            $im "$tmp/cover.png" -resize 300x450 -quality 84 "$out/cover-$theme-$seed.jpg"
        done
    fi
    if want hero; then
        b hero --theme "$theme" --out "$tmp/hero.png"
        $im "$tmp/hero.png" -quality 84 "$out/hero-$theme.jpg"
    fi
    if want about; then
        b about --theme "$theme" --out "$tmp/about.png"
        $im "$tmp/about.png" -quality 84 "$out/about-$theme.jpg"
    fi
    if want empty; then
        b empty --theme "$theme" --out "$tmp/empty.png"
        cp "$tmp/empty.png" "$out/empty-$theme.png"
    fi
done
# What these images were made with: the window's test compares the accent with Colors.qml.
accent() { grep 'property color accent:' "$here/../../crates/cachyplay-gui/qml/Colors.qml" | grep -o '#[0-9A-Fa-f]\{6\}' | sed -n "${1}p"; }
version=$(blender -b --version 2>/dev/null | head -n 1 | sed 's/^Blender //')
cat >"$out/renders.json" <<JSON
{
  "accent_dark": "$(accent 1)",
  "accent_light": "$(accent 2)",
  "blender": "$version",
  "rendered": "$(date -u +%Y-%m-%dT%H:%M:%SZ)"
}
JSON
ls -la "$out"
