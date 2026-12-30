"""Things that never land: bats and moths, and wisps, which have no wings at all. They hang
in the air at the height their bones are given."""

import numpy as np

from kit.actions import pose
from kit.anim import Clip
from kit.xf import V

ZERO = {k: 0.0 for k in ("body.pitch", "body.roll", "body.yaw", "body.x", "body.y", "body.z", "head.pitch", "head.yaw", "head.roll", "jaw", "ears", "lids")}


def membrane(m, part, frame, bones, back=None):
    """A wing's skin: a strip of quads between the leading `frame` and the trailing `back`
    points, both sides of it drawn."""
    top = [m.vert(p + V(0, 0.004, 0), w) for p, w in zip(frame, bones)]
    low = [m.vert(p + V(0, 0.004, 0), w) for p, w in zip(back, bones)]
    topb = [m.vert(p - V(0, 0.004, 0), w) for p, w in zip(frame, bones)]
    lowb = [m.vert(p - V(0, 0.004, 0), w) for p, w in zip(back, bones)]
    for i in range(len(frame) - 1):
        for (a, b, c, d), up in (((top[i], top[i + 1], low[i + 1], low[i]), 1), ((topb[i], topb[i + 1], lowb[i + 1], lowb[i]), -1)):
            for t in ((a, b, c), (a, c, d)):
                A, B, C = (m.verts[q] for q in t)
                if np.cross(B - A, C - A)[1] * up < 0:
                    t = (t[0], t[2], t[1])
                m.tri(*t, part, "y+" if up > 0 else "y-")


def flaps(p, size=(46, 34), up=8, bones=("wing1", "wing2")):
    """A wingbeat at phase `p`: down with the wing open, up with it folding, the tip after
    the root."""
    a = 2 * np.pi * p
    root = up + size[0] * np.cos(a)
    tip = size[1] * np.cos(a - 1.15) - 6
    o = {}
    for s, x in (("l", -1), ("r", 1)):
        o[f"{bones[0]}_{s}.roll"] = x * root
        o[f"{bones[1]}_{s}.roll"] = x * tip
    return o


def hovering(name, seconds, beats, fn, base=None, **k):
    """A loop with a whole number of wingbeats in it."""

    def more(t):
        o = {**k.get("wings", lambda p: {})((t / seconds * beats) % 1.0)}
        for c, v in fn(t).items():
            o[c] = o.get(c, 0.0) + v
        return o

    return Clip(name, seconds, True, [], more, dict(base or {}))


def struck(size=0.07, turn=24):
    out = []
    for name, x in (("flinch_r", 1), ("flinch_l", -1)):
        out.append(Clip(name, 0.36, False, [(0.0, ZERO), (0.05, {**ZERO, "body.x": size * x, "body.y": -size, "body.roll": -turn * x, "body.yaw": -turn * 0.6 * x, "head.pitch": 14}), (0.14, {**ZERO, "body.x": size * 0.8 * x, "body.y": -size * 0.8, "body.roll": turn * 0.5 * x, "head.pitch": -8}), (0.36, ZERO)], meta={"additive": True}))
    return out


def dropped(high, fold, spin=170, lies=0.03, wings=("wing1", "wing2")):
    """Killed in the air: folds, tumbles, and lies where it falls."""
    out = []
    for name, x in (("death_r", 1), ("death_l", -1)):
        z = {k: 0.0 for k in fold}
        end = pose(fold, {"all.roll": spin * x, "all.y": lies + (high if abs(spin) > 90 else -high), "body.pitch": 0, "jaw": 14, "lids": 1})
        out.append(Clip(name, 0.9, False, [
            (0.0, pose(z, {"all.roll": 0, "all.y": 0, "body.pitch": 0, "jaw": 0, "lids": 0})), (0.10, pose(z, {"all.roll": 22 * x, "all.y": 0.05, "body.pitch": 30, "jaw": 24})), (0.42, end), (0.54, pose(end, {"all.y": end["all.y"] + 0.03, "all.roll": (spin - 9) * x})), (0.66, end), (0.9, end),
        ], meta={"landed": 0.42}))
    return out
