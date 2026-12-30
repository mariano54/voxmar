"""The tortoise: a domed shell of keeled plates on four pillars, an old wrinkled neck."""

import numpy as np

from family import sprawl
from kit.anim import Clip
from kit.model import Model
from kit.skin import Skin, clumps, hashed, steps
from kit.xf import V

SKIN, SHELL, SEAM, PLATE, UNDER, EYE, GLINT, MOUTH, CLAW = range(9)
PALETTE = [
    {"name": "skin", "of": 0}, {"name": "shell", "of": 1}, {"name": "seam", "of": 2}, {"name": "plate", "of": 1, "tint": [1.55, 1.50, 1.30]}, {"name": "under", "of": 1, "tint": [1.75, 1.75, 1.60]},
    {"name": "eye", "rgb": [26, 18, 14]}, {"name": "glint", "rgb": [246, 232, 196]}, {"name": "mouth", "rgb": [176, 110, 104]}, {"name": "claw", "rgb": [70, 60, 46]},
]
COLOURS = [[126, 120, 88], [110, 92, 54], [54, 46, 34]]
SIZE = 0.68


def shell(m, r):
    ring = lambda y, wx, zf, zb, k=10: np.array([V(np.cos(q) * wx, y + 0.012 * np.cos(2 * q), 0.06 + (np.sin(q) * (zb if np.sin(q) > 0 else zf))) for q in np.arange(k) * 2 * np.pi / k])
    m.loft("shell", [ring(0.165, 0.30, 0.36, 0.37), ring(0.205, 0.355, 0.42, 0.44), ring(0.30, 0.335, 0.385, 0.40), ring(0.405, 0.255, 0.285, 0.30), ring(0.470, 0.145, 0.16, 0.17), ring(0.492, 0.04, 0.05, 0.05)], ["pelvis"] * 6)


BUILD = sprawl.Build(
    pelvis=(0.24, 0.22), spine=(0.24, 0.05), chest=(0.24, -0.14), neck=(0.235, -0.30), head=(0.30, -0.47), jaw_at=(-0.02, -0.01), tail=[(0.19, 0.42), (0.13, 0.55), (0.09, 0.62)],
    trunk=[(0.40, 0.24, 0.17, 0.16), (0.10, 0.25, 0.135, 0.25), (-0.18, 0.25, 0.14, 0.22), (-0.30, 0.275, 0.19, 0.095), (-0.40, 0.315, 0.225, 0.068), (-0.455, 0.335, 0.250, 0.060)],
    skull=[(0.06, 0.045, -0.055, 0.060), (-0.03, 0.068, -0.045, 0.082, dict(up=0.6)), (-0.11, 0.052, -0.032, 0.068, dict(up=0.6)), (-0.165, 0.012, -0.030, 0.034)],
    jaw=[(-0.01, -0.030, -0.066, 0.060, dict(flat=0.95)), (-0.14, -0.028, -0.052, 0.034, dict(flat=0.95))],
    tail_wide=[(0.0, 0.040, 0.035, 0.035), (1.95, 0.008, 0.008, 0.008)],
    fore=[(0.18, 0.21, -0.20), (0.285, 0.17, -0.25), (0.30, 0.08, -0.24), (0.305, 0.03, -0.25), (0.32, 0.012, -0.32)], hind=[(0.18, 0.21, 0.30), (0.27, 0.17, 0.27), (0.285, 0.08, 0.33), (0.29, 0.03, 0.31), (0.30, 0.012, 0.24)],
    fore_wide=(0.075, 0.072, 0.064, 0.066), hind_wide=(0.075, 0.072, 0.064, 0.066), toes=(4, 0.035, 0.014),
    eye=((0.070, 0.052, -0.035), (0.062, 0.040, -0.105), (0.080, 0.006, -0.035), (0.068, -0.002, -0.105)), extra=shell, lids=0.18,
)


def make():
    rig = sprawl.skeleton(BUILD)
    mesh = sprawl.body(rig, BUILD)
    rig.resize(mesh, SIZE)
    skin = Skin(mesh)
    p, n, part, _ = sprawl.paint_ground(skin, SIZE)
    is_ = lambda *q: np.isin(part, q)
    x, y, z = np.abs(p[:, 0]), p[:, 1], p[:, 2] - 0.06
    slot = np.zeros(len(p), int)
    sh = is_("shell")
    # A row of plates down the middle, a row each side, and the rim's.
    round_ = np.arctan2(z, x + 1e-6)
    mid = x < 0.105
    along = np.where(mid, z / 0.17 + 0.5, z / 0.19)
    f = np.mod(along, 1)
    rim = y < 0.235
    fr = np.mod(np.arctan2(p[:, 2] - 0.06, p[:, 0]) / 0.40, 1)
    edge = np.where(rim, np.minimum(fr, 1 - fr) * 0.4 * 0.36, np.minimum(np.minimum(f, 1 - f) * 0.18, np.where(mid, 0.105 - x, x - 0.105)))
    edge = np.where(rim, edge, np.minimum(edge, np.abs(y - 0.235)))
    slot = np.where(sh, SHELL, slot)
    slot = np.where(sh & (edge > 0.045), PLATE, slot)
    slot = np.where(sh & (edge < 0.016), SEAM, slot)
    slot = np.where((sh & (y < 0.18)) | is_("trunk") & (n[:, 1] < -0.5), UNDER, slot)
    slot = np.where(is_("jaw") & (n[:, 1] > 0.6) | is_("head") & (n[:, 1] < -0.6), MOUTH, slot)
    slot = np.where(is_("toe"), CLAW, slot)
    legs = np.char.find(part, "_leg") >= 0
    wrinkle = (is_("trunk") & (z < -0.3) & (np.mod(z / 0.05, 1) < 0.35)) | legs & (hashed(np.floor(p[:, 0] * 22), np.floor(y * 22), np.floor(z * 22), np.full(len(p), 2)) > 0.72)
    skin.paint(slot, steps(1.0 + 0.13 * n[:, 1] - 0.16 * wrinkle + 0.10 * clumps(skin.t.pos, 4, 3) + 0.10 * (sh & (edge > 0.03) & (edge < 0.045))))
    q = {"k": (EYE, 1.0), "g": (GLINT, 1.0), "c": (SKIN, 1.0), "d": (SKIN, 0.6)}
    skin.paint_decal("eye_r", ["kg", "kk"], q)
    skin.paint_decal("eye_l", ["gk", "kk"], q)
    for lid in ("lid_l", "lid_r"):
        skin.paint_decal(lid, ["cc", "dd"], q)
    clips = [c for c in sprawl.clips(rig, stride=0.30, seconds=0.92, run=(0.42, 0.66), bend=0.16, tail=0.8, heavy=3, lies=0.49, gape=0.7) if c.name not in ("sleep", "alert")]
    # Asleep, or afraid: everything drawn in under the shell.
    tucked = {"pelvis.y": -0.125, "neck1.z": 0.20, "neck1.y": -0.02, "neck1.pitch": -10, "head.z": 0.08, "head.y": -0.05, "head.pitch": 6, "lids": 1}
    for leg in rig.legs:
        x = -1 if leg.left else 1
        tucked.update({f"{leg.name}.x": -0.08 * x, f"{leg.name}.z": -0.06 if leg.hind else 0.07})
    clips.append(Clip("sleep", 5.0, True, [(0.0, tucked)], lambda t: {"pelvis.y": 0.004 * np.sin(2 * np.pi * t / 5)}))
    clips.append(Clip("alert", 2.0, True, [(0.0, {**tucked, "pelvis.y": -0.06, "neck1.z": 0.13, "head.z": 0.05, "lids": 0})], lambda t: {"head.yaw": 5 * np.sin(np.pi * t)}))
    return Model("tortoise", rig, mesh, skin, PALETTE, COLOURS, clips)
