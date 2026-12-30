"""Fighting and being hurt, leaping, falling, swimming. A blow's `strike` is when it lands:
before it comes the wind-up, stretched or squeezed to the weapon's own; the deepest of the
coil is held just before it."""

import numpy as np

from kit.actions import pose as P
from kit.anim import Clip, Gait, mirrored, wave

from .clips import FALLS, STAND, arms, breath, over, stepping
from .works import both

# On guard: side on, knees bent, the weapon up before the chest and the off arm (a shield on
# it) forward.
READY = P(
    STAND, hl__z=-0.13, hr__z=0.10, hl__yaw=12, hr__yaw=-34, hl__x=-0.02, hr__x=0.03, y=-0.050, pelvis__yaw=-14, chest__yaw=-20, chest__pitch=-6, head__yaw=9, head__pitch=0,
    ar__pitch=30, ar__out=12, ar__elbow=82, ar__fist=0.95, ar__aim=1, ar__up=58, ar__across=12, al__pitch=42, al__elbow=80, al__out=8, al__twist=26, al__fist=0.8, al__guard=1, al__face=34, al__tip=4,
)
SECONDS = 1.05


def blow(name, coil, held, hit, through, settle=None, strike=0.46, recover=0.64, seconds=SECONDS, base=READY, **meta):
    """Ready, drawn back (`coil`) and held a breath (`held`), across (`hit`) and past
    (`through`), then gathered in again."""
    keys = [(strike * 0.62, coil), (strike * 0.93, held), (strike + 0.050, hit), (strike + 0.120, through), (recover + 0.05, settle or through)]
    return over(name, seconds, False, keys, base, strike=strike, recover=recover, **meta)


def strikes():
    out = []
    # Fist: a straight right off the back foot.
    out.append(blow(
        "punch",
        P(READY, ar__pitch=-14, ar__elbow=118, ar__out=10, ar__aim=0, chest__yaw=-38, pelvis__yaw=-24, y=-0.075, z=0.045, al__elbow=70),
        P(READY, ar__pitch=-22, ar__elbow=122, ar__out=10, ar__aim=0, chest__yaw=-43, pelvis__yaw=-27, y=-0.082, z=0.055),
        P(READY, ar__pitch=84, ar__elbow=4, ar__out=-6, ar__aim=0, chest__yaw=32, pelvis__yaw=12, z=-0.13, y=-0.075, hr__heel=-28, hr__yaw=-10, chest__pitch=-14, al__pitch=6, al__elbow=112, head__yaw=-6),
        P(READY, ar__pitch=82, ar__elbow=10, ar__out=-10, ar__aim=0, chest__yaw=35, pelvis__yaw=14, z=-0.135, y=-0.080, hr__heel=-30, hr__yaw=-10, chest__pitch=-15, al__pitch=4, al__elbow=112, head__yaw=-7),
        strike=0.40, recover=0.55, seconds=0.90,
    ))
    # Dagger: low, a quick stab upward.
    out.append(blow(
        "stab",
        P(READY, ar__pitch=-26, ar__elbow=88, ar__up=8, ar__across=6, chest__yaw=-34, y=-0.10, z=0.04, chest__pitch=-12),
        P(READY, ar__pitch=-32, ar__elbow=88, ar__up=6, ar__across=8, chest__yaw=-40, y=-0.12, z=0.05, chest__pitch=-14),
        P(READY, ar__pitch=62, ar__elbow=20, ar__out=-4, ar__up=16, ar__across=0, chest__yaw=28, pelvis__yaw=10, z=-0.17, y=-0.10, hl__z=-0.24, hr__heel=-32, hr__yaw=-12, chest__pitch=-18, al__pitch=-10, al__elbow=60),
        P(READY, ar__pitch=66, ar__elbow=16, ar__out=-6, ar__up=22, ar__across=0, chest__yaw=30, pelvis__yaw=11, z=-0.18, y=-0.10, hl__z=-0.24, hr__heel=-34, hr__yaw=-12, chest__pitch=-17, al__pitch=-12, al__elbow=60),
        strike=0.36, recover=0.50, seconds=0.82,
    ))
    # Sword: from over the right shoulder down across to the left hip.
    out.append(blow(
        "slash",
        P(READY, ar__pitch=108, ar__out=46, ar__elbow=88, ar__up=112, ar__across=30, ar__edge=0, chest__yaw=-46, pelvis__yaw=-28, chest__roll=-5, chest__pitch=4, y=-0.045, z=0.05, x=0.02, al__pitch=62, al__elbow=50, head__yaw=16),
        P(READY, ar__pitch=114, ar__out=52, ar__elbow=94, ar__up=126, ar__across=34, chest__yaw=-53, pelvis__yaw=-32, chest__roll=-6, chest__pitch=5, y=-0.055, z=0.06, x=0.025, al__pitch=64, al__elbow=48, head__yaw=20),
        P(READY, ar__pitch=66, ar__out=-2, ar__elbow=14, ar__up=6, ar__across=14, ar__edge=34, chest__yaw=18, pelvis__yaw=6, chest__roll=4, chest__pitch=-14, y=-0.100, z=-0.12, hl__z=-0.24, hr__heel=-22, hr__yaw=-14, al__pitch=8, al__elbow=70, head__yaw=0),
        P(READY, ar__pitch=26, ar__out=-34, ar__elbow=26, ar__up=-34, ar__across=66, ar__edge=52, chest__yaw=44, pelvis__yaw=20, chest__roll=6, chest__pitch=-20, y=-0.120, z=-0.13, hl__z=-0.24, hr__heel=-32, hr__yaw=-10, al__pitch=-12, al__elbow=66, head__yaw=-10),
    ))
    # Its like, back from the left: every other blow of a sword.
    out.append(blow(
        "slash_back",
        P(READY, ar__pitch=46, ar__out=-44, ar__elbow=96, ar__up=36, ar__across=112, ar__edge=-80, chest__yaw=34, pelvis__yaw=10, chest__pitch=-6, y=-0.08, z=0.02, head__yaw=-8, al__pitch=10, al__elbow=80),
        P(READY, ar__pitch=48, ar__out=-52, ar__elbow=104, ar__up=40, ar__across=126, ar__edge=-80, chest__yaw=42, pelvis__yaw=14, chest__pitch=-6, y=-0.09, z=0.03, head__yaw=-12, al__pitch=8, al__elbow=80),
        P(READY, ar__pitch=70, ar__out=12, ar__elbow=12, ar__up=2, ar__across=-6, ar__edge=-86, chest__yaw=-6, pelvis__yaw=-8, chest__pitch=-12, y=-0.10, z=-0.12, hl__z=-0.24, hr__heel=-20, al__pitch=24),
        P(READY, ar__pitch=52, ar__out=62, ar__elbow=24, ar__up=14, ar__across=-78, ar__edge=-70, chest__yaw=-40, pelvis__yaw=-22, chest__pitch=-10, y=-0.09, z=-0.12, hl__z=-0.24, hr__heel=-12, al__pitch=48, al__elbow=60, head__yaw=14),
    ))
    # Axe and mace: right up over the head, a moment's hang, and the whole weight after it.
    out.append(blow(
        "chop_down",
        P(READY, ar__pitch=150, ar__out=16, ar__elbow=70, ar__up=124, ar__across=0, chest__yaw=-24, chest__pitch=12, y=0.0, z=0.06, hl__heel=-10, hr__heel=-8, al__pitch=70, al__elbow=34, head__pitch=6),
        P(READY, ar__pitch=160, ar__out=18, ar__elbow=84, ar__up=150, ar__across=0, chest__yaw=-28, chest__pitch=17, y=0.006, z=0.07, hl__heel=-12, hr__heel=-10, al__pitch=74, al__elbow=30, head__pitch=8),
        P(READY, ar__pitch=76, ar__out=-2, ar__elbow=10, ar__up=-2, ar__across=6, chest__yaw=14, pelvis__yaw=4, chest__pitch=-28, y=-0.135, z=-0.10, hl__z=-0.24, hr__heel=-24, al__pitch=-8, al__elbow=60, head__pitch=-4),
        P(READY, ar__pitch=40, ar__out=-6, ar__elbow=8, ar__up=-46, ar__across=10, chest__yaw=20, pelvis__yaw=6, chest__pitch=-42, y=-0.175, z=-0.09, hl__z=-0.24, hr__heel=-32, al__pitch=-26, al__elbow=50, head__pitch=-8),
        strike=0.52, recover=0.78, seconds=1.25,
    ))
    # Spear: both hands, drawn back along its length and driven out.
    held = P(READY, ar__pitch=-6, ar__out=12, ar__elbow=86, ar__up=4, ar__across=6, al__hold=1, al__along=0.42)
    out.append(blow(
        "thrust",
        P(held, ar__pitch=-34, ar__elbow=92, chest__yaw=-44, pelvis__yaw=-28, z=0.09, y=-0.075, al__along=0.44),
        P(held, ar__pitch=-40, ar__elbow=94, chest__yaw=-50, pelvis__yaw=-30, z=0.11, y=-0.085, al__along=0.46),
        P(held, ar__pitch=40, ar__elbow=36, ar__out=2, ar__up=2, ar__across=0, chest__yaw=10, pelvis__yaw=2, z=-0.20, y=-0.115, hl__z=-0.32, hr__heel=-30, hr__yaw=-20, chest__pitch=-16, al__along=0.20),
        P(held, ar__pitch=46, ar__elbow=28, ar__out=0, ar__up=2, ar__across=0, chest__yaw=14, pelvis__yaw=4, z=-0.215, y=-0.12, hl__z=-0.32, hr__heel=-34, hr__yaw=-20, chest__pitch=-17, al__along=0.16),
        strike=0.44, recover=0.62,
    ))
    # A guard's spear does for his cut too.
    guard = out[-1]
    out.append(Clip("guard.slash", guard.seconds, False, guard.poses, guard.fn, guard.base, {}, dict(guard.meta)))
    # Sling: whirled over the head and let go.
    whirl = lambda t: {"ar.across": 720 * np.clip(t / 0.62, 0, 1) ** 1.4}
    out.append(over("sling", 1.2, False, [(0.16, P(READY, ar__pitch=148, ar__out=22, ar__elbow=40, ar__up=8, ar__across=0, chest__pitch=6)), (0.60, P(READY, ar__pitch=150, ar__out=26, ar__elbow=48, ar__up=8, ar__across=0, chest__yaw=-34, chest__pitch=8, z=0.05)), (0.68, P(READY, ar__pitch=96, ar__out=0, ar__elbow=6, ar__up=6, ar__across=0, chest__yaw=24, chest__pitch=-14, z=-0.10, hr__heel=-22)), (0.80, P(READY, ar__pitch=46, ar__out=-18, ar__elbow=14, ar__up=-20, ar__across=0, chest__yaw=34, chest__pitch=-18, z=-0.11, hr__heel=-26))], P(READY), fn=whirl, strike=0.62, recover=0.80))
    return out


# The string at the corner of the mouth, the elbow up behind it in line with the arrow.
CHEEK = P(ar__ik=1, ar__x=0.085, ar__y=1.415, ar__z=0.030, ar__elbow_out=92, ar__fist=0.85)


def stances():
    out = [over("ready", 2.4, True, [(0.0, READY)], READY, fn=lambda t: {"y": 0.006 * np.sin(2 * np.pi * t / 1.2), "x": 0.006 * np.sin(2 * np.pi * t / 2.4)}, breathe=0.42)]
    out.append(over("sneak_idle", 3.0, True, [(0.0, P(STAND, y=-0.16, z=0.02, hl__z=-0.10, hr__z=0.10, hr__heel=-14, pelvis__pitch=-14, chest__pitch=-30, neck__pitch=14, head__pitch=-6, **{k.replace(".", "__"): v for k, v in both(pitch=22, elbow=48, out=12).items()}))], P(STAND)))
    # A shield up before the face; a weapon laid across to block without one.
    out.append(over("guard", 1.6, True, [(0.0, P(READY, al__pitch=58, al__elbow=62, al__out=-4, al__twist=40, al__reach=8, al__face=2, al__tip=6, chest__yaw=-14, chest__pitch=-10, y=-0.10, head__pitch=-5, ar__pitch=8, ar__elbow=88))], READY))
    out.append(over("guard_weapon", 1.6, True, [(0.0, P(READY, ar__pitch=64, ar__elbow=72, ar__out=4, ar__up=22, ar__across=78, al__pitch=62, al__elbow=78, al__out=2, al__twist=20, chest__yaw=-8, chest__pitch=-10, y=-0.09))], READY))
    out.append(over("guard_spear", 1.6, True, [(0.0, P(READY, ar__pitch=16, ar__elbow=74, ar__up=14, ar__across=4, al__hold=1, al__along=0.40, chest__yaw=-26, chest__pitch=-14, y=-0.13, hl__z=-0.24, hr__z=0.16))], READY))
    # A blow taken on it.
    out.append(over("block", 0.42, False, [(0.05, P(z=0.055, chest__pitch=9, al__elbow=22, ar__elbow=8, head__pitch=5, y=-0.03)), (0.16, P(z=0.045, chest__pitch=6, al__elbow=14, ar__elbow=5, y=-0.02))], {}, additive=True))
    # The bow: raised and drawn to the cheek over the wind-up, held, loosed.
    side = P(STAND, hl__z=-0.13, hr__z=0.12, hl__yaw=-10, hr__yaw=-70, y=-0.030, pelvis__yaw=-62, chest__yaw=-76, head__yaw=36, al__fist=0.9, ar__fist=0.7, al__guard=0)
    aim = P(side, al__pitch=84, al__out=72, al__elbow=2, al__aim=1, al__up=0, al__across=0, al__edge=0)
    out.append(over("draw", 1.6, False, [
        (0.0, P(side, CHEEK, al__pitch=30, al__out=20, al__elbow=30, al__aim=1, al__up=-40, ar__x=0.10, ar__y=1.10, ar__z=-0.24, ar__elbow_out=30)),
        (0.30, P(aim, CHEEK, ar__x=0.0, ar__y=1.355, ar__z=-0.40, ar__elbow_out=60)), (0.90, P(aim, CHEEK, chest__pitch=3)), (1.6, P(aim, CHEEK, chest__pitch=3))], P(STAND), drawn=0.90, ends=False))
    out.append(over("loose", 0.7, False, [(0.0, P(aim, CHEEK)), (0.06, P(aim, CHEEK, ar__x=0.13, ar__z=0.16, ar__fist=0.2, chest__yaw=-82, al__up=5)), (0.30, P(aim, CHEEK, ar__x=0.14, ar__y=1.36, ar__z=0.14, ar__fist=0.3)), (0.70, P(STAND, ar__ik=0.0, ar__x=0.14, ar__y=1.20, ar__z=0.06, ar__elbow_out=60))], P(STAND), ends=False))
    return out


def hurt():
    out = []
    left = over("flinch_l", 0.46, False, [(0.06, P(chest__roll=-12, chest__yaw=-12, chest__pitch=-7, head__roll=-14, head__pitch=-10, x=0.040, y=-0.030, al__pitch=14, al__elbow=26, ar__out=10, brows__y=-0.006, lids=0.8)), (0.18, P(chest__roll=-7, chest__yaw=-7, chest__pitch=-5, head__roll=-6, x=0.026, y=-0.020, al__elbow=14, ar__out=6, lids=0.0))], {}, additive=True)
    out += [left, mirrored(left, "flinch_r")]
    dazed = lambda t: {"x": 0.040 * np.sin(2 * np.pi * t / 1.2), "chest.roll": 7 * np.sin(2 * np.pi * t / 1.2 + 0.5), "head.roll": 13 * np.sin(2 * np.pi * t / 1.2 - 0.4), "head.yaw": 10 * np.cos(2 * np.pi * t / 1.2)}
    out.append(over("stagger", 2.4, True, [(0.0, P(STAND, y=-0.07, chest__pitch=-13, head__pitch=-14, hl__x=-0.07, hr__x=0.07, al__pitch=16, al__out=22, ar__out=22, al__elbow=34, ar__elbow=34, al__fist=0.1, ar__fist=0.1, lids=0.6))], P(STAND), fn=dazed))
    # Killed: struck back, the knees go, down onto its side and still.
    struck = P(z=0.06, chest__pitch=14, head__pitch=18, al__pitch=34, ar__pitch=28, al__out=26, ar__out=24, brows__y=0.01, mouth__size=0.1)
    knees = P(y=-0.40, z=0.05, chest__pitch=-16, chest__roll=6, head__pitch=-22, hl__z=0.12, hr__z=0.10, hl__heel=-66, hr__heel=-66, al__pitch=10, ar__pitch=6, al__out=8, ar__out=10, al__elbow=26, ar__elbow=20, lids=0.7, mouth__size=0.0, all__roll=4)
    down = dict(knees)
    down.update({"all.roll": 84, "all.x": 0.24, "all.y": 0.10, "chest.roll": 4, "chest.pitch": -8, "head.pitch": -14, "head.roll": 12, "al.pitch": 58, "al.out": 6, "ar.pitch": 34, "al.elbow": 44, "ar.elbow": 40, "y": -0.38, "lids": 1.0})
    settled = dict(down)
    settled.update({"all.roll": 88, "all.y": 0.085, "al.pitch": 66, "head.roll": 16})
    # Down, the feet go with the body rather than stand.
    d = over("death_l", 1.5, False, [(0.10, struck), (0.42, knees), (0.80, down), (0.90, P(down, all__roll=80, all__y=0.115)), (1.02, settled), (1.5, settled)], P(STAND), landed=0.80, ends=False)
    out += [d, mirrored(d, "death_r")]
    return out


def leaps():
    out = []
    # Off the ground, thighs up, arms thrown; a held shape for the way down.
    out.append(over("jump", 0.62, False, [
        (0.0, P(STAND, y=-0.10, chest__pitch=-14, al__pitch=-34, ar__pitch=-34, al__elbow=30, ar__elbow=30)),
        (0.10, P(STAND, y=0.03, chest__pitch=-4, al__pitch=60, ar__pitch=44, al__elbow=52, ar__elbow=52, al__out=14, ar__out=14, hl__heel=-40, hr__heel=-44, hl__y=0.03, hr__y=0.02)),
        (0.30, P(STAND, y=0.05, chest__pitch=-8, al__pitch=74, ar__pitch=30, al__elbow=60, ar__elbow=56, al__out=20, ar__out=22, hl__y=0.30, hl__z=-0.18, hl__heel=-28, hr__y=0.12, hr__z=0.16, hr__heel=-62)),
        (0.62, P(STAND, y=0.04, chest__pitch=-6, al__pitch=56, ar__pitch=36, al__elbow=46, ar__elbow=46, al__out=30, ar__out=32, hl__y=0.22, hl__z=-0.13, hl__heel=-22, hr__y=0.12, hr__z=0.10, hr__heel=-48))], P(STAND), ends=False))
    flap = lambda t: {"al.out": 9 * np.sin(2 * np.pi * t / 0.5), "ar.out": -9 * np.sin(2 * np.pi * t / 0.5), "hl.z": 0.03 * np.sin(2 * np.pi * t / 0.5), "hr.z": -0.03 * np.sin(2 * np.pi * t / 0.5)}
    out.append(over("fall", 1.0, True, [(0.0, P(STAND, y=0.03, chest__pitch=-10, al__pitch=44, ar__pitch=40, al__out=58, ar__out=60, al__elbow=34, ar__elbow=34, al__fist=0.0, ar__fist=0.0, hl__y=0.16, hl__z=-0.10, hl__heel=-24, hr__y=0.10, hr__z=0.10, hr__heel=-44, head__pitch=-8, cape1__pitch=34, cape2__pitch=20, brows__y=0.008))], P(STAND), fn=flap))
    out.append(over("land", 0.50, False, [(0.0, P(STAND, y=-0.05)), (0.07, P(STAND, y=-0.23, chest__pitch=-28, pelvis__pitch=-8, head__pitch=-4, al__pitch=22, ar__pitch=22, al__out=30, ar__out=30, al__elbow=36, ar__elbow=36)), (0.22, P(STAND, y=-0.13, chest__pitch=-16, al__out=14, ar__out=14))], P(STAND), ends=True))
    # A low quick step to a side, a shoulder dropped into it.
    out.append(over("dodge", 0.44, False, [(0.05, P(READY, y=-0.15, chest__pitch=-18)), (0.16, P(READY, y=-0.22, chest__pitch=-34, chest__roll=10, pelvis__pitch=-10, hl__y=0.10, hr__y=0.06, hl__heel=-20, hr__heel=-40, al__pitch=52, ar__pitch=30, al__elbow=96, ar__elbow=90)), (0.30, P(READY, y=-0.17, chest__pitch=-22))], READY))
    # Swimming: laid out along the way, arms round in turn, a flutter from the hips.
    def crawl(t):
        p = t / 1.4
        o = {"all.pitch": -72, "all.y": 0.55, "all.z": 0.62, "chest.yaw": 14 * np.sin(2 * np.pi * p), "chest.roll": 0, "head.pitch": 46, "neck.pitch": 10, "y": 0.02 * np.sin(4 * np.pi * p)}
        for a, off in (("al", 0.0), ("ar", 0.5)):
            q = (p + off) % 1.0
            o[f"{a}.pitch"] = 176 - 360 * q if q < 0.5 else 176 - 180 - 360 * (q - 0.5)
            o[f"{a}.elbow"] = 12 + 58 * np.sin(np.pi * q) ** 2
            o[f"{a}.out"] = 12
            o[f"{a}.fist"] = 0
        for f, s in (("hl", 1), ("hr", -1)):
            kick = np.sin(2 * np.pi * p * 3) * s
            o.update({f"{f}.free": 1, f"{f}.upper": 14 * kick, f"{f}.lower": -14 - 12 * kick, f"{f}.heel": -34, f"{f}.toe": -10})
        return o

    out.append(Clip("swim", 1.4, True, [], crawl, {}, {}, {"stride": 1.9}))
    def tread(t):
        a = 2 * np.pi * t / 1.6
        o = {"y": 0.02 * np.sin(2 * a), "chest.pitch": -8, "head.pitch": 6, "al.pitch": 58, "ar.pitch": 58, "al.out": 34 + 22 * np.sin(a), "ar.out": 34 + 22 * np.sin(a), "al.elbow": 40, "ar.elbow": 40, "al.wrist": 12 * np.cos(a), "ar.wrist": 12 * np.cos(a), "al.fist": 0, "ar.fist": 0}
        for f, s in (("hl", 0), ("hr", np.pi)):
            o.update({f"{f}.free": 1, f"{f}.upper": 24 + 20 * np.sin(a + s), f"{f}.lower": -42 - 26 * np.cos(a + s), f"{f}.heel": -20, f"{f}.spread": 8})
        return o

    out.append(Clip("tread", 1.6, True, [], tread))
    # Up a ladder, hand over hand.
    def climb(t):
        p = t / 1.0
        o = {"chest.pitch": -4, "head.pitch": 12, "x": 0.02 * np.sin(2 * np.pi * p), "chest.roll": 4 * np.sin(2 * np.pi * p), "z": 0.04}
        for a, f, s in (("al", "hr", 1), ("ar", "hl", -1)):
            k = np.sin(2 * np.pi * p) * s
            o.update({f"{a}.pitch": 118 + 34 * k, f"{a}.elbow": 62 - 30 * k, f"{a}.fist": 0.9, f"{a}.out": 2})
            o.update({f"{f}.z": -0.17, f"{f}.y": 0.24 + 0.16 * k, f"{f}.heel": -6})
        return o

    out.append(Clip("climb", 1.0, True, [], climb))
    return out


def clips():
    return [*strikes(), *stances(), *hurt(), *leaps()]
