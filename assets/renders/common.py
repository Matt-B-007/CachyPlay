# SPDX-License-Identifier: GPL-3.0-or-later
"""Shared look for CachyPlay's rendered images: dark anodised metal and smoked glass, lit by one
warm light in CachyPlay's accent orange. The orange is read from the window's own Colors.qml for
each theme (no second copy here), so a colour change there carries into the renders. Run through
Blender (see render.sh); every scene takes `--theme dark|light` and `--out <file>` after `--`."""

import math
import os
import re
import sys

import bpy

COLORS_QML = os.path.join(os.path.dirname(os.path.abspath(__file__)), "../../crates/cachyplay-gui/qml/Colors.qml")


def accent_hex(theme):
    """The accent for a theme, from `property color accent: dark ? "#…" : "#…"` in Colors.qml."""
    with open(COLORS_QML, encoding="utf-8") as f:
        for line in f:
            if "property color accent:" in line:
                dark, light = re.findall(r'"(#[0-9A-Fa-f]{6})"', line)[:2]
                return dark if theme == "dark" else light
    raise SystemExit("accent not found in Colors.qml")


def hex_rgb(h):
    return tuple(int(h[i : i + 2], 16) / 255 for i in (1, 3, 5))


# Set by reset(): the theme being rendered, so lights and glows use its accent.
THEME = "dark"


def orange():
    return hex_rgb(accent_hex(THEME))
THEMES = {
    # background, metal base colour, glass tint, world strength
    "dark": ((0.035, 0.042, 0.055), (0.10, 0.11, 0.13), (0.10, 0.11, 0.14), 0.9),
    "light": ((0.80, 0.82, 0.85), (0.70, 0.72, 0.76), (0.90, 0.92, 0.95), 1.1),
}


def args():
    """--theme and --out from the arguments after `--`, plus any --key value pairs."""
    a = sys.argv[sys.argv.index("--") + 1 :] if "--" in sys.argv else []
    out = {"theme": "dark", "out": "/tmp/render.png", "seed": "0", "scale": "100"}
    for i in range(0, len(a) - 1, 2):
        out[a[i].lstrip("-")] = a[i + 1]
    return out


def srgb_to_linear(c):
    return tuple(((x + 0.055) / 1.055) ** 2.4 if x > 0.04045 else x / 12.92 for x in c)


def reset(width, height, theme, samples=96, transparent=False, scale=100):
    global THEME
    THEME = theme
    bpy.ops.wm.read_factory_settings(use_empty=True)
    s = bpy.context.scene
    s.render.engine = "CYCLES"
    s.cycles.device = "CPU"
    s.cycles.samples = samples
    s.cycles.use_denoising = False
    s.cycles.max_bounces = 6
    s.render.resolution_x = width
    s.render.resolution_y = height
    s.render.resolution_percentage = scale
    s.render.film_transparent = transparent
    s.render.image_settings.file_format = "PNG"
    s.render.image_settings.color_mode = "RGBA" if transparent else "RGB"
    s.view_settings.view_transform = "AgX"
    s.view_settings.look = "AgX - Punchy"
    bg, _, _, strength = THEMES[theme]
    w = bpy.data.worlds.new("World")
    s.world = w
    w.use_nodes = True
    node = w.node_tree.nodes["Background"]
    node.inputs[0].default_value = (*bg, 1)
    node.inputs[1].default_value = strength
    return s


def camera(loc, look_at, lens=50, dof=None):
    bpy.ops.object.camera_add(location=loc)
    cam = bpy.context.object
    direction = tuple(look_at[i] - loc[i] for i in range(3))
    cam.rotation_euler = _look(direction)
    cam.data.lens = lens
    if dof:
        cam.data.dof.use_dof = True
        cam.data.dof.focus_distance = dof[0]
        cam.data.dof.aperture_fstop = dof[1]
    bpy.context.scene.camera = cam
    return cam


def _look(d):
    from mathutils import Vector

    return Vector(d).to_track_quat("-Z", "Y").to_euler()


def metal(theme, rough=0.32, name="Metal"):
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    b = m.node_tree.nodes["Principled BSDF"]
    b.inputs["Base Color"].default_value = (*THEMES[theme][1], 1)
    b.inputs["Metallic"].default_value = 1.0
    b.inputs["Roughness"].default_value = rough
    return m


def glass(theme, rough=0.18, name="Glass"):
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    b = m.node_tree.nodes["Principled BSDF"]
    b.inputs["Base Color"].default_value = (*THEMES[theme][2], 1)
    b.inputs["Transmission Weight"].default_value = 1.0
    b.inputs["Roughness"].default_value = rough
    b.inputs["IOR"].default_value = 1.45
    return m


def glow(strength=6.0, name="Glow"):
    """The orange light itself, as a surface. The light theme's deeper orange gives off less
    light, so it's made a little stronger to read the same."""
    if THEME == "light":
        strength *= 1.6
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    nt = m.node_tree
    for n in list(nt.nodes):
        nt.nodes.remove(n)
    e = nt.nodes.new("ShaderNodeEmission")
    e.inputs[0].default_value = (*srgb_to_linear(orange()), 1)
    e.inputs[1].default_value = strength
    o = nt.nodes.new("ShaderNodeOutputMaterial")
    nt.links.new(e.outputs[0], o.inputs[0])
    return m


def area_light(loc, look_at, size, power, color=None):
    bpy.ops.object.light_add(type="AREA", location=loc)
    l = bpy.context.object
    l.data.size = size
    l.data.energy = power
    l.data.color = srgb_to_linear(color or orange())
    l.rotation_euler = _look(tuple(look_at[i] - loc[i] for i in range(3)))
    return l


def bevelled_box(loc, size, mat, bevel=0.04, rot=(0, 0, 0)):
    bpy.ops.mesh.primitive_cube_add(location=loc, rotation=rot)
    o = bpy.context.object
    o.scale = (size[0] / 2, size[1] / 2, size[2] / 2)
    bpy.ops.object.transform_apply(scale=True)
    mod = o.modifiers.new("Bevel", "BEVEL")
    mod.width = bevel
    mod.segments = 4
    o.data.materials.append(mat)
    bpy.ops.object.shade_smooth()
    return o


def render(path):
    s = bpy.context.scene
    s.render.filepath = path
    bpy.ops.render.render(write_still=True)


def rad(d):
    return math.radians(d)
