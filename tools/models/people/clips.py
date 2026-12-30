"""Everything a person does. Angles are degrees, distances blocks; what a channel means is in
kit.rig (`CHANNELS`, `FOOT`, `ARM`). A clip named `manner.clip` takes the clip's place for
those of that manner (an elder's walk, a guard's stand)."""

import numpy as np

from kit.actions import pose as P
from kit.anim import Clip, Gait, gait_clip, mirrored, wave

STAND = P(
    hl__x=-0.012, hr__x=0.012, hl__yaw=9, hr__yaw=-9, hl__z=0.012, hr__z=-0.018, y=-0.006,
    al__pitch=2, al__out=3, al__elbow=14, al__fist=0.35, al__twist=12, ar__pitch=2, ar__out=3, ar__elbow=14, ar__fist=0.35, ar__twist=12,
)
FALLS = {"hl": 0.0, "hr": 0.5}


def turn_of(p, size, at=0.0, off=0.0):
    return wave(p, size, at, 1, off)


def feet(gait, p, spread=0.0):
    """The gait's feet, the ball lifted as the heel strikes so the heel does not sink."""
    out = gait.feet(p)
    for f in ("hl", "hr"):
        heel = out[f"{f}.heel"]
        if heel > 0:
            out[f"{f}.y"] += 0.185 * np.sin(np.radians(heel))
        out[f"{f}.yaw"] = 5 if f == "hl" else -5
        out[f"{f}.x"] += -spread if f == "hl" else spread
    return out


def stepping(name, gait, body, spread=0.0, base=None, **meta):
    c = gait_clip(name, gait, lambda p: {}, base, **meta)

    def fn(t):
        p = (t / gait.seconds) % 1.0
        out = feet(gait, p, spread)
        for k, v in body(p).items():
            out[k] = out.get(k, 0.0) + v
        return out

    c.fn = fn
    return c


def arms(p, swing, elbow, bend, at=0.04, out=4, pitch=2, fist=0.4, twist=14):
    """Swung against the legs, the elbow folding as the arm comes forward."""
    s = np.cos(2 * np.pi * (p - at))
    late = np.cos(2 * np.pi * (p - at - 0.05))
    return {
        "al.pitch": pitch - swing * s, "ar.pitch": pitch + swing * s, "al.elbow": elbow - bend * late, "ar.elbow": elbow + bend * late,
        "al.out": out, "ar.out": out, "al.fist": fist, "ar.fist": fist, "al.twist": twist, "ar.twist": twist,
    }


def walk():
    g = Gait(stride=1.40, seconds=1.00, falls=FALLS, duty=(0.62, 0.62), lift=(0.075, 0.075), mid=(0.0, 0.045), narrow=0.028, land=(18, 18), push=(-34, -34), fold=(-30, -30))

    def body(p):
        return {
            "y": wave(p, 0.018, 0.33, 2, -0.026), "x": wave(p, -0.020, 0.32), "z": 0.0,
            "pelvis.yaw": wave(p, -7), "pelvis.roll": wave(p, -3.5, 0.27), "chest.yaw": wave(p, 6, 0.03), "chest.roll": wave(p, 2.0, 0.27), "chest.pitch": wave(p, 1.0, 0.1, 2, -2.5),
            "head.yaw": wave(p, -2.5, 0.03), "head.pitch": wave(p, 1.0, 0.15, 2, -0.5), "head.roll": wave(p, -1.0, 0.27), **arms(p, 21, 20, 8),
        }

    return stepping("walk", g, body)


def run():
    g = Gait(stride=2.55, seconds=0.62, falls=FALLS, duty=(0.36, 0.36), lift=(0.20, 0.20), mid=(0, 0.070), narrow=0.045, land=(8, 8), push=(-42, -42), fold=(-78, -78))

    def body(p):
        return {
            "y": wave(p, 0.040, 0.43, 2, -0.040), "x": wave(p, -0.012, 0.18), "pelvis.pitch": -8, "pelvis.yaw": wave(p, -11), "pelvis.roll": wave(p, -4, 0.15), "chest.pitch": wave(p, 2, 0.1, 2, -13),
            "chest.yaw": wave(p, 12, 0.02), "chest.roll": wave(p, 2.5, 0.15), "neck.pitch": 5, "head.pitch": wave(p, 1.5, 0.2, 2, -2), "head.yaw": wave(p, -5, 0.02),
            **arms(p, 40, 74, 16, 0.02, 7, 4, 0.8, 16), "cape1.pitch": wave(p, 4, 0.2, 2, 16), "cape2.pitch": wave(p, 5, 0.3, 2, 8), "cape3.pitch": wave(p, 7, 0.4, 2, 6),
        }

    return stepping("run", g, body)


def sprint():
    g = Gait(stride=3.30, seconds=0.56, falls=FALLS, duty=(0.29, 0.29), lift=(0.27, 0.27), mid=(0, 0.085), narrow=0.055, land=(-4, -4), push=(-50, -50), fold=(-96, -96))

    def body(p):
        return {
            "y": wave(p, 0.050, 0.42, 2, -0.055), "pelvis.pitch": -20, "pelvis.yaw": wave(p, -14), "pelvis.roll": wave(p, -4, 0.15), "chest.pitch": wave(p, 2.5, 0.1, 2, -31),
            "chest.yaw": wave(p, 16, 0.02), "neck.pitch": 14, "head.pitch": wave(p, 1.5, 0.2, 2, -5), "head.yaw": wave(p, -7, 0.02), "brows.y": -0.004,
            **arms(p, 58, 88, 14, 0.02, 6, 6, 1.0, 18), "cape1.pitch": wave(p, 4, 0.2, 2, 30), "cape2.pitch": wave(p, 6, 0.3, 2, 14), "cape3.pitch": wave(p, 9, 0.4, 2, 10),
        }

    return stepping("sprint", g, body)


def sneak():
    g = Gait(stride=1.00, seconds=0.86, falls=FALLS, duty=(0.64, 0.64), lift=(0.085, 0.085), mid=(0, 0.02), narrow=0.0, land=(2, 2), push=(-30, -30), fold=(-26, -26))

    def body(p):
        return {
            "y": wave(p, 0.010, 0.33, 2, -0.150), "x": wave(p, -0.022, 0.32), "pelvis.pitch": -14, "pelvis.yaw": wave(p, -6), "chest.pitch": wave(p, 1.5, 0.1, 2, -30), "chest.yaw": wave(p, 5),
            "neck.pitch": 14, "head.pitch": -6, **arms(p, 12, 48, 5, 0.03, 12, 22, 0.5, 18),
        }

    return stepping("sneak", g, body, 0.012)


def turning(name, way):
    """Stepping round on the spot: each foot lifted and put down in turn."""
    def fn(t):
        p = (t / 0.8) % 1.0
        out = dict(STAND)
        for f, at in (("hl", 0.0), ("hr", 0.5)):
            u = (p - at) % 1.0
            up = np.sin(np.pi * np.clip(u / 0.42, 0, 1))
            turned = (1 - 2 * np.clip(u / 0.42, 0, 1)) if u < 0.42 else -1 + 2 * (u - 0.42) / 0.58
            out[f"{f}.y"] = 0.055 * up
            out[f"{f}.heel"] = -16 * up
            out[f"{f}.yaw"] = out.get(f"{f}.yaw", 0) - way * 17 * turned
        out["y"] = out.get("y", 0) + wave(p, 0.006, 0.2, 2, -0.012)
        out["x"] = wave(p, 0.014, 0.21)
        out["chest.yaw"], out["head.yaw"] = way * 6, way * 8
        return out

    return Clip(name, 0.8, True, [], fn, {}, {}, {"turn": np.radians(68)})


def breath(t, rate=0.27, deep=1.0):
    b = np.sin(2 * np.pi * t * rate)
    return {"y": 0.0025 * b * deep, "chest.pitch": 0.9 * b * deep, "al.shrug": 1.4 * b * deep, "ar.shrug": 1.4 * b * deep, "al.pitch": -0.6 * b, "ar.pitch": -0.6 * b, "neck.pitch": -0.5 * b}


def over(name, seconds, loop, poses, base=STAND, fn=None, lag=None, breathe=0.27, **meta):
    """A clip of poses over `base`, breathing all the while."""
    # A loop's breath comes round with it.
    rate = max(round(breathe * seconds), 1) / seconds if loop else breathe

    def more(t):
        out = breath(t, rate)
        for k, v in (fn(t) if fn else {}).items():
            out[k] = out.get(k, 0.0) + v
        return out

    # A pose says where a channel is, so what the base has is taken off.
    keyed = []
    for t, p in poses:
        keyed.append((t, {k: v - base.get(k, 0.0) for k, v in p.items()}))
    every = {k for _, p in keyed for k in p}
    if keyed and not loop:
        # A channel starts and ends at rest unless it is keyed there.
        for at in (0.0, seconds):
            here = next((p for t, p in keyed if abs(t - at) < 1e-6), None)
            if here is None:
                here = {}
                keyed.append((at, here))
            if at == 0.0 or meta.get("ends", True):
                for k in every:
                    here.setdefault(k, 0.0)
        keyed.sort(key=lambda k: k[0])
    meta.pop("ends", None)
    return Clip(name, seconds, loop, keyed, more, dict(base), lag or {}, meta)


def idle():
    """The weight goes from one foot to the other and back, the head a little after it."""
    left = P(x=-0.026, pelvis__roll=-4.0, chest__roll=2.6, chest__yaw=-3, head__roll=1.5, head__yaw=3, hr__z=-0.040, hr__heel=-5, al__out=5, ar__out=2, ar__pitch=5)
    right = P(x=0.022, pelvis__roll=3.6, chest__roll=-2.2, chest__yaw=3, head__roll=-1.5, head__yaw=-4, hr__z=-0.018, hr__heel=0, al__out=2, ar__out=5, ar__pitch=0)
    return over("idle", 7.4, True, [(0.0, left), (2.9, left), (3.7, right), (6.6, right)], lag={"head.yaw": 0.25, "head.roll": 0.2, "chest.yaw": 0.1})


def fidgets():
    out = []
    # Looks one way, then the other.
    out.append(over("look", 3.4, False, [
        (0.45, P(head__yaw=38, head__pitch=2, chest__yaw=10, eyes__x=-0.012)), (1.25, P(head__yaw=40, head__pitch=3, chest__yaw=11, eyes__x=0.0)),
        (1.95, P(head__yaw=-34, head__pitch=-3, chest__yaw=-9, eyes__x=0.010)), (2.75, P(head__yaw=-35, head__pitch=-2, chest__yaw=-9, eyes__x=0.0))]))
    # Scratches the back of the head.
    itch = lambda t: {"ar.wrist": 14 * np.sin(2 * np.pi * 5 * t) * float(0.7 < t < 1.7)}
    up = P(ar__pitch=138, ar__out=38, ar__elbow=128, ar__fist=0.45, ar__twist=0, head__pitch=-12, head__roll=-8, head__yaw=-10, chest__roll=3, al__pitch=-4)
    out.append(over("scratch", 2.5, False, [(0.62, up), (1.75, up)], fn=itch, fidget=True))
    # Stretches: arms up and back, on its toes, and lets go.
    out.append(over("stretch", 3.2, False, [
        (0.5, P(chest__pitch=-8, y=-0.03, al__pitch=20, ar__pitch=20, al__elbow=60, ar__elbow=60, head__pitch=-10)),
        (1.35, P(chest__pitch=15, y=0.030, hl__heel=-14, hr__heel=-14, al__pitch=168, ar__pitch=172, al__out=16, ar__out=20, al__elbow=30, ar__elbow=18, head__pitch=22, lids=1.0, mouth__size=0.10, brows__y=0.010)),
        (2.05, P(chest__pitch=17, y=0.032, hl__heel=-15, hr__heel=-15, al__pitch=172, ar__pitch=170, al__out=20, ar__out=16, al__elbow=20, ar__elbow=26, head__pitch=24, lids=1.0, mouth__size=0.10, brows__y=0.010)),
        (2.55, P(chest__pitch=-7, y=-0.02, hl__heel=0, hr__heel=0, al__pitch=30, ar__pitch=30, al__out=14, ar__out=14, al__elbow=20, ar__elbow=20, head__pitch=-6, lids=0.0, mouth__size=0, brows__y=0))]))
    # Hands on hips, a sigh; rocks on the heels.
    hips = P(al__pitch=-18, al__out=40, al__elbow=92, al__twist=40, al__fist=0.7, ar__pitch=-18, ar__out=40, ar__elbow=92, ar__twist=40, ar__fist=0.7, chest__pitch=4)
    out.append(over("hips", 4.2, False, [(0.55, hips), (1.6, P(hips, chest__pitch=7, head__pitch=8)), (2.2, P(hips, chest__pitch=1, head__pitch=-5, y=-0.012)), (3.6, hips)], fidget=True))
    # Dusts off its hands and looks at them.
    clap = lambda t: {k: v * np.sin(2 * np.pi * 3.2 * t) * float(0.6 < t < 1.55) for k, v in {"al.pitch": 9, "ar.pitch": -9}.items()}
    palms = P(al__pitch=32, ar__pitch=32, al__elbow=82, ar__elbow=82, al__twist=34, ar__twist=34, al__out=-4, ar__out=-4, al__fist=0, ar__fist=0, head__pitch=-20, chest__pitch=-3)
    out.append(over("dust", 2.6, False, [(0.5, palms), (1.65, palms), (2.0, P(palms, al__roll=60, ar__roll=60, al__out=8, ar__out=8))], fn=clap, fidget=True))
    return out


def moves():
    return [walk(), run(), sprint(), sneak(), turning("turn_l", 1), turning("turn_r", -1)]


def clips():
    from . import fights, haunts, works

    return [idle(), *fidgets(), *moves(), *works.clips(), *fights.clips(), *haunts.clips()]
