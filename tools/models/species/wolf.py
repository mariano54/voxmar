"""The grey wolf: a deep ruff, a tucked waist, a dark saddle, and pale cheeks and legs."""

import numpy as np

from family import canine
from kit.model import Model
from kit.skin import TEXELS, Skin, clumps, fur, hashed, ragged, steps
from kit.xf import V

COAT, UNDER, SADDLE, TAN, PALE, DARK, NOSE, MOUTH, TOOTH, IRIS, BLACK, GLINT, CLAW = range(13)
PALETTE = [
    {"name": "coat", "of": 0},
    {"name": "under", "of": 1},
    {"name": "saddle", "of": 0, "tint": [0.58, 0.56, 0.58], "plain": 0.35},
    {"name": "tan", "of": 0, "tint": [1.17, 1.07, 0.93], "plain": 0.3},
    {"name": "pale", "of": 1, "tint": [1.03, 1.02, 1.00], "plain": 1.0},
    {"name": "dark", "of": 0, "tint": [0.34, 0.33, 0.36], "plain": 0.4},
    {"name": "nose", "rgb": [34, 30, 34]},
    {"name": "mouth", "rgb": [150, 58, 62]},
    {"name": "tooth", "rgb": [238, 230, 206]},
    {"name": "iris", "rgb": [236, 172, 44]},
    {"name": "black", "rgb": [24, 21, 26]},
    {"name": "glint", "rgb": [255, 250, 232]},
    {"name": "claw", "rgb": [52, 47, 48]},
]
COLOURS = [[132, 129, 126], [208, 199, 184], [42, 42, 46]]


def paint(skin, rig, shape, k=1.0):
    t = skin.t
    p, n, part, axis = t.pos / k, t.normal, t.part, t.axis
    x, y, z = np.abs(p[:, 0]), p[:, 1], p[:, 2]
    slot = np.full(len(p), COAT)
    legs = np.char.find(part, "_leg") >= 0
    hind = legs & (z > 0)
    paws = np.char.find(part, "_paw") >= 0
    is_ = lambda *names: np.isin(part, names)
    trunk = is_("trunk", "ruff")
    head = is_("head", "cheek", "jaw")
    ru = part == "ruff"
    tail = part == "tail"

    # The coat from the back down: a dark saddle, grey sides, a pale belly, its zones
    # meeting in short teeth of fur.
    edge = ragged(p, 2, 1, 0.8, 2.0) + clumps(p, 9, 3) * 0.020
    front = np.clip((-z - 0.05) / 0.35, 0, 1)
    slot = np.where(trunk & (y > 0.715 + 0.055 * front + edge), SADDLE, slot)
    slot = np.where(trunk & (y < 0.555 + 0.06 * front + edge), UNDER, slot)
    # The ruff: a pale throat and bib, and dark tips along its cut edge over the shoulder.
    slot = np.where(ru & (y < 0.70 + 0.55 * np.clip(-z - 0.40, 0, 1) + edge), UNDER, slot)
    slot = np.where(ru & (z > -0.262 + ragged(p, 1, 4, 1.0)) & (y > 0.66), DARK, slot)
    # Legs: tan down the outside from the elbow and the thigh's edge, pale within.
    inner = legs & (np.sign(p[:, 0]) != np.sign(n[:, 0])) & (np.abs(n[:, 0]) > 0.5)
    down = ragged(p, 2, 6, 1.6) + ragged(p, 0, 5, 1.0)
    slot = np.where(legs & (y < 0.44 + down), TAN, slot)
    slot = np.where(legs & (inner | (y < 0.26 + down)), UNDER, slot)
    slot = np.where(paws, UNDER, slot)
    # Tail: dark along the top and at the tip, pale beneath.
    root, end = rig.at["tail1"] / k, rig.tip["tail4"] / k
    d = (end - root) / np.linalg.norm(end - root)
    over = (p - root) @ np.cross(V(1, 0, 0), d) * -1
    slot = np.where(tail & (over < -0.035 + edge * 0.6), UNDER, slot)
    slot = np.where(tail & (over > 0.030 + edge * 0.6) & (y > 0.58), SADDLE, slot)
    slot = np.where(tail & (y < 0.47 + ragged(p, 0, 8, 1.6) + ragged(p, 2, 9, 1.0)), DARK, slot)

    # The head, from its own middle.
    c = rig.at["head"] / k
    q = (p - c) / shape.head
    hx, hy, hz = np.abs(q[:, 0]), q[:, 1], q[:, 2]
    jag = ragged(p, 2, 12, 0.9) + ragged(p, 0, 13, 0.9)
    skull = part == "head"
    muzzle = skull & (hz < -0.17)
    slot = np.where(skull, COAT, slot)
    slot = np.where(skull & (hz > -0.05) & (hy > 0.02 + jag), SADDLE, slot)
    slot = np.where(muzzle, np.where(hz > -0.33, TAN, PALE), slot)
    slot = np.where(skull & (hy < np.where(hz < -0.17, 0.004, -0.030) + jag * 0.5), PALE, slot)
    slot = np.where(skull & (n[:, 1] > 0.4) & (hx < 0.032) & (hz < 0.0), SADDLE, slot)
    # A pale spot over each eye, which shows its mood across a field.
    slot = np.where(skull & (hy > 0.070) & (hx > 0.050) & (hx < 0.105) & (hz < -0.085) & (hy < 0.108), UNDER, slot)
    slot = np.where(part == "cheek", np.where(hy < -0.02, UNDER, COAT), slot)
    slot = np.where(part == "jaw", PALE, slot)
    slot = np.where(part == "nose", NOSE, slot)
    slot = np.where(part == "teeth", TOOTH, slot)
    # The mouth: its roof, the tongue on the jaw, dark lips.
    slot = np.where((part == "jaw") & (hy > -0.072) & (hz < -0.13), DARK, slot)
    slot = np.where((part == "jaw") & (n[:, 1] > 0.6) & (hz < -0.13), MOUTH, slot)
    slot = np.where(skull & (n[:, 1] < -0.6) & (hz < -0.20), MOUTH, slot)
    # Ears: tan backs with dark edges, pale tufts within.
    back = is_("ear_l", "ear_r")
    inside = is_("earin_l", "earin_r")
    slot = np.where(back, np.where(hy > 0.165, DARK, TAN), slot)
    slot = np.where(inside, UNDER, slot)

    # Shade: the form (lighter above, darker under and between the legs), then strokes of
    # fur lying back and down, on the legs straight down.
    form = 1.0 + 0.07 * n[:, 1]
    form -= 0.15 * np.clip((0.54 - y) / 0.10, 0, 1) * (trunk & (n[:, 1] < -0.3))
    form -= 0.14 * inner
    form += 0.10 * np.clip((0.68 - y) / 0.10, 0, 1) * (trunk & (slot == COAT))
    # The coat darkens up to the saddle, so the two do not part along a hard line.
    form -= 0.24 * np.clip((y - 0.66) / 0.06, 0, 1) * (trunk & (slot == COAT))
    # A leg's top, deep in the body's coat, takes its colour; the thigh swells to the light.
    form -= 0.12 * np.clip((y - 0.60) / 0.10, 0, 1) * legs
    form += 0.10 * (hind & (y > 0.44) & (y < 0.60) & (np.abs(n[:, 0]) > 0.5) & ~inner)
    form -= 0.10 * (legs & (np.abs(y - 0.245) < 0.02) & (z > 0))
    side = np.char.startswith(axis, "x")
    flow = np.tile(V(0, -0.30, 0.95), (len(p), 1))
    flow[legs | tail] = V(0, -0.98, 0.2)
    flow[ru | (part == "cheek")] = V(0, -0.60, 0.80)
    flow[head & ~(part == "cheek")] = V(0, -0.1, 1.0)
    flow[np.char.startswith(axis, "z")] = V(0, -1, 0)
    flow[np.char.startswith(axis, "y")] = V(0, 0, 1)
    across = np.tile(V(1, 0, 0), (len(p), 1))
    across[side] = np.stack([np.zeros(side.sum()), flow[side][:, 2], -flow[side][:, 1]], -1)
    strokes = fur(p, flow, across, 5, 5.0, 0.66)
    big = np.where(trunk | tail | (part == "cheek"), 1.0, np.where(legs & (y > 0.40), 0.9, 0.55))
    shade = form + 0.070 * strokes * big + 0.075 * clumps(p, 9, 9)
    # The ruff's cut edge catches the light, with its shadow on the shoulder behind.
    shade += 0.12 * (ru & (slot != UNDER) & (z > -0.32) & (z < -0.262) & (y > 0.5))
    shade -= 0.14 * ((part == "trunk") & (z > -0.24) & (z < -0.17) & (y > 0.48) & (y < 0.80))
    # The bib falls into the shade of the mane toward its cut edge.
    shade -= 0.20 * np.clip((z + 0.36) / 0.10, 0, 1) * (ru & (slot == UNDER))
    shade = steps(shade)
    shade = np.where(part == "nose", np.where(n[:, 1] > 0.5, 1.5, 0.9), shade)
    shade = np.where(part == "teeth", 1.0, shade)
    shade = np.where(slot == MOUTH, np.where((hx < 0.03) & (part == "jaw"), 1.25, 0.66), shade)
    # An ear's inside: deep in the middle, its rim pale.
    e = np.abs(hx - 0.092)
    shade = np.where(inside, np.where((e < 0.028 * np.clip((0.215 - hy) / 0.12, 0, 1)) & (hy > 0.075), 0.46, 0.84), shade)
    # Toes parted by dark lines, claws at the tips.
    t0 = np.where(z < 0, rig.at["fr_toe"][2], rig.at["hr_toe"][2]) / k
    fx = np.abs(np.abs(p[:, 0]) - 0.105) * TEXELS
    front = paws & (z < t0 - 0.03)
    shade = np.where(front & (fx < 0.5) & (y < 0.055), 0.62, shade)
    slot = np.where(paws & (z < t0 - 0.074) & (y < 0.03) & (fx >= 0.5), CLAW, slot)
    skin.paint(slot, shade)

    legend = {"k": (BLACK, 1.0), "O": (IRIS, 1.05), "g": (GLINT, 1.0), "t": (TAN, 0.9), "c": (TAN, 0.86), "d": (TAN, 0.55)}
    # From the outer corner in on its right, the other way round on its left.
    skin.paint_decal("eye_r", ["kkk", "kOk"], legend)
    skin.paint_decal("eye_l", ["kkk", "kOk"], legend)
    for lid in ("lid_l", "lid_r"):
        skin.paint_decal(lid, ["ccc", "ddd"], legend)


SHAPE = canine.Shape(girth=1.14, ruff=1.30, tail=1.30, muzzle=0.78, snout=1.22, head=1.13, broad=1.12, haunch=1.20, bone=1.16, ears=0.94)


def make(name="wolf", colours=COLOURS, shape=SHAPE, size=1.0, palette=PALETTE):
    rig = canine.skeleton(shape)
    mesh = canine.body(rig, shape)
    rig.resize(mesh, size)
    skin = Skin(mesh, bias={"*": (1.15, 1.0, 1.0)})
    paint(skin, rig, shape, size)
    return Model(name, rig, mesh, skin, palette, colours, canine.clips(shape))
