"""The hound: a settlement's dog, long-legged and lop-eared, tan with a pale chest."""

from family import canine
from species import wolf

COLOURS = [[176, 132, 84], [232, 214, 180], [60, 44, 34]]
SHAPE = canine.Shape(legs=1.04, girth=0.92, ruff=0.0, tail=0.62, tail_long=1.05, muzzle=0.86, snout=1.20, head=1.10, ears=0.62, bone=1.0, broad=0.98, haunch=1.05)
CHANGES = {
    "saddle": {"of": 0, "tint": [0.62, 0.50, 0.44], "plain": 0.4}, "tan": {"of": 0, "tint": [1.06, 1.02, 0.96], "plain": 1.0},
    "dark": {"of": 0, "tint": [0.44, 0.34, 0.30], "plain": 0.5}, "iris": {"rgb": [126, 78, 40]},
}


def make():
    palette = [{"name": p["name"], **CHANGES[p["name"]]} if p["name"] in CHANGES else p for p in wolf.PALETTE]
    return wolf.make("hound", COLOURS, SHAPE, 0.80, palette)
