"""The shore crab: broad, flat, stalk-eyed, all elbows; it goes sideways and holds its claws
up at the world."""

import numpy as np

from family import sixfoot
from kit.free import FreeRig
from kit.geom import Mesh, limb, section
from kit.model import Model
from kit.skin import Skin, clumps, hashed, steps
from kit.xf import V

SHELL, CLAW, DARK, UNDER, EYE, GLINT = range(6)
PALETTE = [{"name": "shell", "of": 0}, {"name": "claw", "of": 1}, {"name": "dark", "of": 0, "tint": [0.62, 0.55, 0.55]}, {"name": "under", "rgb": [232, 206, 168]}, {"name": "eye", "rgb": [22, 16, 18]}, {"name": "glint", "rgb": [250, 244, 230]}]
COLOURS = [[164, 78, 42], [202, 116, 62]]


def make():
    r = FreeRig()
    r.bone("root", None, V(0, 0, 0), V(0, 0.05, 0))
    r.bone("body", "root", V(0, 0.12, 0.0))
    r.bone("head", "body", V(0, 0.14, -0.10), V(0, 0.14, -0.16))
    for s, x in (("l", -1), ("r", 1)):
        r.bone(f"ear_{s}", "head", V(x * 0.045, 0.155, -0.12), V(x * 0.055, 0.215, -0.13))
        r.bone(f"arm1_{s}", "body", V(x * 0.14, 0.115, -0.09))
        r.bone(f"arm2_{s}", f"arm1_{s}", V(x * 0.235, 0.135, -0.17))
        r.bone(f"nip_{s}", f"arm2_{s}", V(x * 0.185, 0.145, -0.25), V(x * 0.10, 0.15, -0.31))
        for i, (a, out) in enumerate(((78, 0.33), (102, 0.34), (128, 0.33))):
            d = V(x * np.sin(np.radians(a)), 0, -np.cos(np.radians(a)))
            at = lambda k, y: d * k + V(0, y, 0.01)
            r.free_leg(f"{s}{i + 1}", "body", [at(0.13, 0.105), at(0.23, 0.165), at(out * 0.93, 0.045), at(out, 0.012), at(out * 1.10, 0.0)], hind=i > 0)
    r.lids = 0.0
    m = Mesh()
    s = lambda z, top, bot, half, **k: section(z, top, bot, half, **k)
    m.loft("shell", [s(0.105, 0.145, 0.09, 0.085), s(0.04, 0.180, 0.070, 0.165, flat=0.55, up=0.5), s(-0.05, 0.185, 0.072, 0.205, flat=0.6, up=0.55), s(-0.11, 0.165, 0.085, 0.175, flat=0.7, up=0.6), s(-0.135, 0.145, 0.10, 0.12, flat=0.8)], ["body"] * 5)
    for x in (-1, 1):
        n = "l" if x < 0 else "r"
        for z, k in ((-0.10, 1.0), (-0.065, 1.0), (-0.03, 0.9)):
            b = V(x * (0.19 + 0.01 * k), 0.140, z)
            m.tuft("shell", [b + V(0, 0, -0.018), b + V(0, 0.014, 0), b + V(0, 0, 0.018), b + V(0, -0.012, 0)], b + V(x * 0.035, 0.004, -0.015), "body")
        o = r.at[f"ear_{n}"]
        limb(m, "stalk", [o, o + V(x * 0.008, 0.045, -0.008)], [f"ear_{n}"], [(0.0, 0.012, 0.012, 0.012), (0.98, 0.010, 0.010, 0.010)], sides=4)
        c = o + V(x * 0.008, 0.045, -0.008)
        for up in (0.026, -0.018):
            m.tuft("eye", [c + V(-0.020, 0, 0), c + V(0, 0, -0.020), c + V(0.020, 0, 0), c + V(0, 0, 0.020)], c + V(0, up, 0), f"ear_{n}")
        a1, a2, np_ = r.at[f"arm1_{n}"], r.at[f"arm2_{n}"], r.at[f"nip_{n}"]
        big = 1.18 if x > 0 else 0.92
        limb(m, "arm", [a1, a2], [f"arm1_{n}"], [(0.0, 0.030, 0.030, 0.030), (0.98, 0.034, 0.034, 0.034)], sides=5, side=V(0, 1, 0))
        limb(m, "claw", [a2, a2 * 0.25 + np_ * 0.75, np_ + V(-x * 0.075, -0.018, -0.055)], [f"arm2_{n}"] * 2, [(0.0, 0.036 * big, 0.034 * big, 0.034 * big), (0.7, 0.056 * big, 0.052 * big, 0.052 * big), (1.2, 0.040 * big, 0.034 * big, 0.034 * big), (1.97, 0.004, 0.004, 0.004)], sides=6, side=V(0, 1, 0))
        limb(m, "claw", [np_ + V(x * 0.01, 0.022, -0.005), np_ + V(-x * 0.030, 0.045, -0.045), np_ + V(-x * 0.082, 0.010, -0.062)], [f"nip_{n}"] * 2, [(0.0, 0.026 * big, 0.022, 0.022), (1.0, 0.020 * big, 0.018, 0.018), (1.97, 0.003, 0.003, 0.003)], sides=4, side=V(0, 1, 0))
    for leg in r.legs:
        n = leg.name
        p = [r.at[f"{n}_{b}"] for b in ("upper", "lower", "foot", "toe")] + [r.tip[f"{n}_toe"]]
        limb(m, "leg", p, [f"{n}_{b}" for b in ("upper", "lower", "foot", "toe")], [(0.0, 0.024, 0.030, 0.030), (0.6, 0.022, 0.032, 0.032), (1.0, 0.020, 0.024, 0.024), (2.0, 0.012, 0.016, 0.016), (3.9, 0.003, 0.003, 0.003)], sides=4, side=leg.side)
    skin = Skin(m)
    t = skin.t
    p, part, nrm = t.pos, t.part, t.normal
    is_ = lambda *q: np.isin(part, q)
    speck = hashed(np.floor(p[:, 0] * 32), np.floor(p[:, 1] * 32), np.floor(p[:, 2] * 32), np.full(len(p), 4))
    slot = np.zeros(len(p), int)
    slot = np.where(is_("shell") & (speck > 0.80) & (nrm[:, 1] > 0.2), DARK, slot)
    slot = np.where(is_("shell") & (nrm[:, 1] < -0.3), UNDER, slot)
    slot = np.where(is_("claw", "arm"), CLAW, slot)
    slot = np.where(is_("claw") & (np.abs(p[:, 0]) < 0.135), UNDER, slot)
    slot = np.where(is_("leg") & (p[:, 1] < 0.05), DARK, slot)
    slot = np.where(is_("eye"), np.where(nrm[:, 1] > 0.3, np.where(p[:, 2] < -0.14, GLINT, EYE), EYE), slot)
    skin.paint(slot, steps(1.0 + 0.16 * nrm[:, 1] + 0.12 * clumps(p, 3, 4)))
    alive = lambda t: {"ear_l.pitch": 9 * np.sin(2 * np.pi * t), "ear_r.pitch": 9 * np.sin(2 * np.pi * t + 1.4), "nip_l.yaw": 9 * max(0, np.sin(4 * np.pi * t)), "nip_r.yaw": -9 * max(0, np.sin(4 * np.pi * t + 1)), "arm1_l.pitch": 4 * np.sin(2 * np.pi * t), "arm1_r.pitch": 4 * np.sin(2 * np.pi * t + 0.8)}
    tucked = {"body.y": -0.055, "ear_l.pitch": -70, "ear_r.pitch": -70, "arm1_l.yaw": -14, "arm1_r.yaw": 14, **{f"{n}.x": 0.05 * (1 if n[0] == "l" else -1) for n in sixfoot.NAMES}}
    up = {"body.pitch": 16, "body.y": 0.03, "arm1_l.pitch": 52, "arm1_r.pitch": 52, "arm1_l.yaw": 24, "arm1_r.yaw": -24, "nip_l.yaw": 30, "nip_r.yaw": -30}
    clips = sixfoot.clips(r, 0.22, 0.20, (0.52, 0.20), alive, tucked, up, high=0.19, sideways=78, lift=0.04, height=0.2)
    return Model("shore_crab", r, m, skin, PALETTE, COLOURS, clips)
