"""The mallard: a drake, bottle-green and grey, blue in its wing, two curls on its tail."""

import numpy as np

from family import bird
from family.bird import Shape, Way, plume
from kit.xf import V

COAT, BROWN, HEAD, RING, BREAST, BLUE, BLACK, BILL, LEG, EYE, GLINT, PALE = range(12)
PALETTE = [
    {"name": "coat", "of": 0, "tint": [1.36, 1.46, 1.56], "plain": 0.6}, {"name": "brown", "of": 1}, {"name": "head", "rgb": [28, 104, 66]}, {"name": "ring", "rgb": [240, 240, 232]}, {"name": "breast", "rgb": [112, 60, 42]}, {"name": "blue", "rgb": [58, 86, 190]},
    {"name": "black", "rgb": [34, 34, 38]}, {"name": "bill", "of": 2, "tint": [0.96, 1.05, 1.0]}, {"name": "leg", "rgb": [236, 120, 44]}, {"name": "eye", "rgb": [16, 14, 16]}, {"name": "glint", "rgb": [230, 240, 226]}, {"name": "pale", "of": 0, "tint": [1.75, 1.85, 1.95], "plain": 0.6},
]
COLOURS = [[126, 116, 104], [88, 74, 62], [230, 170, 40]]
SHAPE = Shape(size=0.44, stand=0.46, tilt=6, body=[(0.56, 0.095, 0.060, 0.080), (0.38, 0.045, 0.150, 0.165), (0.12, -0.01, 0.235, 0.245), (-0.16, -0.02, 0.255, 0.255), (-0.40, 0.02, 0.195, 0.190)], neck=[(0.16, 0.10), (0.18, 0.03)], thick=[(0.145, 0.125), (0.105, 0.098)], head=0.125, bill=(0.185, 0.040, 0.070, 0.006), tail=(0.24, 0.10, 16), fold=(0.86, 0.27), wing=(0.36, 0.60, 0.34, 0.22, 0.25), leg=0.028, toes=0.17, thigh=0.09)


def more(m, r, s):
    c, h = r.at["head"], s.head
    # The bill is flat and broad to its end.
    e = c + V(0, -0.30 * h, -1.0 * h)
    m.loft("bill", [np.array([e + V(x * w, y, -z) for x, y in ((0.7, 0.020), (1, -0.004), (-1, -0.004), (-0.7, 0.020))]) for z, w in ((0.05, 0.052), (0.13, 0.066), (0.175, 0.050))], ["head"] * 3)
    a = r.end("tail1")
    for x in (-0.03, 0.03):
        plume(m, "curl", [a + V(x, 0.02, 0.0), a + V(x, 0.10, 0.06), a + V(x, 0.15, 0.01), a + V(x, 0.11, -0.05)], [0.022, 0.024, 0.020, 0.0], "tail1", V(1, 0, 0))
    # Webs between the toes.
    for n in ("hl", "hr"):
        t = r.at[f"{n}_toe"] - V(0, 0.012, 0)
        for x in (-1, 1):
            q = [t, t + V(x * 0.090, 0.002, -0.135), t + V(0, 0.002, -0.165)]
            ids = [m.vert(p, f"{n}_toe") for p in q]
            m.tri(*(ids if np.cross(q[1] - q[0], q[2] - q[0])[1] > 0 else ids[::-1]), "leg")


def colouring(g):
    slot = np.full(len(g.p), COAT)
    trunk = g.of("trunk")
    slot = np.where(trunk & (g.big > 0.1) & (np.mod(g.q[:, 2] * 32 * 0.44, 2) < 1), PALE, slot)
    slot = np.where(trunk & (g.q[:, 1] > 0.12), BROWN, slot)
    slot = np.where(trunk & (g.q[:, 2] < -0.22) & (g.q[:, 1] < 0.16) | g.neck & (g.up < 0.42), BREAST, slot)
    slot = np.where(g.neck & (g.up >= 0.42), HEAD, slot)
    slot = np.where(g.neck & (np.abs(g.up - 0.40) < 0.085), RING, slot)
    slot = np.where(trunk & (g.q[:, 2] > 0.36), BLACK, slot)
    slot = np.where(g.wing, np.where(g.out > 0.62, BROWN, COAT), slot)
    slot = np.where(g.of("fold") & (g.down < 0.35), BROWN, slot)
    blue = g.of("fold") & (np.abs(g.out - 0.55) < 0.10) & (g.down > 0.32) | g.of("wing") & (g.down > 0.62) & (g.out < 0.42) & (g.out > 0.05) & (g.high > 0)
    rim = g.of("fold") & (np.abs(np.abs(g.out - 0.55) - 0.125) < 0.028) & (g.down > 0.32) | g.of("wing") & (np.abs(g.down - 0.56) < 0.06) & (g.out < 0.42) & (g.high > 0)
    slot = np.where(blue, BLUE, np.where(rim, RING, slot))
    slot = np.where(g.of("wing") & (g.high < 0) & (g.down < 0.6), RING, slot)
    slot = np.where(g.of("tail"), np.where(g.x > 0.04, RING, BROWN), slot)
    slot = np.where(g.of("curl"), BLACK, slot)
    slot = np.where(g.of("thigh"), COAT, slot)
    slot = np.where(g.of("head"), HEAD, slot)
    slot = np.where(g.of("bill", "under"), BILL, slot)
    slot = np.where(g.of("bill") & (g.h[:, 2] < -2.25), BLACK, slot)
    return np.where(g.of("leg"), LEG, slot)


def make():
    from dataclasses import replace

    k = {"k": (EYE, 1.0), "g": (GLINT, 1.0), "c": (HEAD, 0.8)}
    s = replace(SHAPE, extra=more)
    return bird.build("mallard", s, Way(stride=0.62, seconds=0.46, run=(1.10, 0.26), beats=8, swing=(48, 32), bob=0.02, flick=1.4, flies={"neck1.pitch": -34, "neck2.pitch": -26, "head.pitch": 56}, peck=(-26, -60, 10)), PALETTE, COLOURS, colouring, (["gk", "kk"], k))
