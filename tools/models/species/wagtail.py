"""The wagtail: grey and white, with a black bib and cap, and never a still tail."""

from dataclasses import replace

import numpy as np

from family import songbird as sing
from family.songbird import BILL, COAT, DARK, MARK, PALE, UNDER, WING

COLOURS = [[134, 138, 144], [242, 242, 238], [40, 40, 42]]
PALETTE = sing.palette(dark={"of": 2}, wing={"of": 2, "tint": [1.5, 1.5, 1.55]}, mark={"of": 2, "tint": [0.95, 0.95, 0.95]}, leg={"rgb": [36, 32, 34]})


def colouring(g):
    slot = sing.ground(g)
    front = g.p[:, 2] < g.p[:, 2][g.neck].mean() + 0.01
    slot = np.where(sing.breast(g, 0.06) & (g.q[:, 1] > -0.06) | g.neck & front, MARK, slot)
    slot = np.where(g.of("head"), PALE, slot)
    slot = np.where(sing.crown(g, 0.42) & (g.h[:, 2] > -0.45) | g.of("head") & (g.h[:, 2] > 0.5) | g.of("head") & (g.h[:, 1] < -0.55), MARK, slot)
    slot = np.where(sing.bar(g, 0.30, 0.36) | sing.bar(g, 0.46, 0.52) & g.of("fold"), PALE, slot)
    return np.where(g.of("tail") & (g.x > 0.045), PALE, slot)


def make():
    way = replace(sing.WAY, hops=False, stride=0.62, seconds=0.26, run=(1.15, 0.234), bob=0.05, flick=1.9)
    return sing.build("wagtail", COLOURS, PALETTE, colouring, way, size=0.20, tilt=12, tail=(0.78, 0.065, 6), fork=0.03, bill=(0.115, 0.030, 0.030, 0.0), body=[(z, y, hh * 0.92, hw * 0.92) for z, y, hh, hw in sing.SHAPE.body])
