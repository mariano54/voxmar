"""A skeleton, and the pose maths clips are made with: a few body channels, feet put where
they stand, and the legs solved to reach them.

Every bone's frame is the model's own axes at rest, so a turn means the same on any bone.
Blender's bone axes come in only as the model is exported."""

from dataclasses import dataclass, field

import numpy as np

from .xf import V, frame, rx, slerp, turn


@dataclass
class Leg:
    """A leg: the bone its root hangs from, its bones from the top, and which way its knee
    (or elbow) goes. The last two bones are the foot (hock or wrist to the toe joint) and
    the toes; the two above are solved for."""

    name: str
    hind: bool
    left: bool
    scapula: str | None
    upper: str
    lower: str
    foot: str
    toe: str


@dataclass
class Rig:
    names: list = field(default_factory=list)
    parent: dict = field(default_factory=dict)
    at: dict = field(default_factory=dict)
    tip: dict = field(default_factory=dict)
    legs: list = field(default_factory=list)
    # How far the lids grow to shut, and how big the animal is against the measures its
    # family's clips are written in (every distance they say is multiplied by it).
    lids: float = 0.1
    scale: float = 1.0

    def resize(self, mesh, k):
        """Makes the animal, and `mesh`, `k` times as big."""
        self.scale *= k
        for places in (self.at, self.tip):
            for n in places:
                places[n] = places[n] * k
        mesh.verts = [v * k for v in mesh.verts]

    def bone(self, name, parent, at, tip=None):
        self.names.append(name)
        self.parent[name] = parent
        self.at[name] = np.array(at, float)
        if tip is not None:
            self.tip[name] = np.array(tip, float)
        return name

    def mirror_bones(self, make):
        """Calls `make(side, x)` for the left (x -1) and the right (x +1)."""
        for side, x in (("l", -1.0), ("r", 1.0)):
            make(side, x)

    def children(self, name):
        return [n for n in self.names if self.parent[n] == name]

    def end(self, name):
        """Where a bone points at rest: its tip, its first child, or a little on."""
        if name in self.tip:
            return self.tip[name]
        kids = self.children(name)
        if kids:
            return self.at[kids[0]]
        return self.at[name] + V(0, 0, 0.05)

    def leg(self, prefix, hind, left, points, x, scapula=None, parent=None):
        """Adds a leg `prefix` (fl, fr, hl, hr) through `points` (y, z from the top: root,
        knee, ankle, toe joint, toe tip), `x` out from the middle; `scapula` (y, z) puts a
        shoulder blade above it."""
        p = [V(x if i > 0 or True else x, y, z) for i, (y, z) in enumerate(points)]
        blade = None
        if scapula is not None:
            blade = self.bone(f"{prefix}_scapula", parent, V(x * 0.7, *scapula))
            parent = blade
        a = self.bone(f"{prefix}_upper", parent, p[0])
        b = self.bone(f"{prefix}_lower", a, p[1])
        c = self.bone(f"{prefix}_foot", b, p[2])
        d = self.bone(f"{prefix}_toe", c, p[3], p[4])
        self.legs.append(Leg(prefix, hind, left, blade, a, b, c, d))


# What a pose may say, and what it means left unsaid. Angles in degrees, distances in
# blocks. The pelvis, chest and head turns are the world's (a head stays level however the
# neck bends); the rest are relative to the bone they hang from.
CHANNELS = {
    "x": 0.0, "y": 0.0, "z": 0.0,
    "pelvis.pitch": 0.0, "pelvis.yaw": 0.0, "pelvis.roll": 0.0,
    "chest.pitch": 0.0, "chest.yaw": 0.0, "chest.roll": 0.0,
    # The back between them, arched up (positive) beyond what joins the two.
    "arch": 0.0,
    "neck.pitch": 0.0, "neck.yaw": 0.0, "neck.roll": 0.0,
    "head.pitch": 0.0, "head.yaw": 0.0, "head.roll": 0.0,
    "jaw": 0.0, "lids": 0.0,
    # Ears laid back (positive) or pricked, and turned out.
    "ears": 0.0, "ears.out": 0.0, "ear_l": 0.0, "ear_r": 0.0,
    # The tail lifted at its root, and curled up and swung along its length.
    "tail.lift": 0.0, "tail.curl": 0.0, "tail.yaw": 0.0, "tail.sway": 0.0,
    # The whole animal turned as it stands: a body rolled onto its side.
    "all.pitch": 0.0, "all.yaw": 0.0, "all.roll": 0.0, "all.x": 0.0, "all.y": 0.0, "all.z": 0.0,
}
FOOT = {"x": 0.0, "y": 0.0, "z": 0.0, "heel": 0.0, "toe": 0.0, "yaw": 0.0, "blade": 0.0, "knee": 0.0, "free": 0.0, "spread": 0.0, "upper": 0.0, "lower": 0.0}


class Solver:
    """Turns channels into every bone's local turn and place."""

    def __init__(self, rig):
        self.rig = rig
        self.short = 0.0

    def solve(self, c):
        """`c` maps channel names (and `fl.x`, `hr.heel`, ...) to values. Returns each
        bone's (rotation, offset from its rest place, scale) in its parent's frame."""
        rig = self.rig
        far = lambda k: rig.scale if k.rpartition(".")[2] in ("x", "y", "z") else 1.0
        g = lambda k: c.get(k, CHANNELS.get(k, 0.0)) * far(k)
        world, place, out = {}, {}, {}

        def put(name, rot_world, offset=V(0, 0, 0), scale=1.0):
            p = rig.parent[name]
            if p is None:
                base, rp = rig.at[name] + offset, np.eye(3)
            else:
                rp = world[p]
                base = place[p] + rp @ (rig.at[name] - rig.at[p] + offset)
            world[name], place[name] = rot_world, base
            out[name] = (rp.T @ rot_world, np.array(offset, float), scale)

        def local(name, rot, offset=V(0, 0, 0), scale=1.0):
            put(name, (world[rig.parent[name]] if rig.parent[name] else np.eye(3)) @ rot, offset, scale)

        local("root", np.eye(3))
        pelvis = turn(g("pelvis.pitch"), g("pelvis.yaw"), g("pelvis.roll"))
        chest = turn(g("chest.pitch"), g("chest.yaw"), g("chest.roll"))
        put("pelvis", pelvis, V(g("x"), g("y"), g("z")))
        arch = g("arch")
        # However many joints the back has, it goes from the one to the other through them.
        back = [n for n in rig.names if n.startswith("spine")]
        for i, n in enumerate(back):
            put(n, slerp(pelvis, chest, 0.99 * (i + 1) / (len(back) + 1)) @ rx(arch * (0.5 - i / max(len(back) - 1, 1))))
        put("chest", chest)
        necks = [n for n in rig.names if n.startswith("neck")]
        k = 1.0 / max(len(necks), 1)
        for n in necks:
            local(n, turn(g("neck.pitch") * k, g("neck.yaw") * k, g("neck.roll") * k))
        put("head", turn(g("head.pitch"), g("head.yaw") + g("chest.yaw") * 0.5, g("head.roll")))
        if "jaw" in rig.names:
            local("jaw", rx(-g("jaw")))
        if "lids" in rig.names:
            local("lids", np.eye(3), scale=1.0 + g("lids") * rig.lids)
        for side, x in (("l", -1.0), ("r", 1.0)):
            n = f"ear_{side}"
            if n in rig.names:
                local(n, turn(g("ears") + g(n), -x * g("ears.out"), -x * g("ears.out") * 0.5))
        tail = [n for n in rig.names if n.startswith("tail")]
        for i, n in enumerate(tail):
            lift = g("tail.lift") if i == 0 else g("tail.curl")
            yaw = g("tail.yaw") * (1.0 if i == 0 else 0.5) + g(f"tail{i + 1}.yaw") + g("tail.sway") * (i + 1) / len(tail)
            local(n, turn(-lift + g(f"tail{i + 1}.pitch"), yaw))

        for leg in rig.legs:
            f = lambda k: c.get(f"{leg.name}.{k}", FOOT[k]) * far(k)
            if leg.scapula:
                local(leg.scapula, rx(f("blade")))
            free = f("free")
            # Hanging free of the ground, turned joint by joint: wholly, or part of the way
            # from standing on it.
            up = world[rig.parent[leg.upper]]
            loose = [up @ turn(f("upper"), 0, f("spread") * (-1 if leg.left else 1))]
            for k in ("lower", "heel", "toe"):
                loose.append(loose[-1] @ rx(f(k)))
            if free > 0.999:
                for bone, r in zip((leg.upper, leg.lower, leg.foot, leg.toe), loose):
                    put(bone, r)
                continue
            base = rig.parent[leg.upper]
            hip = place[base] + world[base] @ (rig.at[leg.upper] - rig.at[base])
            toe = rig.at[leg.toe] + V(f("x"), f("y"), f("z"))
            foot_turn = turn(f("heel"), f("yaw"), 0)
            ankle = toe - foot_turn @ (rig.at[leg.toe] - rig.at[leg.foot])
            a0, b0, c0 = rig.at[leg.upper], rig.at[leg.lower], rig.at[leg.foot]
            l1, l2 = np.linalg.norm(b0 - a0), np.linalg.norm(c0 - b0)
            to = ankle - hip
            d = np.linalg.norm(to)
            reach = (l1 + l2) * 0.998
            if d > reach:
                self.short = max(self.short, d - reach)
                to, d = to / d * reach, reach
            d = max(d, abs(l1 - l2) * 1.02)
            # The knee keeps the side it has at rest, in the plane of the body.
            side = turn(0, f("yaw") + (g("chest.yaw") if not leg.hind else g("pelvis.yaw")), f("knee")) @ V(1, 0, 0)
            rest_sign = np.sign(np.cross(b0 - a0, c0 - b0)[0]) or 1.0
            cos = np.clip((l1 * l1 + d * d - l2 * l2) / (2 * l1 * d), -1, 1)
            ang = np.arccos(cos)
            ax = to / np.linalg.norm(to)
            F = frame(ax, side)
            # Turned about the side axis: the knee off the line from hip to ankle.
            across = np.cross(F[:, 1], ax)
            knee = hip + l1 * (np.cos(ang) * ax - rest_sign * np.sin(ang) * across)
            ankle = hip + to
            side0 = V(1, 0, 0)
            ru = frame(knee - hip, F[:, 1]) @ frame(b0 - a0, side0).T
            rl = frame(ankle - knee, F[:, 1]) @ frame(c0 - b0, side0).T
            for bone, r, l in zip((leg.upper, leg.lower, leg.foot, leg.toe), (ru, rl, foot_turn, turn(f("toe"), f("yaw"), 0)), loose):
                put(bone, slerp(r, l, free) if free > 1e-3 else r)
        for n in rig.names:
            if n not in out:
                local(n, np.eye(3))
        whole = turn(g("all.pitch"), g("all.yaw"), g("all.roll"))
        if not np.allclose(whole, np.eye(3)) or any(abs(g(k)) > 1e-6 for k in ("all.x", "all.y", "all.z")):
            out["root"] = (whole, V(g("all.x"), g("all.y"), g("all.z")), 1.0)
        self.world, self.place = world, place
        return out
