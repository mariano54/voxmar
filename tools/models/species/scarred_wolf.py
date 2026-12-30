"""The scarred wolf, at the head of a pack: half as big again, near black with a pale line
down its back; an ear torn short, one eye gone white, old claw marks across face and flank."""

import numpy as np

from dataclasses import replace

from family import canine
from kit.actions import pose
from kit.anim import Clip
from kit.model import Model
from kit.skin import Skin
from kit.xf import V
from species import wolf

COLOURS = [[78, 77, 84], [176, 168, 158], [30, 30, 34]]
SHAPE = replace(wolf.SHAPE, ruff=1.42, girth=1.18, head=1.16)
SIZE = 1.32
SCAR, BLIND, LINE = (len(wolf.PALETTE) + i for i in range(3))


def spring(c):
    """Belly to the ground, haunches bunching (the tell); then the whole of it flung
    forward, forepaws first, to land spent."""
    s = pose(c.stand, z=0, y=0, chest__pitch=0, pelvis__pitch=0, jaw=0, ears=0, arch=0, tail__lift=0, tail__curl=0, fl__y=0, fr__y=0, hl__y=0, hr__y=0, fl__heel=0, fr__heel=0, hl__heel=0, hr__heel=0, fl__toe=0, fr__toe=0, hl__toe=0, hr__toe=0)
    low = pose(z=0.12, y=-0.24, chest__pitch=-6, pelvis__pitch=7, neck__pitch=-24, head__pitch=3, jaw=10, ears=52, arch=14, tail__lift=6, fl__z=-0.17, fr__z=-0.12, hl__z=-0.02, hr__z=-0.07)
    air = pose(z=-0.12, y=0.16, chest__pitch=9, pelvis__pitch=4, neck__pitch=-40, head__pitch=2, jaw=42, ears=58, arch=-14, tail__lift=30, tail__curl=-6, fl__y=0.42, fr__y=0.37, fl__z=-0.42, fr__z=-0.36, fl__heel=-34, fr__heel=-42, fl__toe=-12, fr__toe=-16, hl__y=0.26, hr__y=0.20, hl__z=0.30, hr__z=0.36, hl__heel=-74, hr__heel=-78, hl__toe=-30, hr__toe=-30)
    keys = [
        (0.0, s),
        (0.28, low),
        # Its haunches tread once, twice, as a cat's do.
        (0.44, pose(low, z=0.14, y=-0.25, x=0.02, tail__sway=18)), (0.60, pose(low, z=0.13, y=-0.255, x=-0.02, tail__sway=-18)),
        (0.80, pose(low, z=0.17, y=-0.27, x=0, tail__sway=0, chest__pitch=-8, pelvis__pitch=10, arch=19, jaw=20)),
        (0.90, pose(z=-0.06, y=-0.02, chest__pitch=16, pelvis__pitch=12, neck__pitch=-30, head__pitch=2, jaw=34, arch=-6, fl__y=0.16, fr__y=0.12, fl__z=-0.26, fr__z=-0.20, fl__heel=-40, fr__heel=-46, fl__toe=-20, fr__toe=-20, hl__heel=-44, hr__heel=-48, hl__y=0, hr__y=0)),
        (1.06, air), (1.22, pose(air, y=0.14, chest__pitch=0, pelvis__pitch=2, arch=-10, fl__y=0.30, fr__y=0.25, fl__heel=-10, fr__heel=-14)),
        (1.40, pose(z=-0.10, y=-0.10, chest__pitch=-14, pelvis__pitch=-4, neck__pitch=-26, head__pitch=4, jaw=4, arch=10, tail__lift=24, fl__y=0, fr__y=0, fl__z=-0.24, fr__z=-0.16, fl__heel=16, fr__heel=12, fl__toe=0, fr__toe=0, hl__y=0.10, hr__y=0.07, hl__z=-0.06, hr__z=0.02, hl__heel=-30, hr__heel=-26, hl__toe=-10, hr__toe=-10)),
        (1.56, pose(z=-0.02, y=-0.19, chest__pitch=-9, pelvis__pitch=0, neck__pitch=-46, head__pitch=-12, jaw=14, ears=40, arch=9, fl__z=-0.16, fr__z=-0.08, fl__heel=0, fr__heel=0, hl__y=0, hr__y=0, hl__z=-0.02, hr__z=-0.08, hl__heel=0, hr__heel=0, hl__toe=0, hr__toe=0, tail__lift=0)),
        (1.95, pose(z=0.0, y=-0.14, neck__pitch=-48, head__pitch=-14, jaw=17, ears=34)),
        (2.3, s),
    ]
    return Clip("spring", 2.3, False, keys, meta={"strike": 0.86, "recover": 1.50})


def paint(skin, rig):
    wolf.paint(skin, rig, SHAPE, SIZE)
    t = skin.t
    p, part = t.pos / SIZE, t.part
    side, y, z = np.sign(p[:, 0]), p[:, 1], p[:, 2]
    slot, shade = skin.slot[t.y, t.x], skin.shade[t.y, t.x]

    def put(where, s, k=1.0):
        slot[where], shade[where] = s, k

    put(np.isin(part, ("trunk", "ruff")) & (np.abs(p[:, 0]) < 0.030) & (t.normal[:, 1] > 0.35), LINE)
    texel = 1 / 32 / SIZE
    # Three claw marks raked back and down its right flank, two on its left shoulder.
    for i in range(3):
        at = 0.80 - (z + 0.02 - i * 0.075) * 1.5
        put((part == "trunk") & (side > 0) & (np.abs(y - at) < texel * 1.1) & (y > 0.60) & (y < 0.76), SCAR, 1.0 - 0.12 * i)
    for i in range(2):
        at = 0.66 + (z + 0.30 - i * 0.07) * 1.2
        put((part == "fl_leg") & (np.abs(y - at) < texel) & (y > 0.52) & (y < 0.70), SCAR, 0.92)
    # And one over its left eye, down to the lip.
    q = (p - rig.at["head"] / SIZE) / SHAPE.head
    put((part == "head") & (side < 0) & (np.abs(q[:, 0] + 0.092 - 0.25 * (q[:, 1] - 0.02)) < 0.017) & (q[:, 1] < 0.115) & (q[:, 2] < -0.05), SCAR)
    skin.paint(slot, shade)
    b = (wolf.BLACK, 1.0)
    skin.paint_decal("eye_l", ["ksk", "kOk"], {"k": b, "s": (SCAR, 0.9), "O": (BLIND, 1.0)})


def make():
    rig = canine.skeleton(SHAPE)
    mesh = canine.body(rig, SHAPE)
    # Its left ear, torn off short.
    for i, w in enumerate(mesh.weights):
        o = rig.at["ear_l"]
        if w == {"ear_l": 1.0} and mesh.verts[i][1] - o[1] > 0.09:
            mesh.verts[i] = o + (mesh.verts[i] - o) * V(1.5, 0.52, 1.0) + V(-0.012, 0, 0.012)
    rig.resize(mesh, SIZE)
    skin = Skin(mesh, bias={"*": (1.15, 1.0, 1.0)})
    paint(skin, rig)
    palette = [dict(q) for q in wolf.PALETTE] + [{"name": "scar", "rgb": [178, 112, 104]}, {"name": "blind", "rgb": [206, 214, 216]}, {"name": "line", "of": 1, "tint": [0.92, 0.90, 0.88]}]
    for q in palette:
        if q["name"] == "iris":
            q["rgb"] = [240, 124, 40]
    c = canine.Carriage(k=SHAPE.legs)
    return Model("scarred_wolf", rig, mesh, skin, palette, COLOURS, canine.clips(SHAPE) + [spring(c)])
