"""The skeleton every person has, and the measures of the body on it. Sizes are blocks: a
grown person 1.8 tall, about five heads, arms a little out from their sides."""

import numpy as np

from kit.rig import Arm, Leg, Rig
from kit.xf import V

HIP, KNEE, ANKLE = V(0.092, 0.865, 0.0), V(0.104, 0.475, -0.014), V(0.108, 0.105, 0.022)
BALL, TOE = V(0.115, 0.035, -0.085), V(0.118, 0.03, -0.165)
SHOULDER, ELBOW, WRIST = V(0.208, 1.330, 0.012), V(0.262, 1.075, 0.024), V(0.294, 0.845, 0.004)
KNUCKLE, TIP = V(0.303, 0.765, -0.002), V(0.308, 0.675, -0.002)
GRIP = V(0.290, 0.758, -0.004)
SKULL = V(0.0, 1.468, 0.0)


def skeleton():
    r = Rig()
    r.bone("root", None, V(0, 0, 0), V(0, 0.1, 0))
    r.bone("pelvis", "root", V(0, 0.89, 0.0))
    r.bone("spine1", "pelvis", V(0, 1.00, 0.004))
    r.bone("spine2", "spine1", V(0, 1.10, 0.004))
    r.bone("chest", "spine2", V(0, 1.19, 0.0))
    r.bone("neck", "chest", V(0, 1.385, 0.016))
    r.bone("head", "neck", SKULL, SKULL + V(0, 0.33, 0))
    # The face: the pupils slide, the lids come out over the eyes, the brows lift, the mouth
    # opens (`lids` and `mouth` grow from behind the face).
    r.bone("eyes", "head", SKULL + V(0, 0.16, -0.15), SKULL + V(0, 0.16, -0.2))
    r.bone("brows", "head", SKULL + V(0, 0.21, -0.15), SKULL + V(0, 0.21, -0.2))
    r.bone("lids", "head", SKULL + V(0, 0.16, 0.05), SKULL + V(0, 0.16, 0.0))
    r.bone("mouth", "head", SKULL + V(0, 0.045, 0.02), SKULL + V(0, 0.045, -0.03))
    # A cloak's fall, or long hair's.
    r.bone("cape1", "chest", V(0, 1.33, 0.125))
    r.bone("cape2", "cape1", V(0, 1.02, 0.155))
    r.bone("cape3", "cape2", V(0, 0.70, 0.175), V(0, 0.42, 0.19))
    for side, x in (("l", -1.0), ("r", 1.0)):
        m = V(x, 1, 1)
        r.bone(f"clav_{side}", "chest", V(x * 0.045, 1.345, 0.01))
        r.bone(f"arm_{side}", f"clav_{side}", SHOULDER * m)
        r.bone(f"fore_{side}", f"arm_{side}", ELBOW * m)
        r.bone(f"hand_{side}", f"fore_{side}", WRIST * m)
        r.bone(f"fingers_{side}", f"hand_{side}", KNUCKLE * m, TIP * m)
        r.bone(f"grip_{side}", f"hand_{side}", GRIP * m, GRIP * m + V(0, 0, -0.05))
        r.bone(f"thigh_{side}", "pelvis", HIP * m)
        r.bone(f"shin_{side}", f"thigh_{side}", KNEE * m)
        r.bone(f"foot_{side}", f"shin_{side}", ANKLE * m)
        r.bone(f"toe_{side}", f"foot_{side}", BALL * m, TOE * m)
        left = side == "l"
        if left:
            r.bone("shield", "fore_l", V(-0.292, 0.900, 0.004), V(-0.40, 0.900, 0.004))
        r.legs.append(Leg(f"h{side}", True, left, None, *(f"{b}_{side}" for b in ("thigh", "shin", "foot", "toe"))))
        r.arms.append(Arm(f"a{side}", left, *(f"{b}_{side}" for b in ("clav", "arm", "fore", "hand", "fingers", "grip")), "shield" if left else None))
    r.lids = 0.10
    return r


# The trunk from the crotch up: height, half width, how far it goes forward and back, and the
# bones it follows.
TRUNK = [
    (0.800, 0.128, 0.092, 0.104, {"pelvis": 1}),
    (0.870, 0.160, 0.104, 0.122, {"pelvis": 1}),
    (0.960, 0.150, 0.102, 0.112, {"pelvis": 0.7, "spine1": 0.3}),
    (1.040, 0.140, 0.100, 0.100, {"spine1": 0.8, "spine2": 0.2}),
    (1.130, 0.160, 0.112, 0.108, {"spine2": 0.7, "chest": 0.3}),
    (1.220, 0.184, 0.126, 0.122, {"chest": 1}),
    (1.310, 0.198, 0.112, 0.126, {"chest": 1}),
    (1.362, 0.150, 0.078, 0.108, {"chest": 1}),
    (1.400, 0.075, 0.050, 0.080, {"chest": 0.7, "neck": 0.3}),
]
# Down the arm and the leg: how far (a whole number at each joint), half the width, how far
# forward and back.
ARM = [(-0.24, 0.030, 0.034, 0.034), (-0.12, 0.062, 0.068, 0.068), (0.08, 0.071, 0.077, 0.075), (0.45, 0.062, 0.068, 0.066), (0.86, 0.052, 0.055, 0.057), (1.0, 0.053, 0.053, 0.061), (1.22, 0.057, 0.061, 0.059), (1.62, 0.048, 0.053, 0.051), (1.96, 0.038, 0.043, 0.042)]
LEG = [(0.0, 0.084, 0.092, 0.100), (0.20, 0.086, 0.094, 0.102), (0.60, 0.073, 0.082, 0.080), (0.90, 0.061, 0.069, 0.060), (1.0, 0.061, 0.072, 0.056), (1.14, 0.057, 0.063, 0.062), (1.40, 0.061, 0.054, 0.078), (1.72, 0.046, 0.046, 0.054), (1.98, 0.041, 0.046, 0.046)]


def between(table, s):
    """A row of `table` (its first number in order) at `s`."""
    keys = [row[0] for row in table]
    return tuple(float(np.interp(s, keys, [row[i] for row in table])) for i in range(1, 4))


def trunk_weights(y):
    for a, b in zip(TRUNK, TRUNK[1:]):
        if a[0] <= y <= b[0]:
            k = (y - a[0]) / (b[0] - a[0])
            out = {n: w * (1 - k) for n, w in a[4].items()}
            for n, w in b[4].items():
                out[n] = out.get(n, 0) + w * k
            return out
    return dict(TRUNK[0][4] if y < TRUNK[0][0] else TRUNK[-1][4])
