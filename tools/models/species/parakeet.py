"""The parakeet: green all over, a red hooked bill, a ring round its neck and a long tail."""

import numpy as np

from family import songbird as sing
from family.songbird import DARK, MARK, PALE, SECOND, UNDER

COLOURS = [[88, 186, 70], [168, 218, 92], [214, 58, 40]]
PALETTE = sing.palette(dark={"of": 0, "tint": [0.62, 0.70, 0.80], "plain": 0.8}, wing={"of": 0, "tint": [0.86, 0.90, 0.86], "plain": 0.8}, mark={"rgb": [36, 32, 36]}, second={"rgb": [232, 120, 128]}, leg={"rgb": [150, 130, 128]})


def colouring(g):
    slot = sing.ground(g, -0.10)
    slot = np.where(g.neck & (np.abs(g.up - 0.62) < 0.13), SECOND, slot)
    slot = np.where(g.neck & (np.abs(g.up - 0.80) < 0.08) | g.of("head") & (g.h[:, 1] < -0.55) & (g.h[:, 2] < 0.1), MARK, slot)
    slot = np.where(g.of("tail"), np.where(g.x < 0.030, DARK, UNDER), slot)
    return np.where(g.of("trunk") & (g.q[:, 1] > 0.10) & ~g.neck & g.scales(0.14, 0.24), DARK, slot)


def make():
    return sing.build("parakeet", COLOURS, PALETTE, colouring, size=0.215, tilt=32, head=0.160, bill=(0.090, 0.070, 0.048, 0.075), tail=(0.80, 0.050, 22), fork=-0.12, wing=(0.32, 0.62, 0.34, 0.26, 0.22))
