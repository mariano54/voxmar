"""The body itself: trunk, neck, limbs, hands and feet, and the head with its face. The face
is flat enough in front to be drawn on: brows, eyes, a mouth and lids are pieces of their
own, so it can look about, blink and speak."""

import numpy as np

from kit.xf import V, rx, ry, rz

from .frame import ANKLE, BALL, GRIP, HIP, KNUCKLE, SKULL, TIP, TOE, WRIST
from .shape import arm, leg, trunk

# The head by its levels above the skull's foot: height, then half its outline from the
# middle of the face round to the back of the head (x, z).
HEAD = [
    (-0.036, [(0.0, -0.126), (0.058, -0.121), (0.074, -0.066), (0.062, -0.010), (0.034, 0.030), (0.0, 0.036)]),
    (0.000, [(0.0, -0.151), (0.084, -0.145), (0.116, -0.082), (0.114, 0.000), (0.070, 0.066), (0.0, 0.074)]),
    (0.050, [(0.0, -0.153), (0.104, -0.147), (0.141, -0.088), (0.142, 0.010), (0.096, 0.098), (0.0, 0.112)]),
    (0.100, [(0.0, -0.154), (0.118, -0.147), (0.151, -0.088), (0.153, 0.020), (0.110, 0.128), (0.0, 0.142)]),
    (0.150, [(0.0, -0.152), (0.126, -0.143), (0.154, -0.084), (0.157, 0.022), (0.116, 0.142), (0.0, 0.158)]),
    (0.205, [(0.0, -0.156), (0.126, -0.146), (0.153, -0.086), (0.158, 0.022), (0.118, 0.146), (0.0, 0.162)]),
    (0.262, [(0.0, -0.146), (0.112, -0.136), (0.142, -0.080), (0.147, 0.024), (0.110, 0.134), (0.0, 0.148)]),
    (0.302, [(0.0, -0.106), (0.076, -0.100), (0.106, -0.058), (0.109, 0.024), (0.080, 0.100), (0.0, 0.110)]),
    (0.322, [(0.0, -0.040), (0.026, -0.038), (0.042, -0.018), (0.044, 0.018), (0.032, 0.046), (0.0, 0.050)]),
]


def head_ring(y, out=0.0):
    """The head's outline at `y` above the skull's foot, `out` from it, all the way round."""
    keys = [h[0] for h in HEAD]
    half = [(float(np.interp(y, keys, [h[1][i][0] for h in HEAD])), float(np.interp(y, keys, [h[1][i][1] for h in HEAD]))) for i in range(6)]
    mid = (half[0][1] + half[-1][1]) / 2
    pts = []
    for x, z in half:
        d = np.array([x, z - mid])
        n = np.linalg.norm(d)
        k = (n + out) / max(n, 1e-6)
        pts.append((x * k, mid + (z - mid) * k))
    ring = pts + [(-x, z) for x, z in pts[-2:0:-1]]
    return np.array([SKULL + V(x, y, z) for x, z in ring])


# Where the face's pixels sit: the grid's columns and rows of 1/32 block.
PX = 1 / 32
EYE_Y = 0.160  # The middle of the eyes, above the skull's foot.


def body(m):
    m.begin("body")
    trunk(m, "torso", [0.80, 0.87, 0.96, 1.04, 1.13, 1.22, 1.31, 1.365, 1.40], caps=(True, True))
    neck = []
    for y, w, f, b in ((1.350, 0.082, 0.060, 0.086), (1.400, 0.068, 0.058, 0.072), (1.450, 0.064, 0.064, 0.066), (1.500, 0.062, 0.070, 0.062)):
        neck.append(np.array([V(x, y, z + 0.012) for x, z in ((w * 0.5, -f), (w, -f * 0.45), (w, b * 0.45), (w * 0.5, b), (-w * 0.5, b), (-w, b * 0.45), (-w, -f * 0.45), (-w * 0.5, -f))]))
    m.ring_loft("neck", neck, [{"chest": 1}, {"chest": 0.4, "neck": 0.6}, {"neck": 0.8, "head": 0.2}, {"head": 1}], (False, False))
    m.both(lambda: limbs(m))
    head(m)


def limbs(m):
    arm(m, "arm_r", [-0.24, -0.12, 0.08, 0.45, 0.86, 1.0])
    arm(m, "fore_r", [0.88, 1.0, 1.22, 1.62, 1.98])
    hand(m)
    leg(m, "thigh_r", [0.0, 0.20, 0.60, 0.90, 1.0], caps=(True, False))
    leg(m, "shin_r", [0.92, 1.0, 1.14, 1.40, 1.72, 1.98])
    foot(m)


def hand(m, out=0.0, part="hand_r"):
    """A palm, the four fingers as two blocks that close, and a thumb set forward."""
    w = {"hand_r": 1}
    sec = lambda y, half, f, b, x: np.array([V(x + px, y, z) for px, z in ((-half * 0.7, -f), (half * 0.7, -f), (half, -f * 0.6), (half, b * 0.6), (half * 0.7, b), (-half * 0.7, b), (-half, b * 0.6), (-half, -f * 0.6))])
    x = WRIST[0]
    m.ring_loft(part, [sec(0.865, 0.032 + out, 0.036 + out, 0.036 + out, x - 0.001), sec(0.825, 0.033 + out, 0.050 + out, 0.046 + out, x + 0.002), sec(0.764, 0.031 + out, 0.056 + out, 0.050 + out, x + 0.006)], [w, w, w])
    # Fingers: the first pair and the last, a little shorter.
    for z0, z1, tip in ((-0.058 - out, -0.002, 0.655), (0.002, 0.051 + out, 0.668)):
        rows = [(0.774, 0.029, 0.0), (0.716, 0.026, 0.002), (tip, 0.018, -0.005)]
        rings = [np.array([V(x + 0.007 + dx + sx * (h + out), y, z) for sx, z in ((-1, z0 + (0.004 if i == 2 else 0)), (1, z0 + (0.004 if i == 2 else 0)), (1, z1 - (0.004 if i == 2 else 0)), (-1, z1 - (0.004 if i == 2 else 0)))]) for i, (y, h, dx) in enumerate(rows)]
        m.ring_loft(part.replace("hand", "fingers"), rings, [{"hand_r": 0.5, "fingers_r": 0.5}, {"fingers_r": 1}, {"fingers_r": 1}])
    # The thumb, forward and down, across what the fingers close on.
    a, b, c = V(x - 0.008, 0.826, -0.040 - out), V(x - 0.020, 0.780, -0.078 - out), V(x - 0.028, 0.735, -0.082 - out)
    rings = []
    for p, r in ((a, 0.024 + out), (b, 0.023 + out), (c, 0.015 + out)):
        rings.append(np.array([p + V(sx * r, sz * r * 0.35, sz * r) for sx, sz in ((-1, -1), (1, -1), (1, 1), (-1, 1))]))
    m.ring_loft(part.replace("hand", "thumb"), rings, [w, w, w])


def foot(m, out=0.0, part="foot_r", top=0.105, toe=0.0):
    """A foot (or the shoe on it): a heel, an instep that slopes, and toes that bend."""
    x0, x1 = ANKLE[0], BALL[0]
    s = 0.0 if out else 0.004
    sec = lambda z, h, half, x: np.array([V(x + px, y, z) for px, y in ((-half * 0.72, h), (half * 0.72, h), (half, h * 0.62), (half * 1.02, s), (-half * 1.02, s), (-half, h * 0.62))])
    rings = [
        sec(0.088 + out, top * 0.80, 0.036 + out, x0),
        sec(0.052 + out * 0.5, top + 0.010, 0.045 + out, x0),
        sec(-0.012, top + 0.004, 0.047 + out, x0 + 0.002),
        sec(-0.070, 0.074 + out * 0.8, 0.052 + out, x1),
        sec(-0.128 - out * 0.5, 0.058 + out * 0.8, 0.052 + out, x1 + 0.002),
        sec(-0.168 - out - toe, 0.036 + out * 0.6, 0.036 + out, x1 - 0.002),
    ]
    f, t = {"foot_r": 1}, {"toe_r": 1}
    m.ring_loft(part, rings, [f, f, f, {"foot_r": 0.5, "toe_r": 0.5}, t, t])


def head(m):
    at = lambda x, y, z: SKULL + V(x, y, z)
    w = {"head": 1}
    m.ring_loft("head", [head_ring(h[0]) for h in HEAD], [w] * len(HEAD))
    # The nose: a wedge from between the brows to its tip.
    r, l, t, b = at(0.017, 0.178, -0.150), at(-0.017, 0.178, -0.150), at(0, 0.096, -0.194), at(0, 0.082, -0.150)
    wr, wl = at(0.030, 0.090, -0.148), at(-0.030, 0.090, -0.148)
    tr, tl = at(0.012, 0.094, -0.190), at(-0.012, 0.094, -0.190)
    ids = [m.vert(p, w) for p in (r, l, tr, tl, wr, wl, b)]
    R, L, TR, TL, WR, WL, B = ids
    first = len(m.faces)
    nose = m.name("nose")
    for f in ((L, R, TR), (L, TR, TL), (R, WR, TR), (L, TL, WL), (TL, TR, B), (TR, WR, B), (WL, TL, B)):
        m.tri(*f, nose, "z-" if f[0] == L and f[1] in (R, TR) else None)
    _out(m, first, at(0, 0.12, -0.12))
    # Ears, each a wedge standing off the side of the head, its hollow painted.
    for s, side in ((-1, "l"), (1, "r")):
        e = lambda a, b_, c: at(s * (0.150 + a), b_, 0.016 + c)
        pts = [e(0, 0.182, -0.018), e(0.004, 0.100, -0.012), e(0.0, 0.180, 0.034), e(0, 0.112, 0.022), e(0.030, 0.192, 0.012), e(0.018, 0.108, 0.006), e(0.034, 0.170, 0.030)]
        A, B_, C, D, T, U, K = [m.vert(p, w) for p in pts]
        first = len(m.faces)
        for f in ((A, T, U), (A, U, B_), (T, K, U), (K, D, U), (K, C, D), (A, C, T), (T, C, K), (B_, U, D)):
            m.tri(*f, m.name(f"ear_{side}"))
        _out(m, first, at(s * 0.146, 0.145, 0.018))
    face(m)


def _out(m, first, inside):
    for i in range(first, len(m.faces)):
        (a, b, c), p, ax = m.faces[i]
        A, B, C = m.verts[a], m.verts[b], m.verts[c]
        if np.dot(np.cross(B - A, C - A), (A + B + C) / 3 - inside) < 0:
            m.faces[i] = ((a, c, b), p, ax)


def on_face(x, y, out):
    """A point on the front of the face `x` across and `y` up, `out` from it: the face's
    front is two flats that meet at its middle."""
    keys = [h[0] for h in HEAD]
    z0 = np.interp(y, keys, [h[1][0][1] for h in HEAD])
    x1, z1 = np.interp(y, keys, [h[1][1][0] for h in HEAD]), np.interp(y, keys, [h[1][1][1] for h in HEAD])
    x2, z2 = np.interp(y, keys, [h[1][2][0] for h in HEAD]), np.interp(y, keys, [h[1][2][1] for h in HEAD])
    a = abs(x)
    z = z0 + (z1 - z0) * min(a / x1, 1) if a <= x1 else z1 + (z2 - z1) * (a - x1) / (x2 - x1)
    return SKULL + V(x, y, z - out)


def faces(m):
    """Other faces, each laid over the plain one: fine brows, lashes and a fuller mouth; heavy
    brows over a broad nose; a long nose under brows that slope."""
    bones = [{"brows": 1}] * 2
    def brow(part, s, x0, x1, y0, y1, tilt=0.0, out=0.012):
        side = "r" if s > 0 else "l"
        at = lambda x, y, o: on_face(s * x, EYE_Y + PX * (y + tilt * (x - x0) / (x1 - x0)), o)
        ring = lambda o: np.array([at(x1, y1, o), at(x0, y1, o), at(x0, y0, o), at(x1, y0, o)])
        m.ring_loft(f"{part}_{side}", [ring(-0.004), ring(out)], bones)
    w = {"head": 1}
    m.begin("face_fine", ["body/brow"])
    for s in (-1, 1):
        brow("brow", s, 0.040, 0.118, 1.95, 2.30, 0.18, 0.010)
        # Lashes, past the eye's outer corner and along its top.
        side = "r" if s > 0 else "l"
        a, b = 0.030, 0.030 + 3 * PX
        c = [on_face(s * b, EYE_Y + PX * 1.20, 0.0085), on_face(s * a, EYE_Y + PX * 1.14, 0.0085), on_face(s * a, EYE_Y + PX * 0.90, 0.0085), on_face(s * b, EYE_Y + PX * 0.78, 0.0085)]
        m.decal(m.name(f"lash_{side}"), c if s > 0 else [c[1], c[0], c[3], c[2]], 4, 1, "head")
    c = [on_face(x, y, 0.004) for x, y in ((1.6 * PX, 0.062), (-1.6 * PX, 0.062), (-1.6 * PX, 0.030), (1.6 * PX, 0.030))]
    m.decal(m.name("mouth_lips"), c, 4, 2, "head")
    m.begin("face_heavy", ["body/brow", "body/nose"])
    for s in (-1, 1):
        brow("brow", s, 0.020, 0.130, 1.30, 2.50, 0.10, 0.022)
    _nose(m, 0.024, 0.040, 0.014, 0.196)
    m.begin("face_long", ["body/brow", "body/nose"])
    for s in (-1, 1):
        brow("brow", s, 0.030, 0.126, 1.75, 2.45, -0.75, 0.014)
    _nose(m, 0.015, 0.024, 0.011, 0.210, 0.072)


def _nose(m, bridge, wing, tip, out, low=0.086):
    at = lambda x, y, z: SKULL + V(x, y, z)
    w = {"head": 1}
    pts = [at(bridge, 0.182, -0.150), at(-bridge, 0.182, -0.150), at(tip, low + 0.008, -out), at(-tip, low + 0.008, -out), at(wing, low + 0.004, -0.148), at(-wing, low + 0.004, -0.148), at(0, low - 0.004, -0.150)]
    R, L, TR, TL, WR, WL, B = [m.vert(p, w) for p in pts]
    first = len(m.faces)
    for f in ((L, R, TR), (L, TR, TL), (R, WR, TR), (L, TL, WL), (TL, TR, B), (TR, WR, B), (WL, TL, B)):
        m.tri(*f, m.name("nose"), "z-" if f in ((L, R, TR), (L, TR, TL)) else None)
    _out(m, first, at(0, 0.12, -0.12))


def face(m):
    """What moves in it. Seen from in front its right side is at the viewer's left, so a
    decal's corners run from +x to -x."""
    def patch(name, x0, x1, y0, y1, out, cols, rows, bone, flat=False):
        """Pixels from (x0, top y1) at the viewer's left to (x1, y0)."""
        c = [on_face(x0, y1, out), on_face(x1, y1, out), on_face(x1, y0, out), on_face(x0, y0, out)]
        if flat:
            z = min(p[2] for p in c)
            for p in c:
                p[2] = z
        m.decal(m.name(name), c, cols, rows, bone)
        return c

    top, low = EYE_Y + PX, EYE_Y - PX
    for s, side in ((1, "r"), (-1, "l")):
        inner, outer = 0.030, 0.030 + 3 * PX
        x0, x1 = (outer, inner) if s > 0 else (-inner, -outer)
        white = patch(f"white_{side}", x0, x1, low, top, 0.003, 3, 2, "head")
        mid = s * (inner + 1.5 * PX)
        patch(f"iris_{side}", mid + 0.5 * PX, mid - 0.5 * PX, low, top, 0.006, 1, 2, "eyes")
        # The upper lid at rest, a little way down over the eye: calm, not startled.
        patch(f"hood_{side}", x0 + 0.003, x1 - 0.003, top - 0.40 * PX, top + 0.003, 0.0083, 3, 1, "head")
        # The lid waits inside the head and comes out as its bone grows.
        lids = np.array([p + V(0, 0, 0) for p in patch(f"lid_{side}", x0 + 0.002, x1 - 0.002, low - 0.002, top + 0.002, 0.008, 3, 2, "lids")])
        o = SKULL + V(0, 0.16, 0.05)
        ids = m.decals[m.name(f"lid_{side}")][0]
        for i, p in zip(ids, lids):
            m.verts[i] = o + (p - o) / 1.10
        # A brow is a little ridge that can rise, fall and tilt.
        bx0, bx1 = (outer + 0.004, inner - 0.002) if s > 0 else (-inner + 0.002, -outer - 0.004)
        y = EYE_Y + PX * 1.66
        ring = lambda out, h0, h1: [on_face(bx0, y + h1, out), on_face(bx1, y + h1, out), on_face(bx1, y + h0, out), on_face(bx0, y + h0, out)]
        a, b = ring(-0.004, -PX * 0.30, PX * 0.55), ring(0.014, -PX * 0.30, PX * 0.42)
        m.ring_loft(f"brow_{side}", [np.array(a), np.array(b)], [{"brows": 1}, {"brows": 1}], axis=None)
    # The open mouth, inside the head till it speaks.
    y = 0.045
    c = patch("mouth", 1.5 * PX, -1.5 * PX, y - PX, y + PX * 0.5, 0.004, 3, 2, "mouth", flat=True)
    o = SKULL + V(0, 0.045, 0.02)
    for i, p in zip(m.decals[m.name("mouth")][0], c):
        m.verts[i] = o + (p - o) / 1.10
