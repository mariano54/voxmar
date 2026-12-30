"""Dogs and their kin: the skeleton, body and clips wolves and foxes share.

Sizes are blocks. A species gives its own `Shape`; everything else follows from it."""

from dataclasses import dataclass

import numpy as np

from kit import actions
from kit.actions import Carriage, pose
from kit.anim import WALK, Clip, Gait, gait_clip, wave
from kit.geom import Mesh, limb, section
from kit.rig import Rig
from kit.xf import V


@dataclass
class Shape:
    """A wolf's proportions, bent."""

    # Shares of a wolf's: how long its legs are, how thick its body, ruff and tail, how long
    # and deep its muzzle, how big its head and ears.
    legs: float = 1.0
    girth: float = 1.0
    ruff: float = 1.0
    tail: float = 1.0
    tail_long: float = 1.0
    muzzle: float = 1.0
    snout: float = 1.0
    head: float = 1.1
    ears: float = 1.0
    bone: float = 1.1
    # How broad its skull is, and how heavy its shoulders and thighs.
    broad: float = 1.0
    haunch: float = 1.0


def skeleton(s: Shape):
    r = Rig()
    # Everything above the legs rides at the height they leave it.
    up = (s.legs - 1.0) * 0.5
    y = lambda v: v + up
    r.bone("root", None, V(0, 0, 0), V(0, 0.1, 0))
    r.bone("pelvis", "root", V(0, y(0.69), 0.33))
    r.bone("spine1", "pelvis", V(0, y(0.70), 0.15))
    r.bone("spine2", "spine1", V(0, y(0.70), -0.03))
    r.bone("chest", "spine2", V(0, y(0.69), -0.19))
    r.bone("neck1", "chest", V(0, y(0.745), -0.36))
    r.bone("neck2", "neck1", V(0, y(0.835), -0.455))
    r.bone("head", "neck2", V(0, y(0.925), -0.53))
    h = s.head
    at = lambda x, yy, z: V(x * h, y(0.925) + yy * h, -0.53 + z * h)
    r.bone("jaw", "head", at(0, -0.075, -0.075), at(0, -0.09, -0.3))
    r.bone("lids", "head", at(0, 0.03, -0.02))
    for side, x in (("l", -1), ("r", 1)):
        r.bone(f"ear_{side}", "head", at(x * 0.085, 0.10, -0.02), at(x * 0.11, 0.24 * s.ears, 0.0))
    t = s.tail_long
    r.bone("tail1", "pelvis", V(0, y(0.745), 0.43))
    r.bone("tail2", "tail1", V(0, y(0.69), 0.43 + 0.09 * t))
    r.bone("tail3", "tail2", V(0, y(0.69) - 0.10 * t, 0.43 + 0.17 * t))
    r.bone("tail4", "tail3", V(0, y(0.69) - 0.20 * t, 0.43 + 0.235 * t), V(0, y(0.69) - 0.31 * t, 0.43 + 0.28 * t))
    k = s.legs
    for name, left in (("fl", True), ("fr", False)):
        r.leg(name, False, left, [(y(0.66), -0.265), (0.435 * k, -0.165), (0.195 * k, -0.205), (0.05, -0.235), (0.02, -0.31)], -0.105 if left else 0.105, scapula=(y(0.80), -0.20), parent="chest")
    for name, left in (("hl", True), ("hr", False)):
        r.leg(name, True, left, [(y(0.68), 0.31), (0.47 * k, 0.215), (0.245 * k, 0.405), (0.05, 0.355), (0.02, 0.28)], -0.105 if left else 0.105, parent="pelvis")
    r.lids = 0.155
    return r


def body(r: Rig, s: Shape, ear=1.0):
    m = Mesh()
    g = s.girth
    up = (s.legs - 1.0) * 0.5
    sec = lambda z, top, bot, half, **k: section(z, top + up, bot + up, half * g, **k)
    # The trunk: rump, hips, a tucked waist, a deep chest, and the neck up to the skull.
    rings = [
        sec(0.465, 0.755, 0.60, 0.06),
        sec(0.40, 0.795, 0.535, 0.115, tuck=0.7),
        sec(0.27, 0.812, 0.52, 0.135, tuck=0.72),
        sec(0.10, 0.80, 0.535, 0.120, tuck=0.75),
        sec(-0.06, 0.805, 0.47, 0.145, tuck=0.8),
        sec(-0.20, 0.835, 0.415, 0.165, tuck=0.8),
        sec(-0.33, 0.865, 0.44, 0.155, tuck=0.75),
        sec(-0.42, 0.93, 0.57, 0.125, pitch=22),
        sec(-0.49, 0.995, 0.71, 0.105, pitch=38),
        sec(-0.55, 1.02, 0.82, 0.09, pitch=30),
    ]
    w = [
        {"pelvis": 1}, {"pelvis": 1}, {"pelvis": 0.85, "spine1": 0.15}, {"spine1": 0.8, "spine2": 0.2}, {"spine2": 0.75, "chest": 0.25},
        {"chest": 1}, {"chest": 0.85, "neck1": 0.15}, {"neck1": 0.8, "chest": 0.2}, {"neck2": 0.75, "neck1": 0.25}, {"head": 0.5, "neck2": 0.5},
    ]
    m.loft("trunk", rings, w)
    ruff(m, s, up)
    skull(m, r, s)
    ears(m, r, s, ear)
    tail(m, r, s)
    face, vert = len(m.faces), len(m.verts)
    foreleg(m, r, s)
    hindleg(m, r, s)
    m.mirror(face, vert)
    return m


def ruff(m, s, up):
    """The mane: a collar of long fur over the neck and shoulders, its back edge in points."""
    k = s.ruff
    if k <= 0:
        return

    def ring(z, top, bot, half, pitch, full=1.0):
        # A heavier mane is wider, stands higher and hangs lower: most of all in its middle,
        # while its edges lie close, on the cheeks before and the shoulders behind.
        by = (k - 1) * full
        return section(z, top + up + by * 0.07, bot + up - by * 0.17, half * (1 + by), flat=0.5, base=0.45, up=0.7, low=0.28, tuck=0.86, pitch=pitch)

    front = ring(-0.535, 1.035, 0.775, 0.125, 32, 0.35)
    mid = ring(-0.445, 0.985, 0.60, 0.180, 24)
    wide = ring(-0.335, 0.925, 0.475, 0.200, 12, 0.85)
    # The points: each corner's lock reaches back and down, the places between cut in.
    back = ring(-0.205, 0.850, 0.43, 0.172 * max(s.girth, 1.0) if k > 1 else 0.180, 4, 0.0 if k > 1 else 1.0)
    notch = ring(-0.285, 0.868, 0.47, 0.170, 6, 0.5)
    n = 8
    ids = m.loft("ruff", [front, mid, wide], [{"neck2": 0.6, "head": 0.4}, {"neck1": 0.7, "neck2": 0.3}, {"chest": 0.7, "neck1": 0.3}], caps=(True, False))
    edge = ids[-1]
    droop = np.array([0.0, -0.02, -0.045, -0.035, -0.035, -0.045, -0.02, 0.0])
    tips = [m.vert(back[i] + V(0, droop[i], 0.02 if i in (0, 7) else 0), {"chest": 1.0}) for i in range(n)]
    cuts = [m.vert((notch[i] + notch[(i + 1) % n]) / 2 * V(0.93, 1, 1), {"chest": 1.0}) for i in range(n)]
    first = len(m.faces)
    for i in range(n):
        j = (i + 1) % n
        m.tri(edge[i], cuts[i], tips[i], "ruff")
        m.tri(edge[i], edge[j], cuts[i], "ruff")
        m.tri(edge[j], tips[j], cuts[i], "ruff")
    middle = V(0, 0.68 + up, -0.27)
    _face_out(m, first, middle)


def _face_out(m, first, middle):
    for i in range(first, len(m.faces)):
        (a, b, c), p, ax = m.faces[i]
        A, B, C = m.verts[a], m.verts[b], m.verts[c]
        if np.dot(np.cross(B - A, C - A), (A + B + C) / 3 - middle) < 0:
            m.faces[i] = ((a, c, b), p, ax)


def skull(m, r, s):
    c, h = r.at["head"], s.head
    mz, sn = s.muzzle, s.snout
    P = lambda x, y, z: c + V(x, y, z) * h
    sec = lambda z, top, bot, half, **k: np.array([P(x, y, 0) + V(0, 0, z * h) for x, y, _ in section(0, top, bot, half, **k)])
    # Back of the skull, cheeks, brow, stop, muzzle, nose.
    n = lambda z: -0.17 + (z + 0.17) * mz
    w = s.broad
    rings = [
        sec(0.055, 0.085, -0.10, 0.085 * w),
        sec(0.0, 0.118, -0.115, 0.138 * w, up=0.66, low=0.34, tuck=0.9),
        sec(-0.075, 0.125, -0.108, 0.146 * w, flat=0.5, up=0.62, low=0.36, tuck=0.92),
        sec(-0.112, 0.112, -0.085, 0.127 * w, flat=0.62, up=0.64, low=0.29, tuck=0.95),
        sec(-0.178, 0.040, -0.060, 0.066 * sn, flat=0.62, base=0.8, up=0.72, low=0.2, tuck=1.0),
        sec(n(-0.28), 0.028, -0.055, 0.058 * sn, flat=0.62, base=0.85, up=0.66, low=0.2, tuck=1.0),
        sec(n(-0.352), 0.016, -0.050, 0.046 * sn, flat=0.7, base=0.85, up=0.7, low=0.2, tuck=1.0),
    ]
    m.loft("head", rings, ["head"] * len(rings))
    # The nose, a pad proud of the muzzle's end.
    z = n(-0.352)
    a = [sec(z + 0.022, 0.026, -0.012, 0.030 * sn, flat=0.8, base=0.7), sec(z - 0.020, 0.020, -0.014, 0.026 * sn, flat=0.75, base=0.55)]
    m.loft("nose", a, ["head", "head"])
    # The jaw hangs from its own joint, the mouth's red between it and the muzzle.
    jaw = [
        sec(-0.055, -0.060, -0.118, 0.085, flat=0.9, base=0.7, up=0.8),
        sec(-0.165, -0.056, -0.106, 0.060 * sn, flat=0.9, base=0.65, up=0.8),
        sec(n(-0.275), -0.053, -0.092, 0.046 * sn, flat=0.9, base=0.65, up=0.8),
        sec(n(-0.330), -0.050, -0.080, 0.034 * sn, flat=0.9, base=0.6, up=0.8),
    ]
    m.loft("jaw", jaw, [{"jaw": 0.6, "head": 0.4}, "jaw", "jaw", "jaw"])
    inside = lambda y, z0, z1, w0, w1: [P(-w0, y, z0), P(w0, y, z0), P(w1, y, z1), P(-w1, y, z1)]
    # Teeth: two long ones above and two below, small ones behind.
    for x in (-1, 1):
        for zz, long, w in ((-0.322, 0.040, 0.011), (-0.285, 0.018, 0.009), (-0.25, 0.018, 0.010)):
            zc = n(zz)
            b = [P(x * 0.040 * sn + i * w, -0.050, zc + j * w) for i, j in ((-1, -1), (1, -1), (1, 1), (-1, 1))]
            m.tuft("teeth", b, P(x * 0.041 * sn, -0.050 - long, zc + 0.004), "head")
        zc = n(-0.305)
        b = [P(x * 0.031 * sn + i * 0.009, -0.055, zc + j * 0.009) for i, j in ((-1, -1), (1, -1), (1, 1), (-1, 1))]
        m.tuft("teeth", b, P(x * 0.031 * sn, -0.026, zc), "jaw")
    # Cheek ruffs: a pointed lock each side, back and down from the cheek.
    for x in (-1, 1):
        for y0, y1, tz, ty, out in ((0.05, -0.04, 0.10, -0.03, 0.180), (-0.03, -0.105, 0.085, -0.125, 0.155)):
            base = [P(x * 0.140 * w, y0, -0.045), P(x * 0.128 * w, (y0 + y1) / 2, -0.105), P(x * 0.128 * w, y1, -0.05), P(x * 0.115 * w, (y0 + y1) / 2, 0.02)]
            m.tuft("cheek", base, P(x * out * w * float(np.clip(s.ruff, 0.8, 1.22)), ty, tz), "head")
    eyes(m, r, s)


def ears(m, r, s, wide=1.0):
    h, e = s.head, s.ears
    for side, x in (("l", -1), ("r", 1)):
        o = r.at[f"ear_{side}"]
        P = lambda a, b, c: o + V(a * x * wide, b, c) * h
        w = f"ear_{side}"
        # Base: front inner, front outer, back; and a fold low on the outside.
        a, b, c = P(-0.048, -0.015, -0.030), P(0.050, -0.040, -0.020), P(0.012, -0.030, 0.050)
        tip = P(0.022, 0.135 * e, 0.004)
        out = P(0.060, 0.045 * e, 0.0)
        ids = [m.vert(q, w) for q in (a, b, c, tip, out)]
        first = len(m.faces)
        A, B_, C, T, O = ids
        m.tri(A, B_, O, f"earin_{side}", "z-")
        m.tri(A, O, T, f"earin_{side}", "z-")
        m.tri(B_, C, O, f"ear_{side}")
        m.tri(O, C, T, f"ear_{side}")
        m.tri(C, A, T, f"ear_{side}")
        _face_out(m, first, (m.verts[A] + m.verts[B_] + m.verts[C] + m.verts[T]) / 4)


def eyes(m, r, s):
    """An eye each side, on the plane between brow and muzzle, and a lid that slides out
    over it (the `lids` bone grows)."""
    c, h = r.at["head"], s.head
    P = lambda x, y, z: c + V(x, y, z) * h
    for name, x in (("eye_l", -1), ("eye_r", 1)):
        # The plane itself, from the brow's corner in to the muzzle's root.
        w = s.broad
        a, b = P(x * 0.127 * w, 0.042, -0.112), P(x * 0.066 * s.snout, 0.012, -0.178)
        d, e = P(x * 0.121 * w, -0.028, -0.112), P(x * 0.066 * s.snout, -0.040, -0.178)
        n = np.cross(b - a, d - a) * -x
        n = n / np.linalg.norm(n)
        at = lambda u, v: (a * (1 - u) + b * u) * (1 - v) + (d * (1 - u) + e * u) * v
        outer_top, inner_top, inner_bot, outer_bot = (at(u, v) + n * 0.004 for u, v in ((0.0, -0.10), (0.92, -0.02), (0.92, 0.70), (0.0, 0.62)))
        # Clockwise as seen from in front: its right eye is at the viewer's left.
        corners = [outer_top, inner_top, inner_bot, outer_bot] if x > 0 else [inner_top, outer_top, outer_bot, inner_bot]
        m.decal(name, corners, 3, 2, "head")
        o = r.at["lids"]
        m.decal(name.replace("eye", "lid"), [o + (q - o) * 0.88 for q in corners], 3, 2, "lids")


def tail(m, r, s):
    pts = [r.at["tail1"], r.at["tail2"], r.at["tail3"], r.at["tail4"], r.tip["tail4"]]
    t = s.tail
    secs = [
        (-0.0, 0.042, 0.045, 0.045), (0.55, 0.056 * t, 0.058 * t, 0.056 * t), (1.4, 0.076 * t, 0.074 * t, 0.080 * t), (2.4, 0.086 * t, 0.078 * t, 0.090 * t),
        (3.25, 0.066 * t, 0.060 * t, 0.066 * t), (3.98, 0.012, 0.012, 0.012),
    ]
    limb(m, "tail", pts, ["tail1", "tail2", "tail3", "tail4"], secs)


def foreleg(m, r, s):
    b, h = s.bone, s.haunch
    p = [r.at["fr_scapula"], r.at["fr_upper"], r.at["fr_lower"], r.at["fr_foot"], r.at["fr_toe"]]
    out = V(0.028, 0, 0)
    p = [p[0] + V(0.045, -0.02, 0), p[1] + V(0.018, 0, 0)] + p[2:]
    bones = ["fr_scapula", "fr_upper", "fr_lower", "fr_foot"]
    secs = [
        (0.15, 0.035 * h, 0.070 * h, 0.055 * h), (0.75, 0.050 * h, 0.100 * h, 0.090 * h), (1.35, 0.052 * b * h, 0.088 * h, 0.085 * h), (1.85, 0.046 * b * h**0.7, 0.062 * h**0.7, 0.066 * h**0.7), (2.12, 0.041 * b, 0.048, 0.050),
        (2.85, 0.034 * b, 0.034, 0.036), (3.1, 0.036 * b, 0.037, 0.038), (3.85, 0.036 * b, 0.034, 0.036),
    ]
    limb(m, "fr_leg", p, bones, secs)
    paw(m, r, "fr", b)


def hindleg(m, r, s):
    b, h = s.bone, s.haunch
    p = [r.at["hr_upper"] + V(0.012, 0.055, 0.02), r.at["hr_lower"] + V(0.008, 0, 0), r.at["hr_foot"], r.at["hr_toe"]]
    bones = ["hr_upper", "hr_lower", "hr_foot"]
    secs = [
        (0.0, 0.034 * h, 0.085 * h, 0.085 * h), (0.38, 0.055 * h, 0.115 * h, 0.125 * h), (0.85, 0.050 * b * h, 0.075 * h, 0.110 * h), (1.18, 0.043 * b * h**0.7, 0.056 * h**0.7, 0.075 * h**0.7), (1.7, 0.034 * b, 0.036, 0.046),
        (2.0, 0.033 * b, 0.034, 0.044), (2.3, 0.031 * b, 0.030, 0.034), (2.88, 0.034 * b, 0.032, 0.034),
    ]
    limb(m, "hr_leg", p, bones, secs)
    paw(m, r, "hr", b)


def paw(m, r, leg, b):
    """A wedge: a heel, a tall knuckle and toes sloping to the ground."""
    t = r.at[f"{leg}_toe"]
    z = t[2]
    w = 0.049 * b
    sec = lambda dz, top, half: section(z + dz, top, 0.0, half, flat=0.6, base=0.92, up=0.55, low=0.2, tuck=1.0, x=t[0])
    rings = [sec(0.050, 0.058, w * 0.72), sec(0.010, 0.088, w * 0.95), sec(-0.045, 0.074, w * 1.06), sec(-0.088, 0.036, w * 0.85)]
    foot, toe = f"{leg}_foot", f"{leg}_toe"
    m.loft(f"{leg}_paw", rings, [{foot: 0.5, toe: 0.5}, {foot: 0.35, toe: 0.65}, toe, toe])


# --- Clips --------------------------------------------------------------------------------

# Asleep on its side a little, nose by its tail.
LIES = pose(
    y=-0.415, chest__pitch=1, pelvis__roll=-14, chest__roll=-8, neck__pitch=-84, neck__yaw=30, head__pitch=-12, head__yaw=58, head__roll=-10, lids=1, ears=30,
    tail__lift=-26, tail__yaw=-38, tail__sway=-55, tail__curl=16, arch=16,
)
for f, x, z in (("fl", 0.02, -0.17), ("fr", 0.0, -0.10)):
    LIES.update({f"{f}.x": x, f"{f}.z": z, f"{f}.heel": 84, f"{f}.toe": 0, f"{f}.y": -0.012, f"{f}.blade": 6})
for f, x, z in (("hl", -0.05, -0.17), ("hr", 0.05, -0.20)):
    LIES.update({f"{f}.x": x, f"{f}.z": z, f"{f}.heel": 82, f"{f}.toe": 0, f"{f}.y": -0.012})


def clips(s: Shape, neck=-14.0):
    """Everything a wolf does, its neck held at `neck`."""
    c = Carriage(neck=neck, k=s.legs, lies=LIES)
    STAND = c.stand
    out = actions.rest(c)
    add = out.append

    # A howl: down, then up, throat stretched, held and let fall.
    howl = [
        (0.0, pose(neck__pitch=0, head__pitch=0, chest__pitch=0, jaw=0, ears=0, y=0, lids=0, tail__lift=0)),
        (0.45, pose(neck__pitch=-16, head__pitch=-14, chest__pitch=-3, jaw=0, ears=14, y=-0.02, lids=0)),
        (1.05, pose(neck__pitch=34, head__pitch=52, chest__pitch=7, jaw=16, ears=48, y=0.005, lids=1, tail__lift=-6)),
        (1.9, pose(neck__pitch=40, head__pitch=60, chest__pitch=8, jaw=22, ears=52, y=0.01, lids=1)),
        (2.9, pose(neck__pitch=38, head__pitch=57, chest__pitch=8, jaw=19, ears=50, y=0.005, lids=1)),
        (3.3, pose(neck__pitch=26, head__pitch=34, chest__pitch=4, jaw=6, ears=26, lids=0.6)),
        (3.9, pose(neck__pitch=0, head__pitch=0, chest__pitch=0, jaw=0, ears=0, y=0, lids=0, tail__lift=0)),
    ]
    add(Clip("howl", 3.9, False, howl, None, dict(STAND)))

    # Warning off: head low and thrust out, hackles up, teeth, a growl through the ribs.
    warn = pose(STAND, neck__pitch=-46, head__pitch=2, chest__pitch=-5, y=-0.065, z=0.02, jaw=13, ears=46, ears__out=10, tail__lift=16, arch=9, fl__z=-0.07, fr__z=-0.02, hl__z=0.05, hr__z=0.0)

    def growl(t):
        q = np.sin(2 * np.pi * 15 * t)
        a = 2 * np.pi * t / 2.0
        return {"y": 0.0025 * q + 0.004 * np.sin(a), "jaw": 1.6 * q + 2 * np.sin(a), "head.yaw": 5 * np.sin(a), "head.roll": 3 * np.sin(a + 0.8), "x": 0.012 * np.sin(a), "tail.sway": 6 * np.sin(2 * a)}

    add(Clip("warn", 2.0, True, [(0.0, warn)], growl))

    add(actions.walk(c))
    stalk = Gait(stride=0.80, seconds=1.25, falls=WALK, duty=(0.70, 0.70), lift=(0.070, 0.060), mid=(-0.01, 0.0), blade=46, narrow=0.03, land=(24, 20), fold=(-54, -30))

    def stalking(p):
        return {
            "y": wave(p, 0.005, 0.1, 2, -0.115), "chest.pitch": wave(p, 0.8, 0.1, 2, -4), "pelvis.roll": wave(p, 3.4, 0.80), "chest.roll": wave(p, 3.6, 0.06), "pelvis.yaw": wave(p, 4.5, 0.98), "chest.yaw": wave(p, 3.4, 0.72),
            "neck.pitch": wave(p, 1.4, 0.2, 2, -44), "head.pitch": wave(p, 0.8, 0.3, 2, 1), "ears": wave(p, 2, 0.1, 1, -6), "jaw": 3, "tail.lift": 2, "tail.sway": wave(p, 9, 0.3), "arch": 5,
        }

    add(gait_clip("stalk", stalk, stalking))

    add(actions.trot(c))
    add(actions.gallop(c))

    # --- Fighting ---
    # A bite: back onto its haunches, jaws open (the tell), then out along its whole length,
    # the jaws shut as it lands (`strike`), a wrench of the head, and down onto its forefeet
    # to gather itself (`recover`).
    stand = pose(STAND, z=0, y=0, chest__pitch=0, pelvis__pitch=0, jaw=0, ears=0, arch=0, tail__lift=0, tail__curl=0, head__roll=0, head__yaw=0, fl__y=0, fr__y=0, fl__heel=0, fr__heel=0, fl__toe=0, fr__toe=0, hl__heel=0, hr__heel=0, chest__roll=0)
    bite = [
        (0.0, stand),
        (0.12, pose(z=0.045, y=-0.055, chest__pitch=-5, pelvis__pitch=3, neck__pitch=-30, head__pitch=2, jaw=10, ears=34, arch=6, tail__lift=6, fl__z=-0.05, fr__z=-0.01)),
        (0.30, pose(z=0.135, y=-0.135, chest__pitch=-7, pelvis__pitch=10, neck__pitch=-6, head__pitch=8, jaw=25, ears=58, arch=15, tail__lift=14, tail__curl=8, fl__z=-0.06, fr__z=-0.02, hl__z=0.02, hr__z=-0.05)),
        (0.44, pose(z=0.155, y=-0.150, chest__pitch=-6, pelvis__pitch=12, neck__pitch=2, head__pitch=10, jaw=30, ears=62, arch=18, tail__lift=17, tail__curl=10, fl__z=-0.06, fr__z=-0.02, fl__y=0, fr__y=0, hl__heel=0, hr__heel=0)),
        (0.50, pose(z=0.02, y=-0.065, chest__pitch=8, pelvis__pitch=4, neck__pitch=-20, head__pitch=7, jaw=46, ears=60, arch=2, fl__y=0.06, fr__y=0.03, fl__heel=-34, fr__heel=-26, fl__toe=-20, fr__toe=-20, fl__z=-0.12, fr__z=-0.06, hl__heel=-14, hr__heel=-14)),
        (0.555, pose(z=-0.215, y=-0.01, chest__pitch=13, pelvis__pitch=6, neck__pitch=-46, head__pitch=2, jaw=44, ears=56, arch=-9, tail__lift=6, tail__curl=-8, fl__y=0.17, fr__y=0.14, fl__heel=-30, fr__heel=-40, fl__toe=-10, fr__toe=-20, fl__z=-0.30, fr__z=-0.22, hl__heel=-42, hr__heel=-46, head__roll=0)),
        (0.60, pose(z=-0.255, y=-0.02, chest__pitch=8, neck__pitch=-50, head__pitch=-8, jaw=0, head__roll=14, head__yaw=-8, chest__roll=3, fl__y=0.13, fr__y=0.09)),
        (0.69, pose(z=-0.235, y=-0.075, chest__pitch=-6, pelvis__pitch=0, neck__pitch=-40, head__pitch=-10, jaw=0, head__roll=-17, head__yaw=10, chest__roll=-4, arch=0, fl__y=0, fr__y=0, fl__heel=14, fr__heel=10, fl__toe=0, fr__toe=0, fl__z=-0.36, fr__z=-0.27, hl__heel=-34, hr__heel=-34, tail__lift=16)),
        (0.80, pose(z=-0.20, y=-0.115, chest__pitch=-9, neck__pitch=-34, head__pitch=-8, head__roll=5, head__yaw=0, chest__roll=0, jaw=9, ears=44, arch=6, fl__heel=0, fr__heel=0, fl__z=-0.33, fr__z=-0.24, hl__heel=-20, hr__heel=-20)),
        (1.02, pose(z=-0.10, y=-0.08, chest__pitch=-6, neck__pitch=-38, head__pitch=-2, head__roll=0, jaw=12, ears=36, arch=6, fl__z=-0.20, fr__z=-0.12, hl__heel=-6, hr__heel=-6, hl__z=0.04, hr__z=-0.04)),
        (1.30, pose(stand, neck__pitch=-24, ears=16)),
    ]
    add(Clip("bite", 1.30, False, bite, meta={"strike": 0.50, "recover": 0.66}))

    return [actions.sized(clip, s.legs) for clip in out]
