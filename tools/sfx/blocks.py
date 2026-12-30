"""What blocks sound like underfoot, mined, broken and set down: by family (`Stone`, every
block's `sound`) and by building material (cobblestone, thatch).

Each family's break pays off its taps: the same stuff, giving way, with its pieces falling.
Steps keep the recordings' own heel and toe; a run is struck harder, a landing takes the
whole body's weight on both feet."""

from kit import *
from dsp import envelope

B = "base/sounds/blocks/"
STEP = (-14, -5, -4.5, -7, -12)


def foot(source, i, dice, speed=1.0, apart=0.22, length=0.45):
    """One footfall as it was walked: what comes just before it kept, its roll let die away on
    its own, and its grain left alone (taking the hiss out of gravel takes the gravel)."""
    cut = hit(source[i % len(source)] if isinstance(source, list) else fs(source), i // (len(source) if isinstance(source, list) else 1), length + 0.2, apart=apart, clean=0)
    top = int(envelope(cut, 0.02).argmax())
    cut = pitched(cut[max(top - seconds(0.05), 0) :], speed * dice.uniform(0.97, 1.03))[: seconds(length)]
    t = np.arange(len(cut)) / RATE
    return fade(cut * 10 ** (-0.6 * np.clip((t - 0.15) / (length - 0.15), 0, 1) ** 1.5), 0.004, 0.06)


def some(source, i, length, dice, speed=1.0, lead=0.03, clean=0.25, **how):
    """The `i`th good hit of a recording, of one of a list of them, or of a list of files, a
    shade off its pitch and landing at once."""
    many = source if isinstance(source, list) else [source]
    one = many[i % len(many)]
    cut = hit(one if isinstance(one, Path) else fs(one), i // len(many), length + 0.25, clean=clean, **how)
    return struck(pitched(cut, speed * dice.uniform(0.96, 1.04)), length, lead)


def debris(source, i, length, dice, speed=1.0):
    """Pieces falling: as they fell, for all of `length`."""
    one = source[i % len(source)] if isinstance(source, list) else fs(source)
    return pitched(hit(one, i // (len(source) if isinstance(source, list) else 1), length, apart=0.6), speed * dice.uniform(0.95, 1.05))


def family(name, step, tap, fall, put, step_like=STEP, tap_like=None, fall_like=None, put_like=None, weight=0.0, steps=6, seconds_=0.45):
    """The eight clips of a family. `step`, `tap`, `fall` and `put` each make one take from its
    number and dice: a footfall, a tap while mining, the pieces of a break (with the taps' own
    `tap` as what cracks) and the block set down."""

    @clip(B + name + "_step", steps, like=step_like, even=0.4)
    def _(i, dice):
        return step(i, dice)[: seconds(seconds_)]

    @clip(B + name + "_run", steps, like=step_like, even=0.4)
    def _(i, dice):
        hard = pitched(step(i + steps, dice), 1.05)
        return drive(layers((hard, 0), (thump(60, 150, 0.07), -9 + weight)), 0.6)[: seconds(seconds_)]

    @clip(B + name + "_land", 4, like=(-8, -4, -5.5, -9, -15))
    def _(i, dice):
        both = layers((step(i * 2, dice), 0), (step(i * 2 + 1, dice), -2, dice.uniform(0.018, 0.035)))
        return drive(layers((both, 0), (thump(48, 130, 0.14), -5 + weight)), 0.8)

    @clip(B + name + "_hit", 6, like=tap_like, even=0.6)
    def _(i, dice):
        return tap(i, dice)

    @clip(B + name + "_break", 4, like=fall_like, end=0.12)
    def _(i, dice):
        return fall(i, dice)

    @clip(B + name + "_place", 4, like=put_like)
    def _(i, dice):
        return put(i, dice)


ROCKS = packed("rubberduck-breaking/bfh1_rock_falling_*")
ROCK_BREAKS = packed("rubberduck-breaking/bfh1_rock_breaking_*")
WOOD_BREAKS = packed("rubberduck-breaking/bfh1_wood_breaking_*")
STONE_STEPS = packed("fantozzi-steps/Fantozzi-Stone*")
SAND_STEPS = packed("fantozzi-steps/Fantozzi-Sand*")


# -- Stone: a pick's bite and ring, chips, a slab letting go --------------------------------


def pick(i, dice):
    """Metal into rock: the point's tick, the rock's knock, grit coming away."""
    bite = some(184383, i * 2 + 1, 0.2, dice)
    grit = some(554148, i * 3 + 2, 0.2, dice, 1.15)
    return layers((bite, 0), (lowpass(some(760567, 0, 0.12, dice, 0.85), 3000), -5), (highpass(grit, 900), -9, 0.012))


def rock_gives(i, dice):
    crack = some(ROCK_BREAKS, i, 0.5, dice)
    tumble = debris(ROCKS, i * 2, 0.9, dice)
    return drive(layers((crack, 0), (pick(i, dice), -4), (some(512243, i * 2, 0.4, dice), -3, 0.01), (tumble, -5, 0.06), (thump(45, 130, 0.16), -4)), 0.9)


family(
    "stone",
    step=lambda i, d: foot(STONE_STEPS, i, d),
    tap=pick,
    fall=rock_gives,
    put=lambda i, d: layers((some(669719, i, 0.3, d, 1.15), 0), (highpass(some(429402, 0, 0.12, d, 0.9), 700), -7), (some(554148, i * 2, 0.14, d), -11, 0.03)),
    tap_like=(-13, -6, -4, -6, -10),
    fall_like=(-7, -4, -5, -9, -14),
    put_like=(-8, -3, -6, -10, -16),
)


# -- Wood: an axe's chock, fibres tearing, the piece falling free ---------------------------


def chop(i, dice):
    axe = some(753925, i * 2, 0.26, dice)
    return layers((axe, 0), (some(536736, 0, 0.22, dice, 0.95), -5), (highpass(some(400653, i * 3, 0.12, dice), 1200), -11, 0.01))


def wood_gives(i, dice):
    split = whole(fs(177045), 0.0, 0.7) if i % 2 else some(WOOD_BREAKS, i, 0.6, dice)
    return drive(layers((split, 0), (chop(i, dice), -2), (some(164472, i, 0.4, dice, 0.85), -5, 0.02), (debris(478238, i * 2 + 1, 0.6, dice), -8, 0.12), (thump(60, 160, 0.13), -6)), 0.8)


family(
    "wood",
    step=lambda i, d: foot(521589, i, d) if i % 2 else foot(459970, i * 2, d),
    tap=chop,
    fall=wood_gives,
    put=lambda i, d: layers((some(174635, i, 0.24, d, 0.95), 0), (some(540770, i, 0.2, d, 0.85), -4), (highpass(some(478238, i * 3, 0.14, d), 500), -10, 0.02)),
    tap_like=(-11, -4, -4.5, -8, -13),
    fall_like=(-9, -4, -5, -8, -13),
    put_like=(-9, -3, -5.5, -11, -17),
)


# -- Earth: the spade's bite, clods dropping ------------------------------------------------


def spade(source, i, dice, bright=0.0):
    dig = some(source, i, 0.34, dice)
    return layers((dig, 0), (highpass(some(560957, 0, 0.18, dice), 1500), -12 + bright), (thump(65, 140, 0.07), -10))


family(
    "soil",
    step=lambda i, d: foot(688596 if i % 3 else 688594, i * 2 + 1, d),
    tap=lambda i, d: spade(384362, i * 2, d),
    fall=lambda i, d: layers((spade(384361, i * 2 + 1, d), 0), (debris(210867, i, 0.7, d), -4, 0.05), (some(353907, i * 3, 0.35, d), -5, 0.1), (thump(50, 120, 0.12), -6)),
    put=lambda i, d: layers((lowpass(some(384361, i * 3, 0.24, d, 0.85), 2600), 0), (thump(58, 135, 0.1), -4), (some(264469, i * 2, 0.16, d), -8, 0.015)),
    step_like=(-12, -4, -4.5, -9, -15),
    tap_like=(-10, -4, -5, -8, -14),
    fall_like=(-8, -4, -5, -8, -14),
    put_like=(-8, -3, -6, -11, -18),
)


def tear(i, dice, source=364697):
    return some(source, i, 0.24, dice)


family(
    "grass",
    step=lambda i, d: layers((foot(206030, i * 4 + 2, d), 0), (foot(521587, i, d), -7)),
    tap=lambda i, d: layers((tear(i, d), 0), (some(384362, i * 2 + 1, 0.2, d), -5)),
    fall=lambda i, d: layers((tear(i, d), 0), (tear(i + 3, d, 444005), -3, 0.05), (spade(384361, i * 2, d), -4, 0.02), (debris(210867, i, 0.5, d), -8, 0.1)),
    put=lambda i, d: layers((some(206030, i * 5, 0.24, d, 0.9), 0), (lowpass(some(384361, i * 3 + 1, 0.2, d, 0.9), 2200), -2), (thump(60, 130, 0.09), -7)),
    step_like=(-18, -7, -5, -5, -8),
    tap_like=(-15, -7, -5, -5, -8),
    fall_like=(-11, -6, -5, -6, -9),
    put_like=(-9, -4, -6, -8, -12),
)
family(
    "sand",
    step=lambda i, d: foot(244590, i * 4 + 1, d),
    tap=lambda i, d: some(651294, i * 2, 0.32, d),
    fall=lambda i, d: layers((some(651294, i * 3 + 1, 0.45, d), 0), (swell_to(whole(fs(326301), 0.6 + 0.3 * i, 0.6), 0.12, 0.55), -9, 0.08), (thump(55, 110, 0.1), -9)),
    put=lambda i, d: layers((some(515087, i, 0.28, d), 0), (some(SAND_STEPS, i, 0.24, d, 0.8), -2), (thump(60, 120, 0.08), -8)),
    step_like=(-16, -7, -5, -5, -8),
    tap_like=(-15, -8, -5, -4.5, -8),
    fall_like=(-11, -7, -5, -5, -8),
    put_like=(-10, -5, -5, -7, -11),
)
family(
    "gravel",
    step=lambda i, d: foot(98491 if i % 2 else 411206, i * 5 + 3, d, apart=0.25),
    tap=lambda i, d: some(703165, i * 3, 0.32, d),
    fall=lambda i, d: layers((some(703165, i * 5 + 1, 0.45, d), 0), (some(415303, i * 4, 0.4, d), -3, 0.05), (debris(ROCKS, i + 3, 0.7, d, 1.2), -7, 0.08), (thump(55, 120, 0.1), -8)),
    put=lambda i, d: layers((some(98491, i * 9, 0.3, d, 0.85, apart=0.25), 0), (some(415303, i * 5, 0.2, d, 0.9), -4), (thump(58, 130, 0.09), -6)),
    step_like=(-16, -8, -5, -4.5, -8),
    tap_like=(-15, -8, -5, -4.5, -8),
    fall_like=(-11, -7, -5, -5, -9),
    put_like=(-10, -5, -5, -7, -11),
)
family(
    "snow",
    step=lambda i, d: foot(261615, i * 5 + 1, d, apart=0.25, length=0.48),
    tap=lambda i, d: some(506875, i * 2, 0.32, d),
    fall=lambda i, d: layers((some(201888, i * 4, 0.45, d), 0), (some(613849, i, 0.35, d, 0.9), -3, 0.03), (some(167080, 0, 0.3, d), -5), (thump(50, 105, 0.1), -9)),
    put=lambda i, d: layers((some(613849, i + 3, 0.3, d, 0.88), 0), (some(167080, i, 0.24, d, 0.9), -4), (thump(55, 110, 0.09), -8)),
    step_like=(-16, -6, -4.5, -6, -11),
    tap_like=(-15, -6, -4.5, -6, -10),
    fall_like=(-10, -5, -4.5, -8, -13),
    put_like=(-10, -4, -5, -9, -14),
    seconds_=0.48,
)
family(
    "glass",
    step=lambda i, d: foot(272123, i * 4 + 1, d),
    tap=lambda i, d: layers((some(416288, i, 0.3, d, 1.0 + 0.04 * i), 0), (some(262958, 0, 0.12, d, 1.5), -4)),
    fall=lambda i, d: layers((debris([fs(n) for n in (221528, 233607, 212698, 276938)], i, 1.0, d), 0), (some(416288, i, 0.1, d), -8), (thump(80, 200, 0.06), -12)),
    put=lambda i, d: layers((decay(some(401620, 0, 0.4, d, 0.75), 0.03, 0.3), 0), (some(272123, i * 3, 0.18, d, 0.9), -3)),
    step_like=(-15, -6, -4, -6, -10),
    tap_like=(-22, -11, -6, -3, -6),
    fall_like=(-17, -10, -6, -4, -5),
    put_like=(-14, -6, -5, -5, -9),
)
family(
    "leaves",
    step=lambda i, d: foot(420390 if i % 2 else 274833, i * 3 + 2, d, apart=0.25),
    tap=lambda i, d: some(874461, i * 3 + 1, 0.28, d),
    fall=lambda i, d: layers((whole(fs(540278), 0.02, 0.7) if i % 2 else some(17125, i, 0.5, d), 0), (some(874461, i * 4, 0.4, d), -3, 0.03), (some(354103, i, 0.12, d), -10)),
    put=lambda i, d: layers((some(420390, i * 4, 0.3, d), 0), (some(874461, i * 5 + 2, 0.24, d), -3)),
    step_like=(-24, -11, -6, -4, -5),
    tap_like=(-24, -12, -6, -4, -5),
    fall_like=(-20, -10, -6, -4, -5),
    put_like=(-20, -9, -5, -4, -7),
    weight=-6,
)
family(
    "mud",
    step=lambda i, d: struck(foot(548384, i, d, length=0.48), 0.45, 0.05),
    tap=lambda i, d: some(560953, i, 0.3, d),
    fall=lambda i, d: layers((some(516643, i, 0.5, d), 0), (some(560953, i + 4, 0.35, d), -3, 0.05), (lowpass(some(384361, i, 0.3, d), 1500), -5)),
    put=lambda i, d: layers((some([445109, 445117], i, 0.3, d, 0.9), 0), (some(548384, i + 8, 0.25, d), -4), (thump(55, 120, 0.09), -7)),
    step_like=(-14, -6, -4, -7, -12),
    tap_like=(-14, -6, -4, -7, -12),
    fall_like=(-10, -5, -4.5, -8, -13),
    put_like=(-9, -4, -5, -9, -15),
    seconds_=0.48,
)
family(
    "moss",
    step=lambda i, d: layers((lowpass(foot(554592, i, d), 1800), 0), (foot(206030, i * 6 + 1, d, 0.8), -5)),
    tap=lambda i, d: layers((some(364697, i, 0.2, d, 0.75), 0), (lowpass(some(384362, i, 0.18, d), 1400), -4)),
    fall=lambda i, d: layers((some(364697, i + 2, 0.35, d, 0.7), 0), (some(444485, i * 3, 0.3, d, 0.8), -5, 0.04), (lowpass(some(384361, i, 0.3, d), 1300), -3)),
    put=lambda i, d: layers((lowpass(some(554592, i + 4, 0.24, d, 0.9), 1500), 0), (some(206030, i * 4, 0.2, d, 0.75), -5), (thump(60, 120, 0.08), -8)),
    step_like=(-13, -4, -4.5, -9, -15),
    tap_like=(-14, -5, -4, -8, -14),
    fall_like=(-11, -5, -4.5, -8, -13),
    put_like=(-10, -3, -6, -12, -18),
    weight=-3,
)


# -- Water ----------------------------------------------------------------------------------
# A step is a wade, a landing the fall into it, a tap a line's plop, a break water let go.


@clip(B + "water_step", 6, like=(-20, -7, -4, -5.5, -10))
def _(i, dice):
    return struck(foot(861369, i * 2, dice, length=0.55), 0.5, 0.05)


@clip(B + "water_run", 6, like=(-16, -6, -4, -6, -10))
def _(i, dice):
    return layers((foot(861369, i * 2 + 1, dice, 1.05, length=0.55), 0), (some(398032, i, 0.35, dice, 0.95), -6))


@clip(B + "water_land", 5, end=0.3, like=(-9, -5, -5, -7, -11))
def _(i, dice):
    # The slap, the gulp under it and the spray coming back down.
    dive = some([585744, 529794], i, 1.2, dice, 0.95, spread=12)
    return layers((dive, 0), (some([583348, 390005], i, 0.6, dice, 0.85), -4), (thump(45, 120, 0.18), -7))


@clip(B + "water_hit", 5)
def _(i, dice):
    return some([390005, 398032, 321490], i, 0.4, dice)


@clip(B + "water_break", 4, end=0.2)
def _(i, dice):
    return layers((some(583348, i, 0.6, dice), 0), (swell_to(whole(fs(162759), 1.0 + i, 0.8), 0.15, 0.7), -7))


@clip(B + "water_place", 4, end=0.2)
def _(i, dice):
    return layers((swell_to(whole(fs(378317), 0.6 + 0.5 * i, 0.9), 0.14, 0.75), 0), (some(390005, i, 0.4, dice), -3))


@clip("base/sounds/swim", 6, end=0.25, like=(-18, -6, -3.5, -7, -13))
def _(i, dice):
    stroke = some(530158, i * 4 + 1, 0.9, dice, 0.95, apart=0.4)
    return swell_to(lowpass(stroke, 6000), 0.16, 0.85)


@clip("base/sounds/water_out", 3, end=0.3, like=(-20, -7, -4, -5.5, -9))
def _(i, dice):
    # Up out of it: the surface breaking, and what runs off.
    drips = whole(fs(51432), 1.0 + 1.3 * i, 1.0)
    return layers((some(530158, i * 5 + 3, 0.6, dice, apart=0.4), 0), (swell_to(drips, 0.2, 0.95), -8, 0.1))


# -- Building materials ---------------------------------------------------------------------

M = "base/sounds/materials/"


def material(name, step, put, fall, step_like=STEP, put_like=(-10, -4, -5, -8, -13), fall_like=(-10, -5, -5, -7, -11)):
    clip(M + name + "_step", 5, like=step_like, even=0.4)(lambda i, d: step(i, d)[: seconds(0.42)])
    clip(M + name + "_place", 4, like=put_like)(put)
    clip(M + name + "_break", 4, like=fall_like, end=0.12)(fall)


material(
    "cobble",
    step=lambda i, d: layers((foot(STONE_STEPS, i + 5, d, 0.92), 0), (some(554148, i * 3 + 1, 0.12, d), -10, 0.02)),
    put=lambda i, d: layers((some(669719, i + 1, 0.3, d), 0), (some(ROCKS, i, 0.3, d, 1.1), -5, 0.02)),
    fall=lambda i, d: drive(layers((debris(ROCKS, i * 2 + 1, 1.0, d), 0), (some(ROCK_BREAKS, i, 0.4, d), -3), (pick(i, d), -6), (thump(48, 130, 0.14), -5)), 0.7),
)
material(
    "brick",
    step=lambda i, d: foot(521590, i, d),
    put=lambda i, d: layers((some(429402, 0, 0.3, d, 0.88 + 0.05 * i), 0), (some(669719, i + 2, 0.2, d, 1.3), -3), (highpass(some(530988, i, 0.24, d, 1.2), 600), -11)),
    fall=lambda i, d: drive(layers((debris([fs(567250), fs(567249), fs(567251)], i, 0.9, d, 1.1), 0), (some(429402, 0, 0.3, d, 1.05), -2), (some(ROCK_BREAKS, i + 1, 0.4, d, 1.15), -4), (thump(55, 140, 0.12), -6)), 0.7),
)
material(
    "timber",
    step=lambda i, d: layers((foot(459970, i * 3 + 1, d), 0), (some(502507, i * 2, 0.2, d), -15, 0.04)),
    put=lambda i, d: layers((some(540770, i, 0.26, d, 0.8), 0), (some(packed("rubberduck-metalwood/wood_hit_*")[4:], i, 0.24, d), -3), (thump(65, 150, 0.09), -7)),
    fall=lambda i, d: drive(layers((some(WOOD_BREAKS, i + 1, 0.7, d), 0), (some(249158, i, 0.5, d), -4), (debris(478238, i * 2, 0.7, d), -7, 0.12), (thump(55, 150, 0.13), -6)), 0.7),
    step_like=(-11, -3.5, -5, -10, -16),
)
STRAW = 420390
material(
    "thatch",
    step=lambda i, d: foot(444485, i * 4, d, 0.92),
    put=lambda i, d: layers((some(STRAW, i * 5 + 1, 0.4, d, 0.85), 0), (some(444485, i * 3 + 1, 0.3, d, 0.85), -4, 0.04)),
    fall=lambda i, d: layers((some(444005, i, 0.5, d), 0), (some(STRAW, i * 4 + 2, 0.5, d), -4, 0.06), (some(354103, i, 0.1, d), -10)),
    step_like=(-22, -10, -5, -4, -6),
    put_like=(-20, -9, -5, -4, -6),
    fall_like=(-20, -10, -5, -4, -5),
)
material(
    "shingle",
    step=lambda i, d: some(708905, i * 4, 0.24, d) if i % 2 else some(734610, i * 5 + 2, 0.24, d),
    put=lambda i, d: layers((some(708905, i * 3 + 1, 0.3, d, 0.9), 0), (some(566685, 0, 0.12, d, 1.1), -4, 0.05)),
    fall=lambda i, d: layers((debris(478238, i * 2, 0.8, d, 1.25), 0), (some(734610, i * 4, 0.4, d), -4, 0.05), (some(400653, i * 3, 0.2, d), -6)),
)
material(
    "wattle",
    step=lambda i, d: layers((some(354103, i, 0.2, d, 0.9), 0), (some(276473, i, 0.24, d), -8)),
    put=lambda i, d: layers((some(478238, i * 3 + 1, 0.3, d, 1.3), 0), (some(354103, i + 2, 0.2, d), -3, 0.03), (some(288942, i * 3, 0.3, d), -6)),
    fall=lambda i, d: layers((some(444007, i * 3, 0.5, d), 0), (some(354103, i, 0.3, d), -2, 0.04), (some(164472, i, 0.3, d), -4, 0.09)),
    step_like=(-17, -8, -5, -4, -7),
)
material(
    "daub",
    step=lambda i, d: lowpass(foot(264469, i * 4 + 2, d, 0.85), 4000),
    put=lambda i, d: layers((some([445109, 445118], i, 0.3, d, 0.85), 0), (some(548384, i + 5, 0.24, d, 0.9), -5), (thump(60, 125, 0.09), -6)),
    fall=lambda i, d: layers((debris(210867, i, 0.8, d), 0), (some(384361, i * 2, 0.4, d), -3), (some(ROCKS, i + 4, 0.4, d, 0.9), -9, 0.08)),
    step_like=(-10, -3.5, -5, -11, -18),
)
material(
    "hide",
    step=lambda i, d: layers((lowpass(some(97167, i * 4, 0.2, d, 0.85), 3500), 0), (thump(75, 130, 0.09), -5)),
    put=lambda i, d: layers((some(701647, i * 5, 0.3, d, 0.75), 0), (some(97167, i * 3 + 2, 0.24, d), -3, 0.05), (thump(70, 120, 0.1), -7)),
    fall=lambda i, d: layers((some([507756, 221680, 93346], i, 0.6, d, 0.8), 0), (some(701647, i * 4, 0.3, d, 0.8), -5, 0.12)),
    step_like=(-9, -3.5, -5, -11, -17),
)
material(
    "terracotta",
    step=lambda i, d: foot(272123, i * 5 + 3, d, 1.08),
    put=lambda i, d: layers((some(568757, 0, 0.3, d, 0.75 + 0.05 * i), 0), (some(528894, i, 0.2, d), -3)),
    fall=lambda i, d: layers((debris(399080, i, 0.9, d), 0), (some([148036, 338018], i, 0.6, d), -3, 0.02)),
    step_like=(-14, -6, -4, -6, -10),
    fall_like=(-14, -8, -5, -4.5, -7),
)


@clip(M + "rocker_place", 3, end=0.15)
def _(i, dice):
    # Set down, it rocks to rest: a creak and a tap each way, slower.
    creak = lambda k: some(276473, i * 2 + k, 0.35, dice)  # noqa: E731
    return layers((some(540770, i, 0.2, dice, 0.9), 0), (creak(0), -8, 0.12), (some(566685, 0, 0.1, dice), -7, 0.42), (creak(1), -11, 0.5), (some(566685, 0, 0.1, dice, 1.05), -11, 0.8))
