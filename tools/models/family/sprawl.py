"""Low beasts with their legs out to the sides: lizards, salamanders, crocodiles, tortoises.
Written with hips 0.2 blocks off the ground, and made their own size after."""

from dataclasses import dataclass, field

import numpy as np

from kit.actions import pose
from kit.anim import Clip, wave
from kit.free import FreeRig, steps, stepping
from kit.geom import Mesh, limb, section
from kit.parts import eye
from kit.xf import V, unit


@dataclass
class Build:
    # Joints: (y, z). The spine from the hips forward, the neck and head, the tail back.
    pelvis: tuple
    spine: tuple
    chest: tuple
    neck: tuple
    head: tuple
    jaw_at: tuple
    tail: list
    # Sections along each: (z, top, bottom, half width, more); the head's from its joint.
    trunk: list
    skull: list
    jaw: list
    # (s along the tail's joints, half width, up, down).
    tail_wide: list
    # A right foreleg and hind leg: five places each (root, knee, ankle, toe joint, tip).
    fore: list
    hind: list
    # Half widths at root, knee, ankle, toe.
    fore_wide: tuple
    hind_wide: tuple
    toes: tuple
    eye: tuple = None
    eye_at: tuple = ((0.05, -0.1), (0.95, -0.1), (0.95, 0.95), (0.05, 0.95))
    eye_size: tuple = (2, 2)
    extra: object = None
    lids: float = 0.2


def skeleton(b: Build):
    r = FreeRig()
    r.bone("root", None, V(0, 0, 0), V(0, 0.1, 0))
    r.bone("pelvis", "root", V(0, *b.pelvis))
    r.bone("spine1", "pelvis", V(0, *b.spine))
    r.bone("chest", "spine1", V(0, *b.chest))
    r.bone("neck1", "chest", V(0, *b.neck))
    h = V(0, *b.head)
    r.bone("head", "neck1", h, h + V(0, 0, b.skull[-1][0]))
    r.bone("jaw", "head", h + V(0, *b.jaw_at), h + V(0, b.jaw[-1][1], b.jaw[-1][0]))
    if b.eye:
        r.bone("lids", "head", h + V(0, b.eye[0][1] - 0.02, b.eye[0][2] + 0.03))
    up = "pelvis"
    for i, t in enumerate(b.tail[:-1]):
        up = r.bone(f"tail{i + 1}", up, V(0, *t), V(0, *b.tail[i + 1]))
    r.lids = b.lids
    for s, x in (("l", -1), ("r", 1)):
        r.free_leg(f"f{s}", "chest", [V(p[0] * x, p[1], p[2]) for p in b.fore])
        r.free_leg(f"h{s}", "pelvis", [V(p[0] * x, p[1], p[2]) for p in b.hind], hind=True)
    return r


def body(r, b: Build):
    m = Mesh()
    p, s, c = b.pelvis[1], b.spine[1], b.chest[1]
    rings, w = [], []
    for z, top, bot, half, *more in b.trunk:
        rings.append(section(z, top, bot, half, **(more[0] if more else {})))
        if z >= p:
            w.append("pelvis")
        elif z >= s:
            f = (p - z) / (p - s)
            w.append({"pelvis": 1 - f, "spine1": f})
        elif z >= c:
            f = (s - z) / (s - c)
            w.append({"spine1": 1 - f, "chest": f})
        else:
            f = min((c - z) / max(c - b.neck[1], 1e-3), 1) * 0.7
            w.append({"chest": 1 - f, "neck1": f})
    m.loft("trunk", rings, w)
    h = r.at["head"]
    sec = lambda z, top, bot, half, more=None: section(h[2] + z, h[1] + top, h[1] + bot, half, **(more or {}))
    m.loft("head", [sec(*q) for q in b.skull], [{"head": 0.5, "neck1": 0.5}] + ["head"] * (len(b.skull) - 1))
    m.loft("jaw", [sec(*q) for q in b.jaw], [{"jaw": 0.5, "head": 0.5}] + ["jaw"] * (len(b.jaw) - 1))
    if b.eye:
        for x in (-1, 1):
            eye(m, r, x, [h + V(q[0] * x, q[1], q[2]) for q in b.eye], at=b.eye_at, cols=b.eye_size[0], rows=b.eye_size[1], out=0.006)
    if len(b.tail) > 1:
        limb(m, "tail", [V(0, *t) for t in b.tail], [f"tail{i + 1}" for i in range(len(b.tail) - 1)], b.tail_wide, soft=0.2)
    if b.extra:
        b.extra(m, r)
    for leg in r.legs:
        n = leg.name
        k = b.hind_wide if leg.hind else b.fore_wide
        q = [r.at[f"{n}_{e}"] for e in ("upper", "lower", "foot", "toe")] + [r.tip[f"{n}_toe"]]
        limb(m, f"{n}_leg", q, [f"{n}_{e}" for e in ("upper", "lower", "foot", "toe")], [(0.0, k[0], k[0], k[0]), (0.5, k[0] * 0.95, k[0], k[0]), (1.0, k[1], k[1], k[1]), (2.0, k[2], k[2], k[2]), (3.0, k[3], k[3] * 0.7, k[3] * 0.8), (3.9, k[3] * 0.8, k[3] * 0.25, k[3] * 0.4)], sides=5, side=leg.side)
        # Toes, splayed.
        many, long, w = b.toes
        t = q[3] * V(1, 0, 1)
        ahead = unit((q[4] - q[3]) * V(1, 0, 1))
        for i in range(many):
            a = np.radians((i / (many - 1) * 2 - 1) * 48)
            d = V(ahead[0] * np.cos(a) + ahead[2] * np.sin(a), 0, ahead[2] * np.cos(a) - ahead[0] * np.sin(a))
            side = V(d[2], 0, -d[0]) * w
            o = t + d * k[3] * 0.4
            m.tuft("toe", [o - side + V(0, 0.004, 0), o + V(0, w * 1.7, 0), o + side + V(0, 0.004, 0), o - d * w + V(0, 0.004, 0)], o + d * long + V(0, 0.004, 0), f"{n}_toe")
    return m


# A lizard's walk: a fore foot and the hind across from it together, the trunk bending in an
# S so that each stride is longer than the legs.
FALLS = {"hl": 0.0, "fr": 0.08, "hr": 0.5, "fl": 0.58}


def clips(r, stride=0.42, seconds=0.62, run=(0.80, 0.30), bend=1.0, tail=1.0, high=0.0, rolls=172, lies=0.0, heavy=1.0, gape=1.0, attack=None, basks=True):
    out = []
    add = out.append
    tails = [n for n in r.names if n.startswith("tail")]

    def lash(a, size, late=0.7):
        return {f"{n}.yaw": size * tail * np.sin(a - late * (i + 1)) for i, n in enumerate(tails)}

    def alive(t, s=4.0, k=1.0):
        a = 2 * np.pi * t / s
        return {**lash(a, 5 * k), "chest.pitch": 1.4 * k * np.sin(a * 2), "neck1.pitch": 2.5 * k * np.sin(a * 2 - 0.5), "head.yaw": 5 * k * np.sin(a + 1)}

    add(Clip("idle", 4.0, True, [(0.0, {"lids": 0}), (1.5, {"lids": 0}), (1.58, {"lids": 1}), (1.72, {"lids": 0}), (3.2, {"lids": 0})], alive))
    add(Clip("look", 3.0, False, [(0.0, {"neck1.yaw": 0, "head.yaw": 0, "neck1.pitch": 0, "head.roll": 0}), (0.25, {"neck1.yaw": 22, "head.yaw": 24, "neck1.pitch": 12, "head.roll": 8}), (1.3, {"neck1.yaw": 22, "head.yaw": 24, "neck1.pitch": 12, "head.roll": 8}), (1.5, {"neck1.yaw": -20, "head.yaw": -26, "neck1.pitch": 8, "head.roll": -8}), (2.5, {"neck1.yaw": -20, "head.yaw": -26, "neck1.pitch": 8, "head.roll": -8}), (3.0, {"neck1.yaw": 0, "head.yaw": 0, "neck1.pitch": 0, "head.roll": 0})], alive))
    up = {"chest.pitch": 12, "chest.y": 0.03, "neck1.pitch": 16, "head.pitch": -12}
    add(Clip("alert", 2.4, True, [(0.0, up)], lambda t: alive(t, 2.4, 0.4)))
    add(Clip("warn", 2.0, True, [(0.0, pose(up, {"jaw": 34 * gape, "head.pitch": 2, "pelvis.y": 0.02}))], lambda t: {**alive(t, 2.0, 1.4), "jaw": 5 * np.sin(2 * np.pi * t * 1.5), **lash(2 * np.pi * t / 2.0 * 2, 16)}))
    add(Clip("eat", 2.0, True, [(0.0, {"chest.pitch": -5, "neck1.pitch": -20, "head.pitch": -8})], lambda t: {**alive(t, 2.0, 0.5), "jaw": gape * (7 + 7 * np.sin(2 * np.pi * t * 2.5)), "head.roll": 7 * np.sin(2 * np.pi * t * 0.5)}))
    flat = {"pelvis.y": -0.07 + high, "neck1.pitch": -8, "head.pitch": 4, "lids": 1, **{f"{n}.yaw": 13 * tail for n in tails}}
    add(Clip("sleep", 5.0, True, [(0.0, flat)], lambda t: {"chest.pitch": 1.2 * np.sin(2 * np.pi * t / 5)}))

    def gait(name, stride, seconds, duty, lift, k):
        def fn(t):
            p = t / seconds
            a = 2 * np.pi * p
            o = steps(p, FALLS, stride, duty, lift, heel=-18)
            s = 11 * bend * k
            o.update({"pelvis.yaw": s * np.sin(a + 0.9), "spine1.yaw": -s * np.sin(a + 0.9), "chest.yaw": -s * np.sin(a + 0.5), "neck1.yaw": s * 0.5 * np.sin(a + 0.4), "head.yaw": s * 0.5 * np.sin(a + 0.3), "pelvis.y": wave(p, 0.008, 0.2, 2, 0.01 * (k - 1)), "pelvis.roll": 3 * np.sin(a)})
            o.update(lash(a + 0.9, 13 * bend * k))
            return o

        add(Clip(name, seconds, True, [], fn, meta=stepping(FALLS, duty, stride)))

    gait("walk", stride, seconds, 0.64, 0.06, 1.0)
    gait("gallop", run[0], run[1], 0.44, 0.09, 1.35)
    places = {leg.name: r.at[leg.toe] / r.scale for leg in r.legs}
    for name, side in (("turn_l", 1), ("turn_r", -1)):
        def turning(t, side=side):
            o = steps(t / 0.7, FALLS, 0, 0.62, 0.05, turning=42 * side, places=places)
            o.update({"chest.yaw": 10 * side, "neck1.yaw": 10 * side, "head.yaw": 10 * side, "pelvis.yaw": -5 * side, **{f"{n}.yaw": 9 * side * tail for n in tails}})
            return o

        add(Clip(name, 0.7, True, [], turning, meta=stepping({}, 0, turn=0.73)))
    zero = {k: 0.0 for k in ("pelvis.x", "pelvis.y", "pelvis.z", "pelvis.pitch", "pelvis.roll", "chest.roll", "spine1.pitch", "chest.pitch", "chest.yaw", "chest.y", "neck1.pitch", "neck1.yaw", "head.pitch", "head.roll", "head.yaw", "jaw", "lids")}
    if attack:
        add(attack(zero, tails))
    w = heavy**0.5
    for name, x in (("flinch_r", 1), ("flinch_l", -1)):
        add(Clip(name, 0.36, False, [(0.0, zero), (0.05, pose(zero, {"pelvis.x": 0.05 * x / w, "pelvis.y": -0.03, "pelvis.roll": -10 * x / w, "chest.yaw": -12 * x / w, "neck1.yaw": 18 * x, "head.pitch": 12, "jaw": 20 * gape, "lids": 1})), (0.14, pose(zero, {"pelvis.x": 0.04 * x / w, "pelvis.y": -0.03, "pelvis.roll": -6 * x / w, "chest.yaw": 8 * x / w, "neck1.yaw": -14 * x, "head.pitch": -8, "jaw": 8 * gape})), (0.36, zero)], meta={"additive": True}))
    add(Clip("stagger", 1.2, True, [(0.0, {"pelvis.y": -0.05, "neck1.pitch": -12, "jaw": 10 * gape, "lids": 0.5})], lambda t: {"pelvis.roll": 8 * np.sin(2 * np.pi * t / 1.2), "chest.roll": 6 * np.sin(2 * np.pi * t / 1.2 - 0.5), "neck1.yaw": 18 * np.sin(2 * np.pi * t / 1.2 - 0.9), "head.roll": 14 * np.sin(2 * np.pi * t / 1.2 - 1.3), **lash(2 * np.pi * t / 1.2, 14)}))
    limp, held = {}, {}
    for i, leg in enumerate(r.legs):
        n = leg.name
        limp.update({f"{n}.free": 1, f"{n}.upper": -30 - 8 * (i % 2), f"{n}.lower": 26 + 9 * (i % 3), f"{n}.heel": -34, f"{n}.toe": -20})
        held.update({f"{n}.{q}": 0 for q in ("free", "upper", "lower", "heel", "toe")})
    for name, x in (("death_r", 1), ("death_l", -1)):
        end = pose(limp, {"all.roll": -rolls * x, "all.y": lies, "jaw": 16 * gape, "lids": 1, "neck1.pitch": 14, "head.roll": 10 * x, "pelvis.pitch": 0, **{f"{n}.yaw": 8 * x for n in tails}})
        zed = pose(held, {"all.roll": 0, "all.y": 0, "jaw": 0, "lids": 0, "neck1.pitch": 0, "head.roll": 0, "pelvis.pitch": 0, **{f"{n}.yaw": 0 for n in tails}})
        add(Clip(name, 1.0, False, [(0.0, zed), (0.12, pose({"all.roll": 14 * x, "all.y": 0.05, "jaw": 36 * gape, "neck1.pitch": 24, "pelvis.pitch": 10, "lids": 0.4, **{f"{n}.yaw": -22 * x for n in tails}}, {f"{leg.name}.free": 0.4 for leg in r.legs})), (0.44, pose(end, {"all.roll": -(rolls + 8) * x})), (0.56, pose(end, {"all.roll": -(rolls - 8) * x, "all.y": lies + 0.012})), (0.70, end), (1.0, end)], meta={"landed": 0.44}))
    return out


def bite(heavy=1.0, twist=60.0, reach=0.22):
    """Low and drawn back, jaws parting; then the whole head thrown forward and wrenched."""

    def make(zero, tails):
        coil = {"pelvis.z": 0.10, "pelvis.y": -0.05, "chest.pitch": 6, "neck1.pitch": 14, "head.pitch": 6, "jaw": 46, **{f"{n}.yaw": 14 for n in tails}}
        z = pose(zero, {f"{n}.yaw": 0 for n in tails})
        return Clip("bite", 1.2, False, [
            (0.0, z), (0.18, pose(coil, {"jaw": 20, "pelvis.z": 0.06})), (0.40, coil), (0.50, pose(coil, {"jaw": 52, "pelvis.z": 0.12})),
            (0.57, pose({"pelvis.z": -reach, "pelvis.y": 0.0, "chest.pitch": 3, "neck1.pitch": 0, "head.pitch": 2, "jaw": 44, **{f"{n}.yaw": -10 for n in tails}})), (0.61, {"pelvis.z": -reach * 1.1, "jaw": 0, "head.pitch": -4}),
            (0.70, {"head.roll": twist * 0.5, "chest.roll": twist * 0.12, "neck1.yaw": 16}), (0.80, {"head.roll": -twist * 0.4, "neck1.yaw": -14, "pelvis.z": -reach * 0.8}), (0.92, {"head.roll": 0, "chest.roll": 0, "neck1.yaw": 0, "pelvis.z": -reach * 0.5}), (1.2, z),
        ], meta={"strike": 0.54, "recover": 0.72})

    return make


def paint_ground(skin, k):
    """(places in the family's own measures, normals, parts, axes)."""
    t = skin.t
    return t.pos / k, t.normal, t.part, t.axis
