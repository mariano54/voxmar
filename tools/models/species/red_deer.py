"""The red deer: slender black-toed legs, a shaggy throat, great antlers on the stags."""

import numpy as np

from family import hoofed
from family.hide import Ground
from kit.actions import Carriage, pose
from kit.model import Model
from kit.parts import horn
from kit.skin import Skin, clumps, ragged, steps
from kit.xf import V

COAT, PALE, HORN, DARK, MANE, NOSE, MOUTH, BLACK, GLINT, HOOF, SPOT = range(11)
PALETTE = [
    {"name": "coat", "of": 0},
    {"name": "pale", "of": 1},
    {"name": "horn", "of": 2},
    {"name": "dark", "of": 0, "tint": [0.70, 0.66, 0.66], "plain": 0.6},
    {"name": "mane", "of": 0, "tint": [0.82, 0.74, 0.70], "plain": 0.6},
    {"name": "nose", "rgb": [38, 30, 32]},
    {"name": "mouth", "rgb": [140, 72, 72]},
    {"name": "black", "rgb": [30, 20, 18]},
    {"name": "glint", "rgb": [255, 250, 236]},
    {"name": "hoof", "rgb": [50, 42, 40]},
    {"name": "spot", "of": 0, "tint": [1.20, 1.16, 1.10], "plain": 0.5},
]
COLOURS = [[146, 90, 56], [226, 204, 170], [206, 186, 150]]


def antlers(m, r):
    """A beam out, up and back, coming forward at its crown, with a brow tine, a middle one
    and a fork."""
    h = r.at["antlers"]
    for x in (-1, 1):
        P = lambda a, b, c: h + V(a * x, b, c)
        beam = [P(0.055, 0.0, 0.0), P(0.12, 0.13, 0.07), P(0.215, 0.29, 0.10), P(0.265, 0.45, 0.05), P(0.265, 0.58, -0.03)]
        horn(m, "antler", beam, [0.030, 0.025, 0.022, 0.018, 0.0], "antlers", sides=5)
        for a, b, c, w in (
            (P(0.075, 0.045, 0.02), P(0.10, 0.09, -0.12), P(0.115, 0.17, -0.19), 0.017),
            (P(0.185, 0.24, 0.09), P(0.225, 0.29, -0.02), P(0.235, 0.38, -0.09), 0.015),
            (P(0.258, 0.42, 0.06), P(0.30, 0.52, 0.09), P(0.315, 0.61, 0.09), 0.014),
        ):
            horn(m, "antler", [a, b, c], [w, w * 0.8, 0.0], "antlers", sides=4)


def shag(m, r):
    antlers(m, r)
    # A beard of long hair down the throat.
    for y, z, dy, bone, w in ((1.33, -0.655, -0.10, "neck2", 0.055), (1.21, -0.60, -0.11, "neck1", 0.070), (1.08, -0.52, -0.11, "chest", 0.080)):
        m.tuft("shag", [V(-w, y, z + 0.05), V(0, y + 0.05, z), V(w, y, z + 0.05), V(0, y - 0.02, z + 0.09)], V(0, y + dy, z + 0.01), bone)


BUILD = hoofed.Build(
    pelvis=(1.06, 0.36), chest=(1.05, -0.26), neck=[(1.13, -0.43), (1.28, -0.525), (1.42, -0.59)], head=(1.545, -0.635),
    fore=[(0.96, -0.30), (0.72, -0.20), (0.41, -0.245), (0.085, -0.25), (0.02, -0.32)],
    hind=[(1.02, 0.35), (0.75, 0.235), (0.47, 0.475), (0.085, 0.405), (0.02, 0.33)], x=0.115, scapula=(1.17, -0.25),
    trunk=[
        (0.52, 1.10, 0.94, 0.07), (0.45, 1.17, 0.86, 0.15, dict(tuck=0.75)), (0.30, 1.21, 0.80, 0.19, dict(tuck=0.72)), (0.10, 1.19, 0.79, 0.185, dict(tuck=0.72)),
        (-0.10, 1.185, 0.74, 0.20, dict(tuck=0.74)), (-0.27, 1.215, 0.72, 0.195, dict(tuck=0.68)), (-0.40, 1.20, 0.80, 0.155, dict(tuck=0.65)), (-0.47, 1.15, 0.90, 0.09),
    ],
    throat=[(0.35, 0.21, 0.13, 0.135), (1.0, 0.16, 0.13, 0.118), (2.0, 0.115, 0.10, 0.092), (3.0, 0.085, 0.082, 0.076), (3.75, 0.07, 0.075, 0.068)],
    skull=[
        (0.075, 0.065, -0.07, 0.065), (0.02, 0.098, -0.095, 0.098, dict(up=0.66, low=0.36)), (-0.07, 0.105, -0.095, 0.108, dict(flat=0.6, up=0.68, low=0.38, tuck=0.86)),
        (-0.15, 0.070, -0.080, 0.088, dict(flat=0.6, up=0.70, low=0.30, tuck=0.9)), (-0.25, 0.022, -0.075, 0.062, dict(flat=0.62, base=0.8, up=0.7, low=0.2, tuck=1.0)),
        (-0.33, -0.004, -0.070, 0.054, dict(flat=0.66, base=0.85, up=0.7, low=0.2, tuck=1.0)), (-0.385, -0.018, -0.068, 0.044, dict(flat=0.7, base=0.85, up=0.7, low=0.2, tuck=1.0)),
    ],
    jaw=[(-0.03, -0.075, -0.125, 0.070, dict(flat=0.9, base=0.6)), (-0.18, -0.070, -0.115, 0.050, dict(flat=0.9, base=0.6)), (-0.355, -0.066, -0.096, 0.036, dict(flat=0.9, base=0.6))],
    jaw_at=(-0.05, -0.05),
    nose=[(-0.360, 0.000, -0.052, 0.038, dict(flat=0.8, base=0.6)), (-0.398, -0.012, -0.050, 0.032, dict(flat=0.8, base=0.6))],
    eye=((0.1085, 0.041, -0.070), (0.088, 0.025, -0.150), (0.093, -0.019, -0.070), (0.080, -0.035, -0.150)),
    eye_at=((0.06, -0.18), (0.98, -0.12), (0.98, 0.88), (0.06, 0.82)),
    ear=((0.085, 0.075, 0.015), (0.175, 0.075, 0.05), 0.050, 0.040),
    tail=[(1.13, 0.50), (1.06, 0.575), (0.96, 0.60)], tail_wide=[(0, 0.045, 0.03, 0.03), (0.9, 0.052, 0.03, 0.03), (1.97, 0.012, 0.01, 0.01)],
    fore_limb=[(0.12, 0.04, 0.09, 0.08), (0.75, 0.062, 0.125, 0.125), (1.3, 0.056, 0.090, 0.095), (1.8, 0.046, 0.056, 0.062), (2.2, 0.037, 0.042, 0.046), (2.85, 0.030, 0.032, 0.035), (3.05, 0.034, 0.036, 0.036), (3.3, 0.026, 0.026, 0.031), (3.8, 0.026, 0.026, 0.031), (3.97, 0.031, 0.031, 0.034)],
    hind_limb=[(0.0, 0.05, 0.13, 0.14), (0.40, 0.076, 0.155, 0.165), (0.85, 0.064, 0.095, 0.135), (1.25, 0.048, 0.062, 0.078), (1.75, 0.036, 0.038, 0.050), (2.0, 0.036, 0.038, 0.052), (2.25, 0.029, 0.029, 0.036), (2.8, 0.028, 0.027, 0.032), (2.97, 0.032, 0.031, 0.035)],
    hoof=0.040, hoof_high=0.072, extra=shag, bones=lambda r: r.bone("antlers", "head", r.at["head"] + V(0, 0.085, 0.0), r.at["head"] + V(0, 0.4, 0.05)),
)


def carriage():
    return Carriage(
        neck=2, head=-22, k=1.4, weight=1.6, lying=0.17, middle=0.98, tail=0.6, turns=1.0, tears=0.7, ears=1.3,
        feet={"fl.z": -0.02, "fr.z": 0.03, "hl.z": 0.05, "hr.z": -0.04},
        chews=0.4,
        graze=pose(neck__pitch=-156, head__pitch=-84, chest__pitch=-22, pelvis__pitch=-3, y=-0.045, ears=10, fl__z=-0.20, fr__z=0.05),
        listens=pose(neck__pitch=20, head__pitch=0, chest__pitch=3, y=0.006, ears=-24, tail__lift=40, fl__z=-0.01, fr__z=0.0, hl__z=0.02),
        lies=hoofed.lying(0.50, neck=-14, head=-14),
    )


def paint(skin, rig, k=1.0):
    g = Ground(skin, rig, k)
    edge = ragged(g.p, 2, 1, 1.0) + clumps(g.p, 8, 3) * 0.03
    trunk = g.is_("trunk")
    g.put(trunk & (g.y > 1.165 + edge * 0.6), DARK)
    g.put(trunk & (g.y < 0.835 + edge), PALE)
    # The pale rump about the tail.
    g.put((trunk | g.legs) & (g.z > 0.435 + ragged(g.p, 1, 4, 1.2)) & (g.y > 0.84), PALE)
    g.put(g.is_("tail"), np.where(g.n[:, 2] > 0.3, SPOT, PALE))
    neck = g.is_("neck", "shag")
    g.put(neck & (g.z < -0.44) & (g.n[:, 2] < -0.1) & (g.y < 1.40), MANE)
    g.put(g.is_("shag"), MANE)
    g.put(neck & (g.y > 1.36) & (g.n[:, 2] < -0.35), PALE)
    g.put(g.inner & (g.y > 0.5), PALE)
    down = ragged(g.p, 0, 6, 1.4) + ragged(g.p, 2, 7, 1.4)
    g.put(g.legs & (g.y < 0.42 + down), DARK)
    g.put(g.hooves, HOOF)
    skull = g.is_("head")
    g.put(skull & (g.hz < -0.255), DARK)
    g.put(skull & (g.hy < -0.040) & (g.hz < 0.0), PALE)
    g.put(skull & (g.n[:, 1] > 0.5) & (g.hz > -0.10), DARK)
    g.put(g.is_("jaw"), PALE)
    # A pale ring round each eye.
    g.put(skull & (np.abs(g.hy - 0.005) < 0.052) & (g.hz < -0.055) & (g.hz > -0.17) & (np.abs(g.n[:, 0]) > 0.5), SPOT)
    g.put(g.is_("nose"), NOSE)
    g.put((g.is_("jaw") & (g.n[:, 1] > 0.6) & (g.hz < -0.1)) | (skull & (g.n[:, 1] < -0.6) & (g.hz < -0.2) & (g.hx < 0.032)), MOUTH)
    g.put(g.is_("antler"), HORN)
    g.put(g.ears, COAT)
    g.put(g.in_ears, PALE)
    shade = g.shade(belly=0.85)
    shade = np.where(g.is_("antler"), 0.72 + 0.62 * np.clip((g.y - 1.66) / 0.5, 0, 1) + 0.08 * clumps(g.p, 3, 2), shade)
    shade = steps(shade)
    shade = np.where(g.is_("nose"), np.where(g.n[:, 1] > 0.5, 1.7, 1.0), shade)
    shade = np.where(g.slot == MOUTH, 0.7, shade)
    shade = np.where(g.hooves, np.where(g.y > 0.05, 1.2, 0.95), shade)
    shade = g.ear_hollow(shade, 0.03, deep=0.5)
    skin.paint(g.slot, shade)
    legend = {"k": (BLACK, 1.0), "b": (BLACK, 1.9), "g": (GLINT, 1.0), "p": (SPOT, 1.1), "c": (COAT, 0.9), "d": (COAT, 0.5)}
    skin.paint_decal("eye_r", ["kgk", "bkk", "pkk"], legend)
    skin.paint_decal("eye_l", ["kgk", "kkb", "kkp"], legend)
    for lid in ("lid_l", "lid_r"):
        skin.paint_decal(lid, ["ccc", "ccc", "ddd"], legend)


GAITS = dict(walk=dict(stride=0.95, seconds=1.02), trot=dict(stride=1.45, seconds=0.60, duty=0.38, spring=0.030, lift=(0.16, 0.12)), gallop=dict(stride=2.75, seconds=0.46, spring=1.5, neck=-18, tail=70, lift=(0.20, 0.18)), more=[hoofed.pawing, hoofed.ram])


def make():
    rig = hoofed.skeleton(BUILD)
    mesh = hoofed.body(rig, BUILD)
    skin = Skin(mesh, bias={"*": (1.15, 1.0, 1.0)})
    paint(skin, rig)
    c = carriage()
    clips = hoofed.clips(c, **GAITS)
    return Model("red_deer", rig, mesh, skin, PALETTE, COLOURS, clips, {"some": {"antlers": 0.5}})
