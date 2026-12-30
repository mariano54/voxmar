#!/usr/bin/env python3
"""Draws people while they are being made, straight from their scripts (no Blender):

    look.py --wear hair_short,tunic,belt --turn turn.png
    look.py --wear ... --clip walk --out walk.png [--view side] [--frames 12]
    look.py --wear ... --clips idle,walk,wave --out all.png
    look.py --wear ... --face face.png

`--dye skin=226,180,146 --dye metal=...`, `--at x,y,z --wide W --size N --pitch P`."""

import argparse
import functools
import sys
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
import preview  # noqa: E402
from kit.rig import Solver  # noqa: E402
from kit.skin import ramp  # noqa: E402
from people import model as people  # noqa: E402
from people.paint import COLOURS, DYES, PALETTE  # noqa: E402


@functools.cache
def _model():
    return people.make()


class Person:
    def __init__(self, wear, dyes=None):
        self.model = m = _model()
        self.rig, mesh, skin = m.rig, m.mesh, m.skin
        self.solver = Solver(self.rig)
        self.clips = {c.name: c for c in m.clips}
        shown = people.shown(m, wear if {"shambler", "warden"} & set(wear) else ["body", *wear])
        tris, uvs = [], []
        for i, (f, part, _) in enumerate(mesh.faces):
            if part in shown:
                tris.append(f)
                uvs.append(skin.uv(i))
        for name, (ids, _, _) in mesh.decals.items():
            if name in shown:
                uv = skin.decal_uv(name)
                for a, b, c in ((0, 3, 2), (0, 2, 1)):
                    tris.append((ids[a], ids[b], ids[c]))
                    uvs.append(uv[[a, b, c]])
        self.tris, self.uv = np.array(tris), np.array(uvs)
        self.verts = np.array(mesh.verts)
        names = {n: i for i, n in enumerate(self.rig.names)}
        self.w = np.zeros((len(self.verts), len(names)))
        for i, w in enumerate(mesh.weights):
            for k, v in w.items():
                self.w[i, names[k]] = v
        colours = [list(c) for c in COLOURS]
        for k, v in (dyes or {}).items():
            colours[DYES.index(k)] = v
        cols = [np.array(p["rgb"], float) / 255 if "rgb" in p else np.minimum(np.array(colours[p["of"]], float) / 255 * p["tint"], 1) for p in PALETTE]
        self.tex = np.zeros(skin.slot.shape + (3,))
        for s, c in enumerate(cols):
            k = skin.slot == s
            self.tex[k] = ramp(c, skin.shade[k])

    def posed(self, channels):
        self.solver.solve(channels)
        world, place = self.solver.world, self.solver.place
        out = np.zeros_like(self.verts)
        # Sizes are carried down as the game carries them.
        size = {}
        local = self.solver.solve(channels)
        whole, off, _ = local["root"]
        for i, n in enumerate(self.rig.names):
            p = self.rig.parent[n]
            size[n] = local[n][2] * (size[p] if p else 1.0)
            at = place[n] + (self.verts - self.rig.at[n]) @ world[n].T * size[n]
            out += self.w[:, i : i + 1] * at
        return out @ whole.T + off

    def draw(self, channels=None, view=142, size=(330, 430), wide=1.55, middle=(0, 0.92, 0), pitch=-6.0, ground=0.0):
        p = self.posed(channels or {})
        return preview.draw(p[self.tris], self.uv, self.tex, size, view, pitch=pitch, wide=wide, middle=middle, ground=ground, plain=True, back=(168, 170, 174), sun=(0.42, 0.78, -0.62))


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--wear", default="")
    ap.add_argument("--dye", action="append", default=[])
    ap.add_argument("--turn")
    ap.add_argument("--face")
    ap.add_argument("--clip")
    ap.add_argument("--clips")
    ap.add_argument("--out", default="people.png")
    ap.add_argument("--view", default="quarter")
    ap.add_argument("--views")
    ap.add_argument("--frames", type=int, default=12)
    ap.add_argument("--columns", type=int, default=0)
    ap.add_argument("--size", type=int, default=330)
    ap.add_argument("--wide", type=float, default=1.3)
    ap.add_argument("--pitch", type=float, default=-6)
    ap.add_argument("--at", default="0,0.92,0")
    ap.add_argument("--texture")
    o = ap.parse_args()
    who = Person([w for w in o.wear.split(",") if w], {k: [int(c) for c in v.split(",")] for k, v in (d.split("=") for d in o.dye)})
    at = tuple(float(v) for v in o.at.split(","))
    size = (o.size, int(o.size * 1.9 / o.wide * 1.0) if o.wide < 1.9 else o.size)
    yaw = lambda v: float(preview.VIEWS.get(v, v if v not in preview.VIEWS else 0))
    if o.texture:
        from PIL import Image

        im = Image.fromarray((who.tex * 255).astype(np.uint8))
        im.resize((im.width * 3, im.height * 3), Image.NEAREST).save(o.texture)
    stand = who.clips[o.clip].at(0.0) if o.clip else (who.clips["idle"].at(0.0) if "idle" in who.clips else {})
    if o.turn:
        views = [yaw(v) for v in o.views.split(",")] if o.views else [180, 142, 90, 0]
        preview.sheet([who.draw(stand, v, size, o.wide, at, o.pitch) for v in views], len(views)).save(o.turn)
    if o.face:
        views = [180, 150, 115, 90]
        preview.sheet([who.draw(stand, v, (o.size, o.size), 0.52, (0, 1.62, -0.02), -2) for v in views], 4).save(o.face)
    names = o.clips.split(",") if o.clips else [o.clip] if o.clip and not o.turn else []
    images, labels = [], []
    for name in names:
        clip = who.clips[name]
        n = o.frames
        for i in range(n):
            t = clip.seconds * i / (n if clip.loop else max(n - 1, 1))
            for v in (o.views.split(",") if o.views else [o.view]):
                images.append(who.draw(clip.at(t), yaw(v), size, o.wide, at, o.pitch, clip.meta.get("stride", 0) * t / clip.seconds))
                labels.append(f"{name} {t:.2f}")
    if images:
        preview.sheet(images, o.columns or o.frames, labels).save(o.out)


if __name__ == "__main__":
    main()
