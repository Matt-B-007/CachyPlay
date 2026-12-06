# SPDX-License-Identifier: GPL-3.0-or-later
"""A small, quiet image for empty states ("No crashes", "Nothing to do"): one rounded glass pebble
resting on a thin metal disc, a touch of orange inside. Transparent background."""

import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import bpy  # noqa: E402
import common as c  # noqa: E402

a = c.args()
theme = a["theme"]
dark = theme == "dark"
c.reset(480, 320, theme, samples=int(a.get("samples", 128)), transparent=True, scale=int(a["scale"]))
bpy.ops.mesh.primitive_uv_sphere_add(radius=0.6, location=(0, 0, 0.42), segments=64, ring_count=32)
p = bpy.context.object
p.scale = (1.25, 1.0, 0.62)
bpy.ops.object.shade_smooth()
p.data.materials.append(c.glass(theme, rough=0.08))
bpy.ops.mesh.primitive_uv_sphere_add(radius=0.13, location=(0.05, 0.02, 0.4))
bpy.context.object.data.materials.append(c.glow(10.0 if dark else 14.0))
bpy.ops.mesh.primitive_cylinder_add(radius=1.1, depth=0.06, location=(0, 0, 0.03), vertices=96)
bpy.ops.object.shade_smooth()
bpy.context.object.data.materials.append(c.metal(theme, rough=0.3))
c.area_light((0, -3, 4), (0, 0, 0.3), 3.0, 260 if dark else 500, color=(0.92, 0.95, 1.0))
c.area_light((2.5, 1.5, 1.5), (0, 0, 0.3), 1.0, 90)
c.camera((0, -3.6, 2.1), (0, 0, 0.32), lens=50)
c.render(a["out"])
