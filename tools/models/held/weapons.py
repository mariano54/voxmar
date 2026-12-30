"""Weapons, each a shape for every metal it is made in: the palettes colour them (held.ron)."""

import math

from kit import Model, V, hash01, noise
from parts import bark, bone, bound, flat, grain, haft, knapped, metal, wood


def bar(m, stops, paint):
    """A bar along Z through stops of (z, half width, half height, y)."""
    rings = [m.ring([(w, y - h, z), (w, y + h, z), (-w, y + h, z), (-w, y - h, z)]) for z, w, h, y in stops]
    m.loft(rings, paint, start=paint, end=paint)


def leaf(m, stops, paint, start=None):
    """A blade of diamond section up Y through stops of (y, half width, half thickness)."""
    rings = [m.ring([(t, y, 0), (0, y, -w), (-t, y, 0), (0, y, w)]) for y, w, t in stops]
    return m.loft(rings, paint, start=start)


def out_from_ridge(t):
    """How far a texel of a `leaf` is from its ridge (0) to its edge (1)."""
    turn = t.u * 4 % 1
    return turn if int(t.u * 4) % 2 == 0 else 1 - turn


def hilt(m):
    """A sword's grip bound in leather, and its pommel."""
    m.tube([(-0.066, 0.0125, 0.0150), (-0.030, 0.0138, 0.0172), (0.010, 0.0142, 0.0178), (0.062, 0.0125, 0.0155)], bound(), sides=8, turn=math.pi / 8)
    knob = lambda t: ("trim", 4.4 + 1.5 * (t.n.y > 0.3) + grain(t, 5) * 1.4)
    m.tube([(-0.106, 0.0090, 0.0105), (-0.098, 0.0190, 0.0215), (-0.078, 0.0205, 0.0240), (-0.066, 0.0125, 0.0150)], knob, sides=8, start=flat("trim", 3.0), turn=math.pi / 8)


def sword():
    m = Model("sword")
    bottom, top = 0.080, 0.590

    def blade(t):
        out, up = out_from_ridge(t), (t.at.y - bottom) / (top - bottom)
        shade = (5.0 if t.n.z < 0 else 4.2) + grain(t, 1, 90, 160) * 1.7 + up * 0.5
        if out > 0.80:
            return "metal", 6.9
        if out > 0.55:
            shade += 0.7
        elif out < 0.24 and up < 0.70:
            shade = 2.9 + grain(t, 2)  # the fuller, dark in its hollow
        if hash01(t.i, t.j, 7) > 0.985:
            shade -= 1.6
        return "metal", shade

    leaf(m, [(bottom, 0.0400, 0.0110), (0.100, 0.0375, 0.0108), (0.30, 0.0350, 0.0098), (0.475, 0.0325, 0.0085), (0.530, 0.0225, 0.0068), (top, 0.0008, 0.0008)], blade, start=flat("metal", 2.0))

    def guard(t):
        shade = 4.4 + 1.2 * (t.n.y > 0.5) + 0.8 * (abs(t.at.z) > 0.074) + grain(t, 4) * 1.2
        return "trim", shade + (0.9 if t.j in (0, t.h - 1) else 0)

    y = 0.0685
    bar(m, [(-0.104, 0.0120, 0.0125, y + 0.010), (-0.086, 0.0145, 0.0135, y + 0.006), (-0.074, 0.0105, 0.0090, y + 0.002), (0.074, 0.0105, 0.0090, y + 0.002), (0.086, 0.0145, 0.0135, y + 0.006), (0.104, 0.0120, 0.0125, y + 0.010)], guard)
    bar(m, [(-0.030, 0.0185, 0.0150, y), (0.030, 0.0185, 0.0150, y)], guard)
    hilt(m)
    m.anchors = {"edge0": (0, 0.18, -0.03), "edge1": (0, 0.585, -0.006)}
    m.bake()
    return m


def sword_stone():
    """A blade knapped from one long stone, its edges uneven, lashed into a split haft."""
    m = Model("sword_stone")
    edge = lambda t: out_from_ridge(t)
    stops = [(0.060, 0.022, 0.010), (0.100, 0.030, 0.012), (0.160, 0.027, 0.012), (0.215, 0.033, 0.011), (0.285, 0.028, 0.011), (0.345, 0.032, 0.010), (0.410, 0.026, 0.009), (0.455, 0.022, 0.008), (0.500, 0.010, 0.005), (0.520, 0.001, 0.001)]
    leaf(m, stops, knapped(3, edge), start=flat("metal", 1.5))
    haft(m, -0.075, 0.098, 0.0155, wood(3.7, 21), crook=0.001, end=wood(5.4, 22))
    m.tube([(0.052, 0.0195, 0.0225), (0.075, 0.0205, 0.0255), (0.098, 0.0185, 0.0225)], bound("cord"), sides=8, start=flat("cord", 2.0), end=flat("cord", 3.0), turn=0.2)
    m.anchors = {"edge0": (0, 0.16, -0.02), "edge1": (0, 0.515, -0.004)}
    m.bake()
    return m


def dagger():
    """A fang on a haft: curved, its point forward."""
    m = Model("dagger")
    rings = []
    for k in range(8):
        s = k / 7
        wide, thick = 0.0215 * (1 - s) ** 0.75 + 0.0006, 0.0130 * (1 - s) ** 0.8 + 0.0006
        z = -0.055 * s * s + 0.004
        rings.append(m.ring([(thick * math.cos(a), 0.062 + 0.215 * s, z - wide * math.sin(a)) for a in (j * math.tau / 7 for j in range(7))]))

    def fang(t):
        up = t.v
        shade = 5.6 - 1.4 * (1 - up) ** 2 + grain(t, 9, 30, 120) * 1.5
        return "accent", shade + (0.8 if t.n.z < -0.6 else 0)

    m.loft(rings, fang, start=flat("accent", 2))
    m.tube([(0.050, 0.0185, 0.0215), (0.060, 0.0200, 0.0245), (0.072, 0.0170, 0.0200)], bound("cord", 0.5), sides=8, start=flat("cord", 2), end=flat("cord", 3))
    m.tube([(-0.062, 0.0125, 0.0145), (-0.020, 0.0140, 0.0170), (0.056, 0.0125, 0.0150)], bound(), sides=8, start=wood(4.6, 31))
    m.anchors = {"edge0": (0, 0.09, -0.01), "edge1": (0, 0.275, -0.05)}
    m.bake()
    return m


# Spears are gripped behind their middle, the other hand up the shaft.
SPEAR = (-0.44, 0.74)


def spear():
    m = Model("spear")
    low, high = SPEAR
    haft(m, low, high, 0.0135, wood(4.0, 41), steps=8, end=wood(5.2, 42))
    m.tube([(high - 0.060, 0.0165, 0.0165), (high + 0.02, 0.0140, 0.0140), (high + 0.050, 0.0100, 0.0110)], metal(3.8, 43, "trim"), sides=8, start=flat("trim", 2))

    def blade(t):
        out = out_from_ridge(t)
        shade = (5.0 if t.n.z < 0 else 4.2) + grain(t, 44, 90, 160) * 1.6
        return "metal", 6.9 if out > 0.80 else shade + (1.0 if out < 0.14 else 0)

    base = high + 0.040
    leaf(m, [(base, 0.0080, 0.0070), (base + 0.050, 0.0310, 0.0085), (base + 0.105, 0.0260, 0.0070), (base + 0.170, 0.0125, 0.0045), (base + 0.205, 0.0008, 0.0008)], blade)
    m.tube([(-0.055, 0.0150, 0.0160), (0.060, 0.0150, 0.0160)], bound(), sides=8, start=flat("wrap", 2), end=flat("wrap", 3))
    m.anchors = {"edge0": (0, base - 0.12, 0), "edge1": (0, base + 0.2, 0)}
    m.bake()
    return m


def spear_stone():
    m = Model("spear_stone")
    low, high = SPEAR
    haft(m, low, high, 0.0140, wood(3.5, 45), crook=0.0035, steps=9, end=wood(5.2, 46))
    edge = lambda t: out_from_ridge(t)
    base = high - 0.020
    leaf(m, [(base, 0.0100, 0.0080), (base + 0.045, 0.0220, 0.0110), (base + 0.080, 0.0270, 0.0105), (base + 0.120, 0.0195, 0.0085), (base + 0.160, 0.0120, 0.0060), (base + 0.185, 0.0010, 0.0010)], knapped(47, edge))
    m.tube([(high - 0.050, 0.0170, 0.0175), (high - 0.015, 0.0195, 0.0215), (high + 0.022, 0.0165, 0.0180)], bound("cord"), sides=8, start=flat("cord", 2), end=flat("cord", 3), turn=0.3)
    m.anchors = {"edge0": (0, base - 0.12, 0), "edge1": (0, base + 0.18, 0)}
    m.bake()
    return m


def club():
    """A long bone, its knuckle the head, another lashed across it."""
    m = Model("club")
    m.tube([(-0.085, 0.0130, 0.0150), (-0.070, 0.0190, 0.0210), (-0.052, 0.0150, 0.0160), (0.000, 0.0130, 0.0145), (0.120, 0.0140, 0.0155), (0.250, 0.0165, 0.0185), (0.310, 0.0225, 0.0260), (0.345, 0.0330, 0.0400)], bone(5.0, 51), sides=8, start=bone(4.4, 52))
    for z, tall in ((-0.030, 0.052), (0.028, 0.044)):
        m.tube([(0.325, 0.0200, 0.0160, 0, z * 0.7), (0.350, 0.0330, 0.0290, 0, z), (0.350 + tall * 0.6, 0.0330, 0.0300, 0, z * 1.1), (0.350 + tall, 0.0180, 0.0170, 0, z * 1.1)], bone(5.2, 53), sides=7, end=bone(5.8, 54))
    m.tube([(0.262, 0.0215, 0.0235), (0.300, 0.0245, 0.0275), (0.322, 0.0270, 0.0310)], bound("cord"), sides=8, start=flat("cord", 2), end=flat("cord", 3))
    m.tube([(-0.050, 0.0165, 0.0180), (0.052, 0.0160, 0.0175)], bound(), sides=8, start=flat("wrap", 2), end=flat("wrap", 3))
    m.anchors = {"edge0": (0, 0.24, -0.03), "edge1": (0, 0.41, -0.05)}
    m.bake()
    return m


def club_tusk():
    """A great boar tusk, thick as a wrist, driven through the head of a stout haft and bound
    there: a blunt point before, the broken root behind for its weight."""
    m = Model("club_tusk")
    haft(m, -0.090, 0.430, 0.0185, wood(3.2, 61), crook=0.002, end=wood(5.0, 62))
    # From the root back over the haft to the point ahead, a little down.
    path = [(0.388, 0.092, 0.0360), (0.394, 0.080, 0.0440), (0.396, 0.045, 0.0480), (0.392, 0.000, 0.0470), (0.383, -0.045, 0.0430), (0.366, -0.090, 0.0360), (0.341, -0.130, 0.0270), (0.314, -0.160, 0.0170), (0.300, -0.172, 0.0085)]
    rings = []
    for k, (y, z, wide) in enumerate(path):
        (y0, z0), (y1, z1) = path[max(k - 1, 0)][:2], path[min(k + 1, len(path) - 1)][:2]
        way = V(0, y1 - y0, z1 - z0).normalized()
        across = V(0, -way.z, way.y)
        rings.append(m.ring([V(wide * 0.92 * math.sin(b), y, z) + across * (wide * math.cos(b)) for b in (j * math.tau / 8 + 0.39 for j in range(8))]))

    def ivory(t):
        # Yellowed and ringed at the root, worn pale at the point.
        root = max(0.0, (t.at.z + 0.02) / 0.10)
        shade = 5.6 - 2.0 * root + grain(t, 63, 60, 40) * 1.6
        if root > 0.1 and t.j % 4 == 0:
            shade -= 1.0
        return "accent", 6.8 if t.at.z < -0.145 else shade

    m.loft(rings, ivory, start=lambda t: ("accent", 1.8 + (t.i + t.j) % 2), end=flat("accent", 6.8))
    # Bound to the haft above and below, and once round the tusk.
    m.tube([(0.300, 0.0225, 0.0240), (0.330, 0.0310, 0.0330), (0.352, 0.0290, 0.0310)], bound("cord"), sides=8, start=flat("cord", 2), end=flat("cord", 3))
    band = lambda z, wide: m.ring([(wide * math.sin(b), 0.393 + wide * math.cos(b), z) for b in (j * math.tau / 8 + 0.39 for j in range(8))])
    m.loft([band(0.030, 0.0500), band(0.022, 0.0535), band(-0.022, 0.0520), band(-0.030, 0.0480)], bound("cord"), start=flat("cord", 2), end=flat("cord", 3))
    m.tube([(-0.055, 0.0205, 0.0215), (0.055, 0.0200, 0.0210)], bound(), sides=8, start=flat("wrap", 2), end=flat("wrap", 3))
    m.anchors = {"edge0": (0, 0.27, -0.03), "edge1": (0, 0.345, -0.150)}
    m.bake()
    return m


def bow():
    """A short bow, its two poses unstrung hands and full draw: the limbs bend and the string
    comes back with the hand."""
    m = Model("bow", 2)
    reach = 0.365
    # Down a limb from the grip: how far out, and how far forward at rest and drawn.
    def limb(s, drawn):
        out = reach * s
        z = -0.055 * math.sin(s * math.pi * 0.62) + 0.075 * s * s
        if drawn:
            out *= 1 - 0.13 * s * s
            z += 0.150 * s * s
        return out, z

    def rings(sign):
        found = []
        for k in range(10):
            s = k / 9
            poses = []
            for drawn in (False, True):
                y, z = limb(s, drawn)
                wide, thick = 0.0150 * (1 - 0.55 * s), 0.0100 * (1 - 0.45 * s)
                y1, z1 = limb(min(s + 0.02, 1.02), drawn)
                y0, z0 = limb(max(s - 0.02, 0), drawn)
                way = V(0, (y1 - y0) * sign, z1 - z0).normalized()
                across = V(0, -way.z, way.y)
                at = V(0, y * sign, z)
                poses.append([at + V(a * wide, 0, 0) + across * (b * thick) for a, b in ((1, -0.7), (1, 0.7), (0.4, 1), (-0.4, 1), (-1, 0.7), (-1, -0.7), (-0.4, -1), (0.4, -1))])
            found.append(m.ring(*poses))
        return found

    for sign in (1, -1):
        m.loft(rings(sign), wood(4.2, 71 + sign), end=wood(5.4, 73))
    m.tube([(-0.058, 0.0165, 0.0150), (0.0, 0.0175, 0.0165), (0.058, 0.0165, 0.0150)], bound(), sides=8, start=flat("wrap", 2), end=flat("wrap", 3))
    # The string, from tip to nock to tip.
    tips = [limb(0.985, drawn) for drawn in (False, True)]
    nocks = [V(0, 0, tips[0][1]), V(0, 0, 0.330)]
    thin = 0.0019

    def strand(places):
        return [[p + V(a * thin, 0, b * thin) for a, b in ((1, 0), (-0.5, 0.87), (-0.5, -0.87))] for p in places]

    ends = strand([V(0, tips[0][0], tips[0][1]), V(0, tips[1][0], tips[1][1])])
    middle = strand(nocks)
    feet = strand([V(0, -tips[0][0], tips[0][1]), V(0, -tips[1][0], tips[1][1])])
    top, mid, low = m.ring(*ends), m.ring(*middle), m.ring(*feet)
    m.loft([low, mid], flat("cord", 6.2))
    m.loft([mid, top], flat("cord", 6.2))
    m.anchors = {"nock0": tuple(nocks[0]), "nock1": tuple(nocks[1])}
    m.bake()
    return m


def arrow():
    """An arrow, its nock at the origin, its point along -Z."""
    m = Model("arrow")
    ring = lambda z, r: m.ring([(r * math.cos(a), r * math.sin(a), z) for a in (k * math.tau / 5 for k in range(5))])
    m.loft([ring(0.002, 0.0040), ring(-0.52, 0.0040)], wood(4.6, 81), start=flat("wood", 3))
    head = [m.ring([(w, 0, z), (0, t, z), (-w, 0, z), (0, -t, z)]) for z, w, t in ((-0.505, 0.0050, 0.0050), (-0.525, 0.0160, 0.0050), (-0.580, 0.0005, 0.0005))]
    m.loft(head, knapped(82))
    for a in (math.pi / 2, math.pi * 7 / 6, math.pi * 11 / 6):
        c, s = math.cos(a), math.sin(a)
        for side in (1, -1):
            places = [(c * r - s * 0.0008 * side, s * r + c * 0.0008 * side, z) for r, z in ((0.003, -0.015), (0.020, -0.022), (0.020, -0.085), (0.003, -0.115))]
            ring_ = m.ring(places)
            m.poly(ring_ if side > 0 else ring_[::-1], lambda t: ("accent", 5.4 - 1.6 * (t.i % 2)), up=(0, 0, 1))
    m.bake()
    return m


def stone():
    """A slingstone in flight."""
    m = Model("stone")
    m.tube([(-0.034, 0.018, 0.020), (-0.012, 0.038, 0.042), (0.016, 0.040, 0.036), (0.036, 0.016, 0.018)], knapped(95), sides=7, start=knapped(96), end=knapped(97))
    m.bake()
    return m


def sling():
    """A sling, a stone in its pouch: hanging, and swung out along the arm."""
    m = Model("sling", 2)

    def cord(x):
        rings = []
        for k in range(9):
            s = k / 8
            hang = V(x * (1 - s) + x * 1.8 * math.sin(s * math.pi), -0.030 - 0.225 * s, -0.010 - 0.012 * math.sin(s * math.pi))
            swung = V(x, 0.040 + 0.300 * s, -0.020 * math.sin(s * math.pi))
            wide = 0.0034
            rings.append(m.ring(*[[at + V(wide * math.cos(a), 0, wide * math.sin(a)) for a in (j * math.tau / 4 for j in range(4))] for at in (hang, swung)]))
        m.loft(rings, bound("cord", 0.8))

    cord(0.010)
    cord(-0.010)
    m.tube([(-0.030, 0.0145, 0.0155), (0.030, 0.0145, 0.0155)], bound("cord", 0.4), sides=6, start=flat("cord", 3), end=flat("cord", 4))

    def lump(stops, paint, flat_ends):
        poses = []
        for at, sign in ((V(0, -0.270, -0.010), 1), (V(0, 0.355, 0), -1)):
            poses.append([[at + V(rx * math.cos(a), y * sign, rz * math.sin(a) * sign) for a in (j * math.tau / 7 + 0.3 for j in range(7))] for y, rx, rz in stops])
        rings = [m.ring(poses[0][k], poses[1][k]) for k in range(len(stops))]
        m.loft(rings, paint, start=flat_ends, end=flat_ends)

    lump([(-0.030, 0.012, 0.014), (-0.018, 0.030, 0.036), (0.004, 0.032, 0.040)], lambda t: ("wrap", 4.0 + (noise(t.i * 0.6, t.j * 0.6, 0, 91) - 0.5) * 2), flat("wrap", 3))
    lump([(-0.012, 0.020, 0.024), (0.006, 0.027, 0.032), (0.024, 0.021, 0.025), (0.033, 0.009, 0.011)], knapped(92), knapped(93))
    m.bake()
    return m


def round_shield(name, face, rim, boss):
    """A round shield facing -Z off the fist at the origin."""
    m = Model(name)
    sides, wide = 12, 0.235
    front, back = -0.052, -0.030
    m.disc([(wide, front + 0.012), (wide * 0.66, front - 0.010), (wide * 0.26, front - 0.020)], sides, rim_or(face, 0.90, rim))
    # Its back, a hair behind, and the rim round both, in quarters.
    m.disc([(wide, back + 0.0101), (wide * 0.5, back + 0.0102)], sides, planks(101))
    section = [(wide - 0.010, back + 0.012), (wide + 0.008, back + 0.008), (wide + 0.010, front + 0.004), (wide - 0.016, front - 0.002)]
    for quarter in range(4):
        rings = []
        for k in range(sides // 4 + 1):
            a = (quarter * sides // 4 + k + 0.5) * math.tau / sides
            rings.append(m.ring([(r * math.cos(a), r * math.sin(a), z) for r, z in section]))
        m.loft(rings, rim, open=True)
    if boss:
        m.disc([(0.064, front - 0.014), (0.053, front - 0.036), (0.026, front - 0.050)], 8, boss)
    m.tube([(-0.055, 0.0100, 0.0100), (0.055, 0.0100, 0.0100)], bound(), sides=6)
    m.bake()
    return m


def rim_or(face, at, rim):
    return lambda t: rim(t) if math.hypot(t.at.x, t.at.y) > 0.235 * at else face(t)


def planks(seed):
    def paint(t):
        plank = math.floor((t.at.x + 1) / 0.078)
        joint = ((t.at.x + 1) / 0.078) % 1
        shade = 3.9 + (hash01(plank, seed) - 0.5) * 1.6 + (noise(t.at.x * 60, t.at.y * 14, 0, seed) - 0.5) * 2.4
        return "wood", 1.4 if joint < 0.09 else shade

    return paint


def hide(t):
    shade = 3.8 + (noise(t.at.x * 22, t.at.y * 22, 0, 111) - 0.5) * 3.2 + (noise(t.at.x * 90, t.at.y * 90, 0, 112) - 0.5) * 1.4
    # Stitched round its edge.
    r = math.hypot(t.at.x, t.at.y)
    if 0.196 < r < 0.206 and int(math.atan2(t.at.y, t.at.x) * 14) % 2:
        return "cord", 5.5
    return "accent", shade


def studded(t):
    r, a = math.hypot(t.at.x, t.at.y), math.atan2(t.at.y, t.at.x)
    stud = abs((a / math.tau * 12) % 1 - 0.5) < 0.12 and 0.165 < r < 0.185
    shade = 4.3 + grain(t, 121, 50, 50) * 1.6 + 0.9 * (t.at.y > 0.05)
    # Beaten in rings.
    return ("trim", 6.0) if stud else ("metal", shade - (0.9 if (r * 34) % 1 < 0.2 else 0))


def shield_hide():
    return round_shield("shield_hide", hide, bound("cord", 0.4), None)


def shield_wood():
    return round_shield("shield_wood", planks(131), metal(3.6, 132, "trim"), metal(4.4, 133, "trim"))


def shield_metal():
    return round_shield("shield_metal", studded, metal(4.6, 134, "trim"), metal(5.0, 135))


MODELS = {
    "sword": sword,
    "sword_stone": sword_stone,
    "dagger": dagger,
    "spear": spear,
    "spear_stone": spear_stone,
    "club": club,
    "club_tusk": club_tusk,
    "bow": bow,
    "arrow": arrow,
    "sling": sling,
    "stone": stone,
    "shield_hide": shield_hide,
    "shield_wood": shield_wood,
    "shield_metal": shield_metal,
}
