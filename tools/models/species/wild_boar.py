"""The wild boar: all shoulder and head, a crest of bristles down its back, tusks."""

import numpy as np

from family import hoofed
from family.hide import Ground
from kit.actions import Carriage, pose
from kit.anim import Clip, TROT
from kit.model import Model
from kit.parts import horn, ridge
from kit.skin import Skin, clumps, hashed, ragged, steps
from kit.xf import V

COAT, UNDER, TUSK, DARK, CREST, SNOUT, MOUTH, BLACK, GLINT, HOOF, TIP, NOSTRIL = range(12)
PALETTE = [
    {"name": "coat", "of": 0},
    {"name": "under", "of": 1},
    {"name": "tusk", "of": 2},
    {"name": "dark", "of": 0, "tint": [0.60, 0.58, 0.60], "plain": 0.6},
    {"name": "crest", "of": 0, "tint": [0.42, 0.40, 0.44], "plain": 0.6},
    {"name": "snout", "rgb": [122, 88, 80]},
    {"name": "mouth", "rgb": [146, 66, 66]},
    {"name": "black", "rgb": [24, 18, 18]},
    {"name": "glint", "rgb": [255, 246, 226]},
    {"name": "hoof", "rgb": [44, 36, 34]},
    {"name": "tip", "of": 1, "tint": [1.10, 1.08, 1.05], "plain": 0.6},
    {"name": "nostril", "rgb": [58, 36, 36]},
]
COLOURS = [[92, 70, 53], [118, 94, 72], [228, 216, 190]]


def bristles(m, r):
    """The crest: blades of bristle standing along the spine, longest over the shoulder;
    the tusks; and a tuft at each cheek."""
    spine = [(-0.52, 0.735, 0.030, "head"), (-0.44, 0.765, 0.060, "head"), (-0.355, 0.825, 0.075, "neck1"), (-0.27, 0.848, 0.090, "chest"), (-0.18, 0.845, 0.088, "chest"), (-0.09, 0.822, 0.075, "spine2"), (0.0, 0.79, 0.060, "spine2"), (0.10, 0.762, 0.045, "spine1"), (0.20, 0.740, 0.028, "spine1"), (0.29, 0.715, 0.010, "pelvis")]
    ridge(m, "crest", spine, 0.034)
    h = r.at["head"]
    for x in (-1, 1):
        P = lambda a, b, c: h + V(a * x, b, c)
        horn(m, "tusk", [P(0.050, -0.090, -0.300), P(0.098, -0.078, -0.318), P(0.116, -0.020, -0.322), P(0.108, 0.030, -0.306)], [0.017, 0.016, 0.012, 0.0], "jaw", sides=4)
        m.tuft("cheek", [P(0.128, 0.01, -0.07), P(0.122, -0.06, -0.13), P(0.118, -0.13, -0.05), P(0.10, -0.05, 0.03)], P(0.165, -0.13, 0.085), "head")


BUILD = hoofed.Build(
    pelvis=(0.52, 0.31), chest=(0.53, -0.19), neck=[(0.56, -0.33)], head=(0.575, -0.43),
    fore=[(0.47, -0.235), (0.30, -0.165), (0.165, -0.195), (0.05, -0.205), (0.015, -0.255)],
    hind=[(0.48, 0.30), (0.325, 0.225), (0.19, 0.345), (0.05, 0.305), (0.015, 0.255)], x=0.135, scapula=(0.66, -0.18),
    trunk=[
        (0.45, 0.60, 0.44, 0.05), (0.40, 0.665, 0.37, 0.13, dict(tuck=0.8)), (0.28, 0.735, 0.31, 0.185, dict(flat=0.4, tuck=0.8)), (0.10, 0.775, 0.275, 0.21, dict(flat=0.34, tuck=0.84)),
        (-0.08, 0.835, 0.27, 0.225, dict(flat=0.30, tuck=0.84)), (-0.24, 0.87, 0.29, 0.215, dict(flat=0.28, tuck=0.78)), (-0.36, 0.845, 0.36, 0.180, dict(flat=0.3, tuck=0.78)), (-0.45, 0.78, 0.43, 0.13, dict(flat=0.4)),
    ],
    throat=[(0.3, 0.24, 0.19, 0.19), (1.0, 0.20, 0.18, 0.17), (1.8, 0.16, 0.16, 0.15)],
    skull=[
        (0.07, 0.185, -0.155, 0.125), (0.0, 0.195, -0.165, 0.150, dict(up=0.62, low=0.36)), (-0.09, 0.155, -0.155, 0.142, dict(flat=0.5, up=0.64, low=0.36, tuck=0.92)),
        (-0.19, 0.070, -0.130, 0.105, dict(flat=0.55, up=0.68, low=0.3, tuck=0.95)), (-0.30, 0.010, -0.105, 0.072, dict(flat=0.6, base=0.8, up=0.7, low=0.25, tuck=1.0)),
        (-0.385, -0.012, -0.100, 0.062, dict(flat=0.66, base=0.85, up=0.7, low=0.2, tuck=1.0)),
    ],
    jaw=[(-0.05, -0.115, -0.190, 0.095, dict(flat=0.9, base=0.6)), (-0.20, -0.112, -0.165, 0.066, dict(flat=0.9, base=0.6)), (-0.345, -0.100, -0.135, 0.044, dict(flat=0.9, base=0.6))],
    jaw_at=(-0.095, -0.06),
    nose=[(-0.375, 0.006, -0.104, 0.068, dict(flat=0.6, base=0.6, up=0.7, low=0.3, tuck=1.0)), (-0.408, 0.002, -0.100, 0.064, dict(flat=0.6, base=0.6, up=0.7, low=0.3, tuck=1.0))],
    eye=((0.142, 0.044, -0.092), (0.105, 0.006, -0.188), (0.131, -0.042, -0.092), (0.100, -0.070, -0.188)),
    eye_at=((0.14, 0.10), (0.80, 0.16), (0.80, 0.80), (0.14, 0.74)), eye_size=(2, 2),
    ear=((0.092, 0.165, 0.005), (0.065, 0.150, -0.015), 0.055, 0.045),
    tail=[(0.62, 0.44), (0.50, 0.50), (0.36, 0.505)], tail_wide=[(0, 0.020, 0.02, 0.02), (1.3, 0.013, 0.013, 0.013), (1.6, 0.030, 0.028, 0.028), (1.97, 0.010, 0.01, 0.01)],
    fore_limb=[(0.12, 0.06, 0.11, 0.10), (0.75, 0.082, 0.120, 0.125), (1.35, 0.072, 0.085, 0.095), (1.85, 0.054, 0.056, 0.062), (2.2, 0.043, 0.042, 0.046), (2.9, 0.037, 0.036, 0.038), (3.1, 0.038, 0.037, 0.038), (3.9, 0.035, 0.034, 0.038)],
    hind_limb=[(0.0, 0.06, 0.13, 0.12), (0.45, 0.090, 0.140, 0.145), (0.9, 0.074, 0.090, 0.115), (1.3, 0.054, 0.058, 0.070), (1.8, 0.040, 0.038, 0.050), (2.1, 0.038, 0.037, 0.046), (2.9, 0.035, 0.034, 0.038)],
    hoof=0.043, hoof_high=0.062, extra=bristles,
)


def gore(c):
    """Head low, then a rip up and aside with the tusks."""
    s = hoofed.stand_of(c)
    n, h = c.neck, c.head
    keys = [
        (0.0, s),
        (0.13, pose(z=0.05, y=-0.03, neck__pitch=n - 8, head__pitch=h - 12, ears=30, chest__pitch=-4, jaw=4)),
        (0.34, pose(z=0.13, y=-0.09, neck__pitch=n - 20, head__pitch=h - 32, head__roll=-10, head__yaw=10, ears=48, chest__pitch=-10, pelvis__pitch=3, arch=10, jaw=8, fl__z=-0.06, fr__z=-0.03)),
        (0.46, pose(z=0.14, y=-0.10, neck__pitch=n - 22, head__pitch=h - 35, head__roll=-14, head__yaw=14, ears=50, chest__pitch=-11, pelvis__pitch=4, arch=12, jaw=10, fl__y=0, fr__y=0, hl__heel=-6, hr__heel=-6)),
        (0.52, pose(z=-0.12, y=-0.05, neck__pitch=n - 14, head__pitch=h - 18, head__roll=-6, head__yaw=6, chest__pitch=-3, arch=-3, fl__y=0.06, fr__y=0.07, fl__z=-0.18, fr__z=-0.14, fl__heel=-24, fr__heel=-24, hl__heel=-30, hr__heel=-30)),
        (0.58, pose(z=-0.24, y=0.01, neck__pitch=n + 16, head__pitch=h + 34, head__roll=20, head__yaw=-18, chest__pitch=9, chest__roll=5, arch=-6, jaw=14, fl__y=0.07, fr__y=0.05, fl__z=-0.28, fr__z=-0.24, hl__heel=-34, hr__heel=-34)),
        (0.68, pose(z=-0.22, y=-0.03, neck__pitch=n + 12, head__pitch=h + 24, head__roll=12, head__yaw=-14, chest__pitch=3, chest__roll=2, arch=0, fl__y=0, fr__y=0, fl__heel=8, fr__heel=8, fl__z=-0.29, fr__z=-0.24, hl__heel=-22, hr__heel=-22, ears=34)),
        (0.90, pose(z=-0.09, y=-0.05, neck__pitch=n - 8, head__pitch=h - 10, head__roll=0, head__yaw=0, chest__pitch=-3, chest__roll=0, jaw=6, fl__z=-0.15, fr__z=-0.09, fl__heel=0, fr__heel=0, hl__heel=-4, hr__heel=-4, ears=20)),
        (1.25, s),
    ]
    return Clip("gore", 1.25, False, keys, meta={"strike": 0.50, "recover": 0.68})


def charge(c):
    """Before a charge: pawing back low on its haunches, head down behind its tusks; then
    away."""
    s = hoofed.stand_of(c)
    n, h = c.neck, c.head
    low = pose(z=0.10, y=-0.09, neck__pitch=n - 16, head__pitch=h - 22, ears=46, chest__pitch=-9, pelvis__pitch=4, arch=8, jaw=10)
    keys = [(0.0, s), (0.18, low)]
    # A forefoot scrapes, three times.
    for i in range(3):
        t = 0.24 + i * 0.16
        keys += [(t, pose(fr__y=0.05, fr__z=-0.10, fr__heel=-20, fr__toe=-16)), (t + 0.05, pose(fr__y=0.0, fr__z=-0.04, fr__heel=-6, fr__toe=0)), (t + 0.11, pose(fr__y=0.0, fr__z=0.10, fr__heel=-34, fr__toe=0))]
    keys += [
        (0.74, pose(low, y=-0.11, z=0.13, fr__y=0, fr__z=0.0, fr__heel=0, fr__toe=0, fl__y=0, fl__z=-0.03, hl__heel=0, hr__heel=0)),
        (0.84, pose(z=-0.10, y=-0.03, neck__pitch=n - 12, head__pitch=h - 16, chest__pitch=4, arch=-4, fl__y=0.08, fr__y=0.08, fl__z=-0.18, fr__z=-0.14, fl__heel=-28, fr__heel=-28, hl__heel=-32, hr__heel=-32)),
        (1.0, pose(z=-0.12, y=-0.04, neck__pitch=n - 6, head__pitch=h - 6, chest__pitch=-2, arch=2, fl__y=0, fr__y=0, fl__heel=6, fr__heel=6, fl__z=-0.18, fr__z=-0.12, hl__heel=-12, hr__heel=-12, ears=36, jaw=8)),
        (1.4, s),
    ]
    return Clip("charge", 1.4, False, keys, meta={"strike": 0.80, "recover": 0.96, "runs": True})


def carriage():
    lies = hoofed.lying(0.36, neck=-14, head=-24, turned=14)
    return Carriage(
        neck=-4, head=-20, k=0.72, weight=1.8, lying=0.19, middle=0.55, tail=2.2, turns=0.7, tears=1.3, ears=1.0, chews=0.6,
        feet={"fl.z": -0.03, "fr.z": 0.03, "hl.z": 0.05, "hr.z": -0.03},
        graze=pose(neck__pitch=-34, head__pitch=-48, chest__pitch=-9, y=-0.06, ears=12, fl__z=-0.10, fr__z=0.04),
        listens=pose(neck__pitch=12, head__pitch=-4, chest__pitch=4, y=0.01, ears=-20, tail__lift=30),
        lies=lies,
    )


def paint(skin, rig, k=1.0):
    g = Ground(skin, rig, k)
    edge = ragged(g.p, 2, 1, 2.0) + clumps(g.p, 7, 3) * 0.035
    body = g.is_("trunk", "neck")
    g.put(body & (g.y > 0.735 + 0.05 * np.clip(-g.z, 0, 0.3) / 0.3 + edge), DARK)
    g.put(body & (g.y < 0.38 + edge), UNDER)
    g.put(g.is_("crest"), CREST)
    g.put(g.legs & (g.y < 0.27 + ragged(g.p, 0, 6, 1.5) + ragged(g.p, 2, 7, 1.5)), DARK)
    g.put(g.inner, DARK)
    g.put(g.hooves, HOOF)
    skull = g.is_("head")
    g.put(skull & (g.hy > 0.10 + edge), DARK)
    g.put((skull & (g.hz < -0.255 + edge)) | (g.is_("jaw") & (g.hz < -0.2)), UNDER)
    g.put(g.is_("cheek"), np.where(g.hy < -0.02, TIP, COAT))
    g.put(g.is_("jaw") & (g.hz >= -0.2), DARK)
    g.put(g.is_("nose"), SNOUT)
    g.put(g.is_("nose") & (g.n[:, 2] < -0.5) & (np.abs(g.hx - 0.028) < 0.0125) & (np.abs(g.hy + 0.045) < 0.02), NOSTRIL)
    g.put((g.is_("jaw") & (g.n[:, 1] > 0.6) & (g.hz < -0.15)) | (skull & (g.n[:, 1] < -0.6) & (g.hz < -0.24) & (g.hx < 0.045)), MOUTH)
    g.put(g.is_("tusk"), TUSK)
    g.put(g.ears, DARK)
    g.put(g.in_ears, UNDER)
    g.put(g.is_("tail"), np.where(g.y < 0.42, CREST, DARK))
    shade = g.shade(strength=0.10, length=4.0, keep=0.36, patches=0.05, belly=0.36, flows={"trunk": (0, -0.55, 0.83), "neck": (0, -0.6, 0.8)})
    # Pale tips scattered through the bristles.
    pale = (g.strokes > 0) & body & (g.slot == COAT) & (hashed(g.p[:, 2] * 32, g.p[:, 1] * 32, g.p[:, 0] * 8) < 0.16)
    g.put(pale, TIP)
    shade = steps(shade)
    shade = np.where(g.is_("tusk"), 0.82 + 0.3 * np.clip((g.hy + 0.09) / 0.11, 0, 1), shade)
    shade = np.where(g.is_("nose"), np.where(g.n[:, 1] > 0.5, 1.15, 1.0), shade)
    shade = np.where(g.slot == MOUTH, 0.75, shade)
    shade = g.ear_hollow(shade, 0.03, deep=0.45, rim=0.85)
    skin.paint(g.slot, shade)
    legend = {"k": (BLACK, 1.0), "b": (BLACK, 2.2), "g": (GLINT, 1.0), "c": (COAT, 0.86), "d": (COAT, 0.5)}
    skin.paint_decal("eye_r", ["kg", "bk"], legend)
    skin.paint_decal("eye_l", ["gk", "kb"], legend)
    for lid in ("lid_l", "lid_r"):
        skin.paint_decal(lid, ["cc", "dd"], legend)


def clips():
    return hoofed.clips(carriage(), walk=dict(stride=0.92, seconds=0.66, swing=1.0, nod=3.0, neck=-10), trot=dict(stride=1.40, seconds=0.40, duty=0.42, neck=-8, tail=40), gallop=dict(stride=2.6, seconds=0.38, neck=-10, rock=0.9, tail=60, spine=0.7), more=[gore, charge])


def make():
    rig = hoofed.skeleton(BUILD)
    mesh = hoofed.body(rig, BUILD)
    skin = Skin(mesh, bias={"*": (1.15, 1.0, 1.0)})
    paint(skin, rig)
    return Model("wild_boar", rig, mesh, skin, PALETTE, COLOURS, clips())
