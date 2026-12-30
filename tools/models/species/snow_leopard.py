"""The snow leopard: smoke-grey with dark spots, small round ears, and a tail as long as
itself."""

from family import canine
from species import lynx

COLOURS = [[208, 204, 196], [240, 238, 232], [52, 50, 52]]
SHAPE = canine.Shape(legs=0.90, girth=1.0, ruff=0.86, tail=1.28, tail_long=2.05, muzzle=0.42, snout=1.16, head=1.02, ears=0.55, bone=1.32)


def make():
    palette = [dict(p) for p in lynx.PALETTE]
    for p in palette:
        if p["name"] == "iris":
            p["rgb"] = [160, 196, 170]
        if p["name"] == "spot":
            p["tint"] = [0.50, 0.50, 0.53]
        if p["name"] == "back":
            p["tint"] = [0.88, 0.88, 0.90]
    return lynx.make("snow_leopard", COLOURS, SHAPE, 0.82, palette, spots=0.092, dense=0.52, bob=False)
