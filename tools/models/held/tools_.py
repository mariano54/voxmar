"""Tools: beaten metal on a turned haft, or stone lashed to a branch."""

import math

from kit import Model, V, hash01, noise
from parts import bark, bent, bone, bound, flat, grain, haft, knapped, metal, ridged, slab, wood

HEAD = 0.385  # Where a tool's head sits up its haft.


def cutting(z0, z1):
    """How near the cutting edge a texel is, over a head from z0 back to its edge at z1."""
    return lambda t: max(0.0, min(1.0, (t.at.z - z0) / (z1 - z0)))


def handled(name, crook=0.0, stone=False, top=HEAD + 0.045):
    m = Model(name)
    haft(m, -0.095, top, 0.0150 if stone else 0.0145, wood(3.5 if stone else 4.0, 201 if stone else 202), crook=crook, end=wood(5.3, 203), steps=7)
    if not stone:
        m.tube([(-0.056, 0.0160, 0.0172), (0.056, 0.0156, 0.0168)], bound(), sides=8, start=flat("wrap", 2), end=flat("wrap", 3))
    return m


def lashing(m, y, wide=0.026, tall=0.030):
    m.tube([(y - tall, wide * 0.80, wide * 0.85), (y, wide, wide * 1.15), (y + tall, wide * 0.80, wide * 0.85)], bound("cord"), sides=8, start=flat("cord", 2), end=flat("cord", 3), turn=0.3)


def axe():
    m = handled("axe")
    y = HEAD
    paint = metal(4.3, 211, edge=cutting(-0.045, -0.128))
    # The socket round the haft, the cheek, and the bit flaring to its edge.
    slab(m, [(0.040, y - 0.022, y + 0.022, 0.0180), (0.020, y - 0.026, y + 0.026, 0.0215), (-0.020, y - 0.026, y + 0.026, 0.0205), (-0.050, y - 0.036, y + 0.032, 0.0125), (-0.095, y - 0.066, y + 0.050, 0.0070), (-0.128, y - 0.088, y + 0.060, 0.0006)], paint, start=metal(3.9, 212))
    m.anchors = {"edge0": (0, y - 0.15, -0.06), "edge1": (0, y + 0.06, -0.125)}
    m.bake()
    return m


def axe_stone():
    m = handled("axe_stone", 0.004, True)
    y = HEAD
    ridged(m, [(0.055, y - 0.020, y + 0.022, 0.0120), (0.030, y - 0.030, y + 0.030, 0.0200), (-0.030, y - 0.034, y + 0.030, 0.0210), (-0.075, y - 0.046, y + 0.036, 0.0160), (-0.108, y - 0.050, y + 0.038, 0.0080), (-0.122, y - 0.040, y + 0.026, 0.0008)], knapped(221, cutting(-0.05, -0.122)), start=knapped(222))
    lashing(m, y, 0.0285, 0.026)
    m.anchors = {"edge0": (0, y - 0.15, -0.06), "edge1": (0, y + 0.05, -0.12)}
    m.bake()
    return m


def pick_path(y, reach, droop, tall, thick):
    path = []
    for k in range(9):
        s = k / 8 * 2 - 1
        taper = 1 - 0.80 * abs(s) ** 1.4
        path.append((y - droop * s * s, -s * reach, tall * taper + 0.0016, thick * taper + 0.0012))
    return path


def pickaxe():
    m = handled("pickaxe")
    tip = lambda t: abs(t.at.z) / 0.185
    bent(m, pick_path(HEAD + 0.010, 0.185, 0.062, 0.0185, 0.0150), metal(4.3, 231, edge=tip), start=metal(6, 232), end=metal(6, 233))
    slab(m, [(0.028, HEAD - 0.022, HEAD + 0.038, 0.0205), (-0.028, HEAD - 0.022, HEAD + 0.038, 0.0205)], metal(3.7, 234, "trim"), start=metal(3.5, 235, "trim"), end=metal(3.5, 236, "trim"))
    m.anchors = {"edge0": (0, HEAD - 0.12, -0.10), "edge1": (0, HEAD - 0.05, -0.185)}
    m.bake()
    return m


def pickaxe_stone():
    m = handled("pickaxe_stone", 0.004, True)
    tip = lambda t: abs(t.at.z) / 0.155
    bent(m, pick_path(HEAD + 0.004, 0.155, 0.040, 0.0230, 0.0190), knapped(241, tip), start=knapped(242), end=knapped(243))
    lashing(m, HEAD, 0.0300, 0.030)
    m.anchors = {"edge0": (0, HEAD - 0.12, -0.08), "edge1": (0, HEAD - 0.03, -0.155)}
    m.bake()
    return m


def scoop(m, stops, paint, back):
    """A shovel's blade up Y through stops of (y, half width, z), dished toward -Z."""
    front_rings, thick = [], 0.0038
    for y, wide, z in stops:
        dish = min(0.014, wide * 0.32)
        curve = [(-1.0, 0.0), (-0.55, dish * 0.8), (0.0, dish), (0.55, dish * 0.8), (1.0, 0.0)]
        near = [(x * wide, y, z + d) for x, d in curve]
        far = [(x * wide, y, z + d + thick) for x, d in reversed(curve)]
        front_rings.append(m.ring(near + far))
    m.loft(front_rings, paint, start=back, end=back)


def shovel():
    m = handled("shovel", top=HEAD + 0.01)
    y = HEAD - 0.045
    edge = lambda t: (t.at.y - y) / 0.215
    scoop(m, [(y, 0.050, -0.004), (y + 0.020, 0.066, -0.006), (y + 0.120, 0.068, -0.008), (y + 0.175, 0.052, -0.006), (y + 0.215, 0.018, -0.002)], metal(4.4, 251, edge=edge), metal(3.6, 252))
    m.tube([(y - 0.075, 0.0175, 0.0180), (y + 0.010, 0.0190, 0.0190), (y + 0.075, 0.0080, 0.0100)], metal(3.8, 253, "trim"), sides=8, start=flat("trim", 2))
    m.anchors = {"edge0": (0, y, 0), "edge1": (0, y + 0.21, 0)}
    m.bake()
    return m


def shovel_stone():
    m = handled("shovel_stone", 0.004, True, HEAD + 0.02)
    y = HEAD - 0.040
    edge = lambda t: (t.at.y - y) / 0.180
    scoop(m, [(y, 0.040, -0.004), (y + 0.030, 0.058, -0.006), (y + 0.105, 0.060, -0.008), (y + 0.150, 0.046, -0.006), (y + 0.180, 0.020, -0.002)], knapped(261, edge), knapped(262))
    lashing(m, y + 0.014, 0.0230, 0.030)
    m.anchors = {"edge0": (0, y, 0), "edge1": (0, y + 0.18, 0)}
    m.bake()
    return m


def digging_stick():
    m = Model("digging_stick")
    stops = [(-0.120, 0.0130, 0.0130, 0.003, 0.0), (-0.05, 0.0150, 0.0155, 0.001, 0.0), (0.05, 0.0150, 0.0155, 0.0, 0.0), (0.17, 0.0165, 0.0170, -0.006, -0.003), (0.29, 0.0160, 0.0165, 0.002, -0.004), (0.40, 0.0170, 0.0160, 0.003, 0.0)]
    m.tube(stops, bark(271), sides=7, start=wood(5.4, 272))
    m.tube([(0.40, 0.0170, 0.0160, 0.003, 0.0), (0.455, 0.0110, 0.0095, 0.001, 0.0), (0.495, 0.0010, 0.0010)], wood(5.2, 273), sides=7)
    m.tube([(0.20, 0.0075, 0.0075, -0.010, 0.012), (0.235, 0.0060, 0.0060, -0.012, 0.034)], bark(274), sides=5, end=wood(5.5, 275))
    m.anchors = {"edge0": (0, 0.25, 0), "edge1": (0, 0.49, 0)}
    m.bake()
    return m


def hoe():
    m = handled("hoe")
    y = HEAD + 0.010
    edge = cutting(-0.05, -0.150)
    # A neck forward from the haft, then the blade, wide across and turned down.
    rings = []
    for z, dy, wide, thick in ((0.022, 0.004, 0.0190, 0.0200), (-0.022, 0.004, 0.0190, 0.0200), (-0.050, 0.004, 0.0180, 0.0100), (-0.080, -0.006, 0.0520, 0.0055), (-0.125, -0.034, 0.0590, 0.0040), (-0.150, -0.060, 0.0600, 0.0006)):
        rings.append(m.ring([(wide, y + dy - thick, z), (wide, y + dy + thick, z), (-wide, y + dy + thick, z), (-wide, y + dy - thick, z)]))
    m.loft(rings, metal(4.4, 281, edge=edge), start=metal(3.8, 282), end=metal(6, 283))
    m.anchors = {"edge0": (0, y - 0.15, -0.07), "edge1": (0, y - 0.05, -0.15)}
    m.bake()
    return m


def hoe_stone():
    m = handled("hoe_stone", 0.004, True)
    y = HEAD
    rings = []
    for z, dy, wide, thick in ((0.045, 0.006, 0.0160, 0.0100), (0.0, 0.006, 0.0210, 0.0170), (-0.050, 0.0, 0.0330, 0.0140), (-0.100, -0.022, 0.0440, 0.0095), (-0.132, -0.045, 0.0380, 0.0010)):
        rings.append(m.ring([(wide, y + dy, z), (wide * 0.6, y + dy + thick, z), (-wide * 0.6, y + dy + thick, z), (-wide, y + dy, z), (-wide * 0.6, y + dy - thick, z), (wide * 0.6, y + dy - thick, z)]))
    m.loft(rings, knapped(291, cutting(-0.05, -0.132)), start=knapped(292))
    lashing(m, y + 0.004, 0.0270, 0.030)
    m.anchors = {"edge0": (0, y - 0.15, -0.06), "edge1": (0, y - 0.04, -0.13)}
    m.bake()
    return m


def knife():
    m = Model("knife")
    low, high = 0.066, 0.262

    def blade(t):
        near = (0.020 - t.at.z) / 0.046
        shade = 4.5 + grain(t, 301, 90, 160) * 1.6
        return "metal", 6.9 if near > 0.84 else shade + (0.8 if near > 0.55 else 0) - (1.2 if near < 0.12 else 0)

    rings = []
    for y, back, edge, thick in ((low, 0.0150, -0.0200, 0.0048), (0.150, 0.0155, -0.0245, 0.0044), (0.215, 0.0120, -0.0205, 0.0036), (0.245, 0.0040, -0.0120, 0.0026), (high, -0.0045, -0.0060, 0.0004)):
        rings.append(m.ring([(thick, y, back), (thick * 0.7, y, (back + edge) / 2), (0.0003, y, edge), (-thick * 0.7, y, (back + edge) / 2), (-thick, y, back)]))
    m.loft(rings, blade, start=flat("metal", 2))
    m.tube([(0.052, 0.0130, 0.0200), (0.066, 0.0110, 0.0180)], metal(4.4, 302, "trim"), sides=8, start=flat("trim", 2), end=flat("trim", 5))
    m.tube([(-0.066, 0.0125, 0.0170), (-0.058, 0.0135, 0.0190), (-0.010, 0.0125, 0.0160), (0.054, 0.0115, 0.0165)], wood(3.8, 303), sides=8, start=wood(5, 304))
    m.anchors = {"edge0": (0, 0.09, -0.015), "edge1": (0, 0.255, -0.008)}
    m.bake()
    return m


def knife_stone():
    m = Model("knife_stone")
    edge = lambda t: (0.022 - t.at.z) / 0.052
    rings = []
    for y, back, fore, thick in ((0.045, 0.010, -0.010, 0.0060), (0.085, 0.020, -0.024, 0.0095), (0.125, 0.018, -0.030, 0.0090), (0.165, 0.016, -0.022, 0.0075), (0.200, 0.006, -0.014, 0.0050), (0.222, -0.003, -0.005, 0.0006)):
        rings.append(m.ring([(thick * 0.4, y, back), (thick, y, (back + fore) / 2), (0.0006, y, fore), (-thick, y, (back + fore) / 2), (-thick * 0.4, y, back)]))
    m.loft(rings, knapped(311, edge))
    m.tube([(-0.062, 0.0140, 0.0160), (0.0, 0.0140, 0.0170), (0.066, 0.0125, 0.0150)], wood(3.6, 312), sides=7, start=wood(5, 313), end=wood(4, 314))
    m.tube([(0.034, 0.0170, 0.0190), (0.055, 0.0180, 0.0210), (0.074, 0.0165, 0.0185)], bound("cord"), sides=8, start=flat("cord", 2), end=flat("cord", 3))
    m.anchors = {"edge0": (0, 0.08, -0.015), "edge1": (0, 0.215, -0.006)}
    m.bake()
    return m


def shears():
    """Spring shears: two blades on one bow of metal."""
    m = Model("shears", 2)
    for side in (1, -1):
        path = [(-0.075, 0.0, 0.006), (-0.055, 0.020, 0.006), (0.000, 0.023, 0.0065), (0.055, 0.014, 0.0065), (0.070, 0.008, 0.007)]
        rings = [m.ring([(side * 0.004 * a, y, side * z + r * b) for a, b in ((1, -1), (1, 1), (-1, 1), (-1, -1))]) for y, z, r in path]
        m.loft(rings, metal(3.9, 321, "trim"), end=flat("trim", 4))
        shut = [(0.066, 0.004, 0.0170), (0.150, 0.002, 0.0165), (0.215, 0.000, 0.0090), (0.240, 0.000, 0.0008)]
        rings = []
        for y, z, wide in shut:
            poses = []
            for spread in (0.10, 0.01):
                turn = lambda x, yy, zz: (x, yy, zz + side * spread * (yy - 0.0) * 1.0)
                poses.append([turn(side * 0.0015 + a * 0.0024, y, side * (z + wide * b)) for a, b in ((1, 0), (1, 1), (-1, 1), (-1, 0))])
            rings.append(m.ring(*poses))
        m.loft(rings, metal(4.8, 322), start=flat("metal", 3))
    m.bake()
    return m


def rod():
    """A rod, its line running down it to a hook."""
    m = Model("rod")
    stops = []
    for k in range(10):
        s = k / 9
        stops.append((-0.13 + 1.03 * s, 0.0125 * (1 - s) + 0.0028, 0.0130 * (1 - s) + 0.0028, 0.0, -0.10 * s ** 3))
    m.tube(stops, wood(4.3, 331), sides=6, start=wood(5, 332), end=wood(5, 333))
    m.tube([(-0.055, 0.0160, 0.0168), (0.055, 0.0152, 0.0160)], bound(), sides=8, start=flat("wrap", 2), end=flat("wrap", 3))
    m.tube([(0.095, 0.0175, 0.0230, 0.0, -0.010), (0.140, 0.0175, 0.0230, 0.0, -0.010)], bound("cord", 0.6), sides=7, start=flat("trim", 3), end=flat("trim", 5))
    for y, z in ((0.33, -0.012), (0.60, -0.033)):
        m.tube([(y - 0.006, 0.0085, 0.0085, 0, z), (y + 0.006, 0.0080, 0.0080, 0, z)], flat("trim", 4.5), sides=5, start=flat("trim", 3), end=flat("trim", 5))
    # The line hangs from the tip and is caught back at the reel.
    line = []
    for k in range(9):
        s = k / 8
        line.append((0.895 - 0.75 * s, 0.0013, 0.0013, 0.0, -0.105 - 0.020 * math.sin(s * math.pi) + 0.075 * s))
    m.tube(line, flat("cord", 6.5), sides=3)
    m.bake()
    return m


def pail():
    """A pail hung from its bail at the grip."""
    m = Model("pail")
    top, bottom = -0.105, -0.265
    ring = lambda r, y, n=10: m.ring([(r * math.cos(a), y, r * math.sin(a)) for a in ((k + 0.5) * math.tau / n for k in range(n))])

    def staves(t):
        if t.j in (1, 2) or t.h - 4 < t.j < t.h - 1:
            return "trim", 4.6 + (t.i % 5 == 0)
        return "wood", (1.6 if t.i % 6 == 0 else 4.0 + (noise(t.i // 6, t.j * 0.3, 0, 341) - 0.5) * 2.2)

    m.loft([ring(0.088, bottom), ring(0.108, top)], staves, start=wood(3, 342))
    m.loft([ring(0.108, top), ring(0.098, top + 0.001)], flat("wood", 5.6))
    m.loft([ring(0.080, bottom + 0.012), ring(0.098, top + 0.001)], flat("dark", 2.5), inside=True)
    m.poly(ring(0.0805, bottom + 0.012)[::-1], flat("dark", 1.5))
    # The bail, over the grip.
    path = [(top - 0.01, 0.106), (top + 0.045, 0.098), (-0.018, 0.060), (0.0, 0.030), (0.0, -0.030), (-0.018, -0.060), (top + 0.045, -0.098), (top - 0.01, -0.106)]
    bent(m, [(y, z, 0.0042, 0.0042) for y, z in path], metal(4.4, 343, "trim"))
    rings = [m.ring([(0.0125 * math.cos(a), 0.0125 * math.sin(a), z) for a in (k * math.tau / 7 for k in range(7))]) for z in (-0.045, 0.045)]
    m.loft(rings, wood(4.6, 344), start=wood(5, 345), end=wood(5, 346))
    m.bake()
    return m


def flame(m, y, scale=1.0):
    """A flame: one tall tongue that swells, narrows and leans as it rises, and lower ones that
    lick away from it, so its outline is broken and never a cone. Deep yellow at its heart,
    orange to its tips (the pack's flames: assets/packs/default/recipes, `torch_lit`)."""
    # Each tongue: how high it reaches, how wide, the way it leans and how far, and its lean's
    # sway back; it leaves the head a little off the middle on that side.
    tongues = [(0.128, 0.0230, 0.6, 0.010, 0.012), (0.082, 0.0150, 2.5, 0.021, 0.006), (0.070, 0.0140, 4.6, 0.023, 0.006), (0.052, 0.0125, 0.2, 0.024, 0.004)]
    # Up the tongue: how high, how wide, how much of its lean.
    shape = [(-0.10, 0.62, 0.35), (0.12, 1.0, 0.42), (0.30, 0.98, 0.55), (0.50, 0.70, 0.70), (0.70, 0.42, 0.95), (0.86, 0.20, 1.35), (1.0, 0.01, 1.60)]

    for k, (high, wide, way, lean, sway) in enumerate(tongues):
        def fire(t, k=k):
            return "glow", 6.4 - 5.4 * t.v ** 1.15 + (noise(t.i * 0.8, t.j * 0.45, k, 351) - 0.5) * 1.6

        stops = []
        for up, broad, out in shape:
            bend = math.sin(up * 5.2 + k) * sway
            x = math.cos(way) * lean * out - math.sin(way) * bend
            z = math.sin(way) * lean * out + math.cos(way) * bend
            stops.append((y + high * up * scale, wide * broad * scale, wide * broad * scale, x * scale, z * scale))
        m.tube(stops, fire, sides=6, turn=k * 0.7)


def torch():
    m = Model("torch")
    haft(m, -0.105, 0.150, 0.0140, wood(3.9, 361), end=wood(5, 362))
    m.tube([(0.118, 0.0175, 0.0185), (0.135, 0.0245, 0.0255), (0.182, 0.0255, 0.0265), (0.196, 0.0190, 0.0200)], lambda t: ("cord", bound("cord", 0.2)(t)[1]) if t.v < 0.55 else ("dark", 3.4 + (hash01(t.i, t.j) - 0.5) * 4), sides=8, start=flat("cord", 2), end=flat("glow", 5))
    flame(m, 0.196)
    m.bake()
    return m


def firebrand():
    m = Model("firebrand")
    haft(m, -0.105, 0.200, 0.0140, lambda t: ("dark", 3.0 + (hash01(t.i, t.j) - 0.5) * 3) if t.at.y > 0.135 + (t.i % 3) * 0.008 else bark(371)(t), crook=0.003, end=flat("glow", 4))
    flame(m, 0.190, 0.8)
    m.bake()
    return m


MODELS = {
    "axe": axe,
    "axe_stone": axe_stone,
    "pickaxe": pickaxe,
    "pickaxe_stone": pickaxe_stone,
    "shovel": shovel,
    "shovel_stone": shovel_stone,
    "digging_stick": digging_stick,
    "hoe": hoe,
    "hoe_stone": hoe_stone,
    "knife": knife,
    "knife_stone": knife_stone,
    "shears": shears,
    "rod": rod,
    "pail": pail,
    "torch": torch,
    "firebrand": firebrand,
}
