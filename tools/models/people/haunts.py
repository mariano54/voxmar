"""How the dead move. A shambler is hung from its shoulders: the head lolls after the body, a
foot drags, nothing is in time with anything else. The hollow warden is all weight: every
step lands, and its great blow goes up slowly enough to be got out of the way of."""

import numpy as np

from kit.actions import pose as P
from kit.anim import Clip, Gait, wave

from .clips import FALLS, over, stepping
from .works import both

arms_ = lambda **k: {n.replace(".", "__"): v for n, v in both(**k).items()}

# --- The shambler -------------------------------------------------------------------------

HUNCH = P(
    y=-0.085, z=0.02, pelvis__pitch=-8, chest__pitch=-34, chest__roll=6, chest__yaw=-6, neck__pitch=-6, head__pitch=2, head__roll=20, head__yaw=6, mouth__size=0.0,
    hl__x=-0.02, hr__x=0.04, hl__yaw=16, hr__yaw=-34, hl__z=-0.04, hr__z=0.10,
    al__pitch=26, al__out=10, al__elbow=34, al__fist=0.35, al__twist=20, ar__pitch=40, ar__out=6, ar__elbow=8, ar__fist=0.25, ar__twist=30, ar__shrug=-10, al__shrug=8,
)


def _jerk(t, period, at, size, sharp=18.0):
    """A twitch once in `period`: there at once, and let go slowly."""
    u = (t - at) % period
    return size * np.exp(-u * 5.0) * (1 - np.exp(-u * sharp * 3))


def shambler():
    out = []

    def sway(t):
        a = 2 * np.pi * t / 6.4
        return {
            "x": 0.030 * np.sin(a), "chest.roll": 5 * np.sin(a + 0.4), "chest.pitch": 3 * np.sin(2 * a), "head.roll": 14 * np.sin(a - 0.7) + _jerk(t, 6.4, 3.9, -34), "head.yaw": 10 * np.sin(a * 2 + 1) + _jerk(t, 6.4, 3.9, 20),
            "al.pitch": 7 * np.sin(a - 0.9), "ar.pitch": 9 * np.sin(a - 1.3) + _jerk(t, 6.4, 1.2, 26), "ar.elbow": _jerk(t, 6.4, 1.2, 38), "ar.fist": _jerk(t, 6.4, 1.2, 0.6), "y": 0.010 * np.sin(2 * a),
        }

    out.append(Clip("shambler.idle", 6.4, True, [], sway, dict(HUNCH), {}, {"still": True}))
    # Listening: it stops dead, and only the head comes round.
    out.append(Clip("shambler.alert", 3.2, True, [], lambda t: {"head.yaw": 26 * np.sin(2 * np.pi * t / 3.2), "head.pitch": 2 * np.sin(4 * np.pi * t / 3.2)}, {**HUNCH, "chest.pitch": -20, "head.pitch": 10, "head.roll": 26, "al.elbow": 12}))

    def gait(name, stride, seconds, lean, reach, lift, lurch):
        g = Gait(stride=stride, seconds=seconds, falls={"hl": 0.0, "hr": 0.44}, duty=(0.64, 0.64), lift=(lift, lift), mid=(0, 0.03), narrow=0.012, land=(8, 8), push=(-24, -24), fold=(-18, -18))

        def body(p):
            o = {k: v for k, v in HUNCH.items() if not k.startswith(("hl.", "hr."))}
            # It falls onto the good leg and drags the other after, the body thrown forward
            # and caught.
            fall = np.cos(2 * np.pi * (p - 0.10))
            o.update({
                "y": -0.095 + wave(p, 0.030, 0.72) + wave(p, 0.012, 0.3, 2), "x": wave(p, -0.050, 0.26), "z": 0.012 * fall,
                "pelvis.roll": wave(p, 8, 0.30), "pelvis.yaw": wave(p, -9, 0.02), "chest.roll": 6 + wave(p, -13, 0.36), "chest.yaw": -6 + wave(p, 11, 0.12), "chest.pitch": lean + lurch * fall, "neck.pitch": -6 + wave(p, 5, 0.32),
                # The head goes where it is thrown, late.
                "head.roll": 14 + wave(p, 24, 0.52), "head.pitch": 2 + wave(p, 10, 0.42), "head.yaw": wave(p, 9, 0.60),
                "ar.pitch": reach + wave(p, 14, 0.42), "ar.elbow": 14 + wave(p, 10, 0.55), "al.pitch": reach * 0.55 + wave(p, -15, 0.50), "al.elbow": 30 + wave(p, 12, 0.62),
            })
            return o

        c = stepping(name, g, body)
        inner = c.fn

        def dragged(t):
            o = inner(t)
            # The right foot never leaves the ground, trailing on its side.
            o["hr.y"] = min(o["hr.y"], 0.012)
            o["hr.heel"] = min(o["hr.heel"], 0.0) * 0.6 - 12
            o["hr.yaw"] = -38
            o["hr.x"] += 0.030
            return o

        c.fn = dragged
        return c

    out.append(gait("shambler.walk", 0.92, 0.98, -36, 34, 0.070, -7))
    out.append(gait("shambler.run", 1.72, 0.66, -48, 78, 0.120, -10))
    # Its blow: both arms flung up behind its head, a shudder there, and its whole weight
    # comes down after them; it hangs over what it has hit before it gathers itself.
    up = P(HUNCH, y=-0.01, z=0.09, chest__pitch=20, chest__roll=-4, chest__yaw=-14, head__pitch=24, head__roll=-16, mouth__size=0.0, ar__pitch=166, ar__out=22, ar__elbow=46, ar__fist=0.5, al__pitch=142, al__out=26, al__elbow=66, al__fist=0.5, hl__heel=-8)
    down = P(HUNCH, y=-0.17, z=-0.16, chest__pitch=-58, chest__yaw=12, chest__roll=6, neck__pitch=20, head__pitch=-4, head__roll=10, ar__pitch=118, ar__out=-2, ar__elbow=6, ar__fist=0.9, al__pitch=110, al__out=2, al__elbow=12, al__fist=0.9, hl__z=-0.26, hr__heel=-30)
    hang = P(down, y=-0.21, chest__pitch=-68, ar__pitch=78, al__pitch=70, head__pitch=-16, head__roll=30)
    shudder = lambda t: {"head.roll": 7 * np.sin(2 * np.pi * 14 * t) * float(0.28 < t < 0.48), "ar.elbow": 5 * np.sin(2 * np.pi * 14 * t) * float(0.28 < t < 0.48)}
    out.append(over("shambler.punch", 1.35, False, [(0.30, up), (0.47, P(up, chest__pitch=25, z=0.11)), (0.56, down), (0.66, hang), (0.88, P(hang, y=-0.19))], HUNCH, fn=shudder, strike=0.50, recover=0.90))
    return out


# --- The hollow warden --------------------------------------------------------------------

# Its blade is wielded in both hands: the right at the guard, the left at the pommel.
BOTH = P(ar__ik=1, ar__aim=1, ar__fist=1.0, ar__elbow_out=34, al__hold=1, al__along=-0.17, al__fist=1.0, al__elbow_out=30)


def _blade(x, y, z, up, across=0, edge=0, **more):
    """The right hand there, the blade pointing `up` and `across`."""
    return P(BOTH, ar__x=x, ar__y=y, ar__z=z, ar__up=up, ar__across=across, ar__edge=edge, **more)


GRIM = P(y=-0.040, hl__x=-0.055, hr__x=0.055, hl__yaw=18, hr__yaw=-18, hl__z=-0.02, hr__z=0.03, chest__pitch=-9, head__pitch=-4)
# At rest, its point in the ground before it and both hands on it.
PLANTED = P(GRIM, _blade(0.02, 1.17, -0.33, -88, 0, 90))


def warden():
    out = []
    heave = lambda t: {"chest.pitch": 2.4 * np.sin(2 * np.pi * t / 4.0), "y": 0.006 * np.sin(2 * np.pi * t / 4.0)}
    out.append(over("warden.idle", 8.0, True, [(0.0, P(PLANTED, head__yaw=0)), (2.6, P(PLANTED, head__yaw=0)), (3.6, P(PLANTED, head__yaw=26, chest__yaw=6)), (5.2, P(PLANTED, head__yaw=26, chest__yaw=6)), (6.4, P(PLANTED, head__yaw=-14, chest__yaw=-3))], PLANTED, fn=heave, still=True))

    def gait(name, stride, seconds, lean, swing, held, free):
        g = Gait(stride=stride, seconds=seconds, falls=FALLS, duty=(0.63, 0.63), lift=(0.095, 0.095), mid=(0, 0.02), narrow=-0.020, land=(12, 12), push=(-20, -20), fold=(-14, -14))

        def body(p):
            o = {k: v for k, v in P(GRIM, held).items() if not k.startswith(("hl.", "hr."))}
            # Each foot comes down like a dropped anvil: the body sinks onto it and heaves up.
            stamp = np.exp(-((p * 2) % 1.0) * 6.0)
            o.update({
                "y": -0.035 - 0.040 * stamp + wave(p, 0.014, 0.33, 2), "x": wave(p, -0.048, 0.30), "pelvis.roll": wave(p, -5, 0.27), "pelvis.yaw": wave(p, -9), "chest.roll": wave(p, 7, 0.30), "chest.yaw": o.get("chest.yaw", 0) + wave(p, 13 if free else 7, 0.02),
                "chest.pitch": lean - 4 * stamp, "head.pitch": -4 + 4 * stamp, "head.yaw": -0.5 * o.get("chest.yaw", 0) + wave(p, -5, 0.02),
                # The blade is thrown up by each footfall and settles late.
                "ar.y": o["ar.y"] - 0.030 * stamp + wave(p, 0.012, 0.42, 2), "ar.up": o["ar.up"] + 4 * stamp + wave(p, 3, 0.10),
            })
            if free:
                o.update({"al.hold": 0.0, "al.pitch": 8 - swing * np.cos(2 * np.pi * (p - 0.05)), "al.out": 20, "al.elbow": 26, "al.twist": 22})
            return o

        return stepping(name, g, body)

    out.append(gait("warden.walk", 0.98, 1.10, -11, 14, _blade(0.215, 1.195, -0.225, 134, -5), True))
    out.append(gait("warden.run", 1.72, 0.80, -20, 26, _blade(0.300, 0.930, -0.060, 196, 20, chest__yaw=-24), False))
    # Overhead: it gets under the blade, hauls it out of the ground and up with its back,
    # the point trailing; hangs there with the whole frame shaking; and lets it fall. The
    # blade stays where it fell, is wrenched at once, and comes free.
    under = P(GRIM, _blade(0.04, 1.00, -0.36, -70, -6, 60), y=-0.13, chest__pitch=-24, head__pitch=4, z=-0.02)
    haul = P(GRIM, _blade(0.10, 1.22, -0.40, 40, -8), y=-0.05, z=0.05, chest__pitch=4, chest__yaw=-10, head__pitch=6, hr__z=0.12)
    top = P(GRIM, _blade(0.035, 1.80, -0.05, 138), y=0.005, z=0.12, chest__pitch=22, head__pitch=16, hl__heel=-10, hr__heel=-10, hr__z=0.12)
    hung = P(top, _blade(0.035, 1.80, 0.00, 152), chest__pitch=27, z=0.145)
    smash = P(GRIM, _blade(0.02, 0.86, -0.72, -10), y=-0.22, z=-0.20, hl__z=-0.30, hr__z=0.14, hr__heel=-26, chest__pitch=-50, pelvis__pitch=-12, head__pitch=-6)
    sunk = P(smash, _blade(0.02, 0.62, -0.70, -26), y=-0.27, chest__pitch=-62, head__pitch=-12)
    wrench = P(sunk, _blade(0.03, 0.68, -0.64, -29), y=-0.20, chest__pitch=-46, z=-0.13, chest__roll=6)
    drawn = P(GRIM, _blade(0.08, 0.98, -0.34, -40, -6, 30), y=-0.10, z=-0.02, chest__pitch=-22)
    strain = lambda t: {"chest.roll": 1.6 * np.sin(2 * np.pi * 11 * t) * float(0.62 < t < 0.94), "head.roll": 2.0 * np.sin(2 * np.pi * 11 * t + 1) * float(0.62 < t < 0.94), "ar.up": 1.5 * np.sin(2 * np.pi * 11 * t) * float(0.62 < t < 0.94)}
    out.append(over("warden.overhead", 2.5, False, [(0.22, under), (0.46, haul), (0.72, top), (0.92, hung), (1.02, smash), (1.10, sunk), (1.42, sunk), (1.56, wrench), (1.70, P(sunk, y=-0.25)), (1.86, P(wrench, y=-0.17)), (2.12, drawn)], PLANTED, fn=strain, strike=1.0, recover=1.30))
    # Backhand: the blade hauled round behind its left hip and swept level out to its right,
    # its weight taking the whole body round after it.
    low = P(GRIM, y=-0.10, hl__z=-0.10, hr__z=0.08)
    cock = P(low, _blade(-0.20, 1.02, -0.20, 6, 128, 90), z=0.04, chest__yaw=48, chest__pitch=-16, head__yaw=-20, pelvis__yaw=16)
    fling = P(low, _blade(0.14, 1.02, -0.56, -4, 4, 90), z=-0.12, hl__z=-0.16, chest__yaw=-16, chest__pitch=-20, head__yaw=4, pelvis__yaw=-8)
    past = P(low, _blade(0.44, 1.06, -0.24, 4, -104, 90), z=-0.10, hl__z=-0.16, chest__yaw=-54, chest__pitch=-14, head__yaw=20, pelvis__yaw=-18, hl__heel=-14)
    out.append(over("warden.backhand", 1.25, False, [(0.32, cock), (0.47, P(cock, chest__yaw=54, ar__across=138)), (0.56, fling), (0.66, past), (0.90, P(past, chest__yaw=-48, ar__across=-112))], PLANTED, strike=0.53, recover=0.78))
    return out


def clips():
    return [*shambler(), *warden()]
