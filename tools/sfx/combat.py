"""Fight sounds: whooshes timed to the wind-up they fill, blows built of a transient, what
struck, what was struck and a weight under it, and the wind-ups that warn of them."""

from kit import *

C = "core/sounds/combat/"


# -- Air ---------------------------------------------------------------------------------
# A whoosh is loudest as the blow lands: each class's wind-up (combat.ron) in.

SWISH = ["artisticdude-swishes/swish-%d" % n for n in range(1, 14)]


def whoosh(sources, i, dice, at, length, speed=1.0, low=0, dark=16000):
    source = sources[i % len(sources)]
    sound = whole(fs(source) if isinstance(source, int) else pack(source))
    sound = pitched(sound, speed * dice.uniform(0.95, 1.05))
    if low:
        sound = highpass(sound, low)
    return swell_to(lowpass(sound, dark), at * dice.uniform(0.95, 1.05), length)


SWORD = [59992, 60013, 59999, 60009, 60004, 60007]
HEAVY = [475134, 451128, 367182, 475135]


@clip(C + "swing_sword", 6, like=AIR, timed=True)
def _(i, dice):
    edge = whoosh([60009, 59999, 60007], i, dice, 0.095, 0.24, 1.5, low=1800)
    return layers((whoosh(SWORD, i, dice, 0.1, 0.3, 1.0, low=140), 0), (edge, -11))


@clip(C + "swing_sword_overhead", 3, like=(-12, -3, -5, -10, -17), timed=True)
def _(i, dice):
    return layers((whoosh(SWORD[2:], i, dice, 0.12, 0.36, 0.84, low=110), 0), (whoosh(HEAVY, i, dice, 0.12, 0.36, 1.1, low=90), -5))


@clip(C + "swing_dagger", 5, like=(-30, -9, -3.5, -5, -12), timed=True)
def _(i, dice):
    return whoosh([60013, 60026, 60009, 59999, 60007], i, dice, 0.055, 0.16, 1.55, low=500)


@clip(C + "swing_spear", 5, like=AIR, timed=True)
def _(i, dice):
    return layers((whoosh([60026, 60007, 60013, 60004, 59992], i, dice, 0.11, 0.26, 1.2, low=300), 0), (whoosh([451128], i, dice, 0.1, 0.22, 1.7, low=300), -8))


@clip(C + "swing_axe", 5, like=(-12, -3, -5, -11, -18), timed=True)
def _(i, dice):
    return layers((whoosh(HEAVY, i, dice, 0.15, 0.4, 1.12, low=90), 0), (whoosh(SWORD, i, dice, 0.145, 0.32, 0.8, low=200), -4))


@clip(C + "swing_mace", 5, like=(-9, -2.5, -6, -12, -20), timed=True)
def _(i, dice):
    return layers((whoosh(HEAVY, i, dice, 0.18, 0.48, 0.85, low=60), 0), (whoosh(HEAVY, i + 1, dice, 0.17, 0.4, 1.1, low=150), -6))


@clip(C + "swing_fist", 5, like=AIR, timed=True)
def _(i, dice):
    cloth = hit(fs(701647), i * 3, 0.16)
    return layers((whoosh([60026, 60007, 60013], i, dice, 0.075, 0.18, 0.95, low=160, dark=5000), 0), (highpass(cloth, 300), -7))


@clip(C + "whiff", 5, like=(-25, -6, -3.5, -7, -14), timed=True)
def _(i, dice):
    return whoosh(SWORD, i + 2, dice, 0.09, 0.26, 1.18, low=380)


@clip(C + "miss", 5, like=AIR, timed=True)
def _(i, dice):
    return whoosh([475134, 60026, 735900, 60013, 59992], i, dice, 0.07, 0.26, 1.05, low=170, dark=7000)


@clip(C + "dodge", 4, like=AIR, timed=True)
def _(i, dice):
    cloth = whole(fs([334219, 320144, 320142, 334218][i]), 0.0, 0.4)
    scuff = hit(fs(384082), i * 4 + 2, 0.22)
    return layers((whoosh([475135, 451128, 475134, 735907], i, dice, 0.09, 0.32, 1.0, low=100, dark=4500), 0), (highpass(cloth, 250), -4), (highpass(scuff, 400), -7))


@clip(C + "guard", 4)
def _(i, dice):
    leather = hit(fs(97167), i * 4 + 1, 0.2)
    buckle = hit(pack(f"kenney-rpg/beltHandle{1 + i % 2}"), 0, 0.12)
    return layers((leather, 0), (hit(pack(f"kenney-rpg/cloth{i + 1}"), 0, 0.2), -4), (highpass(buckle, 1500), -13, 0.02))


# -- Blows -------------------------------------------------------------------------------

BOXING = [348241, 348244, 348243, 348242]
CELERY = 574752


def crack(i, dice, speed=1.0, length=0.09):
    """Something small giving way: the instant of contact."""
    return pitched(highpass(hit(fs(CELERY), i * 2, length), 900), speed * dice.uniform(0.92, 1.08))


def body(i, dice, speed=1.0, length=0.3):
    return pitched(hit(fs(BOXING[i % 4]), 0, length + 0.1), speed * dice.uniform(0.95, 1.05))[: seconds(length)]


@clip(C + "hit", 5, like=BLOW)
def _(i, dice):
    slap = hit(fs(395347), 0, 0.16)
    out = layers((body(i, dice, 1.05), 0), (pitched(slap, dice.uniform(0.75, 0.95)), -9), (thump(55, 165, 0.12), -5))
    return drive(out, 0.8)


@clip(C + "hit_slash", 6, like=BLOW)
def _(i, dice):
    slices = [395372, 395373, 395365, 35213]
    blade = whole(fs(slices[i % 4]))
    top = int(envelope(blade, 0.005).argmax())
    blade = fade(blade[max(top - seconds(0.012), 0) :][: seconds(0.24)], 0.002, 0.12)
    meat = hit(fs(607909), i * 3 + 2, 0.18)
    out = layers((highpass(pitched(blade, dice.uniform(0.95, 1.12)), 900), -3), (body(i, dice, 1.12, 0.24), 0), (meat, -8, 0.012), (thump(60, 185, 0.11), -5))
    return drive(out, 1.0)


@clip(C + "hit_stab", 5, like=SHARP)
def _(i, dice):
    puncture = hit(fs(607909), i * 4 + 1, 0.14)
    out = layers((crack(i, dice, 1.15, 0.05), -4), (pitched(puncture, 1.12), -2, 0.004), (body(i + 1, dice, 1.35, 0.16), 0), (thump(85, 240, 0.07), -7))
    return drive(out, 0.9)


@clip(C + "hit_crush", 6, like=HEAVY_BLOW)
def _(i, dice):
    fall = hit(fs(504626), 0, 0.3)
    bones = hit(fs(574751), i * 5 + 1, 0.2)
    out = layers((body(i, dice, 0.82, 0.36), 0), (lowpass(fall, 1800), -5), (bones, -8, 0.008), (crack(i + 1, dice, 0.8, 0.12), -9), (thump(40, 130, 0.22), -1))
    return drive(out, 1.4)


@clip(C + "hit_ranged", 5, like=BLOW)
def _(i, dice):
    point = whole(fs([205938, 521552, 161098][i % 3]))
    top = int(envelope(point, 0.004).argmax())
    point = fade(point[max(top - seconds(0.006), 0) :][: seconds(0.2)], 0.001, 0.1)
    out = layers((highpass(pitched(point, dice.uniform(0.9, 1.1)), 250), -2), (body(i, dice, 1.25, 0.2), 0), (thump(75, 200, 0.08), -7))
    return drive(out, 0.7)


@clip(C + "hit_magic", 4, like=(-8, -5, -4, -8, -13))
def _(i, dice):
    ring = pitched(whole(fs([178178, 170237][i % 2]), 0, 0.9), dice.choice([0.5, 0.56, 0.63, 0.67]))
    breath = pitched(whole(fs(856169), 0.1, 0.7), 1.3)
    out = layers((body(i, dice, 0.9, 0.24), -2), (decay(ring, 0.05, 0.7), -5), (swell_to(breath, 0.05, 0.5), -7), (thump(55, 260, 0.2), -5))
    return room(out, 0.25, 0.4, 6000)


# What was struck, over the blow.


@clip(C + "on_flesh", 5)
def _(i, dice):
    wet = hit(fs(607909), i * 5 + 3, 0.16) if i % 2 else pitched(whole(fs(528834), 0.0, 0.25), dice.uniform(0.95, 1.2))
    return layers((lowpass(wet, 5000), 0), (body(i + 2, dice, 1.0, 0.14), -5))


@clip(C + "on_hide", 5)
def _(i, dice):
    pelt = hit(fs(734629), i * 2 + 1, 0.22)
    leather = hit(fs(97167), i * 5 + 3, 0.16)
    return layers((lowpass(pelt, 2600), 0), (leather, -6, 0.004), (body(i, dice, 0.95, 0.2), -4))


@clip(C + "on_shell", 5)
def _(i, dice):
    shell = hit(fs(693517), i * 2, 0.2)
    tile = hit(fs(734610), i * 4 + 1, 0.16)
    return layers((pitched(highpass(shell, 220), dice.uniform(1.1, 1.35)), 0), (highpass(tile, 1200), -9, 0.006))


@clip(C + "on_wood", 5)
def _(i, dice):
    knock = hit(fs(268500), i, 0.16)
    splint = hit(fs(400653), i * 4, 0.16)
    return layers((pitched(knock, dice.uniform(0.85, 1.05)), 0), (splint, -5, 0.006))


@clip(C + "on_plant", 5)
def _(i, dice):
    stalk = hit(fs(116595), i * 2, 0.2)
    leaves = hit(fs(444485), i * 4 + 1, 0.22)
    return layers((pitched(stalk, dice.uniform(0.75, 0.9)), 0), (highpass(leaves, 800), -7, 0.01), (hit(fs(607909), i * 2, 0.14), -6))


@clip(C + "on_stone", 5)
def _(i, dice):
    rock = struck(hit(fs(554148), i * 3 + 1, 0.4), 0.28, 0.01)
    return layers((rock, 0), (hit(fs(233630), 0, 0.08), -9))


@clip(C + "on_spirit", 4)
def _(i, dice):
    glass = pitched(whole(fs([170237, 178178][i % 2]), 0, 1.0), dice.choice([0.75, 0.84, 0.94, 1.12]))
    air = whole(fs([152721, 338344][i % 2]), 0.15, 0.7)
    return layers((decay(glass, 0.02, 0.8), -3), (swell_to(air, 0.06, 0.55), 0))


@clip(C + "on_slime", 5)
def _(i, dice):
    return struck(pitched(whole(pack(f"rubberduck-water/slime_{i * 2 + 1:02}")), dice.uniform(0.85, 1.05)), 0.3, 0.02)


@clip(C + "on_bone", 5, like=SHARP)
def _(i, dice):
    return layers((hit(fs(574752), i * 2 + 1, 0.2), 0), (pitched(hit(fs(693517), i, 0.12), 1.6), -8))


# The accents.


@clip(C + "beat", 3, loud=0.2)
def _(i, dice):
    # The rhythm heard: small, struck and clear, a fifth over itself, gone at once.
    ting = whole(fs(170237), 0, 0.5)
    a, b = decay(pitched(ting, 0.78), 0.0, 0.28), decay(pitched(ting, 1.17), 0.0, 0.18)
    return layers((highpass(a, 700), 0), (highpass(b, 900), -5, 0.0), (crack(i, dice, 1.4, 0.03), -10))


@clip(C + "flourish", 4, end=0.2, like=HEAVY_BLOW)
def _(i, dice):
    clang = whole(fs(439538), 0, 1.1)
    boom = whole(fs(879272), 0, 0.5)
    out = layers((body(i, dice, 0.75, 0.4), 0), (boom, -1), (hit(fs(574751), i * 6 + 2, 0.24), -6, 0.01), (decay(highpass(pitched(clang, dice.uniform(0.7, 0.78)), 900), 0.03, 0.9), -9), (thump(36, 115, 0.32), 0))
    return room(drive(out, 1.5), 0.18, 0.35)


@clip(C + "counter", 4, end=0.2, like=BLOW)
def _(i, dice):
    clash = whole(fs([175949, 326867, 334169, 471095][i]))
    top = int(envelope(clash, 0.004).argmax())
    clash = clash[max(top - seconds(0.004), 0) :][: seconds(0.9)]
    ring = decay(pitched(whole(fs(170237), 0, 1.2), 0.63), 0.03, 0.8)
    out = layers((decay(highpass(clash, 350), 0.06, 0.9), 0), (ring, -9), (body(i, dice, 0.95, 0.26), 0), (crack(i, dice, 0.95), -8), (thump(46, 150, 0.18), -3))
    return drive(out, 1.0)


@clip(C + "unaware", 4, end=0.2, like=HEAVY_BLOW)
def _(i, dice):
    # One caught unaware: no clash, all of the blow's weight let in, and a low ring under it.
    bowl = decay(pitched(whole(fs(271370), 0.02, 0.9), 0.5), 0.05, 0.6)
    return drive(layers((body(i, dice, 0.8, 0.34), 0), (crack(i, dice, 0.85), -9), (bowl, -9, 0.01), (thump(40, 125, 0.26), 0)), 1.3)


@clip(C + "kill", 5, end=0.25, like=HEAVY_BLOW)
def _(i, dice):
    boom = whole(fs(879261), 0, 0.8)
    bones = hit(fs(574751), i * 7 + 3, 0.3)
    breath = swell_to(lowpass(whole(fs(146769), 0.1, 1.2), 2200), 0.16, 0.7)
    out = layers((boom, 0), (body(i, dice, 0.7, 0.4), -1), (bones, -7, 0.015), (hit(fs(607909), i * 6 + 4, 0.25), -8, 0.02), (breath, -13, 0.05), (thump(32, 100, 0.4), 0))
    return room(drive(out, 1.2), 0.16, 0.4)


@clip(C + "bleed", 3)
def _(i, dice):
    return pitched(whole(fs([166325, 166318, 166320][i])), 0.8)


# -- The player struck -------------------------------------------------------------------


@clip(C + "hurt", 5, like=HEAVY_BLOW)
def _(i, dice):
    cloth = hit(pack(f"kenney-rpg/cloth{1 + i % 4}"), 0, 0.2)
    out = layers((lowpass(body(i, dice, 0.86, 0.32), 2600), 0), (lowpass(hit(fs(504626), 0, 0.3), 900), -4), (cloth, -11, 0.01), (thump(42, 125, 0.22), -1))
    return drive(out, 1.2)


@clip(C + "blocked", 5, like=BLOW)
def _(i, dice):
    board = hit(fs(268500), i + 1, 0.18)
    wood = pack(f"rubberduck-metalwood/wood_hit_{i + 1:02}")
    out = layers((pitched(board, dice.uniform(0.8, 0.92)), 0), (hit(wood, 0, 0.2), -2), (hit(fs(97167), i * 3, 0.14), -8, 0.012), (thump(70, 170, 0.1), -4))
    return drive(out, 0.9)


@clip(C + "perfect", 4, end=0.4, like=(-12, -7, -5, -4.5, -8), even=0.5)
def _(i, dice):
    # The blow turned: steel's bite, and a clear note that rings on after it, the reward.
    bite = whole(fs([439538, 471095, 175949, 326867][i]))
    top = int(envelope(bite, 0.004).argmax())
    bite = decay(highpass(bite[max(top - seconds(0.004), 0) :][: seconds(1.1)], 450), 0.12, 1.2)
    note = decay(pitched(whole(fs(452379), 0.05, 1.4), dice.choice([0.94, 1.0, 1.06])), 0.6, 2.4)
    under = decay(pitched(whole(fs(170237), 0, 1.4), 0.5), 0.5, 2.0)
    return room(layers((bite, 0), (highpass(note, 1200), -3), (under, -5), (hit(fs(268500), 2, 0.12), -6), (thump(60, 180, 0.12), -8)), 0.12, 0.45, 7000)


@clip(C + "stagger", 4, end=0.2, like=HEAVY_BLOW)
def _(i, dice):
    # Weight rocked back on its feet, and a dull ring wavering in its head.
    bowl = whole(fs(271370), 0.02, 0.9)
    ring = decay(pitched(bowl, 0.62), 0.05, 0.9)
    ring = ring[: seconds(0.8)]
    wavering = ring * (1 + 0.45 * np.sin(2 * np.pi * 6.5 * np.arange(len(ring)) / RATE))
    fall = struck(hit(fs([325270, 346694, 346692, 346693][i]), 0, 0.5), 0.3, 0.02)
    return layers((fall, 0), (hit(fs(384361), i * 3, 0.24), -6, 0.05), (wavering, -9, 0.03), (thump(48, 130, 0.18), -4))


# -- Bows, slings and what they loose ----------------------------------------------------


@clip(C + "draw_bow", 4, timed=True)
def _(i, dice):
    # Wood and string taking the strain, tighter to the end of the draw.
    creak = whole(fs(490556), [0.15, 0.6, 1.0, 1.4][i], 0.46)
    leather = whole(fs(676988), 0.05, 0.42)
    out = layers((creak, 0), (pitched(leather, 1.3), -9), (highpass(hit(pack(f"kenney-rpg/cloth{i + 1}"), 0, 0.12), 500), -10))
    return fade(out * np.linspace(0.5, 1.0, len(out)) ** 1.2, 0.01, 0.05)


@clip(C + "loose_bow", 5)
def _(i, dice):
    twang = hit(fs(542517), 0, 0.5) if i % 2 else hit(fs(534940), 0, 0.4)
    fly = swell_to(whole(fs([394180, 394181][i % 2])), 0.05, 0.24)
    out = layers((decay(pitched(twang, dice.uniform(0.94, 1.08)), 0.05, 0.35), 0), (highpass(fly, 900), -6, 0.012), (thump(110, 230, 0.07), -7))
    return out


@clip(C + "draw_sling", 4, timed=True, like=AIR)
def _(i, dice):
    # Round once and again, quicker.
    turns = [whoosh([735907, 389771], i, dice, 0.07, 0.16, 1.2 + 0.25 * k, low=250) for k in range(2)]
    return layers((turns[0], -5), (turns[1], 0, 0.13))


@clip(C + "loose_sling", 4)
def _(i, dice):
    snap = hit(fs(182577), i, 0.12)
    return layers((highpass(snap, 500), -3), (whoosh([394186, 60013], i, dice, 0.04, 0.2, 1.1, low=600), 0))


@clip(C + "shot_thud", 4, like=BLOW)
def _(i, dice):
    return layers((body(i, dice, 1.3, 0.16), 0), (hit(fs(554148), i * 3, 0.05), -12), (thump(80, 210, 0.07), -6))


@clip(C + "shot_clatter", 5, like=SHARP)
def _(i, dice):
    first = hit(fs(554148), i * 4 + 2, 0.1)
    skip = [pitched(first, 1.3 + 0.2 * k) for k in range(3)]
    return layers((first, 0), (skip[0], -7, dice.uniform(0.09, 0.12)), (skip[1], -12, dice.uniform(0.17, 0.2)), (skip[2], -17, dice.uniform(0.23, 0.26)), (hit(fs(384361), i, 0.12), -10))


@clip(C + "shot_thock", 4, like=BLOW)
def _(i, dice):
    return layers((pitched(whole(fs(521552)), dice.uniform(0.95, 1.1)), 0), (body(i, dice, 1.4, 0.14), -2))


@clip(C + "shot_stick", 4, like=SHARP)
def _(i, dice):
    thunk = struck(hit(fs(534956), 0, 0.5) if i % 2 else whole(fs(205938)), 0.4, 0.012)
    # The shaft quivering where it stands.
    t = np.arange(seconds(0.28)) / RATE
    quiver = np.sin(2 * np.pi * 172 * t) * (0.5 + 0.5 * np.sin(2 * np.pi * 31 * t)) * np.exp(-t / 0.07)
    return layers((pitched(thunk, dice.uniform(0.92, 1.06)), 0), (quiver, -12, 0.01))


# -- Wind-ups ----------------------------------------------------------------------------
# Each swells to its loudest `peak` seconds in (combat_fx.ron's `tells`), as the blow lands.


def told(at, *parts, snap=None, snap_db=0.0):
    """Layers swelling to `at` seconds, and a snap there."""
    gathered = layers(*parts)
    rise = seconds(at)
    shape = np.ones(len(gathered))
    shape[:rise] = 0.25 + 0.55 * (np.arange(min(rise, len(gathered))) / rise) ** 1.6
    shape[rise:] = 0.8 * 10 ** (-3 * np.arange(max(len(gathered) - rise, 0)) / RATE / 0.35)
    gathered = norm(gathered * shape)
    if snap is None:
        return gathered
    # Whatever gathers, the blow is the loudest of it.
    under = -2.0
    while under > -20:
        out = layers((gathered, under), (snap, snap_db + 1, at))
        before = loudest(np.concatenate([out[: max(rise - seconds(0.03), 1)], out[rise + seconds(0.09) :]]))
        if before < 0.8 * loudest(out[rise : rise + seconds(0.08)]):
            break
        under -= 1.0
    return out


def voice(path, start=0.0, length=None, speed=1.0):
    return pitched(whole(ours("base/sounds/creatures/" + path), start, length), speed)


@clip(C + "tell_snarl", 3, end=0.1, timed=True)
def _(i, dice):
    return told(0.44, (voice(f"wolf/attack_{i + 1}", 0, 0.75), 0), snap=layers((hit(fs(574752), i * 3, 0.07), 0), (body(i, dice, 1.4, 0.1), -4)), snap_db=-2)


@clip(C + "tell_hiss", 3, end=0.1, timed=True)
def _(i, dice):
    return told(0.3, (voice(f"badger/attack_{1 + i % 2}", 0, 0.5), 0), snap=body(i, dice, 1.5, 0.1), snap_db=-4)


@clip(C + "tell_yip", 3, end=0.1, timed=True)
def _(i, dice):
    return told(0.3, (swell_to(voice(f"fox/alert_{i + 1}", 0, 0.8), 0.27, 0.42), 0), snap=layers((hit(fs(574752), i * 2, 0.07), 0), (body(i, dice, 1.6, 0.1), -2)), snap_db=-4)


@clip(C + "tell_bellow", 3, end=0.15, timed=True)
def _(i, dice):
    return told(0.6, (voice(f"cattle/alert_{1 + i % 2}", 0, 0.9, 0.85), 0), (hit(fs(564628), i * 2, 0.4), -10), snap=layers((body(i, dice, 0.8, 0.2), 0), (thump(45, 120, 0.2), -2)), snap_db=-2)


@clip(C + "tell_roar", 3, end=0.15, timed=True)
def _(i, dice):
    return told(0.6, (voice(f"bear/attack_{i + 1}", 0, 0.9), 0), snap=layers((body(i, dice, 0.85, 0.2), 0), (thump(45, 130, 0.18), -2)), snap_db=-2)


@clip(C + "tell_growl", 3, end=0.1, timed=True)
def _(i, dice):
    return told(0.3, (voice(f"wolf/alert_{i + 1}", 0.0, 0.5, 1.1), 0), snap=layers((hit(fs(574752), i * 4, 0.06), 0), (whoosh(SWORD, i, dice, 0.03, 0.1, 1.2, low=300), -3)), snap_db=-3)


@clip(C + "tell_draw", 3, timed=True)
def _(i, dice):
    return told(0.3, (whole(fs(490556), 0.3 * i, 0.4), 0), snap=hit(fs(542517), 0, 0.12), snap_db=-3)


@clip(C + "tell_hum", 3, end=0.15, timed=True)
def _(i, dice):
    bowl = pitched(whole(fs(76888), 0.3, 0.7), [1.0, 1.12, 0.94][i])
    return told(0.3, (bowl, 0), (whole(fs(338344), 0.4, 0.5), -6), snap=decay(pitched(whole(fs(170237), 0, 0.3), 0.6), 0, 0.25), snap_db=-5)


@clip(C + "tell_lash", 3, end=0.12, timed=True)
def _(i, dice):
    # A great root drawn back, and the crack of it.
    creak = whole(fs(326460), [0.1, 0.9, 1.7][i], 0.6)
    crackle = hit(fs(400653), i * 5, 0.4)
    return told(0.4, (pitched(creak, 0.7), 0), (crackle, -8), snap=layers((hit(fs(182577), i, 0.2), 0), (whoosh(HEAVY, i, dice, 0.03, 0.2, 1.3), -3), (thump(60, 180, 0.1), -6)), snap_db=0)


@clip(C + "tell_thrash", 3, end=0.12, timed=True)
def _(i, dice):
    creak = whole(fs(502507), [0.2, 1.4, 2.8][i], 0.42)
    return told(0.28, (pitched(creak, 0.75), 0), (hit(fs(400653), i * 4 + 2, 0.3), -8), snap=layers((hit(fs(182577), i + 1, 0.18), 0), (whoosh(HEAVY, i + 1, dice, 0.03, 0.18, 1.5), -3)), snap_db=0)


@clip(C + "tell_grasp", 3, end=0.2, timed=True)
def _(i, dice):
    quake = lowpass(whole(fs(222521), [0.2, 2.6, 5.2][i], 1.0), 500)
    soil = hit(fs(384361), i * 3 + 1, 0.6)
    return told(0.68, (quake, 0), (soil, -7, 0.1), (pitched(whole(fs(326460), 0.5 + i * 0.5, 0.6), 0.55), -8), snap=layers((body(i, dice, 0.65, 0.3), 0), (thump(34, 95, 0.3), 0), (hit(fs(109360), 0, 0.3), -8)), snap_db=1)


@clip(C + "tell_volley", 3, end=0.12, timed=True)
def _(i, dice):
    pods = whole(fs(171935), 0.3 + 0.9 * i, 0.6)
    return told(0.5, (pods, 0), (whole(fs(204658), 0.2 + 0.5 * i, 0.5), -5), snap=layers((hit(fs(116595), i * 2, 0.1), 0), (whoosh(SWORD, i, dice, 0.02, 0.16, 1.4), -4)), snap_db=0)


@clip(C + "tell_gore", 3, end=0.12, timed=True)
def _(i, dice):
    snort = whole(fs([233181, 233183, 233182][i]), 0, 0.45)
    return told(0.36, (pitched(snort, 0.85), 0), (hit(fs(384361), i * 2, 0.3), -9, 0.1), snap=layers((body(i, dice, 0.85, 0.2), 0), (thump(50, 140, 0.14), -2)), snap_db=-1)


@clip(C + "tell_charge", 3, end=0.15, timed=True)
def _(i, dice):
    paws = [hit(fs(384361), i * 3 + k, 0.24) for k in range(2)]
    snort = pitched(whole(fs([233183, 233181, 233182][i]), 0, 0.6), 0.72)
    return told(0.66, (paws[0], -3), (paws[1], -2, 0.24), (snort, 0, 0.18), snap=layers((body(i, dice, 0.7, 0.26), 0), (thump(38, 110, 0.24), 0)), snap_db=1)


# The leaders of packs, nests and the dead.


@clip(C + "tell_spring", 3, end=0.15, timed=True)
def _(i, dice):
    # A great wolf gathering itself: a growl from the chest, the ground torn, the rush of it.
    growl = voice(f"wolf/attack_{i + 1}", 0, 1.0, 0.72)
    paws = hit(fs(384361), i * 3 + 1, 0.3)
    return told(0.6, (growl, 0), (paws, -7, 0.32), snap=layers((body(i, dice, 0.8, 0.22), 0), (whoosh(HEAVY, i, dice, 0.03, 0.22, 1.2), -3), (thump(45, 130, 0.18), -2)), snap_db=0)


@clip(C + "tell_heave", 3, end=0.2, timed=True)
def _(i, dice):
    # The dead man's stroke from overhead: a groan, iron dragged up, and the weight coming down.
    groan = voice(f"zombie/attack_{1 + i % 2}", 0, 1.0, [0.7, 0.7, 0.62][i])
    drag = highpass(whole(fs(321488), 0.2 + 0.4 * i, 0.6), 300)
    return told(0.66, (groan, 0), (drag, -8, 0.05), snap=layers((body(i, dice, 0.65, 0.3), 0), (whoosh(HEAVY, i, dice, 0.03, 0.3, 0.9), -3), (thump(36, 100, 0.28), 0)), snap_db=1)


@clip(C + "tell_moan", 3, end=0.12, timed=True)
def _(i, dice):
    return told(0.3, (voice(f"zombie/alert_{1 + i % 2}", 0, 0.6, [0.8, 0.8, 0.7][i]), 0), snap=layers((whoosh(HEAVY, i + 1, dice, 0.03, 0.16, 1.3), 0), (body(i, dice, 1.0, 0.16), -3)), snap_db=0)


@clip(C + "tell_rear", 3, end=0.15, timed=True)
def _(i, dice):
    # A crawler as big as a cart rearing up: plates creaking over one another, and the slam.
    plates = pitched(hit(fs(693517), i * 2 + 1, 0.5), 0.8)
    chitter = voice(f"insect/alert_{i + 1}", 0, 0.8, 0.6)
    return told(0.6, (chitter, 0), (plates, -5, 0.1), (hit(fs(400653), i * 3 + 1, 0.4), -9, 0.25), snap=layers((body(i, dice, 0.72, 0.28), 0), (hit(fs(693517), i, 0.14), -6), (thump(38, 110, 0.24), -1)), snap_db=1)


@clip(C + "tell_nip", 3, end=0.1, timed=True)
def _(i, dice):
    return told(0.3, (voice(f"insect/attack_{1 + i % 2}", 0, 0.5, [0.8, 0.8, 0.7][i]), 0), snap=layers((hit(fs(574752), i * 3 + 1, 0.08), 0), (body(i, dice, 1.4, 0.1), -3)), snap_db=-1)


@clip(C + "tell_spit", 3, end=0.12, timed=True)
def _(i, dice):
    throat = pitched(whole(pack(f"rubberduck-creature/burble_{1 + i % 2:02}"), 0, 0.8), [0.8, 0.9, 0.7][i])
    spit = pitched(whole(pack(f"rubberduck-creature/spit_{i + 1:02}"), 0, 0.4), 0.8)
    top = int(envelope(spit, 0.01).argmax())
    return told(0.45, (throat, 0), snap=layers((fade(spit[max(top - seconds(0.01), 0) :][: seconds(0.25)], 0.001, 0.1), 0), (whoosh([60026, 60013, 59992], i, dice, 0.02, 0.18, 0.8), -5)), snap_db=0)
