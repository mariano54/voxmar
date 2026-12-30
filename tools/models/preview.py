#!/usr/bin/env python3
"""Draws a creature's .glb for judging, reading it as the game does (its nodes, skin
weights, clips and pixels), with a small software renderer: no GPU, no Blender.

    preview.py wolf --turn turn.png                     eight views round it
    preview.py wolf --clip gallop --out gallop.png      a contact sheet of one cycle
    preview.py wolf --clips --out clips.png             a row of frames for every clip
    preview.py wolf --clip bite --video bite.mp4        in time (needs ffmpeg)

`--view side|front|quarter|back|top|DEGREES`, `--frames N`, `--size PIXELS`,
`--colours r,g,b/r,g,b/r,g,b` and `--plain` repaint it as a gene would, `--texture` saves its
skin enlarged. Needs numpy and Pillow."""

import argparse
import io
import json
import struct
import subprocess
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from kit.skin import ramp  # noqa: E402

MODELS = HERE.parent.parent / "assets" / "models" / "creatures"
TYPES = {5120: np.int8, 5121: np.uint8, 5122: np.int16, 5123: np.uint16, 5125: np.uint32, 5126: np.float32}
SIZES = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4, "MAT4": 16}
VIEWS = {"side": 90, "quarter": 142, "front": 180, "back": 20, "left": -90}


class Glb:
    def __init__(self, path):
        data = Path(path).read_bytes()
        (n,) = struct.unpack_from("<I", data, 12)
        self.doc = json.loads(data[20 : 20 + n])
        self.bin = data[20 + n + 8 :]
        d = self.doc
        prim = d["meshes"][0]["primitives"][0]
        a = prim["attributes"]
        self.pos = self.read(a["POSITION"]).astype(float)
        self.uv = self.read(a["TEXCOORD_0"]).astype(float)
        self.joints = self.read(a["JOINTS_0"]).astype(int)
        w = self.read(a["WEIGHTS_0"]).astype(float)
        self.weights = w / w.sum(1, keepdims=True)
        self.index = self.read(prim["indices"]).astype(int).reshape(-1, 3)
        skin = d["skins"][0]
        self.bones = skin["joints"]
        self.inverse = self.read(skin["inverseBindMatrices"]).astype(float).reshape(-1, 4, 4).transpose(0, 2, 1)
        self.nodes = d["nodes"]
        self.parent = {c: i for i, n in enumerate(self.nodes) for c in n.get("children", [])}
        self.names = {n.get("name"): i for i, n in enumerate(self.nodes)}
        self.images = {i.get("name"): np.array(Image.open(io.BytesIO(self.view(i["bufferView"]))).convert("RGBA")) for i in d["images"]}
        self.meta = d["asset"].get("extras", {}).get("voxmar", {})
        self.clips = {}
        for anim in d.get("animations", []):
            tracks = []
            for ch in anim["channels"]:
                s = anim["samplers"][ch["sampler"]]
                tracks.append((ch["target"]["node"], ch["target"]["path"], self.read(s["input"]).astype(float).ravel(), self.read(s["output"]).astype(float)))
            self.clips[anim["name"]] = tracks

    def view(self, i):
        v = self.doc["bufferViews"][i]
        o = v.get("byteOffset", 0)
        return self.bin[o : o + v["byteLength"]]

    def read(self, i):
        a = self.doc["accessors"][i]
        out = self._raw(a)
        return out / np.iinfo(out.dtype).max if a.get("normalized") else out

    def _raw(self, a):
        v = self.doc["bufferViews"][a["bufferView"]]
        t, k = TYPES[a["componentType"]], SIZES[a["type"]]
        o = v.get("byteOffset", 0) + a.get("byteOffset", 0)
        size = np.dtype(t).itemsize * k
        stride = v.get("byteStride", size)
        if stride != size:
            raw = np.frombuffer(self.bin, np.uint8, count=stride * (a["count"] - 1) + size, offset=o)
            return np.stack([np.frombuffer(raw[j * stride : j * stride + size].tobytes(), t) for j in range(a["count"])])
        return np.frombuffer(self.bin, t, count=a["count"] * k, offset=o).reshape(a["count"], k)

    def seconds(self, clip):
        return max(t[2][-1] for t in self.clips[clip])

    def globals(self, clip=None, time=0.0):
        """Every bone's matrix in model space."""
        trs = {}
        for i, n in enumerate(self.nodes):
            trs[i] = [np.array(n.get("translation", [0, 0, 0]), float), np.array(n.get("rotation", [0, 0, 0, 1]), float), np.array(n.get("scale", [1, 1, 1]), float)]
        if clip:
            for node, what, t, v in self.clips[clip]:
                j = int(np.clip(np.searchsorted(t, time, side="right") - 1, 0, max(len(t) - 2, 0)))
                if len(t) == 1:
                    x = v[0]
                else:
                    u = np.clip((time - t[j]) / (t[j + 1] - t[j]), 0, 1)
                    a, b = v[j], v[j + 1]
                    if what == "rotation" and np.dot(a, b) < 0:
                        b = -b
                    x = a + (b - a) * u
                    if what == "rotation":
                        x = x / np.linalg.norm(x)
                trs[node][{"translation": 0, "rotation": 1, "scale": 2}[what]] = x
        done = {}

        def of(i):
            if i in done:
                return done[i]
            t, (x, y, z, w), s = trs[i]
            m = np.eye(4)
            m[:3, :3] = np.array([[1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w)], [2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w)], [2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)]]) * s
            m[:3, 3] = t
            done[i] = of(self.parent[i]) @ m if i in self.parent else m
            return done[i]

        return np.stack([of(b) for b in self.bones])

    def posed(self, clip=None, time=0.0):
        m = self.globals(clip, time) @ self.inverse
        p = np.concatenate([self.pos, np.ones((len(self.pos), 1))], 1)
        each = np.einsum("vkij,vj->vki", m[self.joints], p)[..., :3]
        return np.einsum("vk,vki->vi", self.weights, each)

    def skin(self, colours=None, plain=False):
        """The skin, painted in other colours as the game does a gene's coat."""
        img = self.images["skin"].astype(float) / 255
        if not colours and not plain:
            return img[..., :3]
        slots = self.images["slots"]
        out = img[..., :3].copy()
        base = colours or [[128, 128, 132]] * 3
        for i, p in enumerate(self.meta["palette"]):
            if "of" not in p:
                continue
            tint = np.array(p.get("tint", [1, 1, 1]), float)
            if plain:
                tint = 1 + (tint - 1) * p.get("plain", 1.0)
            m = (slots[..., 0] == i) & (slots[..., 2] > 0)
            out[m] = ramp(np.minimum(np.array(base[min(p["of"], len(base) - 1)], float) / 255 * tint, 1), slots[..., 1][m] / 128.0)
        return out


def draw(tri, uv, tex, size, yaw, pitch=-12.0, middle=(0, 0.5, -0.1), wide=1.9, ground=0.0, back=(176, 196, 214), plain=False, sun=(0.45, 0.80, 0.38)):
    """A picture of triangles in model space, seen from `yaw` degrees round (0 from behind,
    90 from its right) with a long lens; a floor of block squares slid by `ground`."""
    W, H = size
    a, e = np.radians(yaw), np.radians(pitch)
    eye_dir = np.array([np.sin(a) * np.cos(e), -np.sin(e), np.cos(a) * np.cos(e)])
    right = np.array([np.cos(a), 0, -np.sin(a)])
    up = np.cross(eye_dir, right)
    far = 9.0
    scale = W / wide

    def project(p):
        d = p - np.array(middle)
        depth = far - d @ eye_dir
        k = far / depth
        return np.stack([W / 2 + d @ right * scale * k, H / 2 - d @ up * scale * k, 1 / depth], -1)

    ys, xs = np.mgrid[0:H, 0:W]
    img = np.empty((H, W, 3))
    img[:] = np.array(back) / 255.0
    z = np.zeros((H, W))
    # The floor: rays from the eye.
    eye = np.array(middle) + eye_dir * far
    px = (xs + 0.5 - W / 2) / scale
    py = -(ys + 0.5 - H / 2) / scale
    ray = np.array(middle) + px[..., None] * right + py[..., None] * up - eye
    with np.errstate(divide="ignore", invalid="ignore"):
        s = np.where(ray[..., 1] < -1e-6, -eye[1] / ray[..., 1], np.inf)
    hit = np.isfinite(s) & (s > 0)
    gx = np.where(hit, eye[0] + ray[..., 0] * np.where(hit, s, 0), 0)
    gz = np.where(hit, eye[2] + ray[..., 2] * np.where(hit, s, 0), 0)
    fine = ((np.floor(gx * 4) + np.floor((gz - ground) * 4)) % 2) * 0.03
    check = (np.floor(gx) + np.floor(gz - ground)) % 2
    floor = np.full((H, W, 3), 0.62) if plain else np.array([0.42, 0.52, 0.31]) * (0.92 + 0.10 * check + fine)[..., None]
    img = np.where(hit[..., None], floor, img)
    z = np.where(hit, 1 / np.maximum(far * 0 + (np.where(hit, s, 1)) * -(ray @ eye_dir), 1e-6), 0.0)
    sun = np.array(sun) / np.linalg.norm(sun)
    # Its shadow on the floor.
    shadow = tri - (tri[..., 1:2] / sun[1]) * sun
    shadow[..., 1] = 0.0005
    mask = np.zeros((H, W), bool)
    _raster(project(shadow.reshape(-1, 3)).reshape(-1, 3, 3), W, H, lambda i, y, x, b, q: mask.__setitem__((y, x), True))
    img = np.where((mask & hit)[..., None], img * 0.62, img)
    n = np.cross(tri[:, 1] - tri[:, 0], tri[:, 2] - tri[:, 0])
    n /= np.maximum(np.linalg.norm(n, axis=1, keepdims=True), 1e-12)
    light = 0.60 + 0.16 * n[:, 1] + 0.42 * np.clip(n @ sun, 0, 1)
    P = project(tri.reshape(-1, 3)).reshape(-1, 3, 3)
    th, tw = tex.shape[:2]

    def shade(i, y, x, b, q):
        u = np.clip((b * q[None] @ uv[i]) / (b @ q)[:, None], 0, 0.99999)
        c = tex[(u[:, 1] * th).astype(int), (u[:, 0] * tw).astype(int)]
        depth = b @ q
        near = depth > z[y, x]
        y, x = y[near], x[near]
        z[y, x] = depth[near]
        img[y, x] = np.clip(c[near] ** 2.2 * light[i] ** 1.6, 0, 1) ** (1 / 2.2)

    _raster(P, W, H, shade, cull=True)
    return Image.fromarray((np.clip(img, 0, 1) * 255).astype(np.uint8))


def _raster(P, W, H, put, cull=False):
    for i, p in enumerate(P):
        a, b, c = p[:, :2]
        area = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
        # Facing the eye, a triangle runs clockwise on a picture whose y goes down.
        if abs(area) < 1e-9 or (cull and area > 0):
            continue
        lo = np.maximum(np.floor(p[:, :2].min(0)), 0).astype(int)
        hi = np.minimum(np.ceil(p[:, :2].max(0)), [W, H]).astype(int)
        if (hi <= lo).any():
            continue
        ys, xs = np.mgrid[lo[1] : hi[1], lo[0] : hi[0]]
        x, y = xs + 0.5, ys + 0.5
        w0 = ((b[0] - x) * (c[1] - y) - (b[1] - y) * (c[0] - x)) / area
        w1 = ((c[0] - x) * (a[1] - y) - (c[1] - y) * (a[0] - x)) / area
        w2 = 1 - w0 - w1
        m = (w0 >= -1e-6) & (w1 >= -1e-6) & (w2 >= -1e-6)
        if m.any():
            put(i, ys[m], xs[m], np.stack([w0[m], w1[m], w2[m]], 1), p[:, 2])


def frame(g, tex, clip, time, size, yaw, wide, middle, ground=0.0, pitch=-12.0):
    p = g.posed(clip, time)
    return draw(p[g.index], g.uv[g.index], tex, size, yaw, pitch=pitch, wide=wide, middle=middle, ground=ground)


def sheet(images, columns, labels=None):
    w, h = images[0].size
    rows = -(-len(images) // columns)
    out = Image.new("RGB", (w * columns, h * rows))
    d = ImageDraw.Draw(out)
    for i, im in enumerate(images):
        at = (i % columns * w, i // columns * h)
        out.paste(im, at)
        if labels:
            d.text((at[0] + 4, at[1] + 2), labels[i], fill=(20, 20, 20))
    return out


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("model")
    ap.add_argument("--turn")
    ap.add_argument("--clip")
    ap.add_argument("--clips", action="store_true")
    ap.add_argument("--out")
    ap.add_argument("--video")
    ap.add_argument("--texture")
    ap.add_argument("--view", default="side")
    ap.add_argument("--pitch", type=float, default=-12)
    ap.add_argument("--frames", type=int, default=12)
    ap.add_argument("--from", dest="start", type=float, default=0.0)
    ap.add_argument("--to", type=float)
    ap.add_argument("--columns", type=int, default=4)
    ap.add_argument("--size", type=int, default=420)
    ap.add_argument("--wide", type=float)
    ap.add_argument("--at")
    ap.add_argument("--colours")
    ap.add_argument("--plain", action="store_true")
    o = ap.parse_args()
    path = Path(o.model) if o.model.endswith(".glb") else MODELS / f"{o.model}.glb"
    g = Glb(path)
    colours = [[int(c) for c in s.split(",")] for s in o.colours.split("/")] if o.colours else None
    tex = g.skin(colours, o.plain)
    span = g.pos.max(0) - g.pos.min(0)
    wide = o.wide or float(max(span[2], span[1] * 1.35) * 1.25)
    middle = tuple(float(v) for v in o.at.split(",")) if o.at else (0.0, float(span[1] * 0.46), float((g.pos.max(0)[2] + g.pos.min(0)[2]) / 2))
    size = (o.size, int(o.size * 0.78))
    yaw = float(VIEWS.get(o.view, o.view if o.view not in VIEWS else 0))
    if o.texture:
        im = Image.fromarray((tex * 255).astype(np.uint8))
        im.resize((im.width * 6, im.height * 6), Image.NEAREST).save(o.texture)
    if o.turn:
        clip = o.clip or ("idle" if "idle" in g.clips else None)
        views = [180, 142, 90, 45, 0, -45, -90, -142]
        sheet([frame(g, tex, clip, o.start, size, v, wide, middle, pitch=o.pitch) for v in views], 4).save(o.turn)
        return
    names = list(g.clips) if o.clips else [o.clip]
    if names == [None]:
        return
    images, labels = [], []
    for name in names:
        end = o.to if o.to is not None else g.seconds(name)
        stride = g.meta.get("clips", {}).get(name, {}).get("stride", 0.0)
        if o.video:
            import tempfile

            with tempfile.TemporaryDirectory() as tmp:
                n = 0
                loops = 1 if end > 1.6 else 3
                for _ in range(loops):
                    for i in range(int(round((end - o.start) * 30))):
                        t = o.start + i / 30
                        frame(g, tex, name, t, size, yaw, wide, middle, stride * (n / 30) / g.seconds(name), o.pitch).save(f"{tmp}/{n:04}.png")
                        n += 1
                subprocess.run(["ffmpeg", "-y", "-loglevel", "error", "-framerate", "30", "-i", f"{tmp}/%04d.png", "-pix_fmt", "yuv420p", "-vf", "pad=ceil(iw/2)*2:ceil(ih/2)*2", o.video], check=True)
            continue
        n = o.frames
        loop = g.meta.get("clips", {}).get(name, {}).get("loop", False)
        for i in range(n):
            t = o.start + (end - o.start) * i / (n if loop and o.to is None else max(n - 1, 1))
            images.append(frame(g, tex, name, t, size, yaw, wide, middle, stride * t / g.seconds(name), o.pitch))
            labels.append(f"{name} {t:.2f}")
    if images:
        sheet(images, o.columns if not o.clips else o.frames, labels).save(o.out or "preview.png")


if __name__ == "__main__":
    main()
