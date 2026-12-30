"""The hare: a rabbit drawn long, with taller black-tipped ears and longer legs."""

from family import leporine
from species import rabbit

COLOURS = [[164, 126, 88], [230, 222, 206], [60, 46, 36]]
SHAPE = leporine.Shape(ears=1.34, legs=1.42, girth=0.92, long=1.12)


def make(name="hare", colours=COLOURS, palette=None):
    palette = palette or [dict(p) for p in rabbit.PALETTE]
    return rabbit.make(name, colours, SHAPE, palette=palette)
