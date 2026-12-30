"""The crystal beetle: a gem on legs, points of clear crystal growing out of its back."""

import numpy as np

from family import sixfoot
from kit.free import FreeRig
from kit.geom import Mesh, limb, section
from kit.model import Model
from kit.skin import Skin, clumps, steps
from kit.xf import V, unit

SHELL, DEEP, CRYSTAL, LIGHT, EYE, LEG = range(6)
PALETTE = [
    {"name": "shell", "of": 1, "glow": 0.10}, {"name": "deep", "of": 1, "tint": [0.55, 0.60, 0.70]}, {"name": "crystal", "of": 0, "glow": 0.75}, {"name": "light", "rgb": [232, 255, 255], "glow": 1.0},
    {"name": "eye", "rgb": [240, 250, 255], "glow": 1.0}, {"name": "leg", "of": 1, "tint": [0.72, 0.74, 0.86]},
]
COLOURS = [[120, 214, 234], [62, 116, 148]]


def gem(m, base, way, long, wide, bone, seed=0):
    """A six-sided crystal: a prism and its point."""
    base, d = np.array(base, float), unit(np.array(way, float))
    a = unit(np.cross(d, V(0.3, 0.1, 1.0)))
    b = np.cross(d, a)
    ring = lambda t, w: np.array([base + d * long * t + (a * np.cos(q) + b * np.sin(q)) * w for q in np.arange(6) * np.pi / 3 + seed])
    m.loft("gem", [ring(-0.15, wide * 0.8), ring(0.62, wide), ring(1.0, 0.002)], [bone] * 3)


def make():
    r = FreeRig()
    r.bone("root", None, V(0, 0, 0), V(0, 0.05, 0))
    r.bone("body", "root", V(0, 0.15, 0.0))
    r.bone("head", "body", V(0, 0.15, -0.20), V(0, 0.14, -0.34))
    for s, x in (("l", -1), ("r", 1)):
        r.bone(f"horn_{s}", "head", V(x * 0.045, 0.14, -0.30), V(x * 0.06, 0.15, -0.44))
        r.bone(f"ear_{s}", "head", V(x * 0.06, 0.18, -0.28), V(x * 0.14, 0.27, -0.42))
        for i, (a, out) in enumerate(((52, 0.30), (92, 0.31), (134, 0.33))):
            d = V(x * np.sin(np.radians(a)), 0, -np.cos(np.radians(a)))
            at = lambda k, y: d * k + V(0, y, -0.01)
            r.free_leg(f"{s}{i + 1}", "body", [at(0.12, 0.12), at(0.21, 0.185), at(out * 0.92, 0.045), at(out, 0.012), at(out * 1.12, 0.004)], hind=i > 0)
    r.lids = 0.0
    m = Mesh()
    s = lambda z, top, bot, half, **k: section(z, top, bot, half, **k)
    m.loft("shell", [s(0.27, 0.17, 0.10, 0.06), s(0.20, 0.235, 0.075, 0.145, flat=0.4, up=0.5, tuck=0.8), s(0.06, 0.285, 0.065, 0.185, flat=0.36, up=0.45, tuck=0.8), s(-0.08, 0.275, 0.07, 0.175, flat=0.36, up=0.45, tuck=0.8), s(-0.13, 0.25, 0.08, 0.155, flat=0.4, up=0.5)], ["body"] * 5)
    m.loft("neck", [s(-0.12, 0.245, 0.085, 0.135, flat=0.45, up=0.5), s(-0.20, 0.215, 0.09, 0.125, flat=0.45, up=0.5), s(-0.235, 0.185, 0.10, 0.09)], ["body", "body", {"body": 0.6, "head": 0.4}])
    m.loft("head", [s(-0.22, 0.185, 0.095, 0.080), s(-0.30, 0.175, 0.095, 0.072), s(-0.335, 0.150, 0.10, 0.045)], ["head"] * 3)
    for i, (b, w, long, wide) in enumerate((((0, 0.25, 0.05), (0.05, 1, 0.25), 0.25, 0.042), ((0.09, 0.225, -0.03), (0.55, 1, -0.10), 0.17, 0.032), ((-0.10, 0.22, 0.02), (-0.6, 1, 0.12), 0.19, 0.034), ((0.07, 0.215, 0.14), (0.45, 1, 0.7), 0.16, 0.030), ((-0.05, 0.22, 0.15), (-0.25, 1, 0.8), 0.13, 0.026), ((-0.02, 0.24, -0.07), (-0.1, 1, -0.35), 0.13, 0.027))):
        gem(m, b, w, long, wide, "body", i * 0.4)
    for x in (-1, 1):
        n = "l" if x < 0 else "r"
        q = [V(x * 0.074, 0.168, -0.262), V(x * 0.058, 0.160, -0.316), V(x * 0.060, 0.120, -0.322), V(x * 0.078, 0.128, -0.266)]
        m.decal(f"eye_{n}", q if x > 0 else [q[1], q[0], q[3], q[2]], 1, 1, "head")
        o = r.at[f"horn_{n}"]
        limb(m, "horn", [o, o + V(x * 0.035, 0.0, -0.06), o + V(-x * 0.005, 0.02, -0.13)], [f"horn_{n}"] * 2, [(0.0, 0.020, 0.016, 0.016), (1.0, 0.016, 0.014, 0.014), (1.97, 0.003, 0.003, 0.003)], sides=4)
        o = r.at[f"ear_{n}"]
        limb(m, "leg", [o, o + V(x * 0.04, 0.07, -0.05), o + V(x * 0.09, 0.08, -0.14)], [f"ear_{n}"] * 2, [(0.0, 0.007, 0.007, 0.007), (1.97, 0.003, 0.003, 0.003)], sides=3)
    for leg in r.legs:
        n = leg.name
        p = [r.at[f"{n}_{b}"] for b in ("upper", "lower", "foot", "toe")] + [r.tip[f"{n}_toe"]]
        limb(m, "leg", p, [f"{n}_{b}" for b in ("upper", "lower", "foot", "toe")], [(0.0, 0.026, 0.026, 0.026), (1.0, 0.022, 0.024, 0.024), (2.0, 0.013, 0.013, 0.013), (3.9, 0.004, 0.004, 0.004)], sides=4, side=leg.side)
    skin = Skin(m)
    t = skin.t
    p, part, nrm = t.pos, t.part, t.normal
    is_ = lambda *q: np.isin(part, q)
    slot = np.where(is_("leg"), LEG, SHELL)
    slot = np.where(is_("horn"), DEEP, slot)
    split = is_("shell") & (np.abs(p[:, 0]) < 0.014) & (nrm[:, 1] > 0.3)
    slot = np.where(split | is_("shell", "neck") & (nrm[:, 1] < -0.4), DEEP, slot)
    # Veins of crystal in the shell, running back from each growth.
    vein = is_("shell") & (np.abs(np.mod(np.abs(p[:, 0]) / 0.075 + 0.12 * np.sin(p[:, 2] * 40), 1) - 0.5) < 0.10) & (nrm[:, 1] > 0.0)
    slot = np.where(vein, CRYSTAL, slot)
    slot = np.where(is_("gem"), np.where(p[:, 1] > 0.33 + 0.05 * clumps(p, 3, 2), LIGHT, CRYSTAL), slot)
    skin.paint(slot, steps(1.0 + 0.22 * nrm[:, 1] + 0.12 * clumps(p, 3, 4)))
    for e in ("eye_l", "eye_r"):
        skin.paint_decal(e, ["e"], {"e": (EYE, 1.0)})
    alive = lambda t: {"ear_l.yaw": 12 * np.sin(2 * np.pi * t), "ear_r.yaw": 12 * np.sin(2 * np.pi * t + 1.8), "ear_l.pitch": 9 * np.sin(4 * np.pi * t), "ear_r.pitch": 9 * np.sin(4 * np.pi * t + 0.8), "horn_l.yaw": 5 * np.sin(2 * np.pi * t), "horn_r.yaw": -5 * np.sin(2 * np.pi * t)}
    tucked = {"body.y": -0.055, "head.pitch": -18, "ear_l.pitch": -50, "ear_r.pitch": -50, **{f"{n}.x": 0.05 * (1 if n[0] == "l" else -1) for n in sixfoot.NAMES}}
    clips = sixfoot.clips(r, 0.20, 0.24, (0.38, 0.17), alive, tucked, {"body.pitch": 18, "body.y": 0.03, "horn_l.yaw": 24, "horn_r.yaw": -24}, high=0.30)
    return Model("crystal_beetle", r, m, skin, PALETTE, COLOURS, clips)
