"""Painting people: the palette every piece is drawn in, and brushes for skin, cloth, hide,
mail, scales and plate. A texel is a colour of the palette and a step of shade; what is
`of` a dye takes the colour that person (or that piece of gear) gives it."""

import numpy as np

from kit.skin import TEXELS, clumps, hashed, steps

# What a person's look or a piece's own colours give (engine `people::Dye`, in order).
DYES = ["shirt", "trousers", "leather", "hair", "hat", "apron", "skin", "iris", "metal", "trim"]


def _of(name, dye, tint=(1, 1, 1), shine=0.0):
    out = {"name": name, "of": DYES.index(dye), "tint": list(tint)}
    if shine:
        out["shine"] = shine
    return out


PALETTE = [
    _of("skin", "skin"),
    _of("flush", "skin", (1.0, 0.90, 0.87)),
    _of("lips", "skin", (0.80, 0.60, 0.58)),
    _of("hair", "hair"),
    _of("brow", "hair", (0.72, 0.70, 0.72)),
    {"name": "white", "rgb": [212, 206, 194]},
    _of("iris", "iris"),
    {"name": "pupil", "rgb": [26, 22, 28]},
    {"name": "mouth", "rgb": [92, 34, 38]},
    {"name": "tooth", "rgb": [232, 224, 204]},
    _of("shirt", "shirt"),
    _of("hem", "shirt", (0.72, 0.70, 0.74)),
    _of("trousers", "trousers"),
    _of("leather", "leather"),
    _of("sole", "leather", (0.55, 0.55, 0.58)),
    _of("hat", "hat"),
    _of("band", "hat", (0.58, 0.54, 0.54)),
    _of("apron", "apron"),
    _of("strap", "apron", (0.66, 0.62, 0.62)),
    _of("metal", "metal", shine=1.0),
    _of("rivet", "metal", (1.18, 1.17, 1.15), 0.6),
    _of("mail", "metal", (0.82, 0.83, 0.87), 0.3),
    _of("gap", "metal", (0.34, 0.33, 0.36)),
    _of("trim", "trim"),
    _of("stitch", "trim", (1.35, 1.30, 1.18)),
    {"name": "brass", "rgb": [204, 162, 84], "shine": 0.8},
    {"name": "rope", "rgb": [186, 158, 112]},
    {"name": "dark", "rgb": [38, 32, 36]},
    {"name": "bone", "rgb": [196, 184, 152]},
    {"name": "rust", "rgb": [112, 68, 46]},
    # Shining by itself, whatever the light: `shine` past 1.
    _of("glow", "iris", shine=2.0),
]
SLOT = {p["name"]: i for i, p in enumerate(PALETTE)}

# What the preview and any other viewer draws them in.
COLOURS = [[176, 164, 138], [92, 74, 56], [82, 58, 42], [84, 58, 40], [150, 120, 84], [116, 84, 56], [226, 180, 146], [96, 66, 42], [168, 172, 182], [120, 88, 58]]


class Brush:
    """The texels of a skin, and what is painted on them so far."""

    def __init__(self, skin):
        t = self.t = skin.t
        self.p, self.n = t.pos, t.normal
        self.x, self.y, self.z = t.pos.T
        self.part = t.part
        # Whole texels across and up, in the axis each lies along: rows run on from part to
        # part.
        a = np.char.partition(t.axis, "+")[:, 0]
        a = np.char.partition(a, "-")[:, 0]
        self.ax = a
        g = np.floor(t.pos * TEXELS + 1e-4)
        self.u = np.where(a == "x", g[:, 2], g[:, 0])
        self.v = np.where(a == "y", g[:, 2], g[:, 1])
        n = len(self.p)
        self.slot, self.shade = np.zeros(n, int), np.ones(n)

    def on(self, *names):
        """Texels of parts whose name starts with any of `names`."""
        m = np.zeros(len(self.p), bool)
        for name in names:
            m |= np.char.startswith(self.part, name)
        return m

    def put(self, m, slot, shade=None):
        self.slot = np.where(m, SLOT[slot], self.slot)
        if shade is not None:
            self.shade = np.where(m, shade, self.shade)

    def light(self, m, by):
        self.shade = np.where(m, self.shade + by, self.shade)

    def rnd(self, seed, a=None, b=None):
        a, b = self.u if a is None else a, self.v if b is None else b
        return hashed(a, b, np.full(len(self.p), seed), np.where(self.ax == "x", 1, np.where(self.ax == "y", 2, 3)) + 4 * (self.p[:, 0] > 0))

    # What each stuff looks like. The form's own light is the game's; what is painted is
    # what it is made of, and the shadows that lie in it.

    def flesh(self, m):
        self.put(m, "skin", 1.0 + 0.035 * clumps(self.p, 6, 3) + 0.05 * self.n[:, 1])

    def cloth(self, m, slot, seed=0, wear=1.0, weave=0.045):
        """Woven stuff: a thread now and then lighter or darker, soft folds, and a paler
        shoulder where the sun and the wash have been at it."""
        r = self.rnd(20 + seed)
        thread = np.where(r < 0.16, -weave, np.where(r > 0.86, weave, 0.0))
        folds = clumps(self.p * np.array([1.6, 0.55, 1.6]), 5, 40 + seed) * 0.075 * wear
        self.put(m, slot, 1.0 + thread + folds + 0.05 * self.n[:, 1])

    def hide(self, m, slot, seed=0):
        """Leather: scuffed in blotches, its creases dark."""
        r = self.rnd(60 + seed)
        blot = clumps(self.p, 4, 70 + seed)
        self.put(m, slot, 1.0 + 0.10 * blot + np.where(r > 0.93, 0.12, 0) - np.where(r < 0.06, 0.12, 0) + 0.05 * self.n[:, 1])

    def plate(self, m, slot="metal", seed=0):
        """Beaten metal: broad dull and bright patches from the hammer, a scratch here and
        there."""
        dent = clumps(self.p, 3.2, 90 + seed)
        r = self.rnd(95 + seed)
        self.put(m, slot, 1.0 + 0.11 * dent + np.where(r > 0.965, 0.18, 0) - np.where(r < 0.03, 0.14, 0) + 0.06 * self.n[:, 1])

    def rings(self, m, seed=0):
        """Mail: rows of small rings, each hanging between two of the row over it. A ring is
        four texels round and two deep: light along the top where it turns to the sky, its
        opening a little darker below. Soft, so that it is one cloth a few steps off."""
        row = np.floor(self.v / 2)
        k = (self.u + np.where(row % 2 == 0, 0, 2)) % 4
        top = self.v % 2 == 1
        # Whole steps of shade and nothing by chance: a pattern read a few steps off is an
        # even one.
        shade = np.where(top, np.where(k == 0, 0.90, 1.10), np.where(k == 0, 1.0, np.where(k == 2, 0.80, 0.90)))
        self.put(m, "mail", shade)

    def scales(self, m, seed=0):
        """Overlapping scales, four across and three deep, each lit at its top and dark
        under its lip."""
        row = np.floor(self.v / 3)
        col = (self.u + np.where(row % 2 == 0, 0, 2)) % 4
        deep = self.v % 3  # 0 at the foot of a scale.
        tip = (deep == 0) & ((col == 1) | (col == 2))
        shade = np.where(deep == 2, 1.14, np.where(deep == 1, 1.0, 0.92))
        r = self.rnd(130 + seed, np.floor((self.u + np.where(row % 2 == 0, 0, 2)) / 4), row)
        self.put(m, "metal", shade + (r - 0.5) * 0.20)
        self.put(m & (deep == 0) & ~tip, "metal", 0.58)
        self.light(m & (col == 0) & (deep > 0), -0.14)
        self.light(m & (col == 1) & (deep == 2), 0.16)

    def strands(self, m, slot="hair", seed=0, along="v"):
        """Hair: locks a texel or two wide, running down."""
        c = np.floor(self.u / 1.0)
        r = self.rnd(150 + seed, c, np.floor((self.v + hashed(c, np.full(len(c), seed)) * 9) / 5))
        self.put(m, slot, 1.0 + (r - 0.5) * 0.36 + 0.07 * self.n[:, 1])

    def edge(self, m, slot=None, by=-0.18):
        if slot:
            self.put(m, slot)
        self.light(m, by)

    def done(self, skin):
        skin.paint(self.slot, steps(self.shade))
