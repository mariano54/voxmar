"""The sporeling: a mushroom that got up. It bounces on two stub feet under a cap that lights
the ground, two dots for eyes."""

import numpy as np

from kit.actions import pose
from kit.anim import Clip
from kit.free import FreeRig, planted, stepping
from kit.geom import Mesh, limb, section
from kit.model import Model
from kit.skin import Skin, clumps, steps
from kit.xf import V

STEM, CAP, SPOT, GILL, EYE, BLUSH = range(6)
PALETTE = [{"name": "stem", "of": 0}, {"name": "cap", "of": 1, "glow": 0.22}, {"name": "spot", "rgb": [252, 236, 255], "glow": 0.9}, {"name": "gill", "rgb": [226, 170, 250], "glow": 0.8}, {"name": "eye", "rgb": [44, 28, 52]}, {"name": "blush", "rgb": [236, 168, 170]}]
COLOURS = [[232, 222, 202], [160, 88, 204]]


def make():
    r = FreeRig()
    r.bone("root", None, V(0, 0, 0), V(0, 0.05, 0))
    r.bone("body", "root", V(0, 0.09, 0))
    r.bone("head", "body", V(0, 0.27, -0.004), V(0, 0.36, 0))
    r.bone("cap", "head", V(0, 0.32, 0), V(0, 0.5, 0))
    r.bone("lids", "head", V(0, 0.24, -0.06))
    for s, x in (("l", -1), ("r", 1)):
        r.bone(f"arm1_{s}", "body", V(x * 0.10, 0.22, -0.01), V(x * 0.16, 0.14, -0.03))
        r.free_leg(f"h{s}", "body", [V(x * 0.055, 0.11, 0.0), V(x * 0.060, 0.075, -0.012), V(x * 0.060, 0.040, 0.0), V(x * 0.060, 0.016, -0.015), V(x * 0.062, 0.008, -0.07)], hind=True)
    r.lids = 0.0
    m = Mesh()
    ring = lambda y, w, k=8, z=0.0: np.array([V(np.cos(q) * w, y, np.sin(q) * w + z) for q in np.arange(k) * 2 * np.pi / k + np.pi / 8])
    m.loft("stem", [ring(0.06, 0.075), ring(0.10, 0.118), ring(0.18, 0.115), ring(0.27, 0.092), ring(0.34, 0.075)], ["body", "body", {"body": 0.6, "head": 0.4}, "head", {"head": 0.5, "cap": 0.5}])
    m.loft("cap", [ring(0.325, 0.07), ring(0.300, 0.20), ring(0.315, 0.232), ring(0.375, 0.215), ring(0.445, 0.145), ring(0.480, 0.05)], ["cap"] * 6, caps=(False, True))
    for x in (-1, 1):
        n = "l" if x < 0 else "r"
        q = [V(x * 0.066, 0.245, -0.104), V(x * 0.034, 0.245, -0.110), V(x * 0.034, 0.185, -0.119), V(x * 0.066, 0.185, -0.112)]
        m.decal(f"eye_{n}", q if x > 0 else [q[1], q[0], q[3], q[2]], 1, 2, "head")
        o = r.at[f"arm1_{n}"]
        limb(m, "arm", [o, o + V(x * 0.055, -0.045, -0.015), o + V(x * 0.075, -0.095, -0.035)], [f"arm1_{n}"] * 2, [(0.0, 0.026, 0.026, 0.026), (1.0, 0.026, 0.026, 0.026), (1.95, 0.016, 0.016, 0.016)], sides=5)
        foot = lambda z, top, half: section(z, top, 0.0, half, flat=0.6, base=0.95, x=x * 0.062)
        m.loft("foot", [foot(0.030, 0.045, 0.030), foot(-0.020, 0.062, 0.044), foot(-0.070, 0.030, 0.036)], [f"h{n}_foot", f"h{n}_toe", f"h{n}_toe"])
        limb(m, "foot", [r.at[f"h{n}_{b}"] for b in ("upper", "lower", "foot", "toe")], [f"h{n}_{b}" for b in ("upper", "lower", "foot")], [(0.0, 0.036, 0.036, 0.036), (2.9, 0.034, 0.034, 0.034)], sides=5)
    skin = Skin(m)
    t = skin.t
    p, part, nrm = t.pos, t.part, t.normal
    slot = np.zeros(len(p), int)
    cap = part == "cap"
    a = np.arctan2(p[:, 2], p[:, 0])
    under = cap & (nrm[:, 1] < -0.2)
    slot = np.where(cap, CAP, slot)
    for i, (u, y, s) in enumerate(((0.3, 0.40, 0.042), (1.5, 0.36, 0.036), (2.4, 0.42, 0.045), (3.6, 0.37, 0.040), (4.7, 0.40, 0.046), (5.6, 0.36, 0.034), (0.9, 0.465, 0.036))):
        c = V(np.cos(u), 0, np.sin(u)) * np.interp(y, [0.31, 0.375, 0.445, 0.48], [0.23, 0.215, 0.145, 0.05]) + V(0, y, 0)
        slot = np.where(cap & ~under & (np.linalg.norm(p - c, axis=1) < s), SPOT, slot)
    slot = np.where(under, np.where(np.mod(a * 9 / np.pi, 1) < 0.5, GILL, STEM), slot)
    slot = np.where((part == "stem") & (np.abs(np.abs(p[:, 0]) - 0.078) < 0.018) & (np.abs(p[:, 1] - 0.178) < 0.013) & (p[:, 2] < -0.05), BLUSH, slot)
    skin.paint(slot, steps(1.0 + 0.13 * nrm[:, 1] + 0.09 * clumps(p, 3, 4)))
    for e in ("eye_l", "eye_r"):
        skin.paint_decal(e, ["k", "k"], {"k": (EYE, 1.0)})
    sway = lambda t, s=3.0, k=1.0: {"body.roll": 4 * k * np.sin(2 * np.pi * t / s), "cap.roll": -5 * k * np.sin(2 * np.pi * t / s - 0.7), "cap.pitch": 3 * k * np.sin(4 * np.pi * t / s), "arm1_l.roll": 8 * k * np.sin(4 * np.pi * t / s), "arm1_r.roll": -8 * k * np.sin(4 * np.pi * t / s + 0.8)}
    one = {"cap.size": 1.0, "body.y": 0, "body.pitch": 0, "head.pitch": 0, "cap.y": 0}

    def hop(name, seconds, stride, k):
        air = {f"h{n}.free": 1 for n in "lr"}
        keys = [
            (0.0, pose(one, {"body.y": -0.045 * min(k, 1.0), "cap.y": -0.012, "head.pitch": -5, "arm1_l.roll": 10, "arm1_r.roll": -10, "hl.free": 0, "hr.free": 0})), (0.14, pose(one, {"hl.free": 0, "hr.free": 0, "body.y": 0.015, "body.pitch": -9 * k, "hl.heel": -26, "hr.heel": -26})),
            (0.34, pose(one, air, {"body.y": 0.02, "body.pitch": -4 * k, "cap.y": -0.016, "arm1_l.roll": -58, "arm1_r.roll": 58, "hl.upper": -14, "hr.upper": -20, "hl.heel": -20, "hr.heel": -20})), (0.66, pose(one, air, {"body.y": 0.0, "body.pitch": 7 * k, "cap.y": 0.020, "arm1_l.roll": -78, "arm1_r.roll": 78, "hl.upper": 16, "hr.upper": 10, "hl.heel": 8, "hr.heel": 8})),
            (0.92, pose(one, {"hl.free": 0, "hr.free": 0, "body.y": 0.0, "cap.y": 0.016, "hl.heel": 0, "hr.heel": 0})), (1.0, pose(one, {"body.y": -0.045 * min(k, 1.0), "cap.y": -0.012, "head.pitch": -5, "arm1_l.roll": 10, "arm1_r.roll": -10, "hl.free": 0, "hr.free": 0})),
        ]
        return Clip(name, seconds, True, [(u * seconds, q) for u, q in keys], lambda t: planted(t / seconds, ("hl", "hr"), 0.92, 0.20, stride), meta=stepping({"hl": 0.92, "hr": 0.92}, 0.2, stride))

    zero = {q: 0.0 for q in ("body.x", "body.y", "body.roll", "body.pitch", "cap.roll", "cap.y", "head.roll", "arm1_l.roll", "arm1_r.roll")}
    clips = [
        Clip("idle", 3.0, True, [(0.0, one)], sway), Clip("alert", 3.0, True, [(0.0, pose(one, {"body.y": 0.012, "cap.y": 0.02, "arm1_l.roll": -40, "arm1_r.roll": 40}))], lambda t: sway(t, 3.0, 0.4)),
        Clip("sleep", 4.0, True, [(0.0, pose(one, {"body.y": -0.055, "cap.y": -0.05, "cap.pitch": 10, "head.pitch": -10}))], lambda t: {"cap.size": 0.02 * np.sin(np.pi * t / 2)}),
        Clip("shake", 1.4, False, [(0.0, one), (0.3, pose(one, {"cap.y": -0.02})), (1.4, one)], lambda t: {"cap.yaw": 26 * np.sin(2 * np.pi * 5 * t) * np.sin(np.pi * np.clip(t / 1.4, 0, 1)), "body.yaw": -9 * np.sin(2 * np.pi * 5 * t) * np.sin(np.pi * np.clip(t / 1.4, 0, 1))}),
        Clip("stagger", 1.2, True, [(0.0, one)], lambda t: sway(t, 1.2, 3.4)), hop("walk", 0.40, 0.42, 1.0), hop("gallop", 0.34, 0.95, 1.5),
    ]
    for n, x in (("flinch_r", 1), ("flinch_l", -1)):
        clips.append(Clip(n, 0.36, False, [(0.0, zero), (0.05, pose(zero, {"body.x": 0.03 * x, "body.y": -0.03, "body.roll": -16 * x, "cap.roll": 22 * x, "cap.y": 0.02, "arm1_l.roll": -40, "arm1_r.roll": 40})), (0.15, pose(zero, {"body.x": 0.02 * x, "body.roll": 7 * x, "cap.roll": -14 * x})), (0.36, zero)], meta={"additive": True}))
    for n, x in (("death_r", 1), ("death_l", -1)):
        end = pose(one, {"all.roll": -92 * x, "all.y": 0.16, "all.x": 0.14 * x, "cap.y": -0.02, "arm1_l.roll": -50, "arm1_r.roll": 50, "hl.free": 1, "hr.free": 1, "hl.upper": 14, "hr.upper": -14})
        clips.append(Clip(n, 0.9, False, [(0.0, pose(one, {"all.roll": 0, "all.y": 0, "all.x": 0, "hl.free": 0, "hr.free": 0})), (0.10, pose(one, {"all.roll": 10 * x, "all.y": 0.06, "cap.y": 0.04, "arm1_l.roll": -90, "arm1_r.roll": 90})), (0.42, pose(end, {"all.roll": -104 * x})), (0.54, pose(end, {"all.roll": -82 * x})), (0.66, end), (0.9, end)], meta={"landed": 0.42}))
    return Model("sporeling", r, m, skin, PALETTE, COLOURS, clips)
