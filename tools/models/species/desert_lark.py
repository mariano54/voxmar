"""The desert lark: the colour of the sand it runs on, a short crest it can raise."""

import numpy as np

from family import bird, songbird as sing
from family.songbird import DARK, MARK, PALE, UNDER, WING

COLOURS = [[206, 176, 128], [232, 214, 176], [120, 98, 76]]
PALETTE = sing.palette(dark={"of": 0, "tint": [0.68, 0.62, 0.58], "plain": 0.6}, wing={"of": 0, "tint": [0.88, 0.82, 0.78], "plain": 0.6}, mark={"of": 2, "tint": [1.1, 1.05, 1.0]})


def crest(m, r, s):
    c, h = r.at["head"], s.head
    for x in (-0.3, 0.0, 0.3):
        m.tuft("head", [c + np.array(q) * h for q in ((x - 0.18, 0.86, -0.35), (x + 0.18, 0.86, -0.35), (x, 0.80, 0.25))], c + np.array((x, 1.35 - abs(x) * 0.6, 0.75)) * h, "head")


def colouring(g):
    slot = sing.ground(g)
    slot = np.where(g.wing & g.scales(0.22, 0.26) & (g.out < 0.7), DARK, slot)
    head = g.of("head")
    slot = np.where(head & (np.abs(g.h[:, 1] - 0.55) < 0.14) & (np.abs(g.h[:, 0]) > 0.3) & (g.h[:, 2] < 0.6), PALE, slot)
    slot = np.where(head & (g.h[:, 1] < -0.35), PALE, slot)
    return np.where(sing.crown(g, 0.80) & (np.abs(np.mod(g.h[:, 0] * 2.2, 1) - 0.5) < 0.2), DARK, slot)


def make():
    return sing.build("desert_lark", COLOURS, PALETTE, colouring, tilt=20, bill=(0.130, 0.040, 0.036, 0.008), tail=(0.36, 0.085, -4), extra=crest)
