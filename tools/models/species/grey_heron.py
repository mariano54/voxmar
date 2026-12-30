"""The grey heron: all leg and neck and bill, standing in the shallows like a post."""

import numpy as np

from family import bird
from family.bird import Shape, Way, plume
from kit.xf import V

COAT, DARK, BILL, WHITE, BLACK, LEG, EYE, GLINT, MIST = range(9)
PALETTE = [
    {"name": "coat", "of": 0}, {"name": "dark", "of": 1, "tint": [0.72, 0.72, 0.78]}, {"name": "bill", "of": 2, "tint": [1.06, 1.0, 0.9]}, {"name": "white", "rgb": [238, 238, 236]}, {"name": "black", "rgb": [32, 32, 40]}, {"name": "leg", "rgb": [150, 124, 88]}, {"name": "eye", "rgb": [18, 16, 18]}, {"name": "glint", "rgb": [244, 214, 64]},
    {"name": "mist", "of": 0, "tint": [1.24, 1.24, 1.24]},
]
COLOURS = [[150, 156, 164], [110, 116, 126], [210, 170, 70]]
SHAPE = Shape(size=0.50, stand=1.16, tilt=26, body=[(0.52, 0.075, 0.055, 0.060), (0.34, 0.045, 0.120, 0.125), (0.10, 0.0, 0.185, 0.180), (-0.16, -0.01, 0.200, 0.185), (-0.38, 0.02, 0.150, 0.130)],
    neck=[(0.10, 0.17), (0.20, 0.04), (0.24, -0.09), (0.17, 0.05), (0.08, 0.10)], thick=[(0.100, 0.080), (0.070, 0.058), (0.056, 0.048), (0.052, 0.044), (0.056, 0.046)], head=0.082, bill=(0.36, 0.036, 0.026, 0.0), eye=0.030, tail=(0.24, 0.08, -22), fold=(0.92, 0.29), wing=(0.62, 0.72, 0.44, 0.16, 0.75), leg=0.024, toes=0.23, thigh=0.075)


def more(m, r, s):
    c, h = r.at["head"], s.head
    for x in (-1, 1):
        plume(m, "crest", [c + V(x * 0.03, 0.75 * h, 0.2 * h), c + V(x * 0.035, 0.55 * h, 1.6 * h), c + V(x * 0.03, -0.3 * h, 3.6 * h)], [0.020, 0.016, 0.0], "head", V(0, 1, 0))
    # Long plumes hanging from the foot of its neck, and over its back.
    n = r.at["neck1"]
    for x, z in ((-0.045, 0.0), (0.045, 0.0), (0.0, -0.03)):
        plume(m, "hang", [n + V(x, 0.0, -0.10 + z), n + V(x * 1.2, -0.14, -0.13 + z), n + V(x, -0.30, -0.08 + z)], [0.024, 0.022, 0.0], ["neck1", "body", "body"], V(0, 0.2, -1))


def colouring(g):
    slot = np.full(len(g.p), COAT)
    trunk = g.of("trunk")
    slot = np.where(trunk & (g.q[:, 1] < -0.04) & ~g.neck, WHITE, slot)
    slot = np.where(trunk & (np.abs(g.q[:, 1] + 0.05) < 0.045) & (g.q[:, 2] > -0.3) & ~g.neck, BLACK, slot)
    front = g.neck & (g.n[:, 2] < -0.35)
    slot = np.where(g.neck, MIST, slot)
    slot = np.where(front, WHITE, slot)
    slot = np.where(front & (np.mod(g.p[:, 1] * 11, 1) < 0.45) & (g.x < 0.036) & (g.x > 0.008), BLACK, slot)
    slot = np.where(g.wing, np.where((g.out > 0.55) | (g.of("wing") & (g.down > 0.62)), DARK, COAT), slot)
    slot = np.where(g.of("fold") & (g.out < 0.13), BLACK, slot)
    slot = np.where(g.of("tail"), DARK, slot)
    slot = np.where(g.of("thigh"), WHITE, slot)
    slot = np.where(g.of("head"), WHITE, slot)
    slot = np.where(g.of("head") & (g.h[:, 1] > 0.30) & (g.h[:, 2] > -0.55) & (np.abs(g.h[:, 0]) > 0.28), BLACK, slot)
    slot = np.where(g.of("crest"), BLACK, slot)
    slot = np.where(g.of("hang"), MIST, slot)
    slot = np.where(g.of("bill", "under"), BILL, slot)
    return np.where(g.of("leg"), LEG, slot)


def make():
    from dataclasses import replace

    k = {"k": (EYE, 1.0), "g": (GLINT, 1.0), "c": (WHITE, 0.85)}
    # It flies with its neck drawn back into its shoulders, its legs trailing.
    folded = {"neck1.pitch": 30, "neck2.pitch": 62, "neck3.pitch": -96, "neck4.pitch": -84, "neck5.pitch": 60, "head.pitch": 28}
    way = Way(stride=1.30, seconds=1.15, run=(2.3, 0.62), bob=0.05, beats=2.6, swing=(38, 24), flies=folded, tall=14, flick=0.2, peck=(-36, -105, 78))
    return bird.build("grey_heron", replace(SHAPE, extra=more), way, PALETTE, COLOURS, colouring, (["gk", "gg"], k))
