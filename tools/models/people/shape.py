"""Shaping people and what they wear: a mesh whose every part is of a piece (a tunic, a
beard) and a region of the body it lies on, tubes round the trunk and the limbs at some way
out from the skin, plates, tufts and flat pixels."""

import numpy as np

from kit.geom import Mesh, limb
from kit.xf import V, rx, ry

from . import frame
from .frame import ANKLE, ARM, ELBOW, HIP, KNEE, LEG, SHOULDER, TRUNK, WRIST, between, trunk_weights


class Dress(Mesh):
    """A mesh built piece by piece. Parts are named `piece/region/detail`; a piece may hide
    regions of the body or of what lies under it."""

    def __init__(self):
        super().__init__()
        self.piece = None
        self.hides = {}
        # (parts, brush): what each part is painted as, in order.
        self.paints = []

    def begin(self, piece, hides=()):
        self.piece = piece
        self.hides[piece] = list(hides)

    def name(self, part):
        return f"{self.piece}/{part}"

    def vert(self, p, w):
        return super().vert(p, w)

    def stuff(self, part, paint):
        """Parts of this piece starting with `part` are painted by `paint(brush, texels)`."""
        self.paints.append((self.name(part), paint))

    def ring_loft(self, part, rings, weights, caps=(True, True), axis=None):
        return self.loft(self.name(part), rings, weights, caps, axis)

    def both(self, make):
        """Makes one side (the right) and mirrors it."""
        f, v = len(self.faces), len(self.verts)
        make()
        self.mirror(f, v)


def oval(y, w, front, back, x=0.0, z=0.0, corner=0.46, flat=0.62, lean=0.0):
    """Eight points round a chamfered box lying level at `y`: a front, two front corners,
    sides, and a back. `flat` is the share of its width the front and back keep."""
    pts = [(w * flat, -front), (w, -front * corner), (w, back * corner), (w * flat, back), (-w * flat, back), (-w, back * corner), (-w, -front * corner), (-w * flat, -front)]
    return np.array([V(x + px, y + lean * pz, z + pz) for px, pz in pts])


def trunk(m, part, levels, out=0.0, caps=(False, False), widen=None):
    """A tube round the trunk through `levels` (heights), `out` from the skin; `widen(y)` a
    share more, for a skirt's flare."""
    rings, weights = [], []
    for y in levels:
        w, f, b = between(TRUNK, y)
        o = out(y) if callable(out) else out
        k = widen(y) if widen else 0.0
        rings.append(oval(y, w + o + k, f + o + k, b + o + k))
        weights.append(trunk_weights(y))
    return m.ring_loft(part, rings, weights, caps)


def hang(x, y, follow=0.85):
    """What cloth that hangs from the waist follows at `x`, `y`: the hips, and lower down
    the leg on its side, between the two half of each."""
    if y > frame.HIP[1] + 0.05:
        return trunk_weights(y)
    k = follow * float(np.clip((frame.HIP[1] + 0.05 - y) / 0.17, 0, 1))
    side = float(np.clip(0.5 + x / 0.26, 0, 1))
    low = float(np.clip((frame.KNEE[1] - y) / 0.25, 0, 1)) * 0.45
    q = {"pelvis": 1 - k}
    for leg, share in (("l", 1 - side), ("r", side)):
        q[f"thigh_{leg}"] = k * share * (1 - low)
        q[f"shin_{leg}"] = k * share * low
    return q


def skirt(m, part, top, bottom, flare, out=0.012, rows=3, folds=0.0, sides=16, square=0.55, jag=0.0):
    """A skirt from the waist, which swings with the legs. `folds` puts pleats in it, `jag`
    tears its hem."""
    rings, weights = [], []
    for i in range(rows + 1):
        k = i / rows
        y0 = top + (bottom - top) * k
        w, f, b = between(TRUNK, max(y0, 0.87))
        g = out + flare * k
        ring, ws = [], []
        for j in range(sides):
            a = 2 * np.pi * (j + 0.5) / sides
            c, s = np.cos(a), np.sin(a)
            px, pz = np.sign(c) * abs(c) ** square, np.sign(s) * abs(s) ** square
            pleat = 1 + folds * k * (1 if j % 2 else -1)
            x, z = px * (w + g) * pleat, pz * ((f if pz < 0 else b) + g) * pleat
            y = y0 + (jag * (1 if j % 2 else -1) if i == rows else 0)
            ring.append(V(x, y, z))
            ws.append(hang(x, y0))
        rings.append(np.array(ring))
        weights.append(ws)
    ids = m.ring_loft(part, rings, weights, (False, False))
    lining(m, part, ids[-1], 0.03)
    return ids


def sheet(m, part, grid, weights, thick=0.010, out=None):
    """A sheet of cloth through `grid` (rows of points, left to right as seen from outside),
    with an inside `part_in` and a hem. `weights` a row of rows alike, or a function of a
    point. `out` is the way its outside looks, if it is not the way its rows and columns
    turn."""
    rows, cols = len(grid), len(grid[0])
    g = np.array(grid, float)
    normal = np.zeros_like(g)
    for i in range(rows):
        for j in range(cols):
            a = g[min(i + 1, rows - 1), j] - g[max(i - 1, 0), j]
            b = g[i, min(j + 1, cols - 1)] - g[i, max(j - 1, 0)]
            n = np.cross(a, b)
            normal[i, j] = n / max(np.linalg.norm(n), 1e-9)
    w = weights if callable(weights) else None
    top = [[m.vert(g[i, j], w(g[i, j]) if w else weights[i][j]) for j in range(cols)] for i in range(rows)]
    low = [[m.vert(g[i, j] - normal[i, j] * thick, m.weights[top[i][j]]) for j in range(cols)] for i in range(rows)]
    name, inside = m.name(part), m.name(part + "_in")
    for i in range(rows - 1):
        for j in range(cols - 1):
            m.quad(top[i][j], top[i + 1][j], top[i + 1][j + 1], top[i][j + 1], name)
            m.quad(low[i][j], low[i][j + 1], low[i + 1][j + 1], low[i + 1][j], inside)
    rim = [top[0][j] for j in range(cols)] + [top[i][-1] for i in range(1, rows)] + [top[-1][j] for j in range(cols - 2, -1, -1)] + [top[i][0] for i in range(rows - 2, 0, -1)]
    under = [low[0][j] for j in range(cols)] + [low[i][-1] for i in range(1, rows)] + [low[-1][j] for j in range(cols - 2, -1, -1)] + [low[i][0] for i in range(rows - 2, 0, -1)]
    for k in range(len(rim)):
        n = (k + 1) % len(rim)
        m.quad(rim[k], rim[n], under[n], under[k], name)


def lining(m, part, ring, up=0.0):
    """The inside of a hem, so no one sees through a skirt: a lid across it."""
    middle = np.mean([m.verts[i] for i in ring], axis=0) + V(0, up, 0)
    w = {}
    for i in ring:
        for k, v in m.weights[i].items():
            w[k] = w.get(k, 0) + v
    c = m.vert(middle, w)
    n = len(ring)
    for i in range(n):
        a, b = ring[i], ring[(i + 1) % n]
        if np.cross(m.verts[b] - m.verts[a], m.verts[c] - m.verts[a])[1] > 0:
            a, b = b, a
        m.tri(a, b, c, m.name(part + "_in"), "y-")


ARM_AT = [SHOULDER, ELBOW, WRIST]
LEG_AT = [HIP, KNEE, ANKLE]


def _tube(m, part, at, bones, table, stops, out, caps, soft):
    secs = []
    for s in stops:
        o = out(s) if callable(out) else out
        w, f, b = between(table, s)
        secs.append((s, w + o, f + o, b + o))
    return limb(m, m.name(part), at, bones, secs, sides=8, caps=caps, soft=soft)


def arm(m, part, stops, out=0.0, caps=(True, True)):
    """A sleeve (or the arm itself) round the right arm: 0 the shoulder, 1 the elbow, 2 the
    wrist."""
    return _tube(m, part, ARM_AT, ["arm_r", "fore_r"], ARM, stops, out, caps, 0.10)


def leg(m, part, stops, out=0.0, caps=(True, True)):
    return _tube(m, part, LEG_AT, ["thigh_r", "shin_r"], LEG, stops, out, caps, 0.09)


def plate(m, part, corners, thick, w, bulge=0.0, axis=None):
    """A bent plate over the loop `corners` (four, in order), standing `thick` proud of the
    body, its middle `bulge` further."""
    c = [np.array(p, float) for p in corners]
    n = np.cross(c[2] - c[0], c[3] - c[1])
    n = n / np.linalg.norm(n)
    away = np.mean(c, axis=0) * V(1, 0, 1)
    if n @ away < 0:
        n = -n
    top = [m.vert(p + n * thick, w) for p in c]
    low = [m.vert(p, w) for p in c]
    mid = m.vert(np.mean(c, axis=0) + n * (thick + bulge), w)
    for i in range(4):
        j = (i + 1) % 4
        m.tri(top[j], mid, top[i], m.name(part), axis)
        m.tri(low[i], low[j], top[j], m.name(part))
        m.tri(low[i], top[j], top[i], m.name(part))
    _outward(m, 12, np.mean(c, axis=0) - n * 0.03)
    # And its inside, for where it stands off what it covers.
    m.tri(low[0], low[1], low[2], m.name(part))
    m.tri(low[0], low[2], low[3], m.name(part))
    _outward(m, 2, np.mean(c, axis=0) + n * 0.03)


def _outward(m, count, inside):
    for i in range(len(m.faces) - count, len(m.faces)):
        (a, b, c), p, ax = m.faces[i]
        A, B, C = m.verts[a], m.verts[b], m.verts[c]
        if np.dot(np.cross(B - A, C - A), (A + B + C) / 3 - inside) < 0:
            m.faces[i] = ((a, c, b), p, ax)


def box(m, part, middle, half, w, turn=None, taper=1.0, axis=None):
    """A box, its top (the way it is turned) `taper` of its foot."""
    r = np.eye(3) if turn is None else turn
    hx, hy, hz = half
    low = np.array([middle + r @ V(x * hx, -hy, z * hz) for x, z in ((-1, -1), (1, -1), (1, 1), (-1, 1))])
    high = np.array([middle + r @ V(x * hx * taper, hy, z * hz * taper) for x, z in ((-1, -1), (1, -1), (1, 1), (-1, 1))])
    return m.ring_loft(part, [low, high], [w, w], axis=axis)


def tendril(m, part, points, radii, weights, sides=5):
    """A root, a hook, anything thin that bends: round `points` in turn, as thick as `radii`."""
    rings = []
    for i, (p, r) in enumerate(zip(points, radii)):
        a, b = points[max(i - 1, 0)], points[min(i + 1, len(points) - 1)]
        d = np.array(b, float) - np.array(a, float)
        d /= max(np.linalg.norm(d), 1e-9)
        side = np.cross(d, V(0.3, 0.2, 1.0))
        side /= np.linalg.norm(side)
        up = np.cross(side, d)
        rings.append(np.array([np.array(p, float) + side * r * np.cos(t) + up * r * np.sin(t) for t in np.arange(sides) * 2 * np.pi / sides]))
    m.ring_loft(part, rings, [weights] * len(rings) if isinstance(weights, dict) else weights)
