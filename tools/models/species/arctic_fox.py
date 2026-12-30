"""The arctic fox: a round-eared, short-nosed fox in deep white winter fur."""

from family import canine
from species import fox

COLOURS = [[236, 236, 234], [250, 250, 248], [214, 212, 210]]
SHAPE = canine.Shape(legs=0.88, girth=1.0, ruff=1.02, tail=1.75, tail_long=1.30, muzzle=0.72, snout=0.78, head=1.16, ears=0.82, bone=0.96)


def make():
    palette = [dict(p) for p in fox.PALETTE]
    for p in palette:
        if p["name"] == "deep":
            p["tint"] = [0.93, 0.93, 0.95]
        if p["name"] == "iris":
            p["rgb"] = [176, 122, 52]
    return fox.make("arctic_fox", COLOURS, SHAPE, 0.58, palette)
