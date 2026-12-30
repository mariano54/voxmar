"""Animals on hooves: deer, sheep, goats, cattle, horses. A species says where its joints
and sections are ([`Build`]); the skeleton, body and clips follow from them."""

from dataclasses import dataclass, field

import numpy as np

from kit import actions
from kit.actions import Carriage, pose
from kit.anim import TRANSVERSE, Clip
from kit.geom import Mesh, limb, section
from kit.parts import eye, hoof, leaf_ear
from kit.rig import Rig
from kit.xf import V, unit


@dataclass
class Build:
    """Places are (y, z): up, and forward negative."""

    pelvis: tuple
    chest: tuple
    # The neck's joints from the withers up, and the head's.
    neck: list
    head: tuple
    # From the top: root, knee, ankle, fetlock, toe; and how far out they are.
    fore: list
    hind: list
    x: float
    scapula: tuple
    # Sections of the trunk from the rump: (z, top, bottom, half width, the rest as `section`).
    trunk: list
    # Sections up the neck: (share of the way up it, depth ahead, depth behind, half width).
    throat: list
    # Sections of the skull and the jaw, from the head's joint.
    skull: list
    jaw: list
    jaw_at: tuple
    # The nose's pad: sections likewise.
    nose: list
    # The plane an eye is on, on its right (outer top, inner top, outer bottom, inner
    # bottom), and where on it.
    eye: tuple
    eye_at: tuple
    # An ear: its root from the head, the way it goes, how wide and thick.
    ear: tuple
    tail: list
    tail_wide: list
    # Half widths and depths down a fore and a hind leg, as `limb` takes them.
    fore_limb: list
    hind_limb: list
    hoof: float
    hoof_high: float = 0.075
    cleft: bool = True
    eye_size: tuple = (3, 3)
    # Bones of its own (horns, a beard), and what is built on them.
    extra: object = None
    bones: object = None
    lids: float = 0.165


def skeleton(b: Build):
    r = Rig()
    r.bone("root", None, V(0, 0, 0), V(0, 0.1, 0))
    p, c = V(0, *b.pelvis), V(0, *b.chest)
    r.bone("pelvis", "root", p)
    r.bone("spine1", "pelvis", p + (c - p) * 0.36 + V(0, 0.01, 0))
    r.bone("spine2", "spine1", p + (c - p) * 0.68 + V(0, 0.01, 0))
    r.bone("chest", "spine2", c)
    up = "chest"
    for i, n in enumerate(b.neck):
        up = r.bone(f"neck{i + 1}", up, V(0, *n))
    h = V(0, *b.head)
    r.bone("head", up, h)
    r.bone("jaw", "head", h + V(0, *b.jaw_at), h + V(0, b.jaw[-1][1], b.jaw[-1][0]))
    r.bone("lids", "head", h + V(0, b.eye[0][1] - 0.02, b.eye[0][2] + 0.03))
    root, along = b.ear[0], b.ear[1]
    for side, x in (("l", -1), ("r", 1)):
        o = h + V(root[0] * x, root[1], root[2])
        r.bone(f"ear_{side}", "head", o, o + V(along[0] * x, along[1], along[2]))
    up = "pelvis"
    for i, t in enumerate(b.tail[:-1]):
        up = r.bone(f"tail{i + 1}", up, V(0, *t), V(0, *b.tail[i + 1]))
    if b.bones:
        b.bones(r)
    for name, left in (("fl", True), ("fr", False)):
        r.leg(name, False, left, b.fore, -b.x if left else b.x, scapula=b.scapula, parent="chest")
    for name, left in (("hl", True), ("hr", False)):
        r.leg(name, True, left, b.hind, -b.x if left else b.x, parent="pelvis")
    r.lids = b.lids
    return r


def body(r, b: Build):
    m = Mesh()
    p, c = b.pelvis[1], b.chest[1]
    rings, weights = [], []
    for z, top, bot, half, *more in b.trunk:
        rings.append(section(z, top, bot, half, **(more[0] if more else {})))
        # Shared between the back's bones by where along it lies.
        t = np.clip((p - z) / (p - c), 0, 1) * 3
        names = ("pelvis", "spine1", "spine2", "chest")
        i = min(int(t), 2)
        f = t - i
        f = f * f * (3 - 2 * f)
        weights.append({names[i]: 1 - f, names[i + 1]: f})
    m.loft("trunk", rings, weights)
    # The neck, its own skin, rooted in the shoulders.
    joints = [r.at["chest"] + V(0, 0.02, 0)] + [r.at[f"neck{i + 1}"] for i in range(len(b.neck))] + [r.at["head"]]
    names = ["chest"] + [f"neck{i + 1}" for i in range(len(b.neck))] + ["head"]
    at = lambda s: min(int(s), len(joints) - 2)
    rings, weights = [], []
    for s, ahead, behind, half in b.throat:
        i = at(s)
        f = s - i
        q = joints[i] * (1 - f) + joints[i + 1] * f
        d0 = unit(joints[i + 1] - joints[i])
        near = min(max(int(round(s)), 1), len(joints) - 2)
        d = unit(d0 + (unit(joints[near + 1] - joints[near]) + unit(joints[near] - joints[near - 1])) * 0.8)
        front = unit(np.cross(d, V(1, 0, 0)))
        ring = [(0.55, ahead), (1, ahead * 0.35), (0.86, -behind * 0.55), (0.42, -behind), (-0.42, -behind), (-0.86, -behind * 0.55), (-1, ahead * 0.35), (-0.55, ahead)]
        rings.append(np.array([q + V(half * u, 0, 0) + front * v for u, v in ring]))
        # Whole joints follow both bones.
        weights.append({names[i]: 1 - f, names[i + 1]: f} if i < len(names) - 1 else names[-1])
    m.loft("neck", rings, weights)
    h = r.at["head"]
    sec = lambda z, top, bot, half, more=None: section(h[2] + z, h[1] + top, h[1] + bot, half, **(more or {}))
    m.loft("head", [sec(*s) for s in b.skull], ["head"] * len(b.skull))
    m.loft("jaw", [sec(*s) for s in b.jaw], [{"jaw": 0.55, "head": 0.45}] + ["jaw"] * (len(b.jaw) - 1))
    if b.nose:
        m.loft("nose", [sec(*s) for s in b.nose], ["head"] * len(b.nose))
    for x in (-1, 1):
        plane = [h + V(q[0] * x, q[1], q[2]) for q in b.eye]
        eye(m, r, x, plane, at=b.eye_at, cols=b.eye_size[0], rows=b.eye_size[1])
    for side in ("l", "r"):
        leaf_ear(m, r, side, b.ear[1], b.ear[2], b.ear[3])
    if len(b.tail) > 1:
        pts = [V(0, *t) for t in b.tail]
        limb(m, "tail", pts, [f"tail{i + 1}" for i in range(len(b.tail) - 1)], b.tail_wide)
    if b.extra:
        b.extra(m, r)
    face, vert = len(m.faces), len(m.verts)
    q = [r.at[f"fr_{n}"] for n in ("scapula", "upper", "lower", "foot", "toe")]
    q[0] = V(b.x * 0.75, *b.scapula)
    limb(m, "fr_leg", q, [f"fr_{n}" for n in ("scapula", "upper", "lower", "foot")], b.fore_limb)
    q = [r.at[f"hr_{n}"] for n in ("upper", "lower", "foot", "toe")]
    limb(m, "hr_leg", q, [f"hr_{n}" for n in ("upper", "lower", "foot")], b.hind_limb)
    for leg in ("fr", "hr"):
        hoof(m, r, leg, b.hoof, high=b.hoof_high, long=b.hoof * 1.75, back=b.hoof * 1.05, cleft=b.cleft)
    m.mirror(face, vert)
    return m


def lying(drop, tuck=1.0, neck=0.0, head=0.0, turned=40):
    """Down with its legs folded under it, its head turned back along its flank."""
    lies = pose(y=-drop, chest__pitch=2, neck__pitch=neck, neck__yaw=turned, head__pitch=head, head__yaw=turned * 1.6, lids=1, ears=14, arch=6, pelvis__roll=-5, tail__lift=-10)
    for f, x, z in (("fl", -0.03, -0.06), ("fr", 0.03, -0.01)):
        # The cannon folded back beneath the forearm.
        lies.update({f"{f}.free": 1.0, f"{f}.upper": 52 * tuck, f"{f}.lower": -138 * tuck, f"{f}.heel": -4 if f == "fl" else 60, f"{f}.toe": -20})
    for f, z in (("hl", -0.02), ("hr", 0.0)):
        lies.update({f"{f}.free": 1.0, f"{f}.upper": 52 * tuck, f"{f}.lower": -112 * tuck, f"{f}.heel": 104 * tuck, f"{f}.toe": 10, f"{f}.spread": 8})
    return lies


def stand_of(c):
    return pose(c.stand, z=0, y=0, chest__pitch=0, pelvis__pitch=0, chest__yaw=0, jaw=0, ears=0, arch=0, head__roll=0, head__yaw=0, tail__lift=0, fl__y=0, fr__y=0, fl__heel=0, fr__heel=0, fl__toe=0, fr__toe=0, hl__heel=0, hr__heel=0)


def ram(c, neck=-52, tip=-58, name="ram"):
    """Head down, pawing back onto its hocks, then through whatever stands there."""
    s = stand_of(c)
    n, h = c.neck, c.head
    keys = [
        (0.0, s),
        (0.14, pose(z=0.05, y=-0.02, neck__pitch=n + 12, head__pitch=h + 8, ears=20, chest__pitch=3, fr__y=0.05, fr__heel=-26, fr__toe=-18)),
        (0.24, pose(z=0.07, y=-0.04, neck__pitch=n + neck * 0.6, head__pitch=h + tip * 0.6, ears=34, chest__pitch=-3, fr__y=0.07, fr__z=0.08, fr__heel=-50, fr__toe=-40)),
        (0.40, pose(z=0.11, y=-0.08, neck__pitch=n + neck, head__pitch=h + tip, ears=48, chest__pitch=-8, pelvis__pitch=2, arch=8, fr__y=0, fr__z=-0.03, fr__heel=0, fr__toe=0, fl__z=-0.05, hl__heel=0, hr__heel=0)),
        (0.52, pose(z=0.12, y=-0.09, neck__pitch=n + neck * 1.04, head__pitch=h + tip * 1.04, ears=50, chest__pitch=-9, pelvis__pitch=3, arch=10, fl__y=0, fr__y=0, hl__heel=-6, hr__heel=-6)),
        (0.60, pose(z=-0.16, y=-0.03, neck__pitch=n + neck * 0.9, head__pitch=h + tip * 0.8, chest__pitch=-2, pelvis__pitch=0, arch=-5, fl__y=0.08, fr__y=0.10, fl__z=-0.20, fr__z=-0.16, fl__heel=-30, fr__heel=-30, fl__toe=-20, fr__toe=-20, hl__heel=-34, hr__heel=-34)),
        (0.68, pose(z=-0.25, y=0.0, neck__pitch=n + neck * 0.35, head__pitch=h + 14, head__roll=7, chest__pitch=8, arch=-4, fl__y=0.05, fr__y=0.06, fl__z=-0.30, fr__z=-0.26, hl__heel=-36, hr__heel=-36)),
        (0.80, pose(z=-0.22, y=-0.05, neck__pitch=n + 4, head__pitch=h + 12, head__roll=-4, chest__pitch=2, arch=2, fl__y=0, fr__y=0, fl__heel=10, fr__heel=8, fl__toe=0, fr__toe=0, fl__z=-0.30, fr__z=-0.24, hl__heel=-24, hr__heel=-24, ears=30)),
        (1.05, pose(z=-0.09, y=-0.05, neck__pitch=n - 14, head__pitch=h - 12, head__roll=0, chest__pitch=-2, jaw=5, fl__z=-0.16, fr__z=-0.09, fl__heel=0, fr__heel=0, hl__heel=-5, hr__heel=-5, ears=18)),
        (1.45, s),
    ]
    return Clip(name, 1.45, False, keys, meta={"strike": 0.56, "recover": 0.80})


def pawing(c):
    """A forefoot scrapes the ground, twice, and a toss of the head."""

    def more(t):
        on = np.clip((t - 0.3) / 0.2, 0, 1) * np.clip((1.9 - t) / 0.2, 0, 1)
        a = 2 * np.pi * (t - 0.3) / 0.8
        up = max(0.0, np.sin(a))
        return {"fr.z": on * (-0.09 * np.cos(a)), "fr.y": on * 0.09 * up, "fr.heel": on * (-34 * up - 8), "fr.toe": on * -26 * up, "x": -0.02 * on, "chest.roll": 2 * on, "neck.pitch": on * 5 * np.sin(a * 2)}

    keys = [(0.0, pose(neck__pitch=0, head__pitch=0, ears=0)), (0.4, pose(neck__pitch=-20, head__pitch=-22, ears=16)), (1.8, pose(neck__pitch=-16, head__pitch=-18, ears=20)), (2.05, pose(neck__pitch=14, head__pitch=14, ears=0)), (2.5, pose(neck__pitch=0, head__pitch=0, ears=0))]
    return Clip("paw", 2.5, False, keys, more, dict(c.stand))


def clips(c: Carriage, walk=None, trot=None, gallop=None, more=()):
    out = actions.rest(c)
    out.append(actions.walk(c, **{**dict(duty=0.63, swing=0.8, nod=4.2, bob=0.006, neck=c.neck - 5, land=(12, 12), push=(-20, -22), fold=(-66, -32), lift=(0.09, 0.075)), **(walk or {})}))
    if trot is not None:
        out.append(actions.trot(c, **{**dict(neck=c.neck, tail=6, fold=(-78, -44), land=(14, 14), push=(-26, -32)), **trot}))
    out.append(actions.gallop(c, **{**dict(falls=TRANSVERSE, duty=0.22, neck=c.neck - 16, rock=0.85, spine=0.5, spring=1.2, tail=26, jaw=2, land=(20, 20), push=(-36, -42), fold=(-94, -56), ears=30), **(gallop or {})}))
    out += [f(c) for f in more]
    return [actions.sized(clip, c.k) for clip in out]
