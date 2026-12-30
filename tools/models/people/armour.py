"""What is worn to fight in: a piece for every slot of every set (hide, copper plate, bronze
scale, mail) and the shields. The metal is the piece's own dye, so one shape serves another
metal; its cloth and straps are the dyes `trim` and `leather`."""

import numpy as np

from kit.skin import TEXELS, hashed
from kit.xf import V, rz

from .body import SKULL, foot, hand, head_ring
from .clothes import HEAD, _front, _hat, _round, belt, cloth, cowl, dark, hem, hooded, leather, pleats, sole
from .frame import TRUNK, between
from .shape import arm, box, hang, leg, oval, plate, sheet, skirt, trunk, trunk_weights

TOPS = ["tunic/", "shirt/", "body/torso", "body/arm"]
AT = lambda x, y, z: SKULL + V(x, y, z)


def metal(seed=0):
    return lambda b, m: b.plate(m, "metal", seed)


def mail(seed=0):
    return lambda b, m: b.rings(m, seed)


def rows(every, at=0, by=-0.30, lit=0.14):
    """Lames: a dark line every so many rows, the row over it catching the light."""
    def paint(b, m):
        k = (np.floor(b.y * TEXELS) - at) % every
        b.light(m & (k == 0), by)
        b.light(m & (k == 1), lit)
    return paint


def rivets(y, every=3):
    """A row of rivets at the height `y`."""
    def paint(b, m):
        b.put(m & (np.floor(b.y * TEXELS) == np.floor(y * TEXELS)) & (b.u % every == 0), "rivet", 1.22)
    return paint


def stitches(seed=0, every=9):
    """Hide sewn from pieces: seams of pale thongs."""
    def paint(b, m):
        off = np.floor(hashed(np.floor(b.v / 11), np.full(len(b.v), seed)) * every)
        seam = (b.u + off) % every == 0
        b.light(m & seam, -0.24)
        b.put(m & ((b.u + off) % every <= 1) & (b.v % 3 == 0) & (np.floor(b.v / 11) % 2 == 0), "stitch", 0.95)
    return paint


def fur(b, m):
    r = b.rnd(77, b.u, np.floor(b.v / 2))
    b.put(m, "stitch", 0.92 + (r - 0.5) * 0.5)


# --- Hide ---------------------------------------------------------------------------------

def hide_head(m):
    m.begin("hide_head", ["*/top", "*/low", "body/ear"])
    hooded(m)
    ragged_cape(m)
    m.stuff("", leather("leather", 60))
    m.stuff("", stitches(3))
    m.stuff("hood", lambda b, k: b.put(k & (b.z < -0.150), "stitch", 0.86))
    m.stuff("hood_in", dark(-0.40))
    m.stuff("cape", lambda b, k: b.light(k & (b.y < 1.27), 0.10))


def ragged_cape(m, part="cape", low=1.225, tear=0.045):
    """A cape over the shoulders with a torn edge."""
    out = []
    for i, (y, w, f, bk) in enumerate(((1.450, 0.105, 0.102, 0.108), (1.395, 0.150, 0.115, 0.130), (1.350, 0.240, 0.135, 0.158), (low, 0.300, 0.165, 0.182))):
        ring = []
        for j in range(16):
            a = 2 * np.pi * (j + 0.5) / 16
            c, s = np.cos(a), np.sin(a)
            x, z = np.sign(c) * abs(c) ** 0.7 * w, -np.sign(s) * abs(s) ** 0.8 * (f if s > 0 else bk)
            ring.append(V(x, y + (tear * (1 if j % 2 else -1) if i == 3 else 0), z))
        out.append(np.array(ring))
    w = [[({"chest": 1.0} if abs(p[0]) < 0.17 else {"chest": 0.55, ("arm_r" if p[0] > 0 else "arm_l"): 0.45}) for p in r] for r in out]
    m.ring_loft(part, out, w, (False, False))


def hide_body(m):
    # Its sleeves are short: the arm shows below them.
    m.begin("hide_body", [*(p for p in TOPS if p != "body/arm"), "trousers/hips"])
    trunk(m, "trunk", [0.98, 1.04, 1.13, 1.22, 1.31, 1.362, 1.394], lambda y: 0.024 if y < 1.35 else 0.014)
    skirt(m, "skirt", 1.03, 0.700, 0.060, 0.026, rows=2, jag=0.045)
    m.both(lambda: arm(m, "sleeve_r", [-0.24, -0.12, 0.08, 0.45, 0.70], lambda s: 0.024 + 0.012 * (s > 0.6)))
    # A thong from shoulder to hip and one round the waist, knotted.
    trunk(m, "tie", [1.012, 1.036, 1.060], lambda y: 0.044 if abs(y - 1.036) < 0.01 else 0.032)
    path = [(0.165, 1.330), (0.09, 1.25), (0.0, 1.17), (-0.09, 1.10), (-0.150, 1.040)]
    grid = []
    for x, y in path:
        w, f, bk = between(TRUNK, y)
        z = -(f + 0.034) * (1.0 if abs(x) < 0.12 else 0.72)
        grid.append([V(x + 0.012, y + 0.016, z), V(x - 0.012, y - 0.016, z)])
    sheet(m, "baldric", grid, lambda p: trunk_weights(p[1]), 0.008)
    m.stuff("", leather("leather", 62))
    m.stuff("", stitches(7))
    m.stuff("skirt", hem("stitch", under=0.700, by=-0.12))
    m.stuff("sleeve", lambda b, k: b.light(k & (b.y < 1.165), 0.12))
    m.stuff("tie", lambda b, k: b.put(k, "rope", np.where((b.u + b.v) % 3 == 0, 0.72, 0.95)))
    m.stuff("baldric", lambda b, k: b.put(k, "rope", np.where((b.u + b.v) % 3 == 0, 0.72, 0.95)))
    m.stuff("skirt_in", dark())


def hide_legs(m):
    m.begin("hide_legs", ["trousers/", "body/thigh", "body/torso", "body/shin"])
    trunk(m, "hips", [0.80, 0.87, 0.96, 1.03], 0.013, caps=(True, False))
    def make():
        leg(m, "leg_r", [0.0, 0.20, 0.60, 0.92, 1.0, 1.14, 1.40, 1.72, 1.96], 0.016)
        for s in (0.52, 0.72, 1.36, 1.56):
            leg(m, "wrap_r", [s, s + 0.045, s + 0.09], lambda t, s=s: 0.032 if abs(t - s - 0.045) < 0.01 else 0.020)
        plate(m, "patch_r", [V(0.070, 0.545, -0.100), V(0.140, 0.545, -0.100), V(0.136, 0.425, -0.106), V(0.074, 0.425, -0.106)][::-1], 0.012, {"thigh_r": 0.5, "shin_r": 0.5}, 0.008)
    m.both(make)
    m.stuff("", leather("leather", 64))
    m.stuff("leg", stitches(11))
    m.stuff("wrap", lambda b, k: b.put(k, "rope", np.where((b.u + b.v) % 3 == 0, 0.66, 0.88)))
    m.stuff("patch", lambda b, k: b.light(k, 0.12))


def hide_hands(m):
    """Strips wound from the knuckles up the forearm."""
    m.begin("hide_hands", ["body/hand", "gloves/"])
    def make():
        hand(m, 0.005, "hand_r")
        arm(m, "wrap_r", [1.36, 1.45, 1.62, 1.80, 1.96], lambda s: 0.026 - 0.012 * (s - 1.4))
    m.both(make)
    m.stuff("", leather("leather", 66))
    m.stuff("wrap", rows(3, 1, -0.26, 0.10))
    m.stuff("wrap", lambda b, k: b.put(k & (b.y > 0.975), "stitch", 0.92))
    m.stuff("fingers", lambda b, k: b.put(k & (b.y < 0.715), "skin", 1.0))
    m.stuff("thumb", lambda b, k: b.put(k & (b.y < 0.760), "skin", 1.0))


def hide_feet(m):
    m.begin("hide_feet", ["boots/", "shoes/", "body/foot"])
    def make():
        leg(m, "shaft_r", [1.52, 1.72, 1.98], 0.020)
        leg(m, "fur_r", [1.42, 1.50, 1.60], lambda s: 0.044 if s < 1.55 else 0.026)
        foot(m, 0.016, "shoe_r", top=0.112)
        sole(m)
    m.both(make)
    m.stuff("", leather("leather", 68))
    m.stuff("shaft", rows(3, 0, -0.22, 0.08))
    m.stuff("fur", fur)
    m.stuff("sole", lambda b, k: b.put(k, "sole"))


# --- Plate (copper) -----------------------------------------------------------------------

def kettle(m, name="kettle"):
    """A riveted skull under a broad sloping brim."""
    m.begin(name, ["*/top", "hair_curly/low", "hair_bun/low_knot"])
    helm = lambda: None
    _hat(m, "brim", [_round(0.250, 0.186, 0.194, 12), _round(0.205, 0.282, 0.290, 12), _round(0.212, 0.288, 0.296, 12), _round(0.268, 0.198, 0.206, 12)], (True, False))
    _hat(m, "skull", [_round(0.258, 0.196, 0.204, 12), _round(0.318, 0.190, 0.198, 12), _round(0.378, 0.142, 0.148, 12), _round(0.410, 0.060, 0.062, 12)])
    ridge(m, 0.040, 0.016, 0.020, 0.285)
    m.stuff("", metal(70))
    m.stuff("brim", lambda b, k: b.light(k & (b.n[:, 1] < -0.2), -0.42))
    m.stuff("brim", lambda b, k: b.light(k & (np.hypot(b.x, b.z) > 0.262), 0.16))
    m.stuff("skull", rivets(SKULL[1] + 0.285))
    m.stuff("skull", lambda b, k: b.light(k & (b.y < SKULL[1] + 0.27), -0.25))
    m.stuff("ridge", lambda b, k: b.light(k, 0.16))


def ridge(m, out, wide, tall=0.014, low=0.275, part="ridge"):
    """A comb over a helmet `out` from the head, from the brow to the nape, `tall` proud."""
    rings = []
    c = AT(0, 0.20, 0.004)
    front, back = head_ring(low, out)[0], head_ring(low - 0.03, out)[5]
    path = [front]
    for y, i in ((0.300, 0), (0.320, 0), (0.3225, None), (0.320, 5), (0.300, 5)):
        path.append(AT(0, 0.322 + out * 0.95, 0.004) if i is None else head_ring(y, out)[i] + V(0, out * (0.55 if y < 0.31 else 0.9), 0))
    path.append(back)
    for i, p in enumerate(path):
        d = (p - c) / np.linalg.norm(p - c)
        t = tall * (0.5 if i in (0, len(path) - 1) else 1.0)
        rings.append(np.array([p + d * t + V(wide * 0.6, 0, 0), p - d * 0.02 + V(wide, 0, 0), p - d * 0.02 - V(wide, 0, 0), p + d * t - V(wide * 0.6, 0, 0)]))
    m.ring_loft(part, rings, [HEAD] * len(rings))


def copper_head(m):
    kettle(m, "copper_head")
    # Cheeks, and a strap under the chin.
    for s in (-1, 1):
        c = [AT(s * 0.176, 0.235, -0.100), AT(s * 0.182, 0.235, 0.040), AT(s * 0.165, 0.050, 0.000), AT(s * 0.150, 0.050, -0.090)]
        plate(m, "cheek", c if s > 0 else [c[1], c[0], c[3], c[2]], 0.010, HEAD, 0.006)
    m.stuff("cheek", metal(71))
    m.stuff("cheek", lambda b, k: b.light(k & (b.y < SKULL[1] + 0.085), -0.12))


def _cuirass(m, part, levels, out, keel=0.022):
    """A breastplate and back, its front drawn to a keel."""
    rings, weights = [], []
    for y in levels:
        w, f, b = between(TRUNK, y)
        o = out(y)
        r = list(oval(y, w + o, f + o, b + o))
        k = keel * float(np.interp(y, [0.98, 1.16, 1.36], [0.2, 1.0, 0.3]))
        r.append(V(0, y, -(f + o + k)))
        rings.append(np.array(r))
        weights.append(trunk_weights(y))
    m.ring_loft(part, rings, weights, (False, False))


def _pauldrons(m, out=0.040, lames=2, piece="pauldron"):
    def make():
        arm(m, f"{piece}_r", [-0.27, -0.18, -0.02, 0.22], lambda s: out + (0.014 if s > 0.2 else 0) - (0.012 if s < -0.25 else 0))
        for i in range(lames):
            a = 0.18 + 0.17 * i
            arm(m, f"{piece}_lame_r", [a, a + 0.10, a + 0.20], lambda s, a=a: out - 0.010 - 0.004 * i + (0.012 if s > a + 0.15 else 0))
    m.both(make)


def copper_body(m):
    """A beaten cuirass with a keel, shoulders in lames, and tassets over the thighs."""
    m.begin("copper_body", [*TOPS, "belt/", "body/neck_none"])
    trunk(m, "collar", [1.33, 1.362, 1.405, 1.425], lambda y: 0.034 if y < 1.37 else 0.020)
    _cuirass(m, "plate", [1.035, 1.10, 1.20, 1.28, 1.345], lambda y: 0.036)
    skirt(m, "fauld", 1.050, 0.780, 0.062, 0.036, rows=3, square=0.5)
    m.both(lambda: arm(m, "sleeve_r", [-0.20, 0.08, 0.45, 0.86, 1.0, 1.22, 1.62, 1.88], 0.012))
    _pauldrons(m)
    strap = trunk(m, "strap", [1.022, 1.058], 0.046)
    m.stuff("", metal(72))
    m.stuff("sleeve", cloth("trim", 73))
    m.stuff("plate", lambda b, k: b.light(k & (np.abs(b.x) < 1.0 / TEXELS) & (b.z < 0), 0.18))
    m.stuff("plate", rivets(1.315, 4))
    m.stuff("plate", rivets(1.085, 4))
    m.stuff("fauld", rows(3, 1))
    m.stuff("fauld_in", dark(-0.5))
    m.stuff("fauld", lambda b, k: b.put(k & (np.abs(b.x) < 1.0 / TEXELS), "gap", 1.0))
    m.stuff("collar", lambda b, k: b.light(k & (b.y > 1.40), 0.20))
    m.stuff("pauldron", _rimmed(0.0))
    m.stuff("strap", leather("leather", 74))
    m.stuff("strap", lambda b, k: b.put(k & (np.abs(b.x) < 1.6 / TEXELS) & (b.z < 0), "brass", 1.0))


def _rimmed(_):
    """Rolled edges: the lowest row of a plate bright, the one over it dark."""
    def paint(b, m):
        for part in np.unique(b.part[m]):
            k = m & (b.part == part)
            low = np.floor(b.y[k].min() * TEXELS)
            v = np.floor(b.y * TEXELS)
            b.light(k & (v <= low + 0), 0.20)
            b.light(k & (v == low + 1), -0.16)
    return paint


def _plate_legs(m, name, thigh, seed):
    """Cloth under plates: thigh, knee and shin."""
    m.begin(name, ["trousers/", "body/thigh", "body/torso", "body/shin"])
    trunk(m, "hips", [0.80, 0.87, 0.96, 1.03], 0.013, caps=(True, False))
    def make():
        leg(m, "leg_r", [0.0, 0.20, 0.60, 0.92, 1.0, 1.14, 1.40, 1.72, 1.96], 0.012)
        leg(m, "cuisse_r", [0.22, 0.40, 0.62, 0.84], lambda s: 0.030 + 0.008 * (s < 0.3))
        leg(m, "knee_r", [0.84, 0.93, 1.03, 1.12], lambda s: 0.050 if 0.9 < s < 1.1 else 0.032)
        leg(m, "greave_r", [1.10, 1.20, 1.45, 1.74, 1.92], lambda s: 0.030 if s < 1.8 else 0.036)
    m.both(make)
    m.stuff("", cloth("trim", seed))
    for part in ("knee", "greave"):
        m.stuff(part, metal(seed + 1))
        m.stuff(part, _rimmed(0))
    m.stuff("cuisse", thigh)
    # Buckled behind: the back of a greave is straps.
    for part in ("greave", "cuisse"):
        m.stuff(part, lambda b, k: b.put(k & (b.n[:, 2] > 0.75), "leather", np.where(b.v % 4 < 2, 1.0, 0.62)))
    m.stuff("greave", lambda b, k: b.light(k & (b.n[:, 2] < -0.8), 0.10))


def copper_legs(m):
    _plate_legs(m, "copper_legs", metal(76), 75)
    m.stuff("cuisse", _rimmed(0))


def _gauntlets(m, name, back, seed):
    m.begin(name, ["body/hand", "body/fingers", "body/thumb", "gloves/"])
    def make():
        hand(m, 0.008, "hand_r")
        arm(m, "cuff_r", [1.34, 1.46, 1.70, 1.92], lambda s: 0.040 - 0.030 * (s - 1.34))
        x = 0.337
        plate(m, "back_r", [V(x, 0.848, -0.040), V(x, 0.848, 0.040), V(x + 0.010, 0.765, 0.046), V(x + 0.010, 0.765, -0.050)], 0.010, {"hand_r": 1}, 0.006)
    m.both(make)
    m.stuff("", leather("leather", seed))
    m.stuff("cuff", back)
    m.stuff("cuff", _rimmed(0))
    m.stuff("cuff", lambda b, k: b.light(k & (b.y > 0.995), 0.20))
    m.stuff("back", back)
    m.stuff("fingers", lambda b, k: b.put(k & (np.abs(b.n[:, 0]) > 0.6) & (b.n[:, 0] * b.x > 0) & (b.y > 0.69), "metal", np.where(b.v % 2 == 0, 0.80, 1.10)))


def copper_hands(m):
    _gauntlets(m, "copper_hands", metal(77), 78)


def _sabatons(m, name, seed, plated=True):
    m.begin(name, ["boots/", "shoes/", "body/foot"])
    def make():
        leg(m, "shaft_r", [1.62, 1.80, 1.98], 0.026)
        foot(m, 0.018, "shoe_r", top=0.114)
        sole(m)
    m.both(make)
    m.stuff("", metal(seed) if plated else leather("leather", seed))
    m.stuff("shoe", lambda b, k: b.light(k & (np.floor(b.z * TEXELS) % 2 == 0) & (b.z < 0) & (b.n[:, 1] > 0.2), -0.20) if plated else b.put(k & (b.z < -0.100), "metal", 1.0))
    m.stuff("sole", lambda b, k: b.put(k, "sole"))


def copper_feet(m):
    _sabatons(m, "copper_feet", 79)


# --- Bronze scale -------------------------------------------------------------------------

def _beside(s, y, z, out):
    """A point on the side `s` of the head at that height and depth, `out` from it."""
    ring = head_ring(y, out) - SKULL
    right = ring[(ring[:, 0] >= 0)]
    right = right[np.argsort(right[:, 2])]
    return AT(s * float(np.interp(z, right[:, 2], right[:, 0])), y, z)


def _nasal(m, top):
    """A bar down the nose, as thick as it is wide."""
    plate(m, "nasal", [AT(0.018, top, -0.170), AT(-0.018, top, -0.170), AT(-0.013, 0.128, -0.186), AT(0.013, 0.128, -0.186)], 0.026, HEAD, 0.003)


def _open_helm(m, name, seed):
    """A skull with a band, a comb, a bar down the nose and cheeks that leave the face open."""
    m.begin(name, ["*/top", "*/low_side", "hair_curly/low", "hair_bun/low_knot", "body/ear"])
    whole = [0.262, 0.256, 0.205, 0.110, 0.055, 0.050]
    whole = [*whole, *whole[-2:0:-1]]
    ring = lambda k, o: np.array([head_ring(y + (0.316 - y) * k, o)[i] + V(0, 0.018 * k, 0) for i, y in enumerate(whole)])
    # Its rim is padded in to the brow, so no light comes between.
    m.ring_loft("skull", [ring(0.03, -0.004), ring(0, 0.018), ring(0.0, 0.034), ring(0.42, 0.036), ring(0.80, 0.032), head_ring(0.320, 0.018) + V(0, 0.030, 0)], [HEAD] * 6, (False, True))
    for s in (-1, 1):
        c = [_beside(s, 0.215, -0.095, 0.012), _beside(s, 0.180, 0.050, 0.018), _beside(s, 0.030, 0.005, 0.012), _beside(s, 0.022, -0.118, 0.004)]
        plate(m, "cheek", c if s > 0 else [c[1], c[0], c[3], c[2]], 0.016, HEAD, 0.006)
    ridge(m, 0.034, 0.016, 0.052)
    _nasal(m, 0.282)
    m.stuff("", metal(seed))
    m.stuff("skull", lambda b, k: b.light(k & (b.z < -0.05) & (b.y < SKULL[1] + 0.292), 0.16))
    m.stuff("skull", lambda b, k: b.light(k & (np.floor(b.y * TEXELS) == np.floor((SKULL[1] + 0.300) * TEXELS)), -0.22))
    m.stuff("ridge", lambda b, k: b.light(k, 0.14))
    m.stuff("cheek", _rimmed(0))
    m.stuff("nasal", lambda b, k: b.light(k, 0.12))


def bronze_head(m):
    _open_helm(m, "bronze_head", 80)
    m.stuff("ridge", lambda b, k: b.put(k, "trim", np.where((b.u + b.v) % 2 == 0, 0.84, 1.10)))


def bronze_body(m):
    """Scales sewn on leather to mid-thigh, plate at the shoulders."""
    m.begin("bronze_body", [*TOPS, "trousers/hips", "belt/"])
    trunk(m, "trunk", [0.98, 1.04, 1.13, 1.22, 1.31, 1.362, 1.394], lambda y: 0.028 if y < 1.35 else 0.018)
    skirt(m, "skirt", 1.03, 0.680, 0.060, 0.030, rows=3)
    m.both(lambda: arm(m, "sleeve_r", [-0.24, -0.12, 0.08, 0.45, 0.72], lambda s: 0.024))
    m.both(lambda: arm(m, "under_r", [0.40, 0.86, 1.0, 1.22, 1.62, 1.88], 0.010))
    _pauldrons(m, 0.044, 1)
    trunk(m, "strap", [1.012, 1.058], 0.044)
    box(m, "buckle", V(0, 1.035, -(between(TRUNK, 1.03)[1] + 0.048)), V(0.030, 0.028, 0.010), {"spine1": 1})
    m.stuff("", lambda b, k: b.scales(k, 81))
    m.stuff("trunk", lambda b, k: b.put(k & (b.y > 1.350), "leather", 1.0))
    m.stuff("under", cloth("trim", 82))
    m.stuff("skirt", hem("leather", under=0.712))
    m.stuff("skirt", lambda b, k: b.put(k & (np.abs(b.x) < 1.0 / TEXELS) & (b.z < 0), "trim", 0.7))
    m.stuff("sleeve", hem("leather", under=1.160))
    m.stuff("pauldron", metal(83))
    m.stuff("pauldron", _rimmed(0))
    m.stuff("strap", leather("leather", 84))
    m.stuff("buckle", lambda b, k: b.put(k, "brass", 1.05))
    m.stuff("skirt_in", dark(-0.5))


def bronze_legs(m):
    _plate_legs(m, "bronze_legs", lambda b, k: b.scales(k, 85), 86)


def bronze_hands(m):
    _gauntlets(m, "bronze_hands", metal(87), 88)


def bronze_feet(m):
    _sabatons(m, "bronze_feet", 89, False)


# --- Mail ---------------------------------------------------------------------------------

def coif(m, name="chain_head"):
    """Mail over the head and shoulders, a steel cap over it with a bar down the nose."""
    m.begin(name, ["*/top", "*/low", "body/ear", "body/neck"])
    def arc(z, w, high, low, foot):
        f = float(np.interp(z, [0.0, 0.13], [0.50, -0.05]))
        return [AT(w * s, y, z) for s, y in ((f, foot), (0.92, low), (1.0, (low + high) * 0.52), (0.70, high * 0.95), (0.0, high), (-0.70, high * 0.95), (-1.0, (low + high) * 0.52), (-0.92, low), (-f, foot))]

    grid = [arc(-0.158, 0.160, 0.268, 0.050, -0.052), arc(-0.110, 0.172, 0.318, 0.030, -0.065), arc(0.010, 0.180, 0.338, 0.030, -0.070), arc(0.120, 0.150, 0.310, 0.030, -0.070), arc(0.178, 0.080, 0.250, 0.030, -0.060), arc(0.184, 0.0, 0.180, 0.080, 0.040)]
    sheet(m, "mail", grid, lambda p: HEAD if p[1] > SKULL[1] + 0.02 else {"head": 0.5, "chest": 0.5}, 0.012)
    # What it is padded with, in to the cheeks.
    sheet(m, "pad", [arc(-0.120, 0.136, 0.262, 0.040, -0.030), arc(-0.156, 0.158, 0.270, 0.048, -0.050)], lambda p: HEAD, 0.006)
    cowl(m, "cowl", -0.02)
    m.ring_loft("throat", [np.array([V(x, y, z + 0.012) for x, z in ((w * 0.5, -f), (w, -f * 0.45), (w, b * 0.45), (w * 0.5, b), (-w * 0.5, b), (-w, b * 0.45), (-w, -f * 0.45), (-w * 0.5, -f))]) for y, w, f, b in ((1.390, 0.105, 0.105, 0.090), (1.425, 0.090, 0.115, 0.080), (1.450, 0.078, 0.128, 0.070))], [{"chest": 1}, {"neck": 1}, HEAD], (False, False))
    whole = [0.272, 0.262, 0.240, 0.225, 0.220, 0.220]
    whole = [*whole, *whole[-2:0:-1]]
    ring = lambda k, o: np.array([head_ring(y + (0.316 - y) * k, o)[i] + V(0, 0.020 * k, 0) for i, y in enumerate(whole)])
    m.ring_loft("cap", [ring(0, 0.026), ring(0.0, 0.040), ring(0.45, 0.050), ring(0.85, 0.044), head_ring(0.320, 0.016) + V(0, 0.050, 0)], [HEAD] * 5, (False, True))
    ridge(m, 0.036, 0.014, 0.014, 0.290)
    _nasal(m, 0.285)
    m.stuff("", mail(90))
    for part in ("cap", "ridge", "nasal"):
        m.stuff(part, metal(91))
    m.stuff("mail_in", dark(-0.35))
    m.stuff("pad", leather("leather", 92))
    band = np.floor((SKULL[1] + 0.300) * TEXELS)
    m.stuff("cap", lambda b, k: b.light(k & (np.floor(b.y * TEXELS) == band), -0.25))
    m.stuff("cap", rivets(SKULL[1] + 0.275, 3))
    m.stuff("ridge", lambda b, k: b.light(k, 0.16))
    m.stuff("cowl", hem("leather", under=1.268))


def chain_body(m):
    """A shirt of rings to the thigh, slit to ride, belted, with short plates on the shoulder."""
    m.begin("chain_body", [*TOPS, "trousers/hips", "belt/"])
    trunk(m, "trunk", [0.98, 1.04, 1.13, 1.22, 1.31, 1.362, 1.394], lambda y: 0.026 if y < 1.35 else 0.016)
    skirt(m, "skirt", 1.03, 0.650, 0.055, 0.028, rows=3)
    m.both(lambda: arm(m, "sleeve_r", [-0.24, -0.12, 0.08, 0.45, 0.86, 1.02, 1.12], lambda s: 0.022 + 0.008 * (s > 1.1)))
    m.both(lambda: arm(m, "under_r", [0.95, 1.22, 1.62, 1.88], 0.010))
    m.both(lambda: arm(m, "vambrace_r", [1.28, 1.42, 1.66, 1.84], lambda s: 0.022))
    trunk(m, "strap", [1.008, 1.058], 0.042)
    f = between(TRUNK, 1.03)[1]
    box(m, "buckle", V(0, 1.033, -(f + 0.046)), V(0.030, 0.030, 0.010), {"spine1": 1})
    plate(m, "tail", [V(-0.028, 1.012, -(f + 0.044)), V(-0.060, 1.012, -(f + 0.044)), V(-0.060, 0.88, -(f + 0.064)), V(-0.034, 0.88, -(f + 0.064))], 0.010, {"pelvis": 1})
    m.stuff("", mail(92))
    m.stuff("trunk", lambda b, k: b.put(k & (b.y > 1.355), "leather", 1.0))
    m.stuff("under", cloth("trim", 93))
    m.stuff("skirt", hem("leather", under=0.682))
    m.stuff("skirt", lambda b, k: b.put(k & (np.abs(b.x) < 1.0 / TEXELS), "gap", 0.9))
    m.stuff("sleeve", hem("leather", under=1.055))
    m.stuff("vambrace", metal(94))
    m.stuff("vambrace", _rimmed(0))
    for part in ("strap", "tail"):
        m.stuff(part, leather("leather", 95))
    m.stuff("buckle", lambda b, k: b.put(k, "metal", 1.2))
    m.stuff("buckle", lambda b, k: b.put(k & (np.abs(b.x) < 1.0 / TEXELS) & (np.abs(b.y - 1.033) < 1.0 / TEXELS) & (b.n[:, 2] < -0.5), "dark", 1.0))
    m.stuff("skirt_in", dark(-0.5))


def chain_legs(m):
    _plate_legs(m, "chain_legs", mail(96), 97)
    m.stuff("leg", mail(98))


def chain_hands(m):
    m.begin("chain_hands", ["body/hand", "body/fingers", "body/thumb", "gloves/"])
    def make():
        hand(m, 0.009, "hand_r")
        arm(m, "cuff_r", [1.66, 1.80, 1.95], lambda s: 0.026 - 0.05 * (s - 1.66))
    m.both(make)
    m.stuff("", mail(99))
    m.stuff("cuff", leather("leather", 100))
    m.stuff("fingers", lambda b, k: b.put(k & (b.n[:, 0] * b.x < 0) & (np.abs(b.n[:, 0]) > 0.6), "leather", 0.9))


def chain_feet(m):
    _sabatons(m, "chain_feet", 101, False)
    m.stuff("shaft", mail(102))


# --- Shields, on the left forearm ---------------------------------------------------------

ON_ARM = {"shield": 1.0}


def _disc(m, r, dome=0.030, thick=0.018, n=12, outline=None, at=V(-0.372, 0.855, 0.0)):
    """A shield, its face to the left as the arm hangs; `outline` (a, r) for one that is not
    round."""
    turn = [(np.sin(a), np.cos(a), r) for a in (np.arange(n) + 0.5) * 2 * np.pi / n] if outline is None else [(z, y, 1.0) for z, y in outline]
    ring = lambda k, out: np.array([at + V(-out, y * q * k, z * q * k) for z, y, q in turn])
    m.ring_loft("face", [ring(0.90, 0.006), ring(0.45, dome * 0.8), ring(0.16, dome)], [ON_ARM] * 3, (False, True), axis="x-")
    m.ring_loft("rim", [ring(1.0, -thick * 0.6), ring(1.0, 0.012), ring(0.86, 0.016)], [ON_ARM] * 3, (False, False))
    m.ring_loft("back", [ring(1.0, -thick * 0.6), ring(0.4, -thick)], [ON_ARM] * 2, (False, True), axis="x+")
    return at


def _boss(m, at, r, out):
    ring = lambda k, d: np.array([at + V(-d, r * k * np.cos(a), r * k * np.sin(a)) for a in (np.arange(8) + 0.5) * np.pi / 4])
    m.ring_loft("boss", [ring(1.0, out), ring(0.85, out + 0.026), ring(0.35, out + 0.044)], [ON_ARM] * 3, (False, True))


def _planks(b, m):
    k = np.floor(b.u / 3)
    b.put(m, "trim", 1.0 + (hashed(k, np.full(len(k), 5)) - 0.5) * 0.30 + np.where(b.rnd(6, b.u, np.floor(b.v / 4)) > 0.75, -0.10, 0.03))
    b.light(m & (b.u % 3 == 0), -0.24)


def _shield(name, r, face, rim, boss=None, outline=None, dome=0.030):
    def make(m):
        m.begin(name)
        at = _disc(m, r, dome, outline=outline)
        if boss:
            _boss(m, at, *boss)
        m.stuff("", metal(110))
        m.stuff("face", face)
        m.stuff("rim", rim)
        m.stuff("back", _planks)
        m.stuff("back", dark(-0.18))
        m.stuff("boss", lambda b, k: b.light(k, 0.10))
    make.__name__ = name
    return make


def _studs(r, n, at=(0.855, 0.0)):
    def paint(b, m):
        a = (np.arange(n) + 0.5) * 2 * np.pi / n
        for y, z in zip(at[0] + r * np.cos(a), at[1] + r * np.sin(a)):
            b.put(m & (np.abs(b.y - y) < 0.55 / TEXELS) & (np.abs(b.z - z) < 0.55 / TEXELS), "rivet", 1.25)
    return paint


def _both(*paints):
    def paint(b, m):
        for p in paints:
            p(b, m)
    return paint


def _cross(b, m):
    """An iron-bound face quartered by a painted cross."""
    b.plate(m, "metal", 114)
    k = (np.abs(b.z) < 1.6 / TEXELS) | (np.abs(b.y - 0.905) < 1.6 / TEXELS)
    b.put(m & k, "trim", 1.05)


def _rays(b, m):
    """Bronze beaten to a dome: a star of four rays from the boss inside a sunk ring, eight
    studs outside it, the upper half in the light. All in whole texels, the same all round."""
    x, y = np.floor(b.z * TEXELS) + 0.5, np.floor((b.y - 0.855) * TEXELS) + 0.5
    r, ax, ay = np.hypot(x, y), np.abs(x), np.abs(y)
    b.put(m, "metal", np.where(y > 2, 1.0, np.where(y > -4, 0.90, 0.80)))
    star = m & (r < 5.6) & ((np.abs(ax - ay) < 0.6) | (np.minimum(ax, ay) < 1.0))
    b.put(star, "metal", 1.10)
    b.put(m & (np.abs(r - 6.1) < 0.55), "metal", 0.70)
    studs = m & (r > 6.6) & (r < 8.0) & ((np.minimum(ax, ay) < 1.0) | (np.abs(ax - ay) < 0.6))
    b.put(studs, "rivet", 0.95)


KITE = [(0.105, 0.225), (0.185, 0.155), (0.205, 0.060), (0.180, -0.065), (0.120, -0.200), (0.045, -0.315), (-0.045, -0.315), (-0.120, -0.200), (-0.180, -0.065), (-0.205, 0.060), (-0.185, 0.155), (-0.105, 0.225)]
SHIELDS = (
    _shield("shield_hide", 0.175, _both(leather("leather", 111), stitches(5, 6)), lambda b, m: b.put(m, "rope", np.where((b.u + b.v) % 3 == 0, 0.7, 0.95)), (0.050, 0.020)),
    _shield("shield_wood", 0.255, _both(_planks, _studs(0.185, 8)), leather("leather", 112), (0.070, 0.026)),
    _shield("shield_copper", 0.255, _both(_planks, lambda b, m: b.put(m & (np.hypot(b.y - 0.855, b.z) > 0.15), "metal", 0.96), _studs(0.175, 10)), metal(115), (0.085, 0.026)),
    _shield("shield_bronze", 0.265, _rays, metal(116), (0.070, 0.030), dome=0.062),
    _shield("shield_iron", 1.0, _cross, metal(117), (0.055, 0.028), outline=KITE),
)

EVERY = (hide_head, hide_body, hide_legs, hide_hands, hide_feet, copper_head, copper_body, copper_legs, copper_hands, copper_feet, bronze_head, bronze_body, bronze_legs, bronze_hands, bronze_feet, coif, chain_body, chain_legs, chain_hands, chain_feet, lambda m: kettle(m), *SHIELDS)


def make(m):
    for piece in EVERY:
        piece(m)
