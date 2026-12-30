"""The glimmer moth: four wings of pale light with an eye on each, feathered feelers, a
furred body."""

import numpy as np

from family.winged import ZERO, dropped, hovering, struck, membrane
from kit.actions import pose
from kit.free import FreeRig
from kit.geom import Mesh, limb, section
from kit.model import Model
from kit.skin import Skin, clumps, steps
from kit.xf import V

FUR, WING, GOLD, LIGHT, SPOT, EYE, RIM = range(7)
PALETTE = [
    {"name": "fur", "of": 0, "glow": 0.25}, {"name": "wing", "of": 1, "glow": 0.55}, {"name": "gold", "of": 2, "glow": 0.5}, {"name": "light", "rgb": [246, 250, 255], "glow": 1.0},
    {"name": "spot", "rgb": [92, 74, 176], "glow": 0.3}, {"name": "eye", "rgb": [36, 26, 74]}, {"name": "rim", "of": 1, "tint": [0.62, 0.60, 0.86], "glow": 0.4},
]
COLOURS = [[226, 216, 250], [170, 200, 255], [252, 236, 190]]
H = 0.34


def make():
    r = FreeRig()
    r.bone("root", None, V(0, 0, 0), V(0, 0.05, 0))
    r.bone("body", "root", V(0, H, 0.0))
    r.bone("head", "body", V(0, H + 0.015, -0.07), V(0, H + 0.015, -0.14))
    r.bone("tail1", "body", V(0, H - 0.005, 0.05), V(0, H - 0.03, 0.18))
    for s, x in (("l", -1), ("r", 1)):
        r.bone(f"wing1_{s}", "body", V(x * 0.03, H + 0.03, -0.03), V(x * 0.3, H + 0.03, -0.1))
        r.bone(f"wing2_{s}", "body", V(x * 0.03, H + 0.02, 0.03), V(x * 0.2, H + 0.02, 0.15))
        r.bone(f"ear_{s}", "head", V(x * 0.022, H + 0.05, -0.11), V(x * 0.10, H + 0.15, -0.20))
    r.lids = 0.0
    m = Mesh()
    s = lambda z, top, bot, half, **k: section(z, H + top, H + bot, half, **k)
    m.loft("fur", [s(0.06, 0.030, -0.030, 0.034), s(0.01, 0.052, -0.046, 0.052), s(-0.05, 0.050, -0.040, 0.050), s(-0.08, 0.036, -0.020, 0.034)], ["body"] * 4)
    m.loft("tail", [s(0.05, 0.028, -0.030, 0.034), s(0.11, 0.022, -0.036, 0.032), s(0.19, -0.010, -0.040, 0.010)], ["tail1"] * 3)
    m.loft("head", [s(-0.07, 0.042, -0.018, 0.036), s(-0.105, 0.046, -0.020, 0.040), s(-0.135, 0.030, -0.010, 0.024)], ["head"] * 3)
    for x in (-1, 1):
        n = "l" if x < 0 else "r"
        q = [V(x * 0.0415, H + 0.036, -0.098), V(x * 0.030, H + 0.030, -0.128), V(x * 0.030, H + 0.0, -0.128), V(x * 0.0415, H + 0.0, -0.098)]
        m.decal(f"eye_{n}", q if x > 0 else [q[1], q[0], q[3], q[2]], 1, 1, "head")
        o = r.at[f"ear_{n}"]
        limb(m, "feeler", [o, o + V(x * 0.03, 0.06, -0.03), o + V(x * 0.085, 0.09, -0.08)], [f"ear_{n}"] * 2, [(0.0, 0.009, 0.009, 0.009), (1.0, 0.017, 0.006, 0.006), (1.97, 0.003, 0.003, 0.003)], sides=4)
        w = f"wing1_{n}"
        y = H + 0.03
        membrane(m, "fore", [V(x * 0.03, y, -0.05), V(x * 0.14, y, -0.15), V(x * 0.27, y, -0.175), V(x * 0.345, y, -0.10)], [w] * 4, [V(x * 0.03, y, 0.02), V(x * 0.14, y, 0.03), V(x * 0.25, y, 0.025), V(x * 0.325, y, -0.02)])
        w = f"wing2_{n}"
        y = H + 0.02
        membrane(m, "hind", [V(x * 0.03, y, 0.0), V(x * 0.12, y, 0.01), V(x * 0.225, y, 0.045), V(x * 0.24, y, 0.10)], [w] * 4, [V(x * 0.03, y, 0.07), V(x * 0.09, y, 0.155), V(x * 0.15, y, 0.21), V(x * 0.165, y, 0.265)])
    skin = Skin(m)
    t = skin.t
    p, part, n = t.pos, t.part, t.normal
    x, z = np.abs(p[:, 0]), p[:, 2]
    is_ = lambda *q: np.isin(part, q)
    slot = np.where(is_("fore", "hind"), WING, FUR)
    slot = np.where(is_("feeler"), GOLD, slot)
    slot = np.where(is_("tail") & (np.mod(z / 0.0625, 1) < 0.5), GOLD, slot)
    d = np.where(is_("fore"), np.hypot(x - 0.225, z + 0.075), np.hypot(x - 0.145, z - 0.12))
    edge = is_("fore") & (x > 0.285 + 0.35 * np.abs(z + 0.06)) | is_("hind") & (z + x * 0.5 > 0.245)
    slot = np.where(edge, RIM, slot)
    slot = np.where(is_("fore", "hind") & (d < 0.062), SPOT, slot)
    slot = np.where(is_("fore", "hind") & (d < 0.036), LIGHT, slot)
    slot = np.where(is_("fore", "hind") & (d < 0.012), EYE, slot)
    skin.paint(slot, steps(1.0 + 0.10 * n[:, 1] + 0.12 * clumps(p, 3, 4) - 0.18 * (is_("fore", "hind") & (np.abs(np.mod((z + 0.3) / (x + 0.12) * 3, 1) - 0.5) < 0.1))))
    skin.paint_decal("eye_l", ["k"], {"k": (EYE, 1.0)})
    skin.paint_decal("eye_r", ["k"], {"k": (EYE, 1.0)})

    def beats(size, up=16):
        def fn(ph):
            a = 2 * np.pi * ph
            o = {"body.y": -0.016 * np.cos(a + 0.4)}
            for q, k in (("l", -1), ("r", 1)):
                o[f"wing1_{q}.roll"] = k * (up + size * np.cos(a))
                o[f"wing2_{q}.roll"] = k * (up * 0.7 + size * 0.85 * np.cos(a - 0.5))
            return o

        return fn

    drift = lambda t, s, k=1.0: {"body.y": 0.035 * k * np.sin(2 * np.pi * t / s), "body.roll": 8 * k * np.sin(2 * np.pi * t / s + 1), "body.yaw": 9 * k * np.sin(2 * np.pi * t / s * 1 + 2), "tail1.pitch": 8 * np.sin(2 * np.pi * t / s - 1), "ear_l.pitch": 8 * np.sin(2 * np.pi * t / s * 2), "ear_r.pitch": 8 * np.sin(2 * np.pi * t / s * 2 + 1)}
    base = {"body.pitch": 26, "head.pitch": -18, "tail1.pitch": 12}
    clips = [
        hovering("idle", 2.4, 12, lambda t: drift(t, 2.4), base, wings=beats(52)), hovering("fly", 1.2, 8, lambda t: drift(t, 1.2, 0.8), {**base, "body.pitch": 12}, wings=beats(60)),
        hovering("alert", 2.4, 16, lambda t: drift(t, 2.4, 0.6), {**base, "body.pitch": 34}, wings=beats(46, 24)), hovering("sleep", 3.0, 1, lambda t: drift(t, 3.0, 0.2), {"body.pitch": 6, "body.y": -0.04}, wings=beats(8, 52)),
        hovering("stagger", 1.2, 4, lambda t: drift(t, 1.2, 2.6), {**base, "body.y": -0.08}, wings=beats(44, 4)),
    ]
    clips += struck(0.08, 30)
    clips += dropped(H, {"wing1_l.roll": -58, "wing1_r.roll": 58, "wing2_l.roll": -50, "wing2_r.roll": 50}, spin=12, lies=0.05)
    return Model("glimmer_moth", r, m, skin, PALETTE, COLOURS, clips)
