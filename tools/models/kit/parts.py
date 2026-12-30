"""Pieces of animals several families are made of: eyes with their lids, teeth, claws, paws,
hooves, horns, round and pointed ears."""

import numpy as np

from .geom import section
from .xf import V, unit


def eye(m, r, x, plane, at=((0.0, -0.10), (0.92, -0.02), (0.92, 0.70), (0.0, 0.62)), out=0.004, cols=3, rows=2, name="eye", lid=0.88):
    """An eye on the flat of the face `plane` (its corners: outer top, inner top, outer
    bottom, inner bottom), and a lid behind it that slides out over it as the `lids` bone
    grows. `at` are its corners across and down the plane, from the outer top clockwise."""
    a, b, d, e = (np.array(p, float) for p in plane)
    n = np.cross(b - a, d - a) * -x
    n = n / np.linalg.norm(n)
    on = lambda u, v: (a * (1 - u) + b * u) * (1 - v) + (d * (1 - u) + e * u) * v
    outer_top, inner_top, inner_bot, outer_bot = (on(u, v) + n * out for u, v in at)
    # Clockwise as seen from outside: its right eye is at the viewer's left.
    corners = [outer_top, inner_top, inner_bot, outer_bot] if x > 0 else [inner_top, outer_top, outer_bot, inner_bot]
    side = "_l" if x < 0 else "_r"
    m.decal(name + side, corners, cols, rows, "head")
    o = r.at["lids"]
    m.decal(name.replace("eye", "lid") + side, [o + (q - o) * lid for q in corners], cols, rows, "lids")


def tooth(m, at, to, w, bone, part="teeth"):
    at = np.array(at, float)
    b = [at + V(i * w, 0, j * w) for i, j in ((-1, -1), (1, -1), (1, 1), (-1, 1))]
    m.tuft(part, b, to, bone)


def paw(m, r, leg, wide, high=0.088, long=0.088, heel=0.05, rise=0.058, claws=0, claw=0.05, w=None):
    """A wedge: a heel, a tall knuckle and toes sloping to the ground."""
    t = r.at[f"{leg}_toe"]
    x, z = t[0], t[2]
    sec = lambda dz, top, half: section(z + dz, top, 0.0, half, flat=0.6, base=0.92, up=0.55, low=0.2, tuck=1.0, x=x)
    rings = [sec(heel, rise, wide * 0.72), sec(0.010, high, wide * 0.95), sec(-long * 0.51, high * 0.84, wide * 1.06), sec(-long, high * 0.41, wide * 0.85)]
    foot, toe = f"{leg}_foot", f"{leg}_toe"
    m.loft(f"{leg}_paw", rings, [{foot: 0.5, toe: 0.5}, {foot: 0.35, toe: 0.65}, toe, toe])
    for i in range(claws):
        cx = x + wide * 0.62 * (i / (claws - 1) * 2 - 1)
        c = V(cx, high * 0.30, z - long * 0.93)
        s = wide * 0.13
        m.tuft("claw", [c + V(-s, 0, 0), c + V(0, s * 1.4, 0), c + V(s, 0, 0), c + V(0, -s, 0.005)], c + V(0, -high * 0.24, -claw), toe)


def hoof(m, r, leg, wide, high=0.075, long=0.075, back=0.045, cleft=True):
    """A hoof, in two toes (or one, a horse's), sloping forward to the ground."""
    t = r.at[f"{leg}_toe"]
    foot, toe = f"{leg}_foot", f"{leg}_toe"
    # The pastern down to it.
    halves = ((-1, 0.5), (1, 0.5)) if cleft else ((0, 1.0),)
    for side, share in halves:
        half = wide * (0.46 if cleft else 0.95)
        cx = t[0] + side * wide * 0.5
        top = [V(cx - half * 0.86, high, t[2] - long * 0.28), V(cx + half * 0.86, high, t[2] - long * 0.28), V(cx + half * 0.86, high, t[2] + back * 0.8), V(cx - half * 0.86, high, t[2] + back * 0.8)]
        tip = 0.55 if cleft else 0.8
        sole = [V(cx - half * tip - side * half * 0.2, 0, t[2] - long), V(cx + half * tip - side * half * 0.2, 0, t[2] - long), V(cx + half, 0, t[2] + back), V(cx - half, 0, t[2] + back)]
        m.loft(f"{leg}_hoof", [np.array(top), np.array(sole)], [{foot: 0.4, toe: 0.6}, toe])


def horn(m, part, points, widths, w, sides=4, turn=0.0):
    """A horn or a tine along `points`, `widths` its half width at each; the last to a
    point if 0."""
    points = [np.array(p, float) for p in points]
    rings = []
    up = V(0, 0, 1)
    for i, p in enumerate(points):
        d = unit(points[min(i + 1, len(points) - 1)] - points[max(i - 1, 0)])
        a = unit(np.cross(d, up) if abs(np.dot(d, up)) < 0.9 else np.cross(d, V(0, 1, 0)))
        b = np.cross(d, a)
        k = max(widths[i], 0.002)
        rings.append(np.array([p + (a * np.cos(q) + b * np.sin(q)) * k for q in turn + np.arange(sides) * 2 * np.pi / sides]))
    m.loft(part, rings, [w] * len(points))


def round_ear(m, r, side, size, deep, tilt=0.0, out=0.3):
    """A round ear: a half disc with a hollow front."""
    x = -1 if side == "l" else 1
    o = r.at[f"ear_{side}"]
    w = f"ear_{side}"
    shape = [(-0.95, -0.35), (-0.95, 0.35), (-0.5, 0.95), (0.5, 0.95), (0.95, 0.35), (0.95, -0.35)]
    face = lambda k, z: [o + V(a * size * k * x + b * size * out * x, b * size * k + size * 0.35, z - b * size * tilt) for a, b in shape]
    front, back = face(1.0, -deep * 0.5), face(0.8, deep * 0.5)
    m.loft(f"ear_{side}", [np.array(back), np.array(front)], [w, w], caps=(True, False))
    ids = [m.vert(p, w) for p in front]
    mid = m.vert(np.mean(front, axis=0) + V(0, 0, deep * 0.45), w)
    for i in range(len(ids)):
        a, b = ids[i], ids[(i + 1) % len(ids)]
        pa, pb, pc = m.verts[a], m.verts[b], m.verts[mid]
        if np.cross(pb - pa, pc - pa)[2] > 0:
            a, b = b, a
        m.tri(a, b, mid, f"earin_{side}", "z-")


def leaf_ear(m, r, side, along, wide, thick, hollow=0.35):
    """A long ear (a deer's, a cow's, a rabbit's): a pointed leaf from its root along
    `along`, its open side forward."""
    x = -1 if side == "l" else 1
    o = r.at[f"ear_{side}"]
    w = f"ear_{side}"
    d = np.array(along, float) * V(x, 1, 1)
    long = np.linalg.norm(d)
    d = d / long
    a = unit(np.cross(d, V(0, 0, -1)))
    front = unit(np.cross(a, d))
    if front[2] > 0:
        front, a = -front, -a
    steps = ((0.0, 0.45), (0.42, 1.0), (0.78, 0.72))
    left = [m.vert(o + d * long * t - a * wide * k + front * thick * 0.4, w) for t, k in steps]
    right = [m.vert(o + d * long * t + a * wide * k + front * thick * 0.4, w) for t, k in steps]
    deep = [m.vert(o + d * long * t - front * thick * (hollow - 0.4), w) for t, _ in steps]
    back = [m.vert(o + d * long * t - front * thick, w) for t, _ in steps]
    tip = m.vert(o + d * long, w)

    def face(p, q, s, part, axis, toward):
        P, Q, S = m.verts[p], m.verts[q], m.verts[s]
        if np.dot(np.cross(Q - P, S - P), toward) < 0:
            q, s = s, q
        m.tri(p, q, s, part, axis)

    inner, outer = f"earin_{side}", f"ear_{side}"
    for edge, sign in ((left, -1), (right, 1)):
        for i in range(2):
            face(edge[i], edge[i + 1], deep[i], inner, "z-", front)
            face(edge[i + 1], deep[i + 1], deep[i], inner, "z-", front)
            face(edge[i], edge[i + 1], back[i], outer, None, a * sign - front * 0.8)
            face(edge[i + 1], back[i + 1], back[i], outer, None, a * sign - front * 0.8)
        face(edge[2], tip, deep[2], inner, "z-", front)
        face(edge[2], tip, back[2], outer, None, a * sign - front * 0.8)


def ridge(m, part, points, half, lean=0.05, dip=0.55):
    """A standing crest of hair: a thin wedge along `points` (z, y, height, bone) from the
    front back, its top edge in points that lean back."""
    left, right, top = [], [], []
    for i, (z, y, h, bone) in enumerate(points):
        left.append(m.vert(V(-half, y, z), bone))
        right.append(m.vert(V(half, y, z), bone))
        top.append(m.vert(V(0, y + h, z + lean), bone))
    for i in range(len(points) - 1):
        (z0, y0, h0, b0), (z1, y1, h1, b1) = points[i], points[i + 1]
        t = 0.62
        notch = m.vert(V(0, y0 + (y1 - y0) * t + (h0 + h1) / 2 * dip, z0 + (z1 - z0) * t + lean * 0.8), {b0: 0.5, b1: 0.5} if b0 != b1 else b0)
        for side, x in ((left, -1), (right, 1)):
            for a, b, c in ((side[i], top[i], notch), (side[i], notch, side[i + 1]), (side[i + 1], notch, top[i + 1])):
                A, B, C = m.verts[a], m.verts[b], m.verts[c]
                if np.cross(B - A, C - A)[0] * x < 0:
                    b, c = c, b
                m.tri(a, b, c, part, "x+" if x > 0 else "x-")
    m.tri(left[0], right[0], top[0], part, "z-")
    m.tri(right[-1], left[-1], top[-1], part, "z+")
