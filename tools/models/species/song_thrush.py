"""The song thrush: warm brown, its pale breast full of dark arrowheads."""

import numpy as np

from family import songbird as sing
from family.songbird import COAT, DARK, MARK, SECOND, UNDER, WING

COLOURS = [[124, 94, 62], [234, 216, 178], [84, 70, 56]]
PALETTE = sing.palette(mark={"rgb": [78, 54, 38]}, second={"of": 1, "tint": [1.0, 0.86, 0.62]}, leg={"rgb": [206, 160, 130]}, dark={"of": 0, "tint": [0.76, 0.74, 0.72], "plain": 0.6}, wing={"of": 0, "tint": [0.92, 0.9, 0.88], "plain": 0.6})


def colouring(g):
    slot = sing.ground(g, 0.04)
    pale = slot == UNDER
    slot = np.where(sing.breast(g, 0.04) & pale, SECOND, slot)
    slot = np.where(pale & g.of("trunk") & sing.spots(g) & (g.q[:, 1] > -0.22), MARK, slot)
    head = g.of("head")
    slot = np.where(head & (g.h[:, 1] < -0.10), UNDER, slot)
    slot = np.where(head & (g.h[:, 1] < -0.10) & (np.abs(np.abs(g.h[:, 0]) - 0.55) < 0.10), MARK, slot)
    return np.where(sing.bar(g, 0.30, 0.38) & g.of("fold"), SECOND, slot)


def make():
    return sing.build("song_thrush", COLOURS, PALETTE, colouring, size=0.225, tilt=28, bill=(0.135, 0.040, 0.036, 0.004))
