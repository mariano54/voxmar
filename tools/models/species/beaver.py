"""The beaver: a barrel in wet brown fur, orange teeth, and a paddle for a tail."""

import numpy as np

from family import rodent
from family.rodent import Shape
from kit.model import Model
from kit.skin import Skin
from kit.xf import V

COAT, PALE, DARK, EYE, GLINT, TOOTH, TAIL, RIDGE = range(8)
PALETTE = [{"name": "coat", "of": 0}, {"name": "pale", "of": 1}, {"name": "dark", "of": 0, "tint": [0.70, 0.66, 0.64], "plain": 0.6}, {"name": "eye", "rgb": [16, 12, 12]}, {"name": "glint", "rgb": [240, 236, 226]}, {"name": "tooth", "rgb": [226, 140, 48]}, {"name": "tail", "of": 2, "tint": [1.45, 1.40, 1.38]}, {"name": "ridge", "of": 2, "tint": [0.95, 0.95, 0.95]}]
COLOURS = [[110, 74, 46], [130, 92, 60], [40, 34, 30]]
STOUT = [(0.44, 0.40, 0.14, 0.100), (0.33, 0.54, 0.07, 0.200), (0.12, 0.575, 0.05, 0.230), (-0.08, 0.53, 0.05, 0.215), (-0.24, 0.475, 0.09, 0.180), (-0.33, 0.455, 0.15, 0.155)]


def teeth(m, r, s):
    c, h = r.at["head"], s.head
    z = c[2] - 0.80 * h - s.snout[0] * 0.78
    y = c[1] - 0.52 * h
    for x in (-0.016, 0.016):
        m.tuft("tooth", [V(x - 0.013, y, z - 0.012), V(x + 0.013, y, z - 0.012), V(x + 0.013, y, z + 0.012), V(x - 0.013, y, z + 0.012)], V(x, y - 0.075, z + 0.004), "head")


SHAPE = Shape(size=0.62, body=STOUT, head=0.170, snout=(0.10, 0.075), at=(0.35, -0.43), ears=(0.055, 0.07), eye=0.026, leg=0.048, feet=0.120, tail=[(0.10, 0.060, 0.085, -30), (0.14, 0.036, 0.110, -26), (0.18, 0.024, 0.150, -8), (0.18, 0.018, 0.140, 0)], extra=teeth)


def slap(c):
    """It warns with its tail: up, and flat down on the ground."""
    from kit.actions import pose
    from kit.anim import Clip

    still = pose(c.stand, tail__lift=0, tail__curl=0, neck__pitch=0, head__pitch=-4, y=0, ears=0)
    raised = pose(still, tail__lift=62, tail__curl=8, neck__pitch=12, ears=10, y=0.02)
    return Clip("warn", 1.6, True, [(0.0, still), (0.55, raised), (0.66, pose(still, tail__lift=-14, tail__curl=-4, y=-0.02)), (0.74, pose(still, tail__lift=6)), (0.9, still), (1.6, still)])


def make():
    r = rodent.skeleton(SHAPE)
    m = rodent.body(r, SHAPE)
    r.resize(m, SHAPE.size)
    skin = Skin(m)
    t = skin.t
    p, part, n = t.pos / SHAPE.size, t.part, t.normal
    is_ = lambda *q: np.isin(part, q)
    slot = np.where(is_("trunk", "head") & (p[:, 1] > 0.47), DARK, COAT)
    slot = np.where(is_("trunk") & (p[:, 1] < 0.17) | is_("jaw") | is_("head") & (p[:, 2] < -0.58), PALE, slot)
    # Scales on the paddle, a grid of them.
    net = (np.mod(p[:, 0] / 0.10 + np.floor(p[:, 2] / 0.055) * 0.5, 1) < 0.28) | (np.mod(p[:, 2] / 0.10, 1) < 0.25)
    slot = np.where(is_("tail"), np.where(net, RIDGE, TAIL), slot)
    slot = np.where(is_("foot", "nose"), RIDGE, slot)
    slot = np.where(is_("earin_l", "earin_r"), DARK, slot)
    slot = np.where(is_("tooth"), TOOTH, slot)
    rodent.paint(skin, SHAPE.size, slot, rough=0.11)
    rodent.eyes(skin, EYE, GLINT, DARK)
    return Model("beaver", r, m, skin, PALETTE, COLOURS, rodent.clips(SHAPE, weight=1.0, tail=0.35, run=(2.6, 0.40), walk=(1.05, 0.70), tense=slap))
