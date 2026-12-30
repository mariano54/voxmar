"""The pheasant: a copper cock, green-headed, red round the eye, a white ring, a tail as
long as the rest of it."""

import numpy as np

from family import bird
from family.bird import Shape, Way, plume
from kit.xf import V

COAT, BROWN, PALE, RED, GREEN, RING, DARK, BILL, LEG, EYE, GLINT, GOLD = range(12)
PALETTE = [
    {"name": "coat", "of": 0}, {"name": "brown", "of": 1}, {"name": "pale", "of": 0, "tint": [1.28, 1.95, 2.5], "plain": 0.0}, {"name": "red", "of": 3}, {"name": "green", "rgb": [34, 84, 66]}, {"name": "ring", "of": 0, "tint": [1.40, 2.60, 6.0], "plain": 0.0},
    {"name": "dark", "of": 1, "tint": [0.42, 0.42, 0.52], "plain": 0.7}, {"name": "bill", "of": 2, "tint": [0.95, 0.95, 0.95]}, {"name": "leg", "rgb": [146, 132, 116]}, {"name": "eye", "rgb": [16, 12, 14]}, {"name": "glint", "rgb": [240, 190, 70]}, {"name": "gold", "of": 0, "tint": [1.18, 1.42, 1.1], "plain": 0.2},
]
COLOURS = [[176, 96, 42], [120, 72, 36], [226, 196, 120], [200, 40, 34]]
SHAPE = Shape(size=0.42, stand=0.60, tilt=10, neck=[(0.19, 0.12), (0.19, 0.04)], thick=[(0.150, 0.130), (0.100, 0.092)], head=0.108, bill=(0.115, 0.042, 0.038, 0.022), tail=(1.30, 0.045, 12), fork=-0.10, fold=(0.78, 0.31), wing=(0.36, 0.44, 0.40, 0.10, 0.55), leg=0.026, toes=0.18, thigh=0.095)


def more(m, r, s):
    a, b, c = r.at["tail1"], r.at["tail2"], r.end("tail2")
    for x, k in ((-1, 0.62), (1, 0.62)):
        plume(m, "tail", [a + V(x * 0.04, 0, 0), a + (b - a) + V(x * 0.075, -0.01, 0), a + (c - a) * k + V(x * 0.09, -0.02, 0)], [0.04, 0.035, 0.0], ["tail1", {"tail1": 0.4, "tail2": 0.6}, "tail2"], V(0, 1, -0.2))
    # The ear tufts at the back of its crown.
    h, q = s.head, r.at["head"]
    for x in (-1, 1):
        m.tuft("horn", [q + V(x * 0.3 - 0.12, 0.75, 0.25) * h, q + V(x * 0.3 + 0.12, 0.75, 0.25) * h, q + V(x * 0.35, 0.5, 0.6) * h], q + V(x * 0.5, 1.25, 1.15) * h, "head")


def colouring(g):
    slot = np.full(len(g.p), COAT)
    trunk = g.of("trunk")
    slot = np.where(trunk & (g.q[:, 1] > 0.06) & (g.q[:, 2] < 0.25), GOLD, slot)
    scale = g.scales(0.115, 0.22)
    slot = np.where(trunk & scale, DARK, slot)
    slot = np.where(trunk & (g.q[:, 1] > 0.06) & ~scale & (np.mod(g.p[:, 2] * 8, 1) < 0.25), PALE, slot)
    slot = np.where(trunk & (g.q[:, 1] < -0.15) | g.of("thigh"), BROWN, slot)
    slot = np.where(g.wing, np.where(g.out > 0.45, BROWN, GOLD), slot)
    slot = np.where(g.wing & g.scales(0.11, 0.24), np.where(g.out > 0.45, PALE, DARK), slot)
    slot = np.where(g.neck & (g.up > 0.36), GREEN, slot)
    slot = np.where(g.neck & (np.abs(g.up - 0.34) < 0.075), RING, slot)
    slot = np.where(g.of("tail"), np.where(np.mod(g.trail * 13, 1) < 0.30, DARK, GOLD), slot)
    head = g.of("head")
    slot = np.where(head | g.of("horn"), GREEN, slot)
    slot = np.where(head & (g.h[:, 2] < 0.15) & (np.abs(g.h[:, 1] - 0.05) < 0.48) & (np.abs(g.h[:, 0]) > 0.35), RED, slot)
    slot = np.where(g.of("bill", "under"), BILL, slot)
    return np.where(g.of("leg"), LEG, slot)


def make():
    from dataclasses import replace

    k = {"k": (EYE, 1.0), "g": (GLINT, 1.0), "c": (RED, 0.8)}
    return bird.build("pheasant", replace(SHAPE, extra=more), Way(stride=0.90, seconds=0.52, run=(1.70, 0.27), beats=10, bob=0.06, flick=0.5), PALETTE, COLOURS, colouring, (["gg", "kg"], k))
