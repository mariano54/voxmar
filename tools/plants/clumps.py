"""Flowers as clumps of small blossoms, and fine grass: each flower block is a foot of leaves
with several stems fanning out of it to blossoms four to seven texels across, set apart in a
loose dome so every one of them reads; grass is many thin pale blades with light tips. Each
species keeps its own blossom colour and shape (a daisy, a star, a poppy's bowl, a nodding
bell, a cup, a ball, a spike of florets, a flat head of many), height and leaves. Our own art: the idea of tiny-blossom clumps came from a description of
another pack's look (see INSPIRATIONS.md); no pixels were taken from anything."""
import math, os, random, sys
sys.path.insert(0, os.path.dirname(__file__))
from kit import *

C = {}  # name -> (draw, colours)

# Blossoms seen a little from above, by shape: digits are petal shades (0 dark to 4 light),
# `x`-`z` centre shades, `|` a bit of stalk. Lit from the top left, shaded below and right.
BLOSSOMS = {
    'daisy': [['.434.', '44z43', '4zyx2', '32x32', '.221.'], ['.44.', '4zy3', '3yx2', '.21.']],
    'star': [['.4.3.', '44433', '.4yx2'[0:5], '33232', '.2.1.'], ['.43.', '4zy2', '32x2', '.1.1']],
    'pom': [['.443.', '44433', '43332', '33221', '.221.'], ['.43.', '4332', '3221', '.21.']],
    'poppy': [['.443.3', '444332', '43zy22', '33yx21', '.2221.'], ['.43.', '4332', '3yx2', '.21.']],
    'cup': [['4.4.3', '44332', '43332', '33221', '.321.'], ['4.3', '432', '322', '.2.']],
    'bell': [['.||', '|..', '43.', '432', '432', '3.2'], ['|.', '43', '32', '2.']],
    'ball': [['.4343.', '434332', '343323', '433232', '332321', '.2121.'], ['.43.', '4343', '3232', '.21.']],
    'spike': [['..4..', '..3..', '.43..', '..32.', '.432.', '.4332', '43323', '.3322', '4322.', '.3221', '.221.'],
              ['.4.', '.3.', '43.', '.32', '432', '332', '321', '.21']],
    'gloves': [['..4...', '..33..', '.43.3.', '.332..', '44..43', '432.32', '32443.', '..4322', '43.32.', '4322.4', '32.443', '..4332', '443322', '4332.2', '322...'],
               ['.4.', '43.', '.33', '44.', '432', '32.', '.43', '432', '322']],
    'sun': [['..4.44..', '.443343.', '44zyyx33', '.4yxxxy3', '43yxxxx3', '.3xyxxy2', '33xxxx22', '.232232.', '..2.22..'],
            ['.443.', '4zyx3', '3yxx2', '3xxx2', '.222.']],
    'cross': [['.4.', '4z3', '.2.'], ['.4.', '4z2', '.2.'], ['43', '32']],
    'umbel': [['.44.443..', '4434334332', '.33232321.', '..|.|.|...'], ['.443.', '43332', '.|.|.']],
}


def blossom(c, x, y, shape, big, back):
    """One blossom with its middle at (x, y): the larger drawing or a smaller one, a shade
    down at the back."""
    looks = BLOSSOMS[shape]
    look = looks[0] if big else looks[-1]
    x0, y0 = int(round(x)) - max(map(len, look)) // 2, int(round(y)) - len(look) // 2
    for dy, row in enumerate(look):
        for dx, ch in enumerate(row):
            if ch.isdigit():
                c.put(x0 + dx, y0 + dy, 'P', int(ch) - (1 if back else 0))
            elif ch in 'xyz':
                c.put(x0 + dx, y0 + dy, 'C', 'xyz'.index(ch))
            elif ch == '|':
                c.put(x0 + dx, y0 + dy, 'L', 2)


def clump(shape, n=7, width=11, height=17, foot='blades', small=0.3, seed=0):
    """A plant of a few flowers: a foot of leaves with the ground showing between them, `n`
    stems fanning out of it to blossoms set apart in a loose dome, each its own height."""
    def f():
        c = Canvas(); r = random.Random(seed)
        # Air between them: blossoms that touch run into one long one.
        gap = max(map(len, BLOSSOMS[shape][0])) + 1.5
        spots = []
        for _ in range(600):
            if len(spots) == n:
                break
            x = r.uniform(-1, 1); y = r.uniform(0, 1)
            # A dome: tallest in the middle, the rim lower.
            top = height * (1 - 0.45 * x * x)
            px, py = 16 + x * width, 30 - top * (0.55 + 0.45 * y)
            if all(math.hypot(px - qx, (py - qy) * 1.1) >= gap for qx, qy in spots):
                spots.append((px, py))
        spots.sort(key=lambda s: s[1])
        stems = 'wood' if foot == 'shrub' else 'leaf'
        for x, y in spots:
            x0 = 16 + (x - 16) * 0.28 + r.uniform(-0.6, 0.6)
            pts = curve(x0, 31, x, y, (x - 16) * 0.12, 6)
            for k, ((ax, ay), (bx, by)) in enumerate(zip(pts, pts[1:])):
                line(c, ax, ay, bx, by, 'W' if stems == 'wood' and k < 3 else 'L', 1 if k < 2 else 2)
        low = min(height * 0.55, 13)
        if foot == 'blades':
            for i in range(15):
                x0 = 16 + r.uniform(-4, 4); lean = (i / 14 - 0.5) * 2
                ang = -90 + lean * 62 + r.uniform(-8, 8)
                blade_leaf(c, x0, 31, ang, low * r.uniform(0.7, 1.15), 1.9, 2 + i % 2, droop=lean * 0.5)
        elif foot == 'broad':
            for i in range(9):
                lean = (i / 8 - 0.5) * 2
                blade_leaf(c, 16 + lean * 3, 31, -90 + lean * 72, low * r.uniform(0.75, 1.1), 4.4, 2 + (i + 1) % 2, droop=lean * 0.7)
        elif foot == 'feather':
            for i in range(9):
                lean = (i / 8 - 0.5) * 2
                feather_leaf(c, 16 + lean * 3, 31, -90 + lean * 66 + r.uniform(-6, 6), low * r.uniform(0.8, 1.15), 3 - i % 2)
        elif foot == 'mat':
            for i in range(26):
                x = 16 + r.uniform(-1, 1) * width; y = 30.5 - abs(r.gauss(0, 1)) * height * 0.28
                blade_leaf(c, x, y, -90 + r.uniform(-75, 75), 3.2, 2.0, 2 + i % 2)
        elif foot == 'shrub':
            for i in range(30):
                a = r.uniform(0, 2 * math.pi); d = math.sqrt(r.random())
                x, y = 16 + math.cos(a) * d * width * 0.85, 31 - height * 0.42 + math.sin(a) * d * height * 0.38
                blade_leaf(c, x, y, r.uniform(-170, -10), 4.2, 2.4, 2 + (1 if math.cos(a) + math.sin(a) < 0 else 0))
        for i, (x, y) in enumerate(spots):
            blossom(c, x, y, shape, r.random() >= small, i < n * 0.25 and n > 5)
        return c
    return f


def grass(tufts=((9, 7), (17, 9), (25, 6)), low=9, high=20, seed=0):
    """Tufts of grass, each a fan of blades from one root, the outer ones shorter and curving
    over."""
    def f():
        c = Canvas(); r = random.Random(seed)
        for n, (x, blades) in enumerate(tufts):
            tall = 1 if n == 1 else 0.82
            for i in sorted(range(blades), key=lambda i: -abs(i - (blades - 1) / 2) + r.uniform(-1, 1)):
                u = (i / (blades - 1) - 0.5) * 2
                h = high - (high - low) * abs(u) ** 1.3
                h = h * tall * r.uniform(0.85, 1.05)
                blade(c, x + u * 2.4, 31, h, u * h * 0.42, 1 + (i + n) % 3, 4 + (i % 2))
        return c
    return f


def tall_grass(upper, seed=0):
    """Two-block grass, drawn as one plant and cut in two: tufts of long blades arching out of a
    full foot of shorter ones, the outer blades curving over, a few carrying seed heads."""
    def f():
        c = Canvas(); r = random.Random(seed); foot = 63 if upper else 31
        for n, (x, blades) in enumerate(((9, 6), (22, 6), (16, 8))):
            for i in sorted(range(blades), key=lambda i: -abs(i - (blades - 1) / 2) + r.uniform(-0.8, 0.8)):
                u = (i / (blades - 1) - 0.5) * 2
                h = (54 if n == 2 else 43) * (1 - 0.5 * abs(u) ** 1.2) * r.uniform(0.9, 1.05)
                lean = u * h * 0.24 + r.uniform(-1.5, 1.5); sh = 1 + (i + n) % 3
                blade(c, x + u * 3.4, foot, h, lean, sh, 4 + i % 2, width=2.9)
                if i % 3 == 1:
                    for k, row in enumerate(('.5.', '54.', '543', '.43', '543', '.43', '.3.')):
                        for dx, ch in enumerate(row):
                            if ch != '.': c.put(x + u * 3.4 + lean - 1 + dx, foot - h - 3 + k, 'L', int(ch))
        # Short blades close the foot, so it stands as a clump and not as bare stalks.
        for i in range(11):
            x = 4 + i * 2.3 + r.uniform(-1, 1); h = r.uniform(13, 24)
            blade(c, x, foot, h, (x - 16) * 0.28 + r.uniform(-2, 2), 1 + i % 3, 4, width=2.6)
        return c
    return f


def cane():
    """Sugar cane: jointed stalks, lit down their left, a few long leaves arching off them."""
    def f():
        c = Canvas()
        for x, off, w in ((5, 2, 3), (12, 7, 3), (19, 0, 3), (26, 5, 3)):
            for y in range(32):
                joint = (y + off) % 9
                for k in range(w):
                    c.put(x + k, y, 'L', (4, 3, 2)[k] - (2 if joint == 0 else 0) + (1 if joint == 1 and k < 2 else 0))
        for x, y, lean, h in ((8, 14, 6, 9), (12, 24, -5, 10), (22, 20, 6, 11), (26, 9, -5, 7)):
            blade(c, x, y, h, lean, 3)
        return c
    return f


# Every flower: blossom shape, blossom colour, centre colour, and the clump's leaf colour.
LEAF = '#5c8a3c'
F = {
    'dandelion': ('pom', '#e0a81c', '#c8901a', LEAF),
    'poppy': ('poppy', '#d8322a', '#2a1a14', LEAF),
    'cornflower': ('star', '#4a6ad8', '#2a2a7a', '#5a8a4a'),
    'oxeye_daisy': ('daisy', '#d6d4d8', '#e8b828', LEAF),
    'azure_bluet': ('cross', '#c2cce4', '#e8c840', LEAF),
    'allium': ('ball', '#a868d8', '#7a40a8', '#5a8a4a'),
    'blue_orchid': ('star', '#3aa8e8', '#1a5a9a', '#4c7f44'),
    'lily_of_the_valley': ('bell', '#d8dada', '#d8d8d0', '#4c7f44'),
    'red_tulip': ('cup', '#d83a2a', '#8a1a14', '#5a8a5a'),
    'orange_tulip': ('cup', '#ec842a', '#a84a14', '#5a8a5a'),
    'white_tulip': ('cup', '#d4d4d8', '#b8b8b0', '#5a8a5a'),
    'pink_tulip': ('cup', '#ee9ac0', '#b8507a', '#5a8a5a'),
    'buttercup': ('daisy', '#e4b81e', '#d8a018', LEAF),
    'bluebell': ('bell', '#5a6ad8', '#3a3aa0', '#4c7f44'),
    'foxglove': ('gloves', '#c86ac0', '#7a2a7a', '#4e7a3e'),
    'lavender': ('spike', '#9a80d8', '#6a50a8', '#6a8a6a'),
    'marigold': ('pom', '#f08a20', '#a04a10', LEAF),
    'sunflower': ('sun', '#e4a81e', '#5a3418', '#5c8a3c'),
    'heather': ('spike', '#c060b0', '#8a3a80', '#3e5a3a'),
    'edelweiss': ('star', '#d2d2cc', '#d8c070', '#8a9a8a'),
    'gentian': ('cup', '#2a4ad8', '#1a2a8a', '#4e7a3e'),
    'lupine': ('spike', '#6a7ae8', '#3a4ab0', '#4e8a46'),
    'clover': ('ball', '#e8a0b8', '#b86a8a', '#5c8a3c'),
    'chamomile': ('daisy', '#d8d8d4', '#f0c830', LEAF),
    'yarrow': ('umbel', '#d8d2c8', '#c8c4b8', '#5a8a4a'),
    'thistle': ('ball', '#a050c0', '#6a2a8a', '#5a7a52'),
    'iris': ('star', '#6a4ad0', '#e8c840', '#4e7a5a'),
    'marsh_marigold': ('daisy', '#e2b01c', '#d89a18', '#4c7f44'),
    'desert_bloom': ('daisy', '#f08c3a', '#c05a1a', '#7a8a6a'),
    'hibiscus': ('poppy', '#e02a3a', '#f0d040', '#2e6a2e'),
    'bird_of_paradise': ('spike', '#f88a2a', '#3a5ad0', '#2e6a3a'),
    'moth_orchid': ('poppy', '#e0a6c4', '#c0408a', '#4c7f44'),
    'snowdrop': ('bell', '#d6dcdc', '#c8d8c8', '#5a8a6a'),
    'crocus': ('cup', '#9a5ad8', '#f09a20', LEAF),
    'primrose': ('daisy', '#dccb68', '#f0a030', LEAF),
    'aster': ('star', '#9a80e0', '#e8c040', LEAF),
    'goldenrod': ('spike', '#d8a81c', '#b88a10', '#5a8a3a'),
    'fireweed': ('spike', '#e060b0', '#a03080', '#4e7a3e'),
    'forget_me_not': ('cross', '#6aa0f0', '#f0d040', LEAF),
    'sweet_violet': ('cross', '#6a3ab8', '#f0d040', '#4c7f44'),
    'columbine': ('bell', '#7a6ae0', '#f4f4f0', '#5a8a5a'),
    'peony': ('ball', '#ec80aa', '#c04a7a', '#4c7f44'),
    'cosmos': ('daisy', '#e870b0', '#f0c030', LEAF),
    'zinnia': ('pom', '#e8402a', '#f0c030', LEAF),
    'bellflower': ('bell', '#8a70e0', '#5a40b0', LEAF),
    'saxifrage': ('cross', '#dc92ae', '#e8c040', '#5a8a6a'),
    'st_johns_wort': ('star', '#e0b01e', '#c89018', LEAF),
    'thyme': ('cross', '#b898e0', '#8a6ab8', '#4e6a3e'),
}
# How many blossoms, how far they spread, how tall, and the leaves at the foot, where a plant
# differs from a middling meadow flower.
LOOK = {
    'dandelion': (6, 10, 13, 'broad'), 'poppy': (5, 10, 20, 'feather'), 'cornflower': (6, 10, 20, 'blades'),
    'oxeye_daisy': (7, 11, 19, 'feather'), 'azure_bluet': (12, 10, 12, 'mat'), 'allium': (5, 10, 23, 'blades'),
    'blue_orchid': (7, 9, 17, 'broad'), 'lily_of_the_valley': (8, 9, 15, 'broad'), 'buttercup': (8, 11, 17, 'feather'),
    'bluebell': (9, 10, 18, 'blades'), 'foxglove': (3, 8, 24, 'broad'), 'lavender': (6, 10, 20, 'blades'),
    'sunflower': (3, 9, 26, 'broad'), 'heather': (7, 11, 16, 'shrub'), 'lupine': (4, 8, 24, 'feather'),
    'clover': (6, 11, 10, 'mat'), 'yarrow': (4, 9, 20, 'feather'), 'thistle': (4, 9, 22, 'broad'),
    'iris': (4, 8, 21, 'blades'), 'hibiscus': (6, 11, 20, 'shrub'), 'bird_of_paradise': (4, 8, 23, 'broad'),
    'snowdrop': (6, 8, 13, 'blades'), 'crocus': (5, 8, 10, 'blades'), 'primrose': (8, 9, 11, 'broad'),
    'goldenrod': (5, 9, 24, 'blades'), 'fireweed': (4, 8, 25, 'blades'), 'forget_me_not': (15, 10, 13, 'mat'),
    'sweet_violet': (9, 9, 10, 'broad'), 'columbine': (7, 9, 20, 'feather'), 'peony': (5, 11, 17, 'broad'),
    'saxifrage': (13, 11, 9, 'mat'), 'thyme': (18, 12, 8, 'mat'), 'edelweiss': (6, 10, 12, 'broad'),
    'gentian': (6, 9, 13, 'blades'), 'marsh_marigold': (7, 11, 14, 'broad'), 'moth_orchid': (6, 8, 19, 'broad'),
    'bellflower': (8, 10, 19, 'blades'), 'st_johns_wort': (8, 10, 18, 'mat'), 'desert_bloom': (6, 10, 13, 'broad'),
}
for name, (shape, petal, centre, leaf) in F.items():
    n, w, h, foot = LOOK.get(name, (7, 10, 18, 'blades'))
    colours = dict(petal=petal, centre=centre, leaf=leaf, wood='#6b4a30')
    # Alone, and the thicker looks a rich place grows: more blossoms on a wider foot, drawn
    # anew, since copies laid over each other run together and are cut at the edges.
    for look, more, wider in (('', 1.0, 0), ('_pair', 1.5, 1), ('_clump', 2.0, 2)):
        C[name + look] = (clump(shape, round(n * more), min(w + wider, 12), h, foot, seed=len(name + look) * 7 + 3), colours)

GRASS = {
    'short_grass': (grass(seed=5), dict(leaf='#a19d8c')),
    'tall_grass_bottom': (tall_grass(False, seed=7), dict(leaf='#a19d8c')),
    'tall_grass_top': (tall_grass(True, seed=7), dict(leaf='#a19d8c')),
    # Grey, for the climate's colour, as grass is.
    'sugar_cane': (cane(), dict(leaf='#9ea092')),
}
