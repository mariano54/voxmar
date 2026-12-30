"""The camel: one great hump, a long low-slung neck, knobbed knees and broad soft feet."""

import numpy as np

from family import hoofed
from family.hide import Ground
from kit.actions import Carriage, pose
from kit.anim import WALK
from kit.model import Model
from kit.skin import Skin, clumps, ragged, steps
from kit.xf import V

COAT, PALE, DARK, WOOL, MUZZLE, NOSE, MOUTH, BLACK, GLINT, PAD = range(10)
PALETTE = [
    {"name": "coat", "of": 0},
    {"name": "pale", "of": 1},
    {"name": "dark", "of": 2},
    {"name": "wool", "of": 0, "tint": [0.76, 0.70, 0.64], "plain": 0.7},
    {"name": "muzzle", "of": 0, "tint": [0.84, 0.80, 0.78], "plain": 0.7},
    {"name": "nose", "rgb": [70, 50, 44]},
    {"name": "mouth", "rgb": [150, 86, 84]},
    {"name": "black", "rgb": [30, 20, 18]},
    {"name": "glint", "rgb": [255, 250, 236]},
    {"name": "pad", "rgb": [112, 88, 66]},
]
COLOURS = [[200, 160, 108], [220, 190, 144], [92, 70, 50]]


def wool(m, r):
    h = r.at["head"]
    m.tuft("wool", [h + V(-0.05, 0.085, -0.02), h + V(0, 0.095, 0.05), h + V(0.05, 0.085, -0.02), h + V(0, 0.08, -0.08)], h + V(0, 0.165, 0.03), "head")
    for y, z, bone in ((1.12, -0.80, "neck1"), (1.20, -0.98, "neck2")):
        m.tuft("wool", [V(-0.05, y + 0.02, z + 0.07), V(0, y + 0.06, z - 0.03), V(0.05, y + 0.02, z + 0.07), V(0, y, z + 0.14)], V(0, y - 0.13, z + 0.05), bone)


BUILD = hoofed.Build(
    pelvis=(1.36, 0.46), chest=(1.33, -0.32), neck=[(1.32, -0.62), (1.32, -0.86), (1.52, -1.02), (1.74, -1.07)], head=(1.90, -1.13),
    fore=[(1.19, -0.38), (0.86, -0.28), (0.48, -0.32), (0.095, -0.325), (0.03, -0.43)],
    hind=[(1.28, 0.46), (0.90, 0.31), (0.54, 0.55), (0.095, 0.47), (0.03, 0.37)], x=0.18, scapula=(1.46, -0.32),
    trunk=[
        (0.66, 1.42, 1.18, 0.07), (0.60, 1.53, 1.08, 0.19, dict(tuck=0.75)), (0.44, 1.60, 1.00, 0.255, dict(flat=0.4, tuck=0.75)), (0.29, 1.79, 0.94, 0.285, dict(flat=0.34, up=0.62, tuck=0.8)), (0.12, 1.90, 0.89, 0.30, dict(flat=0.36, up=0.60, tuck=0.82)),
        (-0.06, 1.80, 0.86, 0.30, dict(flat=0.34, up=0.60, tuck=0.82)), (-0.22, 1.60, 0.85, 0.285, dict(flat=0.4, tuck=0.8)), (-0.40, 1.555, 0.89, 0.25, dict(tuck=0.75)), (-0.55, 1.50, 1.00, 0.19, dict(tuck=0.75)), (-0.63, 1.44, 1.10, 0.12),
    ],
    throat=[(0.5, 0.24, 0.20, 0.185), (1.0, 0.205, 0.175, 0.155), (2.0, 0.155, 0.145, 0.120), (3.0, 0.120, 0.120, 0.095), (4.0, 0.100, 0.105, 0.084), (4.75, 0.088, 0.09, 0.076)],
    skull=[
        (0.09, 0.075, -0.075, 0.068), (0.02, 0.095, -0.105, 0.095, dict(up=0.66, low=0.36)), (-0.08, 0.085, -0.110, 0.098, dict(flat=0.6, up=0.72, low=0.38, tuck=0.88)),
        (-0.18, 0.050, -0.100, 0.080, dict(flat=0.62, up=0.72, low=0.32, tuck=0.9)), (-0.30, 0.022, -0.085, 0.064, dict(flat=0.62, base=0.8, up=0.7, low=0.25, tuck=1.0)),
        (-0.39, 0.016, -0.090, 0.068, dict(flat=0.66, base=0.85, up=0.7, low=0.2, tuck=1.0)), (-0.445, -0.012, -0.086, 0.054, dict(flat=0.7, base=0.85, up=0.7, low=0.2, tuck=1.0)),
    ],
    jaw=[(-0.03, -0.090, -0.140, 0.070, dict(flat=0.9, base=0.6)), (-0.22, -0.086, -0.130, 0.056, dict(flat=0.9, base=0.6)), (-0.42, -0.086, -0.132, 0.048, dict(flat=0.9, base=0.6))],
    jaw_at=(-0.06, -0.05), nose=[],
    eye=((0.098, 0.031, -0.08), (0.080, 0.008, -0.18), (0.086, -0.036, -0.08), (0.072, -0.052, -0.18)), eye_at=((0.10, -0.20), (0.90, -0.12), (0.90, 0.86), (0.10, 0.80)),
    ear=((0.070, 0.070, 0.03), (0.055, 0.075, 0.03), 0.034, 0.032),
    tail=[(1.45, 0.65), (1.22, 0.71), (0.98, 0.71)], tail_wide=[(0, 0.035, 0.035, 0.035), (1.0, 0.024, 0.024, 0.024), (1.45, 0.045, 0.040, 0.040), (1.97, 0.012, 0.012, 0.012)],
    fore_limb=[(0.10, 0.06, 0.14, 0.13), (0.75, 0.092, 0.165, 0.17), (1.3, 0.082, 0.115, 0.125), (1.82, 0.060, 0.068, 0.078), (2.12, 0.056, 0.064, 0.066), (2.6, 0.046, 0.046, 0.050), (2.98, 0.068, 0.070, 0.064), (3.2, 0.046, 0.044, 0.048), (3.8, 0.042, 0.040, 0.046), (3.97, 0.052, 0.050, 0.054)],
    hind_limb=[(0.0, 0.065, 0.17, 0.17), (0.40, 0.100, 0.195, 0.205), (0.85, 0.084, 0.120, 0.160), (1.25, 0.062, 0.076, 0.096), (1.75, 0.047, 0.049, 0.064), (2.0, 0.052, 0.056, 0.070), (2.3, 0.043, 0.042, 0.050), (2.97, 0.050, 0.048, 0.054)],
    hoof=0.086, hoof_high=0.085, extra=wool,
)


def paint(skin, rig):
    g = Ground(skin, rig)
    edge = ragged(g.p, 2, 1, 1.4) + clumps(g.p, 10, 3) * 0.05
    trunk = g.is_("trunk")
    g.put(trunk & (g.y > 1.62 + edge), WOOL)
    g.put(trunk & (g.y < 1.02 + edge), PALE)
    g.put(g.is_("wool"), WOOL)
    g.put(g.is_("neck") & (g.n[:, 1] < -0.2) & (g.y < 1.42), WOOL)
    g.put(g.inner, PALE)
    # Bare callused knees.
    g.put(g.legs & (np.abs(g.y - 0.48) < 0.035) & (g.z < 0), WOOL)
    g.put(g.hooves, np.where(g.y > 0.05, COAT, PAD))
    skull = g.is_("head")
    g.put((skull | g.is_("jaw")) & (g.hz < -0.30), MUZZLE)
    g.put(skull & (np.abs(g.hx - 0.032) < 0.017) & (g.hz < -0.40) & (np.abs(g.hy + 0.024) < 0.017), NOSE)
    g.put((g.is_("jaw") & (g.n[:, 1] > 0.6) & (g.hz < -0.2)) | (skull & (g.n[:, 1] < -0.6) & (g.hz < -0.28) & (g.hx < 0.042)), MOUTH)
    g.put(g.is_("tail") & (g.y < 1.16), DARK)
    g.put(g.in_ears, PALE)
    shade = steps(g.shade(strength=0.09, length=4.0, keep=0.42, patches=0.06, belly=1.0, size=10))
    shade = np.where(g.slot == MOUTH, 0.75, shade)
    shade = g.ear_hollow(shade, 0.018, deep=0.5)
    skin.paint(g.slot, shade)
    # Heavy lids and long lashes over dark eyes.
    legend = {"k": (BLACK, 1.0), "b": (BLACK, 2.4), "g": (GLINT, 1.0), "l": (DARK, 0.9), "c": (COAT, 0.9), "d": (DARK, 0.9)}
    skin.paint_decal("eye_r", ["lll", "kgk", "bkk"], legend)
    skin.paint_decal("eye_l", ["lll", "kgk", "kkb"], legend)
    for lid in ("lid_l", "lid_r"):
        skin.paint_decal(lid, ["ccc", "ccc", "ddd"], legend)


# A camel paces: the legs of one side go together.
PACE = {"hl": 0.0, "fl": 0.10, "hr": 0.5, "fr": 0.60}


def make():
    rig = hoofed.skeleton(BUILD)
    mesh = hoofed.body(rig, BUILD)
    skin = Skin(mesh, bias={"*": (1.15, 1.0, 1.0)})
    paint(skin, rig)
    c = Carriage(
        neck=2, head=-12, k=1.75, weight=3.4, lying=0.20, middle=0.80, tail=1.0, turns=0.8, tears=0.6, chews=0.7, ears=0.9,
        feet={"fl.z": -0.02, "fr.z": 0.03, "hl.z": 0.05, "hr.z": -0.04},
        graze=pose(neck__pitch=-84, head__pitch=-62, chest__pitch=-10, pelvis__pitch=-1, y=-0.02, ears=8, fl__z=-0.13, fr__z=0.05),
        listens=pose(neck__pitch=14, head__pitch=0, chest__pitch=2, y=0.004, ears=-14, tail__lift=14),
        lies=hoofed.lying(0.475, neck=2, head=-8, turned=10),
    )
    clips = hoofed.clips(c, walk=dict(stride=1.02, seconds=1.30, swing=1.6, nod=5.5, falls=WALK), trot=dict(stride=1.45, seconds=0.78, duty=0.44, spring=0.026, lift=(0.14, 0.10), falls=PACE, tail=14), gallop=dict(stride=2.35, seconds=0.60, duty=0.24, neck=-12, rock=0.75, spine=0.35, spring=1.3, tail=30, lift=(0.18, 0.15)), more=[])
    return Model("camel", rig, mesh, skin, PALETTE, COLOURS, clips)
