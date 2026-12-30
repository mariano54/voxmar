"""What the peoples of cultures.ron wear that others do not: a cut for the cold or the sun, a
hat, a way of wrapping. Each is a piece like any other; which people wears it is said in their
`dress`. None is taken from one real people's dress: shapes many have come to, put together
anew."""

import numpy as np

from kit.skin import TEXELS, clumps
from kit.xf import V

from .body import SKULL, head_ring
from .clothes import CHEST, HEAD, SLEEVE, _hat, _round, _sleeves, cloak, cloth, dark, hem, leather, pleats
from .frame import TRUNK, between
from .shape import arm, box, hang, leg, sheet, skirt, trunk, trunk_weights

AT = lambda x, y, z: SKULL + V(x, y, z)
FRONT = lambda b, k: k & (b.n[:, 2] < -0.4)
row = lambda y: np.floor(y * TEXELS)


def fur(b, m):
    """Wool or a pale pelt, in tufts."""
    r = b.rnd(77, b.u, np.floor(b.v / 2))
    b.put(m, "bone", 1.02 + (r - 0.5) * 0.42)


# --- Patterns ------------------------------------------------------------------------------

def border(slot, at, tall=3, light="bone"):
    """A woven band `tall` texels up from the height `at`, small diamonds along it."""
    def paint(b, m):
        v = b.v - row(at)
        k = m & (v >= 0) & (v < tall)
        b.put(k, slot)
        b.put(k & ((b.u + v) % 4 == 0) & (v < tall), light, 0.95)
    return paint


def checks(b, m):
    """A clan's cloth: broad lines dark, thin lines light, both ways."""
    b.cloth(m, "trim", 301)
    b.light(m & (b.u % 8 < 3), -0.17)
    b.light(m & (b.v % 8 < 3), -0.17)
    b.put(m & ((b.u % 8 == 5) | (b.v % 8 == 5)), "bone", 0.82)


def stripes(every, slot="bone", wide=1, at=0, shade=0.92):
    """Bands of `slot` across, `wide` of `every` rows."""
    return lambda b, m: b.put(m & ((b.v - at) % every < wide), slot, shade)


def _crossed(b, k, over="trim", under="apron"):
    """The front of a robe folded left over right: a band down each edge, and what is worn
    beneath showing at the neck."""
    f = FRONT(b, k)
    up = (b.y - 1.10) * 0.36
    b.put(f & (np.abs(b.x) < up - 1.2 / TEXELS), under, 1.0)
    b.put(f & (np.abs(b.x - up) < 1.1 / TEXELS) & (b.y > 1.10), over)
    b.put(f & (np.abs(b.x + up) < 1.1 / TEXELS) & (b.y > 1.02), over)
    b.put(k & (b.y > 1.372), over)


# --- Tops ----------------------------------------------------------------------------------

def tunic_banded(m):
    """Linen worked in a woven band at the neck, the wrists and the hem."""
    m.begin("tunic_banded", ["body/torso", "body/arm", "body/fore", "trousers/hips"])
    trunk(m, "trunk", [0.98, 1.04, 1.13, 1.22, 1.31, 1.362, 1.394], lambda y: 0.018 if y < 1.35 else 0.014)
    skirt(m, "skirt", 1.03, 0.600, 0.055, 0.020, rows=3, folds=0.02)
    _sleeves(m, SLEEVE, lambda s: 0.016 + 0.016 * max(s - 1.2, 0), (1.72, 1.93, 0.028))
    m.stuff("", cloth("shirt", 302))
    m.stuff("skirt", pleats)
    m.stuff("skirt", border("trim", 0.600, 4))
    m.stuff("cuff", lambda b, k: (b.put(k, "trim"), b.put(k & ((b.u + b.v) % 3 == 0), "bone", 0.95)))
    m.stuff("trunk", lambda b, k: b.put(FRONT(b, k) & (np.abs(b.x) < 2.0 / TEXELS) & (b.y > 1.16), "trim"))
    m.stuff("trunk", lambda b, k: b.put(FRONT(b, k) & (np.abs(b.x) < 2.0 / TEXELS) & (b.y > 1.16) & ((b.u + b.v) % 3 == 0), "bone", 0.95))
    m.stuff("trunk", border("trim", 1.345, 3))
    m.stuff("skirt_in", dark())


def _wrapped(m, name, low, flare, rows, hides):
    m.begin(name, ["body/torso", "body/arm", *hides])
    trunk(m, "trunk", [0.98, 1.04, 1.13, 1.22, 1.31, 1.362, 1.400], lambda y: 0.020 if y < 1.35 else 0.018)
    skirt(m, "skirt", 1.03, low, flare, 0.022, rows=rows)

    def sleeve():
        arm(m, "sleeve_r", [-0.24, -0.12, 0.08, 0.45, 0.86, 1.0, 1.22, 1.50], lambda s: 0.018 + 0.055 * np.clip(s - 0.7, 0, 1))

    m.both(sleeve)
    m.stuff("", cloth("shirt", 303))
    m.stuff("trunk", _crossed)
    m.stuff("skirt", lambda b, k: b.light(FRONT(b, k) & (np.abs(b.x + 0.06) < 0.6 / TEXELS), -0.30))
    m.stuff("skirt", hem("trim", under=low + 0.045))
    m.stuff("sleeve", lambda b, k: b.put(k & (b.y < 0.985), "trim"))
    m.stuff("skirt_in", dark())


def wrap_top(m):
    """A short coat folded across the chest, wide in its half sleeves, over loose trousers."""
    _wrapped(m, "wrap_top", 0.760, 0.040, 2, ["trousers/hips"])


def wrap_gown(m):
    """The same to the ankle, a sprig here and there in the cloth."""
    _wrapped(m, "wrap_gown", 0.130, 0.050, 6, ["body/thigh", "body/shin", "trousers/", "boots/shaft"])
    def sprigs(b, k):
        r = b.rnd(304, b.u // 6, b.v // 6)
        a, c = b.u % 6, b.v % 6
        here = k & (r > 0.62) & (b.y > 0.18)
        b.put(here & (((a == 2) & (c <= 3) & (c >= 1)) | ((c == 2) & (a <= 3) & (a >= 1))), "trim", 1.05)
        b.put(here & (a == 2) & (c == 2), "bone", 1.0)
    m.stuff("skirt", sprigs)


def coat(m):
    """Heavy felt to below the knee, folded over and buttoned at the side, wool at the
    collar, the cuffs and the hem."""
    m.begin("coat", ["body/torso", "body/arm", "body/fore", "body/thigh", "trousers/hips"])
    trunk(m, "trunk", [0.98, 1.04, 1.13, 1.22, 1.31, 1.362, 1.394], lambda y: 0.030 if y < 1.35 else 0.020)
    skirt(m, "skirt", 1.03, 0.440, 0.105, 0.032, rows=4, folds=0.02)
    _sleeves(m, SLEEVE, lambda s: 0.026, (1.62, 1.90, 0.044))
    ring = lambda y, w, f, bk: np.array([V(x, y, z) for x, z in ((w * 0.5, -f), (w, -f * 0.45), (w, bk * 0.45), (w * 0.5, bk), (-w * 0.5, bk), (-w, bk * 0.45), (-w, -f * 0.45), (-w * 0.5, -f))])
    m.ring_loft("collar", [ring(1.355, 0.150, 0.092, 0.130), ring(1.375, 0.158, 0.120, 0.148), ring(1.425, 0.130, 0.118, 0.130), ring(1.440, 0.100, 0.085, 0.100)], [CHEST] * 4, (False, False))
    m.stuff("", cloth("shirt", 305))
    edge = lambda b: 0.115 * np.clip((1.33 - b.y) / 0.26, 0, 1)
    m.stuff("trunk", lambda b, k: b.put(FRONT(b, k) & (np.abs(b.x - edge(b)) < 1.0 / TEXELS), "trim"))
    m.stuff("trunk", lambda b, k: b.put(FRONT(b, k) & (np.abs(b.x - edge(b)) < 1.0 / TEXELS) & (b.v % 5 == 0), "brass", 1.0))
    m.stuff("skirt", lambda b, k: b.put(FRONT(b, k) & (np.abs(b.x - 0.115) < 1.0 / TEXELS), "trim"))
    m.stuff("skirt", lambda b, k: fur(b, k & (b.y < 0.500)))
    m.stuff("cuff", fur)
    m.stuff("collar", fur)
    m.stuff("skirt_in", dark())


def poncho(m):
    """A blanket with a hole for the head, woven in bands, its corners before and behind."""
    m.begin("poncho", ["hair_long/low_fall", "hair_braid/low_braid"])
    rows = []
    for y, w, f, bk, dip in ((1.428, 0.086, 0.074, 0.105, 0.0), (1.412, 0.200, 0.108, 0.150, 0.0), (1.345, 0.302, 0.138, 0.176, 0.01), (1.140, 0.345, 0.165, 0.198, 0.07), (1.030, 0.352, 0.180, 0.212, 0.14)):
        ring = [(0.0, -f), (w * 0.52, -f), (w * 0.94, -f * 0.55), (w, bk * 0.3), (w * 0.62, bk), (0, bk + 0.01)]
        ring += [(-x, z) for x, z in ring[-2:0:-1]]
        rows.append(np.array([V(x, y - dip * (1 - abs(x) / w), z) for x, z in ring]))
    def follow(p):
        k = np.clip((abs(p[0]) - 0.15) / 0.15, 0, 1) * 0.6
        q = {"chest": 1 - k, ("arm_r" if p[0] > 0 else "arm_l"): k}
        return {n: w for n, w in q.items() if w > 0}
    m.ring_loft("fall", rows, [[follow(p) for p in r] for r in rows], (False, False))
    m.stuff("", cloth("trim", 306))
    m.stuff("", stripes(9, "apron", 3, 2, 0.98))
    m.stuff("", stripes(9, "bone", 1, 6, 0.92))
    m.stuff("", lambda b, k: b.put(k & ((b.v - 3) % 9 == 0) & (b.u % 4 < 2), "trim", 0.72))
    m.stuff("", lambda b, k: b.put(k & (b.y > 1.392), "stitch", 0.8))


def drape(m):
    """One long cloth: from the left shoulder down over the front and the back to the shin,
    the right arm free."""
    m.begin("drape", ["hair_long/low_fall"])
    levels = [(0.42, -0.225, 0.215, 0.110), (0.62, -0.225, 0.215, 0.094), (0.82, -0.215, 0.212, 0.070), (0.95, -0.200, 0.205, 0.048), (1.05, -0.195, 0.195, 0.040), (1.16, -0.215, 0.165, 0.038), (1.27, -0.225, 0.080, 0.036), (1.36, -0.205, -0.030, 0.032)]
    def side(way):
        out = []
        for y, x0, x1, o in levels:
            w, f, bk = between(TRUNK, max(y, 0.90))
            d = (f if way < 0 else bk) + o
            r = []
            for k in np.linspace(1, 0, 6):
                x = x0 + (x1 - x0) * k
                # Round the corner toward the side.
                z = d * (1 - 0.62 * np.clip((abs(x) - w * 0.62) / (w * 0.62), 0, 1))
                r.append(V(x, y, way * z + (0.008 * (1 if int(k * 5 + 0.5) % 2 else -1) if y < 1.1 else 0)))
            out.append(r)
        return out
    front, back = side(-1.0), side(1.0)
    top = [[V(x, 1.425 - 0.10 * max(abs(x) - 0.10, 0), 0.010) for x in np.linspace(-0.040, -0.195, 6)]]
    grid = [*front, *top, *back[::-1]]
    sheet(m, "cloth", grid, lambda p: {"chest": 0.8, "clav_l": 0.2} if p[1] > 1.33 else hang(p[0], p[1]), 0.012, None)
    m.stuff("", cloth("trim", 307))
    fold = lambda b: np.floor((b.x * 0.75 + (b.y - 1.0) * np.where(b.y > 0.98, 0.55, 0.12)) * TEXELS)
    m.stuff("cloth", lambda b, k: b.light(k & (fold(b) % 4 == 0), -0.17))
    m.stuff("cloth", lambda b, k: b.light(k & (fold(b) % 4 == 1), 0.08))
    m.stuff("cloth", hem("stitch", under=0.480))
    m.stuff("cloth_in", dark(-0.3))


# --- About the hips ------------------------------------------------------------------------

def kilt(m):
    """A length of the clan's cloth, pleated, to the knee."""
    m.begin("kilt", ["trousers/", "body/torso"])
    trunk(m, "band", [0.985, 1.045], 0.028)
    skirt(m, "skirt", 1.03, 0.520, 0.070, 0.026, rows=3, folds=0.045)
    # The knee below it, down to the top of a boot or a stocking.
    m.both(lambda: leg(m, "knee_r", [0.55, 0.90, 1.0, 1.14, 1.34], 0.002))
    m.stuff("", checks)
    m.stuff("knee", lambda b, k: b.flesh(k))
    m.stuff("band", dark(-0.12))
    m.stuff("skirt", lambda b, k: b.put(k & (row(b.y) == row(0.535)), "stitch", 0.7))
    m.stuff("skirt_in", dark())


def plaid(m):
    """The same cloth over the shoulder, pinned, its end hanging behind."""
    m.begin("plaid", ["hair_long/low_fall"])
    path = [(V(0.150, 1.030, -0.110), 0.045), (V(0.085, 1.120, -0.165), 0.055), (V(0.0, 1.220, -0.178), 0.062), (V(-0.085, 1.320, -0.155), 0.066), (V(-0.120, 1.408, -0.055), 0.066), (V(-0.125, 1.408, 0.060), 0.066), (V(-0.115, 1.300, 0.166), 0.072), (V(-0.105, 1.120, 0.166), 0.078), (V(-0.100, 0.900, 0.190), 0.082), (V(-0.098, 0.700, 0.205), 0.082)]
    grid = []
    for i, (p, half) in enumerate(path):
        a, b = path[max(i - 1, 0)][0], path[min(i + 1, len(path) - 1)][0]
        d = b - a
        # Across it, level with the body it lies on.
        n = p * V(1, 0, 1)
        n = n / np.linalg.norm(n) if 1.05 < p[1] < 1.38 else (V(0, 1, 0) if p[1] > 1.38 else V(0, 0, np.sign(p[2])))
        side = np.cross(d / np.linalg.norm(d), n)
        side /= np.linalg.norm(side)
        grid.append([p + side * half * k for k in (1, 0, -1)])
    follow = lambda p: CHEST if p[1] > 1.12 else {"chest": 0.5, "spine1": 0.5} if p[1] > 1.0 or p[2] < 0 else {"cape2": 0.6, "cape1": 0.4} if p[1] > 0.8 else {"cape2": 0.4, "cape3": 0.6}
    sheet(m, "cloth", grid, follow, 0.012)
    box(m, "pin", V(-0.108, 1.345, -0.148), V(0.022, 0.022, 0.010), CHEST)
    m.stuff("", checks)
    m.stuff("cloth_in", dark(-0.25))
    m.stuff("pin", lambda b, k: b.put(k, "brass", 1.1))


def sarong(m):
    """A printed cloth wrapped round and tucked at the hip, to the shin."""
    m.begin("sarong", ["trousers/", "body/thigh"])
    skirt(m, "skirt", 1.045, 0.330, 0.030, 0.022, rows=5)
    trunk(m, "roll", [1.005, 1.030, 1.058], lambda y: 0.036 if abs(y - 1.03) < 0.01 else 0.022)
    f = between(TRUNK, 1.03)[1]
    m.tuft(m.name("knot"), [V(0.080, 1.055, -(f + 0.030)), V(0.115, 1.035, -(f + 0.020)), V(0.105, 1.010, -(f + 0.030)), V(0.075, 1.015, -(f + 0.040))], V(0.120, 0.860, -(f + 0.085)), {"pelvis": 1})
    m.stuff("", cloth("trim", 308))
    def print_(b, k):
        a, c = b.u % 8, b.v % 8
        d = np.maximum(np.abs(a - 3.5), 0) + np.abs(c - 3.5)
        b.put(k & (d < 1.6), "bone", 1.0)
        b.put(k & (d > 2.4) & (d < 3.6) & ((a + c) % 2 == 0), "bone", 0.86)
    m.stuff("skirt", print_)
    m.stuff("skirt", lambda b, k: b.light(FRONT(b, k) & (np.abs(b.x - 0.085) < 0.7 / TEXELS), -0.34))
    m.stuff("skirt", border("apron", 0.330, 3))
    m.stuff("skirt_in", dark())


def sash(m):
    """A long cloth wound round the waist, its fringed ends at the left hip."""
    m.begin("sash")
    trunk(m, "wound", [0.965, 1.000, 1.045, 1.085], lambda y: 0.042 if 0.98 < y < 1.06 else 0.030)
    f = between(TRUNK, 1.0)[1]
    for x, low in ((-0.095, 0.690), (-0.128, 0.740)):
        grid = [[V(x + h, y, -(f + o) + 0.35 * abs(x + h) ** 1.5) for h in (0.022, -0.022)] for y, o in ((1.030, 0.048), (0.90, 0.066), (0.80, 0.086), (low, 0.104))]
        sheet(m, "end", grid, lambda p: hang(p[0], p[1]), 0.008)
    m.stuff("", cloth("trim", 309))
    m.stuff("wound", lambda b, k: b.light(k & ((b.v + np.floor(b.u / 4)) % 3 == 0), -0.16))
    m.stuff("end", stripes(6, "bone", 1, 0))
    m.stuff("end", lambda b, k: b.put(k & (b.y < 0.765) & (b.u % 2 == 0), "bone", 0.85))


# --- Shoulders and neck --------------------------------------------------------------------

def cloak_fur(m):
    """A cloak with a whole pelt over its shoulders."""
    cloak(m, "cloak_fur")
    rows = []
    for y, w, f, bk in ((1.440, 0.098, 0.088, 0.112), (1.425, 0.165, 0.122, 0.165), (1.375, 0.262, 0.146, 0.200), (1.285, 0.322, 0.150, 0.222), (1.250, 0.300, 0.120, 0.205)):
        ring = []
        for j in range(16):
            a = 2 * np.pi * (j + 0.5) / 16
            c, s = np.cos(a), np.sin(a)
            tear = 0.022 * (1 if j % 2 else -1) if y < 1.3 else 0.0
            ring.append(V(np.sign(c) * abs(c) ** 0.75 * w, y + tear, -np.sign(s) * abs(s) ** 0.8 * (f if s > 0 else bk)))
        rows.append(np.array(ring))
    follow = lambda p: {"chest": 1.0} if abs(p[0]) < 0.17 else {"chest": 0.6, ("arm_r" if p[0] > 0 else "arm_l"): 0.4}
    m.ring_loft("pelt", rows, [[follow(p) for p in r] for r in rows], (False, False))
    def pelt(b, k):
        r = b.rnd(310, b.u, np.floor(b.v / 3))
        b.put(k, "band", 1.18 + (r - 0.5) * 0.55 + 0.20 * clumps(b.p, 4, 311))
        b.put(k & (r > 0.80), "stitch", 0.62)
    m.stuff("pelt", pelt)


def beads(m):
    """Rows of beads, one over the next, about the neck."""
    m.begin("beads")
    ring = lambda y, w, f, bk: np.array([V(x, y, z) for x, z in ((w * 0.5, -f), (w, -f * 0.45), (w, bk * 0.45), (w * 0.5, bk), (-w * 0.5, bk), (-w, bk * 0.45), (-w, -f * 0.45), (-w * 0.5, -f))])
    m.ring_loft("collar", [ring(1.418, 0.078, 0.070, 0.085), ring(1.402, 0.130, 0.104, 0.124), ring(1.365, 0.185, 0.128, 0.152), ring(1.318, 0.205, 0.150, 0.158)], [CHEST] * 4, (False, False))
    def strung(b, k):
        r = np.floor(np.hypot(b.x, b.z * 1.3) * TEXELS * 1.05 + (1.40 - b.y) * 14)
        for i, slot in enumerate(("trim", "bone", "brass", "apron")):
            b.put(k & (r % 4 == i), slot, 1.0)
        b.light(k & ((b.u + b.v) % 2 == 0), -0.12)
    m.stuff("", strung)


def garland(m):
    """Flowers strung on leaves, down over the breast."""
    m.begin("garland")
    n = 16
    for i in range(n):
        a = 2 * np.pi * (i + 0.5) / n
        c, s = np.sin(a), np.cos(a)
        drop = 0.150 * max(-s, 0) ** 1.5
        y = 1.402 - drop - 0.030 * abs(c)
        f = between(TRUNK, min(max(y, 1.0), 1.33))[1]
        z = s * (0.110 if s > 0 else 0.0) - (max(-s, 0) ** 0.6) * (f + 0.052)
        at = V(0.128 * c, y, z)
        box(m, f"flower{i % 2}", at, V(0.026, 0.024, 0.022), CHEST, taper=0.85)
    m.stuff("flower0", lambda b, k: b.put(k, "white", 1.0 + 0.18 * (b.rnd(312) - 0.5)))
    m.stuff("flower1", lambda b, k: b.put(k, "trim", 1.05 + 0.3 * (b.rnd(313) - 0.5)))
    m.stuff("", lambda b, k: b.put(k & (b.rnd(314) > 0.88), "brass", 1.0))


# --- Heads ---------------------------------------------------------------------------------

def turban(m):
    """A long cloth wound round and round the head, its end down the back."""
    m.begin("turban", ["*/top", "hair_bun/low", "body/ear"])
    whole = [0.262, 0.256, 0.205, 0.130, 0.080, 0.070]
    whole = [*whole, *whole[-2:0:-1]]
    ring = lambda k, o, up=0.0: np.array([head_ring(y + (0.330 - y) * k, o)[i] + V(0, up, 0) for i, y in enumerate(whole)])
    m.ring_loft("wound", [ring(0.0, 0.010), ring(0.06, 0.050), ring(0.36, 0.068), ring(0.72, 0.062, 0.020), ring(0.98, 0.010, 0.070), head_ring(0.320, -0.060) + V(0, 0.088, 0)], [HEAD] * 6, (False, True))
    grid = [[AT(x, y, z) for x in (0.050, -0.050)] for y, z in ((0.190, 0.205), (0.080, 0.222), (-0.060, 0.195), (-0.200, 0.200))]
    sheet(m, "tail", [r[::-1] for r in grid], lambda p: HEAD if p[1] > SKULL[1] + 0.02 else {"head": 0.4, "chest": 0.6}, 0.010)
    m.stuff("", cloth("hat", 315))
    # The turns of it, rising from the left of the brow to the right, and back behind.
    wind = lambda b: np.floor((b.y - SKULL[1]) * TEXELS + b.x * TEXELS * np.where(b.z < 0, 0.38, -0.38))
    m.stuff("wound", lambda b, k: b.light(k & (wind(b) % 3 == 0), -0.20))
    m.stuff("wound", lambda b, k: b.light(k & (wind(b) % 3 == 2), 0.07))
    m.stuff("wound", lambda b, k: b.put(FRONT(b, k) & (np.abs(b.x) < 1.0 / TEXELS) & (np.abs(b.y - SKULL[1] - 0.300) < 1.0 / TEXELS), "brass", 1.1))
    m.stuff("tail", hem("trim", under=SKULL[1] - 0.150))


def _woven(b, k):
    r = np.hypot(b.x, b.z)
    ring = np.floor(r * TEXELS)
    a = np.floor((np.arctan2(b.x, b.z) / np.pi + 1) * 14)
    b.put(k, "hat", 1.0 + np.where((ring + a) % 2 == 0, 0.07, -0.07) + np.where(a % 7 == 0, -0.10, 0))


def hat_conical(m):
    """Split bamboo in one wide cone, for rain and sun alike."""
    m.begin("hat_conical", ["*/top"])
    m_ = lambda y, r: _round(y, r, r, 12)
    _hat(m, "cone", [m_(0.262, 0.176), m_(0.212, 0.330), m_(0.224, 0.338), m_(0.330, 0.170), m_(0.408, 0.040), m_(0.420, 0.010)], (True, True))
    m.stuff("", _woven)
    m.stuff("cone", lambda b, k: b.light(k & (b.n[:, 1] < -0.2), -0.34))
    m.stuff("cone", lambda b, k: b.put(k & (np.hypot(b.x, b.z) > 0.315) & (b.n[:, 1] > -0.2), "band", 1.2))


def hat_wide(m):
    """Felt, flat in the crown and wide in the brim, a woven band round it."""
    m.begin("hat_wide", ["*/top"])
    r = lambda y, q, w=0.0: _round(y, q, q * 1.03, 12, wave=w)
    _hat(m, "brim", [r(0.258, 0.182), r(0.262, 0.318, 0.012), r(0.274, 0.322, 0.012), r(0.284, 0.186)], (True, False))
    _hat(m, "crown", [r(0.266, 0.186), r(0.330, 0.178), r(0.392, 0.166), r(0.400, 0.150)])
    m.stuff("", cloth("hat", 316, 0.6))
    m.stuff("brim", lambda b, k: b.light(k & (b.n[:, 1] < -0.3), -0.28))
    m.stuff("crown", lambda b, k: b.put(k & (b.y < SKULL[1] + 0.325), "trim"))
    m.stuff("crown", lambda b, k: b.put(k & (b.y < SKULL[1] + 0.325) & ((b.u + b.v) % 3 == 0), "bone", 0.95))


def hat_fur(m):
    """A peaked cap of cloth in a thick roll of fur, flaps down over the ears."""
    m.begin("hat_fur", ["*/top", "body/ear"])
    _hat(m, "cap", [_round(0.270, 0.180, 0.188), _round(0.350, 0.160, 0.166), _round(0.425, 0.090, 0.094), _round(0.465, 0.024, 0.024)])
    _hat(m, "roll", [_round(0.222, 0.180, 0.188), _round(0.232, 0.212, 0.220), _round(0.292, 0.218, 0.226), _round(0.312, 0.182, 0.190)], (True, True))
    for s in (-1, 1):
        box(m, "flap", AT(s * 0.176, 0.140, 0.020), V(0.022, 0.095, 0.070), HEAD, taper=1.1)
    m.stuff("cap", cloth("hat", 317))
    m.stuff("cap", lambda b, k: b.put(k & (np.floor(np.arctan2(b.x, b.z) * 4 / np.pi * 2 + 0.5) % 4 == 0) & (np.hypot(b.x, b.z) > 0.03), "trim"))
    for part in ("roll", "flap"):
        m.stuff(part, fur)


def circlet(m):
    """A thin band of metal round the brow, a stone at the front."""
    m.begin("circlet")
    whole = [0.248, 0.244, 0.232, 0.222, 0.216, 0.214]
    whole = [*whole, *whole[-2:0:-1]]
    ring = lambda dy, o: np.array([head_ring(y + dy, o)[i] for i, y in enumerate(whole)])
    m.ring_loft("band", [ring(-0.012, 0.018), ring(-0.010, 0.032), ring(0.012, 0.032), ring(0.014, 0.018)], [HEAD] * 4, (False, False))
    box(m, "stone", AT(0, 0.252, -0.186), V(0.020, 0.022, 0.010), HEAD)
    m.stuff("band", lambda b, k: b.put(k, "brass", 1.0 + 0.1 * (b.u % 2)))
    m.stuff("stone", lambda b, k: b.put(k, "trim", 1.25))


EVERY = (tunic_banded, wrap_top, wrap_gown, coat, poncho, drape, kilt, plaid, sarong, sash, cloak_fur, beads, garland, turban, hat_conical, hat_wide, hat_fur, circlet)


def make(m):
    for piece in EVERY:
        piece(m)
