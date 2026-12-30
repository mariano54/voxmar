"""The badger: low, broad and grizzled over black legs, its white face striped black."""

import numpy as np

from family import canine
from kit.model import Model
from kit.skin import Skin, clumps, fur, ragged, steps
from kit.xf import V

COAT, DARK, WHITE, SILVER, NOSE, MOUTH, TOOTH, IRIS, BLACK, CLAW = range(10)
PALETTE = [
    {"name": "coat", "of": 0},
    {"name": "dark", "of": 1},
    {"name": "white", "rgb": [236, 232, 222]},
    {"name": "silver", "of": 0, "tint": [1.12, 1.12, 1.10], "plain": 0.5},
    {"name": "nose", "rgb": [34, 28, 30]},
    {"name": "mouth", "rgb": [150, 58, 62]},
    {"name": "tooth", "rgb": [238, 230, 206]},
    {"name": "iris", "rgb": [112, 72, 44]},
    {"name": "black", "rgb": [18, 15, 17]},
    {"name": "claw", "rgb": [184, 172, 150]},
]
COLOURS = [[146, 141, 134], [44, 40, 41], [30, 28, 28]]
SHAPE = canine.Shape(legs=0.52, girth=1.30, ruff=0.0, tail=0.95, tail_long=0.50, muzzle=0.86, snout=0.86, head=0.94, ears=0.36, bone=1.15)
SIZE = 0.74


def paint(skin, rig, shape, k):
    t = skin.t
    p, n, part, axis = t.pos / k, t.normal, t.part, t.axis
    up = (shape.legs - 1.0) * 0.5
    y, z = p[:, 1] - up, p[:, 2]
    legs = np.char.find(part, "_leg") >= 0
    paws = np.char.find(part, "_paw") >= 0
    is_ = lambda *names: np.isin(part, names)
    trunk, tail = part == "trunk", part == "tail"
    rag = lambda a, seed, deep=1.4: ragged(p * k, a, seed, deep) / k
    slot = np.full(len(p), COAT)
    slot = np.where(trunk & (y > 0.70 + rag(2, 1)), SILVER, slot)
    slot = np.where(trunk & (y < 0.57 + rag(2, 2)), DARK, slot)
    slot = np.where(trunk & (z < -0.38) & (y < 0.80), DARK, slot)
    slot = np.where(legs | paws, DARK, slot)
    slot = np.where(legs & (y > 0.60 + rag(0, 3) + rag(2, 4)), COAT, slot)
    slot = np.where(tail, SILVER, slot)

    q = (p - rig.at["head"] / k) / shape.head
    hx, hy, hz = np.abs(q[:, 0]), q[:, 1], q[:, 2]
    head = is_("head", "cheek", "jaw", "ear_l", "ear_r")
    slot = np.where(head, WHITE, slot)
    # The two black stripes, from the muzzle through the eye and over the ear.
    line = 0.040 + 0.055 * np.clip((hz + 0.26) / 0.20, 0, 1)
    slot = np.where((part == "head") & (np.abs(hx - line - 0.012) < 0.024) & (hy > -0.045) & (hz > -0.30), BLACK, slot)
    slot = np.where(is_("ear_l", "ear_r", "earin_l", "earin_r"), np.where(hy > 0.125, WHITE, BLACK), slot)
    slot = np.where((part == "jaw") | ((part == "head") & (hy < -0.070) & (hz > -0.14)), DARK, slot)
    slot = np.where(part == "nose", NOSE, slot)
    slot = np.where(part == "teeth", TOOTH, slot)
    slot = np.where((part == "jaw") & (n[:, 1] > 0.6) & (hz < -0.13), MOUTH, slot)
    slot = np.where((part == "head") & (n[:, 1] < -0.6) & (hz < -0.20), MOUTH, slot)
    toe = np.where(z < 0, rig.at["fr_toe"][2], rig.at["hr_toe"][2]) / k
    slot = np.where(paws & (z < toe - 0.070) & (p[:, 1] < 0.036), CLAW, slot)

    form = 1.0 + 0.07 * n[:, 1]
    side = np.char.startswith(axis, "x")
    flow = np.tile(V(0, -0.45, 0.89), (len(p), 1))
    flow[legs | tail] = V(0, -0.9, 0.43)
    flow[np.char.startswith(axis, "z")] = V(0, -1, 0)
    flow[np.char.startswith(axis, "y")] = V(0, 0, 1)
    across = np.tile(V(1, 0, 0), (len(p), 1))
    across[side] = np.stack([np.zeros(side.sum()), flow[side][:, 2], -flow[side][:, 1]], -1)
    strokes = fur(p * k, flow, across, 5, 4.0, 0.22)
    shade = steps(form + np.where(trunk | tail, 0.15, 0.07) * strokes + 0.05 * clumps(p * k, 6, 9))
    shade = np.where(slot == BLACK, np.where(strokes > 0, 1.8, 1.2), shade)
    shade = np.where(is_("nose", "teeth"), 1.0, shade)
    shade = np.where(slot == MOUTH, np.where((hx < 0.03) & (part == "jaw"), 1.25, 0.66), shade)
    skin.paint(slot, shade)
    legend = {"k": (BLACK, 1.2), "O": (IRIS, 1.2), "w": (WHITE, 1.0), "d": (BLACK, 2.4)}
    skin.paint_decal("eye_r", ["kkk", "kOk"], legend)
    skin.paint_decal("eye_l", ["kkk", "kOk"], legend)
    for lid in ("lid_l", "lid_r"):
        skin.paint_decal(lid, ["ddd", "kkk"], legend)


def make():
    rig = canine.skeleton(SHAPE)
    mesh = canine.body(rig, SHAPE)
    rig.resize(mesh, SIZE)
    skin = Skin(mesh, bias={"*": (1.15, 1.0, 1.0)})
    paint(skin, rig, SHAPE, SIZE)
    return Model("badger", rig, mesh, skin, PALETTE, COLOURS, [c for c in canine.clips(SHAPE, neck=-36) if c.name != "howl"])
