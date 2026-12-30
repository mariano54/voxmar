"""The ember salamander: a coal with legs. Black crust, and where it cracks, fire."""

import numpy as np

from family import sprawl
from kit.actions import pose
from kit.anim import Clip
from kit.model import Model
from kit.skin import Skin, clumps, hashed, steps
from kit.xf import V

CRUST, EMBER, HOT, ASH, EYE, DARK, MOUTH, BELLY = range(8)
PALETTE = [
    {"name": "crust", "of": 0}, {"name": "ember", "of": 1, "glow": 1.0}, {"name": "hot", "of": 2, "glow": 1.0}, {"name": "ash", "of": 0, "tint": [2.0, 1.9, 1.9]},
    {"name": "eye", "rgb": [255, 236, 130], "glow": 1.0}, {"name": "dark", "rgb": [18, 10, 10]}, {"name": "mouth", "rgb": [255, 120, 40], "glow": 1.0}, {"name": "belly", "of": 1, "tint": [0.62, 0.42, 0.42], "glow": 0.35},
]
COLOURS = [[52, 40, 42], [236, 104, 28], [255, 208, 96]]
SIZE = 0.46


def flames(m, r):
    """A crest of little fires down its back and tail."""
    for z, y, h, bone in ((-0.30, 0.335, 0.10, "chest"), (-0.12, 0.345, 0.14, "chest"), (0.07, 0.345, 0.15, "spine1"), (0.26, 0.34, 0.13, "pelvis"), (0.46, 0.30, 0.13, "tail1"), (0.72, 0.26, 0.11, "tail2"), (0.97, 0.20, 0.09, "tail3")):
        m.tuft("flame", [V(-0.035, y, z), V(0, y, z - 0.055), V(0.035, y, z), V(0, y, z + 0.06)], V(0, y + h, z + 0.10), bone)


BUILD = sprawl.Build(
    pelvis=(0.24, 0.34), spine=(0.25, 0.06), chest=(0.25, -0.22), neck=(0.25, -0.40), head=(0.26, -0.52), jaw_at=(-0.045, -0.02), tail=[(0.24, 0.48), (0.21, 0.76), (0.15, 1.02), (0.09, 1.28), (0.06, 1.55)],
    trunk=[(0.52, 0.30, 0.16, 0.085), (0.38, 0.345, 0.12, 0.155, dict(up=0.6, tuck=0.9)), (0.10, 0.36, 0.095, 0.185, dict(up=0.58, tuck=0.92)), (-0.16, 0.355, 0.10, 0.175, dict(up=0.58, tuck=0.92)), (-0.32, 0.335, 0.135, 0.145, dict(up=0.6)), (-0.44, 0.32, 0.165, 0.12)],
    skull=[(0.08, 0.055, -0.08, 0.115), (-0.03, 0.085, -0.06, 0.160, dict(flat=0.7, up=0.5, low=0.2)), (-0.16, 0.080, -0.045, 0.165, dict(flat=0.7, up=0.45, low=0.2)), (-0.28, 0.035, -0.04, 0.120, dict(flat=0.75, up=0.5, low=0.2)), (-0.34, 0.005, -0.035, 0.065, dict(flat=0.8))],
    jaw=[(-0.02, -0.045, -0.105, 0.135, dict(flat=0.95)), (-0.18, -0.042, -0.090, 0.140, dict(flat=0.95)), (-0.32, -0.036, -0.060, 0.070, dict(flat=0.95))],
    tail_wide=[(0.0, 0.085, 0.07, 0.07), (0.8, 0.080, 0.068, 0.065), (1.8, 0.060, 0.055, 0.050), (2.8, 0.036, 0.036, 0.034), (3.95, 0.006, 0.006, 0.006)],
    fore=[(0.13, 0.22, -0.26), (0.26, 0.25, -0.24), (0.31, 0.10, -0.27), (0.33, 0.025, -0.30), (0.35, 0.01, -0.39)], hind=[(0.13, 0.22, 0.34), (0.27, 0.26, 0.30), (0.32, 0.10, 0.36), (0.33, 0.025, 0.33), (0.35, 0.01, 0.24)],
    fore_wide=(0.050, 0.044, 0.034, 0.034), hind_wide=(0.056, 0.048, 0.036, 0.034), toes=(4, 0.075, 0.016),
    eye=((0.150, 0.066, -0.05), (0.146, 0.052, -0.17), (0.166, 0.010, -0.05), (0.160, 0.006, -0.17)), extra=flames,
)


def cast(zero, tails):
    """It swells, fires standing up along it, and throws the heat at you."""
    z = pose(zero, {f"{n}.yaw": 0 for n in tails})
    z["pelvis.size"] = 1.0
    coil = pose({"pelvis.z": 0.10, "chest.pitch": 24, "chest.y": 0.03, "neck1.pitch": 20, "head.pitch": -6, "jaw": 12, "pelvis.size": 1.12}, {f"{n}.pitch": -10 for n in tails})
    return Clip("cast", 1.05, False, [
        (0.0, pose(z, {f"{n}.pitch": 0 for n in tails})), (0.20, coil), (0.36, pose(coil, {"jaw": 22, "pelvis.size": 1.16, "chest.pitch": 28})), (0.43, {"pelvis.z": -0.24, "chest.pitch": -4, "chest.y": 0, "neck1.pitch": -2, "head.pitch": 6, "jaw": 60, "pelvis.size": 0.96}),
        (0.58, {"pelvis.z": -0.20, "jaw": 52, "head.pitch": 2, "pelvis.size": 0.97}), (0.76, {"pelvis.z": -0.08, "jaw": 10}), (1.05, pose(z, {f"{n}.pitch": 0 for n in tails})),
    ], meta={"strike": 0.39, "recover": 0.62})


def paint(skin, k):
    p, n, part, axis = sprawl.paint_ground(skin, k)
    is_ = lambda *q: np.isin(part, q)
    legs = np.char.find(part, "_leg") >= 0
    slot = np.zeros(len(p), int)
    # Plates of crust, fire in the seams between: brighter where they gape.
    at = p * 6.0
    base = np.floor(at)
    near, second = np.full(len(p), 9.0), np.full(len(p), 9.0)
    for i in range(27):
        c = base + np.array([i % 3, i // 3 % 3, i // 9]) - 1
        o = c + np.stack([hashed(c[:, 0], c[:, 1], c[:, 2], np.full(len(p), q)) for q in (1, 2, 3)], -1)
        d = np.linalg.norm(at - o, axis=1)
        second = np.where(d < near, near, np.minimum(second, d))
        near = np.minimum(near, d)
    seam = second - near
    slot = np.where(seam < 0.115, EMBER, slot)
    slot = np.where(seam < 0.035, HOT, slot)
    slot = np.where((slot == CRUST) & (n[:, 1] > 0.5) & (clumps(skin.t.pos, 3, 5) > 0.45), ASH, slot)
    slot = np.where((is_("trunk", "jaw") & (n[:, 1] < -0.5)), BELLY, slot)
    slot = np.where(is_("flame"), np.where(p[:, 1] - 0.30 + 0.20 * np.clip(p[:, 2] - 0.3, 0, 2) > 0.09, HOT, EMBER), slot)
    slot = np.where(is_("jaw") & (n[:, 1] > 0.6) | is_("head") & (n[:, 1] < -0.6), MOUTH, slot)
    slot = np.where(is_("toe"), ASH, slot)
    shade = steps(1.0 + 0.14 * n[:, 1] + 0.12 * clumps(skin.t.pos, 3, 8) - 0.06 * legs)
    skin.paint(slot, np.where((slot == EMBER) | (slot == HOT) | (slot == MOUTH), 1.0, shade))
    q = {"e": (EYE, 1.0), "k": (DARK, 1.0), "c": (CRUST, 1.2), "d": (CRUST, 0.8)}
    skin.paint_decal("eye_r", ["ke", "kk"], q)
    skin.paint_decal("eye_l", ["ek", "kk"], q)
    for lid in ("lid_l", "lid_r"):
        skin.paint_decal(lid, ["cc", "dd"], q)


def make():
    rig = sprawl.skeleton(BUILD)
    mesh = sprawl.body(rig, BUILD)
    rig.resize(mesh, SIZE)
    skin = Skin(mesh)
    paint(skin, SIZE)
    return Model("ember_salamander", rig, mesh, skin, PALETTE, COLOURS, sprawl.clips(rig, stride=0.46, seconds=0.46, lies=0.40, attack=cast))
