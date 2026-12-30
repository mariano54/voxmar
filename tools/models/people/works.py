"""Resting, talking, working: what people do where they stand. A work clip's `hold` is the
piece the hand has while it plays."""

import numpy as np

from kit.actions import pose as P
from kit.anim import Clip, wave

from .clips import FALLS, STAND, breath, over


def swing(t, period, keys):
    """Values round a loop of `period`: `keys` (share of it, value), eased."""
    from kit.anim import Track

    return Track([(k * period, v) for k, v in keys], period)(t % period)


def both(**k):
    """The same for both arms: `both(pitch=30)`."""
    return {f"{a}.{n}": v for a in ("al", "ar") for n, v in k.items()}


# --- Resting ------------------------------------------------------------------------------

# A stool's top; the seat of the breeches rests on it.
SEAT = 0.625
SIT = P(
    y=SEAT - 0.815, z=0.07, chest__pitch=-3, hl__x=-0.02, hr__x=0.02, hl__z=-0.37, hr__z=-0.31, hl__yaw=8, hr__yaw=-8,
    al__pitch=28, ar__pitch=28, al__elbow=42, ar__elbow=42, al__out=4, ar__out=4, al__twist=30, ar__twist=30, al__bend=10, ar__bend=10, al__fist=0.3, ar__fist=0.3,
)


def rests():
    out = [over("sit", 6.0, True, [(0.0, P(SIT, head__yaw=6, head__pitch=-4)), (2.6, P(SIT, head__yaw=5, head__pitch=-5)), (3.4, P(SIT, head__yaw=-8, head__pitch=0, chest__yaw=-3)), (5.4, P(SIT, head__yaw=-8, head__pitch=-1, chest__yaw=-3))], P(STAND, SIT))]
    ground = P(SIT, y=-0.70, z=0.10, hl__x=0.17, hr__x=-0.15, hl__z=-0.20, hr__z=-0.30, hl__yaw=62, hr__yaw=-62, hl__knee=-62, hr__knee=62, chest__pitch=-8, pelvis__pitch=4, al__pitch=30, ar__pitch=30, al__elbow=48, ar__elbow=48)
    out.append(over("sit_ground", 5.0, True, [(0.0, P(ground, head__pitch=-6)), (2.5, P(ground, head__pitch=-3, head__yaw=8))], P(STAND, ground)))
    # On its left side, curled up, its middle over the root: a bed is a block long.
    lie = {
        "all.roll": 88, "all.x": 1.08, "all.y": 0.155, "chest.pitch": -14, "pelvis.pitch": 12, "neck.pitch": 4, "head.pitch": -18, "head.roll": -4, "lids": 1.0,
        "al.pitch": 78, "al.elbow": 104, "al.twist": 20, "al.fist": 0.3, "ar.pitch": 52, "ar.elbow": 72, "ar.twist": 50, "ar.fist": 0.3, "ar.out": -4,
        "hl.free": 1, "hr.free": 1, "hl.upper": 74, "hl.lower": -88, "hr.upper": 60, "hr.lower": -96, "hl.heel": -10, "hr.heel": -10, "hr.spread": 6,
    }
    slow = lambda t: {"chest.pitch": 2.0 * np.sin(2 * np.pi * t / 4.5), "al.pitch": 2.0 * np.sin(2 * np.pi * t / 4.5), "mouth.size": 0.05 * max(np.sin(2 * np.pi * t / 4.5), 0)}
    out.append(Clip("sleep", 4.5, True, [], slow, lie))
    return out


# --- With each other ----------------------------------------------------------------------

def social():
    out = []
    # Talking: both hands say it, the head keeps time. Laid over the arms alone when seated.
    a = P(ar__pitch=26, ar__elbow=82, ar__out=10, ar__twist=10, ar__fist=0.1, ar__roll=-40, head__pitch=3, head__yaw=4, chest__yaw=5)
    b = P(ar__pitch=20, ar__elbow=70, ar__out=18, ar__twist=-8, ar__fist=0.05, ar__roll=-70, al__pitch=18, al__elbow=66, al__out=14, al__fist=0.1, al__roll=-60, head__pitch=-4, head__roll=4, chest__yaw=-3)
    c = P(al__pitch=30, al__elbow=88, al__out=8, al__twist=14, al__fist=0.6, ar__pitch=10, ar__elbow=40, head__pitch=2, head__yaw=-6, chest__yaw=-6)
    out.append(over("talk", 5.2, True, [(0.0, P(STAND, head__pitch=0)), (0.5, a), (1.1, P(a, ar__elbow=70, head__pitch=-3)), (1.7, b), (2.5, P(b, head__pitch=2, head__roll=-3)), (3.2, c), (3.8, P(c, al__elbow=74, head__pitch=-4)), (4.6, P(STAND, head__pitch=0))], lag={"head.pitch": 0.08}))
    chin = P(ar__pitch=34, ar__elbow=128, ar__twist=34, ar__out=-6, ar__fist=0.8, al__pitch=24, al__elbow=92, al__twist=62, al__out=-6, al__fist=0.5, head__pitch=-3, head__roll=5)
    out.append(over("listen", 5.0, True, [(0.0, chin), (1.6, P(chin, head__pitch=1)), (1.85, P(chin, head__pitch=-10)), (2.1, P(chin, head__pitch=0)), (2.35, P(chin, head__pitch=-9)), (2.7, P(chin, head__pitch=0)), (4.2, P(chin, head__roll=-3))]))
    up = P(ar__pitch=150, ar__out=26, ar__elbow=42, ar__twist=-20, ar__fist=0.0, chest__roll=-4, chest__yaw=6, head__roll=4, head__pitch=4, brows__y=0.010, y=0.004, hl__heel=-5, hr__heel=-5)
    shake = lambda t: {"ar.out": 17 * np.sin(2 * np.pi * 2.6 * (t - 0.3)) * float(np.clip((t - 0.25) / 0.12, 0, 1) * np.clip((1.45 - t) / 0.2, 0, 1)), "ar.bend": 14 * np.sin(2 * np.pi * 2.6 * (t - 0.36)) * float(0.25 < t < 1.4)}
    out.append(over("wave", 1.9, False, [(0.12, P(ar__pitch=10, ar__out=8, ar__elbow=40, y=-0.018, chest__roll=2)), (0.36, up), (1.40, up)], fn=shake, upper=True))
    out.append(over("bow", 1.9, False, [(0.55, P(chest__pitch=-34, pelvis__pitch=-14, z=0.05, neck__pitch=-8, head__pitch=-46, ar__pitch=48, ar__elbow=84, ar__twist=60, ar__out=0, al__pitch=-14, al__elbow=20, lids=1.0)), (0.95, P(chest__pitch=-35, pelvis__pitch=-14, z=0.05, neck__pitch=-8, head__pitch=-47, ar__pitch=48, ar__elbow=84, ar__twist=60, ar__out=0, al__pitch=-14, al__elbow=20, lids=1.0))]))
    nod = lambda t: {"head.pitch": -9 * np.sin(np.pi * np.clip(t / 0.7, 0, 1)) * np.abs(np.sin(2 * np.pi * t / 0.7))}
    out.append(over("nod", 0.9, False, [(0.1, P(head__pitch=2))], fn=nod, upper=True))
    # Goods held out in both hands, looked over, and handed across.
    hold = P(**{k.replace(".", "__"): v for k, v in both(pitch=26, elbow=84, out=-3, twist=22, fist=0.5, roll=-50).items()}, chest__pitch=-3, head__pitch=-18)
    give = P(**{k.replace(".", "__"): v for k, v in both(pitch=58, elbow=34, out=-6, twist=10, fist=0.25, roll=-60).items()}, chest__pitch=-13, head__pitch=2, z=-0.03, hl__heel=-6, brows__y=0.006)
    out.append(over("trade", 2.5, False, [(0.4, hold), (0.95, hold), (1.3, give), (1.75, give)], hold="bread"))
    cheer = lambda t: {"y": 0.09 * abs(np.sin(2 * np.pi * 1.5 * t)) * float(0.25 < t < 1.6)}
    high = P(**{k.replace(".", "__"): v for k, v in both(pitch=164, elbow=22, out=16, fist=1.0).items()}, head__pitch=12, mouth__size=0.10, brows__y=0.010, chest__pitch=5)
    out.append(over("cheer", 2.0, False, [(0.14, P(y=-0.06, al__pitch=20, ar__pitch=20)), (0.36, high), (1.0, P(high, al__pitch=140, ar__pitch=140)), (1.2, high), (1.6, high)], fn=cheer))
    # Startled by a monster or a blow, arms up before the face.
    out.append(over("cower", 1.2, True, [(0.0, P(**{k.replace(".", "__"): v for k, v in both(pitch=92, elbow=104, out=4, twist=30, fist=0.3).items()}, y=-0.09, chest__pitch=-14, head__pitch=-14, brows__y=0.010, hl__z=0.03, hr__z=-0.04))], fn=lambda t: {"chest.roll": 1.2 * np.sin(2 * np.pi * t * 5 / 1.2), "x": 0.003 * np.sin(2 * np.pi * t * 5 / 1.2)}))
    return out


# --- Work ---------------------------------------------------------------------------------

def _hammer():
    """Hammer on hot iron: up over the shoulder, held, and down; every fourth is a tap."""
    b = P(STAND, hl__z=-0.10, hr__z=0.08, y=-0.045, al__pitch=44, al__elbow=52, al__twist=18, al__fist=0.9, ar__fist=0.95, ar__aim=1, head__pitch=-24, chest__pitch=-9)
    up = P(ar__pitch=112, ar__elbow=104, ar__out=22, ar__up=118, chest__yaw=-16, chest__pitch=-4, chest__roll=-3, y=-0.030, x=0.014, head__yaw=8)
    down = P(ar__pitch=52, ar__elbow=46, ar__out=2, ar__up=-4, chest__yaw=11, chest__pitch=-17, chest__roll=3, y=-0.075, x=-0.014, head__yaw=-4)
    keys = []
    for i in range(3):
        o = i * 0.86
        keys += [(o, P(down, ar__pitch=62, ar__elbow=58, ar__up=18)), (o + 0.36, up), (o + 0.46, P(up, ar__pitch=116)), (o + 0.58, down), (o + 0.66, P(down, ar__pitch=60, ar__elbow=56, ar__up=12))]
    keys += [(2.74, P(down, ar__pitch=70, ar__elbow=62, ar__up=34)), (2.84, down), (2.94, P(down, ar__pitch=68, ar__elbow=62, ar__up=28)), (3.04, down)]
    return over("hammer", 3.3, True, keys, b, hold="hammer", beats=[0.58, 1.44, 2.30, 2.84, 3.04])


def _sweep():
    b = P(STAND, hl__z=-0.12, hr__z=0.09, hl__yaw=20, hr__yaw=-22, y=-0.03, ar__fist=0.95, ar__aim=1, al__fist=0.95, al__hold=1, al__along=-0.15, head__pitch=-26, chest__pitch=-8)
    far = P(ar__pitch=26, ar__elbow=40, ar__out=22, ar__up=-52, ar__across=-52, chest__yaw=-20, x=0.026, head__yaw=-14)
    near = P(ar__pitch=36, ar__elbow=38, ar__out=-6, ar__up=-54, ar__across=30, chest__yaw=20, x=-0.030, head__yaw=16)
    return over("sweep", 1.5, True, [(0.0, far), (0.62, near), (0.76, P(near, ar__up=-48, ar__elbow=46)), (1.2, P(far, ar__up=-44, ar__elbow=50))], b, hold="broom", beats=[0.35])


def _hoe():
    b = P(STAND, hl__z=-0.17, hr__z=0.10, y=-0.04, ar__fist=0.95, ar__aim=1, al__fist=0.95, al__hold=1, al__along=-0.17, head__pitch=-28, chest__pitch=-14)
    up = P(ar__pitch=84, ar__elbow=44, ar__out=4, ar__up=44, ar__across=-14, chest__pitch=2, chest__yaw=-10, y=-0.010, z=0.04, head__pitch=-14, hl__heel=-4)
    hit = P(ar__pitch=48, ar__elbow=18, ar__out=2, ar__up=-42, ar__across=-14, chest__pitch=-28, chest__yaw=-10, y=-0.085, z=-0.03, head__pitch=-34)
    drag = P(ar__pitch=14, ar__elbow=52, ar__out=8, ar__up=-46, ar__across=-16, chest__pitch=-20, chest__yaw=-16, y=-0.07, z=0.05, head__pitch=-32)
    return over("hoe", 2.1, True, [(0.0, drag), (0.55, up), (0.72, up), (0.92, hit), (1.05, hit), (1.65, drag)], b, hold="hoe", beats=[0.92])


def _fish():
    b = P(STAND, hl__z=-0.05, hr__z=0.05, ar__pitch=22, ar__elbow=62, ar__out=2, ar__aim=1, ar__up=34, ar__across=6, ar__fist=0.95, al__hold=1, al__along=-0.10, al__fist=0.9, chest__pitch=-3, head__pitch=-12)
    tug = P(ar__pitch=40, ar__elbow=88, ar__up=74, chest__pitch=9, z=0.05, head__pitch=-6)
    return over("fish", 7.0, True, [(0.0, P(ar__up=34)), (3.6, P(ar__up=36, head__yaw=5)), (3.72, P(ar__up=27, head__yaw=0)), (3.9, P(ar__up=36)), (4.6, P(ar__up=33)), (4.85, tug), (5.3, P(tug, chest__pitch=7)), (6.2, P(ar__up=34))], b, hold="rod", beats=[4.85])


def _knead():
    """Leaning into the dough with the heels of both hands, then folding it over."""
    b = P(STAND, hl__z=-0.10, hr__z=0.07, y=-0.03, head__pitch=-30, chest__pitch=-13, **{k.replace(".", "__"): v for k, v in both(fist=0.45, twist=26).items()})
    arms_ = lambda p, e, o: {k.replace(".", "__"): v for k, v in both(pitch=p, elbow=e, out=o, wrist=-10, bend=-20).items()}
    press = P(**arms_(52, 28, -6), chest__pitch=-24, y=-0.055, z=-0.035)
    back = P(**arms_(26, 72, 0), chest__pitch=-10, y=-0.02, z=0.015)
    fold = P(back, ar__pitch=46, ar__elbow=70, ar__out=-14, chest__yaw=8)
    return over("knead", 2.4, True, [(0.0, back), (0.42, press), (0.60, press), (1.0, back), (1.42, press), (1.60, press), (2.0, fold)], b, beats=[0.42, 1.42])


def _chop():
    b = P(STAND, hl__x=-0.05, hr__x=0.05, y=-0.04, ar__fist=0.95, al__fist=0.95, al__hold=1, al__along=-0.07, head__pitch=-26, chest__pitch=-12)
    up = P(ar__pitch=128, ar__elbow=92, ar__out=8, ar__twist=22, ar__wrist=28, al__along=0.10, chest__pitch=10, y=-0.005, hl__heel=-6, hr__heel=-6, head__pitch=-14)
    down = P(ar__pitch=46, ar__elbow=26, ar__out=-6, ar__twist=22, ar__wrist=-30, chest__pitch=-36, pelvis__pitch=-12, y=-0.115, z=0.05, head__pitch=-34)
    return over("chop", 2.0, True, [(0.0, P(down, ar__elbow=36)), (0.66, up), (0.80, up), (0.98, down), (1.20, down), (1.5, P(down, ar__elbow=44, chest__pitch=-28))], b, hold="axe", beats=[0.98])


def _tend():
    """On one knee, hands in the soil."""
    k = P(STAND, y=-0.40, z=0.02, hl__z=-0.24, hr__z=0.20, hr__heel=-58, hr__toe=0, chest__pitch=-26, pelvis__pitch=-8, head__pitch=-36, **{a.replace(".", "__"): v for a, v in both(pitch=58, elbow=24, out=-2, twist=16, fist=0.6).items()})
    dig = lambda t: {"ar.pitch": 9 * np.sin(2 * np.pi * t / 0.8), "ar.elbow": 12 * np.sin(2 * np.pi * t / 0.8 + 1), "al.pitch": -7 * np.sin(2 * np.pi * t / 0.8), "chest.roll": 2 * np.sin(2 * np.pi * t / 0.8)}
    return over("tend", 4.8, True, [(0.0, P(k)), (3.2, P(k)), (3.6, P(k, chest__pitch=-8, head__pitch=2, head__yaw=16, ar__pitch=40)), (4.3, P(k, chest__pitch=-8, head__pitch=2, head__yaw=16, ar__pitch=40))], k, fn=dig)


def _scrape():
    """A hide on the beam, both hands on the knife, long strokes away."""
    b = P(STAND, hl__z=-0.12, hr__z=0.09, y=-0.05, head__pitch=-34, chest__pitch=-20, **{a.replace(".", "__"): v for a, v in both(fist=0.95, twist=36).items()})
    arms_ = lambda p, e: {k.replace(".", "__"): v for k, v in both(pitch=p, elbow=e, out=0).items()}
    return over("scrape", 1.5, True, [(0.0, P(**arms_(22, 74), chest__pitch=-14, z=0.02)), (0.7, P(**arms_(56, 16), chest__pitch=-32, z=-0.045, y=-0.075)), (0.85, P(**arms_(56, 18), chest__pitch=-31, z=-0.04, y=-0.07))], b, beats=[0.4])


def _wipe():
    """A cloth round a tabletop."""
    b = P(STAND, y=-0.03, head__pitch=-24, chest__pitch=-14, ar__pitch=46, ar__elbow=38, ar__fist=0.35, ar__bend=-18, al__pitch=-12, al__out=26, al__elbow=78, al__twist=40, al__fist=0.7)
    go = lambda t: {"ar.pitch": 10 * np.sin(2 * np.pi * t), "ar.out": 15 * np.cos(2 * np.pi * t), "chest.yaw": 5 * np.cos(2 * np.pi * t + 0.3), "x": 0.008 * np.cos(2 * np.pi * t)}
    return over("wipe", 4.0, True, [(0.0, P(head__yaw=0)), (2.4, P(head__yaw=0)), (2.9, P(head__yaw=24, head__pitch=-4)), (3.6, P(head__yaw=24, head__pitch=-4))], b, fn=go)


def _pray():
    b = P(STAND, head__pitch=-22, chest__pitch=-5, lids=1.0, **{a.replace(".", "__"): v for a, v in both(pitch=36, elbow=104, out=-9, twist=20, fist=0.0).items()})
    raised = P(**{a.replace(".", "__"): v for a, v in both(pitch=104, elbow=52, out=22, fist=0.05, twist=0).items()}, head__pitch=18, chest__pitch=5, lids=0.0)
    return over("pray", 9.0, True, [(0.0, P(b)), (5.2, P(b)), (6.2, raised), (7.8, raised)], b, breathe=0.22)


def _dig():
    """A fork into the hay, and over the shoulder."""
    b = P(STAND, hl__z=-0.15, hr__z=0.10, y=-0.05, ar__fist=0.95, ar__aim=1, al__fist=0.95, al__hold=1, al__along=-0.20, head__pitch=-22, chest__pitch=-14)
    low = P(ar__pitch=40, ar__elbow=16, ar__out=4, ar__up=-34, ar__across=-12, chest__pitch=-28, chest__yaw=-10, y=-0.10, z=-0.02)
    lift = P(ar__pitch=44, ar__elbow=44, ar__out=6, ar__up=22, ar__across=-10, chest__pitch=-4, chest__yaw=-12, y=-0.02, z=0.03, head__pitch=-6)
    toss = P(ar__pitch=70, ar__elbow=46, ar__out=0, ar__up=58, ar__across=34, chest__pitch=6, chest__yaw=26, y=-0.01, head__yaw=14, head__pitch=2)
    return over("pitch", 2.6, True, [(0.0, P(lift, ar__up=10)), (0.55, low), (0.75, P(low, z=-0.06)), (1.3, lift), (1.65, toss), (1.85, toss)], b, hold="fork", beats=[0.75])


def _carry():
    """Both arms round what is before it: only the arms, over any step."""
    b = P(STAND, chest__pitch=4, **{a.replace(".", "__"): v for a, v in both(pitch=20, elbow=78, out=8, twist=30, fist=0.5, roll=-30).items()})
    return over("carry", 3.0, True, [(0.0, P(b))], b, hold="basket", upper=True)


def _hand_to_mouth(name, hold, seconds, bites):
    b = P(STAND, ar__fist=0.7)
    at = P(ar__pitch=56, ar__elbow=118, ar__out=-4, ar__twist=30, ar__wrist=20, head__pitch=-6 if name == "eat" else 12)
    keys = [(0.32, at)]
    for i in range(1, bites):
        keys += [(0.32 + i * 0.45 - 0.2, P(at, ar__pitch=48, ar__elbow=108, head__pitch=-2 if name == "eat" else 14)), (0.32 + i * 0.45, at)]
    chew = lambda t: {"mouth.size": 0.10 * max(np.sin(2 * np.pi * 3.2 * t), 0) * float(0.25 < t < seconds - 0.3)}
    return over(name, seconds, False, keys, b, fn=chew if name == "eat" else None, hold=hold, upper=True)


def _mine():
    """A block being broken, one-handed: the shoulder back and the arm down on it, over and
    over, as a player at work does it. The legs are their own."""
    up = P(ar__pitch=128, ar__elbow=62, ar__out=10, ar__twist=10, ar__aim=1, ar__up=118, ar__fist=1.0, chest__pitch=4, chest__yaw=-12, al__pitch=16, al__elbow=34, head__pitch=-4)
    down = P(ar__pitch=52, ar__elbow=22, ar__out=2, ar__twist=6, ar__aim=1, ar__up=-6, ar__fist=1.0, chest__pitch=-14, chest__yaw=10, al__pitch=2, al__elbow=26, head__pitch=2)
    return over("mine", 0.62, True, [(0.0, down), (0.10, P(down, ar__pitch=56, ar__up=8)), (0.40, up), (0.46, up), (0.56, down)], beats=[0.56], upper=True)


def _hold():
    """Something in the right hand, shown rather than let hang."""
    b = P(STAND, ar__pitch=10, ar__out=12, ar__elbow=46, ar__twist=4, ar__aim=1, ar__up=50, ar__across=10, ar__fist=0.95)
    return over("hold", 3.0, True, [(0.0, P(b))], b)


def _lean():
    """On a staff, both hands over its head, watching."""
    b = P(STAND, hl__z=-0.02, hr__z=0.05, ar__pitch=30, ar__elbow=74, ar__out=2, ar__twist=22, ar__aim=1, ar__up=86, ar__fist=0.95, al__hold=1, al__along=0.10, al__fist=0.8, chest__pitch=-8, head__pitch=2)
    return over("lean", 8.0, True, [(0.0, P(b, head__yaw=14)), (3.0, P(b, head__yaw=16)), (4.0, P(b, head__yaw=-16, x=-0.012)), (7.0, P(b, head__yaw=-14, x=-0.012))], b)


def _guard():
    """At his post, the spear's butt on the ground."""
    b = P(STAND, hl__x=-0.03, hr__x=0.03, ar__pitch=24, ar__out=20, ar__elbow=72, ar__aim=1, ar__up=89, ar__fist=0.95, al__pitch=-16, al__out=30, al__elbow=70, al__twist=36, al__fist=0.8, chest__pitch=3, head__pitch=2)
    return over("guard.idle", 9.0, True, [(0.0, P(b, head__yaw=0)), (2.0, P(b, head__yaw=0)), (2.7, P(b, head__yaw=30)), (4.6, P(b, head__yaw=32)), (5.4, P(b, head__yaw=-28, x=-0.016)), (7.6, P(b, head__yaw=-30, x=-0.016))], b, still=True)


def _staff():
    """Going about with a staff: upright beside them as they stand, and planted at every other
    step."""
    from kit.anim import Gait

    from .clips import feet, walk

    arm = P(ar__pitch=22, ar__out=16, ar__elbow=78, ar__twist=0, ar__aim=1, ar__up=88, ar__across=0, ar__fist=0.95)
    b = P(STAND, arm, hl__z=-0.02, hr__z=0.02)
    stand = over("staff.idle", 8.4, True, [(0.0, P(b, head__yaw=4, x=0.018)), (2.8, P(b, head__yaw=6, x=0.018, chest__roll=2)), (3.8, P(b, head__yaw=-22, x=-0.016, chest__roll=-2)), (5.6, P(b, head__yaw=-24, x=-0.016, chest__roll=-2)), (6.4, P(b, head__yaw=18, x=0.010))], b, still=True)
    step = walk()
    inner = step.fn

    def go(t):
        o = inner(t)
        p = (t / step.seconds) % 1.0
        # Set down with the left foot, ahead; pushed on past, and swung through.
        s = np.cos(2 * np.pi * (p - 0.02))
        o.update({k: v for k, v in arm.items()})
        o.update({"ar.pitch": 30 + 17 * s, "ar.elbow": 62 - 6 * s, "ar.up": 85 - 11 * np.cos(2 * np.pi * (p - 0.10)), "ar.out": 14})
        return o

    return [stand, Clip("staff.walk", step.seconds, True, [], go, {}, {}, dict(step.meta))]


def _elder():
    """Stooped over a stick."""
    b = P(STAND, y=-0.045, chest__pitch=-24, pelvis__pitch=4, neck__pitch=6, head__pitch=-4, ar__pitch=38, ar__elbow=64, ar__out=4, ar__aim=1, ar__up=82, ar__fist=0.95, al__pitch=-24, al__elbow=74, al__out=12, al__twist=50, al__fist=0.4)
    shaking = lambda t: {"head.yaw": 0.8 * np.sin(2 * np.pi * 3 * t), "ar.pitch": 0.5 * np.sin(2 * np.pi * 4 * t)}
    stand = over("elder.idle", 6.0, True, [(0.0, P(b, head__yaw=8)), (2.6, P(b, head__yaw=10)), (3.4, P(b, head__yaw=-10)), (5.4, P(b, head__yaw=-8))], b, fn=shaking, still=True)
    from kit.anim import Gait

    from .clips import stepping

    g = Gait(stride=0.86, seconds=1.10, falls=FALLS, duty=(0.68, 0.68), lift=(0.035, 0.035), mid=(0, 0.0), narrow=0.008, land=(6, 6), push=(-16, -16), fold=(-10, -10))

    def body(p):
        # The stick goes down with the left foot.
        return {
            **{k: v for k, v in b.items() if not k.startswith("h") or k.startswith("head")}, "y": wave(p, 0.010, 0.33, 2, -0.062), "x": wave(p, -0.026, 0.32), "pelvis.roll": wave(p, -3, 0.27), "chest.roll": wave(p, 3, 0.27),
            "chest.yaw": wave(p, 4), "ar.pitch": 38 + 16 * np.cos(2 * np.pi * p), "ar.elbow": 60 - 10 * np.cos(2 * np.pi * p), "ar.up": 84 - 14 * np.cos(2 * np.pi * (p - 0.05)), "head.pitch": wave(p, 1.5, 0.1, 2, -4),
        }

    return [stand, stepping("elder.walk", g, body)]


def _strum():
    """The left hand up the neck, the right across the strings, a foot keeping time."""
    b = P(STAND, chest__pitch=2, chest__roll=3, al__pitch=52, al__elbow=112, al__out=32, al__twist=10, al__fist=0.6, ar__pitch=16, ar__elbow=92, ar__out=14, ar__twist=58, ar__fist=0.35, head__roll=6, head__pitch=-6, head__yaw=10)
    beat = lambda t: {"ar.elbow": 9 * np.sin(2 * np.pi * t * 2.5), "ar.bend": 12 * np.sin(2 * np.pi * t * 2.5), "x": 0.016 * np.sin(2 * np.pi * t * 0.625), "chest.roll": 3 * np.sin(2 * np.pi * t * 0.625), "head.roll": 5 * np.sin(2 * np.pi * t * 0.625 + 0.4), "hr.toe": 0, "hr.y": 0.022 * abs(np.sin(np.pi * t * 1.25)), "hr.heel": 9 * abs(np.sin(np.pi * t * 1.25)), "al.wrist": 5 * np.sin(2 * np.pi * t * 1.25)}
    return over("strum", 6.4, True, [(0.0, P(b)), (3.0, P(b, head__yaw=-4, head__pitch=4)), (5.0, P(b, head__yaw=14, al__elbow=104))], b, fn=beat, hold="lute")


def _child():
    b = P(STAND, al__out=8, ar__out=8, head__pitch=6)
    hop = lambda t: {"y": 0.02 * abs(np.sin(2 * np.pi * t / 1.2)), "chest.yaw": 9 * np.sin(2 * np.pi * t / 2.4), "al.pitch": 12 * np.sin(2 * np.pi * t / 2.4), "ar.pitch": -12 * np.sin(2 * np.pi * t / 2.4), "head.roll": 5 * np.sin(2 * np.pi * t / 2.4)}
    return over("child.idle", 4.8, True, [(0.0, P(b, head__yaw=0)), (2.0, P(b, head__yaw=20)), (3.6, P(b, head__yaw=-20))], b, fn=hop, breathe=0.42)


def clips():
    out = [*rests(), *social(), _hammer(), _sweep(), _hoe(), _fish(), _knead(), _chop(), _tend(), _scrape(), _wipe(), _pray(), _dig(), _carry(), _hand_to_mouth("eat", "bread", 2.0, 3), _hand_to_mouth("drink", "mug", 1.8, 2), _mine(), _lean(), _hold(), _strum(), _guard(), *_staff(), *_elder(), _child()]
    for clip in out:
        # Both hands taken up: what they go about with is set down.
        if clip.name in ("sit", "sit_ground", "sleep", "cower", "cheer", "hammer", "sweep", "hoe", "fish", "knead", "chop", "tend", "scrape", "wipe", "pray", "pitch", "carry", "strum"):
            clip.meta["busy"] = True
    return out
