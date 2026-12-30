"""The wild horse: a stocky dun with an upright dark mane, a line down its back and dark
points."""

import numpy as np

from family import hoofed
from family.hide import Ground
from kit.actions import Carriage, pose
from kit.anim import Clip
from kit.model import Model
from kit.parts import ridge
from kit.skin import Skin, clumps, ragged, steps
from kit.xf import V

COAT, PALE, MANE, DARK, MUZZLE, NOSE, MOUTH, BLACK, GLINT, HOOF, FACE = range(11)
PALETTE = [
    {"name": "coat", "of": 0},
    {"name": "pale", "of": 1},
    {"name": "mane", "of": 2},
    {"name": "dark", "of": 0, "tint": [0.52, 0.47, 0.46], "plain": 0.6},
    {"name": "muzzle", "of": 1, "tint": [1.12, 1.12, 1.12], "plain": 0.8},
    {"name": "nose", "rgb": [66, 52, 52]},
    {"name": "mouth", "rgb": [150, 86, 84]},
    {"name": "black", "rgb": [26, 18, 18]},
    {"name": "glint", "rgb": [255, 250, 236]},
    {"name": "hoof", "rgb": [62, 52, 46]},
    {"name": "face", "of": 0, "tint": [0.86, 0.82, 0.80], "plain": 0.6},
]
COLOURS = [[180, 138, 92], [208, 180, 138], [48, 38, 34]]


def extras(m, r):
    h = r.at["head"]
    line = [(h[2] - 0.11, h[1] + 0.105, 0.055, "head"), (h[2] - 0.03, h[1] + 0.155, 0.075, "head"), (-0.655, 1.70, 0.085, "neck3"), (-0.60, 1.60, 0.10, "neck3"), (-0.535, 1.505, 0.10, "neck2"), (-0.455, 1.42, 0.09, "neck1"), (-0.36, 1.355, 0.06, "chest"), (-0.27, 1.32, 0.02, "chest")]
    ridge(m, "mane", line, 0.030, lean=0.055, dip=0.72)
    m.tuft("mane", [h + V(-0.045, 0.15, -0.03), h + V(0, 0.17, 0.02), h + V(0.045, 0.15, -0.03), h + V(0, 0.12, -0.09)], h + V(0.012, 0.055, -0.185), "head")


BUILD = hoofed.Build(
    pelvis=(1.14, 0.44), chest=(1.12, -0.30), neck=[(1.21, -0.49), (1.35, -0.585), (1.49, -0.665)], head=(1.60, -0.735),
    fore=[(1.02, -0.355), (0.75, -0.245), (0.43, -0.285), (0.105, -0.29), (0.03, -0.37)],
    hind=[(1.09, 0.43), (0.79, 0.29), (0.49, 0.54), (0.105, 0.47), (0.03, 0.39)], x=0.155, scapula=(1.24, -0.30),
    trunk=[
        (0.645, 1.18, 0.96, 0.07), (0.585, 1.265, 0.86, 0.18, dict(tuck=0.75)), (0.42, 1.315, 0.77, 0.245, dict(tuck=0.75)), (0.18, 1.27, 0.71, 0.255, dict(tuck=0.8)),
        (-0.08, 1.265, 0.69, 0.255, dict(tuck=0.82)), (-0.30, 1.325, 0.70, 0.235, dict(flat=0.4, tuck=0.76)), (-0.46, 1.30, 0.78, 0.19, dict(flat=0.4, tuck=0.72)), (-0.55, 1.22, 0.92, 0.12),
    ],
    throat=[(0.4, 0.27, 0.18, 0.165), (1.0, 0.225, 0.175, 0.150), (2.0, 0.165, 0.145, 0.115), (3.0, 0.120, 0.120, 0.094), (3.7, 0.092, 0.105, 0.080)],
    skull=[
        (0.09, 0.09, -0.09, 0.078), (0.02, 0.135, -0.145, 0.115, dict(up=0.68, low=0.36)), (-0.09, 0.115, -0.160, 0.120, dict(flat=0.6, up=0.76, low=0.40, tuck=0.88)),
        (-0.21, 0.070, -0.130, 0.102, dict(flat=0.62, up=0.76, low=0.35, tuck=0.88)), (-0.36, 0.028, -0.092, 0.074, dict(flat=0.62, base=0.8, up=0.7, low=0.25, tuck=1.0)),
        (-0.46, 0.006, -0.092, 0.076, dict(flat=0.66, base=0.85, up=0.7, low=0.2, tuck=1.0)), (-0.53, -0.022, -0.086, 0.062, dict(flat=0.7, base=0.85, up=0.7, low=0.2, tuck=1.0)),
    ],
    jaw=[(-0.03, -0.125, -0.190, 0.082, dict(flat=0.9, base=0.6)), (-0.24, -0.108, -0.155, 0.062, dict(flat=0.9, base=0.6)), (-0.495, -0.087, -0.128, 0.050, dict(flat=0.9, base=0.6))],
    jaw_at=(-0.08, -0.07), nose=[],
    eye=((0.120, 0.049, -0.09), (0.102, 0.022, -0.21), (0.1056, -0.050, -0.09), (0.0898, -0.060, -0.21)), eye_at=((0.10, -0.10), (0.84, -0.04), (0.84, 0.72), (0.10, 0.68)),
    ear=((0.060, 0.118, 0.025), (0.040, 0.135, 0.01), 0.036, 0.034),
    tail=[(1.22, 0.635), (1.04, 0.715), (0.80, 0.725), (0.50, 0.70)], tail_wide=[(0, 0.045, 0.045, 0.045), (0.7, 0.062, 0.055, 0.060), (1.6, 0.076, 0.062, 0.070), (2.4, 0.066, 0.055, 0.060), (2.98, 0.014, 0.014, 0.014)],
    fore_limb=[(0.10, 0.055, 0.13, 0.12), (0.75, 0.085, 0.160, 0.165), (1.3, 0.077, 0.112, 0.122), (1.82, 0.060, 0.070, 0.080), (2.15, 0.050, 0.055, 0.060), (2.85, 0.040, 0.042, 0.045), (3.05, 0.045, 0.047, 0.047), (3.35, 0.034, 0.034, 0.040), (3.8, 0.034, 0.034, 0.042), (3.97, 0.043, 0.042, 0.048)],
    hind_limb=[(0.0, 0.065, 0.175, 0.17), (0.40, 0.105, 0.205, 0.21), (0.85, 0.088, 0.125, 0.170), (1.25, 0.064, 0.080, 0.100), (1.75, 0.047, 0.049, 0.064), (2.0, 0.047, 0.050, 0.068), (2.3, 0.038, 0.037, 0.046), (2.8, 0.036, 0.035, 0.044), (2.97, 0.044, 0.042, 0.048)],
    hoof=0.058, hoof_high=0.10, cleft=False, extra=extras, lids=0.16,
)


def kick(c):
    """Up on its hinds, striking out with its forefeet."""
    s = hoofed.stand_of(c)
    none = {f"{f}.{j}": 0.0 for f in ("fl", "fr") for j in ("free", "upper", "lower", "heel", "toe")}
    up = lambda a, b, c_, d: pose(fl__free=1, fr__free=1, fl__upper=a, fl__lower=b, fr__upper=c_, fr__lower=d, fl__heel=-20, fr__heel=-26)
    keys = [
        (0.0, pose(s, none)),
        (0.14, pose(z=0.06, y=-0.07, chest__pitch=-6, pelvis__pitch=3, neck__pitch=c.neck + 8, head__pitch=c.head - 8, ears=40, jaw=4, fl__free=0, fr__free=0)),
        (0.36, pose(up(46, -96, 34, -84), z=0.16, y=-0.02, pelvis__pitch=36, chest__pitch=44, neck__pitch=c.neck - 24, head__pitch=c.head + 16, ears=64, jaw=10, arch=4)),
        (0.52, pose(up(54, -104, 44, -92), z=0.17, y=-0.01, pelvis__pitch=41, chest__pitch=49, neck__pitch=c.neck - 28, head__pitch=c.head + 20, ears=68, jaw=12)),
        (0.58, pose(up(56, -16, 48, -30), z=0.02, y=-0.02, pelvis__pitch=28, chest__pitch=32, neck__pitch=c.neck - 24, head__pitch=c.head + 8, hl__heel=-12, hr__heel=-12)),
        (0.66, pose(up(26, -8, 22, -8), z=-0.14, y=-0.05, pelvis__pitch=8, chest__pitch=8, neck__pitch=c.neck - 20, head__pitch=c.head, hl__heel=-22, hr__heel=-22)),
        (0.76, pose(z=-0.17, y=-0.09, pelvis__pitch=1, chest__pitch=-5, neck__pitch=c.neck - 16, head__pitch=c.head - 6, ears=40, jaw=0, fl__free=0, fr__free=0, fl__upper=0, fr__upper=0, fl__lower=0, fr__lower=0, fl__heel=0, fr__heel=0, fl__z=-0.20, fr__z=-0.14, hl__heel=-14, hr__heel=-14)),
        (1.05, pose(z=-0.06, y=-0.03, chest__pitch=-2, neck__pitch=c.neck - 4, head__pitch=c.head - 4, fl__z=-0.10, fr__z=-0.05, hl__heel=-3, hr__heel=-3)),
        (1.4, pose(s, none)),
    ]
    return Clip("ram", 1.4, False, keys, meta={"strike": 0.55, "recover": 0.78})


def paint(skin, rig):
    g = Ground(skin, rig)
    edge = ragged(g.p, 2, 1, 1.0) + clumps(g.p, 9, 3) * 0.04
    trunk = g.is_("trunk")
    g.put(trunk & (g.y < 0.83 + edge), PALE)
    g.put(trunk & (g.n[:, 1] > 0.45) & (g.x < 0.034), MANE)
    g.put(g.inner & (g.y > 0.6), PALE)
    g.put(g.legs & (g.y < 0.52 + ragged(g.p, 0, 6, 1.4) + ragged(g.p, 2, 7, 1.4)), DARK)
    g.put(g.legs & (g.y < 0.36), MANE)
    # Two or three faint bars above the knee, as wild horses have.
    g.put(g.legs & (g.y > 0.56) & (g.y < 0.72) & (np.mod(g.y, 0.0625) < 0.031) & ~g.inner & (g.z > -0.4), DARK)
    g.put(g.hooves, HOOF)
    skull = g.is_("head")
    g.put(skull & (g.hz < -0.20 + edge), FACE)
    g.put((skull | g.is_("jaw")) & (g.hz < -0.40), MUZZLE)
    g.put(skull & (np.abs(g.hx - 0.045) < 0.020) & (g.hz < -0.505) & (np.abs(g.hy + 0.038) < 0.018), NOSE)
    g.put((g.is_("jaw") & (g.n[:, 1] > 0.6) & (g.hz < -0.2)) | (skull & (g.n[:, 1] < -0.6) & (g.hz < -0.34) & (g.hx < 0.045)), MOUTH)
    g.put(g.is_("mane", "tail"), MANE)
    g.put(g.is_("tail") & (g.y > 1.12), COAT)
    tip = rig.end("ear_r")[1]
    g.put(g.ears, np.where(g.y > tip - 0.05, MANE, COAT))
    g.put(g.in_ears, np.where(g.y > tip - 0.035, MANE, PALE))
    shade = g.shade(strength=0.055, length=4.0, keep=0.58, patches=0.05, belly=0.82, size=11, flows={"mane": (0, -0.75, 0.65)})
    shade = np.where(g.is_("mane", "tail"), shade + 0.16 * (g.strokes > 0), shade)
    shade = steps(shade)
    shade = np.where(g.slot == MOUTH, 0.75, shade)
    shade = np.where(g.hooves, np.where(g.y > 0.07, 1.2, 0.95), shade)
    shade = g.ear_hollow(shade, 0.018, deep=0.5)
    skin.paint(g.slot, shade)
    legend = {"k": (BLACK, 1.0), "b": (BLACK, 2.4), "g": (GLINT, 1.0), "f": (FACE, 0.8), "c": (COAT, 0.9), "d": (COAT, 0.55)}
    skin.paint_decal("eye_r", ["fff", "kgk", "bkk"], legend)
    skin.paint_decal("eye_l", ["fff", "kgk", "kkb"], legend)
    for lid in ("lid_l", "lid_r"):
        skin.paint_decal(lid, ["ccc", "ccc", "ddd"], legend)


def make():
    rig = hoofed.skeleton(BUILD)
    mesh = hoofed.body(rig, BUILD)
    skin = Skin(mesh, bias={"*": (1.15, 1.0, 1.0)})
    paint(skin, rig)
    c = Carriage(
        neck=-4, head=-42, k=1.5, weight=2.6, lying=0.20, middle=0.80, tail=1.3, turns=0.8, tears=0.6, chews=0.35, ears=1.0,
        feet={"fl.z": -0.02, "fr.z": 0.03, "hl.z": 0.05, "hr.z": -0.04},
        graze=pose(neck__pitch=-112, head__pitch=-80, chest__pitch=-15, pelvis__pitch=-2, y=-0.02, ears=8, fl__z=-0.15, fr__z=0.05),
        listens=pose(neck__pitch=16, head__pitch=-20, chest__pitch=2, y=0.004, ears=-14, tail__lift=22),
        lies=hoofed.lying(0.445, neck=-16, head=-40, turned=20),
    )
    clips = hoofed.clips(c, walk=dict(stride=0.98, seconds=1.08, swing=0.8, nod=4.6), trot=dict(stride=1.62, seconds=0.62, duty=0.38, spring=0.030, lift=(0.17, 0.12), tail=26), gallop=dict(stride=2.75, seconds=0.47, duty=0.21, neck=-22, rock=0.72, spine=0.35, spring=1.3, tail=62, lift=(0.20, 0.17)), more=[hoofed.pawing, kick])
    return Model("wild_horse", rig, mesh, skin, PALETTE, COLOURS, clips)
