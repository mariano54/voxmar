"""Rabbits and hares: a round back, great folded hind legs, long ears; they hop."""

from dataclasses import dataclass

import numpy as np

from kit import actions
from kit.actions import Carriage, pose
from kit.anim import Clip, Gait, ease, gait_clip, wave
from kit.geom import Mesh, limb, section
from kit.parts import eye, leaf_ear
from kit.rig import Rig
from kit.xf import V


@dataclass
class Shape:
    ears: float = 1.0
    legs: float = 1.0
    girth: float = 1.0
    long: float = 1.0


def skeleton(s: Shape):
    r = Rig()
    r.bone("root", None, V(0, 0, 0), V(0, 0.05, 0))
    up = (s.legs - 1) * 0.10
    y = lambda v: v + up
    r.bone("pelvis", "root", V(0, y(0.155), 0.115 * s.long))
    r.bone("spine1", "pelvis", V(0, y(0.195), 0.055 * s.long))
    r.bone("spine2", "spine1", V(0, y(0.195), -0.010))
    r.bone("chest", "spine2", V(0, y(0.170), -0.070 * s.long))
    r.bone("neck1", "chest", V(0, y(0.205), -0.115 * s.long))
    h = V(0, y(0.265), -0.150 * s.long)
    r.bone("head", "neck1", h)
    r.bone("jaw", "head", h + V(0, -0.040, -0.030), h + V(0, -0.048, -0.10))
    r.bone("lids", "head", h + V(0, 0.010, -0.015))
    for side, x in (("l", -1), ("r", 1)):
        o = h + V(x * 0.030, 0.055, 0.022)
        r.bone(f"ear_{side}", "head", o, o + V(x * 0.040, 0.175 * s.ears, 0.045))
    r.bone("tail1", "pelvis", V(0, y(0.150), 0.195 * s.long), V(0, y(0.175), 0.235 * s.long))
    for n, left in (("fl", True), ("fr", False)):
        r.leg(n, False, left, [(y(0.150), -0.085), (y(0.098), -0.050), (0.040, -0.075), (0.016, -0.090), (0.008, -0.122)], -0.050 if left else 0.050, scapula=(y(0.195), -0.060), parent="chest")
    for n, left in (("hl", True), ("hr", False)):
        # Folded: the knee well forward, the long foot flat along the ground.
        r.leg(n, True, left, [(y(0.140), 0.115), (y(0.105), 0.010), (0.045, 0.150), (0.016, 0.045), (0.008, -0.005)], -0.075 if left else 0.075, parent="pelvis")
    r.lids = 0.165
    return r


def body(r, s: Shape):
    m = Mesh()
    up = (s.legs - 1) * 0.10
    g, l = s.girth, s.long
    sec = lambda z, top, bot, half, **k: section(z * l, top + up, bot + up, half * g, **k)
    rings = [
        sec(0.215, 0.185, 0.090, 0.035), sec(0.185, 0.235, 0.050, 0.078, tuck=0.9), sec(0.115, 0.275, 0.036, 0.105, flat=0.5, tuck=0.9), sec(0.035, 0.280, 0.044, 0.105, flat=0.5, tuck=0.88),
        sec(-0.045, 0.255, 0.062, 0.088, flat=0.5, tuck=0.85), sec(-0.110, 0.255, 0.088, 0.072, flat=0.5, pitch=16), sec(-0.150, 0.275, 0.150, 0.052, pitch=24),
    ]
    w = [{"pelvis": 1}, {"pelvis": 1}, {"pelvis": 0.6, "spine1": 0.4}, {"spine1": 0.6, "spine2": 0.4}, {"chest": 0.7, "spine2": 0.3}, {"chest": 0.6, "neck1": 0.4}, {"head": 0.5, "neck1": 0.5}]
    m.loft("trunk", rings, w)
    h = r.at["head"]
    S = lambda z, top, bot, half, **k: section(h[2] + z, h[1] + top, h[1] + bot, half, **k)
    m.loft("head", [
        S(0.045, 0.045, -0.045, 0.040), S(0.012, 0.068, -0.058, 0.062, up=0.62, low=0.36), S(-0.035, 0.064, -0.058, 0.063, up=0.64, low=0.38, tuck=0.94),
        S(-0.078, 0.034, -0.052, 0.048, flat=0.6, up=0.66, low=0.34, tuck=0.98), S(-0.108, 0.004, -0.040, 0.032, flat=0.6, up=0.7, low=0.3, tuck=1.0),
    ], ["head"] * 5)
    m.loft("jaw", [S(-0.040, -0.046, -0.066, 0.034, flat=0.9), S(-0.098, -0.034, -0.050, 0.020, flat=0.9)], ["head", "jaw"])
    m.loft("nose", [S(-0.100, 0.006, -0.016, 0.017, flat=0.8, base=0.5), S(-0.1135, 0.002, -0.014, 0.014, flat=0.8, base=0.5)], ["head", "head"])
    for x in (-1, 1):
        P = lambda a, b, c: h + V(a * x, b, c)
        eye(m, r, x, (P(0.063, 0.0195, -0.010), P(0.052, 0.006, -0.074), P(0.060, -0.013, -0.010), P(0.050, -0.022, -0.074)), at=((0.02, -0.32), (0.86, -0.25), (0.86, 1.05), (0.02, 1.0)), cols=2, rows=2, out=0.003)
    for side in ("l", "r"):
        leaf_ear(m, r, side, (0.036, 0.180 * s.ears, 0.045), 0.030, 0.020)
    t = r.at["tail1"]
    m.loft("tail", [section(t[2] + dz, t[1] + 0.012 + top, t[1] + 0.012 - top, half) for dz, top, half in ((-0.015, 0.028, 0.026), (0.018, 0.040, 0.038), (0.045, 0.026, 0.024))], ["tail1"] * 3)
    face, vert = len(m.faces), len(m.verts)
    p = [r.at["fr_scapula"] + V(0.012, -0.01, 0), r.at["fr_upper"] + V(0.006, 0, 0), r.at["fr_lower"], r.at["fr_foot"], r.at["fr_toe"]]
    limb(m, "fr_leg", p, ["fr_scapula", "fr_upper", "fr_lower", "fr_foot"], [(0.2, 0.020, 0.040, 0.034), (1.1, 0.026, 0.040, 0.040), (2.0, 0.019, 0.022, 0.024), (3.0, 0.016, 0.016, 0.018), (3.9, 0.016, 0.014, 0.014)])
    foot = lambda z, top, half, x: section(z, top, 0.0, half, flat=0.6, base=0.92, up=0.55, low=0.2, tuck=1.0, x=x)
    f = r.at["fr_toe"]
    m.loft("fr_paw", [foot(f[2] + 0.018, 0.024, 0.014, f[0]), foot(f[2] - 0.008, 0.030, 0.018, f[0]), foot(f[2] - 0.034, 0.014, 0.014, f[0])], [{"fr_foot": 0.5, "fr_toe": 0.5}, "fr_toe", "fr_toe"])
    # The thigh, a great flat round of muscle, and the long hind foot.
    p = [r.at["hr_upper"] + V(-0.004, 0.030, 0.012), r.at["hr_lower"] + V(0.004, 0, 0), r.at["hr_foot"], r.at["hr_toe"]]
    limb(m, "hr_leg", p, ["hr_upper", "hr_lower", "hr_foot"], [(0.0, 0.020, 0.060, 0.050), (0.35, 0.034, 0.095, 0.075), (0.75, 0.034, 0.075, 0.075), (1.1, 0.028, 0.036, 0.048), (1.6, 0.021, 0.024, 0.028), (2.0, 0.018, 0.020, 0.024)])
    f, a = r.at["hr_toe"], r.at["hr_foot"]
    m.loft("hr_paw", [foot(a[2] + 0.018, 0.050, 0.016, f[0]), foot(a[2] - 0.040, 0.036, 0.021, f[0]), foot(f[2], 0.032, 0.024, f[0]), foot(f[2] - 0.050, 0.014, 0.018, f[0])], ["hr_foot", "hr_foot", {"hr_foot": 0.5, "hr_toe": 0.5}, "hr_toe"])
    m.mirror(face, vert)
    return m


def hop(c, name, stride, seconds, duty, high, long, falls, **meta):
    """Both hinds together: a push, a stretched flight, down on the forefeet one after the
    other, the hinds swinging past them. `long` how far the back unbends; `high` is little,
    for the server lifts a hopping body itself."""
    g = Gait(stride=stride, seconds=seconds, falls=falls, duty=duty, lift=(0.30, 0.22), mid=(-0.02, 0.06), land=(10, 4), push=(-40, -62), fold=(-70, -40), blade=30, narrow=0.05)

    def body(p):
        flight = max(0.0, np.sin(2 * np.pi * (p - 0.20)))
        return {
            "y": high * (flight**0.8) - 0.03 * wave(p, 0.5, 0.95, 1, 0.5), "pelvis.pitch": wave(p, 24 * long, 0.92, 1, 4), "chest.pitch": wave(p, 22 * long, 0.26, 1, -3), "arch": wave(p, 34 * long, 0.88, 1, 2),
            "neck.pitch": wave(p, 14 * long, 0.70, 1, -10), "head.pitch": wave(p, 7, 0.30, 1, -4), "ears": wave(p, 20, 0.36, 1, 34 * long + 8), "tail.lift": wave(p, 14, 0.3, 1, 14),
        }

    clip = gait_clip(name, g, body, **meta)
    return clip


# Loafed, its feet under it, its ears down along its back.
LIES = pose(y=-0.17, chest__pitch=-4, neck__pitch=-14, head__pitch=-6, lids=1, ears=62, arch=14, fl__z=-0.03, fr__z=0.0, fl__heel=40, fr__heel=40)


def clips(s: Shape):
    # A wolf's measures brought down to a rabbit's.
    c = Carriage(
        neck=0, head=-8, k=0.215, weight=0.35, lies=LIES, lying=0.36, middle=0.62, tail=0.6, turns=0.9, tears=0.3, chews=0.35, ears=1.2,
        feet={"fl.z": -0.05, "fr.z": 0.05},
        graze=pose(neck__pitch=-46, head__pitch=-34, chest__pitch=-20, y=-0.02, ears=22, fl__z=-0.14, fr__z=-0.06),
        # Sat up tall on its hinds, listening.
        listens=pose(pelvis__pitch=26, chest__pitch=52, neck__pitch=-22, head__pitch=0, y=0.16, z=0.06, ears=-14, fl__free=1, fr__free=1, fl__upper=-30, fr__upper=-24, fl__lower=38, fr__lower=30, fl__heel=-36, fr__heel=-30),
    )
    out = [x for x in actions.rest(c) if x.name not in ("eat",)]

    def nibbling(t):
        a = 2 * np.pi * t
        return {"jaw": 4 + 4 * np.sin(a * 6.25), "head.pitch": 2.0 * np.sin(a * 6.25) + 6 * max(0.0, np.sin(a / 1.6)) ** 3, "ears": 5 * np.sin(a / 1.6), "head.yaw": 8 * np.sin(a / 3.2)}

    out.append(Clip("eat", 3.2, True, [(0.0, pose(c.stand, c.graze))], nibbling))

    # Washing its face: up on its hinds, both paws over its ears and nose.
    def washing(t):
        on = ease(t / 0.35) * ease((2.6 - t) / 0.35)
        a = 2 * np.pi * t * 2.4
        o = {"head.pitch": on * (-14 + 9 * np.sin(a)), "neck.pitch": on * (-14 + 6 * np.sin(a + 0.5)), "ears": on * (22 + 16 * np.sin(a - 0.4)), "lids": on * 1.0 if on > 0.6 else 0.0}
        for f, k in (("fl", 0.0), ("fr", 0.5)):
            o.update({f"{f}.free": on, f"{f}.upper": on * (18 + 20 * np.sin(a + k)), f"{f}.lower": on * (62 + 16 * np.sin(a + k)), f"{f}.heel": on * -40, f"{f}.spread": on * -14})
        return o

    up = pose(pelvis__pitch=16, chest__pitch=38, y=0.10, z=0.05)
    none = {k: 0.0 for k in up}
    out.append(Clip("paw", 2.6, False, [(0.0, none), (0.35, up), (2.25, up), (2.6, none)], washing, dict(c.stand)))
    pair = {"hl": 0.0, "hr": 0.02, "fr": 0.50, "fl": 0.60}
    out.append(hop(c, "walk", 1.9, 0.52, (0.40, 0.52), 0.05, 0.55, pair))
    out.append(hop(c, "gallop", 6.6, 0.30, (0.20, 0.24), 0.10, 1.0, {"hl": 0.0, "hr": 0.03, "fr": 0.46, "fl": 0.58}))
    return [actions.sized(x, c.k) for x in out]
