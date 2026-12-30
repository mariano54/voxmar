"""Skeletons that are no four-legged beast's: spiders, crabs, birds, bats, frogs, snails.
Any bones, turned by channels named after them (`abdomen.pitch`, `wing1_l.roll`), and any
number of legs, each solved to put its toe where it stands, its knee the way it bends at
rest."""

from dataclasses import dataclass

import numpy as np

from .rig import Rig
from .xf import V, frame, rx, slerp, turn, unit


@dataclass
class FreeLeg:
    name: str
    hind: bool
    left: bool
    upper: str
    lower: str
    foot: str
    toe: str
    # The level axis its joints turn about, positive lifting the toe.
    side: object
    scapula: str | None = None


def about(axis, degrees):
    """A turn about any unit axis."""
    a = np.radians(degrees)
    k = np.array([[0, -axis[2], axis[1]], [axis[2], 0, -axis[0]], [-axis[1], axis[0], 0]])
    return np.eye(3) + np.sin(a) * k + (1 - np.cos(a)) * (k @ k)


class FreeRig(Rig):
    def free_leg(self, prefix, parent, points, hind=False):
        """A leg through five places: its root, knee, ankle, toe joint and toe's end."""
        p = [np.array(q, float) for q in points]
        a = self.bone(f"{prefix}_upper", parent, p[0])
        b = self.bone(f"{prefix}_lower", a, p[1])
        c = self.bone(f"{prefix}_foot", b, p[2])
        d = self.bone(f"{prefix}_toe", c, p[3], p[4])
        out = (p[3] - p[0]) * V(1, 0, 1)
        out = unit(out) if np.linalg.norm(out) > 0.02 and abs(out[0]) > abs(out[2]) * 0.4 else V(0, 0, -1)
        self.legs.append(FreeLeg(prefix, bool(hind), bool(p[0][0] < 0), a, b, c, d, unit(np.cross(out, V(0, 1, 0)))))

    @property
    def solver(self):
        return FreeSolver


FAR = ("x", "y", "z")


class FreeSolver:
    """As `rig.Solver`, for a FreeRig. Channels: `BONE.pitch/yaw/roll` (degrees, in its
    parent's frame), `BONE.x/y/z` (blocks), `BONE.size`; `jaw`, `lids`, `ears`; `all.*` the
    whole of it; and for each leg `x/y/z` (its toe from where it stands), `heel` and `toe`
    (turned up), or `free` 1 with `upper`, `lower`, `heel`, `toe`, `swing` and `spread`."""

    def __init__(self, rig):
        self.rig, self.short = rig, 0.0
        self.of_leg = {b for l in rig.legs for b in (l.upper, l.lower, l.foot, l.toe)}

    def solve(self, c):
        rig = self.rig
        g = lambda k, d=0.0: c.get(k, d) * (rig.scale if k.rpartition(".")[2] in FAR else 1.0)
        world, place, out = {}, {}, {}

        def put(name, rot, offset=V(0, 0, 0), size=1.0):
            p = rig.parent[name]
            base = rig.at[name] + offset if p is None else place[p] + world[p] @ (rig.at[name] - rig.at[p] + offset)
            above = np.eye(3) if p is None else world[p]
            world[name], place[name] = rot, base
            out[name] = (above.T @ rot, np.array(offset, float), size)

        for n in rig.names:
            if n in self.of_leg:
                continue
            r = turn(g(f"{n}.pitch"), g(f"{n}.yaw"), g(f"{n}.roll"))
            if n == "jaw":
                r = r @ rx(-g("jaw"))
            if n.startswith("ear_"):
                r = r @ rx(g("ears"))
            size = c.get(f"{n}.size", 1.0) * (1.0 + g("lids") * rig.lids if n == "lids" else 1.0)
            above = world[rig.parent[n]] if rig.parent[n] else np.eye(3)
            put(n, above @ r, V(g(f"{n}.x"), g(f"{n}.y"), g(f"{n}.z")), size)
        for leg in rig.legs:
            f = lambda k: g(f"{leg.name}.{k}")
            base = rig.parent[leg.upper]
            up, side = world[base], leg.side
            hip = place[base] + up @ (rig.at[leg.upper] - rig.at[base])
            a0, b0, c0, t0 = (rig.at[b] for b in (leg.upper, leg.lower, leg.foot, leg.toe))
            free = f("free")
            loose = [up @ turn(0, f("swing"), f("spread") * (-1 if leg.left else 1)) @ about(side, f("upper"))]
            for k in ("lower", "heel", "toe"):
                loose.append(loose[-1] @ about(side, f(k)))
            if free < 0.999:
                foot = turn(0, f("yaw"), 0) @ about(side, f("heel"))
                ankle = t0 + V(f("x"), f("y"), f("z")) - foot @ (t0 - c0)
                l1, l2 = np.linalg.norm(b0 - a0), np.linalg.norm(c0 - b0)
                to = ankle - hip
                d = np.linalg.norm(to)
                reach = (l1 + l2) * 0.998
                if d > reach:
                    self.short = max(self.short, d - reach)
                    d = reach
                d = max(d, abs(l1 - l2) * 1.02 + 1e-5)
                along = unit(to)
                straight = unit(c0 - a0)
                bend0 = unit((b0 - a0) - straight * np.dot(b0 - a0, straight))
                bend = up @ bend0
                bend = unit(bend - along * np.dot(bend, along))
                cos = np.clip((l1 * l1 + d * d - l2 * l2) / (2 * l1 * d), -1, 1)
                knee = hip + l1 * (cos * along + np.sqrt(1 - cos * cos) * bend)
                n0, n1 = np.cross(straight, bend0), np.cross(along, bend)
                ru = frame(knee - hip, n1) @ frame(b0 - a0, n0).T
                rl = frame(hip + along * d - knee, n1) @ frame(c0 - b0, n0).T
                solved = (ru, rl, foot, turn(0, f("yaw"), 0) @ about(side, f("toe")))
                loose = [slerp(r, l, free) if free > 1e-3 else r for r, l in zip(solved, loose)]
            for bone, r in zip((leg.upper, leg.lower, leg.foot, leg.toe), loose):
                put(bone, r)
        whole = turn(g("all.pitch"), g("all.yaw"), g("all.roll"))
        r, o, s = out["root"]
        out["root"] = (whole @ r, o + V(g("all.x"), g("all.y"), g("all.z")), s)
        self.world, self.place = world, place
        return out


def steps(p, falls, stride, duty, lift, mid=None, heel=0.0, turning=0.0, places=None):
    """Where every foot is at phase `p`: down for `duty` of the stride, going back at the
    ground's speed, then over in an arc `lift` high. `falls` says when each comes down. With
    `turning` (degrees a cycle) and the legs' `places` they step round on the spot."""
    out = {}
    for leg, fall in falls.items():
        u = (p - fall) % 1.0
        if u < duty:
            s, y = 1 - 2 * u / duty, 0.0
        else:
            v = (u - duty) / (1 - duty)
            # On at the ground's own speed as it lifts and lands.
            k = (1 - duty) / duty
            s = (2 * v**3 - 3 * v**2 + 1) * -1 + (v**3 - 2 * v**2 + v) * -2 * k + (-2 * v**3 + 3 * v**2) + (v**3 - v**2) * -2 * k
            y = lift * np.sin(np.pi * v) ** 0.9
            out[f"{leg}.heel"] = heel * np.sin(np.pi * v)
        if turning:
            at = places[leg] * V(1, 0, 1)
            q = turn(0, turning * duty / 2 * s, 0) @ at - at
            out[f"{leg}.x"], out[f"{leg}.z"] = q[0], q[2]
        else:
            out[f"{leg}.z"] = -stride * duty / 2 * s + (mid or {}).get(leg, 0.0)
        out[f"{leg}.y"] = y
    return out


def planted(p, legs, fall, duty, stride):
    """Feet that come down and leave together (a hop), held where they fell as the body goes
    on over them."""
    u = (p - fall) % 1.0
    z = stride * (u - duty / 2) if u < duty else stride * duty * (0.5 - (u - duty) / (1 - duty))
    return {f"{leg}.z": z for leg in legs}


def stepping(falls, duty, stride=None, **said):
    """What a gait's clip says of itself for the game."""
    meta = {"falls": {leg: [round(f % 1.0, 3), duty] for leg, f in falls.items()}, **said}
    if stride:
        meta["stride"] = stride
    return meta
