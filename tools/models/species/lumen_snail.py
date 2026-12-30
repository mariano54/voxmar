"""The lumen snail: a slip of green light under a violet shell, its whorl alight."""

import numpy as np

from kit.actions import pose
from kit.anim import Clip
from kit.free import FreeRig, stepping
from kit.geom import Mesh, limb, section
from kit.model import Model
from kit.skin import Skin, clumps, steps
from kit.xf import V

FLESH, SHELL, LIP, WHORL, EYE, SOLE = range(6)
PALETTE = [
    {"name": "flesh", "of": 0, "glow": 0.7}, {"name": "shell", "of": 1}, {"name": "lip", "of": 1, "tint": [1.5, 1.45, 1.35]}, {"name": "whorl", "rgb": [196, 255, 238], "glow": 1.0},
    {"name": "eye", "rgb": [24, 34, 60]}, {"name": "sole", "of": 0, "tint": [0.66, 0.74, 0.78], "glow": 0.4},
]
COLOURS = [[110, 236, 206], [106, 76, 156]]


def make(name="lumen_snail", palette=PALETTE, colours=COLOURS, size=1.0):
    r = FreeRig()
    r.bone("root", None, V(0, 0, 0), V(0, 0.05, 0))
    r.bone("body", "root", V(0, 0.06, 0.05))
    r.bone("chest", "body", V(0, 0.07, -0.12))
    r.bone("head", "chest", V(0, 0.13, -0.24), V(0, 0.14, -0.36))
    r.bone("tail1", "body", V(0, 0.04, 0.18), V(0, 0.01, 0.38))
    r.bone("shell", "body", V(0, 0.12, 0.05), V(0, 0.4, 0.08))
    for s, x in (("l", -1), ("r", 1)):
        r.bone(f"ear_{s}", "head", V(x * 0.040, 0.185, -0.29), V(x * 0.075, 0.32, -0.345))
        r.bone(f"palp_{s}", "head", V(x * 0.03, 0.10, -0.34), V(x * 0.045, 0.08, -0.40))
    r.lids = 0.0
    m = Mesh()
    s = lambda z, top, bot, half, **k: section(z, top, bot, half, **k)
    m.loft("body", [s(0.39, 0.018, 0.0, 0.012), s(0.27, 0.060, 0.0, 0.060, base=0.9, low=0.1, tuck=1.05), s(0.12, 0.120, 0.0, 0.095, base=0.95, low=0.12, tuck=1.12), s(-0.05, 0.125, 0.0, 0.098, base=0.95, low=0.12, tuck=1.12), s(-0.17, 0.135, 0.0, 0.082, base=0.95, low=0.12, tuck=1.10), s(-0.25, 0.180, 0.03, 0.068), s(-0.32, 0.195, 0.075, 0.062), s(-0.365, 0.165, 0.09, 0.040)],
        ["tail1", {"tail1": 0.7, "body": 0.3}, "body", "body", {"body": 0.4, "chest": 0.6}, {"chest": 0.5, "head": 0.5}, "head", "head"])
    # The shell: one tube wound outward and round, its whorl on both sides.
    c = V(0, 0.255, 0.075)
    pts, wid = [], []
    for i in range(17):
        a = i / 16 * 2 * np.pi * 1.62 - 0.55
        far = 0.018 + 0.118 * (i / 16) ** 1.15
        pts.append(c + V(0, np.sin(a) * far, np.cos(a) * far))
        wid.append(0.030 + 0.090 * (i / 16) ** 1.1)
    rings = []
    for i, p in enumerate(pts):
        d = pts[min(i + 1, 16)] - pts[max(i - 1, 0)]
        d = d / np.linalg.norm(d)
        up = np.cross(d, V(1, 0, 0))
        rings.append(np.array([p + (V(1, 0, 0) * np.cos(q) * 1.08 + up * np.sin(q)) * wid[i] for q in np.arange(7) * 2 * np.pi / 7]))
    m.loft("shell", rings, ["shell"] * 17)
    for x in (-1, 1):
        n = "l" if x < 0 else "r"
        o, e = r.at[f"ear_{n}"], r.end(f"ear_{n}")
        limb(m, "stalk", [o - V(0, 0.02, 0), (o + e) / 2 + V(x * 0.006, 0, 0.008), e], [f"ear_{n}"] * 2, [(0.0, 0.016, 0.016, 0.016), (1.0, 0.011, 0.011, 0.011), (1.98, 0.010, 0.010, 0.010)], sides=4)
        for up in (0.026, -0.018):
            m.tuft("eye", [e + V(-0.022, 0, 0), e + V(0, 0, -0.022), e + V(0.022, 0, 0), e + V(0, 0, 0.022)], e + V(0, up, 0), f"ear_{n}")
        o = r.at[f"palp_{n}"]
        m.tuft("stalk", [o + V(-0.010, 0, 0), o + V(0, 0.010, 0), o + V(0.010, 0, 0), o + V(0, -0.010, 0)], r.end(f"palp_{n}"), f"palp_{n}")
    r.resize(m, size)
    skin = Skin(m)
    t = skin.t
    p, part, nrm = t.pos / size, t.part, t.normal
    is_ = lambda *q: np.isin(part, q)
    q = p - c
    far, a = np.hypot(q[:, 1], q[:, 2]), np.arctan2(q[:, 1], q[:, 2])
    slot = np.where(is_("body") & (p[:, 1] < 0.028), SOLE, FLESH)
    band = np.mod(a / (2 * np.pi) * 7 + far * 5, 1)
    slot = np.where(is_("shell"), np.where((band < 0.22) & (np.abs(p[:, 0]) < 0.10), LIP, SHELL), slot)
    # The line the whorl is wound on.
    line = np.abs(np.mod((a + 0.55) / (2 * np.pi) - (np.maximum(far - 0.018, 0) / 0.118) ** 0.87 * 1.62 + 0.5, 1) - 0.5)
    slot = np.where(is_("shell") & (np.abs(p[:, 0]) > 0.045) & (line < 0.13), WHORL, slot)
    slot = np.where(is_("eye"), EYE, slot)
    skin.paint(slot, steps(1.0 + 0.14 * nrm[:, 1] + 0.12 * clumps(skin.t.pos, 3, 4)))

    def feel(t, k=1.0):
        a = 2 * np.pi * t
        return {"ear_l.pitch": 10 * k * np.sin(a / 2), "ear_r.pitch": 10 * k * np.sin(a / 2 + 1.3), "ear_l.roll": 7 * k * np.sin(a / 2 + 2), "ear_r.roll": 7 * k * np.sin(a / 2 + 0.4), "palp_l.pitch": 14 * np.sin(a), "palp_r.pitch": 14 * np.sin(a + 1), "head.yaw": 5 * k * np.sin(a / 4)}

    def crawl(seconds, stride, k):
        def fn(t):
            a = 2 * np.pi * t / seconds
            return {**feel(t * 2 / seconds, 0.6), "chest.z": -0.022 * k * np.sin(a), "tail1.z": -0.022 * k * np.sin(a - 1.6), "chest.y": 0.010 * k * max(0, np.sin(a)), "body.y": 0.008 * k * max(0, np.sin(a - 0.9)), "tail1.y": 0.004 * k, "shell.pitch": 4 * k * np.sin(a - 1.0), "shell.roll": 2.5 * k * np.sin(a / 1.0 + 1)}

        return fn

    zero = {k: 0.0 for k in ("chest.pitch", "chest.y", "chest.z", "head.pitch", "head.z", "head.y", "shell.y", "shell.pitch", "shell.roll", "tail1.z", "ears", "body.x")}
    small = {"ear_l.size": 1.0, "ear_r.size": 1.0, "head.size": 1.0, "chest.size": 1.0, "tail1.size": 1.0}
    # Drawn in: only the shell is left, set down on the ground.
    hid = pose(zero, {"chest.z": 0.17, "head.z": 0.14, "head.y": -0.03, "tail1.z": -0.16, "shell.y": -0.075, "ear_l.size": 0.15, "ear_r.size": 0.15, "head.size": 0.6, "chest.size": 0.7, "tail1.size": 0.4})
    clips = [
        Clip("idle", 4.0, True, [(0.0, small)], feel), Clip("alert", 4.0, True, [(0.0, pose(small, {"chest.pitch": 12, "head.pitch": 8, "ears": 14}))], feel), Clip("eat", 2.0, True, [(0.0, pose(small, {"head.pitch": -22}))], lambda t: {**feel(t * 2), "head.pitch": 4 * np.sin(4 * np.pi * t)}),
        Clip("sleep", 4.0, True, [(0.0, hid)]), Clip("walk", 1.4, True, [(0.0, small)], crawl(1.4, 0.32, 1.0), meta=stepping({}, 0, 0.32)), Clip("gallop", 0.9, True, [(0.0, small)], crawl(0.9, 0.46, 1.4), meta=stepping({}, 0, 0.46)),
        Clip("stagger", 1.2, True, [(0.0, pose(small, {"ears": -30, "head.pitch": -20}))], lambda t: {"shell.roll": 9 * np.sin(2 * np.pi * t / 1.2), "head.yaw": 14 * np.sin(2 * np.pi * t / 1.2 - 1)}),
    ]
    for n, x in (("flinch_r", 1), ("flinch_l", -1)):
        clips.append(Clip(n, 0.45, False, [(0.0, zero), (0.06, pose(zero, {"chest.z": 0.06, "head.z": 0.05, "ears": -60, "shell.roll": -10 * x, "shell.pitch": 6})), (0.18, pose(zero, {"chest.z": 0.05, "head.z": 0.04, "ears": -50, "shell.roll": 5 * x})), (0.45, zero)], meta={"additive": True}))
    for n, x in (("death_r", 1), ("death_l", -1)):
        end = pose(hid, {"all.roll": -96 * x, "all.y": 0.115, "all.x": 0.16 * x})
        clips.append(Clip(n, 0.9, False, [(0.0, pose(zero, small, {"all.roll": 0, "all.y": 0, "all.x": 0})), (0.16, pose(hid, {"all.roll": 0, "all.y": 0.05, "all.x": 0})), (0.42, end), (0.54, pose(end, {"all.roll": -84 * x})), (0.64, end), (0.9, end)], meta={"landed": 0.42}))
    return Model(name, r, m, skin, palette, colours, clips)
