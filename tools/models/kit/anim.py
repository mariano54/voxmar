"""Clips: keys on a pose's channels (kit.rig.CHANNELS), smoothed, and gaits worked out
from how each kind of animal really steps: which foot falls when, how long it stays down,
and what the back, neck and tail do meanwhile. Baked frame by frame for export."""

from dataclasses import dataclass, field

import numpy as np

FPS = 30


class Track:
    """A value over time through its keys: smooth, and never past a key that is an extreme
    (Blender's auto-clamped handles)."""

    def __init__(self, keys, loop=None):
        keys = sorted(keys)
        t = np.array([k[0] for k in keys], float)
        v = np.array([k[1] for k in keys], float)
        if loop:
            if abs(t[-1] - t[0] - loop) < 1e-6:
                t, v = t[:-1], v[:-1]
            t = np.concatenate([t - loop, t, t + loop])
            v = np.concatenate([v, v, v])
        self.t, self.v, self.loop = t, v, loop
        d = np.zeros(len(t))
        if len(t) > 2:
            h = np.diff(t)
            s = np.diff(v) / np.maximum(h, 1e-9)
            for i in range(1, len(t) - 1):
                if s[i - 1] * s[i] > 0:
                    w1, w2 = 2 * h[i] + h[i - 1], h[i] + 2 * h[i - 1]
                    d[i] = (w1 + w2) / (w1 / s[i - 1] + w2 / s[i])
        self.d = d

    def __call__(self, x):
        if self.loop:
            x = x % self.loop
        t, v, d = self.t, self.v, self.d
        if x <= t[0]:
            return v[0]
        if x >= t[-1]:
            return v[-1]
        i = int(np.searchsorted(t, x, side="right")) - 1
        h = t[i + 1] - t[i]
        u = (x - t[i]) / h
        a, b = v[i], v[i + 1]
        return (2 * u**3 - 3 * u**2 + 1) * a + (u**3 - 2 * u**2 + u) * h * d[i] + (-2 * u**3 + 3 * u**2) * b + (u**3 - u**2) * h * d[i + 1]


@dataclass
class Clip:
    """`poses` are (time, {channel: value}); a channel a pose leaves out is not keyed
    there. `fn(time)` gives more, added on. `lag` puts a channel behind the rest, so the
    tail and ears follow through. `meta` goes to the game: `stride` (blocks a cycle) for a
    gait, `strike` and `recover` (seconds) for an attack."""

    name: str
    seconds: float
    loop: bool = False
    poses: list = field(default_factory=list)
    fn: object = None
    base: dict = field(default_factory=dict)
    lag: dict = field(default_factory=dict)
    meta: dict = field(default_factory=dict)

    def __post_init__(self):
        keys = {}
        for t, pose in self.poses:
            for k, v in pose.items():
                keys.setdefault(k, []).append((t, v))
        self.tracks = {k: Track(v, self.seconds if self.loop else None) for k, v in keys.items()}

    def at(self, t):
        out = dict(self.base)
        for k, track in self.tracks.items():
            out[k] = out.get(k, 0.0) + track(t - self.lag.get(k, 0.0))
        if self.fn:
            for k, v in self.fn(t).items():
                out[k] = out.get(k, 0.0) + v
        return out

    def frames(self):
        n = max(int(round(self.seconds * FPS)), 1)
        return [i * self.seconds / n for i in range(n + 1)]


def mirrored(clip, name):
    """The same clip done to the other side."""
    swap = {"fl": "fr", "fr": "fl", "hl": "hr", "hr": "hl", "al": "ar", "ar": "al", "ear_l": "ear_r", "ear_r": "ear_l"}

    def flip(pose):
        out = {}
        for k, v in pose.items():
            head, _, tail = k.partition(".")
            k2 = swap.get(head, head) + ("." + tail if tail else "")
            turned = k == "x" or tail in ("yaw", "roll", "x", "sway")
            out[k2] = -v if turned else v
        return out

    c = Clip(name, clip.seconds, clip.loop, [(t, flip(p)) for t, p in clip.poses], None, flip(clip.base), {swap.get(k, k): v for k, v in clip.lag.items()}, dict(clip.meta))
    if clip.fn:
        c.fn = lambda t: flip(clip.fn(t))
    return c


def wave(p, size, at=0.0, n=1, off=0.0):
    """A swing `size` either way of `off`, `n` times a cycle, at its most at phase `at`."""
    return off + size * np.cos(2 * np.pi * n * (p - at))


@dataclass
class Gait:
    """How the feet go. `falls` says when in the stride each foot comes down (0..1),
    `duty` how much of it a fore and a hind foot stays down, `lift` how high they swing,
    `mid` where under the body each is halfway through its stance (forward negative),
    `land` and `push` the turn of the foot as it comes down and as it leaves (degrees, back
    positive), `fold` how far it folds as it swings forward."""

    stride: float
    seconds: float
    falls: dict
    duty: tuple
    lift: tuple
    mid: tuple = (0.0, 0.0)
    land: tuple = (16.0, 14.0)
    push: tuple = (-26.0, -30.0)
    fold: tuple = (-62.0, -34.0)
    blade: float = 26.0
    narrow: float = 0.0
    down: float = 0.0

    def feet(self, p, stretch=1.0):
        out = {}
        for leg, fall in self.falls.items():
            i = 1 if leg[0] == "h" else 0
            duty, lift, mid = self.duty[i], self.lift[i], self.mid[i]
            half = self.stride * duty / 2
            u = (p - fall) % 1.0
            out[f"{leg}.x"] = self.narrow * (1 if leg[1] == "l" else -1)
            if u < duty:
                s = u / duty
                z = mid - half + 2 * half * s
                heel = self.land[i] * (1 - _ease(s / 0.7)) + self.push[i] * _ease((s - 0.45) / 0.55)
                toe, y = 0.0, 0.0
            else:
                s = (u - duty) / (1 - duty)
                # Leaving and landing at the ground's own speed, it is drawn back past where
                # it left and reaches out past where it lands.
                v = self.stride * (1 - duty)
                a, b = mid + half, mid - half
                z = (2 * s**3 - 3 * s**2 + 1) * a + (s**3 - 2 * s**2 + s) * v + (-2 * s**3 + 3 * s**2) * b + (s**3 - s**2) * v
                y = lift * np.sin(np.pi * s**0.82) ** 1.15
                fold = np.sin(np.pi * np.clip(s / 0.86, 0, 1)) ** 1.1
                heel = self.push[i] * (1 - _ease(s / 0.55)) + self.land[i] * _ease((s - 0.5) / 0.5) + self.fold[i] * fold * 0.75
                toe = min(heel, 0) * 0.85 * np.sin(np.pi * s) ** 0.7
            out[f"{leg}.z"], out[f"{leg}.y"], out[f"{leg}.heel"], out[f"{leg}.toe"] = z, y, heel, toe
            if i == 0:
                out[f"{leg}.blade"] = -z * self.blade
        return out

    def duty_at(self, p):
        return {leg: ((p - fall) % 1.0) < self.duty[1 if leg[0] == "h" else 0] for leg, fall in self.falls.items()}


def _ease(x):
    x = np.clip(x, 0, 1)
    return x * x * (3 - 2 * x)


ease = _ease

# Lateral sequence, four beats: hind, fore on the same side, the other hind, the other fore.
WALK = {"hl": 0.0, "fl": 0.25, "hr": 0.5, "fr": 0.75}
# Diagonal pairs.
TROT = {"hl": 0.0, "fr": 0.0, "hr": 0.5, "fl": 0.5}
# A dog's (rotary): the hinds push into a long stretched flight, the fores into a gathered
# one, the leads crossing round the body.
ROTARY = {"hl": 0.0, "hr": 0.09, "fr": 0.44, "fl": 0.55}
# A horse's and an ox's (transverse), one flight, gathered.
TRANSVERSE = {"hl": 0.0, "hr": 0.12, "fl": 0.30, "fr": 0.44}


def gait_clip(name, gait, body, base=None, **meta):
    """A looping gait: `body(phase)` gives the rest of the pose."""

    def fn(t):
        p = (t / gait.seconds) % 1.0
        pose = gait.feet(p)
        for k, v in body(p).items():
            pose[k] = pose.get(k, 0.0) + v
        return pose

    falls = {leg: [round(f, 3), round(gait.duty[1 if leg[0] == "h" else 0], 3)] for leg, f in gait.falls.items()}
    return Clip(name, gait.seconds, True, [], fn, base or {}, {}, {"stride": gait.stride, "falls": falls, **meta})
