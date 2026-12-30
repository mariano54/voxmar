"""The wisp: a flame with a face. A white heart in a veil of violet light, a crown of
tongues that lick upward, shards of itself circling."""

import numpy as np

from family.winged import ZERO, hovering, struck
from kit.actions import pose
from kit.anim import Clip
from kit.free import FreeRig
from kit.geom import Mesh
from kit.model import Model
from kit.skin import Skin, clumps, steps
from kit.xf import V

VEIL, INNER, CORE, DEEP, EYE = range(5)
PALETTE = [
    {"name": "veil", "of": 0, "tint": [0.80, 0.72, 1.0], "glow": 0.85}, {"name": "inner", "of": 0, "glow": 1.0}, {"name": "core", "rgb": [255, 252, 255], "glow": 1.0},
    {"name": "deep", "of": 1, "tint": [0.62, 0.52, 0.94], "glow": 0.8}, {"name": "eye", "rgb": [44, 26, 96]},
]
COLOURS = [[232, 214, 255], [200, 180, 255]]
H = 0.36


def make():
    r = FreeRig()
    r.bone("root", None, V(0, 0, 0), V(0, 0.05, 0))
    r.bone("body", "root", V(0, H, 0))
    r.bone("head", "body", V(0, H, -0.02), V(0, H, -0.2))
    r.bone("lids", "head", V(0, H + 0.02, -0.12))
    r.bone("tail1", "body", V(0, H - 0.10, 0.0))
    r.bone("tail2", "tail1", V(0, H - 0.20, 0.0), V(0, H - 0.32, 0.0))
    r.bone("flame1", "body", V(0, H + 0.10, 0))
    r.bone("flame2", "flame1", V(0, H + 0.21, 0.01), V(0, H + 0.36, 0.02))
    r.bone("orbit", "body", V(0, H, 0), V(0, H + 0.1, 0))
    r.lids = 0.0
    m = Mesh()
    ring = lambda y, w, k=7, z=0.0, turn=0.0: np.array([V(np.cos(q + turn) * w, H + y, np.sin(q + turn) * w + z) for q in np.arange(k) * 2 * np.pi / k])
    m.loft("body", [ring(-0.33, 0.006), ring(-0.22, 0.040, turn=0.3), ring(-0.12, 0.098, turn=0.15), ring(-0.02, 0.142), ring(0.07, 0.132, turn=-0.1), ring(0.14, 0.085, turn=-0.25), ring(0.19, 0.05, turn=-0.4)], ["tail2", {"tail1": 0.5, "tail2": 0.5}, {"tail1": 0.6, "body": 0.4}, "head", "head", {"head": 0.4, "flame1": 0.6}, "flame1"])
    m.loft("flame", [ring(0.16, 0.052, 5), ring(0.24, 0.040, 5, 0.012, 0.4), ring(0.38, 0.003, 5, 0.03, 0.8)], ["flame1", "flame2", "flame2"])
    for i, a in enumerate((0.6, 1.9, 3.2, 4.4, 5.5)):
        d = V(np.cos(a), 0, np.sin(a))
        b = V(0, H + 0.10, 0) + d * 0.085
        s = np.cross(d, V(0, 1, 0)) * 0.036
        m.tuft("flame", [b - s, b + d * 0.026, b + s, b - d * 0.026], b + d * 0.055 + V(0, 0.13 + 0.03 * (i % 2), 0), {"flame1": 0.7, "head": 0.3})
    for i in range(4):
        a = i * np.pi / 2 + 0.3
        c = V(np.cos(a) * 0.25, H + (0.05, -0.08, 0.10, -0.03)[i], np.sin(a) * 0.25)
        for up in (0.040, -0.052):
            m.tuft("shard", [c + V(0.018, 0, 0), c + V(0, 0, 0.018), c + V(-0.018, 0, 0), c + V(0, 0, -0.018)], c + V(0, up, 0), "orbit")
    for x in (-1, 1):
        q = [V(x * 0.075, H + 0.050, -0.128), V(x * 0.030, H + 0.050, -0.146), V(x * 0.030, H - 0.020, -0.148), V(x * 0.075, H - 0.020, -0.130)]
        m.decal("eye" + ("_r" if x > 0 else "_l"), q if x > 0 else [q[1], q[0], q[3], q[2]], 1, 2, "head")
    skin = Skin(m)
    t = skin.t
    p, part, n = t.pos, t.part, t.normal
    y = p[:, 1] - H
    f = np.hypot(p[:, 0], (y - 0.0)) + 0.5 * np.clip(p[:, 2] + 0.05, 0, 1) + 0.03 * clumps(p, 3, 3)
    slot = np.where(f < 0.075, CORE, np.where(f < 0.125, INNER, VEIL))
    slot = np.where((y < -0.17) | (part == "flame") & (y > 0.27), DEEP, slot)
    slot = np.where((part == "flame") & (y < 0.18), INNER, slot)
    slot = np.where(part == "shard", np.where(n[:, 1] > 0, CORE, DEEP), slot)
    skin.paint(slot, steps(1.0 + 0.08 * n[:, 1]))
    for e in ("eye_l", "eye_r"):
        skin.paint_decal(e, ["k", "k"], {"k": (EYE, 1.0)})

    def lick(t, s, k=1.0):
        a = 2 * np.pi * t / s
        return {"body.y": 0.030 * k * np.sin(a), "tail1.pitch": 10 * k * np.sin(a - 0.8), "tail2.pitch": 20 * k * np.sin(a - 1.7), "tail1.roll": 8 * k * np.sin(2 * a), "tail2.roll": 16 * k * np.sin(2 * a - 0.9), "flame1.roll": 8 * np.sin(2 * a + 1), "flame2.roll": 17 * np.sin(2 * a), "flame2.pitch": 14 * np.sin(3 * a), "flame1.size": 0.07 * np.sin(4 * a), "orbit.yaw": 360 * t / s, "orbit.y": 0.02 * np.sin(2 * a), "head.yaw": 8 * np.sin(a + 1)}

    one = {"flame1.size": 1.0, "orbit.size": 1.0, "body.size": 1.0}
    clips = [
        hovering("idle", 3.0, 1, lambda t: lick(t, 3.0), one), hovering("fly", 1.0, 1, lambda t: lick(t, 1.0, 0.7), {**one, "body.pitch": -16, "tail1.pitch": 26, "tail2.pitch": 30, "flame1.pitch": 30, "flame2.pitch": 20}),
        hovering("alert", 1.5, 1, lambda t: lick(t, 1.5, 0.6), {**one, "flame1.size": 1.25, "body.y": 0.04}), hovering("sleep", 4.0, 1, lambda t: lick(t, 4.0, 0.5), {"flame1.size": 0.5, "orbit.size": 0.6, "body.size": 0.82, "body.y": -0.10}),
        hovering("stagger", 1.0, 1, lambda t: {**lick(t, 1.0, 2.0), "body.roll": 20 * np.sin(2 * np.pi * t)}, {**one, "flame1.size": 0.6}),
        # A bow and a whirl.
        Clip("look", 2.0, False, [(0.0, {**one, "body.yaw": 0, "head.pitch": 0, "body.y": 0}), (0.4, {"body.yaw": 0, "head.pitch": -20, "body.y": -0.05}), (1.3, {"body.yaw": 360, "head.pitch": 10, "body.y": 0.10}), (2.0, {**one, "body.yaw": 360, "head.pitch": 0, "body.y": 0})], lambda t: lick(t, 2.0)),
    ]
    clips += struck(0.09, 16)
    for name in ("death_r", "death_l"):
        # It gutters: flares, shrinks to a spark, and is out.
        clips.append(Clip(name, 0.9, False, [(0.0, {**one, "body.y": 0}), (0.10, {"body.size": 1.25, "flame1.size": 1.5, "orbit.size": 1.7, "body.y": 0.05}), (0.42, {"body.size": 0.34, "flame1.size": 0.5, "orbit.size": 0.4, "body.y": -0.16}), (0.9, {"body.size": 0.10, "flame1.size": 0.3, "orbit.size": 0.1, "body.y": -0.24})], lambda t: {"orbit.yaw": 500 * t, "body.yaw": 300 * t}, meta={"landed": 0.42}))
    return Model("wisp", r, m, skin, PALETTE, COLOURS, clips)
