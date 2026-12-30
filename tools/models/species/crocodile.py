"""The crocodile: three blocks of patience, armoured in rows, most of it jaw and tail."""

import numpy as np

from family import sprawl
from kit.model import Model
from kit.skin import Skin, clumps, ragged, steps
from kit.xf import V

HIDE, BELLY, SCUTE, BAND, TOOTH, MOUTH, EYE, SLIT, CLAW = range(9)
PALETTE = [
    {"name": "hide", "of": 0}, {"name": "belly", "of": 1}, {"name": "scute", "of": 0, "tint": [0.66, 0.68, 0.70]}, {"name": "band", "of": 2, "tint": [1.25, 1.25, 1.20]}, {"name": "tooth", "rgb": [238, 230, 200]},
    {"name": "mouth", "rgb": [206, 146, 122]}, {"name": "eye", "rgb": [222, 190, 60]}, {"name": "slit", "rgb": [18, 16, 12]}, {"name": "claw", "rgb": [46, 42, 34]},
]
COLOURS = [[92, 102, 62], [204, 192, 144], [44, 50, 34]]


def armour(m, r):
    # Two rows of keeled scutes down the back, one down the tail.
    for i, z in enumerate(np.arange(-0.42, 0.62, 0.115)):
        bone = "chest" if z < -0.2 else "spine1" if z < 0.25 else "pelvis"
        y = 0.425 - 0.10 * abs(z - 0.05) ** 1.5
        for x in (-0.105, 0.105):
            m.tuft("scute", [V(x - 0.035, y, z), V(x, y, z - 0.045), V(x + 0.035, y, z), V(x, y, z + 0.05)], V(x * 1.03, y + 0.050, z + 0.035), bone)
    for i, z in enumerate(np.arange(0.74, 1.95, 0.125)):
        n = 1 + int(np.clip((z - 0.66) / 0.36, 0, 3))
        y = 0.385 - 0.20 * (z - 0.70)
        m.tuft("scute", [V(-0.03, y, z), V(0, y, z - 0.05), V(0.03, y, z), V(0, y, z + 0.055)], V(0, y + 0.085 - 0.02 * i / 9, z + 0.055), f"tail{n}")
    h = r.at["head"]
    for x in (-1, 1):
        # Teeth outside the closed mouth, up and down by turns; a knob over each eye and nostril.
        for i, z in enumerate(np.arange(-0.18, -0.74, -0.075)):
            w = np.interp(-z, [0.15, 0.36, 0.5, 0.74], [0.155, 0.118, 0.115, 0.085])
            b = h + V(x * w, -0.012, z)
            m.tuft("tooth", [b + V(-0.010, 0, 0), b + V(0, 0, -0.012), b + V(0.010, 0, 0), b + V(0, 0, 0.012)], b + V(x * 0.010, -0.052 if i % 2 else -0.036, 0), "head")
            b = h + V(x * w * 0.96, -0.020, z - 0.036)
            m.tuft("tooth", [b + V(-0.010, 0, 0), b + V(0, 0, -0.012), b + V(0.010, 0, 0), b + V(0, 0, 0.012)], b + V(x * 0.012, 0.046 if i % 2 else 0.032, 0), "jaw")
        b = h + V(x * 0.095, 0.105, -0.06)
        m.tuft("scute", [b + V(-0.04, 0, 0), b + V(0, 0, -0.06), b + V(0.04, 0, 0), b + V(0, 0, 0.06)], b + V(0, 0.045, 0.01), "head")
        b = h + V(x * 0.035, 0.032, -0.70)
        m.tuft("scute", [b + V(-0.022, 0, 0), b + V(0, 0, -0.03), b + V(0.022, 0, 0), b + V(0, 0, 0.04)], b + V(0, 0.022, 0), "head")


BUILD = sprawl.Build(
    pelvis=(0.28, 0.48), spine=(0.29, 0.10), chest=(0.29, -0.30), neck=(0.28, -0.52), head=(0.285, -0.68), jaw_at=(-0.05, 0.02), tail=[(0.28, 0.66), (0.24, 1.00), (0.18, 1.34), (0.12, 1.68), (0.07, 2.05)],
    trunk=[(0.68, 0.385, 0.16, 0.13), (0.50, 0.425, 0.105, 0.245, dict(flat=0.62, up=0.55, tuck=0.92)), (0.16, 0.44, 0.075, 0.300, dict(flat=0.62, up=0.52, tuck=0.94)), (-0.20, 0.435, 0.085, 0.285, dict(flat=0.62, up=0.52, tuck=0.94)), (-0.44, 0.405, 0.13, 0.225, dict(flat=0.62, up=0.55)), (-0.62, 0.38, 0.17, 0.18, dict(flat=0.62))],
    skull=[(0.10, 0.085, -0.10, 0.17, dict(flat=0.66)), (0.0, 0.110, -0.05, 0.205, dict(flat=0.62, up=0.5, low=0.2)), (-0.14, 0.095, -0.030, 0.175, dict(flat=0.62, up=0.45, low=0.2)), (-0.26, 0.050, -0.026, 0.125, dict(flat=0.66, up=0.5, low=0.2)), (-0.50, 0.036, -0.024, 0.112, dict(flat=0.7, up=0.5, low=0.2)), (-0.68, 0.036, -0.022, 0.100, dict(flat=0.7, up=0.5, low=0.2)), (-0.76, 0.012, -0.018, 0.055, dict(flat=0.8))],
    jaw=[(0.03, -0.045, -0.13, 0.17, dict(flat=0.95)), (-0.20, -0.030, -0.095, 0.135, dict(flat=0.95)), (-0.50, -0.028, -0.072, 0.105, dict(flat=0.95)), (-0.72, -0.024, -0.052, 0.060, dict(flat=0.95))],
    tail_wide=[(0.0, 0.135, 0.12, 0.12), (0.8, 0.105, 0.115, 0.105), (1.8, 0.066, 0.100, 0.082), (2.8, 0.038, 0.076, 0.055), (3.95, 0.008, 0.022, 0.014)],
    fore=[(0.20, 0.24, -0.34), (0.36, 0.25, -0.30), (0.40, 0.10, -0.34), (0.41, 0.03, -0.37), (0.43, 0.012, -0.48)], hind=[(0.20, 0.25, 0.46), (0.38, 0.28, 0.38), (0.42, 0.11, 0.48), (0.43, 0.03, 0.43), (0.45, 0.012, 0.31)],
    fore_wide=(0.080, 0.064, 0.050, 0.054), hind_wide=(0.098, 0.076, 0.056, 0.058), toes=(4, 0.11, 0.024),
    eye=((0.150, 0.150, -0.03), (0.140, 0.140, -0.13), (0.176, 0.088, -0.03), (0.160, 0.082, -0.13)), eye_at=((0.1, 0.2), (0.9, 0.2), (0.9, 1.0), (0.1, 1.0)), extra=armour, lids=0.25,
)


def make():
    rig = sprawl.skeleton(BUILD)
    mesh = sprawl.body(rig, BUILD)
    skin = Skin(mesh)
    p, n, part, axis = sprawl.paint_ground(skin, 1.0)
    is_ = lambda *q: np.isin(part, q)
    x, y, z = np.abs(p[:, 0]), p[:, 1], p[:, 2]
    legs = np.char.find(part, "_leg") >= 0
    jag = ragged(p, 1, 3, 1.4)
    slot = np.where(is_("trunk", "tail") & (np.mod((z + jag) / 0.30, 1) < 0.30) & (y > 0.18), BAND, HIDE)
    slot = np.where(is_("trunk") & (y < 0.165 + 0.02 * clumps(p, 6, 3)), BELLY, slot)
    slot = np.where(is_("tail") & (n[:, 1] < -0.4), BELLY, slot)
    slot = np.where(is_("jaw") & (n[:, 1] < 0.6), BELLY, slot)
    slot = np.where(is_("jaw") & (n[:, 1] > 0.6) | is_("head") & (n[:, 1] < -0.6), MOUTH, slot)
    slot = np.where(is_("scute"), SCUTE, slot)
    slot = np.where(is_("tooth"), TOOTH, slot)
    slot = np.where(is_("toe"), CLAW, slot)
    # Scales: a grid of little plates, each with a dark seam.
    u = np.where(np.char.startswith(axis, "x"), y, x)
    cell = (np.mod(z * 32, 4) < 1) | (np.mod(u * 32 + 2 * (np.floor(z * 8) % 2), 4) < 1)
    shade = 1.0 + 0.12 * n[:, 1] - 0.13 * (cell & ~is_("scute", "tooth", "toe") & (slot != MOUTH)) + 0.10 * clumps(p, 7, 9) - 0.05 * legs
    shade = np.where(is_("scute"), 1.0 + 0.35 * np.clip(n[:, 1], 0, 1), shade)
    skin.paint(slot, steps(shade))
    q = {"e": (EYE, 1.0), "k": (SLIT, 1.0), "c": (HIDE, 0.9), "d": (SCUTE, 0.8)}
    skin.paint_decal("eye_r", ["ek", "ek"], q)
    skin.paint_decal("eye_l", ["ke", "ke"], q)
    for lid in ("lid_l", "lid_r"):
        skin.paint_decal(lid, ["cc", "dd"], q)
    clips = sprawl.clips(rig, stride=0.62, seconds=0.92, run=(1.15, 0.40), bend=0.75, heavy=4, rolls=172, lies=0.45, attack=sprawl.bite(twist=110, reach=0.34))
    return Model("crocodile", rig, mesh, skin, PALETTE, COLOURS, clips)
