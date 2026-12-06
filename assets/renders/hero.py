# SPDX-License-Identifier: GPL-3.0-or-later
"""The Library banner, the one bold image: a long row of smoked-glass fins receding into the dark,
with a line of orange light running under them. Made for the strip it's shown in (8:1, 3200×400,
twice its size on a wide window), so the fins and the line stay in view at any window width."""

import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import bpy  # noqa: E402
import common as c  # noqa: E402

a = c.args()
theme = a["theme"]
dark = theme == "dark"
c.reset(3200, 400, theme, samples=int(a.get("samples", 96)), scale=int(a["scale"]))
glass = c.glass(theme, rough=0.12)
glow = c.glow(18.0 if dark else 26.0)

bpy.ops.mesh.primitive_plane_add(size=40, location=(0, 0, 0))
bpy.context.object.data.materials.append(c.metal(theme, rough=0.35, name="Floor"))
# A softly lit wall behind, so the glass has something to bend.
bpy.ops.mesh.primitive_plane_add(size=40, location=(0, 7.0, 4), rotation=(c.rad(90), 0, 0))
bpy.context.object.data.materials.append(c.metal(theme, rough=0.9, name="Wall"))
# Fins: thin glass slabs standing in a row, leaning slightly, stepping away from the camera.
for i in range(26):
    x = -12.5 + i * 1.0
    h = 0.9 + 0.6 * abs((i % 5) - 2) / 2
    c.bevelled_box((x, 0.6 + i * 0.25, h / 2), (0.08, 1.4, h), glass, bevel=0.02, rot=(0, c.rad(-8), c.rad(18)))
# The orange line under the fins.
c.bevelled_box((0, 1.2, 0.03), (30.0, 0.05, 0.03), glow, bevel=0.01, rot=(0, 0, c.rad(8)))

neutral = (0.92, 0.95, 1.0)
c.area_light((0, -6, 7), (0, 1, 0.5), 10.0, 700 if dark else 1400, color=neutral)
c.area_light((0, 3.0, 6.0), (0, 7.0, 2.0), 10.0, 900 if dark else 1200, color=neutral)
c.area_light((-6.0, 3.0, 1.2), (0, 1, 0.5), 2.0, 160 if dark else 90)
c.camera((-1.2, -9.5, 2.0), (0.4, 1.8, 1.0), lens=24, dof=(10.5, 2.8))
c.render(a["out"])
