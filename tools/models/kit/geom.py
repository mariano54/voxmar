"""Building low-poly bodies: sections joined into lofts, limbs, tufts of fur and small
flat pieces (eyes) with pixels of their own. Every face knows the part it belongs to, and
every vertex the bones it follows."""

from dataclasses import dataclass, field

import numpy as np

from .xf import V, rx, unit


@dataclass
class Mesh:
    verts: list = field(default_factory=list)
    weights: list = field(default_factory=list)
    # (vertex indices of a triangle, part, chart axis or None)
    faces: list = field(default_factory=list)
    # name -> (four corner vertices from the top left round, columns, rows)
    decals: dict = field(default_factory=dict)

    def vert(self, p, w):
        self.verts.append(np.array(p, float))
        if isinstance(w, str):
            w = {w: 1.0}
        total = sum(w.values())
        self.weights.append({k: v / total for k, v in w.items() if v > 1e-4})
        return len(self.verts) - 1

    def tri(self, a, b, c, part, axis=None):
        if len({a, b, c}) == 3:
            self.faces.append(((a, b, c), part, axis))

    def quad(self, a, b, c, d, part, axis=None):
        """Split along its shorter diagonal, so its planes fall where the form does."""
        p = self.verts
        if np.linalg.norm(p[a] - p[c]) <= np.linalg.norm(p[b] - p[d]):
            self.tri(a, b, c, part, axis)
            self.tri(a, c, d, part, axis)
        else:
            self.tri(a, b, d, part, axis)
            self.tri(b, c, d, part, axis)

    def loft(self, part, rings, weights, caps=(True, True), axis=None):
        """Joins `rings` (each the same number of points round) into a skin; `weights` a
        dict (or bone name) for each ring, or a list of them for its points."""
        n = len(rings[0])
        first = len(self.faces)
        ids = []
        for ring, w in zip(rings, weights):
            each = w if isinstance(w, list) else [w] * n
            ids.append([self.vert(p, q) for p, q in zip(ring, each)])
        for r, s in zip(ids, ids[1:]):
            for i in range(n):
                j = (i + 1) % n
                self.quad(r[i], r[j], s[j], s[i], part, axis)
        for ring, on in ((ids[0], caps[0]), (ids[-1], caps[1])):
            if on:
                for i in range(1, n - 1):
                    self.tri(ring[0], ring[i], ring[i + 1], part, axis)
        # Facing out: away from the middle of the ring each face is nearest.
        middles = [np.mean(np.array(r), axis=0) for r in rings]
        score = 0.0
        for (f, _, _) in self.faces[first:]:
            a, b, c = (self.verts[i] for i in f)
            m = (a + b + c) / 3
            normal = np.cross(b - a, c - a)
            mid = min(middles, key=lambda q: np.linalg.norm(q - m))
            score += np.dot(normal, m - mid)
        if score < 0:
            for i in range(first, len(self.faces)):
                (a, b, c), p, ax = self.faces[i]
                self.faces[i] = ((a, c, b), p, ax)
        if caps[0]:
            self._cap_out(ids[0], middles[1], first)
        if caps[1]:
            self._cap_out(ids[-1], middles[-2], first)
        return ids

    def _cap_out(self, ring, inside, first):
        ring = set(ring)
        for i in range(first, len(self.faces)):
            (a, b, c), p, ax = self.faces[i]
            if {a, b, c} <= ring:
                pa, pb, pc = self.verts[a], self.verts[b], self.verts[c]
                if np.dot(np.cross(pb - pa, pc - pa), (pa + pb + pc) / 3 - inside) < 0:
                    self.faces[i] = ((a, c, b), p, ax)

    def tuft(self, part, base, tip, w, tip_w=None, axis=None):
        """A lock of fur: a little pyramid from the loop `base` to `tip`."""
        base = [np.array(b, float) for b in base]
        ids = [self.vert(b, w) for b in base]
        t = self.vert(tip, tip_w or w)
        middle = np.mean(base, axis=0)
        for i in range(len(ids)):
            a, b = ids[i], ids[(i + 1) % len(ids)]
            pa, pb = self.verts[a], self.verts[b]
            m = (pa + pb + self.verts[t]) / 3
            inside = middle * 0.6 + np.array(tip) * 0.4
            if np.dot(np.cross(pb - pa, self.verts[t] - pa), m - inside) < 0:
                a, b = b, a
            self.tri(a, b, t, part, axis)

    def decal(self, name, corners, cols, rows, w):
        """A flat piece of `cols` by `rows` pixels; corners from the top left, clockwise
        as seen."""
        ids = [self.vert(p, w) for p in corners]
        self.decals[name] = (ids, cols, rows)

    def hit(self, part, start, way):
        """Where a ray first meets `part`: for an eye to be laid on a head as it is."""
        way, start = unit(np.array(way, float)), np.array(start, float)
        best = None
        for (a, b, c), p, _ in self.faces:
            if p != part:
                continue
            A, e, f = self.verts[a], self.verts[b] - self.verts[a], self.verts[c] - self.verts[a]
            h = np.cross(way, f)
            d = np.dot(e, h)
            if abs(d) < 1e-12:
                continue
            u = np.dot(start - A, h) / d
            q = np.cross(start - A, e)
            v, t = np.dot(way, q) / d, np.dot(f, q) / d
            if u >= -1e-6 and v >= -1e-6 and u + v <= 1 + 1e-6 and t > 0 and (best is None or t < best):
                best = t
        assert best is not None, f"{part} is not there"
        return start + way * best

    def eye(self, name, part, bone, corners, way, cols, rows, off=0.004, lid=None, shut=0.90):
        """An eye laid on `part`, the way it is looked at: its four `corners` (points, from
        the top left, clockwise as seen) sent along `way` until they meet it, a flat piece
        through where they do, `off` proud. `lid`, a bone, has a lid under it."""
        way = unit(np.array(way, float))
        c = [self.hit(part, np.array(q, float) - way, way) for q in corners]
        mid = sum(c) / 4
        n = unit(np.cross(c[1] - c[3], c[0] - c[2]))
        n = n if np.dot(n, way) < 0 else -n
        # Flat, and wholly outside the head: on its foremost corner.
        a, b, d, e = (np.array(q, float) for q in corners)
        within = [self.hit(part, (a * (1 - u) + b * u) * (1 - v) + (e * (1 - u) + d * u) * v - way, way) for u in (0.25, 0.5, 0.75) for v in (0.25, 0.5, 0.75)]
        far = max(np.dot(q - mid, n) for q in c + within)
        flat = [q - n * (np.dot(q - mid, n) - far * 0.9 - off) for q in c]
        self.decal(name, flat, cols, rows, bone)
        if lid:
            o = self.lid_at
            self.decal(name.replace("eye", "lid"), [o + (q - o) * shut for q in flat], cols, rows, lid)

    def mirror(self, first_face, first_vert, rename=None):
        """Copies everything made since to the other side, its bones' `_l`/`_r` swapped."""

        def other(n):
            for a, b in (("fl_", "fr_"), ("hl_", "hr_"), ("fr_", "fl_"), ("hr_", "hl_")):
                if n.startswith(a):
                    return b + n[len(a):]
            if len(n) > 2 and n[0] in "lr" and n[1].isdigit() and n[2] == "_":
                return ("r" if n[0] == "l" else "l") + n[1:]
            if n.endswith("_l"):
                return n[:-2] + "_r"
            if n.endswith("_r"):
                return n[:-2] + "_l"
            return n

        shift = {}
        for i in range(first_vert, len(self.verts)):
            p = self.verts[i] * V(-1, 1, 1)
            shift[i] = self.vert(p, {other(k): v for k, v in self.weights[i].items()})
        for (a, b, c), part, ax in list(self.faces[first_face:]):
            self.faces.append(((shift[a], shift[c], shift[b]), other(part), ax))
        for name, (ids, cols, rows) in list(self.decals.items()):
            if ids[0] in shift and ids[0] >= first_vert and other(name) not in self.decals:
                a, b, c, d = ids
                self.decals[other(name)] = ([shift[b], shift[a], shift[d], shift[c]], cols, rows)


def section(z, top, bot, half, flat=0.55, base=0.5, up=0.72, low=0.3, tuck=0.82, pitch=0.0, x=0.0, lean=0.0):
    """Eight points round a chamfered box, across the body at `z`: a flat back, a shoulder,
    a side, and an underside. `half` is half its width; `flat` and `base` the shares of it
    the back and the underside keep, `up` and `low` how high the side runs, `tuck` how
    far in its lower edge is. `pitch` leans it (nose up)."""
    h = top - bot
    pts = [
        (half * flat, top), (half, bot + h * up), (half * tuck, bot + h * low), (half * base, bot),
        (-half * base, bot), (-half * tuck, bot + h * low), (-half, bot + h * up), (-half * flat, top),
    ]
    mid = V(x, (top + bot) / 2, z)
    r = rx(pitch)
    return np.array([mid + r @ V(px, py - (top + bot) / 2, lean * (py - (top + bot) / 2)) for px, py in pts])


def along(points, s):
    """The place `s` of the way down a chain (a whole number at each joint)."""
    i = int(np.clip(np.floor(s), 0, len(points) - 2))
    return points[i] + (points[i + 1] - points[i]) * (s - i)


def limb(mesh, part, points, bones, sections, sides=6, caps=(True, True), soft=0.12, side=None):
    """A leg or a tail down the chain `points`, `bones[i]` moving its i-th piece. Each of
    `sections` is (how far down, half width, half depth forward, half depth back, turn): a
    joint's own section follows both bones, those `soft` past it mostly their own."""
    points = [np.array(p, float) for p in points]
    rings, weights = [], []
    for sec in sections:
        s, wx, fwd, back = sec[:4]
        c = along(points, s)
        i = int(np.clip(np.floor(s), 0, len(points) - 2))
        d = unit(points[i + 1] - points[i])
        near = int(round(s))
        if abs(s - near) < 0.3 and 0 < near < len(points) - 1:
            a, b = unit(points[near] - points[near - 1]), unit(points[near + 1] - points[near])
            t = 0.5 + (s - near) / 0.6
            d = unit(a * (1 - t) + b * t)
        if len(sec) > 4:
            d = rx(sec[4]) @ d
        across = V(1, 0, 0) if side is None else unit(np.array(side, float))
        front = unit(np.cross(d, across))
        if side is None and front[2] > 0:
            front = -front
        if sides == 4:
            ring = [(1, 1), (1, -1), (-1, -1), (-1, 1)]
        elif sides == 3:
            ring = [(0, 1), (1, -1), (-1, -1)]
        elif sides == 5:
            ring = [(0.62, 1), (1, -0.1), (0.0, -1), (-1, -0.1), (-0.62, 1)]
        elif sides == 8:
            ring = [(0.5, 1), (1, 0.5), (1, -0.5), (0.5, -1), (-0.5, -1), (-1, -0.5), (-1, 0.5), (-0.5, 1)]
        else:
            ring = [(0.6, 1), (1, 0.05), (0.55, -1), (-0.55, -1), (-1, 0.05), (-0.6, 1)]
        rings.append(np.array([c + across * wx * u + front * (fwd if v > 0 else back) * v for u, v in ring]))
        w = {}
        x = s - near
        if 0 < near < len(bones) and abs(x) < soft * 2.5:
            k = np.clip(0.5 + x / (soft * 5), 0, 1)
            w = {bones[near - 1]: 1 - k, bones[near]: k}
        else:
            w = {bones[int(np.clip(np.floor(s), 0, len(bones) - 1))]: 1.0}
        weights.append(w)
    return mesh.loft(part, rings, weights, caps)
