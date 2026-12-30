"""What people wear for their work and their weather: shirts, tunics, robes, skirts, aprons,
cloaks, hoods, hats, belts, boots. Each is a piece by itself, fitted over the body or over
what goes under it, painted in the wearer's dyes."""

import numpy as np

from kit.skin import TEXELS, hashed
from kit.xf import V, rx, rz

from .body import SKULL, foot, hand, head_ring
from .frame import TRUNK, between
from .shape import arm, box, hang, leg, plate, sheet, skirt, trunk

HEAD = {"head": 1.0}
CHEST = {"chest": 1.0}


# --- What each stuff is painted as ---------------------------------------------------------

def cloth(slot, seed=0, wear=1.0):
    return lambda b, m: b.cloth(m, slot, seed, wear)


def leather(slot="leather", seed=0):
    return lambda b, m: b.hide(m, slot, seed)


def hem(slot, under=None, over=None, by=0.0):
    """A band of `slot` below the height `under` or above `over`."""
    def paint(b, m):
        k = m & ((b.y < under) if under is not None else False) | m & ((b.y > over) if over is not None else False)
        b.put(k, slot)
        b.light(k, by)
    return paint


def dark(by=-0.35):
    return lambda b, m: b.light(m, by)


def shade(low, high, by):
    """Darker toward `low` from `high`: the shadow under a belt or in an armpit."""
    return lambda b, m: b.light(m, by * np.clip((high - b.y) / (high - low), 0, 1))


def pleats(b, m):
    """Folds: every third texel across in shadow, the next in the light."""
    k = np.floor(np.arctan2(b.x, -b.z) * 9) % 3
    b.light(m & (k == 0), -0.12)
    b.light(m & (k == 1), 0.05)


def laced(b, m):
    """A neck slit laced with cord."""
    k = m & (b.n[:, 2] < -0.5) & (np.abs(b.x) < 1.0 / TEXELS)
    b.put(k & (b.y > 1.245), "dark", 1.0)
    b.put(k & (b.y > 1.245) & (np.floor(b.y * TEXELS) % 2 == 0), "rope", 0.95)


def buttons(b, m):
    k = m & (b.n[:, 2] < -0.5) & (b.x >= 0) & (b.x < 1.0 / TEXELS)
    b.put(k & (np.floor(b.y * TEXELS) % 4 == 0), "brass", 1.0)
    b.light(m & (b.n[:, 2] < -0.5) & (b.x < 0) & (b.x >= -1.0 / TEXELS), -0.22)


def patches(seed):
    """Mended: a square or two of another stuff, stitched on."""
    def paint(b, m):
        cu, cv = np.floor(b.u / 5), np.floor(b.v / 5)
        r = hashed(cu, cv, np.full(len(cu), seed), np.where(b.ax == "x", 1, 2) + 4 * (b.x > 0))
        k = m & (r > 0.93) & (b.u % 5 > 0) & (b.v % 5 > 0)
        b.put(k, "trim", 0.98)
        edge = (b.u % 5 == 1) | (b.v % 5 == 1) | (b.u % 5 == 4) | (b.v % 5 == 4)
        b.light(k & edge & ((b.u + b.v) % 2 == 0), 0.18)
    return paint


# --- Tops ---------------------------------------------------------------------------------

SLEEVE = [-0.24, -0.12, 0.08, 0.45, 0.86, 1.0, 1.22, 1.62, 1.88]


def _sleeves(m, stops, out, cuff=None, part="sleeve_r"):
    def make():
        arm(m, part, stops, out)
        if cuff:
            a, b, wide = cuff
            arm(m, part.replace("sleeve", "cuff"), [a, (a + b) / 2, b], lambda s: wide)
    m.both(make)


def tunic(m):
    """Linen to mid-thigh, long in the sleeve, slit and laced at the neck."""
    m.begin("tunic", ["body/torso", "body/arm", "body/fore", "trousers/hips"])
    trunk(m, "trunk", [0.98, 1.04, 1.13, 1.22, 1.31, 1.362, 1.394], lambda y: 0.016 if y < 1.35 else 0.012)
    skirt(m, "skirt", 1.03, 0.660, 0.045, 0.018, rows=3, folds=0.02)
    _sleeves(m, SLEEVE, lambda s: 0.013 + 0.010 * max(s - 1.2, 0), (1.80, 1.93, 0.024))
    m.stuff("", cloth("shirt", 1))
    m.stuff("trunk", laced)
    m.stuff("trunk", hem("hem", over=1.372))
    m.stuff("skirt", hem("hem", under=0.692))
    m.stuff("cuff", lambda b, k: b.put(k, "hem"))
    m.stuff("skirt", shade(0.92, 1.03, -0.0))
    m.stuff("skirt", pleats)
    m.stuff("skirt_in", dark())


def shirt(m):
    """Tucked in, the sleeves rolled over the elbow: for those who work with their hands."""
    m.begin("shirt", ["body/torso", "body/arm"])
    trunk(m, "trunk", [0.94, 1.04, 1.13, 1.22, 1.31, 1.362, 1.394], lambda y: 0.015 if y < 1.35 else 0.012)
    _sleeves(m, [-0.24, -0.12, 0.08, 0.45, 0.80, 0.98], 0.018, (0.86, 1.10, 0.026))
    m.stuff("", cloth("shirt", 2))
    m.stuff("trunk", laced)
    m.stuff("trunk", hem("hem", over=1.372))
    m.stuff("cuff", lambda b, k: b.light(k, 0.10 - 0.22 * (b.v[k].max() - b.v if k.any() else 0) * 0))
    m.stuff("cuff", hem("hem", under=1.035))


def robe(m):
    """To the ground, wide in the sleeve."""
    m.begin("robe", ["body/torso", "body/arm", "body/fore", "body/thigh", "body/shin", "trousers/", "boots/shaft"])
    trunk(m, "trunk", [0.98, 1.04, 1.13, 1.22, 1.31, 1.362, 1.394], lambda y: 0.022 if y < 1.35 else 0.014)
    skirt(m, "skirt", 1.03, 0.085, 0.085, 0.024, rows=6, folds=0.035)
    _sleeves(m, SLEEVE, lambda s: 0.018 + 0.050 * np.clip((s - 0.9), 0, 1) ** 1.3)
    m.stuff("", cloth("shirt", 5))
    m.stuff("skirt", pleats)
    m.stuff("skirt", hem("trim", under=0.150))
    m.stuff("sleeve", lambda b, k: b.put(k & (b.y < 0.895), "trim"))
    m.stuff("trunk", lambda b, k: b.put(k & (b.n[:, 2] < -0.4) & (np.abs(b.x) < 2.0 / TEXELS), "trim"))
    m.stuff("skirt", lambda b, k: b.put(k & (b.n[:, 2] < -0.4) & (np.abs(b.x) < 2.0 / TEXELS), "trim"))
    m.stuff("skirt_in", dark())


def dress(m):
    """A laced bodice over a blouse, and a long skirt."""
    m.begin("dress", ["body/torso", "body/arm", "body/thigh", "trousers/", "boots/shaft"])
    trunk(m, "blouse", [1.18, 1.22, 1.31, 1.350, 1.372], lambda y: 0.012)
    trunk(m, "bodice", [0.985, 1.03, 1.13, 1.215, 1.262], lambda y: 0.018 + 0.010 * (y > 1.15))
    skirt(m, "skirt", 1.02, 0.150, 0.105, 0.024, rows=5, folds=0.035)
    _sleeves(m, [-0.24, -0.12, 0.08, 0.45, 0.80, 0.98], lambda s: 0.026 if s > 0 else 0.018, (0.90, 1.06, 0.016))
    m.stuff("blouse", cloth("apron", 7))
    m.stuff("sleeve", cloth("apron", 8))
    m.stuff("cuff", cloth("apron", 9))
    m.stuff("cuff", dark(-0.12))
    m.stuff("bodice", cloth("hat", 10))
    m.stuff("bodice", _lacing)
    m.stuff("skirt", cloth("shirt", 11))
    m.stuff("skirt", pleats)
    m.stuff("skirt", hem("hem", under=0.225))
    m.stuff("skirt_in", dark())


def _lacing(b, m):
    f = m & (b.n[:, 2] < -0.5)
    hx = np.abs(b.x) * TEXELS
    b.put(f & (hx < 2), "band")
    x = (np.floor(b.x * TEXELS) + np.floor(b.y * TEXELS)) % 4
    b.put(f & (hx < 2) & (x == 0), "rope", 1.0)
    b.put(m & (b.y > 1.235), "band")


def vest(m):
    """A sleeveless jerkin, open down the front."""
    m.begin("vest")
    o = lambda y: 0.030 if y < 1.33 else 0.024
    rows = []
    for y in (0.90, 0.98, 1.06, 1.15, 1.24, 1.32, 1.362):
        w, f, bk = between(TRUNK, y)
        w, f, bk = w + o(y), f + o(y), bk + o(y)
        gap = 0.045 + 0.030 * max(y - 1.2, 0) / 0.16
        s = 0.78 if y > 1.27 else 1.0  # Cut back from the arms.
        rows.append([V(-gap, y, -f), V(-w * 0.62, y, -f), V(-w * s, y, -f * 0.40), V(-w * s, y, bk * 0.42), V(-w * 0.60, y, bk), V(0, y, bk + 0.004), V(w * 0.60, y, bk), V(w * s, y, bk * 0.42), V(w * s, y, -f * 0.40), V(w * 0.62, y, -f), V(gap, y, -f)])
    rows = [list(reversed(r)) for r in reversed(rows)]
    sheet(m, "vest", [[p for p in r] for r in rows], lambda p: hang(p[0], p[1]))
    m.stuff("", leather("apron", 2))
    m.stuff("", lambda b, k: b.put(k & (np.abs(b.x) < 0.080) & (b.z < 0) & (b.n[:, 2] < -0.3), "strap"))
    m.stuff("vest_in", dark(-0.25))


def shawl(m):
    """Wool round the shoulders, pinned in front, fringed."""
    m.begin("shawl")
    rows = []
    for y, w, f, bk in ((1.405, 0.090, 0.070, 0.105), (1.360, 0.200, 0.110, 0.150), (1.290, 0.285, 0.135, 0.165), (1.200, 0.318, 0.150, 0.170)):
        drop = lambda x, z: y - (0.07 if z < 0 and abs(x) < 0.08 else 0.0) * (1.405 - y) / 0.2
        ring = [(0.0, -f), (w * 0.55, -f), (w * 0.95, -f * 0.5), (w, bk * 0.35), (w * 0.6, bk), (0, bk + 0.01)]
        ring += [(-x, z) for x, z in ring[-2:0:-1]]
        rows.append(np.array([V(x, drop(x, z), z) for x, z in ring]))
    w = lambda i: [({"chest": 1.0} if abs(p[0]) < 0.17 else {"chest": 0.55, ("arm_r" if p[0] > 0 else "arm_l"): 0.45}) for p in rows[i]]
    m.ring_loft("wrap", rows, [w(i) for i in range(4)], (False, False))
    m.stuff("", cloth("trim", 12))
    m.stuff("", lambda b, k: b.light(k & ((np.floor(b.u / 2) + np.floor(b.v / 2)) % 2 == 0), -0.12))
    m.stuff("", lambda b, k: b.light(k & (b.y < 1.225) & (b.u % 2 == 0), -0.30))


# --- Aprons, cloaks and what goes over all -------------------------------------------------

def _front(m, part, rows, bow=0.010):
    """A panel down the front: rows of (height, half width, out from the trunk)."""
    grid = []
    for y, half, out in rows:
        w, f, b = between(TRUNK, max(y, 0.90))
        z = -(f + out)
        grid.append([V(x * half, y, z + bow * abs(x) ** 2 + (0.30 * max(abs(x) * half - w * 0.62, 0)) * 2.0) for x in (1.0, 0.55, 0.0, -0.55, -1.0)])
    sheet(m, part, grid, lambda p: hang(p[0], p[1]))


def apron_bib(m):
    """From the chest to the knee, on straps, tied behind."""
    m.begin("apron_bib")
    _front(m, "bib", [(1.255, 0.100, 0.040), (1.140, 0.128, 0.042), (1.045, 0.165, 0.044), (0.95, 0.180, 0.048), (0.78, 0.190, 0.066), (0.60, 0.196, 0.078), (0.485, 0.198, 0.084)])
    m.both(lambda: _strap(m))
    trunk(m, "tie", [1.030, 1.062], 0.030)
    _waist(m)


def _strap(m):
    """Over the shoulder, from the bib to the ties behind."""
    path = [V(0.088, 1.250, -0.166), V(0.100, 1.330, -0.142), V(0.100, 1.405, -0.040), V(0.092, 1.405, 0.060), V(0.070, 1.320, 0.158), V(0.040, 1.180, 0.158), V(0.020, 1.050, 0.140)]
    grid = [[p + V(0.016, 0, 0), p - V(0.016, 0, 0)] for p in path]
    sheet(m, "strap_r", grid, lambda p: CHEST, 0.008)


def _waist(m):
    m.stuff("", leather("apron", 4))
    m.stuff("strap", lambda b, k: b.put(k, "strap"))
    m.stuff("tie", lambda b, k: b.put(k, "strap"))
    m.stuff("bib", lambda b, k: b.put(k & (b.y > 1.225), "strap"))
    # A pocket across the lap.
    m.stuff("bib", lambda b, k: b.light(k & (np.abs(b.x) < 0.095) & ((np.floor(b.y * TEXELS) == 28) | ((np.abs(np.abs(b.x) * TEXELS - 2.5) < 0.6) & (b.y < 0.90) & (b.y > 0.74))), -0.22))
    m.stuff("bib", hem("strap", under=0.515))
    m.stuff("bib_in", dark(-0.3))


def apron_waist(m):
    """Tied at the waist, to below the knee, over a skirt."""
    m.begin("apron_waist")
    _front(m, "lap", [(1.045, 0.150, 0.036), (0.95, 0.168, 0.044), (0.78, 0.178, 0.072), (0.60, 0.186, 0.094), (0.42, 0.192, 0.114), (0.32, 0.192, 0.124)])
    trunk(m, "tie", [1.028, 1.066], 0.036)
    m.stuff("", cloth("apron", 14))
    m.stuff("tie", lambda b, k: b.put(k, "strap"))
    m.stuff("lap", hem("strap", under=0.35))
    m.stuff("lap", lambda b, k: b.light(k & (b.u % 5 == 0), -0.09))
    m.stuff("lap_in", dark(-0.3))


def cloak(m, name="cloak"):
    """Pinned at the collar, falling from the shoulders to the calf."""
    m.begin(name, ["hair_long/low_fall", "hair_braid/low_braid"])
    rows = []
    for y, w, f, bk, bones in (
        (1.405, 0.085, 0.062, 0.110, {"chest": 1}), (1.365, 0.200, 0.090, 0.160, {"chest": 1}), (1.280, 0.285, 0.060, 0.185, {"chest": 0.8, "cape1": 0.2}), (1.10, 0.305, 0.010, 0.215, {"cape1": 1}),
        (0.90, 0.305, 0.000, 0.235, {"cape1": 0.4, "cape2": 0.6}), (0.68, 0.310, -0.010, 0.250, {"cape2": 0.5, "cape3": 0.5}), (0.42, 0.318, -0.015, 0.262, {"cape3": 1})):
        rows.append(([V(w * 0.72, y, -f - 0.03), V(w, y, -f * 0.2 + 0.02), V(w * 0.92, y, bk * 0.62), V(w * 0.45, y, bk * (1.03 if y < 1.2 else 1)), V(0, y, bk * (0.96 if y < 1.2 else 1.02)), V(-w * 0.45, y, bk * (1.03 if y < 1.2 else 1)), V(-w * 0.92, y, bk * 0.62), V(-w, y, -f * 0.2 + 0.02), V(-w * 0.72, y, -f - 0.03)], bones))
    grid = [list(reversed(r)) for r, _ in rows]
    w = []
    for r, bones in rows:
        row = []
        for p in reversed(r):
            q = dict(bones)
            if 1.2 < p[1] < 1.38 and abs(p[0]) > 0.17:
                side = "arm_r" if p[0] > 0 else "arm_l"
                q = {k: v * 0.65 for k, v in q.items()}
                q[side] = 0.35
            row.append(q)
        w.append(row)
    sheet(m, "fall", grid, w, 0.012)
    box(m, "pin", V(0, 1.378, -0.112), V(0.020, 0.020, 0.010), CHEST)
    m.stuff("", cloth("trim", 16))
    m.stuff("fall", lambda b, k: b.light(k & (np.floor(b.x * TEXELS / 2) % 3 == 0) & (b.y < 1.25), -0.10))
    m.stuff("fall", hem("stitch", under=0.452))
    m.stuff("fall_in", dark(-0.25))
    m.stuff("pin", lambda b, k: b.put(k, "brass", 1.05))


def hood(m):
    """A cowl on the shoulders and a hood drawn over the head."""
    m.begin("hood", ["*/top", "*/low", "body/ear"])
    hooded(m)
    cowl(m, "cowl")
    m.stuff("", cloth("shirt", 18))
    m.stuff("hood", lambda b, k: b.put(k & (b.z < -0.155), "trim"))
    m.stuff("cowl", hem("trim", under=1.262))
    m.stuff("hood_in", dark(-0.42))


def hooded(m, part="hood"):
    """A hood round the head, its front edge about the face, closed behind."""
    def arc(z, w, high, low, foot):
        # Its feet meet under the back of the head.
        f = float(np.interp(z, [0.0, 0.13], [0.55, 0.0]))
        return [SKULL + V(w * s, y, z) for s, y in ((f, foot), (0.96, low), (1.0, (low + high) * 0.52), (0.72, high * 0.93), (0.0, high), (-0.72, high * 0.93), (-1.0, (low + high) * 0.52), (-0.96, low), (-f, foot))]

    grid = [arc(-0.180, 0.172, 0.325, 0.055, -0.045), arc(-0.120, 0.194, 0.366, 0.045, -0.060), arc(0.010, 0.202, 0.385, 0.045, -0.060), arc(0.120, 0.182, 0.362, 0.045, -0.060), arc(0.205, 0.125, 0.300, 0.040, -0.055), arc(0.232, 0.045, 0.210, 0.050, -0.040), arc(0.236, 0.0, 0.150, 0.090, 0.060)]
    sheet(m, part, grid, lambda p: HEAD if p[1] > SKULL[1] + 0.02 else {"head": 0.5, "chest": 0.5}, 0.014)


def cowl(m, part="cowl", out=0.0):
    rows = []
    for y, w, f, bk in ((1.445, 0.100, 0.098, 0.100), (1.400, 0.130, 0.110, 0.120), (1.355, 0.225, 0.128, 0.150), (1.245, 0.292, 0.158, 0.175)):
        ring = [(0.0, -f), (w * 0.55, -f * 0.98), (w * 0.95, -f * 0.5), (w, bk * 0.3), (w * 0.6, bk), (0, bk)]
        ring += [(-x, z) for x, z in ring[-2:0:-1]]
        rows.append(np.array([V(x * (1 + out), y, z * (1 + out)) for x, z in ring]))
    w = [[({"chest": 1.0} if abs(p[0]) < 0.17 else {"chest": 0.55, ("arm_r" if p[0] > 0 else "arm_l"): 0.45}) for p in r] for r in rows]
    m.ring_loft(part, rows, w, (False, False))


def tabard(m):
    """A guard's: the town's colours over mail, front and back, belted."""
    m.begin("tabard")
    front = [(1.30, 0.135, 0.040), (1.20, 0.150, 0.042), (1.045, 0.150, 0.046), (0.95, 0.160, 0.052), (0.78, 0.172, 0.070), (0.62, 0.180, 0.080)]
    _front(m, "front", front)
    grid = []
    for y, half, out in front:
        w, f, b = between(TRUNK, max(y, 0.90))
        grid.append([V(x * half, y, b + out + 0.004) for x in (-1.0, -0.5, 0.0, 0.5, 1.0)])
    sheet(m, "back", grid, lambda p: hang(p[0], p[1]))
    m.both(lambda: sheet(m, "yoke_r", [[p + V(0.045, 0, 0), p - V(0.045, 0, 0)] for p in (V(0.090, 1.300, -0.158), V(0.095, 1.372, -0.118), V(0.098, 1.412, -0.02), V(0.095, 1.395, 0.09), V(0.090, 1.300, 0.166))], lambda p: CHEST))
    m.stuff("", cloth("trim", 20))
    quarter = lambda b, k: b.put(k & ((b.x > 0) ^ (b.y > 1.10)) & (np.abs(b.n[:, 2]) > 0.5), "apron")
    m.stuff("front", quarter)
    m.stuff("back", quarter)
    m.stuff("", lambda b, k: b.light(k & (b.y < 0.65), -0.14))
    m.stuff("front_in", dark(-0.3))
    m.stuff("back_in", dark(-0.3))


# --- Legs and feet ------------------------------------------------------------------------

def trousers(m):
    """Loose, gathered below the knee."""
    m.begin("trousers", ["body/thigh", "body/torso"])
    trunk(m, "hips", [0.80, 0.87, 0.96, 1.03], 0.012, caps=(True, False))
    m.both(lambda: leg(m, "leg_r", [0.0, 0.20, 0.60, 0.92, 1.0, 1.14, 1.30, 1.42], lambda s: 0.014 + 0.016 * np.clip((s - 0.5) / 0.6, 0, 1) - 0.022 * (s > 1.4)))
    m.stuff("", cloth("trousers", 22))
    m.stuff("leg", lambda b, k: b.light(k & (b.n[:, 2] < -0.4) & (b.y < 0.50) & (b.y > 0.42), 0.09))
    m.stuff("leg", lambda b, k: b.light(k & (b.n[:, 2] > 0.4) & (b.y < 0.52) & (b.y > 0.45), -0.14))
    m.stuff("leg", lambda b, k: b.light(k & (np.abs(b.x) < 0.075) & (b.n[:, 0] * b.x < 0), -0.10))


def boots(m):
    """To mid-calf, the top turned down."""
    m.begin("boots", ["body/foot", "body/shin"])
    def make():
        leg(m, "shaft_r", [1.24, 1.40, 1.72, 1.98], lambda s: 0.017)
        leg(m, "turn_r", [1.20, 1.28, 1.38], lambda s: 0.038 if s < 1.3 else 0.030)
        foot(m, 0.015, "shoe_r", top=0.112)
        sole(m)
    m.both(make)
    m.stuff("", leather("leather", 24))
    m.stuff("turn", lambda b, k: b.light(k, 0.12))
    m.stuff("shaft", lambda b, k: b.light(k & (np.floor(b.y * TEXELS) == 5), -0.20))
    m.stuff("sole", lambda b, k: b.put(k, "sole"))


def sole(m, out=0.021):
    from .frame import ANKLE, BALL

    pts = [(0.100, 0.044, ANKLE[0]), (0.05, 0.052, ANKLE[0]), (-0.012, 0.050, ANKLE[0] + 0.002), (-0.070, 0.058, BALL[0]), (-0.135, 0.057, BALL[0] + 0.002), (-0.188, 0.038, BALL[0] - 0.002)]
    f, t = {"foot_r": 1}, {"toe_r": 1}
    rings = [np.array([V(x + h, 0.024, z), V(x + h, 0.0, z), V(x - h, 0.0, z), V(x - h, 0.024, z)]) for z, h, x in pts]
    m.ring_loft("sole_r", rings, [f, f, f, {"foot_r": 0.5, "toe_r": 0.5}, t, t])


def shoes(m):
    """Low, tied over the instep, over stockings."""
    m.begin("shoes", ["body/foot", "body/shin"])
    def make():
        leg(m, "stocking_r", [0.94, 1.0, 1.14, 1.40, 1.72, 1.98], 0.006)
        foot(m, 0.012, "shoe_r", top=0.090)
        sole(m)
    m.both(make)
    m.stuff("stocking", cloth("hem", 26))
    m.stuff("shoe", leather("leather", 25))
    m.stuff("shoe", lambda b, k: b.put(k & (b.n[:, 1] > 0.5) & (np.abs(b.z + 0.03) < 0.016), "rope", 0.9))
    m.stuff("sole", lambda b, k: b.put(k, "sole"))


# --- Belts and what hangs from them -------------------------------------------------------

def belt(m):
    m.begin("belt")
    trunk(m, "strap", [1.005, 1.055], 0.034)
    for y in (1.005, 1.055):
        pass
    _rim(m, 1.005, 1.055, 0.034)
    f = between(TRUNK, 1.03)[1]
    box(m, "buckle", V(0, 1.030, -(f + 0.038)), V(0.030, 0.030, 0.010), {"spine1": 1})
    plate(m, "tail", [V(-0.028, 1.012, -(f + 0.036)), V(-0.060, 1.012, -(f + 0.036)), V(-0.060, 0.90, -(f + 0.052)), V(-0.034, 0.90, -(f + 0.052))], 0.010, {"pelvis": 1})
    m.stuff("", leather("leather", 30))
    m.stuff("buckle", lambda b, k: b.put(k, "brass", 1.05))
    m.stuff("buckle", lambda b, k: b.put(k & (np.abs(b.x) < 0.5 / TEXELS * 2) & (np.abs(b.y - 1.03) < 0.5 / TEXELS * 2) & (b.n[:, 2] < -0.5), "dark", 1.0))


def _rim(m, y0, y1, out):
    """The top and bottom edges of a band round the trunk, so it has a thickness."""
    from .shape import oval, trunk_weights

    for y, dy in ((y0, 0.0), (y1, 0.0)):
        w, f, b = between(TRUNK, y)
        outer, inner = oval(y, w + out, f + out, b + out), oval(y, w + 0.008, f + 0.008, b + 0.008)
        o = [m.vert(p, trunk_weights(y)) for p in outer]
        i = [m.vert(p, trunk_weights(y)) for p in inner]
        for k in range(8):
            n = (k + 1) % 8
            q = (o[k], o[n], i[n], i[k])
            up = np.cross(outer[n] - outer[k], inner[k] - outer[k])[1] > 0
            if up != (y == y1):
                q = q[::-1]
            m.quad(*q, m.name("strap"))


def cord(m):
    """A rope round the waist, its ends hanging."""
    m.begin("cord")
    trunk(m, "rope", [1.020, 1.038, 1.056], lambda y: 0.040 if abs(y - 1.038) < 0.01 else 0.028)
    f = between(TRUNK, 1.03)[1]
    box(m, "knot", V(0.045, 1.036, -(f + 0.045)), V(0.022, 0.022, 0.016), {"spine1": 1})
    for x, y in ((0.036, 0.66), (0.062, 0.74)):
        top, low = V(x, 1.02, -(f + 0.050)), V(x + 0.008, y, -(f + 0.092))
        ring = lambda p, r: np.array([p + V(a * r, 0, b * r) for a, b in ((1, -1), (1, 1), (-1, 1), (-1, -1))])
        m.ring_loft("end", [ring(top, 0.011), ring(low + V(0, 0.04, 0), 0.011), ring(low + V(0, 0.03, 0), 0.018), ring(low, 0.016)], [{"pelvis": 1}, hang(x, 0.75), hang(x, 0.75), hang(x, 0.75)])
    m.stuff("", lambda b, k: b.put(k, "rope", np.where((b.u + b.v) % 3 == 0, 0.76, 1.0)))


def pouch(m):
    """A purse on the hip."""
    m.begin("pouch")
    at = V(0.176, 0.945, -0.060)
    box(m, "bag", at, V(0.030, 0.052, 0.048), {"pelvis": 1}, rz(6), 0.8)
    box(m, "flap", at + V(0.004, 0.026, 0), V(0.034, 0.030, 0.050), {"pelvis": 1}, rz(6), 0.9)
    m.stuff("", leather("leather", 32))
    m.stuff("flap", lambda b, k: b.light(k, -0.14))
    m.stuff("flap", lambda b, k: b.put(k & (np.abs(b.z - at[2]) < 0.6 / TEXELS) & (b.n[:, 0] > 0.5) & (b.y < 0.965), "brass", 1.0))


def gloves(m):
    """Heavy, to the middle of the forearm."""
    m.begin("gloves", ["body/hand", "body/fingers", "body/thumb"])
    def make():
        hand(m, 0.008, "hand_r")
        arm(m, "gauntlet_r", [1.50, 1.62, 1.94], lambda s: 0.034 - 0.030 * np.clip((s - 1.5) / 0.4, 0, 1))
    m.both(make)
    m.stuff("", leather("leather", 34))
    m.stuff("gauntlet", lambda b, k: b.light(k & (b.y > 0.925), 0.10))


# --- Heads --------------------------------------------------------------------------------

def _round(y, r, rz=None, n=10, z=0.004, x=0.0, wave=0.0):
    rz = r if rz is None else rz
    return np.array([SKULL + V(x + r * np.sin(a), y + wave * np.cos(2 * a), z + rz * np.cos(a)) for a in (np.arange(n) + 0.5) * 2 * np.pi / n])


def _hat(m, part, rings, caps=(True, True)):
    m.ring_loft(part, rings, [HEAD] * len(rings), caps)


def hat_straw(m):
    """A field hat: a broad brim that has dropped at the sides, a band round the crown."""
    m.begin("hat_straw", ["*/top"])
    _hat(m, "brim", [_round(0.262, 0.182, 0.190), _round(0.238, 0.325, 0.325, wave=0.020), _round(0.250, 0.330, 0.330, wave=0.020), _round(0.290, 0.186, 0.194)], (True, False))
    _hat(m, "crown", [_round(0.270, 0.186, 0.194), _round(0.330, 0.180, 0.186), _round(0.395, 0.150, 0.152), _round(0.412, 0.100, 0.102)])
    def straw(b, k):
        r = np.hypot(b.x, b.z)
        ring = np.floor(r * TEXELS)
        a = np.floor(np.arctan2(b.x, b.z) * r * TEXELS / 2)
        b.put(k, "hat", 1.0 + np.where((ring + a) % 2 == 0, 0.07, -0.08) + np.where(b.rnd(3) > 0.92, 0.14, 0))
    m.stuff("brim", straw)
    m.stuff("brim", lambda b, k: b.light(k & (b.n[:, 1] < -0.3), -0.30))
    m.stuff("crown", lambda b, k: b.put(k, "hat", 1.0 + np.where((b.u + b.v) % 2 == 0, 0.07, -0.08)))
    m.stuff("crown", lambda b, k: b.put(k & (b.y < SKULL[1] + 0.318), "trim", 1.0))


def cap_baker(m):
    """White linen, gathered to a band and puffed over it."""
    m.begin("cap_baker", ["*/top"])
    _hat(m, "band", [_round(0.225, 0.180, 0.188), _round(0.285, 0.182, 0.190)], (False, False))
    _hat(m, "puff", [_round(0.270, 0.176, 0.184), _round(0.305, 0.226, 0.232, wave=0.008), _round(0.370, 0.232, 0.236, z=0.016), _round(0.418, 0.160, 0.165, z=0.022), _round(0.428, 0.07, 0.07, z=0.022)])
    m.stuff("", cloth("hat", 40))
    m.stuff("puff", lambda b, k: b.light(k & (np.floor(np.arctan2(b.x, b.z) * 5) % 2 == 0), -0.08))
    m.stuff("band", lambda b, k: b.light(k & (np.floor(b.y * TEXELS) == np.floor((SKULL[1] + 0.27) * TEXELS)), -0.20))


def cap_flat(m):
    """A soft cap with a short peak."""
    m.begin("cap_flat", ["*/top"])
    _hat(m, "cap", [_round(0.228, 0.176, 0.184), _round(0.262, 0.192, 0.200), _round(0.318, 0.206, 0.212, z=-0.006), _round(0.362, 0.150, 0.160, z=-0.004), _round(0.374, 0.06, 0.07, z=0.0)])
    at = lambda x, y, z: SKULL + V(x, y, z)
    sheet(m, "peak", [[at(0.125, 0.262, -0.130), at(0.060, 0.268, -0.172), at(-0.060, 0.268, -0.172), at(-0.125, 0.262, -0.130)], [at(0.140, 0.240, -0.180), at(0.066, 0.234, -0.245), at(-0.066, 0.234, -0.245), at(-0.140, 0.240, -0.180)]], lambda p: HEAD, 0.014)
    m.stuff("", cloth("hat", 42))
    m.stuff("cap", lambda b, k: b.light(k & ((b.u % 4 == 0) | (b.v % 4 == 0)), -0.10))
    m.stuff("peak", lambda b, k: b.put(k, "band"))


def cap_knit(m):
    """A knitted cap, its edge rolled."""
    m.begin("cap_knit", ["*/top"])
    _hat(m, "roll", [_round(0.205, 0.182, 0.190), _round(0.222, 0.194, 0.202), _round(0.252, 0.194, 0.202), _round(0.266, 0.182, 0.190)], (False, False))
    _hat(m, "cap", [_round(0.255, 0.182, 0.190), _round(0.318, 0.166, 0.172), _round(0.372, 0.108, 0.112, z=0.012), _round(0.398, 0.040, 0.042, z=0.02)])
    m.stuff("", cloth("hat", 44))
    m.stuff("cap", lambda b, k: b.light(k & (b.v % 2 == 0), -0.10))
    m.stuff("roll", lambda b, k: b.put(k, "band"))
    m.stuff("roll", lambda b, k: b.light(k & (b.u % 2 == 0), 0.12))


def kerchief(m):
    """A cloth over the hair, tied at the nape."""
    m.begin("kerchief", ["*/top", "hair_bun/low", "body/ear"])
    whole = [0.276, 0.250, 0.150, 0.080, 0.050, 0.045]
    whole = [*whole, *whole[-2:0:-1]]
    rows = [np.array([head_ring(y + (0.316 - y) * k, 0.024 + 0.004 * k)[i] + V(0, 0.012 * k, 0) for i, y in enumerate(whole)]) for k in (0.0, 0.45, 0.85)]
    rows.append(head_ring(0.320, 0.012) + V(0, 0.022, 0))
    m.ring_loft("cloth", rows, [HEAD] * 4)
    at = lambda x, y, z: SKULL + V(x, y, z)
    for s in (-1, 1):
        m.tuft(m.name("knot"), [at(s * 0.006, 0.075, 0.120), at(s * 0.030, 0.040, 0.130), at(0, 0.030, 0.150), at(0, 0.080, 0.150)], at(s * 0.065, -0.070, 0.165), {"head": 0.6, "neck": 0.4})
    m.stuff("", cloth("hat", 46))
    m.stuff("cloth", lambda b, k: b.put(k & (b.y < SKULL[1] + 0.275) & (b.z < -0.10), "band"))
    m.stuff("cloth", lambda b, k: b.light(k & (b.u % 4 == 1) & (b.v % 4 == 1), 0.22))


def hat_trader(m):
    """Felt, its brim cocked up on one side, a long feather in the band."""
    m.begin("hat_trader", ["*/top"])
    def brim(r, y, up):
        pts = _round(y, r, r, 12)
        for p in pts:
            side = (p[0] - SKULL[0]) / r
            p[1] += up * max(-side - 0.1, 0) * 0.14 - up * max(side, 0) * 0.02
            p[0] += up * max(-side - 0.3, 0) * 0.05
        return pts
    _hat(m, "brim", [_round(0.255, 0.180, 0.188, 12), brim(0.290, 0.248, 1.0), brim(0.292, 0.262, 1.0), _round(0.282, 0.184, 0.192, 12)], (True, False))
    _hat(m, "crown", [_round(0.265, 0.184, 0.192, 12), _round(0.340, 0.172, 0.180, 12), _round(0.405, 0.142, 0.150, 12), _round(0.388, 0.080, 0.085, 12)])
    at = lambda x, y, z: SKULL + V(x, y, z)
    q = [at(-0.176, 0.285, 0.010), at(-0.215, 0.370, 0.070), at(-0.215, 0.455, 0.165), at(-0.180, 0.500, 0.285)]
    sheet(m, "feather", [[p + V(0, 0.026 * k, 0.02 * k), p, p - V(0, 0.030 * k, 0.0)] for p, k in zip(q, (0.3, 1.0, 1.0, 0.15))], lambda p: HEAD, 0.008)
    m.stuff("", cloth("hat", 48, 0.7))
    m.stuff("brim", lambda b, k: b.light(k & (b.n[:, 1] < -0.3), -0.25))
    m.stuff("crown", lambda b, k: b.put(k & (b.y < SKULL[1] + 0.312), "trim"))
    m.stuff("feather", lambda b, k: b.put(k, "white", np.where((b.u + b.v) % 3 == 0, 0.82, 1.0)))
    m.stuff("feather", lambda b, k: b.put(k & (b.z > SKULL[2] + 0.215), "trim"))


def hat_fisher(m):
    """Oiled cloth, its brim turned down all round and long behind."""
    m.begin("hat_fisher", ["*/top"])
    def brim(r, y):
        pts = _round(y, r, r, 12)
        for p in pts:
            if p[2] > 0.05:
                p[2] += 0.05
                p[1] -= 0.045
        return pts
    _hat(m, "brim", [_round(0.262, 0.180, 0.188, 12), brim(0.262, 0.205), brim(0.268, 0.216), _round(0.292, 0.182, 0.190, 12)], (True, False))
    _hat(m, "crown", [_round(0.272, 0.183, 0.191, 12), _round(0.325, 0.176, 0.184, 12), _round(0.372, 0.130, 0.138, 12), _round(0.388, 0.05, 0.05, 12)])
    m.stuff("", cloth("hat", 50, 0.6))
    m.stuff("brim", lambda b, k: b.light(k & (b.n[:, 1] < -0.3), -0.28))
    m.stuff("crown", lambda b, k: b.light(k & (np.floor(np.arctan2(b.x, b.z) * 3.0) % 3 == 0), -0.12))
    m.stuff("crown", lambda b, k: b.put(k & (b.y < SKULL[1] + 0.300), "band"))


def headband(m):
    """A strip of cloth round the brow, for sweat."""
    m.begin("headband")
    whole = [0.262, 0.258, 0.238, 0.220, 0.212, 0.210]
    whole = [*whole, *whole[-2:0:-1]]
    ring = lambda dy, o: np.array([head_ring(y + dy, o)[i] for i, y in enumerate(whole)])
    m.ring_loft("band", [ring(-0.022, 0.018), ring(-0.018, 0.034), ring(0.020, 0.032), ring(0.024, 0.016)], [HEAD] * 4, (False, False))
    m.stuff("", cloth("trim", 52))


def hat_pointed(m):
    """A mage's: a broad soft brim, a tall point that has flopped over."""
    m.begin("hat_pointed", ["*/top"])
    _hat(m, "brim", [_round(0.262, 0.182, 0.190, 12), _round(0.246, 0.318, 0.318, 12, wave=0.026), _round(0.258, 0.324, 0.324, 12, wave=0.026), _round(0.290, 0.186, 0.194, 12)], (True, False))
    _hat(m, "cone", [_round(0.270, 0.186, 0.194, 12), _round(0.360, 0.150, 0.156, 12, z=0.012), _round(0.470, 0.104, 0.106, 12, z=0.036, x=0.012), _round(0.560, 0.066, 0.066, 12, z=0.085, x=0.034), _round(0.600, 0.034, 0.034, 12, z=0.150, x=0.066), _round(0.580, 0.008, 0.008, 12, z=0.205, x=0.090)])
    m.stuff("", cloth("hat", 60))
    m.stuff("brim", lambda b, k: b.light(k & (b.n[:, 1] < -0.3), -0.28))
    m.stuff("cone", lambda b, k: b.put(k & (b.y < SKULL[1] + 0.318), "trim"))
    m.stuff("cone", lambda b, k: b.put(k & (b.y > SKULL[1] + 0.34) & (b.rnd(61) > 0.965), "stitch", 1.2))
    m.stuff("cone", lambda b, k: b.light(k & (np.floor(b.y * TEXELS) % 6 == 0), -0.12))


def pack(m):
    """A frame pack with a bedroll on it and a pan hung from it."""
    m.begin("pack", ["hair_long/low_fall", "hair_braid/low_braid"])
    box(m, "bag", V(0, 1.155, 0.250), V(0.165, 0.190, 0.105), CHEST, taper=0.88)
    box(m, "flap", V(0, 1.300, 0.246), V(0.170, 0.058, 0.116), CHEST, taper=0.9)
    for s in (-1, 1):
        box(m, "pocket", V(s * 0.185, 1.080, 0.250), V(0.030, 0.075, 0.065), CHEST)
    ring = lambda x, r: np.array([V(x, 1.425 + r * np.cos(a), 0.245 + r * np.sin(a)) for a in np.arange(8) * np.pi / 4])
    m.ring_loft("roll", [ring(-0.230, 0.050), ring(-0.225, 0.064), ring(0.225, 0.064), ring(0.230, 0.050)], [CHEST] * 4)
    m.both(lambda: sheet(m, "strap_r", [[p + V(0.020, 0, 0), p - V(0.020, 0, 0)] for p in (V(0.110, 1.330, 0.160), V(0.115, 1.415, 0.060), V(0.118, 1.410, -0.050), V(0.120, 1.300, -0.150), V(0.150, 1.150, -0.135), V(0.185, 1.050, -0.02), V(0.150, 1.000, 0.150))], lambda p: CHEST, 0.010))
    box(m, "pan", V(-0.225, 1.180, 0.300), V(0.012, 0.075, 0.075), CHEST)
    m.stuff("", leather("leather", 62))
    m.stuff("bag", cloth("apron", 63))
    m.stuff("pocket", cloth("apron", 64))
    m.stuff("roll", cloth("trim", 65))
    m.stuff("roll", lambda b, k: b.put(k & (np.abs(np.abs(b.x) - 0.12) < 0.018), "leather", 0.9))
    m.stuff("pan", lambda b, k: b.plate(k, "metal", 66))


def bandage(m):
    """Linen round the brow, a stain come through it."""
    m.begin("bandage")
    whole = [0.268, 0.262, 0.226, 0.205, 0.200, 0.215]
    whole = [*whole, *whole[-2:0:-1]]
    ring = lambda dy, o: np.array([head_ring(y + dy, o)[i] for i, y in enumerate(whole)])
    m.ring_loft("band", [ring(-0.032, 0.018), ring(-0.026, 0.030), ring(0.026, 0.028), ring(0.032, 0.014)], [HEAD] * 4, (False, False))
    m.stuff("", lambda b, k: b.put(k, "white", np.where(np.floor(b.y * TEXELS + b.u * 0.3) % 2 == 0, 0.86, 0.98)))
    m.stuff("", lambda b, k: b.put(k & (np.abs(b.x - 0.075) < 0.036) & (b.z < 0) & (b.rnd(67) > 0.35), "mouth", 1.25))


def mask(m):
    """A cloth over the nose and mouth, knotted behind."""
    m.begin("mask", ["beard_", "moustache/"])
    ring = lambda y, o: head_ring(y, o)
    m.ring_loft("cloth", [ring(-0.034, 0.012), ring(0.020, 0.022), ring(0.075, 0.024), ring(0.112, 0.016)], [HEAD] * 4, (False, False))
    at = lambda x, y, z: SKULL + V(x, y, z)
    m.tuft(m.name("cloth_point"), [at(-0.085, -0.02, -0.140), at(0.085, -0.02, -0.140), at(0.060, -0.02, -0.06), at(-0.060, -0.02, -0.06)], at(0.0, -0.125, -0.130), {"head": 0.7, "chest": 0.3})
    # Over the nose.
    m.tuft(m.name("cloth_nose"), [at(-0.050, 0.090, -0.155), at(0.050, 0.090, -0.155), at(0.040, 0.030, -0.158), at(-0.040, 0.030, -0.158)], at(0, 0.085, -0.212), HEAD)
    m.stuff("", cloth("trim", 68))
    m.stuff("", lambda b, k: b.light(k & (np.floor(b.y * TEXELS + b.x * 6) % 4 == 0), -0.14))


def scarecrow(m):
    """A sack for a head, stitched into a face, straw out of every end of it."""
    m.begin("scarecrow", ["body/", "hair_", "beard_", "moustache/"])
    rings = []
    for y, k in ((-0.045, 0.62), (0.010, 0.92), (0.100, 1.10), (0.200, 1.12), (0.280, 1.02), (0.330, 0.62)):
        r = head_ring(min(max(y, 0.0), 0.262), 0.0) - SKULL
        r[:, 0] *= k
        r[:, 2] = r[:, 2] * k
        r[:, 1] = y
        rings.append(r + SKULL)
    m.ring_loft("sack", rings, [HEAD] * 6)
    at = lambda x, y, z: SKULL + V(x, y, z)
    for i in range(9):
        a = 2 * np.pi * i / 9
        c, s_ = np.cos(a), np.sin(a)
        m.tuft(m.name("straw"), [at(0.07 * c - 0.02, -0.03, 0.07 * s_ - 0.02), at(0.07 * c + 0.02, -0.03, 0.07 * s_ - 0.02), at(0.07 * c, -0.03, 0.07 * s_ + 0.03)], at(0.20 * c, -0.115 - 0.02 * (i % 2), 0.17 * s_), {"head": 0.5, "chest": 0.5})
    def ends():
        leg(m, "pole_r", [0.9, 1.2, 1.95], -0.022)
        arm(m, "pole_arm_r", [1.0, 1.4, 1.98], -0.016)
        for i in range(6):
            a = 2 * np.pi * i / 6
            for base, reach, w in ((V(0.297, 0.850, 0.0), -0.150, {"hand_r": 0.5, "fingers_r": 0.5}), (V(0.110, 0.125, 0.015), -0.105, {"foot_r": 1})):
                o = V(np.cos(a), 0, np.sin(a))
                m.tuft(m.name("straw_end_r"), [base + o * 0.036 + V(-0.018, 0, 0), base + o * 0.036 + V(0.018, 0, 0), base + V(0, 0, 0.012)], base + o * 0.085 + V(0, reach + 0.03 * (i % 2), 0), w)
    m.both(ends)
    m.stuff("", lambda b, k: b.put(k, "hat", np.where((b.u + np.floor(b.v / 3)) % 2 == 0, 0.86, 1.14)))
    m.stuff("pole", lambda b, k: b.put(k, "rope", np.where(b.u % 2 == 0, 0.62, 0.78)))
    m.stuff("sack", cloth("shirt", 69))
    def face(b, k):
        q = b.p - SKULL
        x, y = np.floor(np.abs(q[:, 0]) * TEXELS), np.floor((q[:, 1] - 0.15) * TEXELS)
        front = k & (b.n[:, 2] < -0.35)
        b.put(front & ((x == 2) | (x == 3)) & ((y == 0) | (y == 1)), "dark", 1.0)
        b.put(front & (x == 1) & (y == 2) | front & (x == 4) & (y == -1), "stitch", 0.7)
        grin = np.where(x < 2, -4, np.where(x < 4, -3, -2))
        b.put(front & (x < 5) & (y == grin), "dark", 1.0)
        b.put(front & (x % 2 == 1) & (x < 5) & (np.abs(y - grin) == 1), "dark", 1.3)
    m.stuff("sack", face)


EVERY = (hat_pointed, pack, bandage, mask, scarecrow, tunic, shirt, robe, dress, vest, shawl, apron_bib, apron_waist, cloak, hood, tabard, trousers, boots, shoes, belt, cord, pouch, gloves, hat_straw, cap_baker, cap_flat, cap_knit, kerchief, hat_trader, hat_fisher, headband)


def make(m):
    for piece in EVERY:
        piece(m)
