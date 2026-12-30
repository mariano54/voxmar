"""The reindeer: heavier than a red deer, a white-maned neck held low, broad hooves and
long swept antlers on both sexes."""

from dataclasses import replace

import numpy as np

from family import hoofed
from family.hide import Ground
from kit.actions import Carriage, pose
from kit.model import Model
from kit.parts import horn
from kit.skin import Skin, clumps, ragged, steps
from kit.xf import V
from species import red_deer

COAT, WHITE, HORN, SADDLE, DARK, NOSE, MOUTH, BLACK, GLINT, HOOF = range(10)
PALETTE = [
    {"name": "coat", "of": 0},
    {"name": "white", "of": 1},
    {"name": "horn", "of": 2, "tint": [0.86, 0.82, 0.78]},
    {"name": "saddle", "of": 0, "tint": [1.28, 1.32, 1.36], "plain": 0.5},
    {"name": "dark", "of": 0, "tint": [0.62, 0.60, 0.60], "plain": 0.5},
    {"name": "nose", "rgb": [62, 50, 50]},
    {"name": "mouth", "rgb": [140, 78, 78]},
    {"name": "black", "rgb": [28, 20, 20]},
    {"name": "glint", "rgb": [255, 250, 238]},
    {"name": "hoof", "rgb": [52, 46, 44]},
]
COLOURS = [[120, 98, 78], [226, 220, 206], [190, 176, 150]]


def sweep(m, r):
    """Long beams back, up and forward, palmed at the tips, with shovels over the brow."""
    h = r.at["antlers"]
    for x in (-1, 1):
        P = lambda a, b, c: h + V(a * x, b, c)
        horn(m, "antler", [P(0.05, 0.0, 0.0), P(0.12, 0.10, 0.13), P(0.22, 0.26, 0.21), P(0.28, 0.44, 0.15), P(0.27, 0.57, 0.02), P(0.24, 0.65, -0.10)], [0.028, 0.024, 0.021, 0.019, 0.016, 0.0], "antlers", sides=5)
        for a, b, c, w in (
            (P(0.06, 0.02, 0.01), P(0.065, 0.06, -0.12), P(0.055, 0.15, -0.20), 0.018), (P(0.10, 0.075, 0.09), P(0.15, 0.17, 0.01), P(0.17, 0.27, -0.05), 0.016),
            (P(0.275, 0.40, 0.17), P(0.31, 0.47, 0.25), P(0.32, 0.56, 0.27), 0.014), (P(0.275, 0.50, 0.09), P(0.30, 0.60, 0.13), P(0.30, 0.68, 0.12), 0.014), (P(0.27, 0.57, 0.02), P(0.30, 0.67, 0.02), P(0.30, 0.74, -0.01), 0.013),
        ):
            horn(m, "antler", [a, b, c], [w, w * 0.8, 0.0], "antlers", sides=4)
    for y, z, dy, bone, w in ((1.22, -0.70, -0.13, "neck2", 0.075), (1.10, -0.63, -0.15, "neck1", 0.095), (0.98, -0.53, -0.14, "chest", 0.10)):
        m.tuft("shag", [V(-w, y, z + 0.06), V(0, y + 0.05, z), V(w, y, z + 0.06), V(0, y - 0.02, z + 0.12)], V(0, y + dy, z + 0.02), bone)


R = red_deer.BUILD
BUILD = replace(
    R, pelvis=(0.98, 0.36), chest=(0.96, -0.26), neck=[(1.04, -0.44), (1.13, -0.555), (1.22, -0.645)], head=(1.31, -0.71),
    fore=[(0.87, -0.30), (0.65, -0.20), (0.37, -0.245), (0.080, -0.25), (0.02, -0.33)], hind=[(0.93, 0.35), (0.68, 0.235), (0.42, 0.465), (0.080, 0.40), (0.02, 0.32)], x=0.13, scapula=(1.08, -0.25),
    trunk=[
        (0.53, 1.02, 0.84, 0.07), (0.46, 1.10, 0.75, 0.16, dict(tuck=0.78)), (0.30, 1.135, 0.68, 0.215, dict(tuck=0.8)), (0.10, 1.115, 0.64, 0.225, dict(tuck=0.84)),
        (-0.10, 1.115, 0.60, 0.23, dict(tuck=0.84)), (-0.27, 1.15, 0.60, 0.215, dict(tuck=0.78)), (-0.40, 1.13, 0.69, 0.175, dict(tuck=0.74)), (-0.48, 1.07, 0.81, 0.11),
    ],
    throat=[(0.35, 0.25, 0.14, 0.155), (1.0, 0.215, 0.14, 0.140), (2.0, 0.165, 0.115, 0.112), (3.0, 0.125, 0.095, 0.092), (3.75, 0.095, 0.082, 0.078)],
    skull=[(z, t, b, w * (1.12 if z < -0.2 else 1.04), *more) for z, t, b, w, *more in R.skull],
    eye=tuple((x * 1.045, y, z) for x, y, z in R.eye),
    tail=[(1.05, 0.51), (0.99, 0.575), (0.90, 0.59)],
    fore_limb=[(s, a * 1.18, b * 1.12, c * 1.12) for s, a, b, c in R.fore_limb], hind_limb=[(s, a * 1.18, b * 1.12, c * 1.12) for s, a, b, c in R.hind_limb],
    hoof=0.052, extra=sweep, ear=((0.085, 0.07, 0.015), (0.125, 0.045, 0.04), 0.044, 0.038),
)


def paint(skin, rig):
    g = Ground(skin, rig)
    edge = ragged(g.p, 2, 1, 1.2) + clumps(g.p, 8, 3) * 0.04
    trunk, neck = g.is_("trunk"), g.is_("neck", "shag")
    g.put(trunk & (np.abs(g.z - 0.02) < 0.24 + edge) & (g.y > 0.90 + edge), SADDLE)
    g.put(trunk & (g.y < 0.74 + edge), WHITE)
    g.put(trunk & (np.abs(g.y - 0.77 - edge) < 0.030) & (g.z < 0.30), DARK)
    g.put((trunk | g.legs) & (g.z > 0.44 + ragged(g.p, 1, 4, 1.2)) & (g.y > 0.72), WHITE)
    # The white mane.
    g.put(neck, WHITE)
    g.put(g.is_("neck") & (g.n[:, 1] > 0.35) & (g.y > 1.02 + edge), SADDLE)
    g.put(g.legs & (g.y < 0.60 + ragged(g.p, 0, 6, 1.4) + ragged(g.p, 2, 7, 1.4)), DARK)
    g.put(g.legs & (g.y < 0.155), WHITE)
    g.put(g.hooves, HOOF)
    g.put(g.is_("tail"), np.where(g.n[:, 2] > 0.3, DARK, WHITE))
    skull = g.is_("head")
    g.put(skull & (g.hz < -0.20), DARK)
    g.put((skull & (g.hz < -0.315)) | g.is_("jaw"), WHITE)
    g.put(skull & (g.hz > -0.03), SADDLE)
    g.put(g.is_("nose"), NOSE)
    g.put((g.is_("jaw") & (g.n[:, 1] > 0.6) & (g.hz < -0.1)) | (skull & (g.n[:, 1] < -0.6) & (g.hz < -0.2) & (g.hx < 0.036)), MOUTH)
    g.put(g.is_("antler"), HORN)
    g.put(g.in_ears, WHITE)
    shade = g.shade(strength=0.085, length=4.0, keep=0.42, patches=0.06, belly=0.72, flows={"neck": (0, -0.95, 0.3), "shag": (0, -1, 0.1)})
    shade = np.where(g.is_("antler"), 0.80 + 0.5 * np.clip((g.y - 1.45) / 0.5, 0, 1) + 0.08 * clumps(g.p, 3, 2), shade)
    shade = steps(shade)
    shade = np.where(g.is_("nose"), np.where(g.n[:, 1] > 0.5, 1.5, 1.0), shade)
    shade = np.where(g.slot == MOUTH, 0.7, shade)
    shade = g.ear_hollow(shade, 0.026, deep=0.55)
    skin.paint(g.slot, shade)
    legend = {"k": (BLACK, 1.0), "b": (BLACK, 2.2), "g": (GLINT, 1.0), "p": (SADDLE, 1.1), "c": (COAT, 0.9), "d": (COAT, 0.5)}
    skin.paint_decal("eye_r", ["kgk", "bkk", "pkk"], legend)
    skin.paint_decal("eye_l", ["kgk", "kkb", "kkp"], legend)
    for lid in ("lid_l", "lid_r"):
        skin.paint_decal(lid, ["ccc", "ccc", "ddd"], legend)


def make():
    rig = hoofed.skeleton(BUILD)
    mesh = hoofed.body(rig, BUILD)
    skin = Skin(mesh, bias={"*": (1.15, 1.0, 1.0)})
    paint(skin, rig)
    c = Carriage(
        neck=-4, head=-26, k=1.28, weight=2.0, lying=0.19, middle=0.90, tail=0.5, turns=0.9, tears=0.7, ears=1.1, chews=0.4,
        feet={"fl.z": -0.02, "fr.z": 0.03, "hl.z": 0.05, "hr.z": -0.04},
        graze=pose(neck__pitch=-116, head__pitch=-80, chest__pitch=-18, pelvis__pitch=-3, y=-0.03, ears=10, fl__z=-0.18, fr__z=0.05),
        listens=pose(neck__pitch=18, head__pitch=-4, chest__pitch=3, y=0.006, ears=-22, tail__lift=36, hl__z=0.02),
        lies=hoofed.lying(0.45, neck=-14, head=-18),
    )
    clips = hoofed.clips(c, walk=dict(stride=0.95, seconds=1.02), trot=dict(stride=1.62, seconds=0.58, duty=0.38, spring=0.028, lift=(0.17, 0.12)), gallop=dict(stride=2.6, seconds=0.47, spring=1.3, neck=-18, tail=60, lift=(0.19, 0.17)), more=[hoofed.pawing, hoofed.ram])
    return Model("reindeer", rig, mesh, skin, PALETTE, COLOURS, clips, {"some": {"antlers": 0.8}})
