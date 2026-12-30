"""What every four-legged animal does, told once: standing, looking round, grazing, sleeping,
its gaits, being struck, falling. A family gives its `Carriage` (how it holds itself, how far
down its head goes, how it steps) and adds what only it does: a howl, a charge, a rearing.

Distances are written for a wolf, whose legs are 0.7 blocks; `Carriage.k` makes them the
animal's own."""

from dataclasses import dataclass, field

import numpy as np

from .anim import ROTARY, TROT, WALK, Clip, Gait, ease, gait_clip, mirrored, wave

LEGS = ("fl", "fr", "hl", "hr")
FAR = ("x", "y", "z")


def pose(*parts, **k):
    """Channels put together; `head__pitch=3` is `head.pitch`."""
    out = {}
    for p in parts:
        out.update(p)
    out.update({a.replace("__", "."): v for a, v in k.items()})
    return out


@dataclass
class Carriage:
    # How it stands: its neck and head, and where its feet are.
    neck: float = -14.0
    head: float = -4.0
    feet: dict = field(default_factory=lambda: {"fl.z": -0.02, "fr.z": 0.03, "hl.z": 0.06, "hr.z": -0.03})
    k: float = 1.0
    # Heavier animals sway more slowly and spring less: 1 a wolf.
    weight: float = 1.0
    # Its head at the ground, and listening.
    graze: dict = field(default_factory=lambda: pose(neck__pitch=-60, head__pitch=-50, chest__pitch=-9, y=-0.04, ears=18, tail__lift=-4, fl__z=-0.07, fr__z=0.05))
    listens: dict = field(default_factory=lambda: pose(neck__pitch=16, head__pitch=4, chest__pitch=3, y=0.012, ears=-16, tail__lift=10, fr__z=-0.01, hl__z=0.02))
    # Lying asleep, and how high its middle is lying on its side.
    lies: dict = field(default_factory=dict)
    lying: float = 0.155
    middle: float = 0.65
    # How it tears or crops what it eats.
    tears: float = 1.0
    chews: float = 1.0
    ears: float = 1.0
    tail: float = 1.0
    # How it looks round: how far its head goes.
    turns: float = 1.0
    reels: float = 1.0
    limp: dict = field(default_factory=dict)

    @property
    def stand(self):
        return {**self.feet, "neck.pitch": self.neck, "head.pitch": self.head}


def sized(clip, k):
    """The clip with its distances `k` times as far."""
    if abs(k - 1) < 1e-6:
        return clip
    fix = lambda p: {n: v * k if n.rpartition(".")[2] in FAR else v for n, v in p.items()}
    c = Clip(clip.name, clip.seconds, clip.loop, [(t, fix(p)) for t, p in clip.poses], None, fix(clip.base), clip.lag, dict(clip.meta))
    if clip.fn:
        c.fn = lambda t: fix(clip.fn(t))
    if "stride" in c.meta:
        c.meta["stride"] *= k
    return c


def breathing(t, rate=0.42, deep=1.0):
    b = np.sin(2 * np.pi * t * rate)
    return {"y": 0.0035 * b * deep, "arch": 1.2 * b * deep, "neck.pitch": 1.0 * b * deep, "chest.pitch": 0.35 * b * deep}


def idle(c):
    """Breath, the weight going from side to side, an ear turning, the tail loose."""

    def more(t):
        b = breathing(t, 0.5)
        a = 2 * np.pi * t / 4.0
        b.update({"x": 0.010 * np.sin(a), "pelvis.roll": 1.2 * np.sin(a), "chest.roll": -0.8 * np.sin(a), "tail.yaw": 5 * c.tail * np.sin(a + 0.6), "tail.sway": 9 * c.tail * np.sin(a - 0.3), "head.yaw": 3 * np.sin(a + 1.0)})
        return b

    e = c.ears
    ear = [(0, {"ear_l": 0, "ear_r": 0}), (1.2, {"ear_l": 0}), (1.3, {"ear_l": 26 * e}), (1.45, {"ear_l": 0}), (2.9, {"ear_r": 0}), (3.0, {"ear_r": 22 * e}), (3.18, {"ear_r": 0}), (0.01, {"lids": 0}), (2.0, {"lids": 0}), (2.07, {"lids": 1}), (2.16, {"lids": 0})]
    return Clip("idle", 4.0, True, ear, more, dict(c.stand))


def look(c):
    """The head leads, the neck and shoulders after."""
    t = c.turns
    up = lambda head, neck, chest, hp, np_, ears: pose(head__yaw=head * t, neck__yaw=neck * t, chest__yaw=chest * t, head__pitch=hp, neck__pitch=np_, ears=ears * c.ears)
    keys = [
        (0.0, up(0, 0, 0, 0, 0, 0)), (0.35, up(-34, -14, -2, 3, 8, -10)), (0.6, up(-52, -24, -4, 2, 11, -12)), (1.35, up(-50, -24, -4, 2, 11, -12)),
        (1.62, up(6, 4, 0, -3, 6, -8)), (1.95, up(44, 22, 3, 1, 9, -8)), (2.6, up(42, 21, 3, 0, 9, -8)), (3.1, up(0, 0, 0, 0, 0, 0)),
    ]
    return Clip("look", 3.1, False, keys, lambda t: breathing(t, 0.645), dict(c.stand))


def sniff(c):
    """Nose to the ground, working from side to side."""

    def more(t):
        on = ease(t / 0.5) * ease((3.0 - t) / 0.5)
        q = np.sin(2 * np.pi * t * 5.0) * on
        return {"head.pitch": 2.2 * q, "head.yaw": on * 16 * np.sin(2 * np.pi * t / 1.9), "neck.yaw": on * 10 * np.sin(2 * np.pi * t / 1.9 + 0.4)}

    down = {k: v - c.stand.get(k, 0.0) for k, v in c.graze.items() if k in ("neck.pitch", "head.pitch", "chest.pitch", "y")}
    zero = {k: 0.0 for k in down}
    part = lambda share, ears: {**{k: v * share for k, v in down.items()}, "ears": ears}
    keys = [(0.0, {**zero, "ears": 0}), (0.5, part(0.96, 6)), (1.4, part(1.02, 0)), (2.5, part(0.96, 6)), (3.0, {**zero, "ears": 0})]
    return Clip("sniff", 3.0, False, keys, more, dict(c.stand))


def shake(c):
    """From the nose back to the tail."""
    w = c.weight**0.4

    def more(t):
        def at(delay, size, rate=7.5 / w):
            u = np.clip((t - delay) / 0.95, 0, 1)
            return size * np.sin(np.pi * u) ** 0.8 * np.sin(2 * np.pi * rate * (t - delay))

        return {"head.roll": at(0.15, 26), "neck.roll": at(0.2, 14), "chest.roll": at(0.28, 11), "pelvis.roll": at(0.42, 9), "tail.yaw": at(0.55, 26 * c.tail), "tail.sway": at(0.62, 40 * c.tail), "ears.out": abs(at(0.15, 20))}

    keys = [(0.0, pose(y=0, ears=0, neck__pitch=0, lids=0)), (0.05, {"lids": 0}), (0.2, pose(y=-0.03, ears=30, neck__pitch=-14, lids=1)), (1.3, pose(y=-0.02, ears=25, neck__pitch=-10, lids=1)), (1.7, pose(y=0, ears=0, neck__pitch=0, lids=0))]
    return Clip("shake", 1.7, False, keys, more, dict(c.stand))


def alert(c):
    """Up and pricked: something heard."""
    keys = [(0.0, pose(c.stand, c.listens, ear_l=0)), (1.1, {"ear_l": 0}), (1.18, {"ear_l": 18 * c.ears}), (1.3, {"ear_l": 0})]
    return Clip("alert", 2.4, True, keys, lambda t: {**breathing(t, 1 / 1.2, 0.7), "head.yaw": 4 * np.sin(2 * np.pi * t / 2.4)})


def eat(c):
    """Head down: tearing, then a mouthful chewed."""

    def more(t):
        a = 2 * np.pi * t
        tear = max(0.0, np.sin(a / 1.6)) ** 2 * c.tears
        return {"jaw": (7 + 7 * np.sin(a * 2.5)) * c.chews, "head.pitch": 10 * tear + 2 * np.sin(a * 2.5), "head.roll": 14 * np.sin(a * 0.625) * tear, "neck.pitch": 7 * tear, "z": 0.02 * tear, "tail.sway": 8 * c.tail * np.sin(a / 1.6), "x": 0.008 * np.sin(a / 1.6), "head.yaw": 7 * np.sin(a / 3.2)}

    return Clip("eat", 3.2, True, [(0.0, pose(c.stand, c.graze))], more)


def sleep(c):
    def more(t):
        b = np.sin(2 * np.pi * t / 3.6)
        return {"arch": 2.6 * b, "y": 0.006 * b, "chest.roll": 1.2 * b, "neck.pitch": 1.0 * b}

    return Clip("sleep", 3.6, True, [(0.0, pose(c.lies, ear_r=c.lies.get("ear_r", 0))), (1.9, {"ear_r": 0}), (1.97, {"ear_r": 20 * c.ears}), (2.1, {"ear_r": 0})], more)


def turning(c):
    """Round where it stands: the fores cross round, the hinds follow. Both ways."""

    def more(t):
        p = t / (0.8 * c.weight**0.3)
        o = {}
        for leg, fall, side in (("fl", 0.0, 1), ("fr", 0.5, 1), ("hr", 0.25, -1), ("hl", 0.75, -1)):
            u = (p - fall) % 1.0
            duty = 0.6
            reach = 0.075 if leg[0] == "f" else 0.05
            if u < duty:
                x, y = reach * (2 * u / duty - 1), 0.0
            else:
                v = (u - duty) / (1 - duty)
                x, y = reach * (1 - 2 * ease(v)), 0.07 * np.sin(np.pi * v)
                o[f"{leg}.heel"] = -34 * np.sin(np.pi * v)
                o[f"{leg}.toe"] = -26 * np.sin(np.pi * v)
            o[f"{leg}.x"], o[f"{leg}.y"] = x * side, y
        o.update({"chest.yaw": 7, "neck.yaw": 14, "head.yaw": 16, "pelvis.yaw": -3, "y": wave(p, 0.006, 0.3, 2, -0.022), "tail.sway": -16 * c.tail, "tail.yaw": -8 * c.tail, "chest.roll": 2})
        return o

    left = Clip("turn_l", 0.8 * c.weight**0.3, True, [], more, {"neck.pitch": c.neck + 2, "head.pitch": c.head}, meta={"turn": 0.85})
    return [left, mirrored(left, "turn_r")]


def flinch(c):
    """Struck: the body bends away and the head whips after. Added over whatever it does."""
    w = 1 / c.weight**0.5
    zero = pose(x=0, y=0, z=0, chest__roll=0, pelvis__roll=0, chest__yaw=0, pelvis__yaw=0, neck__yaw=0, neck__pitch=0, head__roll=0, head__pitch=0, ears=0, jaw=0, arch=0, tail__lift=0, lids=0)
    part = lambda p: {k: v * w if k not in ("lids", "ears", "jaw") else v for k, v in p.items()}
    keys = [
        (0.0, zero),
        (0.045, part(pose(x=0.05, y=-0.045, z=0.03, chest__roll=-9, pelvis__roll=-6, chest__yaw=-8, pelvis__yaw=5, neck__yaw=16, neck__pitch=10, head__roll=16, head__pitch=12, ears=50, jaw=20, arch=12, tail__lift=-16, lids=1))),
        (0.12, part(pose(x=0.045, y=-0.06, z=0.025, chest__roll=-8, pelvis__roll=-5, chest__yaw=-9, pelvis__yaw=5, neck__yaw=-20, neck__pitch=-18, head__roll=-18, head__pitch=-12, ears=56, jaw=14, arch=14, tail__lift=-22, lids=1))),
        (0.24, part(pose(x=0.012, y=-0.022, z=0.008, chest__roll=2, pelvis__roll=1, chest__yaw=2, pelvis__yaw=-1, neck__yaw=-4, neck__pitch=-10, head__roll=5, head__pitch=-3, ears=40, jaw=5, arch=5, tail__lift=-10, lids=0))),
        (0.40, zero),
    ]
    right = Clip("flinch_r", 0.40, False, keys, meta={"additive": True})
    return [right, mirrored(right, "flinch_l")]


def stagger(c):
    """Reeling: legs braced wide, the head swinging loose."""
    r = c.reels

    def more(t):
        a = 2 * np.pi * t / 1.25
        return {"x": 0.035 * np.sin(a), "chest.roll": 8 * r * np.sin(a + 0.3), "pelvis.roll": 6 * r * np.sin(a - 0.4), "neck.yaw": 17 * np.sin(a - 0.7), "head.roll": 17 * np.sin(a - 1.1), "head.pitch": 6 * np.sin(2 * a), "tail.sway": 20 * c.tail * np.sin(a - 1.4), "y": 0.010 * np.cos(2 * a), "z": 0.015 * np.cos(a), "ear_l": 14 * np.sin(a - 1.2), "ear_r": 14 * np.sin(a - 0.8)}

    low = 0.55
    down = {k: c.stand.get(k, 0.0) + (c.graze.get(k, 0.0) - c.stand.get(k, 0.0)) * low for k in ("neck.pitch", "head.pitch")}
    return Clip("stagger", 1.25, True, [(0.0, pose(down, y=-0.095, chest__pitch=-6, jaw=11, lids=0.55, ears=36, ears__out=16 * c.ears, tail__lift=-12, fl__x=-0.055, fr__x=0.055, hl__x=-0.04, hr__x=0.04, fl__z=-0.05, fr__z=0.01, hl__z=0.05, hr__z=0.0, arch=6))], more)


def death(c):
    """Killed: the forelegs go, the shoulder drops, it rolls onto its side and is still."""
    limp = {}
    for f, up, low, heel, toe in (("fl", 16, -20, -26, -18), ("fr", 34, -34, -40, -20), ("hl", -8, 14, -16, -14), ("hr", 14, 4, -30, -16)):
        limp.update({f"{f}.upper": up, f"{f}.lower": low, f"{f}.heel": heel, f"{f}.toe": toe})
    limp.update(c.limp)
    # Rolled about its feet its middle would lie its own height aside: brought half back.
    aside = -c.middle * 0.52
    down = pose(limp, all__roll=-88, all__x=aside, all__y=c.lying, y=-0.02, neck__pitch=-20, head__pitch=-16, head__roll=0, jaw=12, lids=1, ears=18, tail__lift=-14, tail__sway=-14 * c.tail, chest__pitch=0, arch=8, z=0.0)
    free = {f"{f}.free": 1.0 for f in LEGS}
    start = {f"{f}.{j}": 0.0 for f in LEGS for j in ("upper", "lower", "heel", "toe")}
    keys = [
        (0.0, pose(start, all__roll=0, all__x=0, all__y=0, y=0, neck__pitch=c.neck, head__pitch=c.head, head__roll=0, jaw=0, lids=0, ears=0, tail__lift=0, tail__sway=0, chest__pitch=0, arch=0, z=0)),
        (0.10, pose(all__roll=5, all__x=0.01, all__y=-0.02, neck__pitch=c.neck + 36, head__pitch=24, jaw=30, ears=50, lids=0.4, chest__pitch=5, fl__upper=16, fr__upper=10, fl__lower=-26, fr__lower=-18)),
        (0.30, pose(all__roll=-22, all__x=aside * 0.15, all__y=-0.21, neck__pitch=c.neck + 4, head__pitch=2, head__roll=-10, jaw=20, lids=0.8, chest__pitch=-12, arch=10, fl__upper=52, fl__lower=-86, fl__heel=-30, fr__upper=40, fr__lower=-70, fr__heel=-30, hl__upper=36, hl__lower=-62, hl__heel=30, hr__upper=30, hr__lower=-52, hr__heel=26, tail__lift=10)),
        (0.52, pose(down, all__roll=-93, all__y=c.lying - 0.02, neck__pitch=-34, head__pitch=-22, fl__upper=26, fl__lower=-40, fr__upper=42, fr__lower=-50, hl__upper=6, hr__upper=24, jaw=16)),
        (0.62, pose(down, all__roll=-83, all__y=c.lying + 0.01, neck__pitch=-12, head__pitch=-10, fl__upper=10, hl__upper=-14)),
        (0.74, pose(down)),
        (1.0, pose(down)),
    ]
    fell = Clip("death_r", 1.0, False, keys, base=free, meta={"landed": 0.52})
    return [fell, mirrored(fell, "death_l")]


def rest(c):
    """Everything but the gaits and what a family adds."""
    return [idle(c), look(c), sniff(c), shake(c), alert(c), eat(c), sleep(c), stagger(c), *turning(c), *flinch(c), *death(c)]


def walk(c, stride=0.98, seconds=0.92, duty=0.62, swing=1.0, nod=3.4, bob=0.007, neck=None, **k):
    """Four beats, a hind foot and then the fore on its side."""
    given = dict(stride=stride, seconds=seconds, falls=WALK, duty=(duty, duty), lift=(0.085, 0.075), mid=(0.02, 0.015), narrow=0.022)
    given.update(k)
    s, base = swing, c.neck - 6 if neck is None else neck

    def body(p):
        return {
            "y": wave(p, bob, 0.13, 2, -0.018), "pelvis.roll": wave(p, 3.0 * s, 0.80), "chest.roll": wave(p, 2.6 * s, 0.06), "pelvis.yaw": wave(p, 4.0 * s, 0.98), "chest.yaw": wave(p, 3.0 * s, 0.72),
            "x": wave(p, 0.010 * s, 0.32), "neck.pitch": wave(p, nod, 0.20, 2, base), "head.pitch": wave(p, nod * 0.5, 0.30, 2, c.head - 1), "head.yaw": wave(p, 2.0 * s, 0.3),
            "tail.yaw": wave(p, 6 * c.tail, 0.15), "tail.sway": wave(p, 14 * c.tail, 0.32), "tail.lift": wave(p, 2, 0.1, 2), "ears": wave(p, 3, 0.4, 2, 2), "arch": wave(p, 1.5, 0.05, 2),
        }

    return gait_clip("walk", Gait(**given), body)


def trot(c, stride=1.36, seconds=0.50, duty=0.41, spring=0.021, neck=None, tail=12, low=-0.028, **k):
    """Two beats, the feet in diagonal pairs, a moment in the air between."""
    given = dict(stride=stride, seconds=seconds, falls=TROT, duty=(duty, duty), lift=(0.125, 0.105), mid=(0.02, 0.025), narrow=0.035, land=(20, 16), push=(-34, -38), fold=(-80, -44))
    given.update(k)
    base = c.neck - 6 if neck is None else neck

    def body(p):
        return {
            "y": wave(p, spring, 0.45, 2, low), "pelvis.roll": wave(p, 2.2, 0.80), "chest.roll": wave(p, 2.0, 0.30), "pelvis.yaw": wave(p, 2.6, 0.98), "chest.yaw": wave(p, 2.2, 0.48), "chest.pitch": wave(p, 1.1, 0.40, 2, 1),
            "neck.pitch": wave(p, 2.4, 0.60, 2, base), "head.pitch": wave(p, 1.6, 0.68, 2, c.head + 1), "ears": wave(p, 6, 0.72, 2, 9), "tail.lift": wave(p, 5, 0.66, 2, tail), "tail.curl": wave(p, 4, 0.80, 2, 4), "tail.sway": wave(p, 9 * c.tail, 0.3), "arch": wave(p, 1.6, 0.3, 2, 1),
        }

    return gait_clip("trot", Gait(**given), body)


def gallop(c, stride=2.75, seconds=0.40, falls=ROTARY, duty=0.205, neck=None, rock=1.0, spine=1.0, spring=1.0, tail=34, jaw=9, ears=44, **k):
    """Gathered as the hinds come down (0), long as they leave (about 0.32), then the
    fores' turn."""
    given = dict(stride=stride, seconds=seconds, falls=falls, duty=(duty, duty), lift=(0.17, 0.17), mid=(-0.02, -0.03), narrow=0.03, land=(30, 26), push=(-46, -50), fold=(-96, -62), blade=34)
    given.update(k)
    base = c.neck - 16 if neck is None else neck

    def body(p):
        return {
            "y": (wave(p, 0.030, 0.36, 2) + wave(p, 0.012, 0.90)) * spring - 0.020, "z": wave(p, 0.02, 0.3), "pelvis.pitch": wave(p, 13 * rock, 0.92, 1, 2 * rock), "chest.pitch": wave(p, 10 * rock, 0.27, 1, 0), "arch": wave(p, 16 * spine, 0.92, 1, 7 * spine),
            "neck.pitch": wave(p, 8 * rock, 0.80, 1, base), "head.pitch": wave(p, 3, 0.35, 1, c.head + 2), "ears": wave(p, 6, 0.5, 1, ears), "tail.lift": wave(p, 12, 0.52, 1, tail), "tail.curl": wave(p, 9, 0.68, 1, 2), "jaw": wave(p, jaw * 0.45, 0.2, 1, jaw), "pelvis.roll": 2.0 * np.sin(2 * np.pi * p), "tail.sway": wave(p, 7 * c.tail, 0.2),
        }

    return gait_clip("gallop", Gait(**given), body)
