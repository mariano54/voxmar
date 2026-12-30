"""The quail: a small round bird, streaked, its eye striped with cream."""

import numpy as np

from family import bird
from family.bird import Shape, Way

COAT, WING, DARK, CREAM, BREAST, BILL, LEG, EYE, GLINT = range(9)
PALETTE = [
    {"name": "coat", "of": 0}, {"name": "wing", "of": 1, "tint": [1.25, 1.22, 1.16]}, {"name": "dark", "of": 1, "tint": [0.62, 0.58, 0.56], "plain": 0.4}, {"name": "cream", "of": 0, "tint": [1.52, 1.68, 1.92], "plain": 0.4}, {"name": "breast", "of": 0, "tint": [1.18, 1.06, 0.92], "plain": 0.3},
    {"name": "bill", "of": 2, "tint": [1.3, 1.25, 1.3]}, {"name": "leg", "rgb": [206, 156, 118]}, {"name": "eye", "rgb": [26, 18, 16]}, {"name": "glint", "rgb": [240, 220, 196]},
]
COLOURS = [[150, 120, 86], [90, 70, 50], [60, 50, 40]]
SHAPE = Shape(size=0.30, stand=0.52, tilt=14, body=[(z, y, hh * 1.08, hw * 1.12) for z, y, hh, hw in bird.BODY], neck=[(0.13, 0.09), (0.13, 0.05)], thick=[(0.18, 0.160), (0.135, 0.125)], head=0.120, bill=(0.085, 0.040, 0.034, 0.016), tail=(0.16, 0.07, -22), fold=(0.74, 0.32), wing=(0.36, 0.44, 0.38, 0.12, 0.45), leg=0.026, toes=0.16)


def colouring(g):
    slot = np.full(len(g.p), COAT)
    trunk = g.of("trunk")
    slot = np.where(trunk & (g.q[:, 1] < 0.02) & ~g.neck, BREAST, slot)
    slot = np.where(trunk & (g.q[:, 1] < -0.14), CREAM, slot)
    slot = np.where(g.wing, WING, slot)
    edge = g.scales(0.115, 0.26)
    slot = np.where((g.wing & (g.out < 0.7) | trunk & (g.q[:, 1] > 0.05)) & edge, DARK, slot)
    # Cream shafts down its back, and streaks on its flanks.
    slot = np.where((trunk & (g.high > 0.4) & (np.abs(g.x - 0.10) < 0.022)) | g.wing & edge & (np.mod(g.p[:, 2] * 7, 1) < 0.35), CREAM, slot)
    head = g.of("head")
    slot = np.where(head, COAT, slot)
    slot = np.where(head & (g.h[:, 1] > 0.62), DARK, slot)
    slot = np.where(head & (np.abs(g.h[:, 1] - 0.62) < 0.16) & (np.abs(g.h[:, 0]) > 0.3), CREAM, slot)
    slot = np.where(head & (g.h[:, 1] < -0.42) & (g.h[:, 2] < 0.2), CREAM, slot)
    slot = np.where(g.neck & (np.abs(g.up - 0.55) < 0.12) & (g.p[:, 2] < g.p[:, 2][g.neck].mean() + 0.02), DARK, slot)
    slot = np.where(g.of("tail"), np.where(np.mod(g.trail * 4, 1) < 0.4, DARK, COAT), slot)
    slot = np.where(g.of("bill", "under"), BILL, slot)
    return np.where(g.of("leg"), LEG, slot)


def make():
    k = {"k": (EYE, 1.0), "g": (GLINT, 1.0), "c": (COAT, 0.8)}
    return bird.build("quail", SHAPE, Way(stride=0.70, seconds=0.34, run=(1.35, 0.234), beats=12, flick=0.6), PALETTE, COLOURS, colouring, (["kg", "kk"], k))
