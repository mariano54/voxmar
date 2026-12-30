"""The field mouse: ears, eyes and tail, with a little mouse between."""

import numpy as np

from family import rodent
from family.rodent import Shape
from kit.model import Model
from kit.skin import Skin

COAT, BELLY, PINK, DARK, EYE, GLINT = range(6)
PALETTE = [{"name": "coat", "of": 0}, {"name": "belly", "of": 1}, {"name": "pink", "of": 2}, {"name": "dark", "of": 0, "tint": [0.76, 0.74, 0.74], "plain": 0.6}, {"name": "eye", "rgb": [22, 16, 18]}, {"name": "glint", "rgb": [250, 246, 240]}]
COLOURS = [[128, 98, 70], [216, 200, 176], [214, 160, 150]]
SHAPE = Shape(size=0.27, head=0.165, snout=(0.15, 0.036), ears=(0.21, 0.20), eye=0.046, leg=0.028, feet=0.085, tail=[(0.24, 0.032, 0.032, 6), (0.26, 0.026, 0.026, -8), (0.26, 0.020, 0.020, -4), (0.26, 0.014, 0.014, 10)])


def make():
    r = rodent.skeleton(SHAPE)
    m = rodent.body(r, SHAPE)
    r.resize(m, SHAPE.size)
    skin = Skin(m)
    t = skin.t
    p, part, n = t.pos / SHAPE.size, t.part, t.normal
    is_ = lambda *q: np.isin(part, q)
    slot = np.where(is_("trunk") & (p[:, 1] > 0.43), DARK, COAT)
    slot = np.where(is_("trunk", "head") & ((p[:, 1] < 0.215) | (n[:, 1] < -0.55)) | is_("jaw"), BELLY, slot)
    slot = np.where(is_("tail", "foot", "nose", "earin_l", "earin_r"), PINK, slot)
    rodent.paint(skin, SHAPE.size, slot)
    rodent.eyes(skin, EYE, GLINT, COAT)
    return Model("field_mouse", r, m, skin, PALETTE, COLOURS, rodent.clips(SHAPE, tail=0.7))
