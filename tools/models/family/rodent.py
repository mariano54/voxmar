"""Small round beasts close to the ground: mice, squirrels, beavers, hedgehogs. The body is
an arch one unit long from nose to rump, on short legs, its hinds flat on their long feet."""

from dataclasses import dataclass, field

import numpy as np

from kit import actions
from kit.actions import Carriage, pose
from kit.anim import WALK, Clip, Gait, ease, gait_clip, wave
from kit.geom import Mesh, limb, section
from kit.rig import Rig
from kit.skin import Skin, clumps, fur, steps
from kit.xf import V

# From rump to shoulder: where, its top, its underside, half its width.
BODY = [(0.42, 0.38, 0.16, 0.075), (0.33, 0.50, 0.11, 0.160), (0.14, 0.545, 0.09, 0.195), (-0.06, 0.49, 0.09, 0.175), (-0.22, 0.43, 0.13, 0.140), (-0.32, 0.425, 0.19, 0.115)]


@dataclass
class Shape:
    size: float = 0.3
    body: list = field(default_factory=lambda: BODY)
    # Its head: how big, how long and how broad its snout is.
    head: float = 0.15
    snout: tuple = (0.17, 0.045)
    at: tuple = (0.33, -0.42)
    # Ears: how long, how wide; how round.
    ears: tuple = (0.12, 0.10)
    eye: float = 0.036
    leg: float = 0.034
    feet: float = 0.10
    # Its tail: each joint (how far, how thick, how wide, turned up from level), root first.
    tail: list = field(default_factory=list)
    extra: object = None


def skeleton(s: Shape):
    r = Rig()
    r.bone("root", None, V(0, 0, 0), V(0, 0.1, 0))
    r.bone("pelvis", "root", V(0, 0.34, 0.28))
    r.bone("spine1", "pelvis", V(0, 0.36, 0.13))
    r.bone("spine2", "spine1", V(0, 0.34, -0.03))
    r.bone("chest", "spine2", V(0, 0.30, -0.17))
    r.bone("neck1", "chest", V(0, 0.32, -0.29))
    c = V(0, *s.at)
    r.bone("head", "neck1", c)
    h = s.head
    r.bone("jaw", "head", c + V(0, -0.45, -0.45) * h, c + V(0, -0.5 * h, -h - s.snout[0] * 0.8))
    r.bone("lids", "head", c)
    for n, x in (("l", -1), ("r", 1)):
        r.bone(f"ear_{n}", "head", c + V(x * 0.62, 0.72, 0.15) * h, c + V(x * 0.8, 0.72, 0.2) * h + V(0, s.ears[0], 0))
    p, parent = V(0, 0.27, 0.40), "pelvis"
    for i, (far, _, _, up) in enumerate(s.tail):
        q = p + V(0, np.sin(np.radians(up)), np.cos(np.radians(up))) * far
        r.bone(f"tail{i + 1}", parent, p, q if i == len(s.tail) - 1 else None)
        p, parent = q, f"tail{i + 1}"
    for n, left in (("fl", True), ("fr", False)):
        r.leg(n, False, left, [(0.27, -0.22), (0.16, -0.16), (0.065, -0.215), (0.022, -0.24), (0.008, -0.24 - s.feet * 0.7)], -0.115 if left else 0.115, parent="chest")
    for n, left in (("hl", True), ("hr", False)):
        r.leg(n, True, left, [(0.29, 0.26), (0.17, 0.12), (0.075, 0.30), (0.022, 0.30 - s.feet), (0.008, 0.30 - s.feet * 2.0)], -0.135 if left else 0.135, parent="pelvis")
    r.lids = 0.10
    return r


def body(r, s: Shape):
    m = Mesh()
    rings = [section(z, a, b, w, flat=0.42, base=0.5, up=0.62, low=0.28, tuck=0.95) for z, a, b, w in s.body]
    c, h = r.at["head"], s.head
    H = lambda y, z, hh, hw, **k: section(c[2] + z * h, c[1] + (y + hh) * h, c[1] + (y - hh) * h, hw * h, **{**dict(flat=0.45, base=0.5, up=0.62, low=0.32, tuck=0.95), **k})
    rings.append(H(-0.02, 0.62, 0.86, 0.80))
    m.loft("trunk", rings, [{"pelvis": 1}, {"pelvis": 1}, {"pelvis": 0.3, "spine1": 0.7}, {"spine2": 0.8, "spine1": 0.2}, {"chest": 1}, {"chest": 0.5, "neck1": 0.5}, {"head": 0.7, "neck1": 0.3}])
    long, thin = s.snout[0] / h, s.snout[1] / h
    m.loft("head", [H(0.0, 0.70, 0.70, 0.66), H(0.02, 0.25, 0.94, 0.90), H(0.0, -0.30, 0.90, 0.88), H(-0.12, -0.80, 0.62, 0.62), H(-0.24, -0.80 - long * 0.6, thin * 1.45 + 0.1, thin * 1.4 + 0.05), H(-0.28, -0.80 - long, thin, thin)], ["head"] * 6)
    e = c + V(0, -0.24 * h, (-0.80 - long) * h)
    k = s.snout[1] * 0.55
    m.tuft("nose", [e + V(-k, 0, 0.01), e + V(0, k, 0.015), e + V(k, 0, 0.01), e + V(0, -k, 0.01)], e + V(0, 0, -k * 0.9), "head")
    m.loft("jaw", [H(-0.72, -0.50, 0.20, 0.44), H(-0.52, -0.80 - long * 0.62, 0.13, thin * 0.8), H(-0.44, -0.80 - long * 0.84, 0.05, thin * 0.4)], [{"jaw": 0.7, "head": 0.3}, "jaw", "jaw"])
    m.lid_at = c
    k = s.eye
    for n, x in (("eye_l", -1), ("eye_r", 1)):
        y, z = c[1] + 0.22 * h, c[2] - 0.42 * h
        q = [V(x * 0.85 * h, y + a, z + b) for a, b in ((k, k), (k, -k), (-k, -k), (-k, k))]
        m.eye(n, "head", "head", q if x > 0 else [q[1], q[0], q[3], q[2]], (-x, -0.15, 0.35), 2, 2, off=0.006, lid="lids")
    for n, x in (("l", -1), ("r", 1)):
        ear(m, r.at[f"ear_{n}"], x, s.ears, f"ear_{n}", n)
    if s.tail:
        names = [f"tail{i + 1}" for i in range(len(s.tail))]
        pts = [r.at[n] for n in names] + [r.end(names[-1])]
        n = len(names)
        secs = [(0.0 if i == 0 else float(i), w, t, t) for i, (_, t, w, _) in enumerate(s.tail)]
        secs.append((n - 0.02, s.tail[-1][2] * 0.35, s.tail[-1][1] * 0.35, s.tail[-1][1] * 0.35))
        limb(m, "tail", pts, names, secs)
    for x in (-1, 1):
        side = "l" if x < 0 else "r"
        leg(m, r, s, f"f{side}", False)
        leg(m, r, s, f"h{side}", True)
    if s.extra:
        s.extra(m, r, s)
    return m


def ear(m, o, x, size, bone, n):
    """A round leaf of an ear, cupped forward."""
    long, wide = size
    if long <= 0:
        return
    ring = [(-0.38, -0.05), (-0.50, 0.45), (-0.25, 0.92), (0.25, 1.0), (0.55, 0.55), (0.42, -0.05)]
    pts = [o + V(x * a * wide + x * b * long * 0.25, b * long, -0.01 - 0.10 * wide * (1 - abs(a) * 2)) for a, b in ring]
    mid = o + V(x * long * 0.1, long * 0.42, wide * 0.22)
    for part, off, sign in ((f"earin_{n}", 0.0, -1), (f"ear_{n}", 0.016, 1)):
        ids = [m.vert(p + V(0, 0, off), bone) for p in pts]
        c = m.vert(mid + V(0, 0, off), bone)
        for i in range(len(ids)):
            t = (ids[i], ids[(i + 1) % len(ids)], c)
            A, B, C = (m.verts[q] for q in t)
            if np.cross(B - A, C - A)[2] * sign < 0:
                t = (t[1], t[0], t[2])
            m.tri(*t, part, "z+" if sign > 0 else "z-")


def leg(m, r, s, n, hind):
    p = [r.at[f"{n}_{b}"] for b in ("upper", "lower", "foot", "toe")] + [r.end(f"{n}_toe")]
    k = s.leg
    if hind:
        limb(m, "leg", p[:3], [f"{n}_upper", f"{n}_lower"], [(0.0, 0.055, 0.10, 0.10), (0.5, 0.062, 0.105, 0.115), (1.05, k * 1.2, k * 1.7, k * 1.8), (1.95, k, k, k)])
    else:
        limb(m, "leg", p[:3], [f"{n}_upper", f"{n}_lower"], [(0.0, 0.045, 0.060, 0.060), (0.9, k * 1.15, k * 1.4, k * 1.4), (1.95, k * 0.9, k * 0.9, k * 0.9)])
    x = p[3][0]
    a, b, c = p[2][2] + 0.02, p[3][2], p[4][2]
    m.loft("foot", [section(a, 0.080 if not hind else 0.075, 0.0, k * 0.95, x=x), section(b, 0.050, 0.0, k * 1.2, x=x), section(c, 0.022, 0.0, k * 1.25, x=x, flat=0.8, base=0.95)], [f"{n}_foot", {f"{n}_foot": 0.4, f"{n}_toe": 0.6}, f"{n}_toe"])


# --- Clips --------------------------------------------------------------------------------

K = 0.36
PAIR = {"hl": 0.0, "hr": 0.04, "fr": 0.48, "fl": 0.56}
LIES = pose(y=-0.24, chest__pitch=-10, neck__pitch=-20, neck__yaw=24, head__pitch=-20, head__yaw=52, lids=1, ears=30, arch=26, pelvis__pitch=8, tail__sway=-60, tail__yaw=-30, fl__heel=50, fr__heel=50, fl__z=0.10, fr__z=0.10, hl__z=-0.05, hr__z=-0.05)


def clips(s: Shape, weight=0.35, tail=0.6, sits=True, run=(4.0, 0.26), walk=(1.05, 0.46), hops=False, tense=None):
    up = pose(pelvis__pitch=30, chest__pitch=50, neck__pitch=-20, head__pitch=0, y=0.10, z=0.10, fl__free=1, fr__free=1, fl__upper=6, fr__upper=10, fl__lower=52, fr__lower=48, fl__heel=-50, fr__heel=-50, tail__lift=-20)
    c = Carriage(neck=0, head=-4, k=K, weight=weight, lies=LIES, lying=0.42, middle=0.70, tail=tail, turns=0.9, tears=0.3, chews=0.4, ears=0.8, feet={"fl.z": -0.05, "fr.z": 0.05}, graze=pose(neck__pitch=-24, head__pitch=-26, chest__pitch=-8, y=-0.04, ears=10, fl__z=-0.10, fr__z=-0.02), listens=up if sits else pose(neck__pitch=14, head__pitch=10, chest__pitch=6, y=0.02, ears=-10))
    out = [x for x in actions.rest(c) if x.name not in ("eat",)]

    def nibble(t):
        a = 2 * np.pi * t
        return {"jaw": 5 + 5 * np.sin(a * 6.25), "head.pitch": 2.5 * np.sin(a * 6.25), "head.yaw": 6 * np.sin(a / 3.2), "fl.upper": 3 * np.sin(a * 3.125), "fr.upper": 3 * np.sin(a * 3.125 + 1), "tail.sway": 6 * np.sin(a / 1.6)}

    # Up on its haunches, what it eats held in both paws.
    held = pose(up, neck__pitch=-34, head__pitch=-22, fl__upper=22, fr__upper=22, fl__lower=74, fr__lower=74, fl__spread=-12, fr__spread=-12) if sits else pose(c.stand, c.graze)
    out.append(Clip("eat", 3.2, True, [(0.0, held)], nibble))

    def washing(t):
        on = ease(t / 0.35) * ease((2.4 - t) / 0.35)
        a = 2 * np.pi * t * 3.0
        o = {"head.pitch": on * (-16 + 10 * np.sin(a)), "neck.pitch": on * (-12 + 6 * np.sin(a + 0.5)), "ears": on * (16 + 14 * np.sin(a - 0.4)), "lids": 1.0 if on > 0.6 else 0.0}
        for f, k in (("fl", 0.0), ("fr", 0.5)):
            o.update({f"{f}.upper": on * (24 + 20 * np.sin(a + k)), f"{f}.lower": on * (30 + 16 * np.sin(a + k)), f"{f}.spread": on * -14})
        return o

    if sits:
        none = {k: 0.0 for k in up}
        out.append(Clip("paw", 2.4, False, [(0.0, none), (0.35, up), (2.05, up), (2.4, none)], washing, dict(c.stand)))

    def bound(name, stride, seconds, duty, k):
        gait = Gait(stride=stride, seconds=seconds, falls=PAIR, duty=duty, lift=(0.16 * k, 0.16 * k), mid=(-0.02, -0.06), narrow=0.0, land=(24, 10), push=(-40, -46), fold=(-70, -40))
        return gait_clip(name, gait, lambda p: {
            "y": wave(p, 0.10 * k, 0.34) + wave(p, 0.03 * k, 0.86), "pelvis.pitch": wave(p, 20 * k, 0.95), "chest.pitch": wave(p, 14 * k, 0.26), "arch": wave(p, 26 * k, 0.92, 1, 10 * k), "neck.pitch": wave(p, 8 * k, 0.8), "head.pitch": wave(p, 5 * k, 0.4, 1, -4), "ears": wave(p, 10, 0.5, 1, 14), "tail.lift": wave(p, 14 * k * tail, 0.55, 1, 10), "tail.curl": wave(p, 9 * k * tail, 0.7),
        })

    if hops:
        out.append(bound("walk", walk[0], walk[1], (0.42, 0.52), 0.55))
    else:
        out.append(actions.walk(c, stride=walk[0], seconds=walk[1], duty=0.60, swing=1.6, nod=1.5, neck=-2, lift=(0.10, 0.09), narrow=0.03, mid=(0.0, -0.02)))
    out.append(bound("gallop", run[0], run[1], (0.20, 0.24), 1.0))
    if tense:
        out.append(tense(c))
    return [actions.sized(x, c.k) for x in out]


def paint(skin, k, slot, shade=1.0, rough=0.07):
    t = skin.t
    n, axis = t.normal, t.axis
    flow = np.tile(V(0, -0.2, 0.98), (len(n), 1))
    across = np.tile(V(1, 0, 0), (len(n), 1))
    x = np.char.startswith(axis, "x")
    across[x] = V(0, 0.98, 0.2)
    skin.paint(slot, steps(shade * (1.0 + 0.10 * n[:, 1] + rough * fur(t.pos, flow, across, 5, 2.0, 0.5) + 0.08 * clumps(t.pos, 3, 4))))


def eyes(skin, black, glint, around):
    k = {"k": (black, 1.0), "g": (glint, 1.0), "c": (around, 0.85)}
    skin.paint_decal("eye_r", ["kg", "kk"], k)
    skin.paint_decal("eye_l", ["gk", "kk"], k)
    for lid in ("lid_l", "lid_r"):
        skin.paint_decal(lid, ["cc", "cc"], k)
