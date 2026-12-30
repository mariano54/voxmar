"""The lynx: a tall cat on big feet, higher behind than before, spotted, with black ear
tufts, white whiskered cheeks and a bobbed tail."""

from family import feline
from kit.model import Model
from kit.skin import Skin
from kit.xf import V

COLOURS = [[182, 146, 104], [228, 216, 198], [42, 36, 32]]
SHAPE = feline.Shape(legs=1.0, girth=0.98, bone=1.40, haunch=1.08, head=1.08, ears=1.02, ear_wide=1.0, broad=1.02, tail=0.20, thick=0.046, cheek=1.32, rump=0.045)
PALETTE = feline.palette([206, 196, 84], [0.58, 0.50, 0.46], [0.82, 0.76, 0.71], [0.8, 0.7, 0.6])
SIZE = 0.76


def tufts(m, r):
    for side, x in (("l", -1), ("r", 1)):
        tip = r.end(f"ear_{side}")
        m.tuft("tassel", [tip + V(-0.011, -0.035, 0), tip + V(0.011, -0.035, 0), tip + V(0, -0.035, 0.015)], tip + V(x * 0.020, 0.075, 0.012), f"ear_{side}")


def make():
    rig = feline.skeleton(SHAPE)
    mesh = feline.body(rig, SHAPE)
    tufts(mesh, rig)
    rig.resize(mesh, SIZE)
    skin = Skin(mesh, bias={"*": (1.15, 1.0, 1.0)})
    feline.paint(skin, rig, SHAPE, SIZE, 0.105, 0.66)
    return Model("lynx", rig, mesh, skin, PALETTE, COLOURS, feline.clips(SHAPE))
