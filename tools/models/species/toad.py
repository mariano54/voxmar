"""The toad: squat, warty, the colour of last year's leaves; it would rather walk."""

from family import frog
from species import common_frog

COLOURS = [[122, 100, 70], [210, 196, 160], [80, 66, 46]]


def make():
    palette = [dict(q) for q in common_frog.PALETTE]
    palette[common_frog.GLINT]["rgb"] = [222, 128, 44]
    return common_frog.make("toad", palette, COLOURS, frog.Shape(size=0.29, fat=1.10, high=0.94, legs=0.86, warts=True), mask=False, blot=0.5, stride=1.4, run=2.2)
