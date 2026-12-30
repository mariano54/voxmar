"""The lynx: a tall cat on big feet, spotted, with black ear tufts, white whiskered cheeks
and a bobbed tail."""

import numpy as np

from family import canine
from kit.model import Model
from kit.skin import TEXELS, Skin, clumps, fur, hashed, ragged, steps
from kit.xf import V

COAT, WHITE, DARK, SPOT, NOSE, MOUTH, TOOTH, IRIS, BLACK, BACK = range(10)
PALETTE = [
    {"name": "coat", "of": 0},
    {"name": "white", "of": 1},
    {"name": "dark", "of": 2},
    {"name": "spot", "of": 0, "tint": [0.50, 0.44, 0.42], "plain": 0.5},
    {"name": "nose", "rgb": [150, 88, 82]},
    {"name": "mouth", "rgb": [150, 58, 62]},
    {"name": "tooth", "rgb": [238, 230, 206]},
    {"name": "iris", "rgb": [206, 196, 84]},
    {"name": "black", "rgb": [24, 20, 20]},
    {"name": "back", "of": 0, "tint": [0.80, 0.74, 0.70], "plain": 0.6},
]
COLOURS = [[182, 146, 104], [228, 216, 198], [42, 36, 32]]
SHAPE = canine.Shape(legs=1.0, girth=0.95, ruff=0.90, tail=0.82, tail_long=0.42, muzzle=0.40, snout=1.12, head=1.04, ears=0.92, bone=1.26)
SIZE = 0.80


def tufts(m, r):
    """Black tassels on the ears, and long cheek whiskers of fur."""
    for side, x in (("l", -1), ("r", 1)):
        tip = r.end(f"ear_{side}")
        w = f"ear_{side}"
        m.tuft("tassel", [tip + V(-0.010, -0.035, 0), tip + V(0.010, -0.035, 0), tip + V(0, -0.035, 0.014)], tip + V(x * 0.020, 0.065, 0.012), w)


def paint(skin, rig, shape, k, spots, dense, bob=True):
    t = skin.t
    p, n, part, axis = t.pos / k, t.normal, t.part, t.axis
    y, z = p[:, 1], p[:, 2]
    slot = np.full(len(p), COAT)
    legs = np.char.find(part, "_leg") >= 0
    paws = np.char.find(part, "_paw") >= 0
    is_ = lambda *names: np.isin(part, names)
    trunk = is_("trunk", "ruff")
    head = is_("head", "cheek", "jaw")
    tail = part == "tail"
    rag = lambda a, seed, deep=1.0: ragged(p * k, a, seed, deep) / k
    inner = legs & (np.sign(p[:, 0]) != np.sign(n[:, 0])) & (np.abs(n[:, 0]) > 0.5)
    slot = np.where(trunk & (y > 0.775 + rag(2, 1)), BACK, slot)
    # Spots by cells across the body, smaller down the legs.
    size = np.where(legs, spots * 0.72, spots)
    cell = np.stack([np.floor(p[:, 2] / size + 0.5 * np.mod(np.floor(p[:, 1] / size), 2)), np.floor(p[:, 1] / size)], -1)
    on = hashed(cell[:, 0], cell[:, 1], np.sign(p[:, 0]), np.full(len(p), 3)) < dense
    fx = p[:, 2] / size + 0.5 * np.mod(np.floor(p[:, 1] / size), 2) - cell[:, 0] - 0.5
    fy = p[:, 1] / size - cell[:, 1] - 0.5
    ring = np.hypot(fx, fy * 1.15) < 0.30
    slot = np.where((trunk | legs | (tail & bob)) & on & ring & (y > 0.10), SPOT, slot)
    slot = np.where(trunk & (y < 0.545 + rag(2, 2)), WHITE, slot)
    slot = np.where(trunk & (z < -0.36) & (y < 0.80), WHITE, slot)
    slot = np.where(inner | paws & (n[:, 1] < 0.3), WHITE, slot)
    root, end = rig.at["tail1"] / k, rig.tip["tail4"] / k
    far = ((p - root) @ (end - root)) / ((end - root) @ (end - root))
    slot = np.where(tail & (far > (0.62 if bob else 0.90)), DARK, slot)
    if not bob:
        slot = np.where(tail & (np.mod(far * 9, 1) < 0.36) & (n[:, 2] > -0.3), SPOT, slot)

    q = (p - rig.at["head"] / k) / shape.head
    hx, hy, hz = np.abs(q[:, 0]), q[:, 1], q[:, 2]
    skull = part == "head"
    muz = -0.17
    slot = np.where(skull, COAT, slot)
    slot = np.where(skull & (hy > 0.085) & (np.mod(hx, 0.050) < 0.018) & (hz < -0.02), SPOT, slot)
    slot = np.where(skull & ((hy < -0.030) | (hz < muz - 0.012)), WHITE, slot)
    slot = np.where(skull & (n[:, 1] > 0.5) & (hx < 0.03) & (hz < -0.13), COAT, slot)
    slot = np.where(skull & (hy > 0.055) & (hx > 0.035) & (hx < 0.10) & (hz < -0.085) & (hy < 0.092), WHITE, slot)
    slot = np.where(part == "cheek", np.where(np.mod(y * 32 * k, 3) < 1, DARK, WHITE), slot)
    slot = np.where(part == "jaw", WHITE, slot)
    slot = np.where(part == "nose", NOSE, slot)
    slot = np.where(part == "teeth", TOOTH, slot)
    slot = np.where((part == "jaw") & (hy > -0.070) & (hz < -0.15), DARK, slot)
    slot = np.where((part == "jaw") & (n[:, 1] > 0.6) & (hz < -0.13), MOUTH, slot)
    slot = np.where(skull & (n[:, 1] < -0.6) & (hz < -0.185) & (hx < 0.05), MOUTH, slot)
    back, inside = is_("ear_l", "ear_r"), is_("earin_l", "earin_r")
    slot = np.where(back, np.where(hy > 0.135, DARK, COAT), slot)
    slot = np.where(inside, WHITE, slot)
    slot = np.where(part == "tassel", DARK, slot)

    form = 1.0 + 0.07 * n[:, 1] - 0.13 * inner
    form -= 0.12 * np.clip((0.53 - y) / 0.08, 0, 1) * (trunk & (n[:, 1] < -0.3))
    side = np.char.startswith(axis, "x")
    flow = np.tile(V(0, -0.25, 0.97), (len(p), 1))
    flow[legs | tail] = V(0, -0.95, 0.3)
    flow[np.char.startswith(axis, "z")] = V(0, -1, 0)
    flow[np.char.startswith(axis, "y")] = V(0, 0, 1)
    across = np.tile(V(1, 0, 0), (len(p), 1))
    across[side] = np.stack([np.zeros(side.sum()), flow[side][:, 2], -flow[side][:, 1]], -1)
    strokes = fur(p * k, flow, across, 5, 3.0, 0.52)
    shade = steps(form + 0.075 * strokes * np.where(trunk | tail, 1.0, 0.5) + 0.045 * clumps(p * k, 6, 9))
    shade = np.where(part == "teeth", 1.0, shade)
    shade = np.where(slot == MOUTH, np.where((hx < 0.03) & (part == "jaw"), 1.25, 0.66), shade)
    e = np.abs(hx - 0.092)
    shade = np.where(inside, np.where((e < 0.028 * np.clip((0.20 - hy) / 0.10, 0, 1)) & (hy > 0.07), 0.5, 0.86), shade)
    skin.paint(slot, shade)
    legend = {"k": (BLACK, 1.0), "O": (IRIS, 1.05), "o": (IRIS, 0.8), "w": (WHITE, 0.95), "c": (COAT, 0.86), "d": (COAT, 0.5)}
    skin.paint_decal("eye_r", ["kkk", "OkO"], legend)
    skin.paint_decal("eye_l", ["kkk", "OkO"], legend)
    for lid in ("lid_l", "lid_r"):
        skin.paint_decal(lid, ["ccc", "ddd"], legend)


def make(name="lynx", colours=COLOURS, shape=SHAPE, size=SIZE, palette=PALETTE, spots=0.075, dense=0.60, bob=True):
    rig = canine.skeleton(shape)
    mesh = canine.body(rig, shape)
    if bob:
        tufts(mesh, rig)
    rig.resize(mesh, size)
    skin = Skin(mesh, bias={"*": (1.15, 1.0, 1.0)})
    paint(skin, rig, shape, size, spots, dense, bob)
    clips = [c for c in canine.clips(shape) if c.name != "howl"]
    return Model(name, rig, mesh, skin, palette, colours, clips)
