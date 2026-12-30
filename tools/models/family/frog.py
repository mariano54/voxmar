"""Frogs and toads: a wide head that is half of it, eyes on top, and hind legs folded in
three that throw it."""

from dataclasses import dataclass

import numpy as np

from kit.actions import pose
from kit.anim import Clip
from kit.free import FreeRig, planted, stepping
from kit.geom import Mesh, limb, section
from kit.skin import Skin, clumps, steps
from kit.xf import V


@dataclass
class Shape:
    size: float = 0.24
    fat: float = 1.0
    high: float = 1.0
    legs: float = 1.0
    warts: bool = False


def skeleton(s):
    r = FreeRig()
    r.bone("root", None, V(0, 0, 0), V(0, 0.05, 0))
    r.bone("body", "root", V(0, 0.22, 0.20))
    r.bone("head", "body", V(0, 0.34, -0.12), V(0, 0.36, -0.50))
    r.bone("jaw", "head", V(0, 0.27, -0.14), V(0, 0.26, -0.48))
    r.bone("throat", "jaw", V(0, 0.22, -0.26), V(0, 0.10, -0.28))
    r.bone("lids", "head", V(0, 0.38, -0.24))
    for n, x in (("l", -1), ("r", 1)):
        r.free_leg(f"f{n}", "body", [V(x * 0.22, 0.24, -0.14), V(x * 0.33, 0.15, -0.06), V(x * 0.28, 0.06, -0.17), V(x * 0.29, 0.018, -0.22), V(x * 0.33, 0.008, -0.33)])
        r.free_leg(f"h{n}", "body", [V(x * 0.14, 0.20, 0.36), V(x * 0.36, 0.22, 0.04), V(x * 0.30, 0.055, 0.40), V(x * 0.36, 0.016, 0.14), V(x * 0.42, 0.008, -0.06)], hind=True)
    r.lids = 0.10
    return r


def body(r, s):
    m = Mesh()
    f, h = s.fat, s.high
    sec = lambda z, top, bot, half, **k: section(z, bot + (top - bot) * h, bot, half * f, **{**dict(flat=0.5, base=0.6, up=0.55, low=0.25, tuck=0.95), **k})
    m.loft("body", [sec(0.46, 0.20, 0.10, 0.060), sec(0.36, 0.30, 0.06, 0.150), sec(0.16, 0.42, 0.04, 0.225), sec(-0.04, 0.46, 0.06, 0.245), sec(-0.16, 0.44, 0.12, 0.235)], ["body", "body", "body", {"body": 0.6, "head": 0.4}, "head"])
    H = lambda *q: sec(*q, up=0.5, low=0.10, tuck=1.0, base=0.94)
    m.loft("head", [H(-0.13, 0.445, 0.25, 0.236), H(-0.27, 0.42, 0.25, 0.225), H(-0.40, 0.36, 0.255, 0.170), H(-0.48, 0.31, 0.265, 0.095)], ["head"] * 4)
    J = lambda z, top, bot, half: section(z, top, bot, half * f, flat=0.96, base=0.6, up=0.86, low=0.3, tuck=0.95)
    m.loft("jaw", [J(-0.12, 0.250, 0.12, 0.222), J(-0.27, 0.249, 0.13, 0.206), J(-0.40, 0.254, 0.17, 0.154), J(-0.47, 0.264, 0.215, 0.082)], [{"jaw": 0.4, "head": 0.6}, "jaw", "jaw", "jaw"])
    m.loft("throat", [np.array([V(np.cos(a) * w, y, -0.27 + np.sin(a) * w * 0.9) for a in np.arange(6) * np.pi / 3]) for y, w in ((0.17, 0.12), (0.10, 0.125), (0.055, 0.06))], ["throat"] * 3)
    m.lid_at = r.at["lids"]
    for x in (-1, 1):
        n = "l" if x < 0 else "r"
        top = 0.12 + 0.30 * h
        c = V(x * 0.150 * f, top + 0.015, -0.235)
        ball = [np.array([c + V(np.cos(a) * w, y, np.sin(a) * w) for a in np.arange(6) * np.pi / 3 + np.pi / 6]) for y, w in ((-0.06, 0.080), (0.02, 0.085), (0.070, 0.045))]
        m.loft(f"ball_{n}", ball, ["head"] * 3)
        k = 0.036
        q = [c + V(x * 0.085, a, b) for a, b in ((k, k), (k, -k), (-k * 0.6, -k), (-k * 0.6, k))]
        m.eye(f"eye_{n}", f"ball_{n}", "head", q if x > 0 else [q[1], q[0], q[3], q[2]], (-x, 0.0, 0.15), 2, 2, off=0.006, lid="lids")
        for leg, hind in ((f"f{n}", False), (f"h{n}", True)):
            p = [r.at[f"{leg}_{b}"] for b in ("upper", "lower", "foot", "toe")] + [r.tip[f"{leg}_toe"]]
            b = [f"{leg}_{q}" for q in ("upper", "lower", "foot")]
            g = s.legs
            up = V(0, 1, 0)
            if hind:
                limb(m, "leg", p[:4], b, [(0.0, 0.070 * g, 0.075 * g, 0.075 * g), (0.5, 0.080 * g, 0.080 * g, 0.080 * g), (1.0, 0.055 * g, 0.060 * g, 0.060 * g), (1.5, 0.055 * g, 0.055 * g, 0.055 * g), (2.0, 0.030, 0.034, 0.034), (2.95, 0.026, 0.026, 0.026)], sides=6, side=up)
            else:
                limb(m, "leg", p[:4], b, [(0.0, 0.055 * g, 0.055 * g, 0.055 * g), (1.0, 0.045 * g, 0.045 * g, 0.045 * g), (2.0, 0.030, 0.030, 0.030), (2.95, 0.024, 0.024, 0.024)], sides=5, side=up)
            d = (p[4] - p[3]) * V(1, 0, 1)
            for a in (-32, 0, 32):
                a = np.radians(a)
                e = V(d[0] * np.cos(a) - d[2] * np.sin(a), 0, d[0] * np.sin(a) + d[2] * np.cos(a)) * (1.25 if hind else 1.0)
                w = np.cross(e / np.linalg.norm(e), up) * 0.028
                q = p[3] - V(0, 0.012, 0)
                m.tuft("toes", [q + w, q + V(0, 0.028, 0), q - w], q + e + V(0, 0.002, 0), f"{leg}_toe")
    if s.warts:
        for i, (x, y, z) in enumerate(((0.10, 0.45, 0.10), (-0.12, 0.44, 0.14), (0.05, 0.47, -0.03), (-0.16, 0.45, -0.02), (0.17, 0.38, 0.22), (-0.06, 0.37, 0.30), (-0.19, 0.36, 0.22), (0.18, 0.44, 0.02))):
            c, w = V(x * f, 0.04 + (y - 0.04) * h, z), 0.036
            m.tuft("wart", [c + V(w, -0.02, 0), c + V(0, -0.02, w), c + V(-w, -0.02, 0), c + V(0, -0.02, -w)], c + V(0, 0.032, 0), "body")
        for x in (-1, 1):
            c = V(x * 0.19 * f, 0.02 + 0.42 * h, -0.08)
            m.tuft("wart", [c + V(0.05, -0.02, 0), c + V(0, -0.02, 0.10), c + V(-0.05, -0.02, 0), c + V(0, -0.02, -0.07)], c + V(0, 0.035, 0), "head")
    return m


def clips(r, stride=2.2, run=3.6):
    legs = lambda hu, hl, hh, ht, fu, fl, k=1.0: {f"{a}{n}.{c}": v for n in "lr" for a, vs in (("h", (hu, hl, hh, ht)), ("f", (fu, fl, 0, 0))) for c, v in zip(("upper", "lower", "heel", "toe"), vs)}
    free = lambda v: {f"{a}{n}.free": v for a in "hf" for n in "lr"}
    still = pose({k: 0.0 for k in ("body.pitch", "body.y", "body.roll", "head.pitch", "head.yaw", "jaw", "lids")}, {"throat.size": 0.8}, free(0), legs(0, 0, 0, 0, 0, 0))
    gulp = lambda t, rate=2.0: {"throat.size": 0.28 * max(0.0, np.sin(2 * np.pi * rate * t)), "body.y": 0.006 * np.sin(np.pi * t)}
    blink = [(0.0, {"lids": 0}), (1.4, {"lids": 0}), (1.47, {"lids": 1}), (1.6, {"lids": 1}), (1.68, {"lids": 0})]
    out = [
        Clip("idle", 3.0, True, [(0.0, pose(still))] + blink, gulp), Clip("alert", 3.0, True, [(0.0, pose(still, {"body.pitch": 10, "body.y": 0.02, "head.pitch": 4}))], gulp), Clip("sleep", 4.0, True, [(0.0, pose(still, {"body.y": -0.05, "body.pitch": -6, "lids": 1}))], lambda t: gulp(t, 0.5)),
        # A call: the throat blown up round, and let down.
        Clip("howl", 1.8, False, [(0.0, still), (0.25, pose(still, {"body.pitch": 12, "throat.size": 1.45})), (0.5, pose(still, {"body.pitch": 11, "throat.size": 1.25})), (0.75, pose(still, {"body.pitch": 12, "throat.size": 1.25})), (1.3, pose(still, {"body.pitch": 11, "throat.size": 1.3})), (1.8, still)]),
        # The tongue is too quick to see: the head goes, and comes back swallowing.
        Clip("eat", 2.0, True, [(0.0, pose(still, {"body.pitch": -6, "head.pitch": -10})), (0.6, pose(still, {"body.pitch": -8, "head.pitch": -12})), (0.68, pose(still, {"body.pitch": -16, "head.pitch": -6, "jaw": 42, "body.y": 0.03})), (0.78, pose(still, {"body.pitch": -4, "head.pitch": -4, "jaw": 0, "lids": 1})), (1.2, pose(still, {"lids": 1, "head.pitch": -8})), (1.35, pose(still, {"body.pitch": -6, "head.pitch": -10})), (2.0, pose(still, {"body.pitch": -6, "head.pitch": -10}))], gulp),
        Clip("warn", 1.6, True, [(0.0, pose(still, {"body.pitch": -14, "body.y": 0.12, "body.size": 1.14, "head.pitch": 6, "jaw": 12}))], lambda t: {"body.size": 0.03 * np.sin(2 * np.pi * t / 0.8)}),
        Clip("stagger", 1.2, True, [(0.0, pose(still, {"body.y": -0.04, "jaw": 8, "lids": 0.5}))], lambda t: {"body.roll": 10 * np.sin(2 * np.pi * t / 1.2), "head.yaw": 12 * np.sin(2 * np.pi * t / 1.2 - 1)}),
    ]

    def leap(name, stride, seconds, k):
        crouch = pose(still, {"body.y": -0.04, "body.pitch": 6})
        long = legs(-118, 96, -88, -20, -52, 30)
        keys = [
            (0.0, crouch), (0.10, pose(still, {"body.pitch": 24 * k, "body.y": 0.10})), (0.24, pose(still, free(1), long, {"body.pitch": 20 * k, "body.y": 0.02, "head.pitch": -8, "lids": 0.5})), (0.50, pose(still, free(1), long, {"body.pitch": 2, "lids": 0.5})), (0.74, pose(still, free(1), legs(-30, 20, -20, 0, 34, -10), {"body.pitch": -16 * k, "head.pitch": 10})),
            (0.88, pose(still, free(0), {"body.pitch": -8, "body.y": -0.03})), (1.0, crouch),
        ]
        falls = {f"{a}{n}": 0.88 for a in "fh" for n in "lr"}
        return Clip(name, seconds, True, [(u * seconds, q) for u, q in keys], lambda t: planted(t / seconds, falls, 0.88, 0.22, stride), meta=stepping(falls, 0.22, stride))

    out += [leap("walk", stride, 0.55, 0.7), leap("gallop", run, 0.50, 1.0)]
    for name, side in (("turn_l", 1), ("turn_r", -1)):
        def shuffle(t, side=side):
            o = {"body.yaw": 6 * side}
            for leg, at in (("fl", 0.0), ("hr", 0.25), ("fr", 0.5), ("hl", 0.75)):
                u = (t / 0.6 - at) % 1.0
                k = 1 - 2 * u / 0.6 if u < 0.6 else -np.cos(np.pi * (u - 0.6) / 0.4)
                o[f"{leg}.x"], o[f"{leg}.y"] = 0.05 * side * k * (-1 if leg[0] == "f" else 1), 0.0 if u < 0.6 else 0.05 * np.sin(np.pi * (u - 0.6) / 0.4)
            return o

        out.append(Clip(name, 0.6, True, [(0.0, {"throat.size": 0.8})], shuffle, meta=stepping({}, 0, turn=0.8)))
    zero = {k: 0.0 for k in ("body.x", "body.y", "body.roll", "head.yaw", "jaw", "lids")}
    for name, x in (("flinch_r", 1), ("flinch_l", -1)):
        out.append(Clip(name, 0.34, False, [(0.0, zero), (0.05, {"body.x": 0.06 * x, "body.y": -0.06, "body.roll": -14 * x, "head.yaw": 14 * x, "jaw": 18, "lids": 1}), (0.15, {"body.x": 0.03 * x, "body.y": -0.04, "body.roll": 5 * x, "head.yaw": -6 * x, "jaw": 6, "lids": 1}), (0.34, zero)], meta={"additive": True}))
    for name, x in (("death_r", 1), ("death_l", -1)):
        none = {"all.roll": 0, "all.y": 0}
        over = pose(still, free(1), legs(-64, 46, -40, -20, -20, 24), {"all.roll": -176 * x, "all.y": 0.45, "body.pitch": 0, "jaw": 12, "lids": 1})
        out.append(Clip(name, 0.9, False, [(0.0, pose(still, none)), (0.10, pose(still, {"all.roll": 16 * x, "all.y": 0.12, "jaw": 26}, free(0.4))), (0.42, pose(over, {"all.roll": -186 * x})), (0.54, pose(over, {"all.roll": -168 * x}, legs(-50, 40, -30, -20, -10, 20))), (0.66, over), (0.9, over)], meta={"landed": 0.42}))
    return out


def dress(skin, s, slot, legend, rough=0.1):
    t = skin.t
    skin.paint(slot, steps(1.0 + 0.13 * t.normal[:, 1] + rough * clumps(t.pos, 2, 4)))
    skin.paint_decal("eye_r", ["gg", "kk"], legend)
    skin.paint_decal("eye_l", ["gg", "kk"], legend)
    for lid in ("lid_l", "lid_r"):
        skin.paint_decal(lid, ["cc", "cc"], legend)
