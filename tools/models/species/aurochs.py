"""The aurochs: a black bull with a pale line down its back, a pale ring round its muzzle
and great forward-curving horns."""

import numpy as np

from family import hoofed
from family.hide import Ground
from kit.actions import Carriage, pose
from kit.geom import section
from kit.model import Model
from kit.parts import horn
from kit.skin import Skin, clumps, ragged, steps
from kit.xf import V

COAT, UNDER, HORN, LINE, MUZZLE, NOSE, MOUTH, BLACK, GLINT, HOOF, DARK, TIP = range(12)
PALETTE = [
    {"name": "coat", "of": 0},
    {"name": "under", "of": 1},
    {"name": "horn", "of": 2},
    {"name": "line", "of": 2, "tint": [0.80, 0.70, 0.56]},
    {"name": "muzzle", "of": 2, "tint": [0.94, 0.90, 0.86]},
    {"name": "nose", "rgb": [44, 36, 38]},
    {"name": "mouth", "rgb": [150, 86, 84]},
    {"name": "black", "rgb": [22, 16, 16]},
    {"name": "glint", "rgb": [255, 248, 232]},
    {"name": "hoof", "rgb": [40, 34, 32]},
    {"name": "dark", "of": 0, "tint": [0.62, 0.60, 0.62], "plain": 0.8},
    {"name": "tip", "rgb": [52, 44, 42]},
]
COLOURS = [[72, 50, 40], [104, 76, 58], [226, 220, 200]]


def extras(m, r):
    h = r.at["head"]
    for x in (-1, 1):
        P = lambda a, b, c: h + V(a * x, b, c)
        horn(m, "horn", [P(0.10, 0.155, -0.01), P(0.25, 0.185, 0.0), P(0.385, 0.255, -0.075), P(0.415, 0.375, -0.185), P(0.365, 0.47, -0.265)], [0.056, 0.053, 0.045, 0.030, 0.0], "head", sides=5)
    # A dewlap, and a curled forelock.
    m.tuft("neck", [V(-0.035, 1.02, -0.70), V(0, 1.10, -0.76), V(0.035, 1.02, -0.70), V(0, 0.95, -0.52)], V(0, 0.80, -0.60), "chest")
    m.tuft("lock", [h + V(-0.085, 0.17, -0.03), h + V(0, 0.19, 0.03), h + V(0.085, 0.17, -0.03), h + V(0, 0.15, -0.10)], h + V(0.0, 0.135, -0.165), "head")


BUILD = hoofed.Build(
    pelvis=(1.26, 0.52), chest=(1.22, -0.34), neck=[(1.33, -0.60), (1.345, -0.76)], head=(1.33, -0.92),
    fore=[(1.08, -0.42), (0.78, -0.30), (0.43, -0.36), (0.105, -0.365), (0.03, -0.46)],
    hind=[(1.18, 0.52), (0.83, 0.36), (0.51, 0.63), (0.105, 0.55), (0.03, 0.46)], x=0.235, scapula=(1.42, -0.34),
    trunk=[
        (0.77, 1.35, 1.03, 0.08), (0.71, 1.45, 0.88, 0.24, dict(tuck=0.75)), (0.52, 1.49, 0.75, 0.325, dict(tuck=0.78)), (0.22, 1.465, 0.66, 0.375, dict(tuck=0.84)),
        (-0.08, 1.475, 0.63, 0.385, dict(tuck=0.84)), (-0.34, 1.565, 0.65, 0.355, dict(flat=0.45, tuck=0.80)), (-0.52, 1.575, 0.74, 0.300, dict(flat=0.42, tuck=0.74)), (-0.67, 1.51, 0.88, 0.20, dict(flat=0.45)),
    ],
    throat=[(0.4, 0.36, 0.25, 0.25), (1.0, 0.30, 0.225, 0.215), (2.0, 0.235, 0.20, 0.178), (2.75, 0.185, 0.17, 0.152)],
    skull=[
        (0.10, 0.145, -0.13, 0.12), (0.02, 0.19, -0.17, 0.178, dict(up=0.68, low=0.34)), (-0.10, 0.17, -0.165, 0.182, dict(flat=0.6, up=0.72, low=0.30, tuck=0.84)),
        (-0.21, 0.115, -0.145, 0.145, dict(flat=0.62, up=0.74, low=0.32, tuck=0.9)), (-0.34, 0.040, -0.125, 0.108, dict(flat=0.62, base=0.8, up=0.7, low=0.25, tuck=1.0)),
        (-0.45, 0.012, -0.125, 0.112, dict(flat=0.66, base=0.85, up=0.7, low=0.2, tuck=1.0)), (-0.52, -0.012, -0.115, 0.098, dict(flat=0.7, base=0.85, up=0.7, low=0.2, tuck=1.0)),
    ],
    jaw=[(-0.05, -0.135, -0.215, 0.115, dict(flat=0.9, base=0.6)), (-0.27, -0.122, -0.185, 0.082, dict(flat=0.9, base=0.6)), (-0.49, -0.116, -0.165, 0.070, dict(flat=0.9, base=0.6))],
    jaw_at=(-0.09, -0.08),
    nose=[(-0.505, 0.0, -0.085, 0.080, dict(flat=0.75, base=0.7)), (-0.542, -0.014, -0.080, 0.070, dict(flat=0.75, base=0.7))],
    eye=((0.182, 0.076, -0.10), (0.145, 0.047, -0.21), (0.153, -0.065, -0.10), (0.1305, -0.062, -0.21)), eye_at=((0.18, -0.02), (0.92, 0.04), (0.92, 0.70), (0.18, 0.66)),
    ear=((0.165, 0.115, 0.03), (0.225, -0.015, 0.05), 0.062, 0.05),
    tail=[(1.41, 0.755), (1.12, 0.815), (0.82, 0.815), (0.55, 0.805)], tail_wide=[(0, 0.045, 0.04, 0.04), (1.0, 0.026, 0.026, 0.026), (2.0, 0.026, 0.026, 0.026), (2.3, 0.050, 0.046, 0.046), (2.97, 0.014, 0.014, 0.014)],
    fore_limb=[(0.10, 0.08, 0.18, 0.15), (0.75, 0.120, 0.215, 0.22), (1.3, 0.110, 0.150, 0.170), (1.82, 0.084, 0.095, 0.110), (2.15, 0.071, 0.080, 0.086), (2.85, 0.058, 0.060, 0.064), (3.05, 0.065, 0.068, 0.068), (3.35, 0.050, 0.048, 0.056), (3.8, 0.050, 0.048, 0.056), (3.97, 0.060, 0.056, 0.062)],
    hind_limb=[(0.0, 0.09, 0.22, 0.22), (0.40, 0.135, 0.255, 0.265), (0.85, 0.118, 0.165, 0.215), (1.25, 0.088, 0.108, 0.135), (1.75, 0.066, 0.066, 0.088), (2.0, 0.066, 0.068, 0.090), (2.3, 0.054, 0.052, 0.064), (2.8, 0.052, 0.048, 0.058), (2.97, 0.060, 0.056, 0.062)],
    hoof=0.072, hoof_high=0.105, extra=extras,
)


def carriage(neck=-6, head=-40):
    return Carriage(
        neck=neck, head=head, k=1.62, weight=5.0, lying=0.24, middle=0.82, tail=1.0, turns=0.7, tears=0.6, chews=0.45, ears=1.0,
        feet={"fl.z": -0.02, "fr.z": 0.025, "hl.z": 0.045, "hr.z": -0.03},
        graze=pose(neck__pitch=-74, head__pitch=-74, chest__pitch=-13, y=-0.03, ears=8, fl__z=-0.10, fr__z=0.05),
        listens=pose(neck__pitch=16, head__pitch=-18, chest__pitch=2, y=0.004, ears=-14, tail__lift=8),
        lies=hoofed.lying(0.38, neck=-8, head=-30, turned=22),
    )


def paint(skin, rig):
    g = Ground(skin, rig)
    edge = ragged(g.p, 2, 1, 1.2) + clumps(g.p, 10, 3) * 0.05
    trunk = g.is_("trunk")
    g.put(trunk & (g.y < 0.80 + edge), UNDER)
    g.put((trunk | g.is_("neck")) & (g.n[:, 1] > 0.45) & (g.x < 0.046), LINE)
    g.put(g.is_("neck") & (g.y < 1.05 + edge), DARK)
    g.put(g.legs & (g.y < 0.62 + ragged(g.p, 0, 6, 1.6) + ragged(g.p, 2, 7, 1.6)), DARK)
    # Pale above the hooves, as wild cattle are.
    g.put(g.legs & (g.y < 0.155), UNDER)
    g.put(g.hooves, HOOF)
    skull = g.is_("head")
    g.put(skull & (g.hz < -0.36 + ragged(g.p, 1, 4, 0.8)), MUZZLE)
    g.put(g.is_("jaw"), np.where(g.hz < -0.36, MUZZLE, DARK))
    g.put(skull & (np.abs(g.n[:, 0]) > 0.4) & (g.hz > -0.23) & (g.hz < -0.09) & (np.abs(g.hy + 0.0) < 0.085), UNDER)
    g.put(g.is_("nose"), NOSE)
    g.put((g.is_("jaw") & (g.n[:, 1] > 0.6) & (g.hz < -0.15)) | (skull & (g.n[:, 1] < -0.6) & (g.hz < -0.3) & (g.hx < 0.07)), MOUTH)
    g.put(g.is_("lock"), UNDER)
    g.put(g.is_("horn"), np.where(g.hy > 0.345, TIP, HORN))
    g.put(g.is_("tail"), np.where(g.y < 0.76, DARK, COAT))
    g.put(g.ears, COAT)
    g.put(g.in_ears, UNDER)
    shade = steps(g.shade(strength=0.085, length=4.0, keep=0.46, patches=0.06, belly=0.80, size=10))
    shade = np.where(g.is_("horn"), steps(0.98 + 0.12 * clumps(g.p, 3, 2) - 0.25 * (g.hx < 0.16)), shade)
    shade = np.where(g.is_("nose"), np.where(g.n[:, 1] > 0.5, 1.7, 1.0), shade)
    shade = np.where(g.slot == MOUTH, 0.75, shade)
    shade = g.ear_hollow(shade, 0.032, deep=0.5)
    skin.paint(g.slot, shade)
    eyes(skin)


def eyes(skin):
    legend = {"k": (BLACK, 1.0), "b": (BLACK, 2.6), "g": (GLINT, 1.0), "u": (UNDER, 0.7), "c": (COAT, 1.0), "d": (COAT, 0.6)}
    skin.paint_decal("eye_r", ["uuu", "kgk", "bkk"], legend)
    skin.paint_decal("eye_l", ["uuu", "kgk", "kkb"], legend)
    for lid in ("lid_l", "lid_r"):
        skin.paint_decal(lid, ["ccc", "ccc", "ddd"], legend)


def make():
    rig = hoofed.skeleton(BUILD)
    mesh = hoofed.body(rig, BUILD)
    skin = Skin(mesh, bias={"*": (1.15, 1.0, 1.0)})
    paint(skin, rig)
    c = carriage()
    clips = hoofed.clips(c, walk=dict(stride=0.86, seconds=1.18, swing=0.9, nod=3.4), trot=dict(stride=1.22, seconds=0.74, duty=0.46, spring=0.016, lift=(0.11, 0.10)), gallop=dict(stride=2.05, seconds=0.60, duty=0.27, neck=-22, rock=0.62, spine=0.35, spring=1.1, tail=44, lift=(0.15, 0.14)), more=[hoofed.pawing, lambda k: hoofed.ram(k, neck=-44, tip=-26)])
    return Model("aurochs", rig, mesh, skin, PALETTE, COLOURS, clips)
