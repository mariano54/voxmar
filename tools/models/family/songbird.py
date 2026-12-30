"""Small birds that hop and fly: one plump shape, bent a little for each, and the places
their marks fall."""

from dataclasses import replace

import numpy as np

from family import bird
from family.bird import Shape, Way

SHAPE = Shape(size=0.205, stand=0.46, tilt=24, body=[(z, y, hh * 1.02, hw * 1.06) for z, y, hh, hw in bird.BODY], neck=[(0.12, 0.05), (0.13, 0.06)], thick=[(0.19, 0.170), (0.150, 0.140)], head=0.150, bill=(0.120, 0.050, 0.046, 0.004), eye=0.036, tail=(0.40, 0.085, -6), fork=0.12, fold=(0.80, 0.27), wing=(0.30, 0.52, 0.36, 0.16, 0.35), leg=0.021, toes=0.15, thigh=0.07)
WAY = Way(hops=True, stride=0.75, run=(1.30, 0.234), beats=11, swing=(58, 36), bounds=True, level=4, tall=6, flick=1.0)

COAT, UNDER, DARK, WING, MARK, SECOND, BILL, LEG, EYE, GLINT, PALE = range(11)


def palette(**given):
    """The slots every one of them has, `given` for what is its own."""
    base = {
        "coat": {"of": 0}, "under": {"of": 1}, "dark": {"of": 0, "tint": [0.62, 0.58, 0.58], "plain": 0.6}, "wing": {"of": 0, "tint": [0.80, 0.76, 0.74], "plain": 0.6}, "mark": {"of": 1}, "second": {"of": 1},
        "bill": {"of": 2}, "leg": {"rgb": [150, 104, 84]}, "eye": {"rgb": [20, 16, 18]}, "glint": {"rgb": [244, 240, 232]}, "pale": {"of": 1, "tint": [1.12, 1.12, 1.12]},
    }
    base.update(given)
    return [{"name": n, **q} for n, q in base.items()]


def ground(g, belly=-0.02):
    """What is alike on all: a back, an underside, wings, a tail, bill and legs."""
    slot = np.full(len(g.p), COAT)
    slot = np.where(g.of("trunk") & (g.q[:, 1] < belly) & ~g.neck, UNDER, slot)
    slot = np.where(g.neck & (g.p[:, 2] < g.p[:, 2][g.neck].mean() - 0.02), UNDER, slot)
    slot = np.where(g.of("thigh"), UNDER, slot)
    slot = np.where(g.wing, np.where((g.out > 0.45) | (g.down > 0.6), DARK, WING), slot)
    slot = np.where(g.of("wing") & (g.high < 0) & (g.down < 0.5), PALE, slot)
    slot = np.where(g.of("tail"), DARK, slot)
    slot = np.where(g.of("bill", "under"), BILL, slot)
    return np.where(g.of("leg"), LEG, slot)


def crown(g, y=0.45):
    return g.of("head") & (g.h[:, 1] > y)


def face(g, z=-0.35):
    return g.of("head") & (g.h[:, 2] < z)


def breast(g, y=0.02):
    return g.of("trunk") & ((g.q[:, 2] < -0.20) & (g.q[:, 1] < y) | g.neck & (g.p[:, 2] < g.p[:, 2][g.neck].mean() - 0.02))


def bar(g, a, b):
    """A bar across the wing, folded and open."""
    return g.of("fold") & (g.out > a) & (g.out < b) | g.of("wing") & (g.down > 0.30) & (g.down < 0.62) & (g.out > 0.12)


def spots(g, apart=4):
    """Single dark pixels, set like the five on a die."""
    x, y, z = (np.floor(g.p[:, i] * g.k * 32) for i in range(3))
    way = np.array([str(q)[0] for q in g.axis])
    a, b = np.where(way == "x", z, x), np.where(way == "y", z, y)
    return np.mod(a + 2 * b, apart) == 0


def build(name, colours, slots, colouring, way=None, eye=None, skin_round="coat", **shape):
    order = list(slots)
    names = [q["name"] for q in order]
    around = names.index(skin_round)
    k = {"k": (EYE, 1.0), "g": (GLINT, 1.0), "c": (around, 0.9)}
    return bird.build(name, replace(SHAPE, **shape), way or WAY, order, colours, colouring, (eye or ["kg", "kk"], k))
