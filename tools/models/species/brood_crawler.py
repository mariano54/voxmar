"""The brood crawler: half again a crawler's size, swollen and ember-orange, crowned with
spines, her young riding her back."""

import numpy as np

from family import arachnid
from kit.model import Model
from kit.skin import Skin, clumps
from kit.xf import V
from species import cave_crawler as crawler

COLOURS = [[72, 40, 44], [168, 62, 38]]
SIZE = 1.5
YOUNG, SAC = len(crawler.PALETTE), len(crawler.PALETTE) + 1


def young(m):
    """Little ones clinging to her, and eggs lit from within between them."""
    for x, y, z, k in ((-0.13, 0.60, 0.24, 1.0), (0.15, 0.61, 0.33, 0.85), (-0.05, 0.66, 0.40, 0.75), (0.09, 0.625, 0.17, 0.7)):
        o = V(x, y, z)
        for part, dz, h, w in (("young", 0.0, 0.055, 0.05), ("young", 0.06, 0.07, 0.06)):
            c = o + V(0, 0, dz * k)
            m.tuft(part, [c + V(-w * k, 0, 0), c + V(0, 0, -w * k), c + V(w * k, 0, 0), c + V(0, 0, w * k)], c + V(0, h * k, 0.01), "abdomen")
        for s in (-1, 1):
            for a in (-0.05, 0.0, 0.05):
                q = o + V(s * 0.03 * k, 0.03 * k, a * k)
                m.tuft("young", [q + V(0, 0, -0.009), q + V(0, 0.012, 0), q + V(0, 0, 0.009)], q + V(s * 0.085 * k, -0.035 * k, a * 0.6 * k), "abdomen")
    for x, z in ((-0.17, 0.42), (0.18, 0.23), (0.05, 0.50), (-0.18, 0.31), (0.17, 0.44)):
        c = V(x, 0.33 + 0.27 * (1 - (x / 0.34) ** 2) ** 0.5 - 0.2 * max(0, z - 0.42), 0.10 + (z - 0.05) * 1.1)
        w = 0.036
        for tip in (0.05, -0.03):
            m.tuft("sac", [c + V(-w, 0, 0), c + V(0, 0, -w), c + V(w, 0, 0), c + V(0, 0, w)], c + V(x * 0.15, tip, 0), "abdomen")


def make():
    rig = arachnid.skeleton()
    mesh = arachnid.body(rig, spines=1.7, abdomen=1.18, thick=1.12)
    young(mesh)
    rig.resize(mesh, SIZE)
    skin = Skin(mesh)
    crawler.paint(skin, rig, SIZE)
    t = skin.t
    for part, s in (("young", YOUNG), ("sac", SAC)):
        at = t.part == part
        skin.slot[t.y[at], t.x[at]] = s
        skin.shade[t.y[at], t.x[at]] = np.where(t.normal[at, 1] > 0.3, 1.2, 0.8)
    palette = [dict(q) for q in crawler.PALETTE] + [{"name": "young", "of": 0, "tint": [1.5, 1.1, 1.0]}, {"name": "sac", "rgb": [255, 176, 84], "glow": 0.75}]
    for q in palette:
        if q["name"] == "eye":
            q["rgb"] = [255, 172, 30]
    return Model("brood_crawler", rig, mesh, skin, palette, COLOURS, arachnid.finish(rig, arachnid.clips(1.7, ("bite", "slam", "spit"))))
