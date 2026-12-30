"""The goldfinch: tan, its face red, its wings black with a bar of gold."""

import numpy as np

from family import songbird as sing
from family.songbird import BILL, COAT, DARK, MARK, PALE, SECOND, UNDER, WING

COLOURS = [[186, 150, 96], [236, 226, 202], [226, 206, 170]]
PALETTE = sing.palette(mark={"rgb": [206, 44, 38]}, second={"rgb": [248, 204, 42]}, dark={"rgb": [30, 28, 30]}, wing={"rgb": [40, 36, 36]})


def colouring(g):
    slot = sing.ground(g)
    slot = np.where(sing.breast(g) & (g.x > 0.07), COAT, slot)
    head = g.of("head")
    slot = np.where(head, PALE, slot)
    slot = np.where(sing.crown(g, 0.50) | head & (g.h[:, 2] > 0.35) & (g.h[:, 1] > -0.3), DARK, slot)
    slot = np.where(sing.face(g, -0.20), MARK, slot)
    slot = np.where(sing.bar(g, 0.34, 0.62), SECOND, slot)
    return np.where(g.of("tail") & (g.trail > 0.86), PALE, slot)


def make():
    return sing.build("goldfinch", COLOURS, PALETTE, colouring, bill=(0.120, 0.052, 0.044, 0.0))
