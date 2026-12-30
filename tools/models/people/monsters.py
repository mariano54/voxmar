"""What walks at night in a person's shape: the shambler, grown together out of roots, rags
and moss round a dead man's bones; and the hollow warden, a suit of old iron with nothing in
it but a light. Each is one piece over the people's skeleton, in place of a body."""

import numpy as np

from kit.skin import TEXELS, clumps, hashed
from kit.xf import V, rx, ry, rz

from .armour import _pauldrons, _rimmed, metal, rivets
from .body import SKULL, head_ring
from .clothes import HEAD, cloth, dark
from .frame import ANKLE, BALL, ELBOW, KNEE, SHOULDER, TRUNK, WRIST, between
from .shape import arm, box, hang, leg, plate, sheet, skirt, trunk

AT = lambda x, y, z: SKULL + V(x, y, z)


# --- What they are painted as -------------------------------------------------------------

def bark(b, m):
    """Roots twisted together, running down: ridges in the light, clefts between."""
    twist = np.floor(b.u + 0.35 * b.v + 1.4 * clumps(b.p, 5, 201))
    r = b.rnd(202, twist, np.floor(b.v / 5))
    k = twist % 3
    b.put(m, "trousers", 1.0 + np.where(k == 0, -0.34, np.where(k == 1, 0.14, 0.0)) + (r - 0.5) * 0.22)


def moss(b, m):
    r = b.rnd(203)
    b.put(m, "shirt", 0.94 + 0.16 * clumps(b.p, 3, 204) + np.where(r > 0.8, 0.26, np.where(r < 0.2, -0.24, 0)))


def bone(b, m):
    b.put(m, "bone", 0.92 + 0.12 * clumps(b.p, 4, 205) + 0.06 * b.n[:, 1])


def glow(b, m):
    b.put(m, "glow", 1.0)


def patchy(over, seed, share=0.5, size=4):
    """`over` in ragged patches of it, thickest where it faces up."""
    def paint(b, m):
        over(b, m & (clumps(b.p, size, seed) + 0.6 * b.n[:, 1] > 1.0 - 2 * share))
    return paint


# --- Shapes -------------------------------------------------------------------------------

def _root(m, part, points, radii, weights, sides=5):
    """A root through `points`, its last a tip."""
    rings = []
    for i, (p, r) in enumerate(zip(points, radii)):
        a, b = points[max(i - 1, 0)], points[min(i + 1, len(points) - 1)]
        d = np.array(b, float) - np.array(a, float)
        d /= max(np.linalg.norm(d), 1e-9)
        side = np.cross(d, V(0.3, 0.2, 1.0))
        side /= np.linalg.norm(side)
        up = np.cross(side, d)
        rings.append(np.array([np.array(p, float) + side * r * np.cos(t) + up * r * np.sin(t) for t in np.arange(sides) * 2 * np.pi / sides]))
    m.ring_loft(part, rings, [weights] * len(rings) if isinstance(weights, dict) else weights)


def _skull(m, part, jaw_drop=0.0, wide=1.0):
    """A dead man's skull: deep sockets, a hole for a nose, teeth, the jaw hung open."""
    levels = [0.050, 0.085, 0.130, 0.175, 0.225, 0.270, 0.305, 0.322]
    rings = []
    for y in levels:
        r = head_ring(y, -0.010) - SKULL
        r[:, 0] *= wide * (0.84 if y < 0.12 else 1.0)
        if y in (0.130, 0.175):
            # The sockets: the front of the face drawn in either side of the nose.
            for i in (1, 9):
                r[i][2] += 0.045
        rings.append(r + SKULL)
    m.ring_loft(part, rings, [HEAD] * len(rings))
    for s in (-1, 1):
        c = [AT(s * 0.040, 0.178, -0.120), AT(s * 0.106, 0.172, -0.108), AT(s * 0.100, 0.130, -0.110), AT(s * 0.044, 0.126, -0.122)]
        plate(m, "socket", c, 0.006, HEAD)
        e = AT(s * 0.070, 0.152, -0.124)
        plate(m, "eye", [e + V(-0.018, 0.016, 0), e + V(0.018, 0.016, 0), e + V(0.018, -0.016, 0), e + V(-0.018, -0.016, 0)], 0.010, HEAD)
        # Brow and cheekbone stand out over the hollow.
        box(m, part + "_brow", AT(s * 0.072, 0.204, -0.136), V(0.050, 0.014, 0.020), HEAD, rz(s * -10))
        box(m, part + "_cheek", AT(s * 0.088, 0.102, -0.128), V(0.034, 0.014, 0.022), HEAD, rz(s * 14))
    jaw = {"mouth": 1.0}
    ring = lambda y, w, f, b: np.array([AT(x, y - jaw_drop, z) for x, z in ((w * 0.7, -f), (w, -f * 0.4), (w, b), (-w, b), (-w, -f * 0.4), (-w * 0.7, -f))])
    m.ring_loft(part + "_jaw", [ring(-0.030, 0.050, 0.118, 0.0), ring(0.012, 0.074, 0.136, 0.02), ring(0.030, 0.078, 0.136, 0.03)], [HEAD] * 3)
    for i in range(6):
        x = (i - 2.5) * 0.020
        box(m, "tooth", AT(x, 0.046, -0.134), V(0.007, 0.013 + 0.004 * (i % 2), 0.007), HEAD, taper=1.2)
        if i % 5 != 2:
            box(m, "tooth", AT(x, 0.034 - jaw_drop, -0.128), V(0.007, 0.010, 0.007), HEAD, taper=0.8)


def _claw_hand(m, part, long=1.0):
    """A hand of twigs: a knot, three long fingers and a thumb."""
    w, f = {"hand_r": 1}, {"fingers_r": 1}
    x = WRIST[0]
    box(m, part, V(x + 0.004, 0.800, -0.002), V(0.026, 0.050, 0.046), w, taper=0.8)
    for z, l in ((-0.040, 0.95), (0.0, 1.1), (0.038, 0.9)):
        _root(m, part, [V(x + 0.006, 0.765, z), V(x + 0.016, 0.700, z * 1.2), V(x + 0.004, 0.700 - 0.095 * l * long, z * 1.3)], [0.017, 0.014, 0.003], [{"hand_r": 0.5, "fingers_r": 0.5}, f, f], 4)
    _root(m, part, [V(x - 0.008, 0.815, -0.045), V(x - 0.020, 0.765, -0.088), V(x - 0.024, 0.715, -0.098)], [0.017, 0.014, 0.003], w, 4)


def shambler(m):
    m.begin("shambler")
    thin = lambda y: -0.028 if y < 1.12 else -0.012
    trunk(m, "torso", [0.80, 0.87, 0.96, 1.04, 1.13, 1.22, 1.31, 1.365, 1.40], thin, caps=(True, True))
    # Ribs of root round the chest, broken on one side.
    for i, y in enumerate((1.115, 1.165, 1.215, 1.265)):
        w, f, b = between(TRUNK, y)
        for s in (-1, 1):
            if s > 0 and i == 1:
                continue
            pts = [V(s * 0.012, y + 0.022, -(f + 0.006)), V(s * w * 0.62, y + 0.012, -(f + 0.012)), V(s * (w + 0.012), y + 0.012, -f * 0.25), V(s * (w + 0.004), y + 0.030, b * 0.55), V(s * 0.03, y + 0.05, b + 0.004)]
            _root(m, "rib", pts, [0.014, 0.018, 0.018, 0.016, 0.008], {"chest": 0.8, "spine2": 0.2}, 4)
    _root(m, "rib", [V(0, 1.02, 0.085), V(0, 1.18, 0.105), V(0, 1.32, 0.118), V(0, 1.45, 0.055)], [0.018, 0.024, 0.026, 0.016], {"chest": 1}, 5)
    _root(m, "neck", [V(0, 1.34, 0.012), V(0.004, 1.42, 0.010), V(0, 1.52, 0.004)], [0.060, 0.042, 0.050], [{"chest": 1}, {"neck": 1}, HEAD], 6)
    m.both(lambda: _limbs(m))
    # Its right arm grew longer; its left has a stump of branch at the elbow.
    _root(m, "branch", [ELBOW * V(-1, 1, 1), V(-0.330, 1.130, 0.090), V(-0.350, 1.215, 0.150)], [0.026, 0.017, 0.003], {"arm_l": 0.5, "fore_l": 0.5}, 4)
    for p, q, w in (((0.215, 1.375, 0.03), (0.285, 1.500, 0.075), "clav_r"), ((0.180, 1.380, 0.07), (0.175, 1.505, 0.140), "clav_r"), ((-0.200, 1.375, 0.05), (-0.285, 1.465, 0.115), "clav_l")):
        mid = (np.array(p) + np.array(q)) / 2 + V(0.02, 0.0, 0.02)
        _root(m, "branch", [V(*p), mid, V(*q)], [0.022, 0.014, 0.003], {w: 1}, 4)
    _skull(m, "skull", 0.030)
    for a, b, c in (((-0.07, 0.29, 0.02), (-0.12, 0.37, 0.05), (-0.10, 0.455, 0.10)), ((0.08, 0.28, 0.05), (0.15, 0.335, 0.09), (0.165, 0.42, 0.07)), ((0.0, 0.31, 0.06), (0.03, 0.375, 0.13), (-0.01, 0.42, 0.20)), ((0.14, 0.16, 0.03), (0.195, 0.14, 0.05), (0.225, 0.085, 0.05))):
        _root(m, "crown", [AT(*a), AT(*b), AT(*c)], [0.024, 0.015, 0.003], HEAD, 4)
    # Rags: what is left of a shirt over one shoulder, and of its breeches.
    skirt(m, "rags", 1.00, 0.640, 0.045, -0.010, rows=2, jag=0.050, sides=14)
    grid = []
    for y, w0, w1 in ((1.400, -0.205, 0.010), (1.300, -0.215, 0.060), (1.180, -0.200, 0.075), (1.060, -0.170, 0.045)):
        tw, f, b = between(TRUNK, y)
        row = []
        for k in np.linspace(0, 1, 5):
            x = w0 + (w1 - w0) * k
            z = -(f + 0.022) * (1 - 0.45 * max(abs(x) / max(tw, 1e-3) - 0.55, 0))
            row.append(V(x, y + (0.035 * (1 if int(k * 4) % 2 else -1) if y < 1.1 else 0), z))
        grid.append(row[::-1])
    sheet(m, "sash", grid, lambda p: {"chest": 1.0} if p[1] > 1.15 else {"spine2": 0.6, "spine1": 0.4}, 0.008)
    # Moss in clumps on the shoulders and the back.
    for x, y, z, r in ((-0.190, 1.395, 0.015, 0.085), (-0.115, 1.400, 0.090, 0.075), (0.160, 1.375, 0.075, 0.062), (-0.235, 1.335, 0.060, 0.060)):
        rings = [np.array([V(x + r * k * np.cos(a), y + h * r, z + r * k * np.sin(a)) for a in np.arange(7) * 2 * np.pi / 7]) for h, k in ((-0.35, 0.9), (0.10, 1.0), (0.48, 0.55))]
        m.ring_loft("moss", rings, [{"chest": 0.7, ("clav_l" if x < 0 else "clav_r"): 0.3}] * 3)
    m.stuff("", bark)
    m.stuff("torso", dark(-0.24))
    m.stuff("rib", bone)
    m.stuff("skull", bone)
    m.stuff("skull", lambda b, k: b.light(k & (np.abs(b.x) < 0.012) & (b.n[:, 2] < -0.3) & (b.y < SKULL[1] + 0.125) & (b.y > SKULL[1] + 0.075), -0.55))
    m.stuff("skull", patchy(moss, 211, 0.34, 3))
    m.stuff("tooth", lambda b, k: b.put(k, "tooth", 0.86))
    m.stuff("socket", lambda b, k: b.put(k, "dark", 0.7))
    m.stuff("eye", glow)
    m.stuff("rags", cloth("leather", 206))
    m.stuff("sash", cloth("leather", 207))
    m.stuff("rags_in", dark())
    for part in ("rags", "sash"):
        m.stuff(part, patchy(moss, 212, 0.22, 3))
    m.stuff("moss", moss)
    m.stuff("limb", patchy(moss, 213, 0.20, 4))


def _limbs(m):
    thin = lambda s: -0.018 if s % 1 < 0.15 or s % 1 > 0.85 else -0.024
    arm(m, "limb_arm_r", [-0.24, -0.12, 0.08, 0.45, 0.86, 1.0], lambda s: -0.014)
    arm(m, "limb_fore_r", [0.88, 1.0, 1.22, 1.62, 1.98], lambda s: -0.012 + 0.006 * (s > 1.8))
    _claw_hand(m, "limb_hand_r", 1.25)
    # A root wound round the arm and one round the shin.
    _root(m, "limb_wind_r", [SHOULDER + V(0.02, -0.03, -0.075), SHOULDER + V(0.075, -0.12, 0.02), ELBOW + V(0.0, 0.03, 0.058), ELBOW + V(-0.045, -0.06, -0.02), WRIST + V(0.03, 0.06, -0.045)], [0.012, 0.016, 0.016, 0.014, 0.006], [{"arm_r": 1}, {"arm_r": 1}, {"arm_r": 0.5, "fore_r": 0.5}, {"fore_r": 1}, {"fore_r": 1}], 4)
    leg(m, "limb_thigh_r", [0.0, 0.20, 0.60, 0.90, 1.0], lambda s: -0.022, caps=(True, False))
    leg(m, "limb_shin_r", [0.92, 1.0, 1.14, 1.40, 1.72, 1.98], lambda s: -0.014 + 0.010 * (0.95 < s < 1.05))
    _root(m, "limb_wind_r", [KNEE + V(0.05, 0.02, -0.05), KNEE + V(-0.02, -0.10, -0.062), KNEE + V(-0.055, -0.20, 0.02), ANKLE + V(0.02, 0.05, 0.055)], [0.012, 0.016, 0.015, 0.006], {"shin_r": 1}, 4)
    # Feet of spread roots.
    f, t = {"foot_r": 1}, {"toe_r": 1}
    box(m, "limb_foot_r", V(ANKLE[0], 0.055, 0.010), V(0.044, 0.052, 0.062), f, taper=0.7)
    for x, z in ((-0.052, -0.165), (0.004, -0.200), (0.058, -0.155)):
        _root(m, "limb_foot_r", [V(ANKLE[0], 0.050, -0.030), V(BALL[0] + x * 0.7, 0.036, -0.095), V(BALL[0] + x, 0.010, z)], [0.034, 0.024, 0.005], [f, {"foot_r": 0.4, "toe_r": 0.6}, t], 4)
    _root(m, "limb_foot_r", [V(ANKLE[0], 0.050, 0.030), V(ANKLE[0] + 0.01, 0.026, 0.090), V(ANKLE[0], 0.006, 0.125)], [0.032, 0.020, 0.004], f, 4)


# --- The hollow warden --------------------------------------------------------------------

def warden(m):
    """Plate gone dull and split, a great helm with a light behind its bars, a rag of a
    cloak, and one gauntlet grown over a club of its own iron."""
    m.begin("warden")
    trunk(m, "gorget", [1.325, 1.37, 1.425, 1.470], lambda y: 0.052 if y < 1.40 else 0.040)
    trunk(m, "plate", [1.035, 1.10, 1.20, 1.28, 1.350], lambda y: 0.050 if y > 1.1 else 0.034)
    trunk(m, "hips", [0.80, 0.90, 1.00, 1.045], lambda y: 0.016, caps=(True, False))
    skirt(m, "fauld", 1.045, 0.690, 0.085, 0.036, rows=3, square=0.5, jag=0.026)
    # A split down the breast, the light showing through it.
    f = between(TRUNK, 1.2)[1]
    plate(m, "glow", [V(0.034, 1.300, -(f + 0.040)), V(0.060, 1.265, -(f + 0.044)), V(-0.022, 1.120, -(f + 0.040)), V(-0.040, 1.135, -(f + 0.036))], 0.012, {"chest": 1})
    plate(m, "glow", [V(0.012, 1.215, -(f + 0.044)), V(0.020, 1.198, -(f + 0.044)), V(-0.075, 1.205, -(f + 0.040)), V(-0.074, 1.218, -(f + 0.040))], 0.010, {"chest": 1})
    m.both(lambda: _iron_limbs(m))
    _pauldrons(m, 0.062, 2)
    # One shoulder carries a horn of broken plate, the other's is gone.
    for x, y, z, tip in ((0.215, 1.430, 0.02, (0.330, 1.600, 0.04)), (0.180, 1.435, 0.075, (0.235, 1.585, 0.135)), (0.255, 1.405, -0.035, (0.375, 1.500, -0.060))):
        m.tuft(m.name("spike"), [V(x - 0.030, y, z - 0.03), V(x + 0.030, y - 0.02, z - 0.03), V(x + 0.030, y - 0.02, z + 0.03), V(x - 0.030, y, z + 0.03)], V(*tip), {"arm_r": 0.6, "clav_r": 0.4})
    # The helm: a bucket with a slit and bars, light behind them.
    ring = lambda y, w, fr, bk: np.array([AT(x, y, z) for x, z in ((w * 0.45, -fr), (w, -fr * 0.55), (w, bk * 0.5), (w * 0.55, bk), (-w * 0.55, bk), (-w, bk * 0.5), (-w, -fr * 0.55), (-w * 0.45, -fr))])
    m.ring_loft("helm", [ring(-0.040, 0.150, 0.172, 0.135), ring(0.055, 0.176, 0.198, 0.168), ring(0.128, 0.182, 0.200, 0.178)], [HEAD] * 3, (True, False))
    m.ring_loft("helm", [ring(0.186, 0.184, 0.200, 0.182), ring(0.262, 0.180, 0.188, 0.180), ring(0.335, 0.140, 0.140, 0.142), ring(0.362, 0.060, 0.060, 0.062)], [HEAD] * 4, (False, True))
    m.ring_loft("glow", [ring(0.110, 0.158, 0.176, 0.150), ring(0.200, 0.160, 0.176, 0.152)], [HEAD] * 2, (False, False))
    for x in (-0.135, -0.068, 0.0, 0.068, 0.135):
        z = -0.200 if abs(x) < 0.08 else -0.150
        box(m, "bar", AT(x, 0.157, z), V(0.012, 0.040, 0.010), HEAD)
    box(m, "bar", AT(0, 0.155, 0.168), V(0.120, 0.040, 0.016), HEAD)
    for s in (-1, 1):
        box(m, "bar", AT(s * 0.174, 0.155, 0.060), V(0.012, 0.040, 0.085), HEAD)
        # Horns, one broken short.
        tip = (s * 0.300, 0.455, 0.030) if s > 0 else (s * 0.245, 0.330, 0.02)
        base = AT(s * 0.165, 0.255, 0.010)
        m.tuft(m.name("horn"), [base + V(0, 0.040, -0.034), base + V(0, 0.040, 0.034), base + V(0, -0.035, 0.034), base + V(0, -0.035, -0.034)], AT(*tip), HEAD)
    box(m, "comb", AT(0, 0.350, 0.010), V(0.012, 0.030, 0.150), HEAD, taper=0.7)
    # What is left of its cloak.
    rows_ = []
    for y, w, bk, bones, tear in ((1.400, 0.155, 0.150, {"chest": 1}, 0), (1.280, 0.215, 0.200, {"chest": 0.7, "cape1": 0.3}, 0), (1.02, 0.205, 0.225, {"cape1": 0.6, "cape2": 0.4}, 0), (0.74, 0.200, 0.245, {"cape2": 0.6, "cape3": 0.4}, 0), (0.46, 0.180, 0.262, {"cape3": 1}, 0.075)):
        rows_.append(([V(w * k, y + tear * (1 if i % 2 else -1), bk - 0.035 * abs(k)) for i, k in enumerate((-1, -0.6, -0.2, 0.2, 0.6, 1))], bones))
    sheet(m, "cloak", [r for r, _ in rows_], [[b] * 6 for _, b in rows_], 0.010)
    old = _old_iron
    m.stuff("", old)
    m.stuff("hips", cloth("leather", 221))
    m.stuff("limb_cloth", cloth("leather", 222))
    m.stuff("cloak", cloth("trim", 223))
    m.stuff("cloak", lambda b, k: b.light(k & (np.floor(b.x * TEXELS / 2) % 3 == 0), -0.16))
    m.stuff("cloak_in", dark(-0.25))
    m.stuff("fauld_in", dark(-0.5))
    m.stuff("fauld", lambda b, k: b.light(k & (np.floor(b.y * TEXELS) % 4 == 0), -0.32))
    m.stuff("plate", rivets(1.325, 4))
    m.stuff("helm", rivets(SKULL[1] + 0.215, 3))
    for part in ("pauldron", "limb_greave", "limb_knee", "limb_cuff", "gorget"):
        m.stuff(part, _rimmed(0))
    m.stuff("horn", bone)
    m.stuff("spike", lambda b, k: b.light(k, 0.12))
    m.stuff("glow", glow)
    # Light spills on the iron round the split and the slit.
    m.stuff("helm", lambda b, k: b.put(k & (b.z < -0.05) & (np.abs(b.y - SKULL[1] - 0.157) < 0.040), "glow", 0.52))


def _old_iron(b, m):
    """Iron left out in the rain: dull, streaked down with rust from every seam."""
    b.plate(m, "metal", 230)
    b.light(m, -0.10)
    streak = b.rnd(231, b.u, np.floor(b.v / 7)) + 0.5 * clumps(b.p, 4, 232)
    b.put(m & (streak > 0.94), "rust", 1.0 + 0.2 * (b.rnd(233) - 0.5))
    b.light(m & (b.rnd(234) > 0.97), 0.25)


def _iron_limbs(m):
    arm(m, "limb_cloth_arm_r", [-0.20, 0.08, 0.45, 0.86, 1.0, 1.22, 1.62, 1.88], 0.006)
    arm(m, "limb_couter_r", [0.84, 0.94, 1.06, 1.16], lambda s: 0.046 if 0.9 < s < 1.1 else 0.022)
    arm(m, "limb_cuff_r", [1.26, 1.40, 1.66, 1.92], lambda s: 0.056 - 0.030 * (s - 1.26))
    w = {"hand_r": 1}
    x = WRIST[0]
    box(m, "limb_fist_r", V(x + 0.006, 0.800, -0.004), V(0.044, 0.056, 0.066), w, taper=0.9)
    box(m, "limb_knuckle_r", V(x + 0.010, 0.722, -0.004), V(0.042, 0.038, 0.064), {"fingers_r": 0.8, "hand_r": 0.2}, taper=1.1)
    for z in (-0.045, 0.0, 0.042):
        m.tuft(m.name("spike_r"), [V(x + 0.045, 0.752, z - 0.016), V(x + 0.045, 0.752, z + 0.016), V(x + 0.045, 0.718, z + 0.016), V(x + 0.045, 0.718, z - 0.016)], V(x + 0.092, 0.722, z), {"fingers_r": 1})
    leg(m, "limb_cloth_leg_r", [0.0, 0.20, 0.60, 0.92, 1.0, 1.14, 1.40, 1.72, 1.96], 0.010)
    leg(m, "limb_cuisse_r", [0.25, 0.45, 0.66, 0.84], lambda s: 0.038)
    leg(m, "limb_knee_r", [0.82, 0.93, 1.03, 1.14], lambda s: 0.066 if 0.9 < s < 1.1 else 0.040)
    leg(m, "limb_greave_r", [1.10, 1.20, 1.45, 1.74, 1.94], lambda s: 0.040 if s < 1.8 else 0.052)
    from .body import foot
    from .clothes import sole

    foot(m, 0.030, "limb_boot_r", top=0.122)
    sole(m, 0.0)


def make(m):
    shambler(m)
    warden(m)
