"""The sunwing: a bird the sun made, its feathers going from ember to white fire, with a
crest and three long streamers."""

import numpy as np

from family import bird
from family.bird import Shape, Way, plume
from kit.xf import V

COAT, DEEP, PALE, GOLD, WHITE, LEG, EYE, GLINT = range(8)
PALETTE = [
    {"name": "coat", "of": 0, "glow": 0.45}, {"name": "deep", "of": 1, "glow": 0.35}, {"name": "pale", "of": 2, "glow": 0.9}, {"name": "gold", "of": 3, "glow": 0.8}, {"name": "white", "rgb": [255, 250, 226], "glow": 1.0}, {"name": "leg", "of": 1, "tint": [0.62, 0.55, 0.6]}, {"name": "eye", "rgb": [70, 22, 14]}, {"name": "glint", "rgb": [255, 252, 230], "glow": 1.0},
]
COLOURS = [[250, 170, 50], [230, 90, 30], [255, 230, 120], [255, 210, 80]]
SHAPE = Shape(size=0.48, stand=0.60, tilt=22, body=[(z, y, hh * 0.90, hw * 0.90) for z, y, hh, hw in bird.BODY], neck=[(0.18, 0.09), (0.18, 0.03), (0.10, 0.05)], thick=[(0.145, 0.125), (0.098, 0.090), (0.092, 0.084)], head=0.105, bill=(0.130, 0.038, 0.034, 0.030), tail=(0.62, 0.17, 6), fork=0.22, fold=(0.98, 0.31), wing=(0.48, 0.78, 0.48, 0.24, 0.55), leg=0.022, toes=0.17, thigh=0.085)


def more(m, r, s):
    c, h = r.at["head"], s.head
    for x, up, back in ((0.0, 2.3, 1.6), (-0.28, 1.9, 2.0), (0.28, 1.9, 2.0), (-0.5, 1.3, 2.1), (0.5, 1.3, 2.1)):
        plume(m, "crest", [c + V(x * 0.8, 0.70, -0.2) * h, c + V(x * 1.1, 0.7 + (up - 0.7) * 0.62, back * 0.42) * h, c + V(x * 1.7, up, back) * h], [0.018, 0.026, 0.0], "head", V(1, 0.0, 0.0))
    a, b, e = r.at["tail1"], r.at["tail2"], r.end("tail2")
    d = e - a
    for x, k, y in ((0.0, 2.15, 0.06), (-0.09, 1.75, 0.0), (0.09, 1.75, 0.0)):
        plume(m, "stream", [a + V(x * 0.4, 0.02, 0), b + V(x, 0.02 + y * 0.5, 0), a + d * k * 0.72 + V(x * 1.8, y, 0), a + d * k * 0.90 + V(x * 2.2, y, 0), a + d * k + V(x * 2.3, y * 0.4, 0)], [0.022, 0.024, 0.022, 0.050, 0.0], ["tail1", {"tail1": 0.4, "tail2": 0.6}, "tail2", "tail2", "tail2"], V(0, 1, 0))


def colouring(g):
    slot = np.full(len(g.p), COAT)
    trunk = g.of("trunk")
    slot = np.where(trunk & g.scales(0.13, 0.22) & (g.q[:, 1] > -0.05), GOLD, slot)
    slot = np.where(trunk & (g.q[:, 1] < -0.10) & (g.q[:, 2] > -0.3), DEEP, slot)
    slot = np.where(trunk & (g.q[:, 2] < -0.26) & (g.q[:, 1] < 0.05) | g.neck & (g.up > 0.35), GOLD, slot)
    a = np.where(g.of("fold"), g.out, np.maximum(g.down * 0.95, g.out * 0.95 - 0.1)) + 0.06 * g.fine
    slot = np.where(g.wing, np.where(a < 0.26, DEEP, np.where(a < 0.48, COAT, np.where(a < 0.72, GOLD, np.where(a < 0.90, PALE, WHITE)))), slot)
    slot = np.where(g.of("tail"), np.where(g.trail > 0.80, PALE, np.where(g.trail > 0.45, GOLD, DEEP)), slot)
    slot = np.where(g.of("head"), GOLD, slot)
    slot = np.where(g.of("head") & (np.abs(g.h[:, 1] - 0.15) < 0.24) & (np.abs(g.h[:, 0]) > 0.3), DEEP, slot)
    z = (g.p[:, 2] - g.p[:, 2].min()) / (g.p[:, 2].max() - g.p[:, 2].min())
    slot = np.where(g.of("stream"), np.where(z > 0.90, WHITE, np.where(z > 0.74, PALE, GOLD)), slot)
    slot = np.where(g.of("crest"), np.where(g.h[:, 2] > 1.1, WHITE, PALE), slot)
    slot = np.where(g.of("thigh"), DEEP, slot)
    slot = np.where(g.of("bill", "under"), DEEP, slot)
    return np.where(g.of("leg"), LEG, slot)


def make():
    from dataclasses import replace

    k = {"k": (EYE, 1.0), "g": (GLINT, 1.0), "c": (DEEP, 0.8)}
    return bird.build("sunwing", replace(SHAPE, extra=more), Way(stride=0.85, seconds=0.62, run=(1.55, 0.32), beats=3.4, swing=(46, 32), bob=0.05, flick=0.4), PALETTE, COLOURS, colouring, (["gk", "gg"], k))
