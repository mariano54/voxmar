"""The crossbill: brick red or olive, thick-headed, the tips of its bill crossed."""

import numpy as np

from family import songbird as sing
from family.songbird import DARK, MARK, UNDER, WING

COLOURS = [[178, 70, 52], [196, 108, 82], [70, 58, 50]]
PALETTE = sing.palette(dark={"of": 2, "tint": [0.86, 0.84, 0.86]}, wing={"of": 2, "tint": [1.15, 1.06, 1.04]}, mark={"of": 1, "tint": [1.22, 1.06, 1.0]})


def colouring(g):
    slot = sing.ground(g, -0.08)
    slot = np.where(g.of("trunk") & (g.q[:, 2] > 0.26) & (g.q[:, 1] > -0.05), MARK, slot)
    slot = np.where(g.of("trunk") & (g.q[:, 1] > 0.10) & (g.q[:, 2] > -0.2) & (g.q[:, 2] < 0.2) & g.scales(0.12, 0.3), WING, slot)
    return np.where(g.of("head") & (np.abs(g.h[:, 1] - 0.05) < 0.16) & (g.h[:, 2] > -0.15) & (np.abs(g.h[:, 0]) > 0.5), DARK, slot)


def make():
    return sing.build("crossbill", COLOURS, PALETTE, colouring, head=0.165, bill=(0.140, 0.062, 0.046, 0.050), tail=(0.34, 0.085, -6), fork=0.18)
