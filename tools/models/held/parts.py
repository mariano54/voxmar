"""Paints and pieces the weapons and tools share."""

import math

from kit import V, hash01, noise


def grain(t, seed=1, along=26, across=150):
    """Marks drawn out up the haft, as wood grain and a whetstone's strokes are."""
    return noise(t.at.x * across + 7, t.at.y * along, t.at.z * across, seed) - 0.5


def wood(base=3.8, seed=11, ramp="wood"):
    def paint(t):
        shade = base + grain(t, seed) * 3.0 + 0.7 * (t.n.x < -0.4) + 0.4 * (t.n.z > 0.4)
        if hash01(t.i // 2, t.j // 5, seed) > 0.95:
            shade -= 1.7  # a knot
        return ramp, shade

    return paint


def bark(seed=13):
    def paint(t):
        return "wood", 2.6 + (noise(t.at.x * 200, t.at.y * 60, t.at.z * 200, seed) - 0.5) * 3.4

    return paint


def bound(ramp="wrap", base=0.3):
    """A strap or cord wound round: each turn lit on its top, dark under it, and stepping a
    texel lower as it goes round."""

    def paint(t):
        row = (t.j + (t.i * 2) // max(t.w, 1)) % 3
        return ramp, (4.9, 4.0, 2.2)[row] + base + (hash01(t.i, t.j, 5) - 0.5) * 0.7

    return paint


def metal(base=4.4, seed=1, ramp="metal", edge=None):
    """Beaten metal: strokes along it, a bright rim; `edge(t)` gives how near its cutting
    edge a texel is (1 on it)."""

    def paint(t):
        shade = base + grain(t, seed, 60, 60) * 2.0 + 0.8 * (t.n.y > 0.5) - 0.8 * (t.n.y < -0.5)
        if edge:
            near = edge(t)
            if near > 0.86:
                return ramp, 6.9
            if near > 0.62:
                shade += 1.0
        if hash01(t.i, t.j, seed + 40) > 0.975:
            shade -= 1.4
        return ramp, shade

    return paint


def knapped(seed=3, edge=None, base=3.7):
    """Struck stone: hollows where flakes came off, pale along the edge."""

    def paint(t):
        cell = noise(t.at.x * 70 + t.at.y * 95, t.at.y * 60 - t.at.z * 110, seed, seed)
        ridge = abs(noise(t.at.y * 120, t.at.z * 120, seed + 2, seed) - 0.5)
        shade = base + (cell - 0.5) * 4.6 + (1.0 if ridge < 0.05 else 0.0)
        if edge and edge(t) > 0.82:
            shade = max(shade, 5.6)
        return "metal", shade

    return paint


def bone(base=5.0, seed=17):
    def paint(t):
        shade = base + grain(t, seed, 40, 90) * 1.6
        if hash01(t.i // 2, t.j // 2, seed) > 0.94:
            shade -= 1.5
        return "accent", shade

    return paint


def flat(ramp, shade):
    return lambda t: (ramp, shade)


def haft(m, low, high, thick, paint, crook=0.0, end=None, sides=6, steps=5):
    """A haft up Y, a little thicker where it is gripped, crooked by so much if it was only a
    branch."""
    stops = []
    for k in range(steps + 1):
        s = k / steps
        y = low + (high - low) * s
        swell = 1 + 0.12 * math.exp(-((y / 0.07) ** 2)) + (0.10 if k == 0 else 0)
        off = crook * math.sin(s * 5.2 + 0.7) * min(1, abs(y) / 0.08)
        stops.append((y, thick * 0.86 * swell, thick * swell, off, off * 0.7))
    m.tube(stops, paint, sides=sides, start=end or paint, end=end or paint, turn=math.pi / sides)


def slab(m, stops, paint, start=None, end=None):
    """A flat piece along -Z through stops of (z, low y, high y, half thickness): an axe's
    head, a blade across the haft."""
    rings = [m.ring([(t, low, z), (t, high, z), (-t, high, z), (-t, low, z)]) for z, low, high, t in stops]
    return m.loft(rings, paint, start=start, end=end)


def ridged(m, stops, paint, start=None, end=None):
    """As [`slab`], but with a ridge down each side: six-sided."""
    rings = []
    for z, low, high, t in stops:
        mid, rim = (low + high) / 2, t * 0.45
        rings.append(m.ring([(rim, low, z), (t, mid, z), (rim, high, z), (-rim, high, z), (-t, mid, z), (-rim, low, z)]))
    return m.loft(rings, paint, start=start, end=end)


def bent(m, path, paint, start=None, end=None):
    """A bar through places of (y, z, half height, half thickness), in the plane it swings in."""
    rings = []
    for k, (y, z, tall, thick) in enumerate(path):
        (y0, z0), (y1, z1) = path[max(k - 1, 0)][:2], path[min(k + 1, len(path) - 1)][:2]
        way = V(0, y1 - y0, z1 - z0).normalized()
        across = V(0, -way.z, way.y)
        at = V(0, y, z)
        rings.append(m.ring([at + across * (b * tall) + V(a * thick, 0, 0) for a, b in ((1, -0.6), (1, 0.6), (0.5, 1), (-0.5, 1), (-1, 0.6), (-1, -0.6), (-0.5, -1), (0.5, -1))]))
    return m.loft(rings, paint, start=start, end=end)
