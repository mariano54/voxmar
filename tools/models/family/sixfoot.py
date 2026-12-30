"""Beetles and crabs: a hard body on six legs, in threes."""

import numpy as np

from kit.actions import pose
from kit.anim import Clip, wave
from kit.free import steps, stepping
from kit.xf import V

NAMES = [f"{s}{i}" for i in (1, 2, 3) for s in "lr"]
FALLS = {"l1": 0.0, "r2": 0.05, "l3": 0.10, "r1": 0.5, "l2": 0.55, "r3": 0.60}


def clips(r, stride, seconds, run, alive, tucked, threat, high, sideways=0.0, over=174, lift=0.05, height=0.3):
    """`alive(t)` what never keeps still (feelers, claws), `tucked` how it sleeps and hides,
    `threat` how it warns off. Walking `sideways` (degrees) it goes across itself."""
    out = []
    add = out.append
    add(Clip("idle", 3.0, True, [(0.0, {"body.pitch": 0})], lambda t: {**alive(t), "body.y": 0.004 * np.sin(2 * np.pi * t / 1.5)}))
    add(Clip("alert", 2.0, True, [(0.0, {"body.y": 0.03, "body.pitch": 5})], alive))
    add(Clip("warn", 2.0, True, [(0.0, threat)], alive))
    add(Clip("sleep", 4.0, True, [(0.0, tucked)], lambda t: {"body.y": 0.003 * np.sin(np.pi * t / 2)}))
    add(Clip("eat", 2.0, True, [(0.0, {"body.pitch": -8, "body.y": -0.02})], lambda t: alive(t * 1.0)))
    q = np.radians(sideways)

    def gait(name, stride, seconds, duty, k):
        def fn(t):
            p = t / seconds
            o = steps(p, FALLS, stride, duty, lift)
            if sideways:
                for leg in NAMES:
                    z = o.pop(f"{leg}.z")
                    o[f"{leg}.x"], o[f"{leg}.z"] = -z * np.sin(q), z * np.cos(q)
                o["all.yaw"] = sideways
            o.update({"body.y": wave(p, 0.006, 0.1, 2, -0.005), "body.roll": wave(p, 2.5 * k, 0.2), "body.pitch": wave(p, 1.5 * k, 0.3, 2)})
            for c, v in alive(t).items():
                o[c] = o.get(c, 0) + v
            return o

        add(Clip(name, seconds, True, [], fn, meta=stepping(FALLS, duty, stride)))

    gait("walk", stride, seconds, 0.60, 1.0)
    gait("gallop", run[0], run[1], 0.48, 1.6)
    places = {leg.name: r.at[leg.toe] / r.scale for leg in r.legs}
    for name, side in (("turn_l", 1), ("turn_r", -1)):
        add(Clip(name, 0.5, True, [], lambda t, side=side: {**steps(t / 0.5, FALLS, 0, 0.6, lift, turning=36 * side, places=places), "body.yaw": 4 * side}, meta=stepping({}, 0, turn=0.63)))
    zero = {k: 0.0 for k in ("body.x", "body.y", "body.roll", "body.yaw", "body.pitch", "head.yaw")}
    for name, x in (("flinch_r", 1), ("flinch_l", -1)):
        add(Clip(name, 0.34, False, [(0.0, zero), (0.05, {**zero, "body.x": 0.05 * x, "body.y": -0.05, "body.roll": -14 * x, "body.yaw": -10 * x}), (0.14, {**zero, "body.x": 0.03 * x, "body.y": -0.04, "body.roll": 6 * x}), (0.34, zero)], meta={"additive": True}))
    add(Clip("stagger", 1.2, True, [(0.0, {"body.y": -0.05, "body.pitch": -6})], lambda t: {**alive(t), "body.roll": 11 * np.sin(2 * np.pi * t / 1.2), "body.yaw": 9 * np.sin(2 * np.pi * t / 1.2 - 1)}))
    curl, flat = {}, {}
    for i, n in enumerate(NAMES):
        curl.update({f"{n}.free": 1, f"{n}.upper": -70 - 9 * (i % 3), f"{n}.lower": -12 - 9 * (i % 2)})
        flat.update({f"{n}.{k}": 0 for k in ("free", "upper", "lower")})
    for name, x in (("death_r", 1), ("death_l", -1)):
        end = pose(curl, {"all.roll": -over * x, "all.y": high})
        add(Clip(name, 0.95, False, [(0.0, pose(flat, {"all.roll": 0, "all.y": 0})), (0.10, pose({f"{n}.free": 0.6 for n in NAMES}, {"all.roll": 12 * x, "all.y": height * 0.4})), (0.42, pose(end, {"all.roll": -(over + 12) * x})), (0.54, pose(end, {"all.roll": -(over - 14) * x})), (0.66, pose(end, {"all.roll": -(over + 6) * x})), (0.78, end), (0.95, end)], meta={"landed": 0.42}))
    return out
