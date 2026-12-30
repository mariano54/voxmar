"""The bristleback, at the head of a sounder: a big dark boar under a mane of rust-red
bristles, one tusk snapped off, an ear in ribbons, its shoulder scarred."""

from dataclasses import replace

import numpy as np

from family import hoofed
from kit.model import Model
from kit.parts import horn, ridge
from kit.skin import Skin
from kit.xf import V
from species import wild_boar

COLOURS = [[66, 48, 39], [98, 76, 60], [236, 224, 200]]
SIZE = 1.30
SCAR = len(wild_boar.PALETTE)


def finery(m, r):
    # Three rows of bristles, the outer ones leaning out.
    rows = [(-0.54, 0.725, 0.05, "head"), (-0.45, 0.77, 0.12, "head"), (-0.355, 0.825, 0.17, "neck1"), (-0.26, 0.85, 0.19, "chest"), (-0.17, 0.842, 0.18, "chest"), (-0.08, 0.815, 0.15, "spine2"), (0.02, 0.785, 0.115, "spine2"), (0.12, 0.755, 0.08, "spine1"), (0.22, 0.735, 0.04, "spine1"), (0.30, 0.71, 0.01, "pelvis")]
    ridge(m, "crest", rows, 0.040, lean=0.10, dip=0.42)
    for x in (-1, 1):
        for z, y, bone in ((-0.40, 0.765, "neck1"), (-0.31, 0.80, "chest"), (-0.22, 0.805, "chest"), (-0.13, 0.785, "spine2"), (-0.03, 0.76, "spine2")):
            m.tuft("crest", [V(x * 0.075, y + 0.035, z), V(x * 0.10, y, z - 0.055), V(x * 0.125, y - 0.03, z), V(x * 0.10, y, z + 0.055)], V(x * 0.165, y + 0.115, z + 0.105), bone)
    h = r.at["head"]
    for x in (-1, 1):
        P = lambda a, b, c: h + V(a * x, b, c)
        if x > 0:
            horn(m, "tusk", [P(0.050, -0.090, -0.295), P(0.110, -0.090, -0.330), P(0.145, -0.030, -0.360), P(0.145, 0.055, -0.350), P(0.122, 0.105, -0.315)], [0.022, 0.022, 0.019, 0.013, 0.0], "jaw", sides=5)
        else:
            # Snapped off square.
            horn(m, "tusk", [P(0.050, -0.090, -0.295), P(0.104, -0.088, -0.326), P(0.128, -0.050, -0.342)], [0.022, 0.022, 0.018], "jaw", sides=5)
        m.tuft("cheek", [P(0.128, 0.01, -0.07), P(0.122, -0.06, -0.13), P(0.118, -0.13, -0.05), P(0.10, -0.05, 0.03)], P(0.180, -0.14, 0.11), "head")


def make():
    build = replace(wild_boar.BUILD, extra=finery)
    rig = hoofed.skeleton(build)
    mesh = hoofed.body(rig, build)
    o = rig.at["ear_l"]
    for i, w in enumerate(mesh.weights):
        d = mesh.verts[i] - o
        if w == {"ear_l": 1.0} and d[1] > 0.10:
            mesh.verts[i] = o + d * V(0.4, 0.62, 1.0)
    rig.resize(mesh, SIZE)
    skin = Skin(mesh, bias={"*": (1.15, 1.0, 1.0)})
    wild_boar.paint(skin, rig, SIZE)
    t = skin.t
    p = t.pos / SIZE
    for i in range(3):
        at = 0.60 + (p[:, 2] + 0.08 - i * 0.07) * 1.3
        cut = np.isin(t.part, ("trunk", "fr_leg")) & (p[:, 0] > 0) & (np.abs(p[:, 1] - at) < 0.026) & (p[:, 1] > 0.46 + 0.03 * i) & (p[:, 1] < 0.67)
        skin.slot[t.y[cut], t.x[cut]] = SCAR
        skin.shade[t.y[cut], t.x[cut]] = 0.95
    palette = [dict(q) for q in wild_boar.PALETTE] + [{"name": "scar", "rgb": [172, 108, 94]}]
    for q in palette:
        if q["name"] == "crest":
            q.pop("of"), q.pop("tint")
            q["rgb"] = [168, 88, 42]
    return Model("bristleback", rig, mesh, skin, palette, COLOURS, wild_boar.clips())
