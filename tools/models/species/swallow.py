"""The swallow: steel blue, a rust throat, wings like sickles and two long streamers."""

from dataclasses import replace

import numpy as np

from family import songbird as sing
from family.bird import plume
from family.songbird import COAT, DARK, MARK, UNDER, WING
from kit.xf import V

COLOURS = [[38, 50, 98], [238, 226, 210], [36, 34, 34]]
PALETTE = sing.palette(dark={"of": 0, "tint": [0.70, 0.66, 0.60], "plain": 0.7}, wing={"of": 0, "tint": [0.92, 0.90, 0.86], "plain": 0.7}, mark={"rgb": [188, 66, 46]}, leg={"rgb": [60, 48, 46]})


def streamers(m, r, s):
    a, b = r.at["tail2"], r.end("tail2")
    d = (b - a) / np.linalg.norm(b - a)
    for x in (-1, 1):
        plume(m, "tail", [a + V(x * 0.04, 0, 0), b + V(x * 0.10, -0.01, 0), b + d * 0.38 + V(x * 0.15, -0.02, 0)], [0.028, 0.022, 0.0], ["tail1", "tail2", "tail2"], V(0, 1, 0.1))


def colouring(g):
    slot = sing.ground(g)
    slot = np.where(sing.breast(g, 0.08) & (g.q[:, 1] > -0.04), COAT, slot)
    return np.where(g.of("head") & ((g.h[:, 1] < -0.18) | (g.h[:, 2] < -0.62)), MARK, slot)


def make():
    way = replace(sing.WAY, bounds=False, beats=6.5, swing=(48, 30), stride=0.5)
    return sing.build("swallow", COLOURS, PALETTE, colouring, way, size=0.20, stand=0.36, tilt=16, neck=[(0.08, 0.07), (0.10, 0.06)], bill=(0.060, 0.030, 0.050, 0.0), tail=(0.40, 0.085, 0), fork=0.35, fold=(1.02, 0.20), wing=(0.34, 0.86, 0.32, 0.50, 0.10), extra=streamers, body=[(z, y, hh * 0.86, hw * 0.92) for z, y, hh, hw in sing.SHAPE.body])
