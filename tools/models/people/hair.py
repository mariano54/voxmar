"""Hair, beards and brows of every style. A style's top (`hair_x/top`) goes under a hat or a
helmet; what is below it stays."""

import numpy as np

from kit.xf import V

from .body import EYE_Y, SKULL, head_ring

TOP = 0.215  # A hat's edge sits here, above the skull's foot.
W = {"head": 1.0}


def _cap(m, part, out=0.016, line=(0.262, 0.250, 0.205, 0.200, 0.200, 0.200), lift=0.010, lean=0.0):
    """The hair over the skull: its edge at `line` (heights, from the middle of the brow
    round to the back), `out` from the head and `lift` more over the crown."""
    edge = []
    whole = [*line, *line[-2:0:-1]]
    for i, y in enumerate(whole):
        edge.append(SKULL + (head_ring(y, out)[i] - SKULL))
    rows = [np.array(edge)]
    # From the edge up in even steps, so the rings do not cross where it is high in front.
    for k, grow in ((0.45, 0.004), (0.80, 0.006)):
        rows.append(np.array([head_ring(y + (0.316 - y) * k, out + grow)[i] + V(0, lift * k, lean * k) for i, y in enumerate(whole)]))
    top = head_ring(0.318, out + 0.004)
    rows.append(np.array([p + V(0, out * 0.6 + lift, lean) for p in top]))
    m.ring_loft(part, rings=rows, weights=[W] * len(rows))


def _blob(m, part, at, r, w=W, squash=0.8):
    """A round clump: a curl, a knot."""
    at = SKULL + np.array(at)
    rings = []
    for y, k in ((-0.72, 0.62), (0.0, 1.0), (0.72, 0.62)):
        rings.append(np.array([at + V(r * k * np.cos(a), r * y * squash, r * k * np.sin(a)) for a in np.arange(6) * np.pi / 3 + (0.5 if y == 0 else 0)]))
    m.ring_loft(part, rings, [w] * 3)


def _lock(m, part, root, tip, wide, thick=0.022, w=W):
    """A pointed lock of hair from `root` to `tip`."""
    root, tip = SKULL + np.array(root), SKULL + np.array(tip)
    d = tip - root
    side = np.cross(d, V(root[0] - SKULL[0], 0.05, root[2] - SKULL[2] + 1e-3))
    side = side / max(np.linalg.norm(side), 1e-6) * wide / 2
    out = np.cross(side, d)
    out = out / max(np.linalg.norm(out), 1e-6) * thick
    m.tuft(m.name(part), [root - side, root + out, root + side, root - out * 0.4], tip, w)


def _back(m, part, y0, y1, out, z, w0=W, flare=0.0, rows=3):
    """Hair round the back of the head from `y0` up to `y1`, its front edges at `z`."""
    rings = []
    for i in range(rows):
        k = i / (rows - 1)
        y = y0 + (y1 - y0) * k
        r = head_ring(max(y, 0.0), out + flare * (1 - k))
        r[:, 1] = SKULL[1] + y
        r[:, 2] = np.maximum(r[:, 2], z)
        rings.append(r)
    m.ring_loft(part, rings, [w0 if i == 0 else W for i in range(rows)], (True, True))


def short(m):
    """Cropped about the ears, a fringe swept to one side, a cowlick."""
    m.begin("hair_short")
    _cap(m, "top", 0.018, lift=0.014)
    _back(m, "low", 0.050, 0.212, 0.014, 0.050)
    for x, y, tx, ty, wide in ((-0.105, 0.315, -0.150, 0.222, 0.085), (-0.065, 0.330, -0.095, 0.228, 0.090), (-0.020, 0.335, -0.030, 0.232, 0.095), (0.035, 0.335, 0.045, 0.226, 0.095), (0.080, 0.325, 0.112, 0.218, 0.090), (0.115, 0.300, 0.160, 0.200, 0.075)):
        _lock(m, "top_fringe", (x, y, -0.085), (tx, ty, -0.178 + 0.35 * max(abs(tx) - 0.09, 0)), wide, 0.034)
    for a in (-0.075, 0.0, 0.075):
        _lock(m, "low_nape", (a, 0.10, 0.118 - abs(a) * 0.35), (a * 0.85, -0.005, 0.110 - abs(a) * 0.3), 0.085, 0.024)
    _sideburns(m, 0.085)
    for x, z, tx, tz, h in ((-0.055, 0.03, -0.120, 0.045, 0.375), (0.015, 0.07, 0.050, 0.150, 0.372), (0.060, 0.0, 0.130, 0.010, 0.378)):
        _lock(m, "top_tuft", (x, 0.318, z), (tx, h, tz), 0.095, 0.045)


def _sideburns(m, to, wide=0.045):
    for s in (-1, 1):
        _lock(m, "low_side", (s * 0.154, 0.225, -0.030), (s * 0.156, to, -0.034), wide, 0.012)


def cropped(m):
    """Close to the skull, a straight edge over the brow."""
    m.begin("hair_cropped")
    _cap(m, "top", 0.008, line=(0.250, 0.246, 0.205, 0.200, 0.200, 0.200), lift=0.004)
    _back(m, "low", 0.060, 0.212, 0.006, 0.045)
    _sideburns(m, 0.10, 0.05)


def parted(m):
    """Combed over from a parting, full at the sides."""
    m.begin("hair_parted")
    _cap(m, "top", 0.022, line=(0.272, 0.252, 0.205, 0.200, 0.200, 0.200), lift=0.020)
    _back(m, "low", 0.030, 0.212, 0.022, 0.048)
    for x, y, tx, ty, wide in ((-0.060, 0.350, -0.158, 0.235, 0.100), (-0.045, 0.352, -0.115, 0.262, 0.090), (-0.030, 0.352, 0.040, 0.268, 0.105), (0.020, 0.352, 0.115, 0.244, 0.110), (0.080, 0.335, 0.168, 0.205, 0.095)):
        _lock(m, "top_fringe", (x, y, -0.080), (tx, ty, -0.176 + 0.5 * max(abs(tx) - 0.10, 0)), wide, 0.040)
    _sideburns(m, 0.045, 0.06)


def curly(m):
    """A round mop of curls."""
    m.begin("hair_curly")
    _cap(m, "top", 0.014)
    _back(m, "low", 0.050, 0.212, 0.016, 0.030)
    for i in range(10):
        ring = head_ring(0.268 if i not in (0, 1, 9) else 0.285, 0.018) - SKULL
        _blob(m, "top_curl", ring[i] * V(0.93, 1, 0.93), 0.058 + 0.008 * (i % 2), squash=1.0)
        if i % 2 == 0:
            _blob(m, "top_curl", (head_ring(0.318, 0.026) - SKULL)[i] + V(0, 0.014, 0), 0.062, squash=1.0)
    _blob(m, "top_curl", (0, 0.345, 0.0), 0.070)
    for i, y in ((3, 0.17), (4, 0.15), (5, 0.17), (6, 0.15), (7, 0.17), (4, 0.07), (5, 0.06), (6, 0.07)):
        _blob(m, "low_curl", (head_ring(y, 0.012) - SKULL)[i], 0.056, squash=1.0)


def long(m):
    """Down past the shoulders, parted in the middle."""
    m.begin("hair_long")
    _cap(m, "top", 0.020, line=(0.285, 0.250, 0.200, 0.195, 0.195, 0.195), lift=0.012)
    _back(m, "low", 0.000, 0.205, 0.016, 0.030)
    for s in (-1, 1):
        for x, tx, ty, wide in ((0.010, 0.090, 0.248, 0.100), (0.040, 0.150, 0.205, 0.105)):
            _lock(m, "top_fringe", (s * x, 0.345, -0.085), (s * tx, ty, -0.172 + 0.5 * max(tx - 0.10, 0)), wide, 0.036)
        # A lock before the ear, down over the collarbone.
        _lock(m, "low_side", (s * 0.158, 0.215, -0.045), (s * 0.135, -0.150, -0.075), 0.085, 0.026)
    rows = [(0.215, 0.172, -0.020, 0.182, W), (0.06, 0.170, 0.000, 0.172, W), (-0.06, 0.168, 0.020, 0.168, {"neck": 0.6, "cape1": 0.4}), (-0.17, 0.135, 0.075, 0.172, {"cape1": 1}), (-0.27, 0.060, 0.105, 0.165, {"cape1": 1})]
    rings = [np.array([SKULL + V(x, y, z) for x, z in ((w * 0.75, f), (w, f + (b - f) * 0.35), (w * 0.72, b - 0.03), (0, b), (-w * 0.72, b - 0.03), (-w, f + (b - f) * 0.35), (-w * 0.75, f))]) for y, w, f, b, _ in rows]
    m.ring_loft("low_fall", rings, [r[4] for r in rows])


def bun(m):
    """Drawn back to a knot, a strand loose at each temple."""
    m.begin("hair_bun")
    _cap(m, "top", 0.012, line=(0.275, 0.256, 0.205, 0.200, 0.200, 0.200), lift=0.012)
    _back(m, "low", 0.055, 0.212, 0.010, 0.046)
    for s in (-1, 1):
        _lock(m, "top_fringe", (s * 0.012, 0.336, -0.085), (s * 0.150, 0.215, -0.135), 0.115, 0.030)
        _lock(m, "low_side", (s * 0.156, 0.225, -0.045), (s * 0.150, 0.020, -0.075), 0.035, 0.012)
    _blob(m, "low_knot", (0, 0.290, 0.195), 0.086, squash=0.95)


def braid(m):
    """One thick braid down the back."""
    m.begin("hair_braid")
    _cap(m, "top", 0.014, line=(0.275, 0.250, 0.205, 0.200, 0.200, 0.200), lift=0.012)
    _back(m, "low", 0.045, 0.212, 0.012, 0.046)
    for s in (-1, 1):
        _lock(m, "top_fringe", (s * 0.012, 0.338, -0.085), (s * 0.135, 0.222, -0.158), 0.110, 0.034)
        _lock(m, "low_side", (s * 0.156, 0.225, -0.040), (s * 0.150, 0.050, -0.065), 0.045, 0.014)
    w = [W, {"head": 0.5, "neck": 0.5}, {"cape1": 1}, {"cape1": 1}, {"cape1": 0.6, "cape2": 0.4}, {"cape2": 1}, {"cape2": 1}]
    rings, z = [], (0.145, 0.150, 0.160, 0.164, 0.162, 0.160, 0.160)
    for i, y in enumerate((0.10, 0.01, -0.07, -0.15, -0.23, -0.30, -0.37)):
        r = (0.060, 0.046, 0.062, 0.046, 0.056, 0.030, 0.044)[i]
        rings.append(np.array([SKULL + V(a * r, y, z[i] + c * r * 0.8) for a, c in ((0.6, -1), (1, 0), (0.6, 1), (-0.6, 1), (-1, 0), (-0.6, -1))]))
    m.ring_loft("low_braid", rings, w)


def ring_(m):
    """Bald on top, a fringe of hair from ear to ear."""
    m.begin("hair_ring")
    _back(m, "low", 0.050, 0.200, 0.016, 0.046)
    _sideburns(m, 0.08, 0.05)
    for s in (-1, 1):
        for z, r in ((0.080, 0.050), (0.120, 0.045)):
            _blob(m, "low_tuft", (s * (0.150 - (z - 0.08) * 0.8), 0.135, z), r)


def _chin(m, part, rows, weights=None):
    """Hair on the jaw: rings (height, out, z it starts behind the ears at)."""
    rings = []
    for y, out, z in rows:
        r = head_ring(max(y, -0.034), out)
        r[:, 1] = SKULL[1] + y
        r[:, 2] = np.minimum(r[:, 2], z)
        rings.append(r)
    m.ring_loft(part, rings, weights or [W] * len(rings))


def moustache(m, part="lip"):
    for s in (-1, 1):
        _lock(m, part, (s * 0.004, 0.078, -0.158), (s * 0.078, 0.052, -0.156), 0.036, 0.022)


def beard_short(m):
    m.begin("beard_short")
    _chin(m, "jaw", [(-0.062, 0.004, -0.02), (-0.030, 0.020, -0.01), (0.010, 0.016, -0.01), (0.036, 0.012, -0.02)])
    for s in (-1, 1):
        _lock(m, "cheek", (s * 0.148, 0.02, -0.05), (s * 0.158, 0.15, -0.045), 0.05, 0.010)
        _lock(m, "cheek", (s * 0.105, 0.02, -0.150), (s * 0.140, 0.085, -0.105), 0.05, 0.012)
    moustache(m)


def beard_full(m):
    m.begin("beard_full")
    _chin(m, "jaw", [(-0.120, -0.030, -0.04), (-0.080, 0.022, -0.03), (-0.020, 0.036, -0.02), (0.036, 0.018, -0.02)])
    for s in (-1, 1):
        _lock(m, "cheek", (s * 0.150, 0.02, -0.05), (s * 0.160, 0.165, -0.045), 0.07, 0.014)
        _lock(m, "cheek", (s * 0.108, 0.02, -0.152), (s * 0.142, 0.095, -0.105), 0.06, 0.014)
        _lock(m, "tip", (s * 0.05, -0.09, -0.135), (s * 0.035, -0.170, -0.130), 0.07, 0.03)
    _lock(m, "tip", (0, -0.09, -0.150), (0, -0.190, -0.145), 0.08, 0.03)
    moustache(m)


def beard_long(m):
    m.begin("beard_long")
    n, c = {"head": 1}, {"head": 0.6, "chest": 0.4}
    _chin(m, "jaw", [(-0.200, -0.015, -0.07), (-0.120, 0.014, -0.05), (-0.040, 0.034, -0.02), (0.036, 0.018, -0.02)], [c, {"head": 0.85, "chest": 0.15}, n, n])
    for s in (-1, 1):
        _lock(m, "cheek", (s * 0.150, 0.02, -0.05), (s * 0.160, 0.165, -0.045), 0.07, 0.014)
        _lock(m, "cheek", (s * 0.108, 0.02, -0.152), (s * 0.142, 0.095, -0.105), 0.06, 0.014)
        _lock(m, "tip", (s * 0.035, -0.17, -0.135), (s * 0.024, -0.265, -0.165), 0.06, 0.03, c)
    _lock(m, "tip", (0, -0.16, -0.145), (0, -0.310, -0.170), 0.07, 0.03, c)
    moustache(m)


def moustaches(m):
    m.begin("moustache")
    moustache(m)


STYLES = (short, cropped, parted, curly, long, bun, braid, ring_, beard_short, beard_full, beard_long, moustaches)


def make(m):
    for style in STYLES:
        style(m)


def paint(b):
    m = b.on("hair_", "beard_", "moustache/")
    b.strands(m, "hair", 1)
    y = b.y - SKULL[1]
    # Lit where it turns over at the crown, dark at the roots and under the fringe.
    top = b.on(*(f"hair_{n}/top" for n in ("short", "cropped", "parted", "curly", "long", "bun", "braid")))
    b.light(top & (y > 0.27) & (y < 0.305), 0.10)
    b.light(m & (y < 0.10) & (b.z > 0), -0.10)
    b.light(b.on("beard_") & (y < -0.02), -0.06)
    b.light(m & (b.n[:, 1] < -0.6), -0.25)
    bt = b.on("hair_braid/low_braid")
    k = (np.floor(b.v / 2) + (b.u > -0.5)) % 2
    b.light(bt, 0.0)
    b.shade = np.where(bt & (k == 0), b.shade - 0.16, b.shade)
    # What ties it.
    b.put(bt & (y < -0.29) & (y > -0.335), "trim", 1.0)
