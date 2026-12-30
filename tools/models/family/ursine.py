"""Bears: a mountain of a body with a hump over the shoulders, short thick legs flat on
their feet, a dished face; and they stand up."""

import numpy as np

from kit import actions
from kit.actions import Carriage, pose
from kit.anim import Clip
from kit.geom import Mesh, limb, section
from kit.parts import eye, paw, round_ear, tooth
from kit.rig import Rig
from kit.xf import V


def skeleton():
    r = Rig()
    r.bone("root", None, V(0, 0, 0), V(0, 0.1, 0))
    r.bone("pelvis", "root", V(0, 0.88, 0.46))
    r.bone("spine1", "pelvis", V(0, 0.90, 0.22))
    r.bone("spine2", "spine1", V(0, 0.90, -0.04))
    r.bone("chest", "spine2", V(0, 0.88, -0.28))
    r.bone("neck1", "chest", V(0, 0.98, -0.52))
    r.bone("neck2", "neck1", V(0, 1.00, -0.66))
    r.bone("head", "neck2", V(0, 1.01, -0.80))
    r.bone("jaw", "head", V(0, 0.905, -0.93), V(0, 0.88, -1.22))
    r.bone("lids", "head", V(0, 1.06, -0.86))
    for side, x in (("l", -1), ("r", 1)):
        r.bone(f"ear_{side}", "head", V(x * 0.165, 1.205, -0.83), V(x * 0.19, 1.32, -0.82))
    r.bone("tail1", "pelvis", V(0, 1.02, 0.72), V(0, 0.92, 0.80))
    for name, left in (("fl", True), ("fr", False)):
        r.leg(name, False, left, [(0.80, -0.38), (0.50, -0.27), (0.165, -0.33), (0.05, -0.385), (0.02, -0.53)], -0.225 if left else 0.225, scapula=(1.06, -0.32), parent="chest")
    for name, left in (("hl", True), ("hr", False)):
        r.leg(name, True, left, [(0.80, 0.46), (0.47, 0.335), (0.165, 0.50), (0.05, 0.40), (0.02, 0.27)], -0.225 if left else 0.225, parent="pelvis")
    r.lids = 0.155
    return r


def body(r):
    m = Mesh()
    sec = section
    rings = [
        sec(0.75, 1.03, 0.80, 0.13),
        sec(0.65, 1.12, 0.67, 0.27, tuck=0.8),
        sec(0.46, 1.185, 0.555, 0.355, tuck=0.84),
        sec(0.20, 1.17, 0.50, 0.395, tuck=0.86),
        sec(-0.06, 1.185, 0.47, 0.395, tuck=0.84),
        sec(-0.27, 1.30, 0.475, 0.370, flat=0.42, tuck=0.8),
        sec(-0.44, 1.335, 0.55, 0.325, flat=0.40, tuck=0.78),
        sec(-0.58, 1.27, 0.665, 0.27, flat=0.48, pitch=-6),
        sec(-0.71, 1.205, 0.75, 0.225, pitch=-6),
        sec(-0.80, 1.18, 0.80, 0.195, pitch=-4),
    ]
    w = [
        {"pelvis": 1}, {"pelvis": 1}, {"pelvis": 0.85, "spine1": 0.15}, {"spine1": 0.75, "spine2": 0.25}, {"spine2": 0.7, "chest": 0.3},
        {"chest": 1}, {"chest": 0.85, "neck1": 0.15}, {"neck1": 0.75, "chest": 0.25}, {"neck2": 0.7, "neck1": 0.3}, {"head": 0.5, "neck2": 0.5},
    ]
    m.loft("trunk", rings, w)
    # Shaggy locks: under the throat, along the belly, behind the thighs, over the hump.
    for z, y, half, dy, dz, bone in ((-0.62, 0.70, 0.13, -0.11, 0.05, "neck1"), (-0.40, 0.56, 0.16, -0.09, 0.08, "chest"), (-0.12, 0.49, 0.18, -0.06, 0.09, "spine2"), (0.14, 0.51, 0.18, -0.055, 0.09, "spine1")):
        m.tuft("shag", [V(-half, y, z), V(0, y + 0.03, z - 0.07), V(half, y, z), V(0, y + 0.03, z + 0.11)], V(0, y + dy, z + dz), bone)
    for z, y, h in ((-0.34, 1.30, 0.035),):
        m.tuft("trunk", [V(-0.11, y, z), V(0, y + 0.01, z - 0.10), V(0.11, y, z), V(0, y - 0.02, z + 0.08)], V(0, y + h, z + 0.12), "chest")
    skull(m, r)
    m.tuft("trunk", [V(-0.07, 1.03, 0.70), V(0.07, 1.03, 0.70), V(0.06, 0.90, 0.74), V(-0.06, 0.90, 0.74)], V(0, 0.90, 0.87), "tail1")
    face, vert = len(m.faces), len(m.verts)
    p = [r.at["fr_scapula"] + V(0.09, -0.03, 0), r.at["fr_upper"] + V(0.045, 0, 0), r.at["fr_lower"] + V(0.01, 0, 0), r.at["fr_foot"], r.at["fr_toe"]]
    limb(m, "fr_leg", p, ["fr_scapula", "fr_upper", "fr_lower", "fr_foot"], [
        (0.10, 0.08, 0.13, 0.11), (0.70, 0.125, 0.185, 0.18), (1.25, 0.125, 0.175, 0.17), (1.8, 0.112, 0.130, 0.145), (2.12, 0.104, 0.115, 0.125), (2.55, 0.098, 0.105, 0.115), (2.95, 0.098, 0.098, 0.105), (3.7, 0.108, 0.10, 0.10),
    ])
    paw(m, r, "fr", 0.125, high=0.135, long=0.175, heel=0.095, rise=0.10, claws=4, claw=0.085)
    p = [r.at["hr_upper"] + V(0.02, 0.11, 0.02), r.at["hr_lower"] + V(0.02, 0, 0), r.at["hr_foot"], r.at["hr_toe"]]
    limb(m, "hr_leg", p, ["hr_upper", "hr_lower", "hr_foot"], [
        (0.0, 0.08, 0.16, 0.15), (0.40, 0.145, 0.22, 0.215), (0.85, 0.135, 0.165, 0.20), (1.18, 0.115, 0.135, 0.155), (1.65, 0.098, 0.105, 0.12), (1.95, 0.095, 0.10, 0.115), (2.6, 0.10, 0.095, 0.095),
    ])
    paw(m, r, "hr", 0.120, high=0.115, long=0.155, heel=0.155, rise=0.10, claws=4, claw=0.055)
    m.mirror(face, vert)
    return m


def skull(m, r):
    c = r.at["head"]
    P = lambda x, y, z: c + V(x, y, z)
    sec = lambda z, top, bot, half, **k: section(c[2] + z, c[1] + top, c[1] + bot, half, **k)
    rings = [
        sec(0.05, 0.185, -0.17, 0.155),
        sec(-0.03, 0.225, -0.185, 0.225, up=0.62, low=0.36, tuck=0.94),
        sec(-0.13, 0.225, -0.175, 0.222, up=0.60, low=0.34, tuck=0.96),
        sec(-0.205, 0.185, -0.135, 0.180, flat=0.62, up=0.62, low=0.28, tuck=0.95),
        sec(-0.265, 0.070, -0.110, 0.108, flat=0.66, base=0.8, up=0.72, low=0.2, tuck=1.0),
        sec(-0.370, 0.045, -0.105, 0.098, flat=0.66, base=0.85, up=0.7, low=0.2, tuck=1.0),
        sec(-0.450, 0.040, -0.090, 0.076, flat=0.7, base=0.85, up=0.7, low=0.2, tuck=1.0),
    ]
    m.loft("head", rings, ["head"] * len(rings))
    m.loft("nose", [sec(-0.425, 0.050, -0.030, 0.052, flat=0.8, base=0.7), sec(-0.475, 0.042, -0.030, 0.044, flat=0.75, base=0.55)], ["head", "head"])
    jaw = [
        sec(-0.10, -0.105, -0.195, 0.150, flat=0.9, base=0.7, up=0.8),
        sec(-0.24, -0.100, -0.175, 0.098, flat=0.9, base=0.65, up=0.8),
        sec(-0.36, -0.100, -0.160, 0.078, flat=0.9, base=0.65, up=0.8),
        sec(-0.425, -0.092, -0.135, 0.058, flat=0.9, base=0.6, up=0.8),
    ]
    m.loft("jaw", jaw, [{"jaw": 0.6, "head": 0.4}, "jaw", "jaw", "jaw"])
    for x in (-1, 1):
        for z, long, w in ((-0.415, 0.046, 0.014), (-0.365, 0.025, 0.012), (-0.32, 0.025, 0.013)):
            tooth(m, P(x * 0.066, -0.095, z), P(x * 0.066, -0.095 - long, z + 0.006), w, "head")
        tooth(m, P(x * 0.050, -0.098, -0.39), P(x * 0.050, -0.052, -0.39), 0.012, "jaw")
        # A ruff of fur down each cheek.
        m.tuft("cheek", [P(x * 0.215, 0.03, -0.06), P(x * 0.20, -0.06, -0.13), P(x * 0.195, -0.15, -0.05), P(x * 0.16, -0.06, 0.04)], P(x * 0.265, -0.15, 0.10), "head")
        eye(m, r, x, (P(x * 0.180, 0.066, -0.205), P(x * 0.108, 0.020, -0.265), P(x * 0.171, -0.046, -0.205), P(x * 0.108, -0.074, -0.265)), at=((0.20, -0.08), (0.92, 0.0), (0.92, 0.66), (0.20, 0.58)), cols=2, rows=2)
    for side in ("l", "r"):
        round_ear(m, r, side, 0.082, 0.06, out=0.25)


# Asleep on its belly, its chin on its paws.
LIES = pose(y=-0.44, chest__pitch=-2, neck__pitch=-34, head__pitch=-6, head__roll=6, lids=1, ears=16, pelvis__roll=-6, arch=10)
for f, x, z in (("fl", 0.0, -0.13), ("fr", 0.02, -0.08)):
    LIES.update({f"{f}.x": x, f"{f}.z": z, f"{f}.heel": 60, f"{f}.toe": 0})
for f, x, z in (("hl", -0.08, -0.24), ("hr", 0.10, -0.26)):
    LIES.update({f"{f}.x": x, f"{f}.z": z, f"{f}.heel": 34, f"{f}.toe": 0})

# Forelegs hanging before it as it stands up.
HANG = {}
for f, up, low in (("fl", -38, 42), ("fr", -30, 34)):
    HANG.update({f"{f}.free": 1.0, f"{f}.upper": up, f"{f}.lower": low, f"{f}.heel": -34, f"{f}.toe": -10, f"{f}.spread": 6})
UPRIGHT = pose(HANG, y=0.035, z=0.02, pelvis__pitch=60, chest__pitch=69, neck__pitch=-46, hl__z=0.03, hr__z=-0.05, hl__x=-0.03, hr__x=0.03)


def clips():
    c = Carriage(
        neck=-10, head=-4, k=1.0, weight=4.0, lies=LIES, lying=0.36, middle=0.88, tail=0.5, turns=0.8, tears=0.8,
        feet={"fl.z": -0.05, "fr.z": 0.05, "hl.z": 0.07, "hr.z": -0.05},
        graze=pose(neck__pitch=-62, head__pitch=-40, chest__pitch=-9, y=-0.05, ears=8, fl__z=-0.10, fr__z=0.05),
        listens=pose(neck__pitch=14, head__pitch=6, chest__pitch=4, y=0.01, ears=-8),
    )
    out = actions.rest(c)
    add = out.append
    # A rolling walk, its head swinging low, its toes turned in.
    add(actions.walk(c, stride=1.10, seconds=1.10, duty=0.64, swing=1.9, nod=4.0, bob=0.012, neck=-26, lift=(0.10, 0.075), mid=(0.0, 0.0), land=(12, 10), push=(-22, -22), fold=(-46, -24), narrow=0.055))
    add(actions.gallop(c, stride=2.75, seconds=0.56, duty=0.25, neck=-26, rock=1.0, spine=0.75, spring=1.7, tail=6, jaw=7, ears=30, lift=(0.20, 0.17), narrow=0.07, falls={"hl": 0.0, "hr": 0.11, "fr": 0.42, "fl": 0.55}, land=(20, 16), push=(-34, -32), fold=(-70, -34), mid=(-0.04, -0.03)))

    # Up on its hind legs, roaring: keep off.
    def roaring(t):
        a = 2 * np.pi * t / 2.4
        q = np.sin(2 * np.pi * 13 * t)
        roar = max(0.0, np.sin(a)) ** 0.6
        o = {"jaw": 12 + 30 * roar + 1.8 * q * roar, "head.pitch": 13 * roar, "head.yaw": 11 * np.sin(a * 2 + 0.6), "neck.pitch": 7 * roar, "x": 0.03 * np.sin(a), "chest.roll": 3.5 * np.sin(a), "chest.pitch": 3 * roar + 0.5 * q * roar, "y": 0.008 * np.sin(2 * a), "ears": 26 * roar}
        for f, s in (("fl", 1), ("fr", -1)):
            o[f"{f}.upper"] = 9 * np.sin(a + s) + 16 * roar
            o[f"{f}.lower"] = 6 * np.sin(2 * a + s)
            o[f"{f}.spread"] = 14 * roar
        return o

    add(Clip("warn", 2.4, True, [(0.0, UPRIGHT)], roaring))

    # A swipe: half up, one great paw drawn back (the tell), and down across with all its
    # weight behind it.
    none = {f"{f}.{j}": 0.0 for f in ("fl", "fr") for j in ("free", "upper", "lower", "heel", "toe", "spread", "y")}
    stand = pose(c.stand, none, z=0, y=0, chest__pitch=0, pelvis__pitch=0, chest__yaw=0, pelvis__yaw=0, chest__roll=0, jaw=0, ears=0, arch=0, head__yaw=0, neck__yaw=0, hl__heel=0, hr__heel=0)
    raised = pose(
        fl__free=1, fl__upper=-6, fl__lower=26, fl__heel=-40, fl__spread=8, fr__free=1, fr__upper=62, fr__lower=-34, fr__heel=26, fr__toe=16, fr__spread=44,
    )
    claw = [
        (0.0, stand),
        (0.14, pose(z=0.07, y=-0.10, chest__pitch=-7, pelvis__pitch=2, neck__pitch=-22, head__pitch=4, ears=24, jaw=8, fl__free=0, fr__free=0, chest__yaw=0)),
        (0.38, pose(raised, z=0.10, y=-0.03, pelvis__pitch=34, chest__pitch=44, chest__yaw=-15, pelvis__yaw=-6, chest__roll=-9, neck__pitch=-34, head__pitch=2, head__yaw=9, jaw=26, ears=40, arch=4)),
        (0.56, pose(raised, z=0.11, y=-0.02, pelvis__pitch=38, chest__pitch=50, chest__yaw=-23, pelvis__yaw=-9, chest__roll=-12, neck__pitch=-38, head__pitch=0, head__yaw=15, jaw=36, ears=46, fr__upper=74, fr__lower=-44, fr__spread=54)),
        (0.62, pose(z=-0.06, y=-0.05, pelvis__pitch=26, chest__pitch=30, chest__yaw=0, pelvis__yaw=0, chest__roll=0, neck__pitch=-36, head__pitch=-4, head__yaw=0, jaw=42, fr__free=1, fr__upper=50, fr__lower=4, fr__heel=30, fr__spread=16, fl__free=1, fl__upper=6, fl__lower=8, hl__heel=-12, hr__heel=-12)),
        (0.675, pose(z=-0.24, y=-0.10, pelvis__pitch=8, chest__pitch=4, chest__yaw=19, pelvis__yaw=7, chest__roll=11, neck__pitch=-36, head__pitch=-9, head__yaw=-12, jaw=34, fr__free=1, fr__upper=10, fr__lower=10, fr__heel=-22, fr__toe=-10, fr__spread=-34, fl__free=0.4, fl__upper=0, fl__lower=0, fl__z=-0.26, fl__y=0.03, hl__heel=-24, hr__heel=-24)),
        (0.78, pose(z=-0.25, y=-0.16, pelvis__pitch=2, chest__pitch=-8, chest__yaw=23, pelvis__yaw=9, chest__roll=9, neck__pitch=-32, head__pitch=-10, head__yaw=-14, jaw=20, ears=36, fr__free=0, fr__upper=-10, fr__lower=0, fr__heel=0, fr__toe=0, fr__spread=0, fr__x=-0.16, fr__z=-0.24, fr__y=0.0, fl__free=0, fl__z=-0.28, fl__y=0, hl__heel=-22, hr__heel=-22)),
        (1.10, pose(z=-0.12, y=-0.09, chest__pitch=-7, chest__yaw=10, pelvis__yaw=4, chest__roll=3, neck__pitch=-34, head__pitch=-4, head__yaw=-4, jaw=14, ears=24, fr__x=-0.05, fr__z=-0.12, fl__z=-0.17, hl__heel=-6, hr__heel=-6)),
        (1.55, pose(stand, fr__x=0, neck__pitch=-16)),
    ]
    add(Clip("claw", 1.55, False, claw, meta={"strike": 0.60, "recover": 0.80}))
    return out
