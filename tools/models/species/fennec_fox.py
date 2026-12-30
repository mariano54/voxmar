"""The fennec: a sand-coloured scrap of a fox, half of it ears."""

from family import canine
from species import fox

COLOURS = [[230, 198, 150], [248, 240, 226], [196, 160, 116]]
SHAPE = canine.Shape(legs=0.92, girth=0.84, ruff=0.80, tail=1.35, tail_long=1.25, muzzle=0.70, snout=0.66, head=1.34, ears=1.95, bone=0.86)


def make():
    palette = [dict(p) for p in fox.PALETTE]
    for p in palette:
        if p["name"] == "deep":
            p["tint"] = [0.90, 0.84, 0.78]
        if p["name"] == "iris":
            p["rgb"] = [92, 58, 34]
    return fox.make("fennec_fox", COLOURS, SHAPE, 0.42, palette, wide=1.35, tip="brown")
