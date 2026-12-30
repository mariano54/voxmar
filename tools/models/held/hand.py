"""The player's right hand and forearm (the left is the right mirrored in the game).

The hand grips the Y axis at the origin (kit.py), its wrist behind it (+Z). Its poses, in
order: `grip` round a haft, `fist`, `loose`, `hold` a block on open fingers, `pinch` a small
thing. The forearm runs from the wrist at its origin along +Z to the elbow, in its sleeve."""

import math

from kit import Model, V, noise

POSES = ["grip", "fist", "loose", "hold", "pinch"]

# Each finger: where its knuckle is, half its width, its three bones' lengths.
FINGERS = {
    "index": ((0.027, 0.0335, -0.014), 0.0108, (0.044, 0.027, 0.022)),
    "middle": ((0.027, 0.0120, -0.018), 0.0112, (0.047, 0.030, 0.023)),
    "ring": ((0.027, -0.0098, -0.014), 0.0106, (0.043, 0.028, 0.022)),
    "little": ((0.027, -0.0298, -0.007), 0.0093, (0.034, 0.021, 0.020)),
}
# How far each finger bends at its three joints in each pose, and how far it leans (degrees).
BENDS = {
    "grip": {"index": (52, 88, 40, 3), "middle": (55, 90, 42, 0), "ring": (57, 90, 44, -2), "little": (58, 88, 46, -5)},
    "fist": {"index": (76, 98, 58, 2), "middle": (80, 98, 60, 0), "ring": (82, 98, 60, -2), "little": (84, 96, 60, -4)},
    "loose": {"index": (52, 72, 38, 2), "middle": (62, 78, 44, 0), "ring": (68, 80, 48, -2), "little": (72, 80, 50, -4)},
    "hold": {"index": (8, 26, 16, 9), "middle": (12, 28, 18, 1), "ring": (14, 30, 20, -7), "little": (16, 34, 22, -15)},
    "pinch": {"index": (48, 50, 22, 2), "middle": (62, 62, 34, 0), "ring": (72, 78, 44, -2), "little": (78, 84, 50, -4)},
}
# The thumb's joints and the way its nail faces at each, in each pose.
THUMB = {
    "grip": [((0.019, 0.024, 0.048), (0.3, 0.7, 0.6)), ((-0.012, 0.043, 0.032), (-0.5, 0.45, 0.75)), ((-0.029, 0.053, 0.006), (-0.95, 0.2, 0.15)), ((-0.021, 0.055, -0.020), (-0.75, 0.2, -0.6))],
    "fist": [((0.019, 0.022, 0.048), (0.2, 0.7, 0.6)), ((-0.014, 0.031, 0.036), (-0.6, 0.4, 0.7)), ((-0.037, 0.024, 0.014), (-1, 0.25, 0.2)), ((-0.043, 0.008, -0.010), (-1, 0.1, 0.0))],
    "loose": [((0.019, 0.023, 0.048), (0.2, 0.75, 0.6)), ((-0.010, 0.039, 0.032), (-0.55, 0.55, 0.6)), ((-0.030, 0.041, 0.006), (-0.9, 0.45, 0.1)), ((-0.036, 0.033, -0.020), (-0.95, 0.3, -0.1))],
    "hold": [((0.019, 0.024, 0.048), (0.1, 0.8, 0.5)), ((-0.008, 0.043, 0.034), (-0.2, 0.7, 0.7)), ((-0.031, 0.050, 0.014), (0.1, 0.6, 0.8)), ((-0.054, 0.050, 0.000), (0.2, 0.55, 0.8))],
    "pinch": [((0.019, 0.024, 0.048), (0.2, 0.7, 0.6)), ((-0.010, 0.041, 0.034), (-0.3, 0.6, 0.7)), ((-0.034, 0.041, 0.016), (-0.3, 0.6, 0.7)), ((-0.053, 0.036, -0.002), (-0.2, 0.7, 0.6))],
}


def section(at, along, back, wide, tall, palm=1.0):
    """A finger's six-sided section: flat on its back, its sides, and under it."""
    along = along.normalized()
    back = (back - along * back.dot(along)).normalized()
    side = along.cross(back)
    outline = [(1, -0.52), (1, 0.52), (0.3, 1), (-palm, 0.82), (-palm, -0.82), (0.3, -1)]
    return [at + back * (a * tall) + side * (b * wide) for a, b in outline]


def finger_rings(name, pose):
    knuckle, wide, bones = FINGERS[name]
    *bends, lean = BENDS[pose][name]
    lean = math.tan(math.radians(lean))
    at, angle = V(knuckle), 0.0
    joints, ways, backs = [at], [], []
    for bone, bend in zip(bones, bends):
        angle += math.radians(bend)
        way = V(-math.sin(angle), lean * math.cos(angle), -math.cos(angle)).normalized()
        ways.append(way)
        backs.append(V(math.cos(angle), 0, -math.sin(angle)))
        at = at + way * bone
        joints.append(at)
    tall = wide * 1.0
    rings = [
        section(joints[0] - ways[0] * 0.004 + V(0.0, 0, 0.008), (ways[0] + V(0, 0, -1.5)), backs[0], wide * 0.96, tall * 1.12),
        section(joints[0] + ways[0] * 0.006, ways[0], backs[0], wide, tall * 1.1),
        section(joints[0] + ways[0] * bones[0] * 0.55, ways[0], backs[0], wide * 0.93, tall * 0.96),
    ]
    for k in (1, 2):
        near, far = min(0.0065, bones[k] * 0.3), min(0.0065, bones[k] * 0.3)
        blend = lambda t: (ways[k - 1].lerp(ways[k], t), backs[k - 1].lerp(backs[k], t))
        size = 1.0 if k == 1 else 0.93
        for step, t in ((-near, 0.25), (far, 0.75)):
            way, back = blend(t)
            place = joints[k] + (ways[k - 1] * step if step < 0 else ways[k] * step)
            rings.append(section(place, way, back, wide * size, tall * size * 1.03))
    rings.append(section(joints[3] - ways[2] * 0.006, ways[2], backs[2], wide * 0.88, tall * 0.88))
    rings.append(section(joints[3] + ways[2] * 0.001, ways[2], backs[2], wide * 0.58, tall * 0.55))
    return rings


def thumb_rings(pose):
    joints = [V(at) for at, _ in THUMB[pose]]
    backs = [V(n).normalized() for _, n in THUMB[pose]]
    ways = [(b - a).normalized() for a, b in zip(joints, joints[1:])]
    rings = [
        section(joints[0] - ways[0] * 0.012 + V(0.004, -0.004, 0.0), ways[0], backs[0], 0.0150, 0.0110),
        section(joints[0] + ways[0] * 0.006, ways[0], backs[0], 0.0170, 0.0165),
        section(joints[0].lerp(joints[1], 0.55), ways[0], backs[0].lerp(backs[1], 0.5), 0.0145, 0.0135),
        section(joints[1] - ways[0] * 0.005, ways[0].lerp(ways[1], 0.3), backs[1], 0.0125, 0.0120),
        section(joints[1] + ways[1] * 0.006, ways[0].lerp(ways[1], 0.7), backs[1].lerp(backs[2], 0.2), 0.0120, 0.0115),
        section(joints[2] - ways[1] * 0.005, ways[1].lerp(ways[2], 0.3), backs[2], 0.0118, 0.0110),
        section(joints[2] + ways[2] * 0.006, ways[1].lerp(ways[2], 0.7), backs[2].lerp(backs[3], 0.3), 0.0122, 0.0106),
        section(joints[3] - ways[2] * 0.006, ways[2], backs[3], 0.0112, 0.0092),
        section(joints[3] + ways[2] * 0.001, ways[2], backs[3], 0.0072, 0.0054),
    ]
    return rings


def skin_noise(t, seed=0):
    # Broad and faint: skin, not cloth.
    return (noise(t.at.x * 45, t.at.y * 45, t.at.z * 45, seed) - 0.5) * 0.7


def finger_paint(nail_at, creases):
    """A finger's skin: light on its back, darker under it, a crease at each joint and a nail."""

    def paint(t):
        back = t.u < 0.20
        side = t.u < 0.36 or t.u > 0.84
        shade = 5.0 if back else 4.5 if side else 3.6
        shade += skin_noise(t)
        for crease in creases:
            off = (t.v - crease) * t.h
            if back and abs(off) < 0.5:
                shade -= 1.0
            elif back and abs(off) < 1.5:
                shade += 0.5
        if back and t.v > nail_at:
            return "nail", 5.6 if t.v < 0.97 else 6.6
        return "skin", shade

    return paint


def palm_paint(t):
    # The back of the hand, tendons fanning to the knuckles; the palm under it.
    back = t.n.x > 0.5
    shade = 4.7 if back else 3.9
    if back and t.v > 0.35:
        ridge = min(abs(t.at.y - y * (0.6 + 0.4 * t.v)) for y in (0.0335, 0.012, -0.0098, -0.0298))
        shade += 0.45 if ridge < 0.0035 else -0.1
    return "skin", shade + skin_noise(t, 3)


def palm_section(at, wide, tall):
    """Across the hand at `at`, the way to the fingers -Z, its back +X."""
    x, y, z = at
    outline = [(1, -0.55), (1, 0.55), (0.45, 1), (-0.5, 1), (-1, 0.72), (-1, -0.72), (-0.5, -1), (0.45, -1)]
    return [V(x + a * tall, y - b * wide, z) for a, b in outline]


def hand():
    m = Model("hand", len(POSES))
    # The hand itself, stiff in every pose.
    slab = [
        ((0.0290, -0.001, 0.0900), 0.0250, 0.0190),
        ((0.0295, 0.000, 0.0720), 0.0270, 0.0185),
        ((0.0305, 0.001, 0.0520), 0.0360, 0.0175),
        ((0.0305, 0.002, 0.0250), 0.0425, 0.0160),
        ((0.0295, 0.002, -0.0020), 0.0440, 0.0145),
        ((0.0270, 0.002, -0.0130), 0.0420, 0.0115),
    ]
    m.loft([m.ring(palm_section(*stop)) for stop in slab], palm_paint, end=palm_paint, start=palm_paint)
    for name, (_, _, bones) in FINGERS.items():
        poses = [finger_rings(name, pose) for pose in POSES]
        rings = [m.ring(*(p[k] for p in poses)) for k in range(len(poses[0]))]
        total = sum(bones) + 0.008
        creases = ((0.008 + bones[0]) / total, (0.008 + bones[0] + bones[1]) / total)
        paint = finger_paint(1 - 0.012 / total, creases)
        m.loft(rings, paint, end=paint)
    poses = [thumb_rings(pose) for pose in POSES]
    rings = [m.ring(*(p[k] for p in poses)) for k in range(len(poses[0]))]
    paint = finger_paint(0.87, (0.52, 0.76))
    m.loft(rings, paint, start=paint, end=paint)
    # Where the forearm joins, and where a pinched or carried thing sits.
    m.anchors = {"wrist": (0.029, -0.001, 0.080), "palm": (-0.004, 0.004, -0.014), "pinch": (-0.056, 0.037, -0.020)}
    m.bake()
    return m


def arm():
    """The forearm from the wrist (origin) back along +Z, bare for a hand's breadth and then
    in a sleeve with its cuff turned back."""
    m = Model("arm")

    def ring(z, wide, tall, x=0.0, y=0.0):
        outline = [(1, -0.5), (1, 0.5), (0.5, 1), (-0.5, 1), (-1, 0.5), (-1, -0.5), (-0.5, -1), (0.5, -1)]
        return m.ring([(x + a * tall, y + b * wide, z) for a, b in outline])

    def bare(t):
        shade = 4.6 if t.n.x > 0.3 else 4.1
        # The light runs along the bone, the hollow beside it darker.
        shade += 0.7 if abs(t.u - 0.09) < 0.05 else 0.0
        return "skin", shade + skin_noise(t, 5)

    def cloth(t):
        fold = noise(t.u * 7 + t.v * 2.2, t.v * 6.5, 0, 11)
        fine = noise(t.i * 0.9, t.j * 0.35, 0, 12)
        shade = 3.7 + (fold - 0.5) * 3.6 + (fine - 0.5) * 0.8
        # The seam under the arm, stitched.
        if t.i == t.w // 2:
            shade = 2.2 if t.j % 3 else 4.6
        return "sleeve", shade

    def cuff(t):
        row = t.j
        if row in (0, t.h - 1):
            return "cuff", 5.6 if row == 0 else 2.6
        if row == t.h - 2 and t.i % 3 == 0:
            return "cuff", 6.2
        return "cuff", 4.2 + (noise(t.i * 0.5, t.j, 0, 21) - 0.5) * 1.6

    m.loft([ring(-0.012, 0.0215, 0.0165), ring(0.012, 0.0250, 0.0190), ring(0.050, 0.0285, 0.0235)], bare, start=bare)
    lip = [ring(0.037, 0.0280, 0.0230), ring(0.042, 0.0375, 0.0330)]
    m.loft(lip, lambda t: ("dark", 2.0))
    m.loft([ring(0.042, 0.0375, 0.0330), ring(0.052, 0.0400, 0.0355), ring(0.078, 0.0405, 0.0360), ring(0.082, 0.0390, 0.0345)], cuff)
    m.loft([ring(0.080, 0.0385, 0.0340), ring(0.115, 0.0420, 0.0390), ring(0.150, 0.0445, 0.0420), ring(0.200, 0.0480, 0.0460), ring(0.270, 0.0540, 0.0530), ring(0.340, 0.0580, 0.0580)], cloth, end=lambda t: ("dark", 1.0))
    m.bake()
    return m
