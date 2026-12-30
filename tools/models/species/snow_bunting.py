"""The snow bunting: white, with a black back and black ends to its wings."""

import numpy as np

from family import songbird as sing
from family.songbird import COAT, DARK, MARK, PALE, SECOND, UNDER

COLOURS = [[238, 236, 230], [246, 244, 240], [196, 160, 70]]
PALETTE = sing.palette(dark={"rgb": [42, 38, 38]}, wing={"of": 0, "tint": [0.98, 0.98, 1.0]}, mark={"rgb": [204, 164, 116]}, second={"rgb": [92, 78, 66]}, leg={"rgb": [40, 36, 36]})


def colouring(g):
    slot = sing.ground(g)
    back = g.of("trunk") & (g.q[:, 1] > 0.08) & (g.q[:, 2] > -0.24) & ~g.neck
    slot = np.where(back, np.where(g.scales(0.13, 0.3), SECOND, DARK), slot)
    slot = np.where(g.wing & (g.out < 0.52), COAT, slot)
    slot = np.where(g.of("tail") & (g.x > 0.06), PALE, slot)
    return np.where(sing.crown(g, 0.66) | g.of("head") & (np.abs(g.h[:, 1] + 0.05) < 0.14) & (g.h[:, 2] > 0.0) & (np.abs(g.h[:, 0]) > 0.5), MARK, slot)


def make():
    return sing.build("snow_bunting", COLOURS, PALETTE, colouring, bill=(0.095, 0.046, 0.042, 0.0))
