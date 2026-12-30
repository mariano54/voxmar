"""The gazelle: a slip of a thing, a dark band along its flank, ringed horns, a striped
face."""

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

COAT, WHITE, DARK, BAND, NOSE, MOUTH, BLACK, GLINT, HOOF, FACE = range(10)
PALETTE = [
    {"name": "coat", "of": 0},
    {"name": "white", "of": 1},
    {"name": "dark", "of": 2},
    {"name": "band", "of": 0, "tint": [0.40, 0.36, 0.38], "plain": 0.7},
    {"name": "nose", "rgb": [46, 36, 36]},
    {"name": "mouth", "rgb": [150, 86, 84]},
    {"name": "black", "rgb": [28, 18, 18]},
    {"name": "glint", "rgb": [255, 250, 236]},
    {"name": "hoof", "rgb": [44, 38, 36]},
    {"name": "face", "of": 0, "tint": [0.74, 0.62, 0.54], "plain": 0.6},
]
COLOURS = [[200, 146, 90], [242, 236, 224], [44, 36, 32]]
SIZE = 0.66


def lyre(m, r):
    h = r.at["head"]
    for x in (-1, 1):
        P = lambda a, b, c: h + V(a * x, b, c)
        horn(m, "horn", [P(0.045, 0.085, -0.01), P(0.075, 0.21, 0.05), P(0.120, 0.35, 0.115), P(0.125, 0.48, 0.12), P(0.085, 0.60, 0.08)], [0.030, 0.028, 0.023, 0.016, 0.0], "head", sides=5)


R = red_deer.BUILD
BUILD = replace(R, extra=lyre, bones=None, ear=((0.080, 0.075, 0.015), (0.120, 0.155, 0.04), 0.046, 0.036), hoof=0.036,
    trunk=[(z, t - 0.02, b + 0.035, w * 0.90, *more) for z, t, b, w, *more in R.trunk], fore_limb=[(s, a * 0.90, b * 0.90, c * 0.90) for s, a, b, c in R.fore_limb], hind_limb=[(s, a * 0.92, b * 0.92, c * 0.92) for s, a, b, c in R.hind_limb],
    throat=[(s, a * 0.88, b * 0.88, w * 0.88) for s, a, b, w in R.throat], tail=[(1.12, 0.50), (1.02, 0.55), (0.86, 0.56)], tail_wide=[(0, 0.034, 0.026, 0.026), (1.0, 0.030, 0.024, 0.024), (1.97, 0.016, 0.014, 0.014)])


def paint(skin, rig, k):
    g = Ground(skin, rig)
    y, z, x = g.y / k, g.z / k, g.x / k
    hx, hy, hz = g.hx / k, g.hy / k, g.hz / k
    rag = lambda a, seed, deep=0.9: ragged(g.p, a, seed, deep) / k
    trunk = g.is_("trunk")
    low = 0.90 + 0.05 * np.clip((z + 0.1) / 0.5, 0, 1) + rag(2, 1)
    g.put(trunk & (y < low + 0.075), BAND)
    g.put(trunk & (y < low), WHITE)
    g.put((trunk | g.legs) & (z > 0.45 + rag(1, 4)) & (y > 0.86), WHITE)
    g.put(g.is_("neck") & (g.n[:, 2] < -0.5) & (x < 0.05), WHITE)
    g.put(g.inner, WHITE)
    g.put(g.hooves, HOOF)
    g.put(g.is_("tail"), DARK)
    skull = g.is_("head")
    g.put(skull & (g.n[:, 1] > 0.4) & (hz < 0.0), FACE)
    g.put(skull & (hx > 0.035) & (hy > -0.004) & (g.n[:, 1] > 0.35) & (hz < -0.05), WHITE)
    # From the eye to the corner of the mouth, a dark stripe.
    g.put(skull & (np.abs(g.n[:, 0]) > 0.4) & (np.abs(hy + 0.010 - 0.10 * (hz + 0.15)) < 0.020) & (hz < -0.13), BAND)
    g.put(skull & (hy < -0.042), WHITE)
    g.put(g.is_("jaw"), WHITE)
    g.put(g.is_("nose"), NOSE)
    g.put((g.is_("jaw") & (g.n[:, 1] > 0.6) & (hz < -0.1)) | (skull & (g.n[:, 1] < -0.6) & (hz < -0.2) & (hx < 0.032)), MOUTH)
    g.put(g.is_("horn"), DARK)
    g.put(g.in_ears, WHITE)
    shade = steps(g.shade(strength=0.055, length=3.0, keep=0.55, patches=0.04, belly=0.6 * k, size=6))
    shade = np.where(g.is_("horn"), np.where(np.mod(hy / 0.055, 1) < 0.45, 1.0, 1.9), shade)
    shade = np.where(g.slot == MOUTH, 0.75, shade)
    shade = g.ear_hollow(shade, 0.018, deep=0.5)
    skin.paint(g.slot, shade)
    legend = {"k": (BLACK, 1.0), "b": (BLACK, 2.2), "g": (GLINT, 1.0), "p": (WHITE, 0.95), "c": (COAT, 0.9), "d": (COAT, 0.5)}
    skin.paint_decal("eye_r", ["ppp", "kgk", "bkk"], legend)
    skin.paint_decal("eye_l", ["ppp", "kgk", "kkb"], legend)
    for lid in ("lid_l", "lid_r"):
        skin.paint_decal(lid, ["ccc", "ccc", "ddd"], legend)


def make():
    rig = hoofed.skeleton(BUILD)
    mesh = hoofed.body(rig, BUILD)
    rig.resize(mesh, SIZE)
    skin = Skin(mesh, bias={"*": (1.15, 1.0, 1.0)})
    paint(skin, rig, SIZE)
    c = red_deer.carriage()
    c.neck, c.tail = 4, 1.6
    clips = hoofed.clips(c, walk=dict(stride=0.95, seconds=0.84), trot=dict(stride=1.55, seconds=0.46, duty=0.36, spring=0.034, lift=(0.17, 0.13)), gallop=dict(stride=4.0, seconds=0.37, spring=2.4, duty=0.17, rock=1.1, spine=0.8, neck=-16, tail=74, lift=(0.24, 0.22)), more=[hoofed.pawing, hoofed.ram])
    return Model("gazelle", rig, mesh, skin, PALETTE, COLOURS, clips)
