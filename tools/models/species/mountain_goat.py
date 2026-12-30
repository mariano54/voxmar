"""The mountain goat: white and shaggy, bearded, in woolly breeches, with short black
horns."""

from dataclasses import replace

import numpy as np

from family import hoofed
from family.hide import Ground
from kit.model import Model
from kit.parts import horn, ridge
from kit.skin import Skin, clumps, ragged, steps
from kit.xf import V
from species import mouflon

COAT, SHADOW, HORN, NOSE, MOUTH, BLACK, IRIS, HOOF, GLINT, STAIN = range(10)
PALETTE = [
    {"name": "coat", "of": 0},
    {"name": "shadow", "of": 1, "tint": [0.92, 0.90, 0.88]},
    {"name": "horn", "of": 2, "tint": [1.3, 1.25, 1.25]},
    {"name": "nose", "rgb": [66, 56, 56]},
    {"name": "mouth", "rgb": [150, 86, 84]},
    {"name": "black", "rgb": [28, 22, 20]},
    {"name": "iris", "rgb": [204, 168, 70]},
    {"name": "hoof", "rgb": [48, 44, 44]},
    {"name": "glint", "rgb": [255, 252, 240]},
    {"name": "stain", "of": 1, "tint": [0.94, 0.86, 0.72]},
]
COLOURS = [[232, 228, 216], [214, 208, 194], [40, 38, 36]]


def shaggy(m, r):
    h = r.at["horns"]
    for x in (-1, 1):
        P = lambda a, b, c: h + V(a * x, b, c)
        horn(m, "horn", [P(0.038, -0.01, 0.0), P(0.050, 0.10, 0.015), P(0.066, 0.185, 0.065), P(0.075, 0.235, 0.130)], [0.030, 0.025, 0.017, 0.0], "horns", sides=5)
        # Woolly breeches hanging before the knees and behind the thighs.
        for z, y, bone in ((-0.27, 0.50, "fr_upper" if x > 0 else "fl_upper"), (-0.17, 0.50, "fr_upper" if x > 0 else "fl_upper"), (0.27, 0.50, "hr_upper" if x > 0 else "hl_upper"), (0.37, 0.53, "hr_upper" if x > 0 else "hl_upper")):
            m.tuft("shag", [V(x * 0.155, y, z - 0.055), V(x * 0.185, y + 0.09, z), V(x * 0.155, y, z + 0.055), V(x * 0.06, y, z)], V(x * 0.14, y - 0.15, z + 0.01), bone)
    head = r.at["head"]
    m.tuft("shag", [head + V(-0.036, -0.09, -0.20), head + V(0, -0.075, -0.27), head + V(0.036, -0.09, -0.20), head + V(0, -0.09, -0.12)], head + V(0, -0.27, -0.155), "jaw")
    ridge(m, "crest", [(-0.43, 0.955, 0.03, "neck2"), (-0.38, 0.905, 0.055, "neck2"), (-0.31, 0.895, 0.07, "chest"), (-0.22, 0.89, 0.075, "chest"), (-0.12, 0.875, 0.06, "spine2"), (-0.02, 0.87, 0.04, "spine2"), (0.08, 0.87, 0.015, "spine1")], 0.045, dip=0.7)


BUILD = replace(mouflon.BUILD, extra=shaggy, trunk=[
    (0.42, 0.80, 0.63, 0.06), (0.375, 0.865, 0.545, 0.14, dict(tuck=0.82)), (0.26, 0.90, 0.475, 0.185, dict(tuck=0.86)), (0.08, 0.89, 0.435, 0.195, dict(tuck=0.9)),
    (-0.09, 0.895, 0.42, 0.20, dict(tuck=0.9)), (-0.22, 0.915, 0.43, 0.19, dict(tuck=0.84)), (-0.33, 0.885, 0.51, 0.155, dict(tuck=0.8)), (-0.39, 0.835, 0.61, 0.095),
])


def paint(skin, rig):
    g = Ground(skin, rig)
    edge = ragged(g.p, 2, 1, 1.4) + clumps(g.p, 7, 3) * 0.04
    trunk = g.is_("trunk")
    g.put(trunk & (g.y < 0.52 + edge), SHADOW)
    g.put(g.is_("shag"), SHADOW)
    g.put(g.legs & (g.y < 0.20 + ragged(g.p, 0, 6, 1.2)), STAIN)
    g.put(g.inner, SHADOW)
    g.put(g.hooves, HOOF)
    skull = g.is_("head")
    g.put(skull & (g.hz < -0.292) & (g.hy > -0.040), NOSE)
    g.put(skull & (g.hz < -0.20) & (g.hz >= -0.292), STAIN)
    g.put((g.is_("jaw") & (g.n[:, 1] > 0.6) & (g.hz < -0.1)) | (skull & (g.n[:, 1] < -0.6) & (g.hz < -0.18) & (g.hx < 0.028)), MOUTH)
    g.put(g.is_("horn"), HORN)
    g.put(g.in_ears, STAIN)
    shade = g.shade(strength=0.10, length=5.0, keep=0.34, patches=0.05, belly=0.50, size=8, flows={"trunk": (0, -0.85, 0.5), "neck": (0, -0.9, 0.4), "shag": (0, -1, 0), "crest": (0, 1, 0.4)})
    shade = steps(shade - 0.03)
    shade = np.where(g.is_("horn"), np.where(np.mod(g.y / 0.04, 1) < 0.4, 0.85, 1.25), shade)
    shade = np.where(g.slot == MOUTH, 0.75, shade)
    shade = g.ear_hollow(shade, 0.018, deep=0.62)
    skin.paint(g.slot, shade)
    legend = {"k": (BLACK, 1.0), "O": (IRIS, 1.0), "g": (GLINT, 1.0), "c": (COAT, 0.9), "d": (COAT, 0.6)}
    skin.paint_decal("eye_r", ["kk", "Ok"], legend)
    skin.paint_decal("eye_l", ["kk", "kO"], legend)
    for lid in ("lid_l", "lid_r"):
        skin.paint_decal(lid, ["cc", "dd"], legend)


def make():
    rig = hoofed.skeleton(BUILD)
    mesh = hoofed.body(rig, BUILD)
    skin = Skin(mesh, bias={"*": (1.15, 1.0, 1.0)})
    paint(skin, rig)
    return Model("mountain_goat", rig, mesh, skin, PALETTE, COLOURS, hoofed.clips(mouflon.carriage(), **mouflon.GAITS))
