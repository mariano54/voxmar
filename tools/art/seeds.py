#!/usr/bin/env python3
"""Finds the `seed` that makes a recipe tile most evenly.

    cargo build --profile iter -p voxmar_texgen
    python3 tools/art/seeds.py oak_leaves,dirt,cobblestone [--tries 200] [--drawings 3]

What touches a texture's edge repeats on every block, so a dark hollow or a bright clump
that chance puts there shows as rows across a wall. This draws each block texture from
many seeds, each with its other drawings (`variant`), and prints the seed whose light is
spread most evenly: write it in the recipe as `seed: N`. Needs numpy, pillow and scipy.
"""

import subprocess
import sys
import tempfile
from pathlib import Path

import numpy as np
from PIL import Image
from scipy.ndimage import gaussian_filter

ROOT = Path(__file__).resolve().parents[2]


def unevenness(images):
    """How much broad light and dark the drawings have, above all in what they share."""
    light = []
    for image in images:
        a = np.asarray(image.convert("RGBA")).astype(float)
        solid = a[..., 3] > 127
        l = a[..., :3] @ [0.3, 0.59, 0.11]
        light.append(np.where(solid, l, l[solid].mean() * 0.55))
    light = np.array(light)
    shared = light.mean(0)
    blur = lambda x: gaussian_filter(x, 0.1 * x.shape[0], mode="wrap").std()
    rows = shared.mean(0).std() + shared.mean(1).std()
    tones = light.mean((1, 2)).std()
    return 2 * blur(shared) + np.mean([blur(l) for l in light]) + 1.5 * rows + 2 * tones


def main():
    args = sys.argv[1:]
    option = lambda name, default: int(args[args.index(name) + 1]) if name in args else default
    tries, drawings = option("--tries", 200), option("--drawings", 3)
    names = args[0].split(",")
    with tempfile.TemporaryDirectory() as folder:
        pack, out = Path(folder) / "pack", Path(folder) / "out"
        (pack / "recipes").mkdir(parents=True)
        (pack / "pack.ron").write_text(f'(name: "seeds", extends: ["{ROOT}/assets/packs/default"])')
        book = []
        for name in names:
            for seed in range(1, tries + 1):
                book.append(f'"seeds/{name}_{seed}_0": (base: "block/{name}", seed: {seed}),')
                book += [f'"seeds/{name}_{seed}_{n}": (base: "seeds/{name}_{seed}_0", variant: {n}),' for n in range(1, drawings + 1)]
        (pack / "recipes/seeds.ron").write_text("(textures: {%s})" % "\n".join(book))
        subprocess.run([ROOT / "target/iter/texgen", "export", "--pack", pack, "--out", out], check=True, stdout=subprocess.DEVNULL)
        for name in names:
            scores = sorted((unevenness([Image.open(out / f"seeds/{name}_{seed}_{n}.png") for n in range(drawings + 1)]), seed) for seed in range(1, tries + 1))
            print(f"{name}: seed {scores[0][1]} ({scores[0][0]:.1f}; a middling seed {scores[tries // 2][0]:.1f})")


main()
