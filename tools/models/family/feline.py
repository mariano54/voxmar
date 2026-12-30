"""Cats: a long loose back of four joints, shoulder blades that ride above it, a small round
head carried low, big soft feet. They go flat to the ground, and end it with a leap."""

from dataclasses import dataclass

import numpy as np

from family import canine
from kit import actions
from kit.actions import Carriage, pose
from kit.anim import WALK, Clip, Gait, gait_clip, wave
from kit.geom import Mesh, limb, section
from kit.rig import Rig
from kit.skin import clumps, fur, hashed, ragged, steps
from kit.xf import V


@dataclass
class Shape:
    legs: float = 0.92
    girth: float = 1.0
    bone: float = 1.35
    haunch: float = 1.08
    head: float = 1.0
    ears: float = 0.9
    ear_wide: float = 1.1
    broad: float = 1.0
    # Its tail's length and thickness in blocks, and the locks at its cheeks.
    tail: float = 0.95
    thick: float = 0.062
    cheek: float = 1.0
    # How much higher its rump stands than its shoulders.
    rump: float = 0.0


def skeleton(s: Shape):
    r = Rig()
    up = (s.legs - 1.0) * 0.5
    y = lambda v: v + up
    hy = lambda v: v + up + s.rump
    r.bone("root", None, V(0, 0, 0), V(0, 0.1, 0))
    r.bone("pelvis", "root", V(0, hy(0.70), 0.45))
    for i, (z, yy) in enumerate(((0.28, 0.72), (0.12, 0.715), (-0.04, 0.70), (-0.18, 0.69))):
        r.bone(f"spine{i + 1}", f"spine{i}" if i else "pelvis", V(0, y(yy) + s.rump * (1 - i / 4), z))
    r.bone("chest", "spine4", V(0, y(0.68), -0.30))
    r.bone("neck1", "chest", V(0, y(0.725), -0.46))
    r.bone("neck2", "neck1", V(0, y(0.785), -0.545))
    r.bone("head", "neck2", V(0, y(0.85), -0.62))
    h = s.head
    at = lambda x, yy, z: r.at["head"] + V(x, yy, z) * h
    r.bone("jaw", "head", at(0, -0.055, -0.055), at(0, -0.08, -0.20))
    r.bone("lids", "head", at(0, 0.02, 0.0))
    for side, x in (("l", -1), ("r", 1)):
        r.bone(f"ear_{side}", "head", at(x * 0.092, 0.085, -0.015), at(x * 0.115, 0.085 + 0.14 * s.ears, 0.0))
    n = 6 if s.tail > 0.5 else 2
    root = V(0, hy(0.735), 0.575)
    pts = [root]
    for i in range(n):
        # Down behind the hocks, then out along, its end turned up.
        a = np.radians(np.interp(i / max(n - 1, 1), [0, 0.35, 0.7, 1.0], [-38, -58, -30, 14]) if n > 2 else -40)
        pts.append(pts[-1] + V(0, np.sin(a), np.cos(a)) * s.tail / n)
    for i in range(n):
        r.bone(f"tail{i + 1}", f"tail{i}" if i else "pelvis", pts[i], pts[-1] if i == n - 1 else None)
    k = s.legs
    for name, left in (("fl", True), ("fr", False)):
        r.leg(name, False, left, [(y(0.64), -0.375), (0.415 * k, -0.275), (0.165 * k, -0.300), (0.05, -0.335), (0.02, -0.415)], -0.100 if left else 0.100, scapula=(y(0.79), -0.29), parent="chest")
    for name, left in (("hl", True), ("hr", False)):
        r.leg(name, True, left, [(hy(0.68), 0.43), (0.46 * k + s.rump * 0.6, 0.315), (0.235 * k, 0.520), (0.05, 0.465), (0.02, 0.385)], -0.102 if left else 0.102, parent="pelvis")
    r.lids = 0.13
    return r


def body(r: Rig, s: Shape):
    m = Mesh()
    up = (s.legs - 1.0) * 0.5
    R = s.rump
    sec = lambda z, top, bot, half, lift=0.0, **k: section(z, top + up + lift, bot + up + lift, half * s.girth, **k)
    rings = [
        sec(0.590, 0.765, 0.61, 0.058, R), sec(0.525, 0.810, 0.545, 0.118, R, tuck=0.7), sec(0.40, 0.828, 0.52, 0.138, R, tuck=0.72), sec(0.24, 0.812, 0.515, 0.122, R * 0.8, tuck=0.76),
        sec(0.07, 0.798, 0.495, 0.128, R * 0.5, tuck=0.8), sec(-0.10, 0.795, 0.455, 0.142, R * 0.2, tuck=0.8), sec(-0.27, 0.800, 0.430, 0.152, tuck=0.78), sec(-0.41, 0.815, 0.465, 0.138, tuck=0.75),
        sec(-0.50, 0.860, 0.585, 0.114, pitch=24), sec(-0.565, 0.905, 0.685, 0.103, pitch=36), sec(-0.62, 0.925, 0.755, 0.092, pitch=30),
    ]
    w = [
        "pelvis", "pelvis", {"pelvis": 0.85, "spine1": 0.15}, {"spine1": 0.75, "spine2": 0.25}, {"spine2": 0.65, "spine3": 0.35}, {"spine3": 0.5, "spine4": 0.5}, {"chest": 0.8, "spine4": 0.2},
        {"chest": 0.85, "neck1": 0.15}, {"neck1": 0.8, "chest": 0.2}, {"neck2": 0.75, "neck1": 0.25}, {"head": 0.5, "neck2": 0.5},
    ]
    m.loft("trunk", rings, w)
    skull(m, r, s)
    canine.ears(m, r, s, s.ear_wide)
    tail = [r.at[n] for n in r.names if n.startswith("tail")]
    names = [n for n in r.names if n.startswith("tail")]
    pts = tail + [r.end(names[-1])]
    t, n = s.thick, len(names)
    limb(m, "tail", pts, names, [(0.0, t * 0.8, t * 0.8, t * 0.8), (0.6, t * 0.92, t * 0.92, t * 0.92), (n * 0.45, t, t, t), (n * 0.72, t * 1.12, t * 1.12, t * 1.12), (n - 0.32, t * 1.05, t * 1.05, t * 1.05), (n - 0.02, t * 0.35, t * 0.35, t * 0.35)])
    face, vert = len(m.faces), len(m.verts)
    canine.foreleg(m, r, s)
    canine.hindleg(m, r, s)
    # The blade itself, standing up under the skin beside the backbone.
    o = r.at["fr_scapula"]
    b = [o + V(-0.030, 0.0, -0.095), o + V(0.030, -0.045, -0.085), o + V(0.034, -0.045, 0.080), o + V(-0.030, 0.0, 0.095)]
    ids = [m.vert(q, "fr_scapula") for q in b + [o + V(-0.006, 0.040, -0.045), o + V(-0.006, 0.036, 0.050)]]
    A, B, C, D, E, F = ids
    first = len(m.faces)
    for q in ((A, B, E), (B, C, F), (B, F, E), (C, D, F), (D, A, E), (D, E, F)):
        m.tri(*q, "blade")
    canine._face_out(m, first, o - V(0, 0.05, 0))
    m.mirror(face, vert)
    return m


def skull(m, r, s):
    c, h, w = r.at["head"], s.head, s.broad
    P = lambda x, y, z: c + V(x, y, z) * h
    sec = lambda z, top, bot, half, **k: np.array([P(x, y, z) for x, y, _ in section(0, top, bot, half, **k)])
    # Round behind, wide at the cheeks, a short square muzzle.
    m.loft("head", [
        sec(0.085, 0.060, -0.075, 0.070 * w), sec(0.030, 0.105, -0.100, 0.122 * w, up=0.64, low=0.32, tuck=0.9), sec(-0.050, 0.118, -0.102, 0.140 * w, flat=0.52, up=0.58, low=0.32, tuck=0.93), sec(-0.105, 0.098, -0.090, 0.124 * w, flat=0.6, up=0.60, low=0.28, tuck=0.95),
        sec(-0.142, 0.052, -0.070, 0.086 * w, flat=0.62, up=0.62, low=0.25, tuck=1.0), sec(-0.190, 0.016, -0.062, 0.068, flat=0.6, base=0.85, up=0.66, low=0.22, tuck=1.0), sec(-0.216, 0.002, -0.052, 0.050, flat=0.66, base=0.85, up=0.7, low=0.2, tuck=1.0),
    ], ["head"] * 7)
    m.loft("nose", [sec(-0.190, 0.024, -0.010, 0.026, flat=0.9, base=0.6), sec(-0.224, 0.010, -0.016, 0.022, flat=0.9, base=0.45)], ["head", "head"])
    m.loft("jaw", [sec(-0.050, -0.058, -0.112, 0.080, flat=0.9, base=0.7, up=0.8), sec(-0.130, -0.058, -0.104, 0.064, flat=0.9, base=0.65, up=0.8), sec(-0.196, -0.055, -0.086, 0.040, flat=0.9, base=0.6, up=0.8)], [{"jaw": 0.6, "head": 0.4}, "jaw", "jaw"])
    for x in (-1, 1):
        for zz, long, k in ((-0.200, 0.046, 0.011), (-0.165, 0.016, 0.009)):
            m.tuft("teeth", [P(x * 0.036 + i * k, -0.052, zz + j * k) for i, j in ((-1, -1), (1, -1), (1, 1), (-1, 1))], P(x * 0.037, -0.052 - long, zz + 0.006), "head")
        m.tuft("teeth", [P(x * 0.027 + i * 0.009, -0.058, -0.186 + j * 0.009) for i, j in ((-1, -1), (1, -1), (1, 1), (-1, 1))], P(x * 0.027, -0.028, -0.186), "jaw")
        for y0, y1, tz, ty, out in ((0.03, -0.045, 0.085, -0.045, 0.172), (-0.030, -0.100, 0.070, -0.150, 0.150)):
            k = 1 + (s.cheek - 1) * 0.8
            m.tuft("cheek", [P(x * 0.136 * w, y0, -0.035), P(x * 0.122 * w, (y0 + y1) / 2, -0.095), P(x * 0.124 * w, y1, -0.045), P(x * 0.112 * w, (y0 + y1) / 2, 0.02)], P(x * out * w * k, ty * k, tz * k), "head")
    m.lid_at = r.at["lids"]
    for n, x in (("eye_l", -1), ("eye_r", 1)):
        q = [P(x * 0.104 * w, 0.046, -0.2), P(x * 0.036, 0.036, -0.2), P(x * 0.036, -0.010, -0.2), P(x * 0.104 * w, 0.004, -0.2)]
        m.eye(n, "head", "head", q if x > 0 else [q[1], q[0], q[3], q[2]], (-x * 0.35, -0.25, 1), 3, 2, lid="lids")


# --- Clips --------------------------------------------------------------------------------

# Curled as a cat curls: its tail brought round to its nose.
LIES = pose(canine.LIES, y=-0.44, chest__pitch=-2, pelvis__roll=-16, pelvis__yaw=-18, chest__yaw=22, neck__pitch=-70, neck__yaw=36, head__pitch=-10, head__yaw=66, arch=22, tail__lift=-34, tail__yaw=-30, tail__sway=-34, tail__curl=9)


def clips(s: Shape, tail=1.0):
    c = Carriage(neck=-20, head=-4, k=s.legs, lies=LIES, lying=0.14, middle=0.62, ears=1.1, tail=tail, feet={"fl.z": -0.02, "fr.z": 0.05, "hl.z": 0.07, "hr.z": -0.05})
    STAND = c.stand
    drop = [clip for clip in actions.rest(c) if clip.name != "shake"]
    out, add = drop, drop.append
    long = s.tail > 0.5
    # The end of its tail has a mind of its own.
    tip = lambda a, k=1.0: {"tail5.yaw": 24 * k * np.sin(a), "tail6.yaw": 34 * k * np.sin(a - 0.7)} if long else {"tail2.yaw": 24 * k * np.sin(a)}
    for clip in out:
        if clip.name in ("idle", "alert", "eat"):
            f = clip.fn
            clip.fn = lambda t, f=f, w=2 * np.pi / clip.seconds * 2: {**f(t), **tip(w * t, 0.6)}
    # A stretch: the elbows go down, the rump stays up, the claws come out.
    flat = pose(STAND, y=0, z=0, chest__pitch=0, pelvis__pitch=0, arch=0, tail__lift=0, tail__curl=0, jaw=0, ears=0, lids=0)
    low = pose(STAND, y=-0.10, z=0.17, chest__pitch=-23, pelvis__pitch=-15, neck__pitch=26, head__pitch=20, arch=-16, tail__lift=52, tail__curl=-9, ears=24, fl__z=-0.24, fr__z=-0.20)
    add(Clip("stretch", 3.2, False, [(0.0, flat), (0.8, low), (1.4, pose(low, y=-0.11, jaw=30, lids=1, ears=48, head__pitch=30)), (1.9, pose(low, jaw=4, lids=0.6)), (2.5, pose(flat, z=-0.06, chest__pitch=5, neck__pitch=0, tail__lift=10)), (3.2, flat)]))
    # A paw licked and drawn over its face.
    lift = pose(STAND, y=-0.012, x=-0.03, chest__roll=-3, neck__pitch=-34, neck__yaw=-8, head__pitch=-28, head__yaw=-12, fr__free=1, fr__upper=46, fr__lower=-96, fr__heel=-30, fr__toe=-40, lids=0.7)
    back = pose(STAND, y=0, x=0, chest__roll=0, neck__yaw=0, head__yaw=0, head__roll=0, fr__free=0, fr__upper=0, fr__lower=0, fr__heel=0, fr__toe=0, lids=0, jaw=0)
    lick = lambda t: {"head.pitch": 9 * np.sin(2 * np.pi * 1.7 * t) * float(0.7 < t < 2.4), "jaw": 8 * max(0, np.sin(2 * np.pi * 1.7 * t)) * float(0.7 < t < 2.4)}
    add(Clip("paw", 3.4, False, [(0.0, back), (0.5, lift), (2.4, lift), (2.65, pose(lift, fr__upper=62, fr__lower=-112, head__roll=-20, lids=1)), (2.9, pose(lift, fr__upper=50, head__roll=6)), (3.4, back)], lick))
    # Warning off: its back up, sidelong, ears flat, a hiss, a paw off the ground.
    warn = pose(STAND, y=0.02, chest__pitch=-10, pelvis__pitch=12, pelvis__yaw=-14, chest__yaw=8, arch=34, neck__pitch=-26, head__pitch=2, jaw=30, ears=66, ears__out=26, tail__lift=58, tail__curl=-7, lids=0.25, fr__y=0.10, fr__z=-0.10, fr__heel=-40, fr__toe=-26, fl__z=0.03, hl__z=-0.06, hr__z=-0.14)
    hiss = lambda t: {"y": 0.0025 * np.sin(2 * np.pi * 13 * t), "jaw": 5 * np.sin(np.pi * t), "head.yaw": 6 * np.sin(np.pi * t), "fr.y": 0.02 * np.sin(np.pi * t), "tail.sway": 22 * np.sin(2 * np.pi * t), **tip(4 * np.pi * t, 1.0)}
    add(Clip("warn", 2.0, True, [(0.0, warn)], hiss))

    # The walk: feet in one line, blades rising in turn, the hips slung between.
    def walking(low, neck, roll, drop, seconds):
        def fn(p):
            return {
                "y": wave(p, 0.006, 0.1, 2, low), "pelvis.roll": wave(p, 5.0 * roll, 0.80), "chest.roll": wave(p, 4.0 * roll, 0.06), "pelvis.yaw": wave(p, 7 * roll, 0.98), "chest.yaw": wave(p, 5.5 * roll, 0.70), "chest.pitch": wave(p, 0.8, 0.1, 2, drop),
                "x": wave(p, 0.012, 0.32), "neck.pitch": wave(p, 1.6, 0.2, 2, neck), "head.pitch": wave(p, 0.8, 0.3, 2, -2), "arch": wave(p, 1.5, 0.05, 2, 3), "ears": wave(p, 3, 0.4, 2, 0), "tail.lift": 4, "tail.sway": wave(p, 16, 0.32), **tip(2 * np.pi * p, 0.5),
            }

        return fn

    add(gait_clip("walk", Gait(stride=1.00, seconds=0.98, falls=WALK, duty=(0.64, 0.64), lift=(0.075, 0.065), mid=(-0.01, 0.01), narrow=0.055, blade=40), walking(-0.035, -36, 1.0, -2, 1.0)))
    add(gait_clip("stalk", Gait(stride=0.78, seconds=1.45, falls=WALK, duty=(0.72, 0.72), lift=(0.085, 0.060), mid=(-0.03, 0.02), narrow=0.05, blade=56, land=(26, 20), fold=(-60, -30)), lambda p: {**walking(-0.185, -58, 0.9, -6, 1.45)(p), "jaw": 4, "ears": -10, "tail.lift": -8, **tip(4 * np.pi * p, 1.2)}))
    add(actions.trot(c, stride=1.42, seconds=0.52, tail=8, neck=-34, spring=0.016, low=-0.045, narrow=0.05, blade=36))
    add(actions.gallop(c, stride=3.05, seconds=0.42, rock=1.30, spine=2.3, spring=1.15, neck=-38, tail=20, jaw=5, ears=30, duty=0.19, blade=44))

    # --- Fighting ---
    # The pounce: flat to the ground, its hindquarters treading (the tell); then off the
    # ground whole, forepaws spread and reaching; both come down on what it hit.
    stand = pose(STAND, z=0, y=0, x=0, chest__pitch=0, pelvis__pitch=0, pelvis__yaw=0, pelvis__roll=0, jaw=0, ears=0, ears__out=0, arch=0, tail__lift=0, tail__curl=0, head__roll=0, head__yaw=0, chest__roll=0, chest__yaw=0, **{f"{f}__{k}": 0 for f in actions.LEGS for k in ("y", "x", "heel", "toe")})
    crouch = pose(stand, z=0.15, y=-0.225, chest__pitch=-9, pelvis__pitch=7, neck__pitch=-34, head__pitch=5, jaw=6, ears=30, arch=20, tail__lift=-14, fl__z=-0.04, fr__z=0.02, hl__z=0.03, hr__z=-0.05)
    feet = dict(fl__x=-0.06, fr__x=0.06)
    pounce = [
        (0.0, stand), (0.16, crouch), (0.23, pose(crouch, pelvis__yaw=9, pelvis__roll=5, x=0.02, hl__y=0.03)), (0.30, pose(crouch, pelvis__yaw=-9, pelvis__roll=-5, x=-0.02, hr__y=0.03, hl__y=0, z=0.17)), (0.37, pose(crouch, pelvis__yaw=5, x=0.01, hr__y=0, z=0.19, y=-0.24, jaw=14, ears=52)),
        (0.43, pose(stand, feet, z=0.02, y=0.02, chest__pitch=26, pelvis__pitch=20, neck__pitch=-26, head__pitch=-2, jaw=34, ears=60, arch=-10, tail__lift=6, fl__y=0.26, fr__y=0.30, fl__z=-0.14, fr__z=-0.10, fl__heel=-50, fr__heel=-50, fl__toe=30, fr__toe=30, hl__heel=-30, hr__heel=-30)),
        (0.50, pose(stand, z=-0.24, y=0.15, chest__pitch=18, pelvis__pitch=14, neck__pitch=-40, head__pitch=0, jaw=42, ears=60, arch=-20, tail__lift=14, tail__curl=6, fl__y=0.44, fr__y=0.47, fl__z=-0.48, fr__z=-0.44, fl__x=-0.09, fr__x=0.09, fl__heel=10, fr__heel=10, fl__toe=34, fr__toe=34, hl__heel=-62, hr__heel=-62, hl__y=0.06, hr__y=0.09, hl__z=0.02, hr__z=0.04)),
        (0.57, pose(stand, feet, z=-0.36, y=0.02, chest__pitch=-8, pelvis__pitch=-4, neck__pitch=-46, head__pitch=-14, jaw=6, head__roll=14, ears=56, arch=4, tail__lift=34, fl__y=0.10, fr__y=0.13, fl__z=-0.56, fr__z=-0.50, fl__heel=16, fr__heel=16, hl__heel=-30, hr__heel=-30, hl__y=0.13, hr__y=0.16, hl__z=-0.12, hr__z=-0.08)),
        (0.66, pose(stand, feet, z=-0.33, y=-0.12, chest__pitch=-12, neck__pitch=-46, head__pitch=-12, head__roll=-14, arch=20, tail__lift=22, fl__z=-0.50, fr__z=-0.44, hl__z=-0.26, hr__z=-0.32)),
        (0.80, pose(stand, z=-0.24, y=-0.11, chest__pitch=-6, neck__pitch=-40, jaw=12, ears=44, arch=14, tail__lift=6, fl__z=-0.36, fr__z=-0.28, hl__z=-0.14, hr__z=-0.24)),
        (1.05, pose(stand, z=-0.09, y=-0.05, chest__pitch=-3, neck__pitch=-32, ears=26, arch=6, fl__z=-0.14, fr__z=-0.05, hl__z=0.02, hr__z=-0.12)), (1.30, stand),
    ]
    add(Clip("claw", 1.30, False, pounce, meta={"strike": 0.51, "recover": 0.64}))
    # And from close: a paw drawn back beside its ear, and hooked across.
    cuff = [
        (0.0, stand), (0.18, pose(stand, z=0.07, y=-0.05, chest__roll=-9, chest__yaw=-12, neck__yaw=10, jaw=16, ears=50, fr__y=0.22, fr__x=0.10, fr__z=0.02, fr__heel=-50, fr__toe=20)), (0.36, pose(stand, z=0.11, y=-0.06, x=-0.03, chest__roll=-15, chest__yaw=-18, neck__yaw=16, head__pitch=4, jaw=28, ears=62, tail__lift=16, fr__y=0.40, fr__x=0.17, fr__z=-0.04, fr__heel=-20, fr__toe=40)),
        (0.46, pose(stand, z=-0.10, y=-0.02, x=0.02, chest__roll=9, chest__yaw=16, neck__yaw=-10, head__roll=8, jaw=30, ears=60, fr__y=0.32, fr__x=-0.10, fr__z=-0.42, fr__heel=30, fr__toe=10)), (0.54, pose(stand, z=-0.12, y=-0.05, x=0.03, chest__roll=12, chest__yaw=22, neck__yaw=-14, jaw=14, fr__y=0.10, fr__x=-0.24, fr__z=-0.34, fr__heel=10)),
        (0.72, pose(stand, z=-0.06, y=-0.04, chest__yaw=6, jaw=8, ears=40, fr__y=0.0, fr__x=-0.06, fr__z=-0.14)), (1.0, stand),
    ]
    add(Clip("bite", 1.0, False, cuff, meta={"strike": 0.42, "recover": 0.56}))
    return [actions.sized(clip, s.legs) for clip in out]


# --- Skin ---------------------------------------------------------------------------------

COAT, WHITE, DARK, SPOT, NOSE, MOUTH, TOOTH, IRIS, BLACK, BACK, HEART = range(11)


def palette(iris, spot, back, heart):
    return [
        {"name": "coat", "of": 0}, {"name": "white", "of": 1}, {"name": "dark", "of": 2}, {"name": "spot", "of": 0, "tint": spot, "plain": 0.5}, {"name": "nose", "rgb": [150, 88, 82]}, {"name": "mouth", "rgb": [150, 58, 62]},
        {"name": "tooth", "rgb": [238, 230, 206]}, {"name": "iris", "rgb": iris}, {"name": "black", "rgb": [24, 20, 20]}, {"name": "back", "of": 0, "tint": back, "plain": 0.6}, {"name": "heart", "of": 0, "tint": heart, "plain": 0.6},
    ]


def paint(skin, rig, s, k, spots, dense, open_=0.0):
    """`spots` how big, `dense` how many of the places for one have it, `open_` the share of
    a spot that is a paler heart: rosettes."""
    t = skin.t
    p, n, part, axis = t.pos / k, t.normal, t.part, t.axis
    up = (s.legs - 1.0) * 0.5
    y, z = p[:, 1] - up, p[:, 2]
    legs, paws = np.char.find(part, "_leg") >= 0, np.char.find(part, "_paw") >= 0
    is_ = lambda *q: np.isin(part, q)
    trunk, blade, tail = is_("trunk"), is_("blade"), is_("tail")
    rag = lambda a, seed, deep=1.0: ragged(p * k, a, seed, deep) / k
    slot = np.full(len(p), COAT)
    inner = legs & (np.sign(p[:, 0]) != np.sign(n[:, 0])) & (np.abs(n[:, 0]) > 0.5)
    slot = np.where((trunk | blade) & (y > 0.765 + rag(2, 1)), BACK, slot)
    # Round spots, each in a cell of a brickwork and a little out of its middle. On the back
    # they are counted across it, on the flanks down them.
    size = np.where(legs, spots * 0.74, spots)
    top = (trunk | blade) & (n[:, 1] > 0.75)
    v = np.where(top, np.abs(p[:, 0]) + 0.9 * spots, y)
    row = np.floor(v / size)
    u = z / size + 0.5 * np.mod(row, 2)
    col, side = np.floor(u), np.sign(p[:, 0])
    seed = lambda q: hashed(col, row, side, np.full(len(p), q))
    d = np.hypot(u - col - 0.5 - 0.16 * (seed(5) - 0.5), v / size - row - 0.5 - 0.16 * (seed(6) - 0.5))
    on = (trunk | blade | legs) & (seed(3) < dense) & (y > 0.10 - up)
    slot = np.where(on & (d < 0.31), SPOT, slot)
    if open_:
        slot = np.where(on & (d < 0.31 * open_) & ~legs, HEART, slot)
    slot = np.where(trunk & (y < 0.530 + rag(2, 2)) & (n[:, 1] < 0.3), WHITE, slot)
    slot = np.where(trunk & (z < -0.46) & (y < 0.72 + 0.3 * (-0.46 - z)), WHITE, slot)
    slot = np.where(inner | paws & (n[:, 1] < 0.3), WHITE, slot)
    names = [q for q in rig.names if q.startswith("tail")]
    pts = np.array([rig.at[q] for q in names] + [rig.end(names[-1])]) / k
    far = np.zeros(len(p))
    best = np.full(len(p), 9.0)
    for i in range(len(names)):
        a, b = pts[i], pts[i + 1]
        w = np.clip(((p - a) @ (b - a)) / ((b - a) @ (b - a)), 0, 1)
        d2 = np.linalg.norm(p - a - w[:, None] * (b - a), axis=1)
        far, best = np.where(d2 < best, (i + w) / len(names), far), np.minimum(best, d2)
    if s.tail > 0.5:
        slot = np.where(tail & (np.mod(far * 9.5, 1) < 0.40), SPOT, slot)
        slot = np.where(tail & (far > 0.93), DARK, slot)
    else:
        slot = np.where(tail & (far > 0.52), DARK, slot)

    q = (p - rig.at["head"] / k) / s.head
    hx, hy, hz = np.abs(q[:, 0]), q[:, 1], q[:, 2]
    skull = is_("head")
    slot = np.where(skull & (hy > 0.080) & (np.mod(hx + 0.008, 0.044) < 0.018) & (hz < 0.0), SPOT, slot)
    slot = np.where(skull & ((hy < -0.030) | (hz < -0.185)), WHITE, slot)
    # Pale over the eye, a dark line down from its corner.
    slot = np.where(skull & (np.abs(hy - 0.068) < 0.014) & (hx > 0.030) & (hx < 0.088) & (hz < -0.07), WHITE, slot)
    slot = np.where(skull & (hx > 0.104 * s.broad) & (np.abs(hy + 0.014 + 0.5 * (hx - 0.12)) < 0.011) & (hz < -0.01), DARK, slot)
    slot = np.where(skull & (n[:, 1] > 0.35) & (hx < 0.030) & (hz < -0.11), COAT, slot)
    # Rows of whiskers' roots.
    slot = np.where(skull & (hz < -0.150) & (hz > -0.21) & (hx > 0.045) & (np.abs(hy + 0.022) < 0.008), SPOT, slot)
    slot = np.where(is_("cheek"), np.where(np.mod(y * 32 * k, 3) < 1, SPOT, WHITE), slot)
    slot = np.where(is_("jaw"), WHITE, slot)
    slot = np.where(is_("nose"), NOSE, slot)
    slot = np.where(is_("teeth"), TOOTH, slot)
    slot = np.where(is_("jaw") & (n[:, 1] > 0.6) | skull & (n[:, 1] < -0.6) & (hz < -0.12) & (hx < 0.05), MOUTH, slot)
    slot = np.where(is_("ear_l", "ear_r"), np.where(hy > 0.085 + 0.050 * s.ears, DARK, COAT), slot)
    slot = np.where(is_("earin_l", "earin_r"), WHITE, slot)
    slot = np.where(is_("tassel"), DARK, slot)

    form = 1.0 + 0.07 * n[:, 1] - 0.13 * inner - 0.10 * np.clip((0.52 - y) / 0.08, 0, 1) * (trunk & (n[:, 1] < -0.3))
    flow = np.tile(V(0, -0.25, 0.97), (len(p), 1))
    flow[legs] = V(0, -0.95, 0.3)
    flow[np.char.startswith(axis, "z")] = V(0, -1, 0)
    flow[np.char.startswith(axis, "y")] = V(0, 0, 1)
    across = np.tile(V(1, 0, 0), (len(p), 1))
    x = np.char.startswith(axis, "x")
    across[x] = np.stack([np.zeros(x.sum()), flow[x][:, 2], -flow[x][:, 1]], -1)
    shade = steps(form + 0.05 * fur(p * k, flow, across, 5, 3.0, 0.5) * np.where(trunk | tail, 1.0, 0.5) + 0.05 * clumps(p * k, 6, 9))
    shade = np.where(is_("teeth"), 1.0, shade)
    shade = np.where(slot == MOUTH, np.where((hx < 0.03) & is_("jaw"), 1.25, 0.66), shade)
    e = np.abs(hx - 0.100)
    shade = np.where(is_("earin_l", "earin_r"), np.where((e < 0.034) & (hy > 0.07) & (hy < 0.085 + 0.085 * s.ears), 0.55, 0.88), shade)
    skin.paint(slot, shade)
    legend = {"k": (BLACK, 1.0), "O": (IRIS, 1.08), "o": (IRIS, 0.8), "w": (WHITE, 0.95), "c": (COAT, 0.86), "d": (COAT, 0.5)}
    skin.paint_decal("eye_r", ["kkk", "OkO"], legend)
    skin.paint_decal("eye_l", ["kkk", "OkO"], legend)
    for lid in ("lid_l", "lid_r"):
        skin.paint_decal(lid, ["ccc", "ddd"], legend)
