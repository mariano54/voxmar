"""The brown bear: dark legs, a grizzled hump, a tan muzzle."""

import numpy as np

from family import ursine
from kit.model import Model
from kit.skin import Skin, clumps, fur, ragged, steps
from kit.xf import V

COAT, UNDER, GRIZZLE, DARK, MUZZLE, NOSE, MOUTH, TOOTH, IRIS, BLACK, CLAW, GLINT = range(12)
PALETTE = [
    {"name": "coat", "of": 0},
    {"name": "under", "of": 0, "tint": [0.76, 0.74, 0.74], "plain": 0.6},
    {"name": "grizzle", "of": 1, "tint": [1.20, 1.16, 1.10], "plain": 0.4},
    {"name": "dark", "of": 0, "tint": [0.56, 0.54, 0.56], "plain": 0.6},
    {"name": "muzzle", "of": 1, "tint": [1.36, 1.38, 1.40], "plain": 0.6},
    {"name": "nose", "rgb": [36, 28, 28]},
    {"name": "mouth", "rgb": [158, 62, 64]},
    {"name": "tooth", "rgb": [236, 226, 196]},
    {"name": "iris", "rgb": [186, 112, 44]},
    {"name": "black", "rgb": [22, 17, 18]},
    {"name": "claw", "rgb": [74, 62, 52]},
    {"name": "glint", "rgb": [255, 246, 226]},
]
COLOURS = [[112, 74, 45], [124, 88, 58], [40, 30, 25]]


def paint(skin, rig):
    t = skin.t
    p, n, part, axis = t.pos, t.normal, t.part, t.axis
    y, z = p[:, 1], p[:, 2]
    legs = np.char.find(part, "_leg") >= 0
    paws = np.char.find(part, "_paw") >= 0
    is_ = lambda *names: np.isin(part, names)
    trunk = is_("trunk", "shag")
    inner = legs & (np.sign(p[:, 0]) != np.sign(n[:, 0])) & (np.abs(n[:, 0]) > 0.5)
    slot = np.full(len(p), COAT)
    edge = ragged(p, 2, 1, 2.0) + clumps(p, 9, 3) * 0.05
    # Pale tips over the hump and along the back, dark legs, a dark belly.
    slot = np.where(trunk & (y > 1.10 + 0.10 * np.abs(z + 0.36) + edge) & (z < 0.40), GRIZZLE, slot)
    slot = np.where(trunk & (y < 0.60 + edge), UNDER, slot)
    slot = np.where((legs & (y < 0.50 + edge)) | paws | inner, DARK, slot)
    slot = np.where(legs & (y >= 0.42) & (y < 0.62 + edge) & ~inner, UNDER, slot)
    slot = np.where(legs & (y < 0.42 + edge) | paws, DARK, slot)

    q = p - rig.at["head"]
    hx, hy, hz = np.abs(q[:, 0]), q[:, 1], q[:, 2]
    jag = ragged(p, 2, 12, 1.0) + ragged(p, 0, 13, 1.0)
    skull = part == "head"
    slot = np.where(skull & (hy > 0.14 + jag) & (hz > -0.18), GRIZZLE, slot)
    slot = np.where(skull & (hz < -0.235 + jag * 0.5), MUZZLE, slot)
    slot = np.where((part == "jaw"), np.where(hz < -0.20, MUZZLE, UNDER), slot)
    slot = np.where(part == "nose", NOSE, slot)
    slot = np.where(part == "teeth", TOOTH, slot)
    slot = np.where((part == "jaw") & (hy > -0.118) & (hz < -0.20), DARK, slot)
    slot = np.where((part == "jaw") & (n[:, 1] > 0.6) & (hz < -0.18), MOUTH, slot)
    slot = np.where(skull & (n[:, 1] < -0.6) & (hz < -0.29), MOUTH, slot)
    slot = np.where(part == "claw", CLAW, slot)
    ear = is_("ear_l", "ear_r", "earin_l", "earin_r")
    inside = is_("earin_l", "earin_r")
    slot = np.where(ear, np.where(inside, MUZZLE, UNDER), slot)

    form = 1.0 + 0.08 * n[:, 1] - 0.12 * inner
    form -= 0.15 * np.clip((0.56 - y) / 0.10, 0, 1) * trunk
    form += 0.07 * np.clip((y - 0.95) / 0.25, 0, 1) * trunk
    form -= 0.10 * np.clip((y - 0.86) / 0.10, 0, 1) * legs
    side = np.char.startswith(axis, "x")
    flow = np.tile(V(0, -0.62, 0.78), (len(p), 1))
    flow[legs] = V(0, -0.98, 0.2)
    flow[skull] = V(0, -0.15, 0.98)
    flow[np.char.startswith(axis, "z")] = V(0, -1, 0)
    flow[np.char.startswith(axis, "y")] = V(0, 0, 1)
    across = np.tile(V(1, 0, 0), (len(p), 1))
    across[side] = np.stack([np.zeros(side.sum()), flow[side][:, 2], -flow[side][:, 1]], -1)
    strokes = fur(p, flow, across, 5, 5.0, 0.30)
    big = np.where(trunk | (legs & (y > 0.45)), 1.0, 0.65)
    shade = steps(form + 0.105 * strokes * big + 0.075 * clumps(p, 10, 9))
    shade = np.where(part == "nose", np.where(n[:, 1] > 0.5, 1.6, 0.9), shade)
    shade = np.where(part == "teeth", 1.0, shade)
    shade = np.where(slot == MOUTH, np.where((hx < 0.045) & (part == "jaw"), 1.2, 0.6), shade)
    shade = np.where(inside, np.where(hx > 0.155, 0.52, 0.8), shade)
    skin.paint(slot, shade)
    legend = {"k": (BLACK, 1.0), "O": (IRIS, 1.15), "g": (GLINT, 1.0), "c": (COAT, 0.9), "d": (COAT, 0.52), "u": (UNDER, 0.8)}
    skin.paint_decal("eye_r", ["gk", "Ok"], legend)
    skin.paint_decal("eye_l", ["kg", "kO"], legend)
    for lid in ("lid_l", "lid_r"):
        skin.paint_decal(lid, ["cc", "dd"], legend)


def make():
    rig = ursine.skeleton()
    mesh = ursine.body(rig)
    skin = Skin(mesh, bias={"*": (1.15, 1.0, 1.0)})
    paint(skin, rig)
    return Model("brown_bear", rig, mesh, skin, PALETTE, COLOURS, ursine.clips())
