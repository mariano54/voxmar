"""The Rootmother: a great stump that has pulled its roots out of the ground and stands. Six
arching roots carry her; two more, clawed, are her arms; her crown is broken branches hung
with moss, and in the cage of her ribs burns an amber heart, which is how she dies: it goes
out."""

import numpy as np

from kit.actions import pose
from kit.anim import Clip, wave
from kit.free import FreeRig, steps, stepping
from kit.geom import Mesh, section
from kit.model import Model
from kit.skin import Skin, clumps, fur, hashed, ragged, steps as shades
from kit.xf import V, unit

BARK, WOOD, MOSS, DARK, HEART, EYE, HOLLOW, THORN, CORE, LICHEN = range(10)
PALETTE = [
    {"name": "bark", "of": 0},
    {"name": "wood", "of": 1},
    {"name": "moss", "rgb": [74, 98, 44]},
    {"name": "dark", "of": 0, "tint": [0.52, 0.50, 0.52]},
    {"name": "heart", "rgb": [255, 138, 32], "glow": 1.0},
    {"name": "eye", "rgb": [255, 190, 60], "glow": 1.0},
    {"name": "hollow", "rgb": [20, 13, 11]},
    {"name": "thorn", "rgb": [196, 178, 140]},
    {"name": "core", "rgb": [255, 236, 170], "glow": 1.0},
    {"name": "lichen", "rgb": [142, 156, 104]},
]
COLOURS = [[84, 62, 46], [128, 100, 70], [40, 34, 30]]

LEGS = [(36, 0.86, 1.34, 1.52), (92, 0.92, 1.46, 1.58), (148, 0.90, 1.36, 1.62)]
NAMES = [f"{s}{i}" for i in (1, 2, 3) for s in "lr"]
# Threes, a stand of three always under her.
FALLS = {"l1": 0.0, "r2": 0.06, "l3": 0.12, "r1": 0.5, "l2": 0.56, "r3": 0.62}


def skeleton():
    r = FreeRig()
    r.bone("root", None, V(0, 0, 0), V(0, 0.2, 0))
    r.bone("body", "root", V(0, 0.92, 0.10))
    r.bone("spine1", "body", V(0, 1.20, 0.10))
    r.bone("chest", "spine1", V(0, 1.62, 0.02))
    r.bone("heart", "chest", V(0, 1.74, -0.20), V(0, 1.84, -0.22))
    r.bone("neck1", "chest", V(0, 2.06, -0.10))
    r.bone("head", "neck1", V(0, 2.20, -0.34), V(0, 2.16, -0.78))
    r.bone("jaw", "head", V(0, 2.06, -0.40), V(0, 1.96, -0.76))
    r.bone("crown", "head", V(0, 2.42, -0.26), V(0, 2.9, -0.1))
    for s, x in (("l", -1), ("r", 1)):
        r.bone(f"arm1_{s}", "chest", V(x * 0.56, 1.92, -0.02))
        r.bone(f"arm2_{s}", f"arm1_{s}", V(x * 1.04, 1.34, -0.16))
        r.bone(f"hand_{s}", f"arm2_{s}", V(x * 0.96, 0.74, -0.74))
        r.bone(f"claw_{s}", f"hand_{s}", V(x * 0.90, 0.56, -1.00), V(x * 0.82, 0.30, -1.30))
    for i, (round_, knee, high, out) in enumerate(LEGS):
        for s, x in (("l", -1), ("r", 1)):
            a = np.radians(round_)
            d = V(x * np.sin(a), 0, -np.cos(a))
            at = lambda k, y: d * k + V(0, y, 0.12)
            r.free_leg(f"{s}{i + 1}", "body", [at(0.32, 0.86), at(knee, high), at(out * 0.88, 0.42), at(out * 0.98, 0.09), at(out * 1.10, 0.01)], hind=i > 0)
    r.lids = 0.0
    return r


def tube(m, part, points, widths, weights, sides=5, turn=0.0, twist=0.25, seed=0, rough=0.16, flat=1.0):
    """A root through `points`, gnarled: each ring turned and uneven a little."""
    points = [np.array(p, float) for p in points]
    rings = []
    ref = V(0, 0, 1) if abs(unit(points[-1] - points[0])[2]) < 0.85 else V(0, 1, 0)
    for i, p in enumerate(points):
        d = unit(points[min(i + 1, len(points) - 1)] - points[max(i - 1, 0)])
        a = unit(np.cross(d, ref))
        b = np.cross(d, a)
        ring = []
        for k in range(sides):
            q = turn + i * twist + k * 2 * np.pi / sides
            w = max(widths[i], 0.003) * (1 + rough * (float(hashed(np.array([i]), np.array([k]), np.array([seed]))[0]) * 2 - 1))
            ring.append(p + (a * np.cos(q) + b * np.sin(q) * flat) * w)
        rings.append(np.array(ring))
    m.loft(part, rings, weights if isinstance(weights, list) else [weights] * len(points))


def branch(m, part, base, tip, w, bone, seed, bend=0.12, twigs=2):
    """A broken branch with a fork or two."""
    base, tip = np.array(base, float), np.array(tip, float)
    h = lambda k: float(hashed(np.array([seed]), np.array([k]), np.array([7]))[0]) * 2 - 1
    mid = (base + tip) / 2 + V(h(1), h(2) * 0.4, h(3)) * bend
    long = np.linalg.norm(tip - base)
    tube(m, part, [base, mid, tip], [w, w * 0.72, 0.0], bone, sides=4, seed=seed)
    for i in range(twigs):
        t = 0.35 + 0.35 * i
        o = base * (1 - t) ** 2 + 2 * mid * t * (1 - t) + tip * t * t
        way = unit(unit(tip - base) + V(h(4 + i), 0.25, h(8 + i)) * 0.95)
        tube(m, part, [o, o + way * long * 0.22 + V(0, 0.02, 0), o + way * long * 0.44 + V(0, 0.07, 0)], [w * 0.5, w * 0.36, 0.0], bone, sides=3, seed=seed + 11 + i)


def body(r):
    m = Mesh()
    # The root mass she walks on, and the trunk standing out of it.
    sec = lambda y, wide, deep, z, k=8, seed=0: np.array([V(np.cos(q) * wide * (1 + 0.13 * np.sin(3 * q + seed)), y + 0.05 * np.sin(2 * q + seed), z + np.sin(q) * deep * (1 + 0.10 * np.cos(4 * q + seed))) for q in np.arange(k) * 2 * np.pi / k + 0.39])
    m.loft("mass", [sec(0.44, 0.22, 0.24, 0.14, seed=1), sec(0.62, 0.50, 0.50, 0.13, seed=2), sec(0.86, 0.66, 0.62, 0.13, seed=3), sec(1.06, 0.56, 0.52, 0.13, seed=4), sec(1.24, 0.40, 0.36, 0.10, seed=5)], ["body"] * 4 + [{"body": 0.5, "spine1": 0.5}])
    # Her back, a hood of bark over an open cage of ribs.
    m.loft("trunk", [
        sec(1.16, 0.38, 0.34, 0.12, seed=5), sec(1.38, 0.40, 0.31, 0.12, seed=6), sec(1.62, 0.50, 0.30, 0.13, seed=7), sec(1.86, 0.60, 0.31, 0.10, seed=8), sec(2.06, 0.48, 0.29, 0.02, seed=9), sec(2.18, 0.26, 0.22, -0.08, seed=10),
    ], [{"body": 0.4, "spine1": 0.6}, "spine1", {"spine1": 0.5, "chest": 0.5}, "chest", "chest", {"chest": 0.5, "neck1": 0.5}])
    for i, y in enumerate((1.46, 1.62, 1.78, 1.93)):
        for x in (-1, 1):
            w = 0.045 - 0.004 * i
            tube(m, "rib", [V(x * (0.40 + 0.05 * i), y + 0.06, 0.02), V(x * (0.40 + 0.03 * i), y, -0.24), V(x * 0.20, y - 0.05, -0.40), V(x * 0.03, y - 0.03 + 0.02 * x, -0.41)], [w * 1.3, w * 1.15, w, w * 0.5], "chest" if i > 0 else {"spine1": 0.5, "chest": 0.5}, sides=4, seed=20 + i)
    # The hollow behind them, and the heart in it.
    m.loft("hollow", [np.array([V(np.cos(q) * 0.33, 1.70 + np.sin(q) * 0.27, z) for q in np.arange(6) * np.pi / 3]) for z in (-0.175, -0.185)], ["chest", "chest"])
    o = r.at["heart"]
    ring = lambda y, w, z=0.0: np.array([o + V(np.cos(q) * w, y, np.sin(q) * w * 0.8 + z) for q in np.arange(5) * 2 * np.pi / 5])
    m.loft("heart", [ring(-0.20, 0.02), ring(-0.10, 0.10), ring(0.03, 0.135), ring(0.13, 0.09), ring(0.19, 0.03)], ["heart"] * 5)
    # Her head: a mask of old wood, brow heavy, cheeks hollow; a maw of splinters.
    h = r.at["head"]
    hs = lambda z, top, bot, half, **k: section(h[2] + z, h[1] + top, h[1] + bot, half, **k)
    m.loft("neck", [sec(2.02, 0.24, 0.20, -0.04, seed=3), sec(2.14, 0.20, 0.18, -0.16, seed=4), np.array([V(np.cos(q) * 0.17, h[1] + np.sin(q) * 0.16, h[2] + 0.02) for q in np.arange(8) * np.pi / 4 + 0.39])], ["chest", "neck1", "head"])
    m.loft("head", [
        hs(0.10, 0.20, -0.14, 0.16), hs(-0.02, 0.27, -0.16, 0.25, flat=0.6, up=0.68, low=0.34, tuck=0.8), hs(-0.16, 0.26, -0.13, 0.27, flat=0.62, up=0.66, low=0.36, tuck=0.72),
        hs(-0.30, 0.15, -0.10, 0.20, flat=0.62, up=0.66, low=0.34, tuck=0.74), hs(-0.44, 0.00, -0.10, 0.13, flat=0.6, up=0.66, low=0.3, tuck=0.85), hs(-0.52, -0.05, -0.10, 0.08, flat=0.7),
    ], ["head"] * 6)
    m.loft("jaw", [hs(-0.04, -0.13, -0.26, 0.17, flat=0.9), hs(-0.24, -0.12, -0.24, 0.14, flat=0.9), hs(-0.44, -0.11, -0.19, 0.08, flat=0.9)], ["jaw"] * 3)
    for x in (-1, 1):
        for z, w in ((-0.16, 0.15), (-0.27, 0.13), (-0.37, 0.10), (-0.45, 0.065)):
            b = h + V(x * w, -0.10, z)
            m.tuft("tooth", [b + V(-0.018, 0, 0), b + V(0, 0, -0.02), b + V(0.018, 0, 0), b + V(0, 0, 0.02)], b + V(-x * 0.015, -0.10 - 0.03 * (z < -0.4), 0), "head")
            b = h + V(x * w * 0.85, -0.12, z + 0.05)
            m.tuft("tooth", [b + V(-0.016, 0, 0), b + V(0, 0, -0.018), b + V(0.016, 0, 0), b + V(0, 0, 0.018)], b + V(0, 0.08, 0), "jaw")
        # Eyes: a cluster in the hollow of each cheek, and brows of root over them.
        a, b = h + V(x * 0.243, 0.135, -0.175), h + V(x * 0.125, 0.055, -0.375)
        c, d = h + V(x * 0.112, -0.035, -0.39), h + V(x * 0.235, 0.015, -0.185)
        n = unit(np.cross(b - a, d - a)) * -x
        q = [p + n * 0.012 for p in ((a, b, c, d) if x > 0 else (b, a, d, c))]
        m.decal("eyes" + ("_r" if x > 0 else "_l"), q, 5, 4, "head")
        tube(m, "brow", [h + V(x * 0.30, 0.20, -0.04), h + V(x * 0.25, 0.19, -0.23), h + V(x * 0.10, 0.10, -0.40), h + V(x * 0.03, 0.02, -0.47)], [0.05, 0.055, 0.045, 0.02], "head", sides=4, seed=31)
    # The crown.
    for i, (b, t, w) in enumerate((
        ((0.17, 2.42, -0.30), (0.74, 3.10, -0.10), 0.070), ((-0.17, 2.42, -0.30), (-0.80, 2.98, -0.16), 0.074), ((0.08, 2.46, -0.24), (0.24, 3.34, 0.12), 0.060), ((-0.09, 2.46, -0.24), (-0.36, 3.22, 0.22), 0.062),
        ((0.20, 2.36, -0.18), (0.92, 2.66, 0.24), 0.055), ((-0.20, 2.36, -0.18), (-0.88, 2.62, 0.30), 0.052),
    )):
        branch(m, "crown", b, t, w, "crown", 50 + i, twigs=2 if i < 4 else 1)
    # Shoulders shaggy with moss, and hanks of it hanging from the crown and arms.
    hang = lambda at, long, w, bone: m.tuft("moss", [np.array(at) + V(-w, 0, 0), np.array(at) + V(0, 0.02, -w * 0.6), np.array(at) + V(w, 0, 0), np.array(at) + V(0, 0.02, w * 0.6)], np.array(at) + V(0, -long, 0.02), bone)
    for x in (-1, 1):
        hang((x * 0.55, 2.76, -0.18), 0.42, 0.05, "crown"); hang((x * 0.62, 2.54, 0.10), 0.34, 0.05, "crown")
        hang((x * 0.52, 1.98, 0.08), 0.52, 0.15, "chest"); hang((x * 0.36, 2.02, 0.22), 0.60, 0.13, "chest"); hang((x * 0.80, 1.60, -0.10), 0.36, 0.08, f"arm1_{'l' if x < 0 else 'r'}")
    # Stumps of root out of her back.
    for i, (b, t) in enumerate((((0.20, 1.86, 0.34), (0.42, 2.34, 0.76)), ((-0.24, 1.78, 0.36), (-0.50, 2.16, 0.82)), ((0.0, 1.60, 0.38), (0.06, 1.86, 0.90)), ((0.16, 1.34, 0.36), (0.30, 1.52, 0.80)))):
        branch(m, "stump", b, t, 0.075, "chest" if b[1] > 1.6 else "spine1", 70 + i, twigs=1)
    face, vert = len(m.faces), len(m.verts)
    a = [r.at[f"{b}_r"] for b in ("arm1", "arm2", "hand", "claw")]
    b = ["arm1_r", "arm2_r", "hand_r", "claw_r"]
    half = lambda i: {b[i]: 0.5, b[i + 1]: 0.5}
    tube(m, "arm", [a[0] + V(-0.16, 0.04, 0.02), a[0] + V(0.08, 0.0, 0), a[0] * 0.5 + a[1] * 0.5 + V(0.05, 0.03, 0.04), a[1] + V(0.02, 0, 0.04), a[1] * 0.55 + a[2] * 0.45 + V(0.03, 0, 0), a[2], a[3]], [0.17, 0.185, 0.135, 0.145, 0.125, 0.115, 0.095], ["chest", b[0], b[0], half(0), b[1], half(1), b[2]], sides=6, seed=90)
    # Roots wound round it, thorns down it.
    tube(m, "arm", [a[0] + V(0.10, 0.14, -0.10), a[1] + V(0.14, 0.16, -0.12), a[1] + V(0.10, -0.12, -0.18), a[2] + V(0.10, 0.10, 0.06)], [0.05, 0.05, 0.045, 0.02], [b[0], b[0], b[1], b[1]], sides=4, seed=93)
    for q, w, bone in ((a[1] + V(0.13, 0.02, 0.08), V(0.17, 0.14, 0.13), b[0]), (a[1] * 0.6 + a[2] * 0.4 + V(0.10, 0.03, 0.06), V(0.15, 0.10, 0.10), b[1]), (a[2] + V(0.09, 0.05, 0.05), V(0.13, 0.10, 0.06), b[1])):
        m.tuft("thorn", [q + V(-0.03, 0, 0), q + V(0, 0, -0.04), q + V(0.03, 0, 0), q + V(0, 0, 0.04)], q + w, bone)
    for x, z, long in ((-0.13, 0.02, 0.92), (-0.03, -0.05, 1.12), (0.08, 0.0, 1.0)):
        k = a[3] + V(x * 0.5, 0, 0)
        tube(m, "claw", [k + V(0, 0.02, 0.05), k + V(x * 0.8, -0.05, -0.16) * long, k + V(x * 0.9, -0.22, -0.30) * long, k + V(x * 0.4, -0.40, -0.30) * long], [0.060, 0.050, 0.036, 0.0], b[3], sides=4, seed=95)
    k = a[3] + V(-0.09, -0.04, 0.10)
    tube(m, "claw", [k, k + V(-0.14, -0.10, -0.03), k + V(-0.15, -0.27, -0.12)], [0.050, 0.040, 0.0], b[3], sides=4, seed=97)
    m.mirror(face, vert)
    for i, leg in enumerate(r.legs):
        n = leg.name
        p = [r.at[f"{n}_{q}"] for q in ("upper", "lower", "foot", "toe")] + [r.tip[f"{n}_toe"]]
        u, l, f, t = (f"{n}_{q}" for q in ("upper", "lower", "foot", "toe"))
        out = unit((p[1] - p[0]) * V(1, 0, 1))
        tube(m, "leg", [p[0] - out * 0.10, p[0] * 0.45 + p[1] * 0.55 + V(0, 0.07, 0), p[1] - out * 0.03 + V(0, 0.02, 0), p[1] + out * 0.07 - V(0, 0.10, 0), p[1] * 0.45 + p[2] * 0.55 + out * 0.05, p[2], p[3], p[4]], [0.19, 0.155, 0.15, 0.14, 0.115, 0.095, 0.075, 0.0], ["body", u, {u: 0.6, l: 0.4}, {u: 0.3, l: 0.7}, l, {l: 0.5, f: 0.5}, {f: 0.5, t: 0.5}, t], sides=5, seed=100 + i)
        # It splits where it meets the ground.
        for s in (-1, 1):
            q = p[2] * 0.4 + p[3] * 0.6
            tube(m, "leg", [q, q + out * 0.14 + leg.side * s * 0.13 - V(0, 0.10, 0), p[3] * V(1, 0, 1) + out * 0.13 + leg.side * s * 0.30], [0.055, 0.045, 0.0], [f, t, t], sides=3, seed=120 + i)
        k = p[1]
        m.tuft("thorn", [k + leg.side * 0.07, k + out * 0.07, k - leg.side * 0.07, k - out * 0.07], k + out * 0.10 + V(0, 0.27, 0), l)
        if i % 2:
            hang(k * 0.7 + p[0] * 0.3 - V(0, 0.06, 0), 0.40, 0.09, u)
    return m


def paint(skin, rig):
    t = skin.t
    p, n, part, axis = t.pos, t.normal, t.part, t.axis
    y = p[:, 1]
    slot = np.zeros(len(p), int)
    is_ = lambda *names: np.isin(part, names)
    big = clumps(p, 11, 5) + 0.5 * clumps(p, 4, 6)
    # Bark in long plates down the grain, bare wood where it has split.
    grain = np.where((np.abs(n[:, 1]) > 0.7), p[:, 0] + p[:, 2], np.where(np.abs(n[:, 0]) > np.abs(n[:, 2]), p[:, 2], p[:, 0]))
    seam = np.mod(grain / 0.11 + 0.35 * clumps(p, 9, 2) + 0.12 * np.sin(y * 13), 1.0)
    slot = np.where(seam < 0.20, DARK, slot)
    slot = np.where((big > 0.72) & (seam > 0.3), WOOD, slot)
    mossy = (n[:, 1] > 0.25) & (big + 0.5 * n[:, 1] > 0.38)
    slot = np.where(mossy & ~is_("claw", "head", "brow", "crown"), MOSS, slot)
    slot = np.where(mossy & (hashed(np.floor(p[:, 0] * 32), np.floor(p[:, 1] * 32), np.floor(p[:, 2] * 32), np.full(len(p), 3)) > 0.84) & (slot == MOSS), LICHEN, slot)
    slot = np.where(is_("moss"), MOSS, slot)
    slot = np.where(is_("thorn", "tooth"), THORN, slot)
    slot = np.where(is_("rib"), np.where(seam < 0.25, BARK, WOOD), slot)
    slot = np.where(is_("head", "jaw"), np.where(seam < 0.22, DARK, WOOD), slot)
    slot = np.where(is_("jaw") & (n[:, 1] > 0.6), HOLLOW, slot)
    slot = np.where(is_("head") & (n[:, 1] < -0.6), HOLLOW, slot)
    # Light from her heart leaks through the cracks in her chest and up her throat.
    near = np.linalg.norm((p - rig.at["heart"]) * V(1, 0.8, 1), axis=1)
    slot = np.where(is_("trunk") & (seam < 0.13) & (near < 0.62), HEART, slot)
    slot = np.where(is_("neck") & (seam < 0.16), HEART, slot)
    slot = np.where(is_("claw") & (y < 0.44), THORN, slot)
    slot = np.where(is_("hollow"), np.where(np.linalg.norm(p - rig.at["heart"], axis=1) < 0.19 + 0.04 * big, HEART, HOLLOW), slot)
    slot = np.where(is_("heart"), np.where(clumps(p, 3, 8) > 0.05, CORE, HEART), slot)
    side = np.char.startswith(axis, "x")
    flow = np.tile(V(0, -1, 0), (len(p), 1))
    across = np.tile(V(1, 0, 0), (len(p), 1))
    across[side] = V(0, 0, 1)
    flow[np.char.startswith(axis, "y")] = V(0, 0, 1)
    form = 1.0 + 0.16 * n[:, 1] - 0.10 * np.clip((0.9 - y) / 0.9, 0, 1)
    shade = shades(form + 0.13 * fur(p, flow, across, 5, 7.0, 0.34) + 0.09 * clumps(p, 7, 9) + 0.16 * ((seam > 0.2) & (seam < 0.36)))
    shade = np.where(is_("thorn", "tooth") | (slot == THORN), 1.0 + 0.25 * clumps(p, 3, 1), shade)
    shade = np.where((slot == HEART) | (slot == CORE), 1.0, shade)
    shade = np.where(slot == HOLLOW, 1.0, shade)
    shade = np.where(is_("moss"), shades(0.8 + 0.5 * np.clip(fur(p, flow, across, 8, 4.0, 0.3), -0.6, 1)), shade)
    skin.paint(slot, shade)
    k = {"h": (HOLLOW, 1.0), "e": (EYE, 1.0), "c": (CORE, 1.0), "d": (DARK, 1.0)}
    skin.paint_decal("eyes_r", ["hhhhd", "hecch"[:5], "hhceh", "dehhh"], k)
    skin.paint_decal("eyes_l", ["dhhhh", "hcceh", "hechh", "hhhed"], k)


ARMS = ("arm1", "arm2", "hand", "claw")


def arm(side, a1=(0, 0, 0), a2=(0, 0, 0), hand=0, claw=0):
    """An arm's joints: pitch, yaw, roll of its shoulder and elbow, mirrored for the left."""
    x = -1 if side == "l" else 1
    o = {}
    for b, (p, y, r) in (("arm1", a1), ("arm2", a2)):
        o.update({f"{b}_{side}.pitch": p, f"{b}_{side}.yaw": y * x, f"{b}_{side}.roll": r * x})
    o.update({f"hand_{side}.pitch": hand, f"claw_{side}.pitch": claw})
    return o


both = lambda **k: {**arm("l", **k), **arm("r", **k)}


def spread(k, names=NAMES):
    """Her feet out from where they stand, along each root."""
    o = {}
    for n in names:
        a = np.radians(LEGS[int(n[1]) - 1][0])
        x = -1 if n[0] == "l" else 1
        o.update({f"{n}.x": k * x * np.sin(a), f"{n}.z": -k * np.cos(a)})
    return o


def clips():
    out = []
    add = out.append
    REST = pose(both(), spread(0), {"body.pitch": 0, "body.yaw": 0, "body.roll": 0, "body.x": 0, "body.y": 0, "body.z": 0, "spine1.pitch": 0, "spine1.yaw": 0, "chest.pitch": 0, "chest.yaw": 0, "chest.roll": 0, "neck1.pitch": 0, "head.pitch": 0, "head.yaw": 0, "head.roll": 0, "crown.pitch": 0, "jaw": 0, "heart.size": 1})

    def beat(t, rate=0.8, size=0.10):
        """Her heart: two knocks and a rest."""
        u = (t * rate) % 1.0
        return size * (np.exp(-((u - 0.12) / 0.06) ** 2) + 0.7 * np.exp(-((u - 0.34) / 0.07) ** 2))

    def alive(t, k=1.0):
        a = 2 * np.pi * t / 5.0
        o = {"heart.size": beat(t), "chest.pitch": 2.2 * k * np.sin(a), "spine1.pitch": 1.4 * k * np.sin(a - 0.5), "body.y": 0.022 * k * np.sin(a - 0.8), "head.pitch": 2.5 * k * np.sin(a + 0.6), "head.yaw": 6 * k * np.sin(a * 2 / 1 * 0.5 + 1.0), "crown.pitch": 1.8 * np.sin(a - 1.0), "jaw": 3 + 3 * np.sin(a)}
        for s, d in (("l", 0.0), ("r", 1.7)):
            o.update({f"arm1_{s}.pitch": 3 * k * np.sin(a + d), f"arm2_{s}.pitch": 4 * k * np.sin(a + d - 0.7), f"claw_{s}.pitch": 9 * k * np.sin(a * 2 + d)})
        return o

    add(Clip("idle", 5.0, True, [(0.0, {"heart.size": 1})], alive))
    add(Clip("alert", 5.0, True, [(0.0, pose({"body.y": 0.12, "chest.pitch": 9, "head.pitch": -4, "heart.size": 1.08}, both(a1=(8, 12, 10), claw=12)))], alive))
    add(Clip("warn", 5.0, True, [(0.0, pose({"body.y": -0.10, "body.z": 0.10, "chest.pitch": -14, "head.pitch": 10, "jaw": 24, "heart.size": 1.15}, both(a1=(30, 26, 22), a2=(20, 0, 0), claw=30)))], alive))

    # Folded, she is a stump: roots drawn in, arms wrapped about her, crown bowed.
    FOLDED = pose(spread(-0.62), both(a1=(-6, -46, -16), a2=(-34, -30, 0), hand=-40, claw=-46), {"body.y": -0.46, "body.pitch": -4, "spine1.pitch": -20, "chest.pitch": -26, "neck1.pitch": -24, "head.pitch": -30, "crown.pitch": 16, "jaw": 0, "heart.size": 0.55})
    add(Clip("sleep", 6.0, True, [(0.0, FOLDED)], lambda t: {"heart.size": 0.10 * np.sin(2 * np.pi * t / 6), "chest.pitch": 1.2 * np.sin(2 * np.pi * t / 6)}))

    def quake(t, a, b, size=1.0):
        on = np.clip((t - a) / 0.12, 0, 1) * np.clip((b - t) / 0.12, 0, 1) * size
        q = 2 * np.pi * t
        return {"chest.roll": 1.6 * on * np.sin(q * 13), "head.yaw": 3.0 * on * np.sin(q * 11 + 1), "crown.pitch": 4.0 * on * np.sin(q * 12), "arm1_l.pitch": 2.4 * on * np.sin(q * 12 + 2), "arm1_r.pitch": 2.4 * on * np.sin(q * 13 + 4), "jaw": 4 * on * np.sin(q * 15)}

    ROAR = pose(spread(0.05), both(a1=(66, 44, 40), a2=(38, 0, 10), hand=30, claw=44), {"body.y": 0.26, "body.z": 0.10, "body.pitch": 8, "spine1.pitch": 12, "chest.pitch": 20, "neck1.pitch": 12, "head.pitch": 26, "crown.pitch": 12, "jaw": 52, "heart.size": 1.9})
    # Waking: the heart kindles; her head lifts; her arms come down and push; she stands to
    # her full height, and roars.
    add(Clip("wake", 2.0, False, [
        (0.0, FOLDED), (0.30, pose(FOLDED, {"heart.size": 1.3, "chest.pitch": -24})), (0.55, pose(FOLDED, {"head.pitch": 14, "neck1.pitch": -8, "crown.pitch": -4, "jaw": 8, "heart.size": 1.2})),
        (0.85, pose(spread(-0.15), both(a1=(-20, 8, 6), a2=(-16, 0, 0), hand=-10, claw=24), {"body.y": -0.40, "body.pitch": -8, "spine1.pitch": -8, "chest.pitch": -14, "neck1.pitch": 0, "head.pitch": 12, "crown.pitch": 0, "jaw": 12, "heart.size": 1.3})),
        (1.15, pose(spread(0.04), both(a1=(10, 20, 16), a2=(6, 0, 0), hand=6, claw=30), {"body.y": 0.05, "body.pitch": 2, "spine1.pitch": 2, "chest.pitch": 4, "neck1.pitch": 0, "head.pitch": 0, "jaw": 14, "heart.size": 1.5})),
        (1.36, ROAR), (1.78, pose(ROAR, {"head.pitch": 30, "heart.size": 1.8})), (2.0, pose(REST, {"chest.pitch": 6, "jaw": 20, "heart.size": 1.2})),
    ], lambda t: quake(t, 1.34, 1.86, 1.3)))
    # Half dead, she rears and splits the air: arms wide, the heart ablaze.
    add(Clip("rear", 2.0, False, [
        (0.0, REST), (0.22, pose(both(a1=(-22, -20, -8), a2=(-30, 0, 0), claw=-30), {"body.y": -0.30, "chest.pitch": -26, "spine1.pitch": -12, "head.pitch": -26, "jaw": 4, "heart.size": 0.8})),
        (0.48, ROAR), (1.45, pose(ROAR, {"head.pitch": 32, "chest.pitch": 24, "heart.size": 2.1})), (2.0, pose(REST, {"chest.pitch": -6, "jaw": 26, "heart.size": 1.3})),
    ], lambda t: quake(t, 0.46, 1.6, 1.7)))

    def gait(name, stride, seconds, duty, lift, low, sway):
        def fn(t):
            p = t / seconds
            o = steps(p, FALLS, stride, duty, lift, heel=16)
            o.update({"body.y": wave(p, 0.030, 0.2, 2, low), "body.roll": wave(p, 2.4 * sway, 0.25), "body.yaw": wave(p, 3.0 * sway, 0.5), "chest.roll": wave(p, -3.4 * sway, 0.18), "chest.pitch": wave(p, 2.0, 0.35, 2, -7 * sway), "head.pitch": wave(p, 2.4, 0.1, 2, 6), "head.yaw": wave(p, -3 * sway, 0.55), "crown.pitch": wave(p, 3, 0.55, 2), "jaw": wave(p, 4, 0.1, 2, 7), "heart.size": 1 + beat(t)})
            for s, d in (("l", 0.0), ("r", 0.5)):
                o.update({f"arm1_{s}.pitch": wave(p, 13 * sway, d + 0.05, 1, 8), f"arm2_{s}.pitch": wave(p, 9 * sway, d + 0.20, 1, 6), f"claw_{s}.pitch": wave(p, 10, d + 0.3)})
            return o

        add(Clip(name, seconds, True, [], fn, meta=stepping(FALLS, duty, stride)))

    gait("walk", 1.10, 1.00, 0.62, 0.26, -0.03, 1.0)
    gait("gallop", 1.55, 0.62, 0.54, 0.34, -0.12, 1.5)
    toes = {}
    for name, side in (("turn_l", 1), ("turn_r", -1)):
        def turning(t, side=side):
            o = steps(t / 1.0, FALLS, 0, 0.62, 0.22, turning=34 * side, places=toes)
            o.update({"body.yaw": 6 * side, "chest.yaw": 9 * side, "head.yaw": 12 * side, "body.y": -0.04, "heart.size": 1 + beat(t)})
            return o

        add(Clip(name, 1.0, True, [], turning, meta=stepping({}, 0, turn=0.6)))

    # Lash: her right arm goes back over her shoulder, her whole trunk wound after it; then a
    # whip across everything before her.
    back = pose(arm("r", a1=(70, -34, 34), a2=(40, 0, 0), hand=26, claw=44), arm("l", a1=(-10, 24, 4), a2=(-12, 0, 0), claw=18), {"body.y": 0.06, "body.z": 0.12, "body.yaw": -9, "spine1.yaw": -12, "chest.yaw": -20, "chest.roll": -8, "chest.pitch": 9, "head.yaw": 34, "head.pitch": 0, "jaw": 24, "heart.size": 1.2})
    add(Clip("lash", 1.35, False, [
        (0.0, REST), (0.16, pose(arm("r", a1=(-14, -18, 0), claw=10), {"body.y": -0.07, "chest.yaw": 8})), (0.44, back), (0.60, pose(back, arm("r", a1=(77, -38, 36), a2=(46, 0, 0), hand=30, claw=50), {"chest.yaw": -24, "spine1.yaw": -15})),
        (0.67, pose(arm("r", a1=(70, 10, 20), a2=(16, 0, 0), hand=10, claw=30), {"body.y": -0.06, "body.z": -0.16, "body.yaw": 0, "spine1.yaw": 4, "chest.yaw": 6, "chest.roll": 4, "chest.pitch": -12, "head.yaw": -4, "jaw": 34})),
        (0.75, pose(arm("r", a1=(46, 26, 4), a2=(10, 14, 0), hand=-14, claw=-16), {"body.y": -0.14, "body.z": -0.26, "body.yaw": 14, "spine1.yaw": 18, "chest.yaw": 30, "chest.roll": 12, "chest.pitch": -20, "head.yaw": -30, "jaw": 18})),
        (0.92, pose(arm("r", a1=(20, 30, 0), a2=(-6, 14, 0), hand=-18, claw=-10), {"body.y": -0.13, "body.z": -0.20, "body.yaw": 12, "chest.yaw": 26, "chest.pitch": -20, "head.yaw": -24, "heart.size": 1})), (1.35, REST),
    ], meta={"strike": 0.62, "recover": 0.86}))
    # Thrash: both arms flung wide open, heart bare; then scissored shut, one and the other.
    wide = pose(both(a1=(60, -58, 40), a2=(34, 0, 10), hand=26, claw=46), {"body.y": 0.10, "body.z": 0.12, "chest.pitch": 20, "spine1.pitch": 6, "head.pitch": 10, "jaw": 44, "heart.size": 1.6})
    add(Clip("thrash", 1.10, False, [
        (0.0, REST), (0.26, wide), (0.44, pose(wide, {"chest.pitch": 24, "heart.size": 1.75})),
        (0.51, pose(arm("r", a1=(46, 34, 6), a2=(10, 14, 0), claw=-10), arm("l", a1=(62, -30, 26), a2=(30, 0, 0), claw=34), {"body.z": -0.20, "body.y": -0.06, "chest.yaw": 22, "chest.pitch": -12, "head.pitch": 0, "spine1.pitch": 0})),
        (0.60, pose(arm("r", a1=(24, 40, 0), a2=(0, 14, 0), claw=-20), arm("l", a1=(46, 36, 6), a2=(8, 14, 0), claw=-12), {"body.z": -0.30, "body.y": -0.14, "chest.yaw": -22, "chest.pitch": -24, "head.yaw": 12, "jaw": 20, "heart.size": 1.2})),
        (0.76, pose(both(a1=(4, 52, -10), a2=(-14, 12, 0), claw=-14), {"body.z": -0.20, "body.y": -0.13, "chest.yaw": -10, "chest.pitch": -20, "head.yaw": 0, "heart.size": 1})), (1.10, REST),
    ], meta={"strike": 0.46, "recover": 0.70}))
    # Grasp: she sinks to the ground and drives both arms into it, straining, the earth
    # shaking; then tears them up and shut on whatever stood there.
    dug = pose(spread(0.16), both(a1=(56, 14, 10), a2=(-14, 0, 0), hand=-44, claw=-26), {"body.y": -0.46, "body.z": 0.20, "body.pitch": -10, "spine1.pitch": -16, "chest.pitch": -28, "neck1.pitch": 12, "head.pitch": 34, "crown.pitch": 6, "jaw": 14, "heart.size": 1.3})
    add(Clip("grasp", 2.40, False, [
        (0.0, REST), (0.24, pose(both(a1=(84, 10, 10), a2=(22, 0, 0), hand=10, claw=40), {"body.y": 0.14, "chest.pitch": 14, "head.pitch": 4, "jaw": 24, "heart.size": 1.1})), (0.42, dug), (0.98, pose(dug, {"body.y": -0.50, "body.z": 0.26, "chest.pitch": -32, "heart.size": 1.6})),
        (1.09, pose(spread(0.10), both(a1=(54, -14, 26), a2=(16, 0, 0), hand=20, claw=60), {"body.y": -0.10, "body.z": -0.14, "body.pitch": 4, "spine1.pitch": 4, "chest.pitch": 4, "neck1.pitch": 0, "head.pitch": 4, "crown.pitch": 0, "jaw": 50})),
        (1.18, pose(spread(0.05), both(a1=(44, 34, 14), a2=(10, 30, 0), hand=-16, claw=-44), {"body.y": 0.06, "body.z": -0.24, "chest.pitch": 0, "head.pitch": -6, "jaw": 30, "heart.size": 1.8})),
        (1.42, pose(both(a1=(40, 36, 10), a2=(4, 30, 0), hand=-20, claw=-44), {"body.y": -0.06, "body.z": -0.14, "chest.pitch": -10, "heart.size": 1.2})), (1.80, pose(both(a1=(-8, 6, 0), a2=(-10, 0, 0), claw=6), {"body.y": -0.20, "body.z": -0.04, "chest.pitch": -20, "head.pitch": -14, "jaw": 16, "heart.size": 0.9})), (2.40, REST),
    ], lambda t: quake(t, 0.42, 1.04, 1.5), meta={"strike": 1.04, "recover": 1.30}))
    # Volley: up to her full height, arms back like wings, crown rattling, light pouring from
    # her; then she throws the lot of it at you.
    high = pose(spread(-0.10), both(a1=(-34, -44, 34), a2=(-20, 0, 0), hand=-10, claw=30), {"body.y": 0.32, "body.z": 0.16, "body.pitch": 12, "spine1.pitch": 12, "chest.pitch": 22, "neck1.pitch": 10, "head.pitch": 12, "crown.pitch": 24, "jaw": 34, "heart.size": 2.0})
    add(Clip("volley", 1.60, False, [
        (0.0, REST), (0.36, high), (0.74, pose(high, {"crown.pitch": 30, "body.z": 0.22, "heart.size": 2.3})),
        (0.84, pose(spread(0.05), both(a1=(40, 6, 16), a2=(16, 0, 0), hand=10, claw=40), {"body.y": -0.12, "body.z": -0.24, "body.pitch": -6, "spine1.pitch": -12, "chest.pitch": -26, "neck1.pitch": -10, "head.pitch": -20, "crown.pitch": -36, "jaw": 50, "heart.size": 1.2})),
        (1.02, pose(both(a1=(14, 10, 8), a2=(0, 0, 0), claw=10), {"body.y": -0.16, "body.z": -0.16, "chest.pitch": -22, "head.pitch": -10, "crown.pitch": -6, "jaw": 20, "heart.size": 0.8})), (1.60, REST),
    ], lambda t: {**quake(t, 0.36, 0.78, 1.2), "crown.pitch": 7 * np.sin(2 * np.pi * 14 * t) * (0.36 < t < 0.78)}, meta={"strike": 0.80, "recover": 0.98}))
    # Her plain blow, by its style.
    out.append(Clip("claw", 1.35, False, next(c for c in out if c.name == "lash").poses, meta={"strike": 0.62, "recover": 0.86}))

    zero = {"body.x": 0, "body.z": 0, "chest.roll": 0, "chest.yaw": 0, "chest.pitch": 0, "spine1.yaw": 0, "head.yaw": 0, "head.roll": 0, "crown.pitch": 0, "jaw": 0, "heart.size": 1}
    for name, x in (("flinch_r", 1), ("flinch_l", -1)):
        add(Clip(name, 0.45, False, [
            (0.0, zero), (0.05, {"body.x": 0.05 * x, "body.z": 0.03, "chest.roll": -7 * x, "chest.yaw": -8 * x, "chest.pitch": 5, "spine1.yaw": -4 * x, "head.yaw": 14 * x, "head.roll": 9 * x, "crown.pitch": 9, "jaw": 22, "heart.size": 1.5}),
            (0.15, {"body.x": 0.04 * x, "body.z": 0.03, "chest.roll": -6 * x, "chest.yaw": -6 * x, "chest.pitch": 2, "spine1.yaw": -3 * x, "head.yaw": -9 * x, "head.roll": -6 * x, "crown.pitch": -8, "jaw": 14, "heart.size": 1.2}), (0.45, zero),
        ], meta={"additive": True}))

    def reeling(t):
        a = 2 * np.pi * t / 1.6
        return {"body.x": 0.09 * np.sin(a), "body.roll": 5 * np.sin(a + 0.3), "chest.roll": 9 * np.sin(a - 0.4), "head.roll": 14 * np.sin(a - 1.0), "head.yaw": 14 * np.sin(a - 0.7), "crown.pitch": 6 * np.sin(2 * a), "heart.size": beat(t, 2.4, 0.3), "arm1_l.pitch": 12 * np.sin(a - 1.0), "arm1_r.pitch": 12 * np.sin(a - 0.6)}

    add(Clip("stagger", 1.6, True, [(0.0, pose(spread(0.14), both(a1=(-6, -10, 8), a2=(-18, 0, 0), claw=-8), {"body.y": -0.30, "chest.pitch": -24, "spine1.pitch": -8, "head.pitch": -20, "jaw": 22, "heart.size": 0.8}))], reeling))

    # Dying: the blow bares her heart. She clutches at it, cries out to the roof; it gutters;
    # one side of her gives, then the other; and she comes down like a tree and is wood.
    for name, x in (("death_r", 1), ("death_l", -1)):
        near, far = ("l", "r") if x > 0 else ("r", "l")
        fall = {}
        for n in NAMES:
            fall.update({f"{n}.free": 0.0})
        lie = pose(spread(0.24), arm(near, a1=(20, 30, 40), a2=(-34, 0, 0), hand=-20, claw=-30), arm(far, a1=(58, 14, 30), a2=(-20, 0, 0), hand=-24, claw=-20), {"body.y": -0.62, "body.pitch": -16, "body.roll": -9 * x, "body.z": -0.10, "body.x": 0, "spine1.pitch": -40, "chest.pitch": -34, "chest.roll": -12 * x, "neck1.pitch": -14, "head.pitch": 10, "head.roll": 16 * x, "head.yaw": -20 * x, "crown.pitch": -6, "jaw": 26, "heart.size": 0.04})
        add(Clip(name, 3.2, False, [
            (0.0, pose(REST, fall)), (0.14, pose(both(a1=(50, -40, 30), a2=(24, 0, 0), claw=50), {"body.y": 0.08, "body.z": 0.14, "chest.pitch": 22, "head.pitch": 22, "jaw": 54, "heart.size": 2.4})),
            (0.50, pose(both(a1=(26, 78, -10), a2=(70, 30, 0), hand=-10, claw=-34), {"body.y": -0.16, "body.z": 0.08, "chest.pitch": -20, "spine1.pitch": -8, "head.pitch": -22, "jaw": 16, "heart.size": 1.2})),
            (0.86, pose(ROAR, {"heart.size": 2.6, "head.pitch": 38, "chest.pitch": 26})), (1.10, pose(ROAR, {"heart.size": 1.6, "head.pitch": 40, "chest.pitch": 27, "body.y": 0.22})),
            (1.36, pose(both(a1=(20, 0, 20), a2=(0, 0, 0), claw=0), {"body.y": -0.22, "body.roll": 13 * x, "body.x": -0.10 * x, "chest.pitch": 2, "chest.roll": 12 * x, "head.pitch": 6, "head.roll": 14 * x, "jaw": 30, "heart.size": 0.7})),
            (1.74, pose(lie, {"body.y": -0.60, "spine1.pitch": -44, "chest.pitch": -40, "head.pitch": 2, "heart.size": 0.45})), (1.88, pose(lie, {"body.y": -0.56, "spine1.pitch": -36, "chest.pitch": -30, "heart.size": 0.35, "crown.pitch": 8})), (2.05, pose(lie, {"heart.size": 0.4})), (2.5, pose(lie, {"heart.size": 0.16})), (2.62, pose(lie, {"heart.size": 0.26})), (3.0, lie), (3.2, lie),
        ], lambda t: quake(t, 0.80, 1.16, 1.6), meta={"landed": 1.74}))
    return out, toes


def make():
    rig = skeleton()
    mesh = body(rig)
    skin = Skin(mesh)
    paint(skin, rig)
    made, toes = clips()
    toes.update({leg.name: rig.at[leg.toe] for leg in rig.legs})
    return Model("rootmother", rig, mesh, skin, PALETTE, COLOURS, made)
