# SPDX-License-Identifier: GPL-3.0-or-later
"""A cover for a game that has no art of its own: a stack of bevelled metal and smoked-glass
plates, one edge lit in orange. `--seed N` varies the arrangement, so covers differ per game."""

import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import common as c  # noqa: E402

a = c.args()
theme = a["theme"]
rnd = random.Random(int(a["seed"]))
c.reset(600, 900, theme, samples=int(a.get("samples", 96)), scale=int(a["scale"]))
metal = c.metal(theme)
glass = c.glass(theme)
glow = c.glow(14.0 if theme == "dark" else 22.0)

# Plates at slightly different angles and heights.
for i in range(rnd.randint(4, 6)):
    z = i * 0.34 + rnd.uniform(-0.05, 0.05)
    mat = glass if i % 2 else metal
    c.bevelled_box(
        (rnd.uniform(-0.25, 0.25), rnd.uniform(-0.2, 0.2), z),
        (rnd.uniform(1.4, 2.1), rnd.uniform(1.0, 1.5), 0.12),
        mat,
        rot=(0, 0, c.rad(rnd.uniform(-28, 28))),
    )
# A thin orange bar slipped between two plates: the one warm accent.
k = rnd.randint(1, 3)
c.bevelled_box(
    (rnd.uniform(-0.3, 0.3), rnd.uniform(-0.1, 0.1), k * 0.34 + 0.17),
    (rnd.uniform(1.2, 1.9), 0.05, 0.03),
    glow,
    bevel=0.01,
    rot=(0, 0, c.rad(rnd.uniform(-30, 30))),
)
# A curved backdrop, so the plates sit in a soft gradient rather than black.
import bpy  # noqa: E402

bpy.ops.mesh.primitive_plane_add(size=14, location=(0, 4.0, 2.0), rotation=(c.rad(80), 0, 0))
back = bpy.context.object
back.data.materials.append(c.metal(theme, rough=0.75, name="Backdrop"))
bpy.ops.mesh.primitive_plane_add(size=14, location=(0, 0, -0.08))
floor = bpy.context.object
floor.data.materials.append(c.metal(theme, rough=0.55, name="Floor"))

side = rnd.choice([-1, 1])
# Warm key from one side, a warm rim from behind for the plate edges, a cool fill from the front.
dark = theme == "dark"
neutral = (0.92, 0.95, 1.0)
# A neutral key from above and the front; one warm rim from the side for the plate edges.
c.area_light((0, -3.5, 5.0), (0, 0, 0.8), 4.0, 420 if dark else 700, color=neutral)
c.area_light((side * 3.4, 0.6, 1.4), (0, 0, 0.9), 1.2, 260 if dark else 160)
# A faint warm pool on the backdrop behind the stack.
c.area_light((side * 0.8, 3.6, 3.4), (side * 0.8, 6.0, 3.0), 2.0, 140 if dark else 60)
c.camera((0.0, -4.6, 3.3), (0, 0, 0.85), lens=48, dof=(5.6, 3.2))
c.render(a["out"])
