"""The interface: small, dry things of wood, leather and paper, under the world's own
sounds and nothing like a machine's beep."""

from kit import *

U = "base/sounds/ui/"
KI = "kenney-interface/"


def h(source, i, length, speed=1.0, **how):
    return pitched(hit(fs(source) if isinstance(source, int) else pack(source), i, length, **how), speed)


@clip(U + "hover", 4, loud=0.16, like=(-40, -10, -3.5, -5, -12))
def _(i, dice):
    # A fingertip on wood: felt more than heard.
    return h(220196, 0, 0.03, 1.5 + 0.06 * i)


@clip(U + "open", 3, loud=0.2, like=(-20, -5, -4, -6, -12))
def _(i, dice):
    # A leather cover lifted, its boards knocking softly.
    return layers((h("rubberduck-rpg/book_01", 0, 0.16, 1.1 + 0.05 * i), -3), (h("kenney-rpg/bookOpen", 0, 0.3, 1.05), 0), (h(220200, 0, 0.05, 1.2), -5))


@clip(U + "close", 3, loud=0.2, like=(-16, -4, -4, -8, -14))
def _(i, dice):
    return layers((h("kenney-rpg/bookClose", 0, 0.3, 1.0 + 0.04 * i), 0), (h(220200, 0, 0.05, 1.0), -4, 0.03))


@clip(U + "tab", 3, loud=0.18, like=(-30, -9, -4, -4.5, -9))
def _(i, dice):
    return layers((h([615335, 615334, 615337][i], 0, 0.16, 1.1), 0), (h(220196, 0, 0.03, 1.25), -5))


@clip("base/sounds/page", 4, loud=0.2, like=(-24, -9, -4, -4.5, -8))
def _(i, dice):
    return [h(397548, 0, 0.4), h(457767, 0, 0.5), h("kenney-rpg/bookFlip1", 0, 0.4), h("kenney-rpg/bookFlip2", 0, 0.4)][i]


@clip("base/sounds/refuse", 3, loud=0.2, like=(-14, -2.5, -6, -14, -24))
def _(i, dice):
    # Two soft knocks, the second lower: no, kindly.
    knock = lambda speed: h(268500, i, 0.1, speed)  # noqa: E731
    return layers((knock(0.95), 0), (knock(0.76), -1, 0.11))


@clip(U + "quest_step", 3, loud=0.2, like=(-40, -9, -3, -6, -11))
def _(i, dice):
    # An aim ticked off: the pen's tick and one small wooden note.
    note = decay(pitched(whole(fs(220196), 0, 0.3), 1.35), 0.0, 0.2)
    ting = decay(pitched(whole(fs(170237), 0, 0.7), 0.44 + 0.0 * i), 0.0, 0.45)
    return layers((note, 0), (ting, -7, 0.02), (h(761665, i, 0.12), -9))


@clip(U + "discover", 2, loud=0.2, end=0.3, like=(-40, -8, -3.5, -5.5, -9))
def _(i, dice):
    # A new page in the journal: the leaf turned, and a glint off it.
    ting = whole(fs(452379), 0, 1.0)
    return layers((h("kenney-rpg/bookFlip3", 0, 0.35), 0), (decay(pitched(ting, 0.5), 0.0, 0.8), -7, 0.16), (decay(pitched(ting, 0.75), 0.0, 0.8), -9, 0.27))


@clip("base/sounds/fired", 2, end=0.4, like=(-18, -7, -4.5, -5, -9))
def _(i, dice):
    ember = quietened(whole(fs(392883), 0, 0.5))
    ring = decay(pitched(whole(fs(394795), 0, 1.1), 0.5 + 0.06 * i), 0.05, 1.1)
    return layers((ember, -8), (h(210867, i, 0.4, 0.9), -5, 0.05), (ring, 0, 0.35))


@clip("base/sounds/quest_claim", 3, loud=0.3, end=0.4)
def _(i, dice):
    # Coins into the purse, and a glint in the key of the quest's tune.
    ting = whole(fs(452379), 0, 1.4)
    glint = (1.0, 1.335) if i % 2 else (0.84, 1.0)
    first, second = [(443334, 17502), (17502, 443334), (443334, 443334)][i]
    return layers((whole(fs(first), 0, 0.9), 0), (h(second, 0, 0.5, 1.06), -4, 0.13), (h(565700, i, 0.3), -8, 0.05), (decay(pitched(ting, glint[0]), 0.0, 1.0), -12, 0.34), (decay(pitched(ting, glint[1]), 0.0, 1.0), -13, 0.42))
