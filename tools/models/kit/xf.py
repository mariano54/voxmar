"""Rotations and transforms, plain numpy. Model space is the game's: feet at the origin,
Y up, the animal facing -Z, one unit a block. Turns are degrees: pitch about X lifts the
nose, yaw about Y turns to the animal's left, roll about Z leans to its left."""

import numpy as np

V = lambda *c: np.array(c, float)


def rx(d):
    a = np.radians(d)
    c, s = np.cos(a), np.sin(a)
    return np.array([[1, 0, 0], [0, c, -s], [0, s, c]], float)


def ry(d):
    a = np.radians(d)
    c, s = np.cos(a), np.sin(a)
    return np.array([[c, 0, s], [0, 1, 0], [-s, 0, c]], float)


def rz(d):
    a = np.radians(d)
    c, s = np.cos(a), np.sin(a)
    return np.array([[c, -s, 0], [s, c, 0], [0, 0, 1]], float)


def turn(pitch=0.0, yaw=0.0, roll=0.0):
    return ry(yaw) @ rx(pitch) @ rz(roll)


def unit(v):
    n = np.linalg.norm(v)
    return v / n if n > 1e-9 else v


def frame(direction, side):
    """A basis whose first axis is `direction`, its second as near `side` as can be."""
    a = unit(direction)
    b = unit(side - a * np.dot(side, a))
    return np.stack([a, b, np.cross(a, b)], axis=1)


def quat(m):
    """(x, y, z, w) of a rotation matrix."""
    t = np.trace(m)
    if t > 0:
        s = np.sqrt(t + 1) * 2
        q = [(m[2, 1] - m[1, 2]) / s, (m[0, 2] - m[2, 0]) / s, (m[1, 0] - m[0, 1]) / s, s / 4]
    else:
        i = int(np.argmax(np.diag(m)))
        j, k = (i + 1) % 3, (i + 2) % 3
        s = np.sqrt(max(1 + m[i, i] - m[j, j] - m[k, k], 1e-12)) * 2
        q = [0, 0, 0, (m[k, j] - m[j, k]) / s]
        q[i], q[j], q[k] = s / 4, (m[j, i] + m[i, j]) / s, (m[k, i] + m[i, k]) / s
    q = np.array(q)
    return q / np.linalg.norm(q)


def matrix(q):
    x, y, z, w = q
    return np.array(
        [
            [1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w)],
            [2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w)],
            [2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)],
        ]
    )


def slerp(a, b, t):
    """Between two rotation matrices."""
    p, q = quat(a), quat(b)
    d = np.dot(p, q)
    if d < 0:
        q, d = -q, -d
    if d > 0.9995:
        r = p + (q - p) * t
    else:
        th = np.arccos(d)
        r = (np.sin((1 - t) * th) * p + np.sin(t * th) * q) / np.sin(th)
    return matrix(r / np.linalg.norm(r))


def smooth(x):
    x = np.clip(x, 0, 1)
    return x * x * (3 - 2 * x)
