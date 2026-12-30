"""The mouflon: a wild sheep, chestnut with a pale saddle, white stockings and great
curled horns on the rams."""

import numpy as np

from family import hoofed
from family.hide import Ground
from kit.actions import Carriage, pose
from kit.model import Model
from kit.parts import horn
from kit.skin import Skin, clumps, ragged, steps
from kit.xf import V

COAT, WHITE, HORN, SADDLE, DARK, NOSE, MOUTH, BLACK, IRIS, HOOF, GLINT = range(11)
PALETTE = [
    {"name": "coat", "of": 0},
    {"name": "white", "of": 1},
    {"name": "horn", "of": 2},
    {"name": "saddle", "of": 0, "tint": [1.38, 1.62, 1.90], "plain": 0.4},
    {"name": "dark", "of": 0, "tint": [0.54, 0.50, 0.50], "plain": 0.5},
    {"name": "nose", "rgb": [70, 54, 52]},
    {"name": "mouth", "rgb": [150, 86, 84]},
    {"name": "black", "rgb": [26, 18, 16]},
    {"name": "iris", "rgb": [206, 160, 70]},
    {"name": "hoof", "rgb": [58, 48, 42]},
    {"name": "glint", "rgb": [255, 250, 236]},
]
COLOURS = [[150, 96, 60], [232, 222, 204], [150, 126, 98]]


def curls(m, r):
    """Back, out, down and round forward beside the cheek."""
    h = r.at["horns"]
    for x in (-1, 1):
        P = lambda a, b, c: h + V(a * x, b, c)
        path = [P(0.045, 0.0, 0.0), P(0.070, 0.085, 0.060), P(0.115, 0.095, 0.155), P(0.165, 0.010, 0.215), P(0.195, -0.110, 0.180), P(0.200, -0.165, 0.080), P(0.205, -0.135, 0.0), P(0.225, -0.080, -0.035)]
        horn(m, "horn", path, [0.050, 0.050, 0.046, 0.042, 0.036, 0.028, 0.017, 0.0], "horns", sides=5)


BUILD = hoofed.Build(
    pelvis=(0.75, 0.29), chest=(0.74, -0.21), neck=[(0.80, -0.34), (0.90, -0.41)], head=(0.985, -0.46),
    fore=[(0.665, -0.245), (0.485, -0.165), (0.275, -0.195), (0.065, -0.20), (0.02, -0.255)],
    hind=[(0.70, 0.285), (0.515, 0.19), (0.31, 0.365), (0.065, 0.315), (0.02, 0.26)], x=0.115, scapula=(0.83, -0.20),
    trunk=[
        (0.42, 0.78, 0.64, 0.055), (0.375, 0.845, 0.565, 0.13, dict(tuck=0.75)), (0.26, 0.885, 0.505, 0.175, dict(tuck=0.75)), (0.08, 0.875, 0.475, 0.185, dict(tuck=0.8)),
        (-0.09, 0.875, 0.455, 0.19, dict(tuck=0.8)), (-0.22, 0.89, 0.46, 0.18, dict(tuck=0.75)), (-0.33, 0.865, 0.53, 0.145, dict(tuck=0.7)), (-0.39, 0.82, 0.62, 0.09),
    ],
    throat=[(0.4, 0.19, 0.12, 0.13), (1.0, 0.155, 0.115, 0.115), (2.0, 0.115, 0.095, 0.092), (2.7, 0.085, 0.082, 0.075)],
    skull=[
        (0.065, 0.055, -0.065, 0.060), (0.015, 0.088, -0.090, 0.090, dict(up=0.68, low=0.36)), (-0.065, 0.088, -0.090, 0.096, dict(flat=0.6, up=0.68, low=0.36, tuck=0.86)),
        (-0.135, 0.062, -0.078, 0.080, dict(flat=0.62, up=0.68, low=0.30, tuck=0.9)), (-0.215, 0.026, -0.070, 0.056, dict(flat=0.62, base=0.8, up=0.7, low=0.2, tuck=1.0)),
        (-0.275, 0.0, -0.064, 0.048, dict(flat=0.66, base=0.85, up=0.7, low=0.2, tuck=1.0)), (-0.315, -0.020, -0.060, 0.038, dict(flat=0.7, base=0.85, up=0.7, low=0.2, tuck=1.0)),
    ],
    jaw=[(-0.03, -0.070, -0.112, 0.060, dict(flat=0.9, base=0.6)), (-0.16, -0.064, -0.100, 0.044, dict(flat=0.9, base=0.6)), (-0.295, -0.060, -0.086, 0.032, dict(flat=0.9, base=0.6))],
    jaw_at=(-0.05, -0.04), nose=[],
    eye=((0.096, 0.031, -0.065), (0.080, 0.017, -0.135), (0.0826, -0.026, -0.065), (0.072, -0.036, -0.135)), eye_at=((0.08, -0.16), (0.90, -0.08), (0.90, 0.90), (0.08, 0.84)), eye_size=(2, 2),
    ear=((0.078, 0.045, 0.02), (0.125, 0.012, 0.045), 0.036, 0.032),
    tail=[(0.80, 0.41), (0.72, 0.455), (0.63, 0.465)], tail_wide=[(0, 0.035, 0.025, 0.025), (0.9, 0.040, 0.025, 0.025), (1.97, 0.012, 0.01, 0.01)],
    fore_limb=[(0.12, 0.045, 0.085, 0.075), (0.75, 0.066, 0.115, 0.115), (1.3, 0.058, 0.080, 0.086), (1.82, 0.044, 0.050, 0.056), (2.2, 0.036, 0.038, 0.041), (2.85, 0.030, 0.031, 0.033), (3.06, 0.034, 0.035, 0.035), (3.35, 0.027, 0.026, 0.030), (3.97, 0.031, 0.030, 0.033)],
    hind_limb=[(0.0, 0.05, 0.115, 0.115), (0.40, 0.078, 0.140, 0.145), (0.85, 0.066, 0.088, 0.115), (1.25, 0.048, 0.057, 0.070), (1.75, 0.036, 0.036, 0.047), (2.0, 0.036, 0.037, 0.048), (2.3, 0.029, 0.028, 0.034), (2.97, 0.032, 0.030, 0.034)],
    hoof=0.040, hoof_high=0.060, extra=curls, bones=lambda r: r.bone("horns", "head", r.at["head"] + V(0, 0.082, -0.02), r.at["head"] + V(0, 0.2, 0.05)), lids=0.165,
)


def carriage(k=0.95):
    return Carriage(
        neck=-2, head=-24, k=k, weight=1.3, lying=0.17, middle=0.98, tail=0.6, turns=0.9, tears=0.6, chews=0.4, ears=1.2,
        feet={"fl.z": -0.02, "fr.z": 0.03, "hl.z": 0.05, "hr.z": -0.04},
        graze=pose(neck__pitch=-122, head__pitch=-78, chest__pitch=-16, pelvis__pitch=-2, y=-0.035, ears=10, fl__z=-0.17, fr__z=0.05),
        listens=pose(neck__pitch=16, head__pitch=-4, chest__pitch=3, y=0.006, ears=-20, tail__lift=30, hl__z=0.02),
        lies=hoofed.lying(0.46, neck=-14, head=-20),
    )


def paint(skin, rig):
    g = Ground(skin, rig)
    edge = ragged(g.p, 2, 1, 1.1) + clumps(g.p, 7, 3) * 0.03
    trunk, neck = g.is_("trunk"), g.is_("neck")
    g.put((trunk | neck) & (g.n[:, 1] > 0.5) & (g.x < 0.036), DARK)
    # The rams' pale saddle, high on the flank.
    g.put(trunk & (np.hypot((g.z - 0.06) / 0.115, (g.y - 0.76) / 0.095) < 1 + clumps(g.p, 4, 6) * 0.3), SADDLE)
    g.put(trunk & (g.y < 0.565 + edge), WHITE)
    g.put(trunk & (g.y >= 0.555) & (g.y < 0.60 + edge) & (g.slot != WHITE), DARK)
    g.put(trunk & (g.z > 0.36 + ragged(g.p, 1, 4, 0.8)), WHITE)
    g.put(neck & (g.n[:, 2] < -0.35) & (g.y < 0.90), DARK)
    down = ragged(g.p, 0, 6, 1.2) + ragged(g.p, 2, 7, 1.2)
    g.put(g.legs & (g.y < 0.43 + down), DARK)
    g.put(g.legs & (g.y < 0.27 + down * 0.6), WHITE)
    g.put(g.inner, WHITE)
    g.put(g.hooves, HOOF)
    skull = g.is_("head")
    g.put((skull & (g.hz < -0.195 + ragged(g.p, 1, 5, 0.8))) | g.is_("jaw"), WHITE)
    g.put(skull & (np.abs(g.n[:, 0]) > 0.4) & (g.hz > -0.125) & (g.hz < -0.055) & (np.abs(g.hy + 0.004) < 0.045), WHITE)
    g.put(skull & (g.hz < -0.292) & (g.hy > -0.040), NOSE)
    g.put((g.is_("jaw") & (g.n[:, 1] > 0.6) & (g.hz < -0.1)) | (skull & (g.n[:, 1] < -0.6) & (g.hz < -0.18) & (g.hx < 0.028)), MOUTH)
    g.put(g.is_("horn"), HORN)
    g.put(g.is_("tail"), DARK)
    g.put(g.in_ears, WHITE)
    shade = g.shade(strength=0.085, length=3.0, keep=0.44, patches=0.06, belly=0.55, size=7)
    # Rings along the horns.
    d = np.linalg.norm(g.p - (rig.at["horns"] + V(0, -0.03, 0.10)) * V(0, 1, 1) - g.p * V(1, 0, 0), axis=1)
    turn = np.arctan2(g.p[:, 1] - rig.at["horns"][1] + 0.03, g.p[:, 2] - rig.at["horns"][2] - 0.10)
    shade = np.where(g.is_("horn"), np.where(np.mod(turn * d.clip(0.05) / 0.045, 1) < 0.42, 0.74, 1.12), shade)
    shade = steps(shade)
    shade = np.where(g.slot == MOUTH, 0.75, shade)
    shade = g.ear_hollow(shade, 0.018, deep=0.5)
    skin.paint(g.slot, shade)
    legend = {"k": (BLACK, 1.0), "O": (IRIS, 1.0), "o": (IRIS, 0.75), "g": (GLINT, 1.0), "c": (COAT, 0.9), "d": (COAT, 0.5)}
    skin.paint_decal("eye_r", ["kk", "Ok"], legend)
    skin.paint_decal("eye_l", ["kk", "kO"], legend)
    for lid in ("lid_l", "lid_r"):
        skin.paint_decal(lid, ["cc", "dd"], legend)


GAITS = dict(walk=dict(stride=1.0, seconds=0.80, nod=3.6), trot=dict(stride=1.5, seconds=0.48, duty=0.40, spring=0.026, lift=(0.15, 0.12)), gallop=dict(stride=2.7, seconds=0.42, spring=1.4, neck=-20, tail=40, lift=(0.19, 0.17)), more=[hoofed.pawing, hoofed.ram])


def make():
    rig = hoofed.skeleton(BUILD)
    mesh = hoofed.body(rig, BUILD)
    skin = Skin(mesh, bias={"*": (1.15, 1.0, 1.0)})
    paint(skin, rig)
    return Model("mouflon", rig, mesh, skin, PALETTE, COLOURS, hoofed.clips(carriage(), **GAITS), {"some": {"horns": 0.5}})
