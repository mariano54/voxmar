"""What the player does and what comes of it: hands at work, food, fire, doors and lids, and
the player's own body (`events`)."""

from kit import *
from dsp import envelope, hits

A = "base/sounds/"
W = "base/sounds/work/"
RPG = "rubberduck-rpg/"
KEN = "kenney-rpg/"


def cut(source, start, length, speed=1.0):
    """A stretch of a recording, its hiss taken down, and its beginning and end softened."""
    source = fs(source) if isinstance(source, int) else pack(source)
    before = min(start, 0.4)
    near = quietened(whole(source, start - before, length + 0.8), strength=0.7)
    return fade(pitched(near[seconds(before) :][: seconds(length)], speed), 0.004, min(0.06, length / 3))


def h(source, i, length, speed=1.0, **how):
    return pitched(hit(fs(source) if isinstance(source, int) else pack(source), i, length, **how), speed)


# -- Food and drink -------------------------------------------------------------------------


@clip(A + "eat", 5, like=(-16, -6, -4, -6, -11))
def _(i, dice):
    # A bite and two chews.
    bite = [h(250106, 0, 0.35), h(79240, 0, 0.35), h(199923, 3, 0.35), h(275015, 0, 0.35), h(199923, 9, 0.35)][i]
    chew = [h(548367, i * 2 + k, 0.24, dice.uniform(0.95, 1.05)) for k in range(2)]
    return layers((bite, 0), (chew[0], -6, 0.36), (chew[1], -9, 0.62))


@clip(A + "drink", 4, like=(-20, -4, -3.5, -9, -15))
def _(i, dice):
    source, start = [(56270, 0.35), (194808, 0.2), (271456, 2.0), (56270, 1.6)][i]
    return whole(fs(source), start, 1.25)


# -- Made at the grid -----------------------------------------------------------------------


@clip(A + "craft", 5, like=(-13, -4, -5, -8, -13))
def _(i, dice):
    # Parts fitted: a slide, a knock home, and a lighter one to be sure.
    slide = h(478238, i * 3, 0.2)
    return layers((highpass(slide, 400), -8), (h(174635, i, 0.2, 1.05), 0, 0.1), (h("kenney-rpg/handleSmallLeather", 0, 0.2), -10, 0.16), (h(540770, i, 0.18, 1.2), -4, 0.27))


@clip(W + "knap", 5, like=(-22, -11, -6, -3.5, -7))
def _(i, dice):
    flakes = h(554148, i * 3, 0.24, 1.5)
    return layers((h(538024, i, 0.16, 1.05), 0), (h(539973, 0, 0.16, dice.uniform(0.95, 1.15)), -3, 0.2), (flakes, -9, 0.24), (h(538024, i + 3, 0.16, 1.1), -4, 0.42))


@clip(W + "scrape_hide", 3)
def _(i, dice):
    stroke = lambda k: swell_to(cut(398404, 0.05 + 0.3 * (k % 3), 0.34, 0.9), 0.14, 0.3)  # noqa: E731
    return layers((stroke(i), 0), (stroke(i + 1), -2, 0.36), (h(97167, i, 0.14), -10, 0.7))


@clip(W + "shape_clay", 3, like=(-12, -5, -4, -7, -12))
def _(i, dice):
    return layers((h(445109, 0, 0.24, 1.0 + 0.06 * i), 0), (h(560953, i * 2, 0.26), -4, 0.22), (h(445117, 0, 0.24, 0.95 - 0.05 * i), -2, 0.46))


@clip(W + "clink", 3, like=(-22, -9, -5, -4, -8))
def _(i, dice):
    return layers((h(568757, 0, 0.3, 0.9 + 0.08 * i), 0), (h(397597, i, 0.24, 1.0), -5, 0.18), (h(734610, i * 3, 0.2), -7, 0.33))


@clip(W + "dress_stone", 4, like=(-14, -6, -4, -6, -10))
def _(i, dice):
    return layers((h(487084, i * 4, 0.2), 0), (h(487084, i * 4 + 1, 0.2), -2, 0.22), (h(554148, i * 3 + 1, 0.24, 1.2), -7, 0.26), (h(487084, i * 4 + 2, 0.2), -1, 0.46))


@clip(W + "twist", 3, like=(-22, -8, -4, -5, -9))
def _(i, dice):
    return layers((cut(254735, 1.0 + 3.1 * i, 0.4), 0), (cut(254735, 2.2 + 3.1 * i, 0.4), -2, 0.38))


@clip(W + "whittle", 4, like=(-20, -8, -4, -5, -9))
def _(i, dice):
    return layers((h(481852, i * 5, 0.24), 0), (h(481852, i * 5 + 2, 0.24), -1, 0.24), (h(481889, i * 3, 0.2), -4, 0.48))


# -- Fire -----------------------------------------------------------------------------------


def strike(i, dice):
    return layers((h(538024, i * 2 + 1, 0.16), 0), (h(764961, i, 0.16), -3, 0.2))


def catch(start, length=0.9, speed=1.0):
    """Tinder going up: a breath in, and the flames' first roar."""
    return swell_to(cut(186374, start, length + 0.4, speed), 0.28, length)


@clip(A + "light", 3, end=0.2, like=(-14, -7, -5, -5, -8))
def _(i, dice):
    return layers((strike(i, dice), 0), (catch(0.3 + 0.7 * i), -3, 0.34))


@clip(W + "kindle_hearth", 3, end=0.3, like=(-9, -5, -5, -7, -11))
def _(i, dice):
    crackle = cut(392883, 0.0, 0.3)
    return layers((strike(i + 1, dice), -2), (catch(0.2 + 0.6 * i, 1.0, 0.85), 0, 0.26), (cut(260555, 0.1, 0.9, 0.9), -4, 0.3), (highpass(crackle, 1500), -14, 0.8))


@clip(W + "kindle_kiln", 3, end=0.3, like=(-6, -4, -6, -9, -14))
def _(i, dice):
    return layers((strike(i, dice), -5), (cut(260554, 0.1, 1.0, 0.8), 0, 0.2), (catch(0.4 + 0.5 * i, 1.0, 0.7), -2, 0.24), (thump(40, 95, 0.3), -6, 0.3))


@clip(A + "fire_catch", 3, end=0.3, like=(-7, -5, -5, -8, -12))
def _(i, dice):
    return layers((swell_to(cut([260555, 260554, 260555][i], 0.05, 1.0, 1.0 - 0.06 * i), 0.14, 0.8), 0), (catch(0.8 + 0.5 * i, 0.9), -3), (h(354103, i, 0.1, 1.2), -13, 0.1))


def sizzle(start, length, rise=0.05):
    return swell_to(highpass(whole(fs(387968 if length >= 0.8 else 353124), start * (1.0 if length < 0.8 else 0.4), length + 0.3), 250), rise, length)


@clip(A + "cook", 3, end=0.4)
def _(i, dice):
    # Laid in the pan: a slap, and the fat answering.
    return layers((swell_to(whole(fs(201936), 0.5 + 2.2 * i, 1.8), 0.05, 1.3), 0), (h(445109, 0, 0.1, 1.3), -11))


@clip(A + "cooked", 3, end=0.15)
def _(i, dice):
    return layers((h(528894, i, 0.3, 1.05), 0), (sizzle(4.0 + 4 * i, 0.5, 0.02), -9), (h(KEN + "metalPot1", 0, 0.24), -9, 0.05))


@clip(A + "burnt", 3, end=0.3)
def _(i, dice):
    return layers((sizzle(12.0 + 3 * i, 0.9, 0.03), 0), (lowpass(h(445109, 0, 0.2, 0.7), 1500), -5), (cut(362976, 1.0 + 2 * i, 0.4), -9, 0.25))


@clip(A + "baked", 3)
def _(i, dice):
    knock = lambda k: h(268500, i * 2 + k, 0.12, 1.15)  # noqa: E731
    return layers((knock(0), 0), (knock(1), -2, 0.17), (h(414310, i * 2, 0.24), -7, 0.3))


@clip(W + "smelt", 3, end=0.3, like=(-12, -6, -5, -6, -8))
def _(i, dice):
    ore = h(567250, i * 3, 0.35, 1.3)
    return layers((ore, 0), (h(568757, 0, 0.2, 0.6), -5, 0.06), (sizzle(7 + 4 * i, 0.9, 0.12), -4, 0.18), (cut(260554, 0.2, 0.9, 0.9), -8, 0.1))


@clip(W + "fired", 3, like=(-20, -8, -5, -4, -8))
def _(i, dice):
    return layers((decay(h(394795, 0, 0.6, 0.55 + 0.05 * i), 0.05, 0.5), 0), (h(397597, i * 2, 0.24), -4, 0.12), (h(734610, i * 2 + 1, 0.2), -9, 0.24))


@clip(W + "ingot", 3, end=0.25, like=(-20, -9, -6, -4, -6))
def _(i, dice):
    clank = decay(h([270589, 270588, 96132][i], 0, 0.8, 0.9), 0.03, 0.6)
    return layers((clank, 0), (h("rubberduck-rpg/metal_01", 0, 0.24), -4, 0.13), (sizzle(9 + 3 * i, 0.6, 0.04), -10, 0.08))


@clip(W + "charcoal", 3)
def _(i, dice):
    return layers((h(362976, i * 4, 0.4), 0), (h(362976, i * 4 + 2, 0.35), -3, 0.26), (h(734610, i, 0.12, 1.3), -11, 0.3))


# -- Stations -------------------------------------------------------------------------------


@clip(W + "hang", 3, like=(-12, -5, -4.5, -7, -12))
def _(i, dice):
    return layers((h(607909, i * 3, 0.24, 0.8), 0), (cut(276473, 0.6 + 1.7 * i, 0.4), -7, 0.12), (h(540770, i, 0.14), -6, 0.05))


@clip(W + "stir", 3, like=(-20, -6, -3.5, -7, -13))
def _(i, dice):
    swirl = swell_to(cut(539822, 0.6 + 1.6 * i, 0.7, 1.1), 0.2, 0.6)
    return layers((h(398032, i, 0.35, 0.9), 0), (swirl, -5, 0.2), (h(KEN + "metalPot2", 0, 0.2), -8, 0.72))


@clip(W + "heap", 3, like=(-12, -6, -5, -6, -8))
def _(i, dice):
    return layers((h(444485, i * 4, 0.4, 0.85), 0), (h(384361, i * 2, 0.3, 0.9), -3), (h(560953, i, 0.2), -10, 0.1))


@clip(W + "kiln_load", 3, end=0.25, like=(-10, -5, -5, -7, -11))
def _(i, dice):
    return layers((h(429402, 0, 0.3, 0.9 + 0.05 * i), 0), (h(362976, i * 3 + 1, 0.3), -6, 0.05), (catch(0.5 + 0.5 * i, 0.8), -5, 0.14))


@clip(W + "grind", 3, end=0.2, like=(-9, -4, -5, -9, -14))
def _(i, dice):
    stone = swell_to(cut(578490, 1.0 + 3.0 * i, 1.3, 1.15), 0.4, 1.1)
    grain = swell_to(cut(347149, 0.1, 0.9), 0.3, 0.8)
    return layers((stone, 0), (highpass(grain, 700), -7, 0.1))


@clip(W + "spin", 3, end=0.2, like=(-24, -8, -4, -5, -9))
def _(i, dice):
    whirr = cut(482663, 0.1 + 0.4 * i, 1.0, 0.8)
    t = np.arange(len(whirr)) / RATE
    return layers((whirr * (0.6 + 0.4 * np.sin(2 * np.pi * 7 * t) ** 2), 0), (cut(254735, 6 + i, 0.6), -9, 0.1))


@clip(W + "weave", 3, end=0.1, like=(-13, -4, -5, -8, -13))
def _(i, dice):
    shuttle = lambda: swell_to(cut(334218, 0.2 + 0.3 * i, 0.3), 0.12, 0.26)  # noqa: E731
    return layers((shuttle(), -6), (h(174635, i, 0.16, 1.1), 0, 0.27), (h(540770, i, 0.14, 1.05), -5, 0.36), (shuttle(), -7, 0.5), (h(174635, i + 1, 0.16, 1.12), -1, 0.78))


@clip(W + "flour", 3, like=(-18, -8, -4.5, -5, -7))
def _(i, dice):
    sift = highpass(swell_to(pitched(whole(fs([326304, 326301, 326302][i]), 0.6, 0.5), 0.36), 0.15, 0.6), 700)
    return layers((sift, -2), (h(KEN + f"cloth{i + 1}", 0, 0.2), 0), (h(384361, i, 0.14, 1.2), -9, 0.1))


@clip(W + "twine", 3)
def _(i, dice):
    return layers((cut(254735, 9.0 + 2 * i, 0.4), 0), (h(540266, 0, 0.24, 1.0 + 0.05 * i), -1, 0.36))


@clip(W + "cloth", 3)
def _(i, dice):
    return layers((h(701647, i * 6, 0.4), 0), (h(701647, i * 6 + 2, 0.35, 0.9), -3, 0.32), (h(KEN + f"cloth{i + 2}", 0, 0.2), -4, 0.6))


@clip(W + "pot_ready", 3, end=0.2)
def _(i, dice):
    lid = [h(389685, k, 0.2, 1.0 + 0.03 * i) for k in range(3)]
    return layers((lid[0], 0), (lid[1], -4, 0.11), (lid[2], -7, 0.2), (swell_to(cut(539820, 1 + i, 0.8), 0.1, 0.7), -5))


@clip(W + "rack_dry", 2)
def _(i, dice):
    return layers((h(420390, i * 6, 0.5), 0), (h(398898, 0, 0.3), -10, 0.1))


@clip(W + "compost_ready", 2, end=0.2)
def _(i, dice):
    return layers((lowpass(h(210867, i, 0.8, 0.8), 2500), 0), (h(444485, i * 5, 0.4, 0.8), -7, 0.1))


@clip(A + "store_open", 3, end=0.1, like=(-12, -4, -4.5, -8, -14))
def _(i, dice):
    # A lid: the hasp, a short creak, the back of it meeting its stay.
    creak = cut(202092, 1.0 + 0.5 * i, 0.5)
    return layers((h(271378, i, 0.14), -5), (creak, 0, 0.09), (h(771164, 0, 0.3), -3, 0.06), (h(540770, i, 0.16, 0.9), -4, 0.5))


@clip(A + "store_barrel", 3, end=0.15, like=(-8, -3, -6, -10, -16))
def _(i, dice):
    return layers((h(478238, i * 2, 0.24, 0.8), -4), (h(66771, i, 0.4, 0.85), 0, 0.16), (lowpass(h(174635, i, 0.3, 0.6), 900), -2, 0.16))


@clip(A + "store_cupboard", 3, end=0.08, like=(-14, -5, -4, -7, -12))
def _(i, dice):
    return layers((h(278204, 0, 0.1, 0.7), -9), (h([219484, 219486, 219484][i], 0, 0.4, 1.05), 0, 0.03), (cut(219499, 0.1, 0.35, 1.1), -8, 0.12))


@clip(A + "store_jar", 3, like=(-22, -8, -4, -5, -9))
def _(i, dice):
    return layers((h(434999 if i % 2 else 389685, 0, 0.4, 0.85), 0), (h(568757, 0, 0.24, 0.8 + 0.05 * i), -3, 0.3))


@clip(A + "store_basket", 3, like=(-18, -7, -4, -5, -10))
def _(i, dice):
    return layers((h(288942, i * 5, 0.4), 0), (h(288938, i * 3, 0.35), -3, 0.24))


def latch(i, speed=1.0):
    return layers((h(126041, i % 2, 0.16, speed), 0), (h(KEN + "metalLatch", 0, 0.16, speed), -5, 0.02))


@clip(A + "door", 3, end=0.1, like=(-13, -4, -4, -8, -14))
def _(i, dice):
    creak = cut([168650, 339184, 168650][i], [1.0, 1.2, 5.4][i], 0.7, 1.05)
    return layers((latch(i, 0.9), -3), (h(KEN + f"doorOpen_{1 + i % 2}", 0, 0.5), 0, 0.08), (creak, -8, 0.12))


@clip(A + "shut", 3, end=0.1, like=(-9, -3, -5.5, -9, -15))
def _(i, dice):
    creak = cut(219499, 0.05, 0.3, 1.1)
    return layers((creak, -9), (h(KEN + f"doorClose_{i + 1}", 0, 0.4), 0, 0.2), (h(266682, 0, 0.35, 0.95), -3, 0.2), (latch(i), -8, 0.3))


@clip(A + "gate", 3, end=0.1, like=(-13, -5, -4.5, -6, -11))
def _(i, dice):
    return layers((latch(i, 0.85), 0), (cut(861827, 0.2 + 0.5 * i, 0.5), -4, 0.1), (h(540770, i, 0.2, 0.75), -1, 0.55))


@clip(A + "shutters", 3, end=0.1, like=(-11, -4, -5, -8, -14))
def _(i, dice):
    return layers((cut(450381, 1.0 + 3 * i, 0.4), -6), (h(540770, i, 0.2, 0.85), 0, 0.26), (h(540770, i + 1, 0.2, 0.95), -2, 0.41), (h(278204, 0, 0.08, 0.6), -11, 0.48))


@clip(A + "hatch", 3, end=0.15, like=(-7, -3, -6, -10, -16))
def _(i, dice):
    return layers((cut(326460, 0.4 + 0.9 * i, 0.5, 0.8), -5), (h(372877, i, 0.4, 0.8), 0, 0.4), (thump(50, 130, 0.16), -3, 0.4))


@clip(A + "curtain", 3, end=0.1, like=(-26, -11, -5, -4, -6))
def _(i, dice):
    return swell_to(cut([51137, 344363, 51138][i], [0.3, 0.2, 0.6][i], 0.9), 0.22, 0.7)


# -- Rest, sit, and the small doings --------------------------------------------------------


@clip(A + "sleep", 3, end=0.2, like=(-14, -5, -4, -8, -13))
def _(i, dice):
    return layers((cut([320141, 320143, 320142][i], 0.2, 0.9), 0), (h(420390, i * 5, 0.4, 0.8), -9, 0.15))


@clip(A + "bed_frame", 3, end=0.15, like=(-11, -4, -4.5, -9, -15))
def _(i, dice):
    return layers((cut(390323, 0.4 + 1.2 * i, 0.5, 0.85), 0), (h(540770, i, 0.16, 0.7), -4), (cut(320141, 0.6, 0.6), -4, 0.1))


@clip(A + "seat_wood", 3, end=0.1, like=(-11, -4, -4.5, -9, -15))
def _(i, dice):
    return layers((h(219677, i, 0.3), 0), (cut(201992, 0.5 + 2.5 * i, 0.4), -6, 0.1), (h(KEN + f"cloth{i + 1}", 0, 0.2), -7))


@clip(A + "rocking_chair", 3, end=0.2, like=(-12, -4, -4.5, -8, -14))
def _(i, dice):
    return layers((h(219677, i, 0.2), -3), (cut(276473, 0.5 + 2.6 * i, 0.5), 0, 0.1), (cut(276473, 1.6 + 2.6 * i, 0.5), -4, 0.75))


@clip(A + "cast", 3, end=0.15, like=(-22, -6, -4, -5, -9))
def _(i, dice):
    whip = swell_to(whole(pack(f"artisticdude-swishes/swish-{4 + i}")), 0.09, 0.26)
    return layers((highpass(whip, 500), 0), (cut(464697, 0.2, 0.5), -7, 0.14))


@clip(A + "catch", 3, end=0.2, like=(-14, -5, -4, -6, -11))
def _(i, dice):
    return layers((h(583348, i, 0.4), 0), (h(649003, 0, 0.4, 1.0 + 0.08 * i), -2, 0.3), (h(445109, 0, 0.14, 1.3), -6, 0.55), (h(445109, 0, 0.14, 1.4), -9, 0.72))


@clip(A + "pickup", 6, loud=0.2, like=(-22, -5, -3, -8, -14))
def _(i, dice):
    # Into the pack: a small round pop, with the brush of a hand.
    pop = pitched(whole(fs(202230), 0, 0.16), 0.85 + 0.09 * i)
    return layers((pop, 0), (highpass(h(KEN + f"cloth{1 + i % 4}", 0, 0.08), 900), -13))


@clip(A + "tend", 3)
def _(i, dice):
    return layers((h(171935, i * 2, 0.35, 0.8), -3), (h(414310, i * 3, 0.24, 1.1), -5, 0.1), (lowpass(h(97167, i * 2, 0.16, 0.8), 2500), 0, 0.42))


@clip(A + "pouch", 3)
def _(i, dice):
    return layers((h(KEN + f"clothBelt{'' if i % 2 else 2}", 0, 0.3), 0), (h(KEN + "handleSmallLeather2", 0, 0.24), -3, 0.16), (h(565700, i, 0.2, 0.8), -11, 0.24))


@clip(A + "machine", 3, end=0.12, like=(-9, -4, -5, -7, -12))
def _(i, dice):
    return layers((cut(347149, 0.05, 0.4, 1.1), -5), (h(530486, 0, 0.5, 0.9 + 0.05 * i), 0, 0.26), (h("rubberduck-metalwood/metal_hit_0%d" % (i + 1), 0, 0.3), -5, 0.28), (thump(60, 140, 0.1), -5, 0.26))


@clip(A + "lock", 3, end=0.06, like=(-22, -10, -5, -3.5, -8))
def _(i, dice):
    return layers((h(342712, i * 4, 0.12), -5), (h(342712, i * 4 + 1, 0.12), -4, 0.18), (h(342712, i * 4 + 3, 0.12), -5, 0.33), (h([342702, 342707, 536414][i], 0, 0.3, 0.85), 0, 0.52))


@clip(A + "pray", 2, end=0.8, low=80)
def _(i, dice):
    bowl = pitched(whole(fs(271370), 0.0, 2.4), [1.0, 0.89][i])
    return layers((decay(bowl, 0.3, 2.6), 0), (decay(pitched(whole(fs(76888), 0.2, 2.0), [1.5, 1.33][i]), 0.1, 2.0), -9, 0.04))[: seconds(1.45)]


@clip(A + "sprinkle", 3, like=(-30, -14, -5, -4, -5))
def _(i, dice):
    return layers((swell_to(highpass(pitched(whole(fs([326304, 326301, 326302][i]), 0.6, 0.4), 0.42), 800), 0.1, 0.42), 0), (h(171935, i * 2 + 1, 0.3, 0.9), -6, 0.05))


@clip(A + "toss", 3)
def _(i, dice):
    return layers((swell_to(whole(pack(f"artisticdude-swishes/swish-{7 + i}")), 0.06, 0.2), -4), (lowpass(h(384361, i * 3, 0.2, 0.9), 2500), 0, 0.26))


@clip(W + "shear", 3, like=(-22, -10, -5, -4, -6))
def _(i, dice):
    return layers(*[(h(457038, i * 3 + k, 0.16), -k, 0.2 * k) for k in range(3)], (h(701647, i * 5, 0.3), -8, 0.2))


@clip(W + "milk", 3, like=(-24, -10, -4, -4, -7))
def _(i, dice):
    squirt = lambda k: swell_to(highpass(cut(378317, 0.8 + 0.4 * k + 0.2 * i, 0.32, 1.25), 700), 0.06, 0.24)  # noqa: E731
    return layers((squirt(0), 0), (h(KEN + "metalPot3", 0, 0.12), -12), (squirt(1), -1, 0.38), (squirt(2), -2, 0.76))


@clip(W + "honey", 3, like=(-20, -7, -4, -6, -10))
def _(i, dice):
    return layers((h(50943, i * 5, 0.3, 0.8), 0), (h(50943, i * 5 + 2, 0.3, 0.75), -2, 0.26), (h(166325, 0, 0.3, 0.6), -8, 0.55))


@clip(A + "tool_worn", 3)
def _(i, dice):
    return layers((h(276473, i, 0.24, 1.15), 0), (h(574752, i * 2, 0.08), -2, 0.2))


@clip(A + "tool_break", 3, end=0.12, like=(-14, -5, -4.5, -5, -9))
def _(i, dice):
    return layers((h(403645, 0, 0.3, 0.95 + 0.05 * i), 0), (h("rubberduck-rpg/metal_0%d" % (i + 1), 0, 0.3), -5, 0.03), (hit(fs(478238), i * 4, 0.5), -7, 0.2))


# -- The player's body ----------------------------------------------------------------------

E = "base/sounds/player/"


@clip(E + "jump", 4, like=(-18, -6, -4, -7, -12))
def _(i, dice):
    return layers((h(624478, i * 3, 0.2), 0), (h(KEN + f"cloth{i + 1}", 0, 0.16, 1.1), -3))


@clip(E + "land_hard", 3, like=(-7, -3, -6, -11, -17))
def _(i, dice):
    return layers((h([172960, 646660, 646661][i], 0, 0.3), 0), (h(504626, 0, 0.3, 0.95), -4), (h(97167, i * 5, 0.2), -9, 0.02), (thump(42, 110, 0.18), -4))


@clip(E + "heartbeat", 2, end=0.15, like=(-3, -5, -16, -28, -40), low=28)
def _(i, dice):
    # Both halves of it, lub and dub.
    source, speed = [(249716, 1.15), (249716, 1.2)][i]
    start = hits(whole(fs(source)), apart=0.6)[2 + i * 2] / RATE
    beat = pitched(whole(fs(source), start, 0.62), speed)
    # A small speaker has no such depth: some of it an octave and two up, or it is not heard.
    up = drive(lowpass(beat, 220), 3.0)
    return layers((beat, 0), (highpass(up, 90), -5))


@clip(E + "died", 2, end=0.6, like=(-5, -4, -6, -11, -18))
def _(i, dice):
    toll = decay(pitched(whole(fs(271370), 0, 2.4), 0.5), 0.2, 2.2)
    return layers((h([325270, 325269][i], 0, 0.6), 0), (whole(fs(879272), 0, 0.5), -3, 0.05), (toll, -6, 0.1), (swell_to(lowpass(whole(fs(146769), 0.1, 1.3), 2500), 0.2, 1.1), -10, 0.25))


@clip(E + "fall_small", 4, like=(-14, -4, -4.5, -8, -13))
def _(i, dice):
    return layers((h(701647, i * 4 + 1, 0.2, 1.1), 0), (h(384361, i * 2, 0.16, 1.2), -4))


@clip(E + "fall_medium", 4, like=(-8, -3.5, -5.5, -9, -15))
def _(i, dice):
    return layers((h([346694, 346692, 346693, 346695][i], 0, 0.4, 1.1), 0), (h(504626, i, 0.3, 1.1), -4), (h(384361, i * 3 + 1, 0.24), -7, 0.03))


@clip(E + "fall_large", 4, end=0.15, like=(-4.5, -3.5, -7, -11, -17))
def _(i, dice):
    second = h([325270, 325269, 346694, 346692][i], 0, 0.4, 0.85)
    return drive(layers((h(504626, 0, 0.6, 0.8), 0), (second, -3, 0.11), (h(210867, i, 0.6, 0.9), -9, 0.08), (thump(34, 90, 0.34), -1)), 0.6)


@clip(E + "tread_heavy", 4, like=(-6, -3, -7, -12, -20))
def _(i, dice):
    return layers((lowpass(h(564628, i * 3, 0.26, 0.85), 1800), 0), (thump(50, 105, 0.12), -2))


@clip(E + "tread_huge", 4, end=0.1, like=(-4, -3.5, -8, -14, -22))
def _(i, dice):
    return layers((lowpass(h(504626, 0, 0.35, 0.7 + 0.04 * i), 1400), 0), (h(384361, i * 2, 0.24, 0.8), -9, 0.02), (thump(34, 80, 0.24), 0))


# -- Taken in hand --------------------------------------------------------------------------


def draw(source, start, length=0.42, speed=1.0):
    return swell_to(whole(fs(source), start, length + 0.2), 0.1, length, 0.6) if speed == 1.0 else swell_to(pitched(whole(fs(source), start, (length + 0.2) * speed), speed), 0.1, length, 0.6)


SHEATHED = (-26, -11, -5.5, -4, -5)


@clip(E + "equip_sword", 3, end=0.2, like=SHEATHED)
def _(i, dice):
    return layers((draw([107589, 581594, 468695][i], [0.02, 0.1, 0.05][i]), 0), (h(97167, i * 3, 0.12), -9))


@clip(E + "equip_dagger", 3, end=0.12, like=SHEATHED)
def _(i, dice):
    return draw([411741, 504609, 411741][i], [0.05, 0.15, 0.1][i], 0.26, 1.25)


@clip(E + "equip_wood", 3, like=(-14, -4, -4, -8, -14))
def _(i, dice):
    # A haft slapped into the palm: a spear, an axe, a tool.
    return layers((h(66396, 0, 0.12, 0.9 + 0.08 * i), 0), (h(97167, i * 4 + 2, 0.16), -2, 0.01), (h(KEN + f"cloth{i + 1}", 0, 0.16), -6))


@clip(E + "equip_heavy", 3, like=(-9, -3, -5, -10, -16))
def _(i, dice):
    return layers((h(66396, 0, 0.16, 0.65 + 0.05 * i), 0), (h(97167, i * 4, 0.2, 0.85), -2, 0.02), (thump(70, 140, 0.08), -5))


@clip(E + "equip_bow", 3, like=(-18, -5, -4, -7, -12))
def _(i, dice):
    return layers((cut(490556, 0.2 + 0.5 * i, 0.22, 1.2), -2), (h(66396, 0, 0.1, 1.2), -3), (decay(h(542517, 0, 0.3, 1.3), 0.01, 0.2), -9, 0.06))


@clip(E + "stow", 3, like=(-14, -5, -4, -8, -13))
def _(i, dice):
    return layers((h(97167, i * 5 + 1, 0.18, 0.95), 0), (h(KEN + f"cloth{i + 1}", 0, 0.18), -2, 0.03))


@clip(E + "armour_hide", 4, like=(-13, -4.5, -4.5, -7, -12))
def _(i, dice):
    return layers((h(97167, i * 5, 0.3), 0), (h(KEN + f"cloth{i + 1}", 0, 0.24), -3, 0.08), (h(331719, 0, 0.16, 0.9), -9, 0.24))


@clip(E + "armour_metal", 4, like=(-17, -7, -5, -4.5, -6))
def _(i, dice):
    chain = h([384894, 384902, 384894, 384902][i], i, 0.4)
    return layers((h(97167, i * 4 + 3, 0.24), -2), (chain, 0, 0.03), (h("rubberduck-rpg/chain_0%d" % (1 + i % 3), 0, 0.3), -5, 0.1), (h(KEN + "metalClick", 0, 0.14), -6, 0.27))


# -- A tree brought down --------------------------------------------------------------------
# It groans as it starts to go, and lands with its crown and all its weight: by its size.

T = "base/sounds/tree/"


def crash(source, before, length, speed=1.0):
    """The loudest of a recorded fall, from `before` seconds ahead of it."""
    sound = whole(fs(source))
    top = int(envelope(sound, 0.05).argmax())
    return fade(pitched(sound[max(top - seconds(before), 0) :][: seconds(length * speed)], speed), 0.03, length * 0.45)


GROANS = [(139952, 0.1), (515313, 1.0), (515312, 0.4), (494071, 0.6)]


def groan(i, length, speed):
    source, start = GROANS[i % 4]
    return fade(pitched(whole(fs(source), start, length * speed), speed), 0.02, 0.15)


@clip(T + "creak_small", 3, like=(-16, -6, -4, -6, -10), even=0.5)
def _(i, dice):
    return layers((groan(i, 0.7, 1.3), 0), (h(164472, i, 0.3), -4, 0.05))


@clip(T + "creak_medium", 3, like=(-11, -5, -4.5, -7, -11), even=0.5)
def _(i, dice):
    return layers((groan(i, 1.0, 1.0), 0), (h(249158, i, 0.4), -4, 0.04), (h(164472, i + 1, 0.3, 0.9), -7, 0.5))


@clip(T + "creak_large", 3, like=(-7, -4, -5, -9, -14), even=0.5)
def _(i, dice):
    return layers((groan(i, 1.4, 0.75), 0), (h(249158, i, 0.5, 0.8), -3, 0.05), (h(177045, 0, 0.6, 0.8), -5, 0.6), (cut(222521, 1.0 + 2 * i, 1.2), -12, 0.1))


@clip(T + "crash_small", 3, end=0.4, like=(-11, -6, -5, -6, -8), even=0.5)
def _(i, dice):
    return layers((crash([139952, 515312, 494071][i], 0.05, 0.9, 1.35), 0), (h(17125, i, 0.6), -4, 0.03), (thump(60, 140, 0.16), -7, 0.05))


@clip(T + "crash_medium", 3, end=0.6, like=(-7, -5, -5, -7, -10), even=0.5)
def _(i, dice):
    return layers((crash([494071, 139952, 515313][i], 0.06, 1.5, 1.05), 0), (whole(fs(540278), 0.02, 1.1), -4, 0.04), (h(504626, 0, 0.5, 0.85), -5, 0.06), (thump(42, 110, 0.28), -3, 0.06), (h(354103, i, 0.3), -9, 0.3))


@clip(T + "crash_large", 3, end=0.9, like=(-4.5, -4.5, -6, -9, -13), even=0.5)
def _(i, dice):
    return drive(layers((crash([494071, 515313, 494071][i], 0.08, 2.2, [0.8, 0.8, 0.72][i]), 0), (pitched(whole(fs(540278), 0.02, 1.1), 0.75), -4, 0.05), (h(504626, 0, 0.6, 0.65), -3, 0.08), (thump(30, 85, 0.5), 0, 0.08), (whole(fs(879272), 0, 0.5), -4, 0.08), (h(444007, i * 3, 0.6, 0.8), -8, 0.4)), 0.6)
