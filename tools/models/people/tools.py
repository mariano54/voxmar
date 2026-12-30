"""What people hold at their work: each a piece in the right hand (`grip_r`), its haft
running forward through the fist as the arm hangs, its edge down."""

import numpy as np

from kit.skin import TEXELS, clumps
from kit.xf import V, ry, rz

from .clothes import cloth, dark
from .frame import GRIP
from .shape import tendril

R, L = {"grip_r": 1.0}, {"grip_l": 1.0}


def _at(x, y, z):
    """From the grip: `z` along the haft (forward), `y` up from its edge, `x` across."""
    return GRIP + V(x, y, -z)


def _stick(m, part, z0, z1, r, r1=None, w=R, sides=6, dx=0.0, dy=0.0):
    r1 = r if r1 is None else r1
    ring = lambda z, q, k: np.array([_at(dx * k + q * np.cos(a), dy * k + q * np.sin(a), z) for a in np.arange(sides) * 2 * np.pi / sides + 0.3])
    m.ring_loft(part, [ring(z0, r, 0), ring((z0 + z1) / 2, (r + r1) / 2, 0.5), ring(z1, r1, 1)], [w] * 3)


def _block(m, part, z, y, half, taper=1.0, x=0.0, w=R):
    """A block at `z` along the haft; `half` across, up and along; `taper` its lower end."""
    hx, hy, hz = half
    top = np.array([_at(x + a * hx, y + hy, z + b * hz) for a, b in ((-1, -1), (1, -1), (1, 1), (-1, 1))])
    low = np.array([_at(x + a * hx * taper, y - hy, z + b * hz * (1 if taper >= 1 else 1)) for a, b in ((-1, -1), (1, -1), (1, 1), (-1, 1))])
    m.ring_loft(part, [top, low], [w, w])


def wood(b, k):
    b.put(k, "rope", 0.82 + np.where(b.rnd(5, b.u // 1, b.v // 4) > 0.6, 0.10, -0.06))


def steel(b, k):
    b.plate(k, "metal", 120)


def hammer(m):
    m.begin("hammer")
    _stick(m, "haft", -0.10, 0.27, 0.013)
    _block(m, "head", 0.25, -0.004, (0.034, 0.072, 0.036))
    m.stuff("haft", wood)
    m.stuff("head", steel)


def broom(m):
    m.begin("broom")
    _stick(m, "haft", -0.42, 0.72, 0.012)
    ring = lambda z, a, c: np.array([_at(x * a, y * c, z) for x, y in ((1, 0.5), (0.4, 1), (-0.4, 1), (-1, 0.5), (-1, -0.5), (-0.4, -1), (0.4, -1), (1, -0.5))])
    m.ring_loft("straw", [ring(0.66, 0.022, 0.022), ring(0.74, 0.050, 0.030), ring(0.98, 0.105, 0.040)], [R] * 3)
    m.stuff("haft", wood)
    m.stuff("straw", lambda b, k: b.put(k, "rope", np.where(b.u % 2 == 0, 0.86, 1.10)))
    m.stuff("straw", lambda b, k: b.put(k & (np.abs(-b.z + GRIP[2] - 0.74) < 0.5 / TEXELS), "leather", 1.0))


def hoe(m):
    m.begin("hoe")
    _stick(m, "haft", -0.40, 0.86, 0.013)
    _block(m, "neck", 0.86, -0.030, (0.012, 0.045, 0.012))
    _block(m, "blade", 0.845, -0.130, (0.075, 0.065, 0.007), 1.15)
    m.stuff("haft", wood)
    m.stuff("neck", steel)
    m.stuff("blade", steel)
    m.stuff("blade", lambda b, k: b.light(k & (b.y < GRIP[1] - 0.165), 0.25))


def fork(m):
    m.begin("fork")
    _stick(m, "haft", -0.45, 0.80, 0.013)
    _block(m, "bar", 0.80, 0.0, (0.075, 0.010, 0.012))
    for x in (-0.066, 0.0, 0.066):
        _stick(m, "tine", 0.80, 1.05, 0.009, 0.003, dy=0.02) if x == 0 else m.ring_loft("tine", [np.array([_at(x + a * r, 0.02 * k + c * r, z) for a, c in ((1, 1), (-1, 1), (-1, -1), (1, -1))]) for z, r, k in ((0.80, 0.009, 0), (0.93, 0.008, 1), (1.05, 0.003, 1))], [R] * 3)
    m.stuff("haft", wood)
    m.stuff("bar", steel)
    m.stuff("tine", steel)


def axe(m):
    m.begin("axe")
    _stick(m, "haft", -0.14, 0.46, 0.014)
    ring = lambda y, hz, hx: np.array([_at(a * hx, y, 0.40 + b * hz) for a, b in ((-1, -1), (1, -1), (1, 1), (-1, 1))])
    m.ring_loft("head", [ring(0.030, 0.034, 0.020), ring(-0.030, 0.036, 0.018), ring(-0.085, 0.062, 0.010), ring(-0.120, 0.080, 0.002)], [R] * 4)
    m.stuff("haft", wood)
    m.stuff("head", steel)
    m.stuff("head", lambda b, k: b.light(k & (b.y < GRIP[1] - 0.085), 0.28))


def rod(m):
    m.begin("rod")
    _stick(m, "pole", -0.16, 1.55, 0.013, 0.004, dy=0.10)
    _stick(m, "handle", -0.16, 0.10, 0.018)
    # The line hangs in the world, so it is drawn short and slack from the tip.
    _stick(m, "line", 1.54, 1.56, 0.003, 0.003, dy=0.10)
    m.stuff("pole", wood)
    m.stuff("handle", cloth("leather", 121))
    m.stuff("line", lambda b, k: b.put(k, "white", 1.0))


def staff(m):
    m.begin("staff")
    _stick(m, "pole", -0.92, 0.34, 0.016, 0.015)
    _block(m, "knob", 0.36, 0, (0.030, 0.030, 0.034))
    m.stuff("", wood)
    m.stuff("knob", lambda b, k: b.light(k, -0.15))


def crook(m):
    m.begin("crook")
    _stick(m, "pole", -0.98, 0.72, 0.014)
    pts = [(0.68, 0.0), (0.80, 0.004), (0.90, -0.030), (0.94, -0.095), (0.905, -0.155), (0.835, -0.165), (0.80, -0.130)]
    tendril(m, "hook", [_at(0, y, z) for z, y in pts], [0.014, 0.014, 0.014, 0.013, 0.012, 0.011, 0.009], R)
    m.stuff("", wood)


def spear(m):
    m.begin("spear")
    _stick(m, "pole", -1.02, 0.86, 0.014)
    ring = lambda z, a, c: np.array([_at(x * a, y * c, z) for x, y in ((1, 0), (0, 1), (-1, 0), (0, -1))])
    m.ring_loft("point", [ring(0.84, 0.016, 0.016), ring(0.91, 0.012, 0.042), ring(1.10, 0.002, 0.003)], [R] * 3)
    m.stuff("pole", wood)
    m.stuff("point", steel)


def rolling_pin(m):
    m.begin("rolling_pin")
    ring = lambda x, r: np.array([_at(x, r * np.cos(a), 0.02 + r * np.sin(a)) for a in np.arange(8) * np.pi / 4])
    m.ring_loft("pin", [ring(-0.30, 0.014), ring(-0.235, 0.014), ring(-0.23, 0.034), ring(0.05 - 0.05, 0.034), ring(0.01, 0.014), ring(0.05, 0.014)], [R] * 6)
    m.stuff("", wood)


def mug(m):
    m.begin("mug")
    ring = lambda y, r: np.array([_at(-0.01 + r * np.cos(a), 0, 0.055) + V(0, y, r * np.sin(a)) for a in np.arange(8) * np.pi / 4])
    ring2 = lambda z, r: np.array([_at(r * np.cos(a), r * np.sin(a), z) for a in np.arange(8) * np.pi / 4])
    m.ring_loft("cup", [ring2(-0.05, 0.046), ring2(0.07, 0.048)], [R] * 2)
    m.stuff("", wood)
    m.stuff("", lambda b, k: b.put(k & (np.floor((GRIP[2] - b.z) * TEXELS) == 1), "metal", 0.8))
    m.stuff("cup", lambda b, k: b.put(k & (b.n[:, 2] < -0.8), "white", 1.0))


def bread(m):
    m.begin("bread")
    ring = lambda z, a, c: np.array([_at(x * a, y * c, z) for x, y in ((0.5, 1), (1, 0.4), (1, -0.4), (0.5, -1), (-0.5, -1), (-1, -0.4), (-1, 0.4), (-0.5, 1))])
    m.ring_loft("loaf", [ring(-0.10, 0.02, 0.02), ring(-0.06, 0.045, 0.040), ring(0.08, 0.048, 0.044), ring(0.13, 0.02, 0.02)], [R] * 4)
    m.stuff("", lambda b, k: b.put(k, "rope", np.where((b.v + b.u) % 4 == 0, 1.2, 0.86)))


def basket(m):
    """Carried before the chest in both arms: it hangs from the chest, not a hand."""
    m.begin("basket")
    c = {"chest": 1.0}
    ring = lambda y, r: np.array([V(r * 1.25 * np.cos(a), y, -0.310 + r * np.sin(a)) for a in (np.arange(8) + 0.5) * np.pi / 4])
    m.ring_loft("side", [ring(0.955, 0.125), ring(1.02, 0.148), ring(1.115, 0.160)], [c] * 3)
    for x, z, r in ((-0.09, -0.35, 0.062), (0.02, -0.27, 0.070), (0.10, -0.35, 0.060), (0.0, -0.38, 0.055)):
        r2 = lambda y, k: np.array([V(x + r * k * np.cos(a), 1.12 + y * r, z + r * k * np.sin(a)) for a in np.arange(6) * np.pi / 3])
        m.ring_loft("goods", [r2(-0.6, 0.7), r2(0.1, 1.0), r2(0.8, 0.5)], [c] * 3)
    m.stuff("side", lambda b, k: b.put(k, "rope", np.where((b.u // 2 + b.v) % 2 == 0, 0.72, 0.98)))
    m.stuff("goods", lambda b, k: b.put(k, "trim", 1.0 + 0.1 * b.n[:, 1]))


def sword(m):
    """For judging a swing: a player's own weapon is drawn by `render::models`."""
    m.begin("sword")
    _stick(m, "hilt", -0.09, 0.06, 0.014)
    _block(m, "guard", 0.065, 0, (0.016, 0.075, 0.014))
    ring = lambda z, a, c: np.array([_at(x * a, y * c, z) for x, y in ((1, 0), (0, 1), (-1, 0), (0, -1))])
    m.ring_loft("blade", [ring(0.07, 0.010, 0.030), ring(0.60, 0.008, 0.026), ring(0.70, 0.001, 0.002)], [R] * 3)
    m.stuff("hilt", cloth("leather", 122))
    m.stuff("guard", steel)
    m.stuff("blade", steel)


def club(m):
    m.begin("club")
    ring = lambda z, r: np.array([_at(r * np.cos(a), r * np.sin(a), z) for a in np.arange(7) * 2 * np.pi / 7])
    m.ring_loft("wood", [ring(-0.10, 0.016), ring(0.10, 0.018), ring(0.30, 0.036), ring(0.46, 0.046), ring(0.52, 0.030)], [R] * 5)
    for z, a in ((0.36, 0.4), (0.44, 2.3), (0.40, 4.2)):
        d = V(np.cos(a), np.sin(a), 0)
        m.tuft(m.name("stud"), [_at(*(d * 0.036 + V(0.012, 0, 0))[:2], z - 0.012), _at(*(d * 0.036 - V(0.012, 0, 0))[:2], z - 0.012), _at(*(d * 0.036)[:2], z + 0.014)], _at(*(d * 0.074)[:2], z), R)
    m.stuff("", wood)
    m.stuff("stud", steel)


def warden_blade(m):
    """The hollow warden's: a slab of iron as long as a man is tall to the chest, its edge
    notched, its point broken off, wound at the grip for two hands."""
    m.begin("warden_blade")
    _stick(m, "hilt", -0.30, 0.11, 0.021)
    _block(m, "pommel", -0.315, 0, (0.034, 0.038, 0.030))
    _block(m, "guard", 0.125, 0, (0.032, 0.165, 0.026))
    # Along it: how far its back and its edge stand from the haft, and how thick it is.
    cut = [(0.150, 0.066, -0.078, 0.022), (0.30, 0.066, -0.086, 0.021), (0.42, 0.068, -0.094, 0.020), (0.455, 0.068, -0.066, 0.020), (0.50, 0.068, -0.100, 0.020), (0.74, 0.072, -0.112, 0.018), (0.785, 0.072, -0.080, 0.018), (0.83, 0.072, -0.118, 0.018), (1.06, 0.070, -0.128, 0.016), (1.15, 0.030, -0.128, 0.013), (1.235, -0.052, -0.112, 0.008)]
    rings = [np.array([_at(x * t, y, z) for x, y in ((-1, a), (1, a), (1, b + 0.040), (0.12, b), (-0.12, b), (-1, b + 0.040))]) for z, a, b, t in cut]
    m.ring_loft("blade", rings, [R] * len(rings))
    m.stuff("hilt", cloth("leather", 124))
    m.stuff("hilt", lambda b, k: b.light(k & ((b.u + b.v) % 3 == 0), -0.26))
    for part in ("pommel", "guard", "blade"):
        m.stuff(part, steel)
    along = lambda b: GRIP[2] - b.z

    def rusted(b, k):
        # Eaten from the back and out of the notches; the edge still ground bright.
        eaten = b.rnd(241, b.u // 2, b.v // 2) * 0.5 + 0.5 * clumps(b.p, 5, 242)
        b.light(k, -0.12)
        b.put(k & (eaten > 0.42), "rust", 0.92 + 0.3 * (b.rnd(243) - 0.5))
        b.put(k & (eaten > 0.60), "rust", 0.70)
        b.light(k & (np.abs(b.y - GRIP[1] + 0.004) < 0.6 / TEXELS) & (along(b) < 1.0), -0.30)
        b.put(k & (b.y < GRIP[1] - 0.074) & (b.rnd(244) > 0.18), "metal", 1.24)

    m.stuff("blade", rusted)
    m.stuff("guard", lambda b, k: b.put(k & (b.rnd(245) > 0.6), "rust", 0.95))


def bow(m):
    """Held across, its string toward the body."""
    m.begin("bow")
    def limb(way):
        pts = [(0.0, 0.0), (0.16, -0.010), (0.34, 0.040), (0.50, 0.110), (0.58, 0.100)]
        rings = [np.array([_at(a * r, y + c * r, way * z) for a, c in ((1, 1), (-1, 1), (-1, -1), (1, -1))]) for (z, y), r in zip(pts, (0.017, 0.016, 0.013, 0.009, 0.006))]
        m.ring_loft("stave", rings, [R] * 5)
    limb(1)
    limb(-1)
    ring = lambda z: np.array([_at(a * 0.003, 0.105 + c * 0.003, z) for a, c in ((1, 1), (-1, 1), (-1, -1), (1, -1))])
    m.ring_loft("string", [ring(-0.55), ring(0.55)], [R] * 2)
    m.stuff("stave", wood)
    m.stuff("string", lambda b, k: b.put(k, "white", 0.8))


def lute(m):
    """Against the ribs, its neck up past the left shoulder."""
    m.begin("lute")
    c = {"chest": 1.0}
    r = rz(34) @ ry(-8)
    o = V(-0.045, 1.060, -0.235)
    ring = lambda y, w, d: np.array([o + r @ V(x * w, y, z * d) for x, z in ((0.5, -0.35), (1, -0.3), (1, 0.1), (0.6, 0.9), (-0.6, 0.9), (-1, 0.1), (-1, -0.3), (-0.5, -0.35))])
    m.ring_loft("body", [ring(-0.185, 0.050, 0.050), ring(-0.140, 0.115, 0.095), ring(-0.040, 0.135, 0.110), ring(0.070, 0.080, 0.070), ring(0.125, 0.026, 0.034)], [c] * 5)
    box = lambda y0, y1, w, d, z0=0.0: m.ring_loft("neck", [np.array([o + r @ V(x * w, y, z * d - 0.012 + z0 * (y - y0)) for x, z in ((-1, -1), (1, -1), (1, 1), (-1, 1))]) for y in (y0, y1)], [c] * 2)
    box(0.115, 0.440, 0.018, 0.013)
    box(0.440, 0.530, 0.026, 0.014, 0.6)
    m.stuff("", wood)
    m.stuff("body", lambda b, k: b.light(k & (b.n[:, 2] < -0.6), 0.22))
    m.stuff("body", lambda b, k: b.put(k & (np.hypot(b.x - o[0], b.y - o[1] - 0.005) < 0.034) & (b.n[:, 2] < -0.5), "dark", 1.0))
    m.stuff("neck", lambda b, k: b.light(k, -0.30))


EVERY = (club, warden_blade, bow, lute, hammer, broom, hoe, fork, axe, rod, staff, crook, spear, rolling_pin, mug, bread, basket, sword)


def make(m):
    for piece in EVERY:
        piece(m)
