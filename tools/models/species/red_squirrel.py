"""The red squirrel: all tail, carried up its back like a flame, tufts on its ears."""

import numpy as np

from family import rodent
from family.rodent import Shape
from kit.model import Model
from kit.skin import Skin
from kit.xf import V

COAT, BELLY, DARK, EYE, GLINT, FLAME, NOSE = range(7)
PALETTE = [{"name": "coat", "of": 0}, {"name": "belly", "of": 1}, {"name": "dark", "of": 0, "tint": [0.66, 0.58, 0.62], "plain": 0.6}, {"name": "eye", "rgb": [22, 14, 14]}, {"name": "glint", "rgb": [250, 244, 236]}, {"name": "flame", "of": 0, "tint": [1.18, 1.28, 1.25], "plain": 0.4}, {"name": "nose", "of": 2}]
COLOURS = [[176, 78, 34], [236, 222, 200], [60, 40, 30]]
SLIM = [(0.42, 0.37, 0.17, 0.070), (0.33, 0.48, 0.12, 0.150), (0.14, 0.50, 0.12, 0.170), (-0.06, 0.46, 0.13, 0.150), (-0.22, 0.43, 0.16, 0.125), (-0.32, 0.44, 0.21, 0.105)]


def tufts(m, r, s):
    for n, x in (("l", -1), ("r", 1)):
        e = r.end(f"ear_{n}")
        m.tuft("tuft", [e + V(-0.030, -0.05, 0), e + V(0, -0.05, -0.028), e + V(0.030, -0.05, 0), e + V(0, -0.05, 0.028)], e + V(x * 0.030, 0.10, 0.02), f"ear_{n}")


SHAPE = Shape(size=0.31, body=SLIM, head=0.150, snout=(0.10, 0.042), at=(0.38, -0.42), ears=(0.16, 0.12), eye=0.044, leg=0.036, feet=0.110, tail=[(0.16, 0.050, 0.055, 10), (0.24, 0.105, 0.110, 62), (0.26, 0.150, 0.140, 98), (0.24, 0.160, 0.140, 96), (0.22, 0.125, 0.110, 44)], extra=tufts)


def make():
    r = rodent.skeleton(SHAPE)
    m = rodent.body(r, SHAPE)
    r.resize(m, SHAPE.size)
    skin = Skin(m)
    t = skin.t
    p, part, n = t.pos / SHAPE.size, t.part, t.normal
    is_ = lambda *q: np.isin(part, q)
    slot = np.where(is_("trunk") & (p[:, 1] > 0.44), DARK, COAT)
    slot = np.where(is_("trunk") & ((p[:, 1] < 0.235) | (n[:, 1] < -0.5) | (p[:, 2] < -0.24) & (p[:, 1] < 0.30)) | is_("jaw") | is_("head") & (n[:, 1] < -0.5), BELLY, slot)
    slot = np.where(is_("earin_l", "earin_r"), BELLY, slot)
    # The tail is lighter at its fringe than down its middle.
    slot = np.where(is_("tail"), np.where(np.abs(p[:, 0]) < 0.045, DARK, np.where(np.abs(p[:, 0]) > 0.095, FLAME, COAT)), slot)
    slot = np.where(is_("tuft"), DARK, slot)
    slot = np.where(is_("nose"), NOSE, slot)
    rodent.paint(skin, SHAPE.size, slot, rough=0.10)
    rodent.eyes(skin, EYE, GLINT, COAT)
    return Model("red_squirrel", r, m, skin, PALETTE, COLOURS, rodent.clips(SHAPE, tail=0.8, hops=True, walk=(1.9, 0.34), run=(5.2, 0.26)))
