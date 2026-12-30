"""The garden snail: brown and grey, banded, in no hurry."""

from species import lumen_snail as snail

COLOURS = [[158, 138, 116], [150, 104, 58]]


def make():
    palette = [dict(q) for q in snail.PALETTE]
    for q in palette:
        q.pop("glow", None)
        if q["name"] == "whorl":
            q.pop("rgb")
            q.update({"of": 1, "tint": [0.50, 0.44, 0.42]})
        if q["name"] == "eye":
            q["rgb"] = [30, 22, 20]
    return snail.make("garden_snail", palette, COLOURS, 0.74)
