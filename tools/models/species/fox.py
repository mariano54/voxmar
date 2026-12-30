"""The red fox: light on black-stockinged legs, tall ears, a white bib and a great brush."""

import numpy as np

from family import canine
from kit.model import Model
from kit.skin import TEXELS, Skin, clumps, fur, ragged, steps
from kit.xf import V

COAT, WHITE, DARK, DEEP, NOSE, MOUTH, TOOTH, IRIS, BLACK, GLINT = range(10)
PALETTE = [
    {"name": "coat", "of": 0},
    {"name": "white", "of": 1},
    {"name": "dark", "of": 2},
    # The back and the brush's top, a deeper red.
    {"name": "deep", "of": 0, "tint": [0.80, 0.66, 0.58], "plain": 0.6},
    {"name": "nose", "rgb": [30, 26, 30]},
    {"name": "mouth", "rgb": [150, 58, 62]},
    {"name": "tooth", "rgb": [238, 230, 206]},
    {"name": "iris", "rgb": [240, 186, 60]},
    {"name": "black", "rgb": [26, 20, 22]},
    {"name": "glint", "rgb": [255, 250, 232]},
]
COLOURS = [[214, 112, 44], [240, 234, 224], [52, 38, 32]]
SHAPE = canine.Shape(legs=0.96, girth=0.84, ruff=0.86, tail=1.5, tail_long=1.42, muzzle=0.92, snout=0.74, head=1.18, ears=1.36, bone=0.86)
SIZE = 0.62


def paint(skin, rig, shape, k):
    t = skin.t
    p, n, part, axis = t.pos / k, t.normal, t.part, t.axis
    y, z = p[:, 1], p[:, 2]
    tooth = 1.0 / TEXELS / k
    slot = np.full(len(p), COAT)
    legs = np.char.find(part, "_leg") >= 0
    paws = np.char.find(part, "_paw") >= 0
    is_ = lambda *names: np.isin(part, names)
    trunk = is_("trunk", "ruff")
    head = is_("head", "cheek", "jaw")
    ru, tail = part == "ruff", part == "tail"
    rag = lambda a, seed, deep=1.0: ragged(p * k, a, seed, deep) / k
    inner = legs & (np.sign(p[:, 0]) != np.sign(n[:, 0])) & (np.abs(n[:, 0]) > 0.5)

    slot = np.where(trunk & (y > 0.775 + rag(2, 1)), DEEP, slot)
    slot = np.where(trunk & (y < 0.55 + 0.03 * np.clip((-z - 0.1) / 0.3, 0, 1) + rag(2, 2)), WHITE, slot)
    # A white bib down the throat and chest.
    slot = np.where(trunk & (z < -0.30) & (y < 0.76 + 0.9 * np.clip(-z - 0.42, 0, 1) + rag(2, 3)), WHITE, slot)
    slot = np.where(inner & (y > 0.40), WHITE, slot)
    # Black stockings, their tops running up the front of the leg.
    slot = np.where((legs | paws) & (y < 0.36 + rag(0, 4) + rag(2, 5) + 0.05 * (n[:, 2] < -0.4)), DARK, slot)
    slot = np.where(paws, DARK, slot)
    root = rig.at["tail1"] / k
    end = rig.tip["tail4"] / k
    far = ((p - root) @ (end - root)) / ((end - root) @ (end - root))
    slot = np.where(tail & (n[:, 2] > 0.3) & (far < 0.6), DEEP, slot)
    slot = np.where(tail & (far > 0.76 + rag(0, 6, 1.4) + rag(2, 7, 1.4)), WHITE, slot)

    c = rig.at["head"] / k
    q = (p - c) / shape.head
    hx, hy, hz = np.abs(q[:, 0]), q[:, 1], q[:, 2]
    jag = (rag(2, 12, 0.8) + rag(0, 13, 0.8)) / shape.head
    skull = part == "head"
    slot = np.where(skull & (hy < np.where(hz < -0.17, 0.0, -0.034) + jag * 0.6), WHITE, slot)
    slot = np.where(part == "cheek", np.where(hy < 0.005, WHITE, COAT), slot)
    slot = np.where(part == "jaw", WHITE, slot)
    slot = np.where(skull & (hy > 0.09) & (hz > -0.06), DEEP, slot)
    # A dark line from the eye down to the muzzle.
    slot = np.where(skull & (hz < -0.175) & (hz > -0.235) & (np.abs(hy - 0.004) < 0.016) & (np.abs(n[:, 0]) > 0.4), DARK, slot)
    slot = np.where(part == "nose", NOSE, slot)
    slot = np.where(part == "teeth", TOOTH, slot)
    slot = np.where((part == "jaw") & (hy > -0.072) & (hz < -0.13), DARK, slot)
    slot = np.where((part == "jaw") & (n[:, 1] > 0.6) & (hz < -0.13), MOUTH, slot)
    slot = np.where(skull & (n[:, 1] < -0.6) & (hz < -0.20), MOUTH, slot)
    back, inside = is_("ear_l", "ear_r"), is_("earin_l", "earin_r")
    slot = np.where(back, np.where(hy > 0.15, DARK, COAT), slot)
    slot = np.where(inside, WHITE, slot)

    form = 1.0 + 0.07 * n[:, 1] - 0.14 * inner
    form -= 0.13 * np.clip((0.54 - y) / 0.08, 0, 1) * (trunk & (n[:, 1] < -0.3))
    form -= 0.08 * np.clip((y - 0.62) / 0.10, 0, 1) * legs
    side = np.char.startswith(axis, "x")
    flow = np.tile(V(0, -0.30, 0.95), (len(p), 1))
    flow[legs | tail] = V(0, -0.9, 0.43)
    flow[ru | (part == "cheek")] = V(0, -0.60, 0.80)
    flow[head & ~(part == "cheek")] = V(0, -0.1, 1.0)
    flow[np.char.startswith(axis, "z")] = V(0, -1, 0)
    flow[np.char.startswith(axis, "y")] = V(0, 0, 1)
    across = np.tile(V(1, 0, 0), (len(p), 1))
    across[side] = np.stack([np.zeros(side.sum()), flow[side][:, 2], -flow[side][:, 1]], -1)
    strokes = fur(p * k, flow, across, 5, 3.0, 0.5)
    shade = steps(form + 0.075 * strokes * np.where(trunk | tail, 1.0, 0.5) + 0.05 * clumps(p * k, 5, 9))
    shade = np.where(slot == DARK, np.where(strokes > 0, 1.22, 1.0), shade)
    shade = np.where(part == "nose", np.where(n[:, 1] > 0.5, 1.5, 0.9), shade)
    shade = np.where(part == "teeth", 1.0, shade)
    shade = np.where(slot == MOUTH, np.where((hx < 0.03) & (part == "jaw"), 1.25, 0.66), shade)
    e = np.abs(hx - 0.092)
    shade = np.where(inside, np.where((e < 0.030 * np.clip((0.26 - hy) / 0.14, 0, 1)) & (hy > 0.075), 0.42, 0.86), shade)
    skin.paint(slot, shade)

    legend = {"k": (BLACK, 1.0), "O": (IRIS, 1.05), "g": (GLINT, 1.0), "c": (COAT, 0.86), "d": (COAT, 0.52)}
    for eye in ("eye_l", "eye_r"):
        skin.paint_decal(eye, ["kkk", "kOk"], legend)
    for lid in ("lid_l", "lid_r"):
        skin.paint_decal(lid, ["ccc", "ddd"], legend)


def make(name="fox", colours=COLOURS, shape=SHAPE, size=SIZE, palette=PALETTE, wide=1.0, tip=None):
    rig = canine.skeleton(shape)
    mesh = canine.body(rig, shape, ear=wide)
    rig.resize(mesh, size)
    skin = Skin(mesh, bias={"*": (1.15, 1.0, 1.0)})
    paint(skin, rig, shape, size)
    if tip:
        # The brush ends dark in place of white.
        t = skin.t
        end = (t.part == "tail") & (skin.slot[t.y, t.x] == WHITE)
        skin.slot[t.y[end], t.x[end]] = DARK
        skin.shade[t.y[end], t.x[end]] *= 0.5
    return Model(name, rig, mesh, skin, palette, colours, canine.clips(shape))
