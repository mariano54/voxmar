#!/usr/bin/env python3
"""Contact sheets of a pack as the game lays it out, to judge a pack's drawings together.

    cargo run --profile iter -p voxmar_texgen -- export --out target/texgen/default
    python3 tools/art/sheets.py walls target/texgen/default OUT.png stone,dirt,oak_log [--pack assets/packs/default]
    python3 tools/art/sheets.py land  target/texgen/default OUT.png
    python3 tools/art/sheets.py items target/texgen/default OUT.png item/iron,item/stone

`walls` tiles each block 6x6, each block showing one of its drawings from variants.ron as
the game does, large and again as small as it is seen from afar. `land` puts the materials
that meet in the world side by side. `items` shows each icon at 1x, 2x and 4x on a dark
slot, every icon whose name contains one of the words. Needs numpy and pillow.
"""

import re
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw

SLOT = (13, 16, 28, 255)
GRASS = (0.55, 0.72, 0.33)
FOLIAGE = (0.46, 0.63, 0.27)
UNTINTED = ("cherry", "maple", "silverwood", "emberwood", "golden", "olive", "larch", "russet", "amber", "azalea")
rng = np.random.default_rng(4)


def load(root, name):
    path = root / f"{name}.png"
    if not path.exists():
        return None
    image = Image.open(path).convert("RGBA")
    return image.crop((0, 0, image.width, min(image.width, image.height)))


def variants(pack):
    """Each texture's other drawings, from the pack's variants.ron."""
    text = re.sub(r"//.*", "", (pack / "variants.ron").read_text()) if (pack / "variants.ron").exists() else ""
    return {k: re.findall(r'"([^"]+)"', v) for k, v in re.findall(r'"([^"]+)":\s*\[([^\]]*)\]', text)}


def tinted(name, image):
    stem = name.split("/")[-1]
    tint = None
    if "leaves" in stem and not stem.startswith(UNTINTED):
        tint = FOLIAGE
    elif stem in ("grass_block_top", "meadow_grass_top", "grass_block_side_overlay"):
        tint = GRASS
    if tint is None:
        return image
    a = np.asarray(image).astype(float)
    a[..., :3] *= tint
    return Image.fromarray(a.clip(0, 255).astype(np.uint8), "RGBA")


def wall(root, name, others, across=6, down=6, size=32, back=(0, 0, 0, 0)):
    drawings = [d for d in (load(root, n) for n in [name, *others.get(name, [])]) if d]
    if not drawings:
        return None
    sheet = Image.new("RGBA", (across * size, down * size), back)
    for y in range(down):
        for x in range(across):
            tile = drawings[rng.integers(len(drawings))].resize((size, size), Image.NEAREST)
            sheet.alpha_composite(tinted(name, tile), (x * size, y * size))
    if name.endswith("grass_block_side"):
        over = load(root, name + "_overlay")
        if over:
            over = tinted("grass_block_side_overlay", over.resize((size, size), Image.NEAREST))
            for x in range(across):
                for y in range(down):
                    sheet.alpha_composite(over, (x * size, y * size))
    return sheet


def walls(root, out, names, others, zoom=2):
    cells = []
    for name in names:
        name = name if "/" in name else f"block/{name}"
        image = wall(root, name, others, back=(38, 48, 30, 255) if "leaves" in name else (120, 160, 220, 255))
        if image is None:
            print("no", name)
            continue
        big = image.resize((image.width * zoom, image.height * zoom), Image.NEAREST)
        cell = Image.new("RGBA", (big.width, big.height + 60), (30, 30, 34, 255))
        cell.alpha_composite(big, (0, 0))
        far = image.resize((48, 48), Image.BOX)
        cell.alpha_composite(far, (0, big.height + 6))
        cell.alpha_composite(load(root, name).resize((48, 48), Image.NEAREST), (56, big.height + 6))
        ImageDraw.Draw(cell).text((112, big.height + 22), name.split("/")[-1], fill=(230, 230, 230, 255))
        cells.append(cell)
    grid(cells, 5 if zoom == 2 else 3).save(out)


def grid(cells, columns, gap=6):
    w, h = max(c.width for c in cells), max(c.height for c in cells)
    rows = -(-len(cells) // columns)
    columns = min(columns, len(cells))
    sheet = Image.new("RGBA", (columns * (w + gap), rows * (h + gap)), (20, 20, 22, 255))
    for i, cell in enumerate(cells):
        sheet.alpha_composite(cell, (i % columns * (w + gap), i // columns * (h + gap)))
    return sheet


def land(root, out, others, zoom=3):
    """A cutting through a meadow by the shore: grass over dirt over stone with ore in it,
    sand and gravel, a trunk under its crown, a plank wall and a cobble one."""
    size, across, down = 32, 16, 10
    sheet = Image.new("RGBA", (across * size, down * size), (134, 178, 232, 255))

    def put(name, x, y, w=1, h=1):
        image = wall(root, name, others, w, h, size)
        if image:
            sheet.alpha_composite(image, (x * size, y * size))

    put("block/oak_leaves", 1, 0, 4, 2)
    put("block/oak_log", 2, 2, 1, 2)
    put("block/oak_planks", 6, 1, 3, 2)
    put("block/cobblestone", 6, 3, 3, 1)
    put("block/spruce_leaves", 10, 0, 3, 2)
    put("block/spruce_log", 11, 2, 1, 2)
    put("block/grass_block_side", 0, 4, 11, 1)
    put("block/dirt", 0, 5, 11, 2)
    put("block/sand", 11, 4, 3, 2)
    put("block/gravel", 11, 6, 3, 1)
    put("block/clay", 14, 5, 2, 2)
    put("block/meadow_grass_top", 14, 2, 2, 3)
    put("block/stone", 0, 7, 16, 3)
    put("block/coal_ore", 2, 8)
    put("block/iron_ore", 5, 8)
    put("block/copper_ore", 7, 7)
    put("block/tin_ore", 9, 8)
    put("block/mossy_cobblestone", 12, 8, 3, 2)
    sheet.resize((sheet.width * zoom, sheet.height * zoom), Image.NEAREST).save(out)


def items(root, out, words):
    names = sorted(str(p.relative_to(root))[:-4] for folder in ("item", "block") for p in (root / folder).glob("*.png"))
    names = [n for n in names if any(w in n for w in words)]
    cells = []
    for name in names:
        image = load(root, name)
        cell = Image.new("RGBA", (150, 78), (40, 42, 52, 255))
        x = 2
        for zoom in (64, 32, 16):
            cell.paste(SLOT, (x, 2, x + zoom, 2 + zoom))
            cell.alpha_composite(image.resize((zoom, zoom), Image.NEAREST if zoom >= image.width else Image.BOX), (x, 2))
            x += zoom + 6
        ImageDraw.Draw(cell).text((2, 66), name.split("/")[-1][:24], fill=(220, 220, 220, 255))
        cells.append(cell)
    print(len(cells), "icons")
    grid(cells, 10, 4).save(out)


def main():
    args = sys.argv[1:]
    pack = Path("assets/packs/default")
    if "--pack" in args:
        i = args.index("--pack")
        pack = Path(args[i + 1])
        del args[i : i + 2]
    kind, root, out = args[0], Path(args[1]), args[2]
    others = variants(Path("assets/packs/default")) | variants(pack)
    if kind == "walls":
        walls(root, out, args[3].split(","), others, int(args[4]) if len(args) > 4 else 2)
    elif kind == "land":
        land(root, out, others)
    else:
        items(root, out, args[3].split(","))


main()
