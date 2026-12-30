"""The white stag: every one of them antlered, white as frost with golden hooves."""

from family import hoofed
from kit.model import Model
from kit.skin import Skin
from species import red_deer

COLOURS = [[234, 230, 222], [250, 248, 244], [232, 212, 158]]
CHANGES = {
    "dark": {"of": 0, "tint": [0.88, 0.87, 0.88], "plain": 1.0}, "mane": {"of": 1, "tint": [0.95, 0.94, 0.93], "plain": 1.0},
    "nose": {"rgb": [120, 96, 92]}, "black": {"rgb": [58, 44, 40]}, "hoof": {"rgb": [186, 148, 76]}, "spot": {"of": 1, "tint": [1.0, 1.0, 1.0], "plain": 1.0},
}


def make():
    rig = hoofed.skeleton(red_deer.BUILD)
    mesh = hoofed.body(rig, red_deer.BUILD)
    rig.resize(mesh, 1.03)
    skin = Skin(mesh, bias={"*": (1.15, 1.0, 1.0)})
    red_deer.paint(skin, rig, 1.03)
    palette = [{"name": p["name"], **CHANGES[p["name"]]} if p["name"] in CHANGES else p for p in red_deer.PALETTE]
    return Model("white_stag", rig, mesh, skin, palette, COLOURS, hoofed.clips(red_deer.carriage(), **red_deer.GAITS))
