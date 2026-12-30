"""The moonhare: a hare of silver-blue light, its eyes and the hollows of its ears aglow."""

from species import hare, rabbit

COLOURS = [[196, 216, 250], [236, 242, 255], [120, 150, 230]]


def make():
    palette = [dict(p) for p in rabbit.PALETTE]
    changes = {
        "dark": {"of": 2, "tint": [1.0, 1.0, 1.0], "plain": 1.0}, "nape": {"of": 0, "tint": [0.86, 0.90, 1.0], "plain": 1.0},
        "nose": {"rgb": [150, 170, 236]}, "black": {"rgb": [46, 66, 170]}, "glint": {"rgb": [226, 244, 255]}, "inner": {"rgb": [150, 176, 255]},
    }
    palette = [{"name": p["name"], **changes[p["name"]]} if p["name"] in changes else p for p in palette]
    return hare.make("moonhare", COLOURS, palette)
