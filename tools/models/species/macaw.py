"""The macaw: scarlet, yellow and blue in bars across its wing, a bare white face and a
great hooked bill."""

import numpy as np

from family import bird
from family.bird import Shape, Way, plume
from kit.xf import V

COAT, BLUE, FACE, YELLOW, BLACK, IVORY, LEG, EYE, GLINT, DEEP, SKY = range(11)
PALETTE = [
    {"name": "coat", "of": 0}, {"name": "blue", "of": 1}, {"name": "face", "of": 2}, {"name": "yellow", "rgb": [250, 200, 44]}, {"name": "black", "rgb": [36, 32, 36]}, {"name": "ivory", "rgb": [236, 224, 196]}, {"name": "leg", "rgb": [84, 78, 80]}, {"name": "eye", "rgb": [16, 14, 16]}, {"name": "glint", "rgb": [246, 230, 140]},
    {"name": "deep", "of": 0, "tint": [0.70, 0.60, 0.64], "plain": 0.8}, {"name": "sky", "of": 1, "tint": [1.6, 1.5, 1.18]},
]
COLOURS = [[220, 40, 36], [40, 90, 200], [240, 236, 220]]
SHAPE = Shape(size=0.40, stand=0.50, tilt=36, body=[(z, y, hh * 0.92, hw * 0.94) for z, y, hh, hw in bird.BODY], neck=[(0.13, 0.04), (0.15, 0.08)], thick=[(0.175, 0.150), (0.140, 0.128)], head=0.150, bill=(0.130, 0.092, 0.055, 0.120), eye=0.032, tail=(1.05, 0.060, 24), fork=-0.10, fold=(0.94, 0.27), wing=(0.42, 0.66, 0.38, 0.20, 0.35), leg=0.034, toes=0.17, thigh=0.09)


def more(m, r, s):
    a, b, c = r.at["tail1"], r.at["tail2"], r.end("tail2")
    up = V(0, 0.9, -0.5)
    for x, k in ((-1, 0.66), (1, 0.66)):
        plume(m, "tail", [a + V(x * 0.04, 0, 0), b + V(x * 0.075, -0.01, 0), a + (c - a) * k + V(x * 0.09, -0.02, 0)], [0.04, 0.035, 0.0], ["tail1", {"tail1": 0.4, "tail2": 0.6}, "tail2"], up)


def colouring(g):
    slot = np.full(len(g.p), COAT)
    trunk = g.of("trunk")
    slot = np.where(trunk & g.scales(0.14, 0.18) & (g.q[:, 1] > 0), DEEP, slot)
    slot = np.where(trunk & (g.q[:, 2] > 0.26) & (g.q[:, 1] > -0.05), SKY, slot)
    # Red at the shoulder, yellow, then blue to the tips.
    a = np.where(g.of("fold"), g.out + 0.10 * g.down, np.maximum(g.down * 0.80, g.out * 0.95 - 0.05))
    slot = np.where(g.wing, np.where(a < 0.26, COAT, np.where(a < 0.50, YELLOW, BLUE)), slot)
    slot = np.where(g.of("wing") & (g.high < 0), np.where(g.down > 0.6, BLUE, DEEP), slot)
    slot = np.where(g.of("tail"), np.where((g.trail > 0.72) | (g.x > 0.055), BLUE, COAT), slot)
    head = g.of("head")
    slot = np.where(head & (g.h[:, 2] < 0.05) & (np.abs(g.h[:, 1] + 0.10) < 0.58) & (np.abs(g.h[:, 0]) > 0.30), FACE, slot)
    slot = np.where(head & (np.abs(np.mod(g.h[:, 1] * 3.1, 1) - 0.5) < 0.16) & (g.h[:, 1] < -0.10) & (g.h[:, 2] < 0.05) & (np.abs(g.h[:, 0]) > 0.45), COAT, slot)
    slot = np.where(g.of("bill"), np.where(g.h[:, 1] < -0.62, BLACK, IVORY), slot)
    slot = np.where(g.of("under"), BLACK, slot)
    return np.where(g.of("leg"), LEG, slot)


def make():
    from dataclasses import replace

    k = {"k": (EYE, 1.0), "g": (GLINT, 1.0), "c": (FACE, 0.8)}
    return bird.build("macaw", replace(SHAPE, extra=more), Way(stride=0.42, seconds=0.60, run=(0.85, 0.32), beats=4.5, swing=(48, 32), bob=0.02, level=2, tall=8, flick=0.4, peck=(-30, -40, -10)), PALETTE, COLOURS, colouring, (["gk", "gg"], k))
