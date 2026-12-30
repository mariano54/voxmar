"""The rabbit: agouti, white beneath and under its tail."""

import numpy as np

from family import leporine
from family.hide import Ground
from kit.model import Model
from kit.skin import Skin, clumps, ragged, steps

COAT, PALE, DARK, NAPE, NOSE, BLACK, GLINT, INNER = range(8)
PALETTE = [
    {"name": "coat", "of": 0},
    {"name": "pale", "of": 1},
    {"name": "dark", "of": 0, "tint": [0.68, 0.64, 0.64], "plain": 0.4},
    {"name": "nape", "of": 0, "tint": [1.16, 1.02, 0.86], "plain": 0.3},
    {"name": "nose", "rgb": [196, 132, 128]},
    {"name": "black", "rgb": [30, 20, 18]},
    {"name": "glint", "rgb": [255, 252, 240]},
    {"name": "inner", "rgb": [212, 158, 144]},
]
COLOURS = [[156, 124, 92], [230, 220, 202], [70, 52, 40]]


def paint(skin, rig, shape):
    g = Ground(skin, rig)
    edge = ragged(g.p, 2, 1, 0.9) + clumps(g.p, 4, 3) * 0.010
    up = (shape.legs - 1) * 0.10
    trunk = g.is_("trunk")
    g.put(trunk & (g.y > 0.238 + up + edge), DARK)
    g.put(trunk & (g.y < 0.088 + up + edge), PALE)
    g.put(trunk & (g.z < -0.10) & (g.y > 0.19 + up), NAPE)
    g.put(g.legs & (g.y < 0.055), PALE)
    paws = np.char.find(g.part, "_paw") >= 0
    g.put(paws, np.where(g.n[:, 1] > 0.3, COAT, PALE))
    g.put(g.is_("tail"), np.where(g.n[:, 1] > 0.5, DARK, PALE))
    skull = g.is_("head")
    g.put(skull & (g.hy < -0.022), PALE)
    g.put(g.is_("jaw"), PALE)
    g.put(skull & (g.hz < -0.078) & (g.hy < 0.0), PALE)
    g.put(skull & (np.abs(g.n[:, 0]) > 0.4) & (g.hz > -0.075) & (g.hz < 0.02) & (np.abs(g.hy - 0.002) < 0.040), NAPE)
    g.put(g.is_("nose"), NOSE)
    tip = rig.end("ear_r")[1]
    g.put(g.ears, np.where(g.y > tip - 0.045, DARK, COAT))
    g.put(g.in_ears, np.where(g.y > tip - 0.030, DARK, INNER))
    shade = steps(g.shade(strength=0.085, length=2.5, keep=0.45, patches=0.05, belly=0.09 + up, size=4))
    shade = np.where(g.is_("nose"), 1.0, shade)
    shade = g.ear_hollow(shade, 0.014, deep=0.80, rim=1.05)
    skin.paint(g.slot, shade)
    legend = {"k": (BLACK, 1.0), "b": (BLACK, 2.4), "g": (GLINT, 1.0), "c": (COAT, 0.9), "d": (COAT, 0.5)}
    skin.paint_decal("eye_r", ["kg", "bk"], legend)
    skin.paint_decal("eye_l", ["gk", "kb"], legend)
    for lid in ("lid_l", "lid_r"):
        skin.paint_decal(lid, ["cc", "dd"], legend)


def make(name="rabbit", colours=COLOURS, shape=leporine.Shape(), size=1.0, palette=PALETTE):
    rig = leporine.skeleton(shape)
    mesh = leporine.body(rig, shape)
    skin = Skin(mesh, bias={"*": (1.15, 1.0, 1.0)})
    paint(skin, rig, shape)
    return Model(name, rig, mesh, skin, palette, colours, leporine.clips(shape))
