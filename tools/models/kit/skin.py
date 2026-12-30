"""Pixel skins: a body's faces laid flat, straight on to the axis each faces most, on the
game's grid of 32 texels a block, so a row of pixels runs on level from part to part; then
painted texel by texel, each knowing where on the body it lies.

A texel is a colour of the palette (its slot) and a shade of it, so the game can paint the
same skin in another coat. `skin` is the default look for any viewer, `slots` says which
slot (red) and shade (green, 128 as given) each texel is."""

from dataclasses import dataclass

import numpy as np

TEXELS = 32
AXES = {"x+": (2, 1, -1), "x-": (2, 1, 1), "y+": (0, 2, 1), "y-": (0, 2, -1), "z-": (0, 1, -1), "z+": (0, 1, 1)}
NORMAL = {"x+": (0, 1), "x-": (0, -1), "y+": (1, 1), "y-": (1, -1), "z+": (2, 1), "z-": (2, -1)}


def hashed(*k):
    """0..1 for whole-number arrays, the same each time."""
    h = np.uint64(1469598103934665603)
    out = None
    for i, a in enumerate(k):
        a = np.asarray(np.floor(a), dtype=np.int64).astype(np.uint64)
        out = (h if out is None else out) ^ (a + np.uint64(0x9E3779B97F4A7C15) * np.uint64(i + 1))
        out = out * np.uint64(0xFF51AFD7ED558CCD)
        out = out ^ (out >> np.uint64(33))
        out = out * np.uint64(0xC4CEB9FE1A85EC53)
        out = out ^ (out >> np.uint64(29))
    return (out % np.uint64(1 << 20)).astype(float) / (1 << 20)


def ramp(base, shade):
    """`base` (sRGB 0..1) at `shade` (1 as given): its shadows turn a little cool, its
    lights a little warm, as a painter mixes them. The game's `Palette` does the same."""
    base = np.asarray(base, float)
    s = np.asarray(shade, float)[..., None]
    c = base * s + np.maximum(s - 1, 0) * 0.10
    dark = np.clip(1 - s, 0, 1)
    light = np.clip(s - 1, 0, 1)
    c = c * (1 + dark * np.array([-0.10, -0.03, 0.14]) + light * np.array([0.06, 0.0, -0.12]))
    return np.clip(c, 0, 1)


@dataclass
class Chart:
    part: str
    axis: str
    u0: int
    v0: int
    w: int
    h: int
    faces: list
    x: int = 0
    y: int = 0


@dataclass
class Texels:
    """Every texel's place on the body at rest, the way its face looks, and its chart."""

    y: np.ndarray
    x: np.ndarray
    pos: np.ndarray
    normal: np.ndarray
    part: np.ndarray
    axis: np.ndarray


class Skin:
    def __init__(self, mesh, pad=2, bias=None):
        self.mesh = mesh
        self.bias = bias or {}
        self._chart()
        self._pack(pad)
        self._place(pad)
        n = self.size
        self.slot = np.zeros((n[1], n[0]), np.uint8)
        self.shade = np.ones((n[1], n[0]))
        self.used = np.zeros((n[1], n[0]), bool)
        self.used[self.t.y, self.t.x] = True

    def _axis(self, normal, part):
        w = self.bias.get(part, self.bias.get("*", (1.0, 1.0, 1.0)))
        n = np.abs(normal) * np.array(w)
        i = int(np.argmax(n))
        return "xyz"[i] + ("+" if normal[i] > 0 else "-")

    def _project(self, p, axis):
        a, b, s = AXES[axis]
        # Across to the right and down as seen from outside.
        p = np.asarray(p)
        if axis[0] == "y":
            return np.stack([p[..., 0], p[..., 2] * (1 if s > 0 else -1)], -1) * TEXELS
        return np.stack([p[..., a] * (s if axis[0] == "x" else s), -p[..., 1]], -1) * TEXELS

    def _chart(self):
        v = self.mesh.verts
        groups = {}
        for i, ((a, b, c), part, axis) in enumerate(self.mesh.faces):
            n = np.cross(v[b] - v[a], v[c] - v[a])
            n = n / max(np.linalg.norm(n), 1e-12)
            groups.setdefault((part, axis or self._axis(n, part)), []).append((i, n))
        self.charts, self.face_chart, self.normals = [], {}, {}
        for (part, axis), faces in groups.items():
            pts = np.concatenate([self._project([v[k] for k in self.mesh.faces[i][0]], axis) for i, _ in faces])
            lo, hi = np.floor(pts.min(0) - 1e-4).astype(int), np.ceil(pts.max(0) + 1e-4).astype(int)
            chart = Chart(part, axis, lo[0], lo[1], hi[0] - lo[0], hi[1] - lo[1], [i for i, _ in faces])
            for i, n in faces:
                self.face_chart[i] = chart
                self.normals[i] = n
            self.charts.append(chart)

    def _pack(self, pad):
        items = sorted(self.charts, key=lambda c: (-c.h, -c.w))
        blocks = [(c, c.w + 2 * pad, c.h + 2 * pad) for c in items]
        decals = [(n, d[1] + 2 * pad, d[2] + 2 * pad) for n, d in self.mesh.decals.items()]
        blocks += decals
        area = sum(w * h for _, w, h in blocks)
        width = 64
        while width * width < area:
            width *= 2
        while True:
            x = y = row = 0
            where = []
            for item, w, h in blocks:
                if x + w > width:
                    x, y, row = 0, y + row, 0
                where.append((item, x + pad, y + pad))
                x += w
                row = max(row, h)
            if y + row <= width:
                break
            width *= 2
        height = width if y + row > width // 2 else width // 2
        self.size = (width, height)
        self.decal_at = {}
        for item, x, y in where:
            if isinstance(item, str):
                self.decal_at[item] = (x, y)
            else:
                item.x, item.y = x, y

    def _place(self, pad):
        v = self.mesh.verts
        W, H = self.size
        best = np.full((H, W), 1e9)
        pos = np.zeros((H, W, 3))
        nor = np.zeros((H, W, 3))
        part = np.zeros((H, W), object)
        axis = np.zeros((H, W), object)
        twice = 0
        for chart in self.charts:
            ys, xs = np.mgrid[-pad : chart.h + pad, -pad : chart.w + pad]
            q = np.stack([xs + 0.5 + chart.u0, ys + 0.5 + chart.v0], -1).astype(float)
            cover = np.zeros(q.shape[:2], int)
            for i in chart.faces:
                tri3 = np.array([v[k] for k in self.mesh.faces[i][0]])
                tri = self._project(tri3, chart.axis)
                e = np.array([tri[1] - tri[0], tri[2] - tri[0]]).T
                if abs(np.linalg.det(e)) < 1e-6:
                    continue
                bc = (q - tri[0]) @ np.linalg.inv(e).T
                b = np.stack([1 - bc[..., 0] - bc[..., 1], bc[..., 0], bc[..., 1]], -1)
                inside = (b >= -1e-6).all(-1)
                cover += inside & (b > 0.02).all(-1)
                # How far outside, in texels: to the nearest edge.
                dist = np.where(inside, 0.0, 1e9)
                for k in range(3):
                    a, c = tri[k], tri[(k + 1) % 3]
                    ab = c - a
                    t = np.clip(((q - a) @ ab) / max(ab @ ab, 1e-9), 0, 1)
                    dist = np.minimum(dist, np.where(inside, 0, np.linalg.norm(q - (a + t[..., None] * ab), axis=-1)))
                y0, x0 = chart.y - pad, chart.x - pad
                window = (slice(y0, y0 + q.shape[0]), slice(x0, x0 + q.shape[1]))
                closer = (dist < best[window] - 1e-9) & (dist < pad + 0.7)
                # A texel over the edge takes the colour of the edge, not of what lies past it.
                near = np.clip(b, 0, None)
                p3 = (near / near.sum(-1, keepdims=True)) @ tri3
                best[window] = np.where(closer, dist, best[window])
                pos[window] = np.where(closer[..., None], p3, pos[window])
                nor[window] = np.where(closer[..., None], self.normals[i], nor[window])
                part[window] = np.where(closer, chart.part, part[window])
                axis[window] = np.where(closer, chart.axis, axis[window])
            twice += int((cover > 1).sum())
        if twice:
            print(f"skin: {twice} texels lie under two faces of one chart")
        ys, xs = np.nonzero(best < 1e8)
        self.t = Texels(ys, xs, pos[ys, xs], nor[ys, xs], part[ys, xs].astype(str), axis[ys, xs].astype(str))

    def uv(self, face):
        """A face's three texture coordinates, 0..1, from the top left."""
        if isinstance(face, tuple):
            raise ValueError
        c = self.face_chart[face]
        p = self._project([self.mesh.verts[k] for k in self.mesh.faces[face][0]], c.axis)
        return (p - [c.u0, c.v0] + [c.x, c.y]) / np.array(self.size)

    def decal_uv(self, name):
        x, y = self.decal_at[name]
        _, w, h = self.mesh.decals[name]
        return np.array([[x, y], [x + w, y], [x + w, y + h], [x, y + h]], float) / np.array(self.size)

    def paint(self, slot, shade):
        """Slots and shades for every texel of `self.t`, in its order."""
        self.slot[self.t.y, self.t.x] = slot
        self.shade[self.t.y, self.t.x] = shade

    def paint_decal(self, name, rows, legend, pad=2):
        """Pixels for a decal: strings, each letter (slot, shade); `flip` mirrored."""
        x, y = self.decal_at[name]
        _, w, h = self.mesh.decals[name]
        for j in range(-pad, h + pad):
            for i in range(-pad, w + pad):
                s, k = legend[rows[int(np.clip(j, 0, h - 1))][int(np.clip(i, 0, w - 1))]]
                self.slot[y + j, x + i] = s
                self.shade[y + j, x + i] = k
                self.used[y + j, x + i] = True

    def images(self, palette):
        """(skin, slots) as RGBA bytes; `palette` the default colours by slot."""
        cols = np.array(palette, float)
        rgb = np.zeros(self.slot.shape + (3,))
        for s in range(len(cols)):
            m = self.slot == s
            rgb[m] = ramp(cols[s], self.shade[m])
        a = np.where(self.used, 255, 255).astype(np.uint8)
        skin = np.dstack([np.round(rgb * 255).astype(np.uint8), a])
        shade = np.clip(np.round(self.shade * 128), 0, 255).astype(np.uint8)
        slots = np.dstack([self.slot, shade, np.where(self.used, 255, 0).astype(np.uint8), a])
        return skin, slots


# --- Brushes ------------------------------------------------------------------------------

STEPS = np.array([0.46, 0.58, 0.70, 0.80, 0.90, 1.0, 1.10, 1.22, 1.36])


def steps(shade, levels=STEPS):
    """Snapped to a short ramp, so a coat is painted in a few colours."""
    return levels[np.abs(np.asarray(shade)[..., None] - levels).argmin(-1)]


def fur(pos, flow, across, seed=0, length=3.0, keep=0.5):
    """Strokes a texel wide and a few long, along `flow`: -1 (dark), 0 or 1 (light) for
    each texel. `flow` and `across` are unit vectors, or one for each texel."""
    p = pos * TEXELS
    a = np.sum(p * flow, -1)
    b = np.floor(np.sum(p * across, -1) + 0.5)
    shift = hashed(b, np.full_like(b, seed + 11)) * length
    cell = np.floor((a + shift) / length)
    r = hashed(cell, b, np.full_like(b, seed))
    return np.where(r < (1 - keep) / 2, -1.0, np.where(r > 1 - (1 - keep) / 2, 1.0, 0.0))


def clumps(pos, size=5.0, seed=0):
    """Soft blotches, -1..1, `size` texels across."""
    p = pos * TEXELS / size
    base = np.floor(p)
    f = p - base
    f = f * f * (3 - 2 * f)
    out = 0
    for i in range(8):
        o = np.array([i & 1, i >> 1 & 1, i >> 2 & 1])
        w = np.prod(np.where(o, f, 1 - f), axis=-1)
        c = base + o
        out = out + w * hashed(c[..., 0], c[..., 1], c[..., 2], np.full(len(c), seed))
    return out * 2 - 1


def ragged(pos, along_axis, seed=0, depth=1.5, width=1.0):
    """An edge's teeth: how far (in blocks) it wanders at each texel along an axis."""
    k = np.floor(pos[..., along_axis] * TEXELS / width)
    return (hashed(k, np.full_like(k, seed + 71)) - 0.5) * 2 * depth / TEXELS
