"""A small kit for modelling what the hand holds: low-poly meshes with pixel skins.

Run inside Blender's Python (it uses mathutils' BVH to bake occlusion). A `Model` is built
from lofts and flat polygons; every face gets its own patch of an atlas at one texel size,
and a painter is asked for each texel's ramp and shade, so textures are pixel art painted
where the texel lies on the model. The atlas holds no colours: red is the ramp (metal, wood,
skin, ...), green the shade in it (0 darkest to 7 lightest); the game colours them by a
palette (`held.ron`), so a tier is a palette and a player's skin their own.

Space: metres; the grip is at the origin, +Y runs up what is held toward its tip, -Z is the
way its edge (and the knuckles) face, +X is the player's right. The game's own frame is the
same with nothing turned. A model may have poses (glTF morph targets of its first).
"""

import json
import math
import struct
import zlib

from mathutils import Vector
from mathutils.bvhtree import BVHTree

TEXEL = 0.0065
WIDTH = 128
SHADES = 8

# The ramps an atlas may name, by number (held.ron's palettes name them the same).
RAMPS = ["metal", "trim", "wood", "wrap", "skin", "sleeve", "cuff", "accent", "cord", "nail", "glow", "dark"]
R = {name: i for i, name in enumerate(RAMPS)}


def V(x, y=None, z=None):
    return Vector((x, y, z)) if y is not None else Vector(x)


def hash01(*key):
    """A number in 0..1 that depends only on the key (never Python's own seeded hash)."""
    return zlib.crc32(repr(key).encode()) / 0xFFFFFFFF


def noise(x, y, z=0.0, seed=0):
    """Smooth value noise over a unit lattice."""
    xi, yi, zi = math.floor(x), math.floor(y), math.floor(z)
    fx, fy, fz = (t * t * (3 - 2 * t) for t in (x - xi, y - yi, z - zi))
    total = 0.0
    for dx in (0, 1):
        for dy in (0, 1):
            for dz in (0, 1):
                w = (fx if dx else 1 - fx) * (fy if dy else 1 - fy) * (fz if dz else 1 - fz)
                total += w * hash01(xi + dx, yi + dy, zi + dz, seed)
    return total


class Texel:
    """Where a texel lies: `u`, `v` across its patch (0..1), `i`, `j` its place in it and
    `w`, `h` the patch's size, `at` and `n` its place and normal on the model at rest."""

    __slots__ = ("u", "v", "i", "j", "w", "h", "at", "n", "face")

    def __init__(self, **kw):
        for key, value in kw.items():
            setattr(self, key, value)


class Patch:
    def __init__(self, w, h, paint, texels):
        self.w, self.h, self.paint, self.texels = w, h, paint, texels
        self.x = self.y = 0


class Model:
    def __init__(self, name, poses=1):
        self.name = name
        self.poses = poses
        self.points = []  # each a list of positions, one per pose
        self.tris = []  # (point, point, point), ((u, v) * 3), patch
        self.patches = []
        self.anchors = {}

    # Building ----------------------------------------------------------------------------

    def point(self, *at):
        """A vertex: one place for every pose, or one each."""
        at = [V(p) for p in at]
        if len(at) == 1:
            at = at * self.poses
        assert len(at) == self.poses
        self.points.append(at)
        return len(self.points) - 1

    def ring(self, *poses):
        """A ring of vertices: `poses` are lists of places, one list a pose (or one)."""
        return [self.point(*places) for places in zip(*poses)]

    def _patch(self, w, h, paint, locate):
        """A patch of `w` x `h` texels, `locate(u, v)` giving (place, normal, face)."""
        texels = {}
        for j in range(h):
            for i in range(w):
                u, v = (i + 0.5) / w, (j + 0.5) / h
                at, n, face = locate(u, v)
                texels[(i, j)] = Texel(u=u, v=v, i=i, j=j, w=w, h=h, at=at, n=n, face=face)
        patch = Patch(w, h, paint, texels)
        self.patches.append(patch)
        return patch

    def loft(self, rings, paint, start=None, end=None, seam=0, open=False, inside=False):
        """Skins a row of rings, each the same number of vertices, whichever way round they
        go (the faces are turned outward). The patch wraps once round it, `v` along it.
        `start` and `end` paint its caps, if it is closed there. `seam` turns the wrap's
        start by so many vertices. `open` rings do not close on themselves.
        `inside` faces it inward, as a pail's inner wall."""
        if not open and self._inward(rings) != inside:
            rings = [ring[:1] + ring[:0:-1] for ring in rings]
        n = len(rings[0])
        rings = [ring[seam:] + ring[:seam] for ring in rings] if seam else rings
        sides = n - 1 if open else n
        rest = lambda p: self.points[p][0]
        # The wrap's stops round and along, by mean length.
        round_ = [0.0]
        for k in range(sides):
            round_.append(round_[-1] + sum((rest(r[(k + 1) % n]) - rest(r[k])).length for r in rings) / len(rings))
        along = [0.0]
        for a, b in zip(rings, rings[1:]):
            along.append(along[-1] + max(sum((rest(q) - rest(p)).length for p, q in zip(a, b)) / n, 1e-5))
        w = max(1, round(round_[-1] / TEXEL))
        h = max(1, round(along[-1] / TEXEL))
        us = [x / max(round_[-1], 1e-9) for x in round_]
        vs = [x / along[-1] for x in along]

        def locate(u, v):
            k = next(k for k in range(sides) if u <= us[k + 1] + 1e-9)
            r = next(r for r in range(len(rings) - 1) if v <= vs[r + 1] + 1e-9)
            s, t = (u - us[k]) / max(us[k + 1] - us[k], 1e-9), (v - vs[r]) / (vs[r + 1] - vs[r])
            a, b = rest(rings[r][k]), rest(rings[r][(k + 1) % n])
            c, d = rest(rings[r + 1][k]), rest(rings[r + 1][(k + 1) % n])
            at = a.lerp(b, s).lerp(c.lerp(d, s), t)
            normal = (b - a + d - c).cross(c - a + d - b)
            return at, normal.normalized() if normal.length > 1e-12 else V(0, 1, 0), (r, k)

        patch = self._patch(w, h, paint, locate)
        for r in range(len(rings) - 1):
            for k in range(sides):
                a, b = rings[r][k], rings[r][(k + 1) % n]
                c, d = rings[r + 1][k], rings[r + 1][(k + 1) % n]
                (u0, u1), (v0, v1) = (us[k], us[k + 1]), (vs[r], vs[r + 1])
                self._tri((a, b, d), ((u0, v0), (u1, v0), (u1, v1)), patch)
                self._tri((a, d, c), ((u0, v0), (u1, v1), (u0, v1)), patch)
        if start:
            self.poly(list(reversed(rings[0])), start)
        if end:
            self.poly(list(rings[-1]), end)
        return patch

    def _inward(self, rings):
        """Whether a loft of these rings, as they go, would face its own inside."""
        out = 0.0
        middles = [sum((self.points[p][0] for p in ring), V(0, 0, 0)) / len(ring) for ring in rings]
        for r, (low, high) in enumerate(zip(rings, rings[1:])):
            for k in range(len(low)):
                a, b, c = (self.points[p][0] for p in (low[k], low[(k + 1) % len(low)], high[k]))
                out += (b - a).cross(c - a).dot((a + b) / 2 - middles[r])
        return out < 0

    def poly(self, ring, paint, up=None):
        """A flat polygon, counter-clockwise seen from outside, its patch laid flat on it with
        `v` along `up` (its own longest way unless given)."""
        places = [self.points[p][0] for p in ring]
        middle = sum(places, V(0, 0, 0)) / len(places)
        normal = V(0, 0, 0)
        for a, b in zip(places, places[1:] + places[:1]):
            normal += (a - middle).cross(b - middle)
        if normal.length < 1e-12:
            return None
        normal.normalize()
        if up is None:
            up = max((b - a for a in places for b in places), key=lambda d: d.length)
        up = (V(up) - normal * V(up).dot(normal)).normalized()
        side = up.cross(normal)
        flat = [((p - middle).dot(side), (p - middle).dot(up)) for p in places]
        (x0, x1), (y0, y1) = ((min(c[a] for c in flat), max(c[a] for c in flat)) for a in (0, 1))
        w, h = max(1, round((x1 - x0) / TEXEL)), max(1, round((y1 - y0) / TEXEL))
        x1, y1 = max(x1, x0 + 1e-6), max(y1, y0 + 1e-6)

        def locate(u, v):
            return middle + side * (x0 + (x1 - x0) * u) + up * (y0 + (y1 - y0) * v), normal, 0

        patch = self._patch(w, h, paint, locate)
        uvs = [((x - x0) / (x1 - x0), (y - y0) / (y1 - y0)) for x, y in flat]
        for k in range(1, len(ring) - 1):
            self._tri((ring[0], ring[k], ring[k + 1]), (uvs[0], uvs[k], uvs[k + 1]), patch)
        return patch

    def _tri(self, points, uvs, patch):
        a, b, c = (self.points[p][0] for p in points)
        if (b - a).cross(c - a).length > 1e-10:
            self.tris.append((points, uvs, patch))

    def disc(self, stops, sides, paint, turn=0.5):
        """A dished disc round the Z axis through (radius, z) stops from its rim to its middle,
        painted flat on, facing the way its middle stands out."""
        ring = lambda r, z: self.ring([(r * math.cos(a), r * math.sin(a), z) for a in ((k + turn) * math.tau / sides for k in range(sides))])
        rings = [ring(r, z) for r, z in stops]
        rim = stops[0][0]
        ahead = -1 if stops[-1][1] < stops[0][1] else 1

        def locate(u, v):
            x, y = (u * 2 - 1) * rim, (v * 2 - 1) * rim
            r = min(math.hypot(x, y), rim)
            for (r0, z0), (r1, z1) in zip(stops, stops[1:]):
                if r >= r1:
                    t = (r - r0) / (r1 - r0) if r1 != r0 else 0
                    slope = (z1 - z0) / (r1 - r0) if r1 != r0 else 0
                    n = V(-slope * x / max(r, 1e-6), -slope * y / max(r, 1e-6), 1) * ahead
                    return V(x, y, z0 + (z1 - z0) * t), n.normalized(), 0
            return V(x, y, stops[-1][1]), V(0, 0, ahead), 0

        side = max(1, round(rim * 2 / TEXEL))
        patch = self._patch(side, side, paint, locate)
        place = lambda p: ((self.points[p][0].x / rim + 1) / 2, (self.points[p][0].y / rim + 1) / 2)

        def tri(a, b, c):
            pa, pb, pc = (self.points[p][0] for p in (a, b, c))
            if (pb - pa).cross(pc - pa).z * ahead < 0:
                b, c = c, b
            self._tri((a, b, c), (place(a), place(b), place(c)), patch)

        for outer, inner in zip(rings, rings[1:]):
            for k in range(sides):
                n = (k + 1) % sides
                tri(outer[k], outer[n], inner[n])
                tri(outer[k], inner[n], inner[k])
        for k in range(1, sides - 1):
            tri(rings[-1][0], rings[-1][k], rings[-1][k + 1])
        return patch

    def tube(self, stops, paint, sides=6, start=None, end=None, turn=0.0, seam=0):
        """A tube up Y through `stops` of (y, half-width x, half-depth z) or with (x, z) of
        its middle after."""
        rings = []
        for stop in stops:
            y, rx, rz, *mid = stop
            cx, cz = mid if mid else (0.0, 0.0)
            rings.append(self.ring([(cx + rx * math.cos(a), y, cz - rz * math.sin(a)) for a in (turn + k * math.tau / sides for k in range(sides))]))
        return self.loft(rings, paint, start, end, seam)

    # Baking ------------------------------------------------------------------------------

    def tree(self):
        places = [p[0] for p in self.points]
        return BVHTree.FromPolygons(places, [t[0] for t in self.tris], all_triangles=True)

    def bake(self, others=(), reach=0.045, rays=40, strength=3.2):
        """Paints every patch: its painter's shade, less what is hidden round the texel (by
        this model and `others`, trees of what it sits against)."""
        trees = [self.tree(), *others]
        directions = []
        for k in range(rays):
            # Even over the sphere (a spiral).
            y = 1 - 2 * (k + 0.5) / rays
            r = math.sqrt(1 - y * y)
            a = k * math.pi * (3 - math.sqrt(5))
            directions.append(V(r * math.cos(a), y, r * math.sin(a)))
        shelf_x = shelf_y = shelf_h = 0
        for patch in sorted(self.patches, key=lambda p: -p.h):
            assert patch.w + 2 <= WIDTH, f"{self.name}: a patch {patch.w} wide"
            if shelf_x + patch.w + 2 > WIDTH:
                shelf_x, shelf_y, shelf_h = 0, shelf_y + shelf_h, 0
            patch.x, patch.y = shelf_x + 1, shelf_y + 1
            shelf_x, shelf_h = shelf_x + patch.w + 2, max(shelf_h, patch.h + 2)
        self.height = shelf_y + shelf_h
        pixels = [[(0, 0)] * WIDTH for _ in range(self.height)]
        for patch in self.patches:
            for (i, j), t in patch.texels.items():
                ramp, shade = patch.paint(t)
                hidden = total = 0.0
                for d in directions:
                    facing = d.dot(t.n)
                    if facing <= 0.05:
                        continue
                    total += facing
                    nearest = min((hit[3] for hit in (tree.ray_cast(t.at + t.n * 0.0012, d, reach) for tree in trees) if hit[3] is not None), default=None)
                    if nearest is not None:
                        hidden += facing * (1 - nearest / reach)
                shade -= strength * hidden / max(total, 1e-6)
                # Steps between shades are broken up a little, as a hand would dither them.
                shade += ((i + j) % 2 - 0.5) * 0.22
                pixels[patch.y + j][patch.x + i] = (R[ramp], max(0, min(SHADES - 1, round(shade))))
            # A texel's border, so nothing beside it shows at its edge.
            for j in range(-1, patch.h + 1):
                for i in range(-1, patch.w + 1):
                    if not (0 <= i < patch.w and 0 <= j < patch.h):
                        pixels[patch.y + j][patch.x + i] = pixels[patch.y + min(max(j, 0), patch.h - 1)][patch.x + min(max(i, 0), patch.w - 1)]
        self.pixels = pixels

    # Writing -----------------------------------------------------------------------------

    def png(self):
        rows = b"".join(b"\0" + b"".join(struct.pack("BBB", ramp * 16, shade * 32, 0) for ramp, shade in row) for row in self.pixels)
        chunk = lambda kind, data: struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))
        return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", WIDTH, self.height, 8, 2, 0, 0, 0)) + chunk(b"IDAT", zlib.compress(rows, 9)) + chunk(b"IEND", b"")

    def corners(self):
        """Every corner of every triangle: places and flat normals, by pose, and its uv."""
        for points, uvs, patch in self.tris:
            normals = []
            for pose in range(self.poses):
                a, b, c = (self.points[p][pose] for p in points)
                n = (b - a).cross(c - a)
                normals.append(n.normalized() if n.length > 1e-14 else V(0, 1, 0))
            for point, (u, v) in zip(points, uvs):
                yield self.points[point], normals, ((patch.x + u * patch.w) / WIDTH, (patch.y + v * patch.h) / self.height)

    def glb(self):
        """The model as a .glb: one mesh, flat-shaded, its poses after the first as morph
        targets, its atlas as a PNG, its anchors as empty nodes."""
        corners = list(self.corners())
        blob, views, accessors = b"", [], []

        def store(data, target=None):
            nonlocal blob
            blob += b"\0" * (-len(blob) % 4)
            view = {"buffer": 0, "byteOffset": len(blob), "byteLength": len(data)}
            if target:
                view["target"] = target
            views.append(view)
            blob += data
            return len(views) - 1

        def accessor(rows, kind, bounds=False):
            # Rounded to a hundredth of a millimetre, so the same script writes the same bytes.
            rows = [[round(x, 5) + 0.0 for x in row] for row in rows]
            entry = {"bufferView": store(b"".join(struct.pack(f"<{len(r)}f", *r) for r in rows), 34962), "componentType": 5126, "count": len(rows), "type": kind}
            if bounds:
                entry["min"] = [min(r[k] for r in rows) for k in range(len(rows[0]))]
                entry["max"] = [max(r[k] for r in rows) for k in range(len(rows[0]))]
            accessors.append(entry)
            return len(accessors) - 1

        attributes = {
            "POSITION": accessor([c[0][0] for c in corners], "VEC3", True),
            "NORMAL": accessor([c[1][0] for c in corners], "VEC3"),
            "TEXCOORD_0": accessor([c[2] for c in corners], "VEC2"),
        }
        targets = [
            {
                "POSITION": accessor([c[0][pose] - c[0][0] for c in corners], "VEC3", True),
                "NORMAL": accessor([c[1][pose] - c[1][0] for c in corners], "VEC3"),
            }
            for pose in range(1, self.poses)
        ]
        primitive = {"attributes": attributes, "material": 0}
        if targets:
            primitive["targets"] = targets
        image = store(self.png())
        nodes = [{"mesh": 0, "name": self.name}] + [{"name": name, "translation": [round(x, 5) for x in at]} for name, at in self.anchors.items()]
        head = {
            "asset": {"version": "2.0", "generator": "voxmar tools/models/held"},
            "scene": 0,
            "scenes": [{"nodes": list(range(len(nodes)))}],
            "nodes": nodes,
            "meshes": [{"name": self.name, "primitives": [primitive]}],
            "materials": [{"name": "skin", "pbrMetallicRoughness": {"baseColorTexture": {"index": 0}, "metallicFactor": 0}}],
            "textures": [{"source": 0, "sampler": 0}],
            "samplers": [{"magFilter": 9728, "minFilter": 9728, "wrapS": 33071, "wrapT": 33071}],
            "images": [{"bufferView": image, "mimeType": "image/png"}],
            "accessors": accessors,
            "bufferViews": views,
            "buffers": [{"byteLength": len(blob) + (-len(blob) % 4)}],
        }
        text = json.dumps(head, separators=(",", ":"), sort_keys=True).encode()
        text += b" " * (-len(text) % 4)
        blob += b"\0" * (-len(blob) % 4)
        return struct.pack("<III", 0x46546C67, 2, 28 + len(text) + len(blob)) + struct.pack("<II", len(text), 0x4E4F534A) + text + struct.pack("<II", len(blob), 0x004E4942) + blob
