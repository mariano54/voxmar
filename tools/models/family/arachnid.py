"""Crawlers: eight arched legs about a plated body, fangs before, a swollen abdomen behind.

Measures are the cave crawler's, a body 0.3 blocks off the ground."""

import numpy as np

from kit.actions import pose
from kit.anim import Clip, wave
from kit.free import FreeRig, steps, stepping
from kit.geom import Mesh, limb, section
from kit.xf import V, unit

# Degrees round from straight ahead, and how far out and up the knee and the toe are.
LEGS = [(34, 0.40, 0.56, 0.74), (68, 0.42, 0.60, 0.72), (106, 0.42, 0.60, 0.72), (146, 0.44, 0.56, 0.80)]
# Fours: each leg moves with its neighbours' neighbours, front a little after hind.
FALLS = {}
for i in range(4):
    for j, s in enumerate("lr"):
        FALLS[f"{s}{i + 1}"] = (0.5 * ((i + j) % 2) + 0.07 * (3 - i)) % 1.0
ALL = tuple(FALLS)


def skeleton():
    r = FreeRig()
    r.bone("root", None, V(0, 0, 0), V(0, 0.1, 0))
    r.bone("body", "root", V(0, 0.31, 0.0))
    r.bone("head", "body", V(0, 0.32, -0.22), V(0, 0.30, -0.42))
    r.bone("abdomen", "body", V(0, 0.33, 0.10), V(0, 0.36, 0.60))
    for s, x in (("l", -1), ("r", 1)):
        r.bone(f"fang_{s}", "head", V(x * 0.06, 0.27, -0.36), V(x * 0.05, 0.10, -0.42))
        r.bone(f"palp_{s}", "head", V(x * 0.12, 0.27, -0.32), V(x * 0.14, 0.14, -0.50))
    for i, (round_, knee, high, out) in enumerate(LEGS):
        for s, x in (("l", -1), ("r", 1)):
            a = np.radians(round_)
            d = V(x * np.sin(a), 0, -np.cos(a))
            at = lambda k, y: d * k + V(0, y, -0.06)
            r.free_leg(f"{s}{i + 1}", "body", [at(0.15, 0.30), at(knee, high), at(out * 0.90, 0.20), at(out * 0.985, 0.045), at(out, 0.0)], hind=i > 1)
    r.lids = 0.0
    return r


def body(r, spines=1.0, abdomen=1.0, thick=1.0):
    m = Mesh()
    sec = lambda z, top, bot, half, **k: section(z, top, bot, half, **k)
    # The shield over its fore part, stepped to a ridge; the head tucked under its lip.
    m.loft("shield", [
        sec(0.16, 0.38, 0.27, 0.09, flat=0.3), sec(0.08, 0.45, 0.22, 0.17, flat=0.3, up=0.55, tuck=0.75), sec(-0.06, 0.48, 0.205, 0.215, flat=0.28, up=0.5, tuck=0.7),
        sec(-0.20, 0.455, 0.215, 0.205, flat=0.34, up=0.5, tuck=0.7), sec(-0.27, 0.42, 0.24, 0.165, flat=0.5, up=0.55, tuck=0.75),
    ], ["body"] * 5)
    m.loft("head", [sec(-0.23, 0.405, 0.23, 0.145, flat=0.6, up=0.6), sec(-0.33, 0.395, 0.225, 0.135, flat=0.66, up=0.6), sec(-0.385, 0.35, 0.235, 0.105, flat=0.72, up=0.6)], ["head"] * 3)
    # Eyes in the face's slope: a mask of them, lit from within.
    m.decal("eyes", [V(0.108, 0.385, -0.357), V(-0.108, 0.385, -0.357), V(-0.108, 0.297, -0.393), V(0.108, 0.297, -0.393)][::1], 7, 3, "head")
    k = abdomen
    ab = lambda z, top, bot, half, **q: section(0.10 + z * k, 0.33 + (top - 0.33) * k, 0.33 + (bot - 0.33) * k, half * k, **q)
    m.loft("abdomen", [
        ab(0.0, 0.38, 0.27, 0.07), ab(0.07, 0.47, 0.215, 0.155, flat=0.4, tuck=0.85), ab(0.19, 0.55, 0.17, 0.235, flat=0.36, up=0.62, tuck=0.86), ab(0.33, 0.555, 0.18, 0.245, flat=0.34, up=0.62, tuck=0.84),
        ab(0.45, 0.48, 0.235, 0.185, flat=0.36, up=0.62, tuck=0.8), ab(0.53, 0.39, 0.30, 0.075),
    ], [{"body": 0.5, "abdomen": 0.5}] + ["abdomen"] * 5)
    # Spines down the ridge of both.
    for z, y, h, bone in ((-0.13, 0.465, 0.07, "body"), (-0.01, 0.475, 0.085, "body")):
        m.tuft("spine", [V(-0.028, y, z), V(0, y, z - 0.045), V(0.028, y, z), V(0, y, z + 0.055)], V(0, y + h * spines, z + 0.075), bone)
    for z, y, h in ((0.17, 0.535, 0.10), (0.29, 0.55, 0.11), (0.41, 0.50, 0.08)):
        for x in (0,) if spines < 1.4 else (-0.55, 0.0, 0.55):
            b = V(x * 0.16 * k, 0.33 + (y - abs(x) * 0.05 - 0.33) * k, 0.10 + z * k)
            m.tuft("spine", [b + V(-0.03, 0, 0), b + V(0, 0, -0.05), b + V(0.03, 0, 0), b + V(0, 0, 0.06)], b + V(x * 0.09, h * spines, 0.085), "abdomen")
    for s, x in (("l", -1), ("r", 1)):
        o = r.at[f"fang_{s}"]
        limb(m, "fang", [o + V(0, 0.03, 0.03), o + V(x * 0.035, -0.05, -0.06), o + V(-x * 0.005, -0.17, -0.055)], [f"fang_{s}"] * 2, [(0.0, 0.035, 0.035, 0.035), (0.8, 0.032, 0.030, 0.030), (1.3, 0.020, 0.018, 0.018), (1.97, 0.003, 0.003, 0.003)], sides=4)
        o = r.at[f"palp_{s}"]
        limb(m, "palp", [o + V(0, 0.01, 0.03), o + V(x * 0.06, 0.03, -0.11), o + V(x * 0.03, -0.12, -0.19)], [f"palp_{s}"] * 2, [(0.0, 0.022, 0.022, 0.022), (1.0, 0.020, 0.020, 0.020), (1.97, 0.008, 0.008, 0.008)], sides=4)
    for leg in r.legs:
        n = leg.name
        p = [r.at[f"{n}_{b}"] for b in ("upper", "lower", "foot", "toe")] + [r.tip[f"{n}_toe"]]
        t = thick
        limb(m, f"{n}_leg", p, [f"{n}_{b}" for b in ("upper", "lower", "foot", "toe")], [
            (0.0, 0.044 * t, 0.044 * t, 0.044 * t), (0.5, 0.050 * t, 0.046 * t, 0.046 * t), (0.94, 0.036 * t, 0.038 * t, 0.038 * t), (1.12, 0.040 * t, 0.040 * t, 0.040 * t), (1.6, 0.028 * t, 0.028 * t, 0.028 * t), (1.96, 0.022 * t, 0.022 * t, 0.022 * t), (3.9, 0.004, 0.004, 0.004),
        ], sides=4, side=leg.side, soft=0.06)
        out = unit((p[1] - p[0]) * V(1, 0, 1))
        k = p[1]
        m.tuft("spine", [k + leg.side * 0.026 + V(0, 0.01, 0), k + out * 0.03, k - leg.side * 0.026 + V(0, 0.01, 0), k - out * 0.035 + V(0, 0.01, 0)], k + out * 0.045 + V(0, 0.095 * t * max(spines, 0.7), 0), f"{n}_lower")
    return m


def legs(keys="all", **k):
    """The same for several legs: `z` and the rest as given, `x` outward, `out` along the leg."""
    out = {}
    for n in ALL if keys == "all" else keys:
        i, x = int(n[1]) - 1, -1 if n[0] == "l" else 1
        a = np.radians(LEGS[i][0])
        for c, v in k.items():
            if c == "out":
                out[f"{n}.x"] = out.get(f"{n}.x", 0) + v * x * np.sin(a)
                out[f"{n}.z"] = out.get(f"{n}.z", 0) - v * np.cos(a)
            else:
                out[f"{n}.{c}"] = v * (x if c in ("x", "swing") else 1)
    return out


FRONT, SECOND = ("l1", "r1"), ("l2", "r2")
RAISED = {**legs(FRONT, free=1, upper=34, lower=26, heel=0, toe=0, swing=16), **legs(SECOND, free=1, upper=20, lower=14, heel=0, toe=0, swing=10)}
NONE = {k: 0.0 for k in RAISED}


def clips(heavy=1.0, moves=("bite",)):
    """`heavy` slows the bigger ones."""
    w = heavy**0.5
    out = []
    add = out.append

    def alive(t, more=1.0):
        a = 2 * np.pi * t
        return {"abdomen.pitch": 2.4 * np.sin(a / 2) * more, "body.y": 0.006 * np.sin(a / 2 + 0.6), "palp_l.pitch": 9 * np.sin(a * 1.5), "palp_r.pitch": 9 * np.sin(a * 1.5 + 2.2), "fang_l.roll": 3 * np.sin(a), "fang_r.roll": -3 * np.sin(a)}

    tap = [(0.0, {"l1.y": 0, "r2.y": 0, "body.yaw": 0}), (1.0, {"l1.y": 0}), (1.12, {"l1.y": 0.09}), (1.22, {"l1.y": 0}), (1.32, {"l1.y": 0.07}), (1.42, {"l1.y": 0}), (2.6, {"r2.y": 0}), (2.72, {"r2.y": 0.08}), (2.84, {"r2.y": 0}), (2.2, {"body.yaw": 5}), (3.3, {"body.yaw": -4})]
    add(Clip("idle", 4.0, True, tap, alive))

    # Cleaning a foreleg through its fangs.
    def cleaning(t):
        on = np.clip(t / 0.35, 0, 1) * np.clip((2.4 - t) / 0.35, 0, 1)
        a = 2 * np.pi * t * 2.2
        return {"l1.free": on, "l1.upper": on * (6 + 9 * np.sin(a)), "l1.lower": on * (-52 + 14 * np.sin(a + 0.8)), "l1.swing": on * 38, "fang_l.roll": on * 9 * np.sin(a), "head.pitch": on * -7}

    add(Clip("paw", 2.4, False, [(0.0, {"body.roll": 0}), (0.4, {"body.roll": 4}), (2.0, {"body.roll": 4}), (2.4, {"body.roll": 0})], lambda t: {**alive(t), **cleaning(t)}))

    add(Clip("alert", 1.6, True, [(0.0, pose({"body.y": 0.07, "body.pitch": 7, "l1.y": 0.10, "l1.free": 0, "abdomen.pitch": -6}, legs(out=-0.03)))], lambda t: alive(t, 0.4)))
    # Warning off: up on six legs, its forelegs spread high, fangs apart, swaying.
    threat = pose(RAISED, {"body.pitch": 24, "body.y": 0.07, "body.z": 0.05, "head.pitch": -10, "abdomen.pitch": 8, "fang_l.roll": -26, "fang_r.roll": 26, "fang_l.pitch": 24, "fang_r.pitch": 24})

    def swaying(t):
        a = 2 * np.pi * t / 1.6
        o = {"body.yaw": 7 * np.sin(a), "body.roll": 4 * np.sin(a + 0.7), "l1.upper": 7 * np.sin(a * 2), "r1.upper": 7 * np.sin(a * 2 + 1.4), "l2.upper": 5 * np.sin(a * 2 + 0.7), "r2.upper": 5 * np.sin(a * 2 + 2.1)}
        o["fang_l.roll"], o["fang_r.roll"] = -5 * np.sin(a * 4), 5 * np.sin(a * 4)
        return o

    add(Clip("warn", 1.6, True, [(0.0, threat)], swaying))
    add(Clip("sleep", 4.0, True, [(0.0, pose({"body.y": -0.15, "body.pitch": -3, "head.pitch": -14, "abdomen.pitch": 6}, legs(out=-0.20)))], lambda t: {"abdomen.pitch": 2 * np.sin(np.pi * t / 2)}))

    def gait(name, stride, seconds, duty, lift, bob, low):
        def fn(t):
            p = t / seconds
            o = steps(p, FALLS, stride, duty, lift)
            o.update({"body.y": wave(p, bob, 0.1, 2, low), "body.roll": wave(p, 2.2, 0.2), "body.yaw": wave(p, 2.6, 0.45), "body.pitch": wave(p, 1.4, 0.3, 2, -2), "abdomen.yaw": wave(p, 6, 0.7), "abdomen.pitch": wave(p, 3, 0.2, 2, -3), "palp_l.pitch": wave(p, 10, 0.1, 2), "palp_r.pitch": wave(p, 10, 0.4, 2)})
            return o

        add(Clip(name, seconds, True, [], fn, meta=stepping(FALLS, duty, stride)))

    gait("walk", 0.50, 0.40 * w, 0.60, 0.10, 0.008, -0.01)
    gait("gallop", 0.95, 0.24 * w, 0.46, 0.14, 0.016, -0.05)
    toes = {}

    def turning(side):
        def fn(t):
            o = steps(t / (0.42 * w), FALLS, 0, 0.6, 0.08, turning=38 * side, places=toes)
            o.update({"body.yaw": 7 * side, "abdomen.yaw": -9 * side})
            return o

        return fn

    for name, side in (("turn_l", 1), ("turn_r", -1)):
        add(Clip(name, 0.42 * w, True, [], turning(side), meta=stepping({}, 0, turn=0.66)))

    # The bite: rocked back on its hinds with its fangs spread (the tell), then thrown
    # forward onto them.
    still = pose(NONE, {"body.pitch": 0, "body.y": 0, "body.z": 0, "head.pitch": 0, "abdomen.pitch": 0, "fang_l.roll": 0, "fang_r.roll": 0, "fang_l.pitch": 0, "fang_r.pitch": 0})
    spread = {"fang_l.roll": -34, "fang_r.roll": 34, "fang_l.pitch": 34, "fang_r.pitch": 34}
    add(Clip("bite", 1.0, False, [
        (0.0, still), (0.22, pose(threat, spread, {"body.z": 0.16, "body.pitch": 27, "body.y": -0.01})), (0.34, pose(threat, spread, {"body.z": 0.19, "body.pitch": 31, "body.y": -0.02, "abdomen.pitch": 14})),
        (0.43, pose(legs(FRONT, free=0.3, upper=0, lower=0, z=-0.10, y=0.10), legs(SECOND, free=0), spread, {"body.z": -0.20, "body.pitch": 4, "body.y": 0.0, "head.pitch": 8})),
        (0.47, pose({"body.z": -0.24, "body.pitch": -13, "body.y": -0.07, "head.pitch": -12, "fang_l.roll": 6, "fang_r.roll": -6, "fang_l.pitch": -16, "fang_r.pitch": -16, "abdomen.pitch": -12}, legs(FRONT, free=0, z=-0.10, y=0))),
        (0.60, pose(NONE, {"body.z": -0.17, "body.pitch": -9, "body.y": -0.06, "abdomen.pitch": 5})), (0.80, pose({"body.z": -0.07, "body.pitch": -4, "body.y": -0.04, "fang_l.pitch": 0, "fang_r.pitch": 0}, legs(FRONT, z=0))), (1.0, still),
    ], meta={"strike": 0.38, "recover": 0.52}))
    if "slam" in moves:
        # Right up over you on four legs, holding, trembling; then the whole of it down.
        high = pose(legs(FRONT, free=1, upper=52, lower=40, swing=10), legs(SECOND, free=1, upper=44, lower=34, swing=6), spread, {"body.pitch": 58, "body.y": 0.22, "body.z": 0.10, "head.pitch": -30, "abdomen.pitch": -34})
        shiver = lambda t: {"body.roll": 1.8 * np.sin(2 * np.pi * 14 * t) * (0.35 < t < 0.82), "l1.upper": 3 * np.sin(2 * np.pi * 11 * t) * (0.35 < t < 0.82)}
        add(Clip("slam", 1.7, False, [
            (0.0, still), (0.14, pose({"body.y": -0.09, "body.pitch": -6, "body.z": 0.04}, NONE)), (0.42, high), (0.80, pose(high, {"body.pitch": 64, "body.y": 0.26, "body.z": 0.14})),
            (0.90, pose(legs(FRONT + SECOND, free=0, y=0.10, z=-0.14), {"body.pitch": 6, "body.y": 0.04, "body.z": -0.12, "abdomen.pitch": 10})),
            (0.95, pose(legs(FRONT + SECOND, free=0, y=0.0, out=0.10), {"body.pitch": -12, "body.y": -0.19, "body.z": -0.14, "head.pitch": -6, "abdomen.pitch": -24, "fang_l.pitch": 0, "fang_r.pitch": 0, "fang_l.roll": 0, "fang_r.roll": 0})),
            (1.05, {"body.y": -0.12, "body.pitch": -7, "abdomen.pitch": 6}), (1.35, pose(legs(FRONT + SECOND, free=0, out=0.05), {"body.y": -0.12, "body.pitch": -6, "body.z": -0.07, "abdomen.pitch": 0})), (1.7, pose(still, legs(FRONT + SECOND, out=0, y=0))),
        ], shiver, meta={"strike": 0.86, "recover": 1.10}))
    if "spit" in moves:
        # Half up, its abdomen curled under and swelling; then its head thrown forward.
        load = pose(legs(FRONT, free=1, upper=30, lower=10, swing=26), {"body.pitch": 34, "body.y": 0.12, "body.z": 0.08, "head.pitch": 6, "abdomen.pitch": 62, "abdomen.size": 1.10}, spread)
        add(Clip("spit", 1.3, False, [
            (0.0, pose(still, {"abdomen.size": 1})), (0.35, load), (0.62, pose(load, {"abdomen.pitch": 72, "abdomen.size": 1.17, "body.z": 0.13, "head.pitch": 14})),
            (0.72, pose(legs(FRONT, free=0.6, upper=12, lower=0, swing=20), {"body.pitch": 10, "body.y": 0.05, "body.z": -0.10, "head.pitch": -16, "abdomen.pitch": 34, "abdomen.size": 0.94})), (0.86, {"body.pitch": 6, "abdomen.pitch": 20, "abdomen.size": 0.97, "head.pitch": -8}), (1.3, pose(still, {"abdomen.size": 1})),
        ], meta={"strike": 0.68, "recover": 0.82}))

    zero = {"body.x": 0, "body.y": 0, "body.roll": 0, "body.yaw": 0, "body.pitch": 0, "abdomen.yaw": 0, "abdomen.pitch": 0, "head.yaw": 0, "fang_l.roll": 0, "fang_r.roll": 0}
    for name, x in (("flinch_r", 1), ("flinch_l", -1)):
        add(Clip(name, 0.38, False, [
            (0.0, zero), (0.045, {"body.x": 0.07 * x / w, "body.y": -0.06, "body.roll": -15 * x / w, "body.yaw": -9 * x, "body.pitch": 6, "abdomen.yaw": 16 * x, "abdomen.pitch": -14, "head.yaw": 14 * x, "fang_l.roll": -20, "fang_r.roll": 20}),
            (0.13, {"body.x": 0.06 * x / w, "body.y": -0.07, "body.roll": -11 * x / w, "body.yaw": -6 * x, "body.pitch": 2, "abdomen.yaw": -10 * x, "abdomen.pitch": 9, "head.yaw": -8 * x, "fang_l.roll": -14, "fang_r.roll": 14}), (0.38, zero),
        ], meta={"additive": True}))

    def reeling(t):
        a = 2 * np.pi * t / 1.2
        return {"body.x": 0.05 * np.sin(a), "body.roll": 12 * np.sin(a + 0.4), "body.yaw": 8 * np.sin(a - 0.6), "abdomen.yaw": 14 * np.sin(a - 1.2), "head.yaw": 12 * np.sin(a - 1.0), "l1.y": 0.05 * max(0, np.sin(a)), "r1.y": 0.05 * max(0, -np.sin(a))}

    add(Clip("stagger", 1.2, True, [(0.0, pose({"body.y": -0.12, "body.pitch": -8, "head.pitch": -14, "fang_l.roll": -16, "fang_r.roll": 16}, legs(out=0.09)))], reeling))
    # Killed: thrown up and over onto its back, its legs folding in over it, a last twitch.
    curl = {}
    for i, n in enumerate(ALL):
        curl.update({f"{n}.free": 1, f"{n}.upper": -82 - 6 * (i % 3), f"{n}.lower": -4 - 9 * (i % 4), f"{n}.heel": -20, f"{n}.toe": -20})
    flat = {f"{n}.{k}": 0 for n in ALL for k in ("free", "upper", "lower", "heel", "toe")}
    for name, x in (("death_r", 1), ("death_l", -1)):
        end = pose(curl, {"all.roll": -176 * x, "all.y": 0.52, "all.x": 0.10 * x, "abdomen.pitch": 16, "head.pitch": 20, "body.y": 0})
        splay = {f"{n}.{k}": v for n in ALL for k, v in (("free", 1), ("upper", 20), ("lower", 24))}
        add(Clip(name, 1.1, False, [
            (0.0, pose(flat, {"all.roll": 0, "all.y": 0, "all.x": 0, "abdomen.pitch": 0, "head.pitch": 0, "body.y": 0})), (0.10, pose(splay, {"all.roll": -14 * x, "all.y": 0.16, "all.x": 0.02 * x, "abdomen.pitch": -22, "body.y": 0.03})),
            (0.30, pose(splay, {"all.roll": -104 * x, "all.y": 0.52, "all.x": 0.14 * x, "abdomen.pitch": -10})), (0.46, pose(splay, {"all.roll": -186 * x, "all.y": 0.50, "all.x": 0.10 * x, "abdomen.pitch": 26})),
            (0.66, pose(end, {"all.roll": -172 * x})), (0.78, pose(end, {"l2.lower": -60, "r3.lower": -66})), (0.86, end), (1.1, end),
        ], meta={"landed": 0.46}))
    return out, toes


def finish(r, made):
    """The clips, now it is known where the feet stand."""
    clips, toes = made
    toes.update({leg.name: r.at[leg.toe] / r.scale for leg in r.legs})
    return clips
