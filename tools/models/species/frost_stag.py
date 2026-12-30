"""The frost stag: a stag of the far north, blue-white, its antlers clear ice."""

from dataclasses import replace

from family import hoofed
from kit.model import Model
from kit.skin import Skin
from species import red_deer

COLOURS = [[206, 224, 242], [244, 250, 255], [140, 200, 255]]
CHANGES = {
    "dark": {"of": 0, "tint": [0.66, 0.76, 0.90], "plain": 0.8},
    "mane": {"of": 1, "tint": [0.94, 0.97, 1.0], "plain": 1.0},
    "nose": {"rgb": [62, 84, 124]},
    "black": {"rgb": [40, 116, 190]},
    "glint": {"rgb": [226, 250, 255]},
    "hoof": {"rgb": [92, 132, 184]},
    "spot": {"of": 2, "tint": [1.18, 1.10, 1.0], "plain": 1.0},
}


def make():
    build = replace(red_deer.BUILD, extra=lambda m, r: red_deer.shag(m, r))
    rig = hoofed.skeleton(build)
    mesh = hoofed.body(rig, build)
    rig.resize(mesh, 1.06)
    skin = Skin(mesh, bias={"*": (1.15, 1.0, 1.0)})
    red_deer.paint(skin, rig, 1.06)
    palette = [{"name": p["name"], **CHANGES[p["name"]]} if p["name"] in CHANGES else p for p in red_deer.PALETTE]
    clips = hoofed.clips(red_deer.carriage(), **red_deer.GAITS)
    return Model("frost_stag", rig, mesh, skin, palette, COLOURS, clips)
