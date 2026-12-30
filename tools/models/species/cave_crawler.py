"""The cave crawler: soot-black plates edged in dull red, red eyes that shine in the dark."""

import numpy as np

from family import arachnid
from kit.model import Model
from kit.skin import Skin, clumps, fur, hashed, ragged, steps
from kit.xf import V

PLATE, FLESH, EDGE, BELLY, EYE, EYE_DARK, FANG, SPINE, GLEAM = range(9)
PALETTE = [
    {"name": "plate", "of": 0},
    {"name": "flesh", "of": 1},
    {"name": "edge", "of": 1, "tint": [1.45, 1.0, 0.95]},
    {"name": "belly", "of": 0, "tint": [1.55, 1.45, 1.35]},
    {"name": "eye", "rgb": [255, 52, 30], "glow": 1.0},
    {"name": "socket", "rgb": [14, 10, 12]},
    {"name": "fang", "rgb": [196, 178, 150]},
    {"name": "spine", "of": 1, "tint": [0.62, 0.55, 0.60]},
    {"name": "gleam", "rgb": [255, 196, 150], "glow": 1.0},
]
COLOURS = [[64, 56, 58], [120, 46, 42]]


def paint(skin, rig, k=1.0):
    t = skin.t
    p, n, part, axis = t.pos / k, t.normal, t.part, t.axis
    x, y, z = np.abs(p[:, 0]), p[:, 1], p[:, 2]
    slot = np.zeros(len(p), int)
    legs = np.char.find(part, "_leg") >= 0
    shield, abdomen, head = part == "shield", part == "abdomen", part == "head"
    jag = ragged(t.pos, 0, 3, 1.0) / k
    # Plates in bands across the abdomen, red skin showing where they part.
    band = np.mod((z - 0.10 + jag * 0.7 + 0.25 * x) / 0.095, 1.0)
    slot = np.where(abdomen & (band < 0.24) & (y > 0.27), FLESH, slot)
    slot = np.where(abdomen & (y < 0.255 + jag), BELLY, slot)
    slot = np.where(shield & (np.abs(z + 0.045 + jag) < 0.018) & (y > 0.30), FLESH, slot)
    slot = np.where(shield & ((z < -0.235) | (y < 0.262)), EDGE, slot)
    slot = np.where(shield & (n[:, 1] < -0.5), BELLY, slot)
    slot = np.where(head, PLATE, slot)
    slot = np.where(legs, PLATE, slot)
    # Joints red, tips bone.
    slot = np.where(legs & ((np.abs(y - 0.565) < 0.045) | (np.abs(y - 0.20) < 0.03)), FLESH, slot)
    slot = np.where(legs & (y < 0.055), FANG, slot)
    slot = np.where(part == "fang", np.where(y < 0.235, FANG, EDGE), slot)
    slot = np.where(part == "palp", FLESH, slot)
    slot = np.where(part == "spine", SPINE, slot)
    form = 1.0 + 0.14 * n[:, 1] - 0.10 * (n[:, 1] < -0.4)
    grain = clumps(t.pos, 5, 4) * 0.09 + (hashed(np.floor(t.pos[:, 0] * 32), np.floor(t.pos[:, 1] * 32), np.floor(t.pos[:, 2] * 32), np.full(len(p), 9)) > 0.86) * 0.16
    # Each plate lighter along its front edge.
    lip = abdomen & (band > 0.24) & (band < 0.44)
    shade = steps(form + grain + 0.24 * lip + 0.18 * (shield & (n[:, 1] > 0.6)))
    shade = np.where(part == "fang", np.where(y < 0.235, 0.85 + 0.9 * np.clip((0.235 - y) / 0.15, 0, 1), 1.0), shade)
    skin.paint(slot, shade)
    s, e, g = (EYE_DARK, 1.0), (EYE, 1.0), (GLEAM, 1.0)
    skin.paint_decal("eyes", ["seseses"[:7], "sgesegs", "ssessse"[:3] + "e" + "sss"], {"s": s, "e": e, "g": g})


def make():
    rig = arachnid.skeleton()
    mesh = arachnid.body(rig)
    skin = Skin(mesh)
    paint(skin, rig)
    return Model("cave_crawler", rig, mesh, skin, PALETTE, COLOURS, arachnid.finish(rig, arachnid.clips()))
