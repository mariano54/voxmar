"""The sand lizard: quick, slender, flecked along the flank, green on the back."""

from dataclasses import replace

import numpy as np

from family import sprawl
from kit.model import Model
from kit.skin import Skin, clumps, hashed, steps
from species import ember_salamander as salamander

COAT, BELLY, DARK, BACK, FLECK, EYE, GLINT, MOUTH = range(8)
PALETTE = [
    {"name": "coat", "of": 0}, {"name": "belly", "of": 1}, {"name": "dark", "of": 2}, {"name": "back", "of": 0, "tint": [0.74, 0.86, 0.60], "plain": 0.6}, {"name": "fleck", "of": 1, "tint": [1.06, 1.04, 0.96]},
    {"name": "eye", "rgb": [30, 20, 14]}, {"name": "glint", "rgb": [250, 226, 150]}, {"name": "mouth", "rgb": [196, 120, 116]},
]
COLOURS = [[156, 142, 96], [226, 214, 170], [84, 70, 46]]
SIZE = 0.36
B = salamander.BUILD
thin = lambda rows, k: [(a, b, c, w * k, *more) for a, b, c, w, *more in rows]
BUILD = replace(B, extra=None, trunk=thin(B.trunk, 0.74), skull=thin(B.skull, 0.72), jaw=thin(B.jaw, 0.72), eye=tuple((x * 0.72, y, z) for x, y, z in B.eye), tail=[(0.24, 0.48), (0.21, 0.82), (0.15, 1.16), (0.09, 1.50), (0.05, 1.90)],
    fore_wide=(0.038, 0.032, 0.024, 0.024), hind_wide=(0.044, 0.036, 0.026, 0.024), toes=(4, 0.105, 0.011), tail_wide=[(0.0, 0.070, 0.06, 0.06), (0.8, 0.056, 0.052, 0.052), (1.8, 0.038, 0.036, 0.036), (3.95, 0.004, 0.004, 0.004)])


def make():
    rig = sprawl.skeleton(BUILD)
    mesh = sprawl.body(rig, BUILD)
    rig.resize(mesh, SIZE)
    skin = Skin(mesh)
    p, n, part, _ = sprawl.paint_ground(skin, SIZE)
    is_ = lambda *q: np.isin(part, q)
    x, y, z = np.abs(p[:, 0]), p[:, 1], p[:, 2]
    long = is_("trunk", "tail", "head")
    slot = np.where(long & (n[:, 1] > 0.45), BACK, COAT)
    slot = np.where(long & (n[:, 1] > 0.45) & (x < 0.03), DARK, slot)
    dots = (np.mod(z / 0.17, 1) < 0.5) & (np.abs(y - 0.25) < 0.06) & ~(n[:, 1] > 0.45)
    slot = np.where(is_("trunk") & dots, DARK, slot)
    slot = np.where(is_("trunk") & dots & (np.abs(np.mod(z / 0.17, 1) - 0.25) < 0.12), FLECK, slot)
    slot = np.where((is_("trunk") & (y < 0.17)) | is_("jaw"), BELLY, slot)
    slot = np.where(is_("jaw") & (n[:, 1] > 0.6) | is_("head") & (n[:, 1] < -0.6), MOUTH, slot)
    skin.paint(slot, steps(1.0 + 0.12 * n[:, 1] + 0.10 * clumps(skin.t.pos, 2, 3)))
    q = {"k": (EYE, 1.0), "g": (GLINT, 1.0), "c": (COAT, 1.0), "d": (COAT, 0.6)}
    skin.paint_decal("eye_r", ["kg", "kk"], q)
    skin.paint_decal("eye_l", ["gk", "kk"], q)
    for lid in ("lid_l", "lid_r"):
        skin.paint_decal(lid, ["cc", "dd"], q)
    return Model("sand_lizard", rig, mesh, skin, PALETTE, COLOURS, sprawl.clips(rig, stride=0.52, seconds=0.34, run=(0.88, 0.234), lies=0.40, bend=1.15))
