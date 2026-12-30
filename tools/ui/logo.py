#!/usr/bin/env python3
"""Draws the title screen's logo: VOXMAR cut out of the world, a course of blocks a row,
from turf through soil and stone down to ore-bearing deep rock, standing proud of a dark
outline. Every texel is drawn here; run it again to change it.

    python3 tools/ui/logo.py assets/packs/default/textures/ui/logo.png
"""
import random
import sys

from PIL import Image

LETTERS = {
    "V": ["##...##", "##...##", "##...##", ".##.##.", ".##.##.", ".##.##.", "..###..", "..###..", "...#..."],
    "O": [".#####.", "#######", "##...##", "##...##", "##...##", "##...##", "##...##", "#######", ".#####."],
    "X": ["##...##", "##...##", ".##.##.", "..###..", "..###..", "..###..", ".##.##.", "##...##", "##...##"],
    "M": ["##....##", "###..###", "########", "########", "##.##.##", "##....##", "##....##", "##....##", "##....##"],
    "A": ["..###..", ".#####.", ".##.##.", "##...##", "##...##", "#######", "#######", "##...##", "##...##"],
    "R": ["######.", "#######", "##...##", "##...##", "######.", "#####..", "##.###.", "##..###", "##...##"],
}
CELL = 7          # texels a block
DEPTH = 6         # how far the letters stand out, down and to the right
ROWS = 9
GAP = 2           # blocks between letters


def rgb(h):
    return tuple(int(h[i : i + 2], 16) for i in (1, 3, 5))


# Each course's shades, darkest first.
GRASS = [rgb(c) for c in ("#2f5a24", "#42782c", "#5b9a37", "#7cbc48", "#a6dc6a")]
SOIL = [rgb(c) for c in ("#3b2717", "#553820", "#714c2b", "#8d6239", "#a87a4c")]
STONE = [rgb(c) for c in ("#4a505c", "#626a78", "#7c8594", "#98a2b0", "#b9c3ce")]
DEEP = [rgb(c) for c in ("#1f2333", "#2b3146", "#39415b", "#4a5472", "#66739a")]
GOLD = [rgb(c) for c in ("#8a5a1c", "#d09a36", "#f4cd68", "#fff3bf")]
TEAL = [rgb(c) for c in ("#17605a", "#2fae9f", "#5fe6d4", "#d2fff8")]
INK = (8, 9, 16)
COURSES = [GRASS, SOIL, SOIL, STONE, STONE, STONE, DEEP, DEEP, DEEP]


def noise(seed):
    r = random.Random(seed)
    grid = [[r.random() for _ in range(9)] for _ in range(9)]

    def at(x, y):
        x, y = x / 2.5, y / 2.5
        i, j = int(x) % 8, int(y) % 8
        fx, fy = x - int(x), y - int(y)
        a = grid[j][i] * (1 - fx) + grid[j][i + 1] * fx
        b = grid[j + 1][i] * (1 - fx) + grid[j + 1][i + 1] * fx
        return a * (1 - fy) + b * fy

    return at


def block(row, seed):
    """One block's face, CELL texels square."""
    shades = COURSES[row]
    n = noise(seed)
    r = random.Random(seed * 7 + 1)
    out = {}
    for y in range(CELL):
        for x in range(CELL):
            v = n(x, y) * 0.8 + r.random() * 0.25
            shade = 1 + (v > 0.38) + (v > 0.72)
            # Lit along its top and left, dark at its foot and right: each block its own.
            if y == 0 or x == 0:
                shade += 1
            if y == CELL - 1 or x == CELL - 1:
                shade -= 1
            out[x, y] = shades[max(0, min(4, shade))]
    if row == 1:
        # Turf hangs over the soil under it.
        for x in range(CELL):
            for y in range(1 + (r.random() < 0.5)):
                out[x, y] = GRASS[2 if y == 0 else 1]
    ore = {4: (GOLD, 0.22), 6: (TEAL, 0.30), 7: (GOLD, 0.34), 8: (TEAL, 0.42)}.get(row)
    if ore and r.random() < ore[1]:
        lit = ore[0]
        for _ in range(3):
            x, y = r.randrange(1, CELL - 2), r.randrange(1, CELL - 2)
            out[x, y], out[x + 1, y], out[x, y + 1], out[x + 1, y + 1] = lit[3], lit[2], lit[2], lit[1]
    return out


def main(path):
    cells = {}
    left = 0
    for letter in "VOXMAR":
        rows = LETTERS[letter]
        for y, row in enumerate(rows):
            for x, c in enumerate(row):
                if c == "#":
                    cells[left + x, y] = letter
        left += len(rows[0]) + GAP
    width, height = (left - GAP) * CELL, ROWS * CELL
    margin = 3
    size = (width + DEPTH + 2 * margin, height + DEPTH + 2 * margin + 3)
    face = {}
    for (cx, cy), _ in cells.items():
        for (x, y), colour in block(cy, cx * 131 + cy * 17 + 5).items():
            face[margin + cx * CELL + x, margin + 3 + cy * CELL + y] = colour
    # Blades of grass stand up from the turf.
    r = random.Random(11)
    for cx, cy in cells:
        if cy == 0 or (cx, cy - 1) not in cells and cy < 1:
            for x in range(CELL):
                tall = r.choice([0, 0, 1, 1, 2, 3])
                for t in range(1, tall + 1):
                    face[margin + cx * CELL + x, margin + 3 + cy * CELL - t] = GRASS[min(4, 2 + t // 2)]
    # The letters' thickness: the face swept down and to the right, darker as it goes, its
    # underside darker than its side.
    body = {}
    for d in range(DEPTH, 0, -1):
        for (x, y), colour in face.items():
            fade = 0.50 - 0.028 * d
            body[x + d, y + d] = tuple(int(c * fade + i * 0.08) for c, i in zip(colour, (20, 24, 60)))
    body.update(face)
    image = Image.new("RGBA", size, (0, 0, 0, 0))
    for (x, y), colour in body.items():
        if 0 <= x < size[0] and 0 <= y < size[1]:
            image.putpixel((x, y), colour + (255,))
    # A dark outline all round, two texels thick, so it reads over sky and forest alike.
    solid = {p for p in body if 0 <= p[0] < size[0] and 0 <= p[1] < size[1]}
    for x in range(size[0]):
        for y in range(size[1]):
            if (x, y) in solid:
                continue
            near = any((x + dx, y + dy) in solid for dx in (-2, -1, 0, 1, 2) for dy in (-2, -1, 0, 1, 2) if abs(dx) + abs(dy) <= 2)
            if near:
                image.putpixel((x, y), INK + (255,))
    image.save(path)
    print(path, size)


if __name__ == "__main__":
    main(sys.argv[1])
