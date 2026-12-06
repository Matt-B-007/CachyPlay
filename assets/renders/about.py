# SPDX-License-Identifier: GPL-3.0-or-later
"""The About header strip (2400×480, twice its size on a wide Settings page): brushed metal ribs
side by side, catching one orange light from the left."""

import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import common as c  # noqa: E402

a = c.args()
theme = a["theme"]
dark = theme == "dark"
c.reset(2400, 480, theme, samples=int(a.get("samples", 96)), scale=int(a["scale"]))
metal = c.metal(theme, rough=0.28)
import bpy  # noqa: E402

# Rounded ribs lying side by side: their tops catch a band of the orange light.
for i in range(30):
    bpy.ops.mesh.primitive_cylinder_add(radius=0.2, depth=3.0, location=(-7.4 + i * 0.5, 0, 0.1 + (i % 3) * 0.03), rotation=(c.rad(90), 0, 0), vertices=48)
    bpy.ops.object.shade_smooth()
    bpy.context.object.data.materials.append(metal)
c.area_light((-7, -2.5, 3.0), (0, 0, 0.1), 3.0, 1800 if dark else 900)
c.area_light((0, -4, 6), (0, 0, 0), 12.0, 380 if dark else 1200, color=(0.92, 0.95, 1.0))
c.camera((0, -9.0, 3.8), (0, 0.4, 0), lens=55)
c.render(a["out"])
