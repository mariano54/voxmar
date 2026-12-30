"""The hedgehog: a pointed face under a coat of spines, and a ball of them when it is
frightened."""

import numpy as np

from family import rodent
from family.rodent import Shape
from kit.actions import pose
from kit.anim import Clip
from kit.model import Model
from kit.skin import Skin, hashed
from kit.xf import V, unit

SPINE, FACE, DARK, TIP, EYE, GLINT, NOSE = range(7)
PALETTE = [{"name": "spine", "of": 0}, {"name": "face", "of": 1}, {"name": "dark", "of": 2}, {"name": "tip", "of": 1, "tint": [1.14, 1.16, 1.18]}, {"name": "eye", "rgb": [16, 12, 12]}, {"name": "glint", "rgb": [250, 246, 240]}, {"name": "nose", "rgb": [34, 26, 28]}]
COLOURS = [[96, 78, 62], [200, 180, 150], [50, 40, 34]]
DOME = [(0.46, 0.36, 0.13, 0.110), (0.34, 0.50, 0.09, 0.215), (0.12, 0.575, 0.08, 0.255), (-0.10, 0.545, 0.08, 0.240), (-0.27, 0.47, 0.11, 0.185), (-0.35, 0.42, 0.16, 0.130)]


def spines(m, r, s):
    """Rows of short thorns lying back over the dome, each row between the last one's."""
    rows = [(-0.31, 0.44, 0.165), (-0.20, 0.505, 0.215), (-0.08, 0.55, 0.242), (0.05, 0.57, 0.255), (0.18, 0.56, 0.250), (0.30, 0.52, 0.228), (0.41, 0.43, 0.165)]
    for i, (z, top, half) in enumerate(rows):
        bone = "chest" if z < -0.15 else "spine2" if z < 0.0 else "spine1" if z < 0.2 else "pelvis"
        mid, high = 0.24, top - 0.24
        n = 7 if i % 2 else 6
        for j in range(n):
            a = np.radians(np.interp(j / (n - 1), [0, 1], [4, 176]))
            d = V(np.cos(a), np.sin(a), 0)
            o = V(d[0] * half, mid + d[1] * high, z)
            out = unit(V(d[0], d[1] * 1.1, 0.55 + 0.5 * max(0, z)))
            along = unit(np.cross(out, V(-d[1], d[0], 0)))
            across = np.cross(out, along)
            w = 0.036
            b = [o + across * w - out * 0.03, o - along * w - out * 0.03, o - across * w - out * 0.03, o + along * w - out * 0.03]
            m.tuft("spines", b, o + out * 0.115, bone)


SHAPE = Shape(size=0.36, body=DOME, head=0.140, snout=(0.17, 0.036), at=(0.27, -0.44), ears=(0.075, 0.09), eye=0.034, leg=0.032, feet=0.080, extra=spines)


def make():
    r = rodent.skeleton(SHAPE)
    m = rodent.body(r, SHAPE)
    r.resize(m, SHAPE.size)
    skin = Skin(m)
    t = skin.t
    p, part, n = t.pos / SHAPE.size, t.part, t.normal
    is_ = lambda *q: np.isin(part, q)
    slot = np.full(len(p), SPINE)
    seed = hashed(np.floor(p[:, 0] * 12), np.floor(p[:, 1] * 12), np.floor(p[:, 2] * 12), np.full(len(p), 2))
    slot = np.where(is_("trunk"), np.where(seed > 0.6, DARK, SPINE), slot)
    slot = np.where(is_("trunk") & (p[:, 1] < 0.20), FACE, slot)
    # Each thorn dark at its foot and pale at its end.
    away = np.hypot(p[:, 0] / 0.255, np.maximum(p[:, 1] - 0.24, 0) / 0.33)
    slot = np.where(is_("spines"), np.where(away > 1.10, TIP, np.where(away > 1.0, SPINE, DARK)), slot)
    slot = np.where(is_("head", "jaw", "leg", "earin_l", "earin_r"), FACE, slot)
    slot = np.where(is_("head") & (p[:, 2] < -0.50) & (np.abs(p[:, 0]) > 0.02) & (np.abs(p[:, 1] - 0.27) < 0.028), DARK, slot)
    slot = np.where(is_("foot", "ear_l", "ear_r"), DARK, slot)
    slot = np.where(is_("nose"), NOSE, slot)
    rodent.paint(skin, SHAPE.size, slot, rough=0.05)
    rodent.eyes(skin, EYE, GLINT, FACE)
    ball = pose(y=-0.52, chest__pitch=-58, pelvis__pitch=46, neck__pitch=-60, head__pitch=-120, arch=30, lids=1, ears=40, **{f"{f}__{c}": v for f, up in (("fl", 20), ("fr", 20), ("hl", -30), ("hr", -30)) for c, v in (("free", 1), ("upper", up), ("lower", 60 if f[0] == "f" else -40), ("heel", 40))})

    def curl(c):
        return Clip("warn", 2.0, True, [(0.0, ball)], lambda t: {"y": 0.010 * np.sin(2 * np.pi * t), "arch": 2 * np.sin(2 * np.pi * t)})

    clips = rodent.clips(SHAPE, weight=0.5, tail=0.0, sits=False, run=(1.9, 0.26), walk=(0.85, 0.42), tense=curl)
    return Model("hedgehog", r, m, skin, PALETTE, COLOURS, clips)
