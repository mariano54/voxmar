"""The junglefowl: red and green and gold, comb and wattles, a cock's sickle tail."""

import numpy as np

from family import bird
from family.bird import Shape, Way, fin, plume
from kit.xf import V

COAT, GREEN, HACKLE, DEEP, RED, BILL, LEG, EYE, GLINT, PALE, SHEEN = range(11)
PALETTE = [
    {"name": "coat", "of": 0}, {"name": "green", "of": 1}, {"name": "hackle", "of": 0, "tint": [1.30, 1.90, 1.55], "plain": 0.0}, {"name": "deep", "of": 0, "tint": [0.62, 0.55, 0.60], "plain": 0.4}, {"name": "red", "of": 3},
    {"name": "bill", "of": 2, "tint": [0.92, 0.84, 0.90]}, {"name": "leg", "of": 2}, {"name": "eye", "rgb": [20, 14, 14]}, {"name": "glint", "rgb": [236, 140, 44]}, {"name": "pale", "of": 0, "tint": [1.34, 2.30, 2.90], "plain": 0.0}, {"name": "sheen", "of": 1, "tint": [1.2, 1.9, 1.55], "plain": 0.3},
]
COLOURS = [[176, 72, 32], [40, 60, 52], [236, 188, 52], [204, 36, 30]]
SHAPE = Shape(size=0.40, stand=0.66, tilt=16, neck=[(0.19, 0.11), (0.20, 0.03)], thick=[(0.175, 0.155), (0.118, 0.108)], head=0.108, bill=(0.115, 0.042, 0.038, 0.022), tail=(0.36, 0.10, 34), fold=(0.76, 0.32), wing=(0.36, 0.42, 0.42, 0.10, 0.6), leg=0.028, toes=0.19, thigh=0.105)


def cock(m, r, s):
    c, h = r.at["head"], s.head
    # The comb: five points along the crown. The wattles under the bill.
    top = [(0.72, -1.15), (1.45, -1.05), (1.15, -0.72), (1.95, -0.42), (1.45, -0.10), (2.05, 0.25), (1.35, 0.50), (1.60, 1.00), (0.75, 0.85)]
    base = c[1] + 0.70 * h
    ids = [(c[1] + a * h, c[2] + b * h) for a, b in top]
    foot = [(base, z) for _, z in ids]
    for (a, b), (a0, b0) in zip(zip(ids, ids[1:]), zip(foot, foot[1:])):
        fin(m, "comb", [a0, a, b, b0], "head")
    for x in (-1, 1):
        fin(m, "comb", [(c[1] - 0.45 * h, c[2] - 1.10 * h), (c[1] - 0.45 * h, c[2] - 0.45 * h), (c[1] - 1.55 * h, c[2] - 0.70 * h), (c[1] - 1.45 * h, c[2] - 1.05 * h)], "jaw", x=x * 0.022, lean=-x * 0.10)
    # The sickles: long feathers up out of the tail, over, and down.
    a = r.at["tail1"]
    for x, up, far, end, w in ((-0.035, 0.42, 0.52, -0.02, 0.046), (0.035, 0.42, 0.52, -0.02, 0.046), (-0.065, 0.30, 0.42, -0.10, 0.042), (0.065, 0.30, 0.42, -0.10, 0.042), (0.0, 0.50, 0.36, 0.22, 0.040)):
        o = a + V(x * 0.6, 0.02, -0.03)
        pts = [o, o + V(x * 0.5, up * 0.72, far * 0.22), o + V(x, up, far * 0.58), o + V(x * 1.3, up * 0.80, far * 0.88), o + V(x * 1.5, end, far * 1.08)]
        plume(m, "sickle", pts, [w * 0.7, w, w, w * 0.8, 0.0], ["tail1", "tail1", "tail2", "tail2", "tail2"], V(1, 0.0, 0.0))


def colouring(g):
    slot = np.full(len(g.p), COAT)
    trunk = g.of("trunk")
    slot = np.where(trunk & (g.q[:, 1] < 0.03), GREEN, slot)
    slot = np.where(trunk & (g.q[:, 1] < 0.03) & g.scales(0.12, 0.2), SHEEN, slot)
    slot = np.where(trunk & (g.q[:, 1] >= 0.03) & g.scales(0.13, 0.24), DEEP, slot)
    # The hackles: gold, in long points down over the shoulders.
    point = 0.05 * np.abs(np.mod(g.p[:, 0] / 0.055, 1) - 0.5)
    cape = trunk & ((g.up > 0.02 + point * 2) & (g.q[:, 2] < -0.18)) | trunk & (g.q[:, 2] < -0.20 - point) & (g.q[:, 1] > 0.08)
    slot = np.where(cape, np.where(np.mod(np.arctan2(g.p[:, 0], g.p[:, 2] + 0.2) * 5, 1) < 0.25, COAT, HACKLE), slot)
    slot = np.where(trunk & (g.q[:, 2] > 0.30) & (g.q[:, 1] > 0.0), HACKLE, slot)
    slot = np.where(g.wing, np.where(g.out < 0.32, DEEP, np.where(g.out < 0.50, GREEN, COAT)), slot)
    slot = np.where(g.of("fold") & (g.out > 0.32) & (g.out < 0.48) & (g.down < 0.7), SHEEN, slot)
    slot = np.where(g.of("wing") & (g.out > 0.62), GREEN, slot)
    slot = np.where(g.of("tail"), GREEN, slot)
    slot = np.where(g.of("sickle"), np.where(np.mod(g.p[:, 1] * 9 + g.p[:, 2] * 5, 1) < 0.3, SHEEN, GREEN), slot)
    slot = np.where(g.of("thigh"), GREEN, slot)
    head = g.of("head")
    slot = np.where(head, HACKLE, slot)
    slot = np.where(head & (g.h[:, 2] < 0.10) & (g.h[:, 1] < 0.62), RED, slot)
    slot = np.where(head & (np.abs(g.h[:, 1] + 0.25) < 0.22) & (np.abs(g.h[:, 2] - 0.22) < 0.20), PALE, slot)
    slot = np.where(g.of("comb"), RED, slot)
    slot = np.where(g.of("bill", "under"), BILL, slot)
    return np.where(g.of("leg"), LEG, slot)


def make():
    from dataclasses import replace

    k = {"k": (EYE, 1.0), "g": (GLINT, 1.0), "c": (RED, 0.8)}
    return bird.build("junglefowl", replace(SHAPE, extra=cock), Way(stride=0.92, seconds=0.52, run=(1.60, 0.27), beats=8, crows=True, bob=0.06), PALETTE, COLOURS, colouring, (["gg", "kg"], k))
