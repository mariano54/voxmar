"""What the bare body, its face and its hair look like."""

import numpy as np

from kit.skin import TEXELS

from .body import EYE_Y
from .frame import SKULL
from .paint import SLOT

LEGEND = {
    "s": (SLOT["skin"], 1.0), "d": (SLOT["skin"], 0.84), "l": (SLOT["skin"], 0.70), "w": (SLOT["white"], 1.0), "v": (SLOT["white"], 0.80), "k": (SLOT["pupil"], 1.0), "i": (SLOT["iris"], 1.22), "I": (SLOT["iris"], 0.95),
    "m": (SLOT["mouth"], 1.0), "M": (SLOT["mouth"], 0.7), "t": (SLOT["tooth"], 1.0), "b": (SLOT["brow"], 1.0), "P": (SLOT["lips"], 0.94), "p": (SLOT["lips"], 1.14),
}


def paint(b, skin):
    t = b.t
    body = b.on("body/")
    b.flesh(body | b.on("face_heavy/nose", "face_long/nose"))
    # Shadow under the chin and where the neck goes into the shoulders, in the elbow's and
    # the knee's bend, and the knuckles and knees a little flushed.
    b.light(b.on("body/neck") & (b.y > 1.43), -0.16)
    b.light(b.on("body/neck") & (b.y > 1.39) & (b.z < 0), -0.06)
    hands = b.on("body/hand", "body/fingers", "body/thumb")
    b.put(b.on("body/fingers") & (b.y < 0.72) & (b.y > 0.69), "flush")
    b.light(b.on("body/fingers") & (b.y < 0.70), 0.05)
    b.light(hands & (np.abs(b.n[:, 0]) > 0.6) & (b.x * b.n[:, 0] < 0), -0.08)
    b.put(b.on("body/shin") & (b.y < 0.50) & (b.y > 0.44) & (b.n[:, 2] < -0.4), "flush", 1.0)
    b.light(b.on("body/fore") & (b.y > 1.05) & (b.n[:, 2] < -0.4), -0.06)
    # Smalls: linen about the hips, so no one is ever bare.
    hips = (b.on("body/torso") & (b.y < 0.965)) | (b.on("body/thigh") & (b.y > 0.70))
    b.cloth(hips, "hem", 3)
    b.light(hips & (b.y > 0.94), -0.1)
    head_(b)
    for side in ("l", "r"):
        flip = lambda rows: rows if side == "r" else [r[::-1] for r in rows]
        # At the viewer's left its right eye, the outer corner first.
        skin.paint_decal(f"body/white_{side}", flip(["vww", "wwv"]), LEGEND)
        skin.paint_decal(f"body/iris_{side}", ["k", "i"], LEGEND)
        skin.paint_decal(f"body/hood_{side}", ["ddd"], LEGEND)
        skin.paint_decal(f"body/lid_{side}", ["ddd", "lll"], LEGEND)
    skin.paint_decal("body/mouth", ["ttt", "MmM"], LEGEND)
    b.put(b.on("body/brow", "face_fine/brow", "face_heavy/brow", "face_long/brow"), "brow", 1.0)
    for side in ("l", "r"):
        skin.paint_decal(f"face_fine/lash_{side}", ["kkkk"], LEGEND)
    skin.paint_decal("face_fine/mouth_lips", ["PPPP", "pppp"], LEGEND)


def head_(b):
    head = b.on("body/head")
    q = b.p - SKULL
    hx, hy, hz = np.abs(q[:, 0]) * TEXELS, q[:, 1], q[:, 2]
    front = head & (b.n[:, 2] < -0.55)
    row = np.floor((hy - EYE_Y) * TEXELS + 1e-3)
    # The brow's shadow over the eyes, warm cheeks, the nose's sides, the mouth's line with
    # a light under it, and a jaw a shade down.
    b.light(front & (row == 1) & (hx > 0.5) & (hx < 4.2), -0.10)
    b.put(head & (row <= -2) & (row >= -3) & (hx > 2.6) & (hx < 4.6) & (hz < -0.08), "flush", 1.0)
    b.light(front & (row == -2) & (hx < 4.2) & (hx > 1.0), 0.05)
    mouth = front & (np.floor((hy - 0.045) * TEXELS + 1e-3) == 0)
    b.put(mouth & (hx < 1.1), "lips", 0.90)
    b.light(mouth & (hx > 1.1) & (hx < 2.1), -0.26)
    b.light(front & (hy < 0.012) & (hx < 2.0), 0.07)
    b.light(head & (hy < 0.03) & (b.n[:, 1] < -0.3), -0.18)
    b.light(head & (np.abs(b.n[:, 0]) > 0.7) & (hy < 0.09), -0.06)
    nose = b.on("body/nose", "face_heavy/nose", "face_long/nose")
    ny = b.y - SKULL[1]
    b.put(nose & (ny < 0.115), "flush", 1.02)
    b.light(nose & (np.abs(b.n[:, 0]) > 0.45), -0.13)
    b.light(nose & (b.n[:, 2] < -0.7), 0.09)
    b.put(nose & (b.n[:, 1] < -0.5), "flush", 0.72)
    ear = b.on("body/ear")
    b.put(ear & (b.n[:, 2] < 0.2), "flush", 0.92)
    b.light(ear & (np.floor(ny * TEXELS) == 4) & (np.abs(b.n[:, 0]) > 0.3), -0.18)
