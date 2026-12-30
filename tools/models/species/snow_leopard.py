"""The snow leopard: smoke-grey under dark rosettes, small round ears, and a tail as long
and thick as if it were another animal."""

from family import feline
from kit.model import Model
from kit.skin import Skin

COLOURS = [[208, 204, 196], [240, 238, 232], [52, 50, 52]]
SHAPE = feline.Shape(legs=0.90, girth=1.04, bone=1.42, haunch=1.12, head=1.0, ears=0.58, ear_wide=1.15, broad=1.04, tail=1.16, thick=0.066, cheek=0.92)
PALETTE = feline.palette([160, 196, 170], [0.50, 0.50, 0.53], [0.88, 0.88, 0.90], [0.74, 0.73, 0.74])
SIZE = 0.80


def make():
    rig = feline.skeleton(SHAPE)
    mesh = feline.body(rig, SHAPE)
    rig.resize(mesh, SIZE)
    skin = Skin(mesh, bias={"*": (1.15, 1.0, 1.0)})
    feline.paint(skin, rig, SHAPE, SIZE, 0.128, 0.62, open_=0.42)
    return Model("snow_leopard", rig, mesh, skin, PALETTE, COLOURS, feline.clips(SHAPE))
