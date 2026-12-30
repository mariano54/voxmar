"""The common frog: olive, blotched, a dark mask behind the eye."""

import numpy as np

from family import frog
from kit.model import Model
from kit.skin import Skin, clumps

COAT, BELLY, DARK, MASK, EYE, GLINT, BALL = range(7)
PALETTE = [{"name": "coat", "of": 0}, {"name": "belly", "of": 1}, {"name": "dark", "of": 2}, {"name": "mask", "rgb": [70, 58, 36]}, {"name": "eye", "rgb": [20, 16, 12]}, {"name": "glint", "rgb": [216, 170, 52]}, {"name": "ball", "of": 0, "tint": [1.16, 1.14, 1.1], "plain": 0.6}]
COLOURS = [[104, 124, 58], [220, 206, 150], [70, 80, 40]]


def make(name="common_frog", palette=PALETTE, colours=COLOURS, s=frog.Shape(size=0.27), mask=True, blot=0.30, **k):
    r = frog.skeleton(s)
    m = frog.body(r, s)
    r.resize(m, s.size)
    skin = Skin(m)
    t = skin.t
    p, part, n = t.pos / s.size, t.part, t.normal
    is_ = lambda *q: np.isin(part, q)
    slot = np.where(is_("body", "head", "leg") & (clumps(t.pos, 2, 9) > blot) & (n[:, 1] > -0.2), DARK, COAT)
    bars = is_("leg") & (p[:, 2] > -0.05) & (np.mod(p[:, 2] * 6, 1) < 0.35)
    slot = np.where(bars, DARK, slot)
    slot = np.where(is_("jaw", "throat") | is_("body") & (p[:, 1] < 0.17), BELLY, slot)
    if mask:
        slot = np.where(is_("head") & (np.abs(p[:, 1] - 0.315) < 0.035) & (np.abs(n[:, 0]) > 0.4), MASK, slot)
    slot = np.where(is_("ball_l", "ball_r"), BALL, slot)
    slot = np.where(is_("wart"), DARK, slot)
    frog.dress(skin, s, slot, {"k": (EYE, 1.0), "g": (GLINT, 1.0), "c": (BALL, 0.85)})
    return Model(name, r, m, skin, palette, colours, frog.clips(r, **k))
