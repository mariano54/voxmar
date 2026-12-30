"""Painting short coats, for animals on hooves: the ground a species' own marks go on."""

import numpy as np

from kit.skin import clumps, fur, steps
from kit.xf import V


class Ground:
    """What a painter knows of each texel: where it is (`x` out, `y` up, `z` back), which
    part (`trunk`, `neck`, ...), and `q`, its place from the head's joint."""

    def __init__(self, skin, rig, k=1.0):
        """`k` is how much larger the rig was made than the measures its painter uses."""
        t = skin.t
        self.skin, self.rig, self.k = skin, rig, k
        self.p, self.n, self.part, self.axis = t.pos / k, t.normal, t.part, t.axis
        self.x, self.y, self.z = np.abs(self.p[:, 0]), self.p[:, 1], self.p[:, 2]
        self.q = self.p - rig.at["head"] / k
        self.hx, self.hy, self.hz = np.abs(self.q[:, 0]), self.q[:, 1], self.q[:, 2]
        self.legs = np.char.find(self.part, "_leg") >= 0
        self.hooves = np.char.find(self.part, "_hoof") >= 0
        self.ears = self.is_("ear_l", "ear_r")
        self.in_ears = self.is_("earin_l", "earin_r")
        self.inner = self.legs & (np.sign(self.p[:, 0]) != np.sign(self.n[:, 0])) & (np.abs(self.n[:, 0]) > 0.5)
        self.slot = np.zeros(len(self.p), int)

    def is_(self, *names):
        return np.isin(self.part, names)

    def put(self, where, slot):
        self.slot = np.where(where, slot, self.slot)

    def shade(self, strength=0.07, length=4.0, keep=0.5, patches=0.05, belly=0.6, size=8, flows=None):
        """Form first (lighter above, darker beneath and within the legs), then strokes of
        hair lying back along the body and down the legs."""
        p, n, axis = self.p, self.n, self.axis
        form = 1.0 + 0.09 * n[:, 1] - 0.13 * self.inner
        form -= 0.12 * np.clip((belly - self.y) / 0.08, 0, 1) * (self.is_("trunk") & (n[:, 1] < -0.2))
        flow = np.tile(V(0, -0.25, 0.97), (len(p), 1))
        flow[self.legs | self.is_("tail")] = V(0, -0.98, 0.2)
        flow[self.is_("neck")] = V(0, -0.8, 0.6)
        flow[self.is_("head", "jaw")] = V(0, -0.2, 0.98)
        if flows:
            for name, way in flows.items():
                flow[self.is_(name)] = V(*way) / np.linalg.norm(way)
        flow[np.char.startswith(axis, "z")] = V(0, -1, 0)
        flow[np.char.startswith(axis, "y")] = V(0, 0, 1)
        side = np.char.startswith(axis, "x")
        across = np.tile(V(1, 0, 0), (len(p), 1))
        across[side] = np.stack([np.zeros(side.sum()), flow[side][:, 2], -flow[side][:, 1]], -1)
        self.strokes = fur(p, flow, across, 5, length, keep)
        big = np.where(self.is_("trunk", "neck", "ruff", "tail") | (self.legs & (self.y > belly)), 1.0, 0.55)
        return form + strength * self.strokes * big + patches * clumps(p, size, 9)

    def ear_hollow(self, shade, root, deep=0.55, rim=0.9):
        """Dark down the middle of an ear, pale at its rim: `root` the ear bone's name."""
        for side in ("l", "r"):
            o, tip = self.rig.at[f"ear_{side}"] / self.k, self.rig.end(f"ear_{side}") / self.k
            d = (tip - o) / np.linalg.norm(tip - o)
            v = self.p - o
            along = v @ d
            off = np.linalg.norm(v - along[:, None] * d, axis=1)
            here = self.part == f"earin_{side}"
            shade = np.where(here, np.where(off < root * np.clip(1 - along / np.linalg.norm(tip - o), 0.15, 1), deep, rim), shade)
        return shade
