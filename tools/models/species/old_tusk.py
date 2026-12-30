"""Old Tusk: a boar as old as the wood, half again a boar's size, silver-crested, with
tusks like sabres and moss on his shoulders."""

from dataclasses import replace

import numpy as np

from family import hoofed
from kit.model import Model
from kit.parts import horn, ridge
from kit.skin import Skin, clumps, ragged
from kit.xf import V
from species import wild_boar

COLOURS = [[72, 57, 46], [104, 88, 74], [238, 228, 204]]
SIZE = 1.52
MOSS = len(wild_boar.PALETTE)


def finery(m, r):
    spine = [(-0.56, 0.715, 0.045, "head"), (-0.46, 0.765, 0.095, "head"), (-0.355, 0.825, 0.13, "neck1"), (-0.25, 0.85, 0.15, "chest"), (-0.14, 0.835, 0.14, "chest"), (-0.03, 0.80, 0.115, "spine2"), (0.08, 0.768, 0.09, "spine1"), (0.18, 0.745, 0.06, "spine1"), (0.29, 0.715, 0.02, "pelvis")]
    ridge(m, "crest", spine, 0.044, lean=0.075, dip=0.48)
    h = r.at["head"]
    for x in (-1, 1):
        P = lambda a, b, c: h + V(a * x, b, c)
        horn(m, "tusk", [P(0.050, -0.090, -0.290), P(0.118, -0.095, -0.330), P(0.165, -0.035, -0.375), P(0.170, 0.055, -0.375), P(0.140, 0.120, -0.335)], [0.024, 0.024, 0.021, 0.015, 0.0], "jaw", sides=5)
        horn(m, "tusk", [P(0.048, -0.070, -0.250), P(0.095, -0.050, -0.262), P(0.105, 0.005, -0.255)], [0.016, 0.014, 0.0], "head", sides=4)
        for y0, y1, tz, ty, out in ((0.03, -0.05, 0.12, -0.05, 0.20), (-0.05, -0.14, 0.10, -0.20, 0.18)):
            m.tuft("cheek", [P(0.128, y0, -0.05), P(0.122, (y0 + y1) / 2, -0.12), P(0.118, y1, -0.05), P(0.10, (y0 + y1) / 2, 0.03)], P(out, ty, tz), "head")
    for z, y, half, dy in ((-0.28, 0.34, 0.13, -0.10), (-0.10, 0.285, 0.13, -0.075), (0.08, 0.285, 0.12, -0.06)):
        m.tuft("shag", [V(-half, y, z), V(0, y + 0.03, z - 0.07), V(half, y, z), V(0, y + 0.03, z + 0.10)], V(0, y + dy, z + 0.05), "chest" if z < -0.2 else "spine2")


def make():
    build = replace(wild_boar.BUILD, extra=finery)
    rig = hoofed.skeleton(build)
    mesh = hoofed.body(rig, build)
    rig.resize(mesh, SIZE)
    skin = Skin(mesh, bias={"*": (1.15, 1.0, 1.0)})
    wild_boar.paint(skin, rig, SIZE)
    # Moss and lichen in the bristles of his back, a silver crest.
    t = skin.t
    p = t.pos / SIZE
    grown = (t.part == "trunk") & (clumps(t.pos, 8, 21) + 0.6 * clumps(t.pos, 3, 22) + 7.0 * (p[:, 1] - 0.79) > 0.25) & (p[:, 2] < 0.26)
    skin.slot[t.y[grown], t.x[grown]] = MOSS
    palette = [dict(q) for q in wild_boar.PALETTE] + [{"name": "moss", "rgb": [78, 90, 52]}]
    for q in palette:
        if q["name"] == "crest":
            q.update({"of": 1, "tint": [1.55, 1.62, 1.70]})
        if q["name"] == "glint":
            q["rgb"] = [255, 196, 96]
    clips = wild_boar.clips()
    # His frenzy is the same charge, by the name of his move.
    clips += [replace(c, name="frenzy") for c in clips if c.name == "charge"]
    return Model("old_tusk", rig, mesh, skin, palette, COLOURS, clips)
