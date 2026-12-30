"""The bison: a hill of a shoulder in a shaggy dark cape, a low bearded head, slight
quarters behind."""

import numpy as np

from family import hoofed
from family.hide import Ground
from kit.actions import Carriage, pose
from kit.model import Model
from kit.parts import horn
from kit.skin import Skin, clumps, ragged, steps
from kit.xf import V

COAT, MANE, HORN, SADDLE, DARK, NOSE, MOUTH, BLACK, GLINT, HOOF = range(10)
PALETTE = [
    {"name": "coat", "of": 0},
    {"name": "mane", "of": 1},
    {"name": "horn", "of": 2, "tint": [1.5, 1.45, 1.4]},
    {"name": "saddle", "of": 0, "tint": [1.36, 1.34, 1.30], "plain": 0.5},
    {"name": "dark", "of": 1, "tint": [0.62, 0.60, 0.62], "plain": 0.8},
    {"name": "nose", "rgb": [36, 28, 28]},
    {"name": "mouth", "rgb": [140, 78, 76]},
    {"name": "black", "rgb": [20, 14, 14]},
    {"name": "glint", "rgb": [255, 246, 228]},
    {"name": "hoof", "rgb": [38, 32, 30]},
]
COLOURS = [[104, 70, 42], [66, 44, 30], [40, 34, 30]]


def extras(m, r):
    h = r.at["head"]
    for x in (-1, 1):
        P = lambda a, b, c: h + V(a * x, b, c)
        horn(m, "horn", [P(0.17, 0.13, 0.0), P(0.265, 0.155, 0.0), P(0.315, 0.235, -0.015), P(0.285, 0.325, -0.035)], [0.050, 0.044, 0.030, 0.0], "head", sides=5)
        # Locks of the cape over the forelegs, like breeches.
        for z, y, dy in ((-0.50, 0.72, -0.17), (-0.34, 0.70, -0.20), (-0.20, 0.72, -0.13)):
            m.tuft("mane", [V(x * 0.36, y + 0.05, z - 0.09), V(x * 0.38, y + 0.14, z), V(x * 0.36, y + 0.05, z + 0.09), V(x * 0.22, y, z)], V(x * 0.335, y + dy, z + 0.035), "chest")
    # The crown's mop, the beard.
    m.tuft("mane", [h + V(-0.17, 0.16, 0.02), h + V(0, 0.22, 0.10), h + V(0.17, 0.16, 0.02), h + V(0, 0.20, -0.10)], h + V(0, 0.33, 0.02), "head")
    m.tuft("mane", [h + V(-0.12, 0.17, -0.07), h + V(0, 0.22, 0.0), h + V(0.12, 0.17, -0.07), h + V(0, 0.10, -0.16)], h + V(0, 0.04, -0.235), "head")
    m.tuft("mane", [h + V(-0.075, -0.17, -0.12), h + V(0, -0.15, -0.26), h + V(0.075, -0.17, -0.12), h + V(0, -0.17, 0.02)], h + V(0, -0.40, -0.10), "jaw")
    m.tuft("mane", [V(-0.12, 0.74, -0.66), V(0, 0.80, -0.78), V(0.12, 0.74, -0.66), V(0, 0.70, -0.44)], V(0, 0.52, -0.56), "chest")


BUILD = hoofed.Build(
    pelvis=(1.12, 0.52), chest=(1.12, -0.32), neck=[(1.13, -0.58)], head=(1.03, -0.76),
    fore=[(0.96, -0.40), (0.68, -0.29), (0.37, -0.345), (0.095, -0.35), (0.03, -0.44)],
    hind=[(1.05, 0.52), (0.73, 0.37), (0.44, 0.61), (0.095, 0.54), (0.03, 0.45)], x=0.22, scapula=(1.36, -0.30),
    trunk=[
        (0.76, 1.19, 0.90, 0.07), (0.70, 1.27, 0.78, 0.21, dict(tuck=0.75)), (0.50, 1.315, 0.67, 0.285, dict(tuck=0.75)), (0.22, 1.34, 0.61, 0.325, dict(tuck=0.8)),
        (-0.04, 1.49, 0.57, 0.375, dict(flat=0.40, tuck=0.84)), (-0.26, 1.66, 0.55, 0.405, dict(flat=0.32, tuck=0.84)), (-0.44, 1.655, 0.60, 0.385, dict(flat=0.32, tuck=0.80)), (-0.60, 1.52, 0.72, 0.325, dict(flat=0.38, tuck=0.8)), (-0.70, 1.38, 0.84, 0.235),
    ],
    throat=[(0.5, 0.42, 0.30, 0.31), (1.0, 0.36, 0.28, 0.27), (1.8, 0.26, 0.24, 0.215)],
    skull=[
        (0.10, 0.17, -0.15, 0.15), (0.02, 0.215, -0.185, 0.205, dict(up=0.66, low=0.34)), (-0.09, 0.185, -0.185, 0.200, dict(flat=0.6, up=0.68, low=0.30, tuck=0.86)),
        (-0.20, 0.110, -0.165, 0.158, dict(flat=0.62, up=0.70, low=0.32, tuck=0.9)), (-0.32, 0.035, -0.145, 0.118, dict(flat=0.62, base=0.8, up=0.7, low=0.25, tuck=1.0)),
        (-0.40, 0.008, -0.135, 0.112, dict(flat=0.66, base=0.85, up=0.7, low=0.2, tuck=1.0)), (-0.46, -0.018, -0.125, 0.098, dict(flat=0.7, base=0.85, up=0.7, low=0.2, tuck=1.0)),
    ],
    jaw=[(-0.05, -0.155, -0.235, 0.125, dict(flat=0.9, base=0.6)), (-0.24, -0.142, -0.205, 0.088, dict(flat=0.9, base=0.6)), (-0.43, -0.128, -0.176, 0.070, dict(flat=0.9, base=0.6))],
    jaw_at=(-0.10, -0.07),
    nose=[(-0.445, -0.006, -0.094, 0.080, dict(flat=0.75, base=0.7)), (-0.480, -0.020, -0.088, 0.070, dict(flat=0.75, base=0.7))],
    eye=((0.200, 0.067, -0.09), (0.158, 0.0275, -0.20), (0.172, -0.074, -0.09), (0.142, -0.077, -0.20)), eye_at=((0.20, 0.10), (0.86, 0.14), (0.86, 0.74), (0.20, 0.70)), eye_size=(2, 2),
    ear=((0.185, 0.075, 0.04), (0.155, -0.045, 0.07), 0.048, 0.04),
    tail=[(1.23, 0.745), (1.00, 0.80), (0.76, 0.80), (0.56, 0.79)], tail_wide=[(0, 0.035, 0.035, 0.035), (1.0, 0.022, 0.022, 0.022), (2.0, 0.022, 0.022, 0.022), (2.3, 0.045, 0.042, 0.042), (2.97, 0.012, 0.012, 0.012)],
    fore_limb=[(0.10, 0.08, 0.18, 0.16), (0.75, 0.125, 0.215, 0.22), (1.3, 0.120, 0.165, 0.180), (1.82, 0.090, 0.105, 0.120), (2.15, 0.070, 0.078, 0.084), (2.85, 0.054, 0.056, 0.060), (3.05, 0.060, 0.063, 0.063), (3.35, 0.047, 0.045, 0.053), (3.97, 0.056, 0.053, 0.058)],
    hind_limb=[(0.0, 0.07, 0.19, 0.19), (0.40, 0.112, 0.215, 0.23), (0.85, 0.098, 0.140, 0.185), (1.25, 0.074, 0.092, 0.116), (1.75, 0.056, 0.058, 0.076), (2.0, 0.057, 0.060, 0.080), (2.3, 0.047, 0.046, 0.057), (2.97, 0.054, 0.050, 0.056)],
    hoof=0.066, hoof_high=0.095, extra=extras,
)


def paint(skin, rig):
    g = Ground(skin, rig)
    edge = ragged(g.p, 2, 1, 1.5) + ragged(g.p, 1, 2, 2.0) + clumps(g.p, 10, 3) * 0.05
    trunk = g.is_("trunk")
    # The cape ends in a ragged line behind the shoulder; a paler saddle behind it.
    cape = (trunk & (g.z < -0.02 + ragged(g.p, 1, 2, 3.2, 2.0) + ragged(g.p, 1, 3, 1.5) + 0.16 * np.clip((1.3 - g.y) / 0.5, -0.4, 1))) | g.is_("neck")
    g.put(trunk & ~cape & (g.y > 1.16 + edge), SADDLE)
    g.put(cape, MANE)
    g.put(cape & (g.y > 1.42 + edge), COAT)
    g.put(g.is_("mane"), MANE)
    g.put(cape & (g.y < 0.80 + edge), DARK)
    fore = g.legs & (g.z < 0)
    g.put(fore, MANE)
    g.put(g.legs & (g.y < 0.52 + ragged(g.p, 0, 6, 1.6) + ragged(g.p, 2, 7, 1.6)), DARK)
    g.put(g.hooves, HOOF)
    skull = g.is_("head")
    g.put(skull | g.is_("jaw"), MANE)
    g.put(skull & (g.hz < -0.30), DARK)
    g.put(g.is_("jaw") & (g.hz < -0.26), DARK)
    g.put(g.is_("nose"), NOSE)
    g.put((g.is_("jaw") & (g.n[:, 1] > 0.6) & (g.hz < -0.15)) | (skull & (g.n[:, 1] < -0.6) & (g.hz < -0.27) & (g.hx < 0.07)), MOUTH)
    g.put(g.is_("horn"), HORN)
    g.put(g.is_("tail"), np.where(g.y < 0.74, DARK, COAT))
    g.put(g.ears | g.in_ears, MANE)
    shade = g.shade(strength=0.13, length=5.0, keep=0.26, patches=0.09, belly=0.72, size=8, flows={"mane": (0, -0.95, 0.3), "trunk": (0, -0.7, 0.7)})
    shade += 0.10 * (cape & (g.z > -0.10))
    shade = steps(shade)
    shade = np.where(g.is_("horn"), 1.0 + 0.5 * np.clip((g.hy - 0.13) / 0.2, 0, 1), shade)
    shade = np.where(g.is_("nose"), np.where(g.n[:, 1] > 0.5, 1.7, 1.0), shade)
    shade = np.where(g.slot == MOUTH, 0.75, shade)
    shade = g.ear_hollow(shade, 0.026, deep=0.6, rim=1.0)
    skin.paint(g.slot, shade)
    legend = {"k": (BLACK, 1.0), "b": (BLACK, 3.0), "g": (GLINT, 1.0), "c": (MANE, 1.2), "d": (MANE, 0.7)}
    skin.paint_decal("eye_r", ["kg", "bk"], legend)
    skin.paint_decal("eye_l", ["gk", "kb"], legend)
    for lid in ("lid_l", "lid_r"):
        skin.paint_decal(lid, ["cc", "dd"], legend)


def make():
    rig = hoofed.skeleton(BUILD)
    mesh = hoofed.body(rig, BUILD)
    skin = Skin(mesh, bias={"*": (1.15, 1.0, 1.0)})
    paint(skin, rig)
    c = Carriage(
        neck=0, head=-44, k=1.45, weight=5.0, lying=0.28, middle=0.78, tail=1.0, turns=0.6, tears=0.6, chews=0.45,
        feet={"fl.z": -0.02, "fr.z": 0.025, "hl.z": 0.045, "hr.z": -0.03},
        graze=pose(neck__pitch=-44, head__pitch=-76, chest__pitch=-12, y=-0.05, ears=8, fl__z=-0.10, fr__z=0.05),
        listens=pose(neck__pitch=14, head__pitch=-20, chest__pitch=2, y=0.004, ears=-14, tail__lift=30),
        lies=hoofed.lying(0.385, neck=-6, head=-36, turned=14),
    )
    clips = hoofed.clips(c, walk=dict(stride=0.86, seconds=1.10, swing=0.9, nod=3.0), trot=dict(stride=1.25, seconds=0.66, duty=0.44, spring=0.018, lift=(0.12, 0.10)), gallop=dict(stride=2.55, seconds=0.53, duty=0.25, neck=-14, rock=0.75, spine=0.4, spring=1.2, tail=60, lift=(0.17, 0.15)), more=[hoofed.pawing, lambda k: hoofed.ram(k, neck=-30, tip=-22)])
    return Model("bison", rig, mesh, skin, PALETTE, COLOURS, clips)
