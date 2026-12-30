"""Everyone's body and wardrobe, put together."""

from kit.model import Model
from kit.skin import Skin

from . import armour, body, clips, clothes, frame, hair, monsters, skin, tools
from .paint import COLOURS, DYES, PALETTE, Brush
from .shape import Dress


def make():
    rig = frame.skeleton()
    mesh = Dress()
    body.body(mesh)
    hair.make(mesh)
    clothes.make(mesh)
    armour.make(mesh)
    tools.make(mesh)
    monsters.make(mesh)
    painted = Skin(mesh, bias={"*": (1.1, 1.0, 1.0)})
    brush = Brush(painted)
    skin.paint(brush, painted)
    hair.paint(brush)
    for part, stuff in mesh.paints:
        stuff(brush, brush.on(part))
    brush.done(painted)
    return Model("person", rig, mesh, painted, PALETTE, COLOURS, clips.clips(), {"pieces": mesh.hides, "dyes": DYES})


def parts(model):
    """Every part's name, decals among them, in order."""
    out = []
    for _, part, _ in model.mesh.faces:
        if part not in out:
            out.append(part)
    return out + list(model.mesh.decals)


def shown(model, pieces):
    """The parts seen on someone wearing `pieces`: theirs, but what another hides."""
    hides = [h for p in pieces for h in model.mesh.hides.get(p, [])]
    for p in pieces:
        assert p in model.mesh.hides, f"no piece {p}"
    return {n for n in parts(model) if n.partition("/")[0] in pieces and not any(hidden(n, h) for h in hides)}


def hidden(part, by):
    """Whether what a piece hides (a part's name, or its beginning; `*/` for any piece's)
    covers `part`."""
    return part.partition("/")[2].startswith(by[2:]) if by.startswith("*/") else part.startswith(by)
