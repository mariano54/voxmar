"""Birds. The body is written along its own line, from breast to rump one unit long, tilted
as it stands on its hips; everything else hangs from that. Wings are made twice: folded
against the flank, and open, each shrunk away while the other shows."""

from dataclasses import dataclass, field

import numpy as np

from kit.actions import pose
from kit.anim import Clip, wave
from kit.free import FreeRig, FreeSolver, planted, stepping
from kit.geom import Mesh, limb, section
from kit.skin import Skin, clumps, steps as graded
from kit.xf import V, rx, unit

BODY = [(0.52, 0.075, 0.065, 0.070), (0.36, 0.045, 0.150, 0.145), (0.12, 0.0, 0.250, 0.225), (-0.14, -0.01, 0.275, 0.240), (-0.36, 0.02, 0.215, 0.190)]


@dataclass
class Shape:
    size: float = 0.4
    stand: float = 0.62
    tilt: float = 10.0
    body: list = field(default_factory=lambda: BODY)
    # The neck's joints, each (up, forward) from the one before, and how thick it is there.
    neck: list = field(default_factory=lambda: [(0.17, 0.10), (0.17, 0.05)])
    thick: list = field(default_factory=lambda: [(0.155, 0.135), (0.115, 0.100)])
    head: float = 0.105
    # The bill: how long, deep, wide, and how far its tip hooks down.
    bill: tuple = (0.13, 0.045, 0.040, 0.02)
    eye: float = 0.040
    # The tail's fan: how long, how wide at the end, how high it is held; a fork.
    tail: tuple = (0.42, 0.13, 14.0)
    fork: float = 0.0
    # The folded wing: how long, how deep. The open one: arm, hand, chord, how far back its
    # tip lies, how broad the tip is.
    fold: tuple = (0.80, 0.30)
    wing: tuple = (0.38, 0.55, 0.40, 0.10, 0.55)
    leg: float = 0.024
    toes: float = 0.17
    thigh: float = 0.085
    # What it adds: called with the mesh, the rig and this.
    extra: object = None


def frame_of(s):
    """From the body's own line to where it is."""
    c, r = V(0, s.stand, 0), rx(s.tilt)
    return lambda x, y, z: c + r @ V(x, y, z)


def skeleton(s: Shape):
    r = FreeRig()
    B = frame_of(s)
    r.bone("root", None, V(0, 0, 0), V(0, 0.1, 0))
    r.bone("body", "root", V(0, s.stand, 0.0))
    long, _, lift = s.tail
    a = B(0, 0.09, 0.46)
    way = rx(s.tilt) @ V(0, np.sin(np.radians(lift)), np.cos(np.radians(lift)))
    r.bone("tail1", "body", a)
    r.bone("tail2", "tail1", a + way * long * 0.45, a + way * long)
    p, parent = B(0, 0.07, -0.34), "body"
    r.bone("neck1", parent, p)
    for i, (up, fwd) in enumerate(s.neck):
        p = p + V(0, up, -fwd)
        r.bone("head" if i == len(s.neck) - 1 else f"neck{i + 2}", f"neck{i + 1}", p)
    h = s.head
    r.tip["head"] = p + V(0, 0, -h - s.bill[0])
    r.bone("jaw", "head", p + V(0, -0.30 * h, -0.62 * h), p + V(0, -0.35 * h, -h - s.bill[0] * 0.8))
    r.bone("lids", "head", p)
    for n, x in (("l", -1), ("r", 1)):
        r.bone(f"fold_{n}", "body", B(x * 0.17, 0.13, -0.30), B(x * 0.17, 0.10, 0.3))
        w = B(x * 0.15, 0.15, -0.26)
        r.bone(f"wing1_{n}", "body", w)
        r.bone(f"wing2_{n}", f"wing1_{n}", w + V(x * s.wing[0], 0, -0.08), w + V(x * (s.wing[0] + s.wing[1]), 0, s.wing[3]))
    up = s.stand
    for n, x in (("hl", -1), ("hr", 1)):
        a = x * 0.10
        r.free_leg(n, "body", [V(a, up - 0.10, 0.05), V(a * 1.08, up * 0.70, -0.06), V(a * 1.10, up * 0.42, 0.10), V(a * 1.12, 0.018, 0.0), V(a * 1.20, 0.008, -s.toes)], hind=True)
    r.lids = 0.12
    return r


def plume(m, part, points, widths, bones, up, both=True):
    """A flat feather down `points`, `widths` (halves) across it; the last may be 0: a point.
    `up` is the way its face looks."""
    points = [np.array(p, float) for p in points]
    ids = []
    for i, (p, w) in enumerate(zip(points, widths)):
        d = unit(points[min(i + 1, len(points) - 1)] - points[max(i - 1, 0)])
        a = unit(np.cross(d, np.array(up, float))) * w
        ids.append((p, a, bones[i] if isinstance(bones, list) else bones))
    axis = "xyz"[int(np.argmax(np.abs(up)))]
    for face in (1, -1) if both else (1,):
        o = unit(np.array(up, float)) * 0.004 * face
        v = [(m.vert(p - a + o, w), m.vert(p + a + o, w)) for p, a, w in ids]
        for (a, b), (c, d) in zip(v, v[1:]):
            for t in ((a, b, d), (a, d, c)):
                A, B, C = (m.verts[q] for q in t)
                n = np.cross(B - A, C - A)
                if np.linalg.norm(n) < 1e-9:
                    continue
                if np.dot(n, up) * face < 0:
                    t = (t[0], t[2], t[1])
                m.tri(*t, part, f"{axis}{'+' if face * np.sign(up[np.argmax(np.abs(up))]) > 0 else '-'}")


def body(r, s: Shape):
    m = Mesh()
    ring = lambda c, hh, hw, pitch, **k: section(c[2], c[1] + hh, c[1] - hh, hw, **{**dict(flat=0.46, base=0.42, up=0.66, low=0.34, tuck=0.92, pitch=pitch), **k})
    B = frame_of(s)
    rings = [ring(B(0, y, z), hh, hw, s.tilt) for z, y, hh, hw in s.body]
    w = [{"body": 0.6, "tail1": 0.4}] + ["body"] * (len(rings) - 1)
    joints = [n for n in r.names if n.startswith("neck")] + ["head"]
    for i, (hh, hw) in enumerate(s.thick):
        a, b = r.at[joints[i]], r.at[joints[i + 1]]
        d = b - a
        at = a + d * (0.55 if i == 0 else 0.5)
        lean = np.degrees(np.arctan2(d[1], -d[2]))
        rings.append(ring(at, hh, hw, min(lean, 86) * (0.75 if i == 0 else 1.0)))
        w.append({joints[i]: 0.75, ("body" if i == 0 else joints[i - 1]): 0.25})
    h, c = s.head, r.at["head"]
    lean = min(np.degrees(np.arctan2(*(r.at[joints[-1]] - r.at[joints[-2]])[1:] * V(1, -1, 1)[:2])), 80)
    rings.append(ring(c + V(0, -0.45 * h, 0.35 * h), h * 0.95, h * 0.86, lean * 0.6))
    w.append({"head": 0.7, joints[-2]: 0.3})
    m.loft("trunk", rings, w)
    H = lambda y, z, hh, hw, **k: ring(c + V(0, y * h, z * h), hh * h, hw * h, 0, **k)
    m.loft("head", [H(0.05, 0.95, 0.45, 0.45), H(0.06, 0.45, 0.92, 0.84), H(0.06, -0.25, 1.0, 0.92), H(0.0, -0.75, 0.74, 0.66), H(-0.06, -1.02, 0.42, 0.40)], ["head"] * 5)
    long, deep, wide, hook = s.bill
    e = c + V(0, -0.08 * h, -0.86 * h)
    m.loft("bill", [ring(e, deep, wide, 0, flat=0.4, base=0.9, up=0.4, low=0.1, tuck=1), ring(e + V(0, 0.004 - hook * 0.2, -long * 0.55), deep * 0.68, wide * 0.72, 0, flat=0.4, base=0.9, up=0.4, low=0.1, tuck=1), ring(e + V(0, -hook - deep * 0.3, -long), deep * 0.14, wide * 0.2, 0)], ["head"] * 3)
    e = e + V(0, -deep * 0.95, 0)
    m.loft("under", [ring(e, deep * 0.36, wide * 0.8, 0), ring(e + V(0, 0, -long * 0.5), deep * 0.28, wide * 0.55, 0), ring(e + V(0, -hook * 0.25, -long * 0.84), deep * 0.08, wide * 0.15, 0)], [{"jaw": 0.7, "head": 0.3}, "jaw", "jaw"])
    m.lid_at = c
    k = s.eye
    for n, x in (("eye_l", -1), ("eye_r", 1)):
        z, y = c[2] - 0.30 * h, c[1] + 0.20 * h
        q = [V(x, y + k, z + k), V(x, y + k, z - k), V(x, y - k, z - k), V(x, y - k, z + k)]
        m.eye(n, "head", "head", q if x > 0 else [q[1], q[0], q[3], q[2]], (-x, 0, 0.06), 2, 2, off=0.006, lid="lids")
    tail(m, r, s)
    for x in (-1, 1):
        n = "l" if x < 0 else "r"
        folded(m, s, B, x, f"fold_{n}")
        opened(m, r, s, x, n)
        leg(m, r, s, f"h{n}", x)
    if s.extra:
        s.extra(m, r, s)
    return m


def tail(m, r, s):
    long, wide, lift = s.tail
    if long <= 0:
        return
    a, b, c = r.at["tail1"], r.at["tail2"], r.end("tail2")
    # A fan in two halves, its middle a little proud of its edges, and in a fork behind them.
    d = unit(c - a)
    up = rx(90) @ d * -1
    up = up if up[1] > 0 else -up
    for x in (-1, 1):
        edge = lambda p, w, y: p + V(x * w, 0, 0) - up * y
        rows = [(a, 0.045, 0.02), (b, wide * 0.62, 0.02), (c - d * (s.fork * -1 if s.fork else 0.05) * long, wide, 0.03)]
        for face in (1, -1):
            o = up * 0.005 * face
            mid = [m.vert(p + o, w) for p, w in ((a, "tail1"), (b, {"tail1": 0.4, "tail2": 0.6}), (c - d * long * s.fork, "tail2"))]
            out = [m.vert(edge(p, w, y) + o, q) for (p, w, y), q in zip(rows, ("tail1", {"tail1": 0.4, "tail2": 0.6}, "tail2"))]
            for i in range(2):
                for t in ((mid[i], out[i], out[i + 1]), (mid[i], out[i + 1], mid[i + 1])):
                    A, B_, C = (m.verts[q] for q in t)
                    if np.dot(np.cross(B_ - A, C - A), up) * face < 0:
                        t = (t[0], t[2], t[1])
                    m.tri(*t, "tail", "y+" if face > 0 else "y-")


def folded(m, s, B, x, bone):
    long, deep = s.fold
    # How far out the flank is, along the body.
    zs, hw = [q[0] for q in s.body][::-1], [q[3] for q in s.body][::-1]
    rows = [(0.0, 0.34, 0.02), (0.18, 0.86, 0.0), (0.45, 1.0, 0.0), (0.72, 0.62, 0.035), (1.0, 0.08, 0.075)]
    rings = []
    for u, k, up in rows:
        z = -0.36 + long * u
        out = np.interp(z, zs, hw) * 0.98 if z < 0.40 else np.interp(z, [0.40, 0.8], [np.interp(0.40, zs, hw) * 0.98, 0.045])
        h, y = deep * k / 2, 0.085 + up - 0.02 * k
        t = 0.030 * (0.5 + k * 0.5)
        rings.append(np.array([B(x * (out - 0.01), y + h, z), B(x * (out + t), y + h * 0.45, z), B(x * (out + t), y - h * 0.5, z), B(x * (out - 0.012), y - h, z), B(x * (out - 0.05), y, z)]))
    m.loft("fold", rings, [bone] * len(rings))


def opened(m, r, s, x, n):
    arm, hand, chord, back, tip = s.wing
    o = r.at[f"wing1_{n}"]
    w1, w2 = f"wing1_{n}", f"wing2_{n}"
    far = [0.0, arm * 0.55, arm, arm + hand * 0.38, arm + hand * 0.72, arm + hand]
    lead = [0.0, -0.055, -0.085, -0.085 + back * 0.20, -0.06 + back * 0.55, back]
    trail = [chord, chord * 0.98, chord * 0.95, chord * 1.0 + back * 0.25, chord * (0.55 + 0.45 * tip) + back * 0.6, back + chord * tip * 0.55]
    w = [w1, w1, {w1: 0.5, w2: 0.5}, w2, w2, w2]
    from family.winged import membrane

    membrane(m, "wing", [o + V(x * a, 0.012 if 0 < i < 4 else 0, z) for i, (a, z) in enumerate(zip(far, lead))], w, [o + V(x * a, -0.015, z) for a, z in zip(far, trail)])
    limb(m, "arm", [o, r.at[w2], o + V(x * far[4], 0, lead[4])], [w1, w2], [(0.0, 0.030, 0.030, 0.030), (1.0, 0.020, 0.020, 0.020), (1.95, 0.006, 0.006, 0.006)], sides=4, side=V(0, 1, 0))


def leg(m, r, s, n, x):
    p = [r.at[f"{n}_{b}"] for b in ("upper", "lower", "foot", "toe")]
    k = s.leg
    limb(m, "thigh", [p[0] + V(0, 0.03, 0), p[1], p[2]], [f"{n}_upper", f"{n}_lower"], [(0.0, s.thigh * 0.8, s.thigh, s.thigh), (0.95, s.thigh * 0.75, s.thigh * 0.85, s.thigh * 0.85), (1.86, k * 1.1, k * 1.2, k * 1.2)], sides=6)
    limb(m, "leg", [p[1], p[2], p[3]], [f"{n}_lower", f"{n}_foot"], [(0.6, k, k, k), (1.0, k * 1.1, k * 1.25, k * 1.25), (1.96, k * 0.9, k * 0.9, k * 0.9)], sides=4)
    toe, t = p[3], s.toes
    w = f"{n}_toe"
    b = lambda q, e: [q + V(e, 0, 0), q + V(0, e * 0.8, 0), q + V(-e, 0, 0)]
    for a in (-34, 0, 34):
        d = V(np.sin(np.radians(a)), 0, -np.cos(np.radians(a)))
        c = V(np.cos(np.radians(a)), 0, np.sin(np.radians(a)))
        q = toe - V(0, 0.016, 0)
        m.tuft("leg", [q + c * k * 0.9, q + V(0, k * 1.5, 0), q - c * k * 0.9], q + d * t + V(0, 0.002, 0), w)
    q = toe - V(0, 0.016, 0)
    m.tuft("leg", [q + V(k * 0.7, 0, 0), q + V(0, k * 1.3, 0), q - V(k * 0.7, 0, 0)], q + V(0, 0.002, t * 0.5), f"{n}_foot")


def fin(m, part, outline, bone, x=0.0, lean=0.0, thick=0.006):
    """A flat piece standing along the bird (a comb, a crest): (y, z) points round it, seen
    from both sides, `x` out from the middle, leaning out `lean` for each it rises."""
    pts = [np.array(q, float) for q in outline]
    low = min(q[0] for q in pts)
    for side in (1, -1):
        ids = [m.vert(V(x + side * thick + lean * (q[0] - low), q[0], q[1]), bone) for q in pts]
        for i in range(1, len(ids) - 1):
            t = (ids[0], ids[i], ids[i + 1])
            A, B, C = (m.verts[q] for q in t)
            if np.cross(B - A, C - A)[0] * side < 0:
                t = (t[0], t[2], t[1])
            m.tri(*t, part, "x+" if side > 0 else "x-")


# --- Skin ---------------------------------------------------------------------------------


class Ground:
    """What a species paints on: where each texel is, in the bird's own measures."""

    def __init__(self, skin, rig, s, k):
        t = skin.t
        self.p, self.n, self.part, self.s, self.k = t.pos / k, t.normal, t.part, s, k
        # Along its body's own line, and its head's.
        self.q = (self.p - V(0, s.stand, 0)) @ rx(s.tilt)
        self.h = (self.p - rig.at["head"] / k) / s.head
        self.x, self.axis = np.abs(self.p[:, 0]), t.axis
        self.big = clumps(t.pos, 5, 3)
        self.fine = clumps(t.pos, 2, 8)
        # Down the wing, folded or open: 0 its shoulder, 1 its tip; and across it.
        o = rig.at["wing1_r"] / k
        span = s.wing[0] + s.wing[1]
        shut = self.of("fold")
        self.out = np.where(shut, np.clip((self.q[:, 2] + 0.36) / s.fold[0], 0, 1), np.clip((self.x - o[0]) / span, 0, 1))
        self.down = np.where(shut, np.clip((0.085 + s.fold[1] / 2 - self.q[:, 1]) / s.fold[1], 0, 1), np.clip((self.p[:, 2] - o[2]) / s.wing[2], 0, 1.4))
        self.trail = np.clip(((self.p - rig.at["tail1"] / k) @ unit(rig.end("tail2") - rig.at["tail1"])) / s.tail[0], 0, 1)
        self.neck = self.of("trunk") & (self.p[:, 1] > rig.at["neck1"][1] / k + 0.05) & (self.q[:, 2] < -0.26)
        self.up = (self.p[:, 1] - rig.at["neck1"][1] / k) / (rig.at["head"][1] - rig.at["neck1"][1]) * k
        self.wing = self.of("fold", "wing", "arm")
        self.high = self.n[:, 1]

    def of(self, *names):
        return np.isin(self.part, names)

    def scales(self, every=0.09, wide=0.30):
        """The dark edges of feathers lying like tiles."""
        a = np.where(self.of("wing"), self.p[:, 0], self.q[:, 1] + 0.4 * self.x) / every
        b = np.where(self.of("wing"), self.p[:, 2], self.q[:, 2]) / every
        row = np.floor(b)
        u, v = np.mod(a + 0.5 * np.mod(row, 2), 1) - 0.5, np.mod(b, 1)
        return v > 1 - wide - 0.3 * (1 - 4 * u * u) + 0.25


def paint(skin, g, slot, shade=None, eye=None):
    form = 1.0 + 0.11 * g.high + 0.10 * g.fine + 0.05 * g.big
    # Quills, down the open wing and along the shut one, and down the tail.
    along = np.where(g.of("fold"), g.q[:, 1] / 0.075, np.where(g.of("wing"), g.p[:, 0] / 0.09, g.p[:, 0] / 0.05))
    quill = (g.of("wing") & (g.down > 0.42) | g.of("fold") & (g.out > 0.40) | g.of("tail")) & (np.mod(along, 1) < 0.34)
    form = np.where(quill, form - 0.17, form)
    form = np.where(g.of("wing") & (g.high < 0), form - 0.10, form)
    if shade is not None:
        form = form * shade
    skin.paint(slot, graded(form))
    rows, legend = eye
    skin.paint_decal("eye_r", rows, legend)
    skin.paint_decal("eye_l", [q[::-1] for q in rows], legend)
    for lid in ("lid_l", "lid_r"):
        skin.paint_decal(lid, ["cc", "cc"], {"c": legend["c"]})


# --- Clips --------------------------------------------------------------------------------

SHUT = {"wing1_l.size": 0.02, "wing1_r.size": 0.02, "fold_l.size": 1.0, "fold_r.size": 1.0}
OPEN = {"wing1_l.size": 1.0, "wing1_r.size": 1.0, "fold_l.size": 0.02, "fold_r.size": 0.02}
both = lambda **k: {f"h{n}.{c}": v for n in "lr" for c, v in k.items()}


def wings(root, tip, yaw=0.0, hand=0.0):
    """Both wings raised `root` at the shoulder and `tip` more at the wrist, swept back."""
    o = {}
    for n, x in (("l", -1), ("r", 1)):
        o.update({f"wing1_{n}.roll": x * root, f"wing2_{n}.roll": x * tip, f"wing1_{n}.yaw": -x * yaw, f"wing2_{n}.yaw": -x * hand})
    return o


@dataclass
class Way:
    """How one goes about: its steps, its beats, its manner."""

    hops: bool = False
    stride: float = 0.95
    seconds: float = 0.60
    run: tuple = (1.55, 0.30)
    bob: float = 0.055
    # Wingbeats a second, how far they swing, whether it closes its wings between bursts,
    # and how its neck lies as it flies (each joint's pitch).
    beats: float = 7.0
    swing: tuple = (52, 34)
    bounds: bool = False
    flies: dict = field(default_factory=dict)
    level: float = 0.0
    # Its body as it pecks, and as it stands listening; how it lies killed.
    peck: tuple = (-34.0, -50.0, 18.0)
    tall: float = 10.0
    crows: bool = False
    flick: float = 1.0


def reach(r, pitch, neck, head):
    """The pose that puts its bill's tip on the ground, by the share of a whole stoop."""
    names = [n for n in r.names if n.startswith("neck")]

    def at(k):
        c = {"body.pitch": pitch * min(k, 1.25), "head.pitch": head * k, **{f"{n}.pitch": neck / len(names) * k for n in names}}
        solver = FreeSolver(r)
        solver.solve(c)
        tip = solver.place["head"] + solver.world["head"] @ (r.tip["head"] - r.at["head"])
        return c, tip[1] / r.scale

    lo, hi = 0.0, 1.0
    while at(hi)[1] > 0.02 and hi < 2.2:
        hi += 0.1
    for _ in range(20):
        mid = (lo + hi) / 2
        lo, hi = (mid, hi) if at(mid)[1] > 0.02 else (lo, mid)
    return at(hi)[0]


def clips(r, s: Shape, w: Way):
    necks = [n for n in r.names if n.startswith("neck")]
    bend = lambda a, roll=0.0, yaw=0.0: {k: v / len(necks) for n in necks for k, v in ((f"{n}.pitch", a), (f"{n}.roll", roll), (f"{n}.yaw", yaw))}
    still = pose(SHUT, bend(0), both(x=0, y=0, z=0, heel=0, toe=0, free=0), {k: 0.0 for k in ("body.pitch", "body.y", "body.roll", "body.yaw", "body.z", "head.pitch", "head.yaw", "head.roll", "jaw", "lids", "tail1.pitch", "tail1.yaw", "neck1.z")}, {"body.size": 1.0})
    out = []
    add = out.append

    def snaps(seconds, looks):
        """A bird's head does not swing: it snaps from one look to the next."""
        keys = []
        for t, yaw, roll, pitch in looks:
            keys += [(t, {"head.yaw": yaw, "head.roll": roll, "head.pitch": pitch})]
        full = []
        for i, (t, q) in enumerate(keys):
            if i:
                full.append((t - 0.001, keys[i - 1][1]))
            full.append((t + 0.07, q))
        return [(max(t, 0.0) % (seconds + 1e-6), q) for t, q in full]

    def breath(t, seconds, n=2):
        a = 2 * np.pi * t * n / seconds
        return {"body.y": 0.006 * np.sin(a), **bend(1.5 * np.sin(a)), "tail1.pitch": 2.0 * np.sin(a + 1)}

    def flick(t, at):
        u = (t - at) / 0.22
        return 16 * w.flick * np.sin(np.pi * u) if 0 < u < 1 else 0.0

    idle = snaps(4.0, [(0.0, 0, 0, 0), (0.7, 38, 8, -4), (1.3, 26, -10, 4), (2.0, -30, 0, 2), (2.7, -46, 14, -6), (3.4, -8, 0, 0), (3.9, 0, 0, 0)])
    lids = [(0.0, {"lids": 0}), (1.60, {"lids": 0}), (1.66, {"lids": 1}), (1.74, {"lids": 0}), (3.0, {"lids": 0}), (3.05, {"lids": 1}), (3.12, {"lids": 0})]
    plus = lambda *fs: lambda t: _sum(*(f(t) for f in fs))
    add(Clip("idle", 4.0, True, idle + lids, plus(lambda t: breath(t, 4.0, 4), lambda t: {"tail1.pitch": flick(t, 0.75) + flick(t, 2.75)}), pose(still, {"head.yaw": 0, "head.roll": 0, "head.pitch": 0, "lids": 0})))
    add(Clip("look", 2.4, False, [(0.0, pose(still)), (0.25, bend(w.tall)), (2.1, bend(w.tall)), (2.4, bend(0))] + snaps(2.4, [(0.0, 0, 0, 0), (0.3, 58, 0, 0), (0.75, 40, 22, -8), (1.2, -56, 0, 2), (1.75, -40, -20, -8), (2.2, 0, 0, 0)]), lambda t: breath(t, 2.4)))
    add(Clip("alert", 2.4, True, [(0.0, pose(still, bend(w.tall), {"body.pitch": 7, "body.y": 0.02}))] + snaps(2.4, [(0.0, 0, 0, 0), (0.8, 22, 0, 2), (1.6, -20, 0, 2), (2.3, 0, 0, 0)]), lambda t: {**breath(t, 2.4, 3), "tail1.pitch": flick(t, 0.8) + flick(t, 1.6) - 3}))
    # Everything fluffed and shaken down again.
    puff = pose(still, {"body.size": 1.10, "lids": 1, "body.y": -0.02, "tail1.pitch": 14}, bend(-6))
    shiver = lambda t: {k: v * np.sin(np.pi * np.clip(t / 1.3, 0, 1)) for k, v in {"body.roll": 9 * np.sin(2 * np.pi * 9 * t), "head.roll": 24 * np.sin(2 * np.pi * 9 * t - 1), "tail1.yaw": 26 * np.sin(2 * np.pi * 9 * t + 1.2)}.items()}
    add(Clip("shake", 1.3, False, [(0.0, still), (0.3, puff), (0.9, puff), (1.3, still)], shiver))
    # One wing and one leg put out behind, together, and drawn in.
    slow = pose(still, {"body.roll": -7, "body.pitch": -6, "wing1_r.size": 1.0, "fold_r.size": 0.02, "wing1_r.roll": -32, "wing1_r.yaw": -46, "wing2_r.yaw": -20, "hr.z": 0.30, "hr.y": 0.16, "hr.heel": -60, "hr.toe": -60, "tail1.yaw": 20}, bend(-14, yaw=14))
    add(Clip("stretch", 2.2, False, [(0.0, pose(still, {"wing1_r.roll": -70, "wing1_r.yaw": -80, "wing2_r.yaw": -60})), (0.6, slow), (1.5, slow), (2.2, pose(still, {"wing1_r.roll": -70, "wing1_r.yaw": -80, "wing2_r.yaw": -60}))]))
    # Head turned into its own back, and preened.
    preen = pose(still, bend(-10, yaw=70), {"head.yaw": 84, "head.pitch": -38, "body.size": 1.04, "body.roll": -4, "lids": 0.6})
    add(Clip("paw", 2.8, False, [(0.0, still), (0.5, preen), (2.3, preen), (2.8, still)], lambda t: {"head.pitch": 9 * np.sin(2 * np.pi * 4 * t) * float(0.55 < t < 2.2), "jaw": 10 * max(0, np.sin(2 * np.pi * 8 * t)) * float(0.55 < t < 2.2)}))

    down = reach(r, *w.peck)
    up = {k: v * 0.62 for k, v in down.items()}
    low = pose(still, up)
    keys = [(0.0, low)]
    for t in (0.35, 0.72, 1.55):
        keys += [(t - 0.10, low), (t, pose(low, down, {"jaw": 4})), (t + 0.09, pose(low, {"jaw": 16}))]
    keys += [(1.05, pose(still, {k: v * 0.42 for k, v in down.items()}, {"head.pitch": 6, "jaw": 0})), (1.35, low), (2.0, low)]
    add(Clip("eat", 2.0, True, keys, lambda t: {"tail1.pitch": 4 * np.sin(2 * np.pi * t)}))
    sat = -(s.stand * 0.42)
    sleep = pose(still, {"body.y": sat, "body.pitch": -s.tilt * 0.6, "body.size": 1.08, "lids": 1, "head.pitch": -30, "head.yaw": 96, "tail1.pitch": -4}, bend(-18, yaw=70))
    add(Clip("sleep", 3.6, True, [(0.0, sleep)], lambda t: {"body.y": 0.008 * np.sin(2 * np.pi * t / 3.6), "body.size": 0.012 * np.sin(2 * np.pi * t / 3.6)}))
    mad = pose(still, OPEN, wings(-4, 10, 18), {"body.pitch": -12, "body.y": -0.05, "head.pitch": 24, "jaw": 24, "tail1.pitch": 24, "body.size": 1.06}, bend(-34))
    add(Clip("warn", 1.6, True, [(0.0, mad)], lambda t: {**wings(5 * np.sin(2 * np.pi * t * 5), 4 * np.sin(2 * np.pi * t * 5 - 1)), "neck1.pitch": 8 * np.sin(2 * np.pi * t / 1.6), "jaw": 6 * np.sin(2 * np.pi * t * 2.5)}))
    if w.crows:
        crow = pose(still, bend(26), {"body.pitch": 20, "head.pitch": 26, "body.y": 0.03, "jaw": 34, "tail1.pitch": -10, "lids": 0.7})
        beat = pose(still, bend(6), {"body.pitch": 14}, OPEN)
        fl = lambda t: wings(44 * np.cos(2 * np.pi * 6 * t), 20 * np.cos(2 * np.pi * 6 * t - 1)) if t < 0.62 else {}
        add(Clip("howl", 2.9, False, [(0.0, still), (0.15, beat), (0.55, beat), (0.70, pose(still, bend(-14))), (0.95, crow), (2.1, pose(crow, {"jaw": 28})), (2.35, pose(still, bend(-12), {"jaw": 8})), (2.9, still)], fl))

    # --- On its feet ---
    leg = s.stand

    def paces(p, stride, duty, lift, falls):
        o = {}
        for n, fall in falls.items():
            u = (p - fall) % 1.0
            if u < duty:
                k, y, fold = 2 * u / duty - 1, 0.0, 0.0
            else:
                v = (u - duty) / (1 - duty)
                k, y, fold = np.cos(np.pi * v), lift * np.sin(np.pi * v), np.sin(np.pi * v)
            z = stride * duty / 2 * k
            o.update({f"{n}.z": z, f"{n}.y": y, f"{n}.heel": np.degrees(np.arctan(-z * 0.62 / (leg * 0.45))) - 34 * fold, f"{n}.toe": -64 * fold + (-26 * np.clip(k - 0.4, 0, 1) if u < duty else 0)})
        return o

    if w.hops:
        air = both(free=1)

        def hop(name, seconds, stride, k):
            a = pose(still, {"body.y": -0.10 * k, "body.pitch": -4})
            keys = [
                (0.0, a), (0.18, pose(still, {"body.y": 0.05, "body.pitch": 12}, both(heel=-34, toe=0))), (0.38, pose(still, air, {"body.y": 0.03, "body.pitch": 5, "tail1.pitch": -8}, both(upper=-26, lower=-8, heel=-22, toe=-40))), (0.66, pose(still, air, {"body.pitch": -5, "tail1.pitch": 10}, both(upper=24, lower=0, heel=14, toe=0))),
                (0.86, pose(still, both(free=0, heel=6))), (1.0, a),
            ]
            return Clip(name, seconds, True, [(u * seconds, q) for u, q in keys], lambda t: planted(t / seconds, ("hl", "hr"), 0.86, 0.30, stride), meta=stepping({"hl": 0.86, "hr": 0.86}, 0.3, stride))

        add(hop("walk", 0.24, w.stride, 1.0))
        add(hop("gallop", 0.234, w.run[0], 1.2))
    else:
        falls = {"hl": 0.0, "hr": 0.5}

        def walking(name, stride, seconds, duty, lift, lean, extra, bob):
            def fn(t):
                p = t / seconds
                # The head stays where it was as the body goes on under it, then is thrown
                # forward to the next place.
                u = (2 * p + 0.15) % 1.0
                hold = (u / 0.68 * 2 - 1) if u < 0.68 else np.cos(np.pi * (u - 0.68) / 0.32)
                o = paces(p, stride, duty, lift, falls)
                o.update({"neck1.z": bob * hold, "body.y": wave(p, 0.014, 0.32, 2, -0.02), "body.roll": wave(p, 4.5, 0.30), "body.yaw": wave(p, 4, 0.05), "head.yaw": -wave(p, 4, 0.05), "head.roll": -wave(p, 4.5, 0.30), "body.pitch": lean, "tail1.yaw": wave(p, 7, 0.2), "tail1.pitch": wave(p, 3, 0.1, 2)})
                return o

            return Clip(name, seconds, True, [], fn, pose(SHUT, extra), meta=stepping(falls, duty, stride))

        add(walking("walk", w.stride, w.seconds, 0.62, 0.13 * leg / 0.62, 0, {}, w.bob))
        add(walking("gallop", w.run[0], w.run[1], 0.42, 0.20 * leg / 0.62, -10, pose(bend(-8), {"head.pitch": 14, "tail1.pitch": 6}), 0.0))
    for name, side in (("turn_l", 1), ("turn_r", -1)):

        def round_(t, side=side):
            p = t / 0.5
            o = {}
            for n, fall, x in (("hl", 0.0, -1), ("hr", 0.5, 1)):
                u = (p - fall) % 1.0
                k = 1 - 2 * u / 0.6 if u < 0.6 else -np.cos(np.pi * (u - 0.6) / 0.4)
                o.update({f"{n}.z": -x * side * 0.05 * k, f"{n}.yaw": side * 16 * k, f"{n}.y": 0.0 if u < 0.6 else 0.07 * np.sin(np.pi * (u - 0.6) / 0.4), f"{n}.toe": 0 if u < 0.6 else -40 * np.sin(np.pi * (u - 0.6) / 0.4)})
            o.update({"head.yaw": 18 * side, "body.y": -0.01, "body.roll": 3 * np.sin(2 * np.pi * p)})
            return o

        add(Clip(name, 0.5, True, [], round_, dict(SHUT), meta=stepping({}, 0, turn=0.56)))

    # --- In the air ---
    legs = both(free=1, upper=-66, lower=-16, heel=0, toe=-52)
    neck = {**bend(0), **w.flies}
    aloft = pose(OPEN, legs, neck, {"body.pitch": w.level - s.tilt, "tail1.pitch": 0, "body.size": 1.0})
    per = 1.0 / w.beats
    n = max(2, round(0.7 / per))
    long = n * per

    def beating(size, up, k=1.0):
        def fn(t):
            a = 2 * np.pi * t / per
            root, tip = up + size[0] * np.cos(a), size[1] * np.cos(a - 1.1) - 5
            fold = max(0.0, np.sin(a - 0.2)) ** 2
            return {**wings(root, tip - 26 * fold, 10 * fold, 24 * fold), "body.y": -0.045 * k * np.cos(a + 0.5), "body.pitch": 2 * np.sin(a), "head.pitch": -2 * np.sin(a), "tail1.pitch": 4 * np.sin(a - 0.6)}

        return fn

    if w.bounds:
        # Small birds beat in bursts and shoot along with their wings shut between.
        burst, shut = 5 * per, 0.22
        whole = burst + shut
        beat = beating(w.swing, 10)

        def bound(t):
            on = float(np.clip(min(t / 0.03, (burst - t) / 0.03), 0, 1))
            a = 2 * np.pi * t / whole
            o = {k: v * on for k, v in beat(t).items() if k not in ("wing1_l.size",)}
            o.update({"wing1_l.size": -0.98 * (1 - on), "wing1_r.size": -0.98 * (1 - on), "fold_l.size": 0.98 * (1 - on), "fold_r.size": 0.98 * (1 - on)})
            o["body.y"] = o.get("body.y", 0) + 0.12 * np.sin(a - 0.9)
            o["body.pitch"] = o.get("body.pitch", 0) + 9 * np.cos(a - 0.9)
            return o

        add(Clip("fly", whole, True, [], bound, aloft))
    else:
        add(Clip("fly", long, True, [], beating(w.swing, 10), aloft))
    sail = lambda t: {**wings(3 * np.sin(np.pi * t), 3 * np.sin(np.pi * t - 1)), "body.roll": 5 * np.sin(np.pi * t), "head.roll": -5 * np.sin(np.pi * t), "tail1.yaw": 6 * np.sin(np.pi * t + 1)}
    add(Clip("glide", 2.0, True, [(0.0, pose(aloft, wings(9, 3)))], sail))
    brake = pose(OPEN, bend(-6), both(free=1, upper=22, lower=-14, heel=16, toe=20), {"body.pitch": 34, "head.pitch": -26, "tail1.pitch": -26, "body.size": 1.0})
    add(Clip("land", max(2, round(0.5 / per)) * per, True, [], beating((w.swing[0] * 0.9, w.swing[1]), 26, 0.6), brake))

    # --- Hurt ---
    zero = {k: 0.0 for k in ("body.x", "body.y", "body.roll", "body.yaw", "body.pitch", "head.roll", "head.pitch", "head.yaw", "jaw", "tail1.pitch")}
    hit = lambda x: {"body.x": 0.09 * x, "body.y": -0.06, "body.roll": -18 * x, "body.yaw": -12 * x, "head.roll": 26 * x, "head.pitch": 18, "head.yaw": 20 * x, "jaw": 26, "tail1.pitch": 22}
    for name, x in (("flinch_r", 1), ("flinch_l", -1)):
        add(Clip(name, 0.36, False, [(0.0, zero), (0.05, hit(x)), (0.14, {k: -0.4 * v if k not in ("body.x", "body.y", "jaw") else 0.6 * v for k, v in hit(x).items()}), (0.36, zero)], base=dict(SHUT), meta={"additive": True}))
    add(Clip("stagger", 1.2, True, [(0.0, pose(OPEN, wings(-38, -14, 20), {"body.pitch": -10, "body.y": -0.09, "jaw": 14, "lids": 0.5}, bend(-20), both(x=0)))], lambda t: {"body.roll": 11 * np.sin(2 * np.pi * t / 1.2), "head.roll": 22 * np.sin(2 * np.pi * t / 1.2 - 1), "head.yaw": 18 * np.sin(2 * np.pi * t / 1.2 - 0.6), **{k: 0.6 * v for k, v in wings(8 * np.sin(2 * np.pi * t / 0.6), 0).items()}}))
    lies = max(q[3] for q in s.body)
    for name, x in (("death_r", 1), ("death_l", -1)):
        side = "r" if x > 0 else "l"
        end = pose(SHUT, both(free=1, upper=14, lower=-34, heel=26, toe=-46), {"all.roll": -98 * x, "all.y": lies * 0.95, "all.x": s.stand * 0.55 * x, "head.roll": 0, "head.yaw": 24 * x, "head.pitch": -20, "jaw": 12, "lids": 1, "tail1.pitch": 6, "body.pitch": -s.tilt, "body.y": 0}, bend(-26))
        wide = pose(OPEN, wings(30, 16, 10), both(free=0, upper=0, lower=0, heel=0, toe=0), {"all.roll": 14 * x, "all.y": 0.06, "all.x": 0, "body.pitch": 20, "body.y": 0, "head.pitch": 20, "head.roll": 20 * x, "head.yaw": 0, "jaw": 30, "lids": 0.4, "tail1.pitch": -16}, bend(12))
        start = pose(SHUT, wings(0, 0), both(free=0, upper=0, lower=0, heel=0, toe=0), {"all.roll": 0, "all.y": 0, "all.x": 0, "body.pitch": 0, "body.y": 0, "head.pitch": 0, "head.roll": 0, "head.yaw": 0, "jaw": 0, "lids": 0, "tail1.pitch": 0}, bend(0))
        fall = pose(wide, wings(48, 20, 10), {"all.roll": -50 * x, "all.y": -0.05, "all.x": s.stand * 0.25 * x}, both(free=0.7, upper=10, lower=-24, heel=20, toe=-30))
        # A wing thrown over, and drawn in as it goes still.
        thrown = pose(end, {f"wing1_{side}.size": 0.02, f"wing1_{'l' if x > 0 else 'r'}.size": 1.0, f"fold_{'l' if x > 0 else 'r'}.size": 0.02}, wings(24, 8, 10))
        add(Clip(name, 1.0, False, [(0.0, start), (0.10, wide), (0.28, fall), (0.46, pose(thrown, {"all.roll": -106 * x})), (0.60, pose(thrown, wings(6, -4, 26), {"all.roll": -92 * x})), (0.76, thrown), (1.0, thrown)], meta={"landed": 0.46}))
    return out


def _sum(*parts):
    o = {}
    for p in parts:
        for k, v in p.items():
            o[k] = o.get(k, 0.0) + v
    return o


def build(name, s, w, palette, colours, colouring, eye, more=None):
    """`colouring(ground)` gives every texel's slot."""
    from kit.model import Model

    r = skeleton(s)
    m = body(r, s)
    r.resize(m, s.size)
    skin = Skin(m)
    g = Ground(skin, r, s, s.size)
    paint(skin, g, colouring(g), None, eye)
    args = (more,) if more else ()
    return Model(name, r, m, skin, palette, colours, clips(r, s, w), *args)
