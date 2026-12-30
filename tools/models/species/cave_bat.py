"""The cave bat: a scrap of fur between two leather wings, all ears and teeth."""

import numpy as np

from family.winged import ZERO, dropped, flaps, hovering, membrane, struck
from kit.actions import pose
from kit.anim import Clip
from kit.free import FreeRig
from kit.geom import Mesh, limb, section
from kit.model import Model
from kit.skin import Skin, clumps, hashed, steps
from kit.xf import V

COAT, WING, BONE, EAR, EYE, DARK, TOOTH, MOUTH, PALE = range(9)
PALETTE = [
    {"name": "coat", "of": 0}, {"name": "wing", "of": 1}, {"name": "bone", "of": 0, "tint": [0.70, 0.62, 0.62]}, {"name": "ear", "rgb": [168, 104, 96]},
    {"name": "eye", "rgb": [255, 66, 40], "glow": 0.9}, {"name": "dark", "rgb": [20, 14, 16]}, {"name": "tooth", "rgb": [240, 232, 212]}, {"name": "mouth", "rgb": [150, 40, 46]}, {"name": "pale", "of": 0, "tint": [1.42, 1.34, 1.26]},
]
COLOURS = [[86, 66, 60], [74, 48, 50]]
HIGH = 0.34


def make():
    r = FreeRig()
    r.bone("root", None, V(0, 0, 0), V(0, 0.05, 0))
    r.bone("body", "root", V(0, HIGH, 0.0))
    r.bone("head", "body", V(0, HIGH + 0.035, -0.095), V(0, HIGH + 0.03, -0.21))
    r.bone("jaw", "head", V(0, HIGH + 0.005, -0.135), V(0, HIGH - 0.01, -0.20))
    for s, x in (("l", -1), ("r", 1)):
        r.bone(f"ear_{s}", "head", V(x * 0.040, HIGH + 0.085, -0.115), V(x * 0.075, HIGH + 0.20, -0.105))
        r.bone(f"wing1_{s}", "body", V(x * 0.055, HIGH + 0.035, -0.045))
        r.bone(f"wing2_{s}", f"wing1_{s}", V(x * 0.23, HIGH + 0.055, -0.105), V(x * 0.52, HIGH + 0.04, 0.0))
        r.bone(f"foot_{s}", "body", V(x * 0.030, HIGH - 0.02, 0.10), V(x * 0.035, HIGH - 0.06, 0.16))
    r.lids = 0.0
    m = Mesh()
    s = lambda z, top, bot, half, **k: section(z, HIGH + top, HIGH + bot, half, **k)
    m.loft("body", [s(0.13, 0.01, -0.03, 0.022), s(0.07, 0.045, -0.055, 0.055), s(-0.02, 0.070, -0.065, 0.072), s(-0.09, 0.066, -0.045, 0.060)], ["body"] * 4)
    m.loft("head", [s(-0.08, 0.075, -0.015, 0.045), s(-0.115, 0.100, -0.025, 0.066, up=0.62), s(-0.165, 0.088, -0.018, 0.060, up=0.6), s(-0.20, 0.048, -0.008, 0.036), s(-0.222, 0.034, 0.0, 0.026)], ["head"] * 5)
    m.loft("jaw", [s(-0.125, -0.008, -0.034, 0.040, flat=0.9), s(-0.205, -0.004, -0.022, 0.022, flat=0.9)], ["jaw", "jaw"])
    for x in (-1, 1):
        b = V(x * 0.017, HIGH - 0.002, -0.207)
        m.tuft("tooth", [b + V(-0.007, 0, 0), b + V(0, 0, -0.007), b + V(0.007, 0, 0), b + V(0, 0, 0.007)], b + V(0, -0.030, 0), "head")
        q = [V(x * 0.060, HIGH + 0.075, -0.168), V(x * 0.027, HIGH + 0.064, -0.196), V(x * 0.027, HIGH + 0.036, -0.200), V(x * 0.060, HIGH + 0.044, -0.170)]
        m.decal("eye" + ("_r" if x > 0 else "_l"), q if x > 0 else [q[1], q[0], q[3], q[2]], 2, 2, "head")
        n = f"ear_{'l' if x < 0 else 'r'}"
        o = r.at[n]
        P = lambda a, b, c: m.vert(o + V(a * x, b, c), n)
        a, b, c, tip, out = P(-0.030, -0.010, -0.018), P(0.040, -0.020, -0.012), P(0.008, -0.015, 0.024), P(0.040, 0.125, 0.0), P(0.060, 0.050, -0.004)
        for t, part, ax in (((a, b, out), "earin", "z-"), ((a, out, tip), "earin", "z-"), ((b, c, out), "ear", None), ((out, c, tip), "ear", None), ((c, a, tip), "ear", None)):
            A, B, C = (m.verts[i] for i in t)
            mid = (A + B + C) / 3
            if np.dot(np.cross(B - A, C - A), mid - (o + V(0.018 * x, 0.04, 0.002))) < 0:
                t = (t[0], t[2], t[1])
            m.tri(*t, part, ax)
        w1, w2 = f"wing1_{n[-1]}", f"wing2_{n[-1]}"
        h = HIGH + 0.045
        lead = [V(x * 0.05, h, -0.05), V(x * 0.23, h + 0.010, -0.105), V(x * 0.36, h + 0.005, -0.10), V(x * 0.54, h - 0.005, 0.02)]
        trail = [V(x * 0.05, h - 0.01, 0.11), V(x * 0.19, h - 0.01, 0.075), V(x * 0.34, h - 0.01, 0.115), V(x * 0.53, h - 0.008, 0.06)]
        membrane(m, "wing", lead, ["body", {w1: 0.6, w2: 0.4}, w2, w2], trail)
        for pts, ws in (((lead[0], lead[1]), (w1, w1)), ((lead[1], lead[2], lead[3]), (w2, w2, w2)), ((lead[1], trail[2]), (w2, w2)), ((lead[1], trail[1]), (w1, w1))):
            limb(m, "finger", [np.array(p) for p in pts], list(ws)[: len(pts) - 1], [(0.0, 0.011, 0.011, 0.011), (len(pts) - 1.02, 0.004, 0.004, 0.004)], sides=4, side=V(0, 1, 0))
        k = lead[1]
        m.tuft("tooth", [k + V(-0.008, 0, 0), k + V(0, 0.008, 0), k + V(0.008, 0, 0), k + V(0, -0.008, 0)], k + V(0.01 * x, 0.012, -0.045), w1)
        f = r.at[f"foot_{n[-1]}"]
        m.tuft("finger", [f + V(-0.008, 0, 0), f + V(0, 0.008, 0), f + V(0.008, 0, 0), f + V(0, -0.008, 0)], f + V(0.006 * x, -0.045, 0.065), f"foot_{n[-1]}")
    skin = Skin(m)
    t = skin.t
    p, part = t.pos, t.part
    is_ = lambda *n: np.isin(part, n)
    slot = np.zeros(len(p), int)
    slot = np.where(is_("wing"), WING, slot)
    slot = np.where(is_("finger"), BONE, slot)
    slot = np.where(is_("ear"), BONE, slot)
    slot = np.where(is_("earin"), EAR, slot)
    slot = np.where(is_("tooth"), TOOTH, slot)
    slot = np.where(is_("body") & (p[:, 1] < HIGH - 0.015) | is_("head") & (p[:, 2] < -0.195) | is_("jaw"), PALE, slot)
    slot = np.where(is_("jaw") & (t.normal[:, 1] > 0.6), MOUTH, slot)
    slot = np.where(is_("head") & (p[:, 2] < -0.215), DARK, slot)
    shade = 1.0 + 0.12 * t.normal[:, 1] + 0.10 * clumps(p, 3, 2) + 0.12 * (hashed(np.floor(p[:, 0] * 32), np.floor(p[:, 1] * 32), np.floor(p[:, 2] * 32), np.full(len(p), 5)) - 0.5) * ~is_("wing")
    # Light through a wing between its bones.
    shade = np.where(is_("wing"), 1.12 + 0.22 * clumps(p, 4, 7), shade)
    skin.paint(slot, steps(shade))
    k = {"e": (EYE, 1.0), "k": (DARK, 1.0)}
    skin.paint_decal("eye_r", ["ke", "kk"], k)
    skin.paint_decal("eye_l", ["ek", "kk"], k)

    sway = lambda t, s, k=1.0: {"body.y": 0.020 * k * np.sin(2 * np.pi * t / s * 2) + 0.03 * k * np.sin(2 * np.pi * t / s), "body.roll": 7 * k * np.sin(2 * np.pi * t / s + 0.6), "head.yaw": 14 * k * np.sin(2 * np.pi * t / s + 1.7), "ears": 10 * np.sin(2 * np.pi * t / s * 3)}
    beat = lambda **q: lambda ph: {**flaps(ph, **q), "body.y": -0.022 * np.cos(2 * np.pi * ph + 0.5)}
    clips = [
        hovering("idle", 1.6, 13, lambda t: sway(t, 1.6), {"body.pitch": 34, "head.pitch": -28, "foot_l.pitch": -30, "foot_r.pitch": -30}, wings=beat(size=(50, 38), up=14)),
        hovering("fly", 0.8, 7, lambda t: sway(t, 0.8, 0.6), {"body.pitch": 6, "head.pitch": -4}, wings=beat(size=(58, 42), up=10)),
        hovering("alert", 1.6, 16, lambda t: sway(t, 1.6, 0.6), {"body.pitch": 44, "head.pitch": -30, "ears": -14, "jaw": 10}, wings=beat(size=(50, 38), up=18)),
        hovering("warn", 1.6, 18, lambda t: sway(t, 1.6, 1.3), {"body.pitch": 52, "head.pitch": -36, "ears": 26, "jaw": 34}, wings=beat(size=(58, 44), up=22)),
        hovering("stagger", 1.2, 6, lambda t: {**sway(t, 1.2, 2.4), "body.yaw": 40 * np.sin(2 * np.pi * t / 1.2)}, {"body.pitch": 20, "head.pitch": -30, "ears": 40, "jaw": 14, "body.y": -0.08}, wings=beat(size=(40, 50), up=4)),
        # Asleep it hangs from nothing the eye can see: wings about it like a cloak.
        Clip("sleep", 4.0, True, [(0.0, pose({"all.roll": 0, "body.pitch": 96, "head.pitch": -60, "ears": 30, "wing1_l.roll": 60, "wing1_r.roll": -60, "wing2_l.roll": 96, "wing2_r.roll": -96, "wing1_l.yaw": 30, "wing1_r.yaw": -30, "body.y": -0.12}))], lambda t: {"body.pitch": 2 * np.sin(np.pi * t / 2)}),
    ]
    # A bite: up and back, wings braced wide, mouth open (the tell); folded, a dart; beating
    # hard to hold itself there.
    still = pose(ZERO, {"body.pitch": 30, "head.pitch": -24, "wing1_l.roll": 0, "wing1_r.roll": 0, "wing2_l.roll": 0, "wing2_r.roll": 0, "wing1_l.yaw": 0, "wing1_r.yaw": 0})
    wide = {"wing1_l.roll": -52, "wing1_r.roll": 52, "wing2_l.roll": -24, "wing2_r.roll": 24}
    swept = {"wing1_l.roll": -14, "wing1_r.roll": 14, "wing2_l.roll": 26, "wing2_r.roll": -26, "wing1_l.yaw": 44, "wing1_r.yaw": -44}
    clips.append(Clip("bite", 0.95, False, [
        (0.0, still), (0.14, pose(wide, {"body.y": 0.06, "body.z": 0.08, "body.pitch": 54, "head.pitch": -40, "jaw": 30, "ears": 24})), (0.33, pose(wide, {"body.y": 0.13, "body.z": 0.16, "body.pitch": 66, "head.pitch": -46, "jaw": 46, "ears": 34, "wing1_l.roll": -62, "wing1_r.roll": 62})),
        (0.40, pose(swept, {"body.y": 0.0, "body.z": -0.16, "body.pitch": -8, "head.pitch": 6, "jaw": 50, "ears": 60})), (0.45, pose(swept, {"body.y": -0.04, "body.z": -0.24, "body.pitch": -14, "jaw": 0, "head.roll": 16})),
        (0.55, pose(wide, {"body.y": 0.02, "body.z": -0.16, "body.pitch": 44, "head.pitch": -20, "head.roll": -12, "wing1_l.yaw": 0, "wing1_r.yaw": 0})), (0.65, pose(ZERO, {"body.pitch": 40, "body.z": -0.08, "wing1_l.roll": 40, "wing1_r.roll": -40})), (0.75, pose(wide, {"body.pitch": 36})), (0.95, still),
    ], meta={"strike": 0.36, "recover": 0.50}))
    clips += struck()
    clips += dropped(HIGH, {"wing1_l.roll": 34, "wing1_r.roll": -34, "wing2_l.roll": 70, "wing2_r.roll": -70, "wing1_l.yaw": 30, "wing1_r.yaw": -30}, spin=172, lies=0.06)
    return Model("cave_bat", r, m, skin, PALETTE, COLOURS, clips)
