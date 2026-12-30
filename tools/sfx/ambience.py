"""The world around: beds that go on (eight-second segments, crossfaded by the game) and the
sounds that come and go over them.

Bed segments are the calmest stretches of long field recordings, found by measuring: nothing
in them may stick out, or it is heard coming round again."""

from kit import *
from kit import _read, _uses

A = "base/sounds/ambience/"
SEGMENT, OVERLAP = 8.0, 1.5
C = "base/sounds/creatures/"


def stretches(source, n, length, floor=0.0):
    """The starts of the `n` most even stretches of a recording, apart from one another: with
    the least between their loudest and usual quarter second."""
    sound = _read(source, True)
    step = seconds(0.25)
    level = db(np.sqrt((sound[: len(sound) // step * step].reshape(-1, step, 2) ** 2).mean(axis=(1, 2))) + 1e-7)
    width = int(length / 0.25)
    if len(level) < width:
        raise ValueError(f"{source}: shorter than {length} s")
    usual = np.median(level)
    marks = []
    for a in range(1, max(len(level) - width - 1, 2)):
        here = level[a : a + width]
        marks.append((np.percentile(here, 98) - np.median(here) + 0.5 * abs(np.median(here) - usual) + (100 if np.median(here) < usual - 12 else 0), a))
    chosen = []
    for apart in (1.0, 0.6, 0.3, 0.12, 0.0):
        for _, a in sorted(marks):
            if len(chosen) < n and all(abs(a - b) >= width * apart for b in chosen) and a not in chosen:
                chosen.append(a)
    return [a * 0.25 for a in sorted(chosen)[:n]]


def widened(sound):
    """A recording as good as mono made wide: each ear hears another moment of it."""
    left, right = sound[:, 0], sound[:, 1]
    alike = np.corrcoef(left, right)[0, 1] if left.std() > 1e-6 and right.std() > 1e-6 else 1.0
    if alike < 0.9:
        return sound
    half = len(left) // 2
    other = np.roll(left, half)
    seam = seconds(0.4)
    fade_ = np.linspace(0, 1, seam)
    other[half - seam : half] = other[half - seam : half] * (1 - fade_) + left[half * 2 - 1 - seam : half * 2 - 1][:seam] * fade_ * 0
    return np.stack([left * 0.94 + other * 0.34, left * 0.34 + other * 0.94], axis=1)


def bed(name, *layers_, rms=0.13, segments=3, like=None, quality=3):
    """A bed of layers, each `(source, decibels, how)`: `how` may set `low` and `high` (Hz kept),
    `speed` and `clean` (hiss taken down)."""

    @clip(A + name, segments, quality=quality)
    def make(i, dice):
        out = np.zeros((seconds(SEGMENT), 2))
        for source, level, how in layers_:
            path = fs(source)
            _uses(path)
            speed = how.get("speed", 1.0)
            need = SEGMENT * speed + 0.05
            start = stretches(path, segments, need)[i]
            part = _read(path, True)[seconds(start) :][: seconds(need)]
            part = pitched(part, speed)[: len(out)]
            if len(part) < len(out):
                part = np.concatenate([part, part[: len(out) - len(part)]])
            part = widened(part.copy())
            if "low" in how:
                part = highpass(part, how["low"])
            if "high" in how:
                part = lowpass(part, how["high"])
            out += part / max(np.sqrt((part**2).mean()), 1e-9) * gain(level)
        if like is not None:
            out = np.stack([balance(out[:, c], like, most=7) for c in range(2)], axis=1)
        out = highpass(out, 30)
        # What still sticks out is held down, not the whole held back by it.
        out *= rms / np.sqrt((out**2).mean())
        out = np.tanh(out / 0.62) * 0.62
        n = seconds(OVERLAP)
        ease = np.sin(np.pi / 2 * np.arange(n) / n)
        out[:n] *= ease[:, None]
        out[-n:] *= ease[::-1][:, None]
        return out

    BOOK[A + name][1]["raw"] = True
    return make


# -- Air ------------------------------------------------------------------------------------

bed("breeze", (176252, 0, dict(low=80, high=5000)), (97397, -7, dict(low=100, high=1800)), like=(-8, -3, -6, -14, -26))
bed("gale", (97397, 0, dict(low=45)), (156414, -4, dict(low=150)), rms=0.14, like=(-6, -4, -6, -12, -20))
bed("blizzard", (156414, 0, dict(low=120)), (69512, -3, dict(low=200, high=5000)), rms=0.14)
bed("rustle", (181801, 0, dict(low=300)), (457318, -8, dict(low=700)), like=(-30, -14, -6, -4, -6))
bed("draught", (331892, 0, dict(low=250, high=6000)), (69512, -5, dict(low=300, high=5000)))
bed("flue", (26190, 0, dict(low=50, high=1800, speed=0.9)))
bed("sandstorm", (438877, 0, dict(low=120)), (156414, -5, dict(low=900)), like=(-14, -7, -5, -5, -7))
bed("desert", (697217, 0, dict(low=70, high=7000)))

# -- Day and night --------------------------------------------------------------------------

bed("meadow", (529573, 0, dict(low=1500)), (240914, -9, dict(low=400, high=7000)))
bed("crickets", (522298, 0, dict(low=1200)))
bed("jungle", (333225, 0, dict(low=250)), rms=0.1)
bed("swamp", (412942, 0, dict(low=150)), (32654, -9, dict(low=250)), rms=0.1)
bed("birds_far", (231537, 0, dict(low=900, high=9000)), rms=0.08)
bed("cicadas", (272168, 0, dict(low=1500, high=11000)), rms=0.09)

# -- Water ----------------------------------------------------------------------------------

bed("seep", (382322, 0, dict(low=400)))
bed("surf", (531015, 0, dict(low=45)), (372181, -5, dict(low=300)), segments=4)
bed("sleet", (420596, 0, dict(low=400)))
bed("rain_thatch", (174874, 0, dict(low=120, high=5000)), (484724, -6, dict(low=150, high=4000)), like=(-16, -6, -4, -8, -16))
bed("rain_stone", (640652, 0, dict(low=120)), (640651, -7, dict(low=80, high=1200)), like=(-13, -6, -4, -7, -12))
bed("rain_glass", (394935, 0, dict(low=400)), (380651, -6, dict(low=300, high=9000)), like=(-26, -12, -5, -4, -7))
bed("underwater", (197751, 0, dict(low=35, high=900)), (504641, -4, dict(high=700)), rms=0.12)

# -- Under the ground -----------------------------------------------------------------------

bed("cave_dry", (421826, 0, dict(low=45, high=1500)), (352436, -8, dict(low=100, high=1200, speed=0.7)), rms=0.12)

# -- Fire -----------------------------------------------------------------------------------

bed("fire", (62487, 0, dict(low=70)), (350757, -7, dict(low=600)), like=(-10, -6, -5, -6, -8))
bed("embers", (459392, 0, dict(low=500)), rms=0.1)
bed("kiln", (173991, 0, dict(low=40, high=3500)), (26190, -8, dict(low=60, high=900)))
bed("smoulder", (563764, 0, dict(low=1200)), like=(-40, -20, -7, -4, -5))
bed("blaze", (846861, 0, dict(low=120)), (350757, -6, dict(low=700)), like=(-14, -8, -5, -5, -7))

# -- Life -----------------------------------------------------------------------------------

bed("murmur", (634880, 0, dict(low=110, high=8000)))
bed("bees", (353198, 0, dict(low=100, high=6000)), (243011, -5, dict(low=120)))


# -- What comes and goes --------------------------------------------------------------------


def calls(name, takes, sources, length, lead=0.02, low=60, high=16000, speed=1.0, clean=0.8, end=0.15, apart=0.5, like=None):
    """One-shots cut from recordings: each the next call found in the next of `sources`, up to
    `length` seconds of it, what is round it taken down."""

    @clip(A + name, takes, end=end, like=like)
    def _(i, dice):
        source = sources[i % len(sources)]
        turn = i // len(sources)
        path = fs(source)
        sound = _read(path)
        _uses(path)
        sound = bandpass(sound, low, high) if high < 15000 else highpass(sound, low)
        found = hits(sound, apart=apart, over=7.0, least=0.12)
        start = max(found[(turn * 2 + 1) % len(found)] - seconds(lead), 0)
        a, b = max(start - seconds(0.4), 0), min(start + seconds(length + 0.4), len(sound))
        cut = quietened(sound[a:b], strength=clean)[start - a :][: seconds(length)]
        # Ended in a lull if there is one near the end.
        level = envelope(cut, 0.03)
        half = len(cut) // 2
        cut = cut[: half + int(np.argmin(level[half:])) + seconds(0.03)]
        return fade(pitched(cut, speed * dice.uniform(0.97, 1.03)), 0.01, end)


calls("warbler", 6, [671058, 402381, 179505], 2.2, low=1500, high=11000)
calls("thrush", 5, [811988, 188370, 565058], 2.8, low=900, high=10000)
calls("whistler", 5, [418102, 607242, 427402], 1.6, low=2200, high=11000)
calls("dove", 5, [607224, 271038, 735366], 2.8, low=250, high=3000)
calls("tropical", 5, [549881, 423711, 507106], 2.0, low=700, high=9000)
calls("woodpecker", 4, [428146, 867542, 620236], 1.6, low=250, high=7000)
calls("owl", 5, [465697, 688869, 454842], 3.2, low=200, high=3500, apart=1.2)
calls("cricket", 5, [753271, 428679], 2.6, low=2500, high=12000)
calls("nightjar", 4, [86343, 245393], 3.0, low=900, high=8000)
calls("frog", 6, [536759, 354132, 251938, 278868, 532235, 361117], 1.6, low=150, high=7000)
calls("gull", 4, [166703, 510917, 353416], 2.4, low=600, high=9000)
calls("crow", 5, [75162, 56234, 328846], 2.2, low=350, high=8000)
calls("hawk", 3, [319619, 377759, 39338], 2.4, low=900, high=9000)
calls("wolves_far", 3, [158780, 398430, 378334], 5.5, low=200, high=2600, end=0.8, apart=2.0)
calls("ice", 5, [737896, 316603, 52143, 52144], 2.6, low=80, high=9000, end=0.5)
calls("tree_creak", 5, [95262], 1.8, low=90, high=6000)
calls("drip", 7, [395258, 395259, 177031, 234554], 1.0, low=250, high=9000, end=0.3)
calls("grit", 5, [569746, 569745, 569737, 569736], 1.4, low=250)
calls("lava_pop", 5, [411887, 456806, 352904], 0.8, low=60, high=2500, speed=0.75, like=(-7, -3, -6, -14, -24))
calls("snap", 7, [363092, 181563, 350757], 0.6, low=300, end=0.1, apart=0.2)
calls("simmer", 5, [456382, 364903], 1.3, low=150, high=6000)
calls("hammer", 4, [207782, 17012, 337813], 1.9, low=200, high=9000)
calls("saw", 3, [566037, 566040, 708202], 2.4, low=300, high=9000)
calls("hen", 5, [456803, 316920, 316921], 1.8, low=350, high=9000)
calls("well", 4, [491705, 448115], 2.8, low=100, high=8000)
calls("door_far", 4, [191814, 395653, 164524], 1.5, low=90, high=5000)
calls("dog_far", 5, [440865, 635877], 1.6, low=250, high=4000)
calls("bleat", 4, [362283, 171149, 171151], 1.4, low=300, high=7000)
calls("clatter", 5, [33986, 209009, 397597], 1.3, low=500)
calls("mill", 4, [263583, 195324], 3.0, low=60, high=6000, clean=0.3, end=0.6)
calls("chop_far", 4, [753925, 419928], 2.2, low=120, high=6000, apart=1.4)
calls("hull", 4, [145721, 588307, 55034], 2.2, low=90, high=6000)
calls("coins_far", 4, [443334, 17502], 1.2, low=900, high=12000)
calls("grunt", 5, [257858, 352698], 1.4, low=120, high=5000)
calls("scrape", 3, [398404, 481852], 1.6, low=300, high=7000)
calls("quern_far", 3, [578490, 578491], 2.6, low=70, high=4000)
calls("bats", 3, [445958], 0.5, low=2500)
calls("settle", 5, [363091, 362976, 363093], 1.2, low=150, high=9000)
calls("cooling", 6, [539514], 0.5, low=700, speed=0.9, end=0.1)


@clip(A + "herbs", 5, end=0.4)
def _(i, dice):
    # Dry leaves and stalks stirred by warm air: a whisper, no footstep's crunch in it.
    dry = swell_to(highpass(whole(fs(17125), i * 0.6, 1.9), 900), 0.5, 1.3)
    stir = swell_to(highpass(whole(fs(874461), i * 1.7, 1.9), 1500), 0.45, 1.3)
    return pitched(layers((stir, 0), (dry, -7, 0.05)), dice.uniform(0.95, 1.08))


@clip(A + "gust", 5, end=0.8, like=(-10, -4, -5, -11, -20))
def _(i, dice):
    wind = whole(fs([146932, 344887, 112296, 97397, 344887][i]), [1.0, 2.0, 5.0, 12.0, 11.0][i], 4.4)
    return swell_to(lowpass(wind, 5000), 1.5 + 0.3 * (i % 3), 3.8, 0.7)


@clip(A + "rumble", 3, end=1.0, like=(-2, -6, -18, -30, -40))
def _(i, dice):
    return swell_to(lowpass(whole(fs([203281, 385098, 203281][i]), [4.0, 20.0, 17.0][i], 5.6), 400), 1.8, 5.2, 0.6)


@clip(A + "sizzle", 4, end=0.2)
def _(i, dice):
    return whole(fs([155660, 237407, 237406, 155660][i]), 0.02 * i, 0.9) * np.linspace(1, 0.2, seconds(0.9))[: len(whole(fs([155660, 237407, 237406, 155660][i]), 0.02 * i, 0.9))]


@clip(A + "anvil", 5, end=0.4)
def _(i, dice):
    # A heavy blow, and a light one letting the hammer bounce.
    heavy, light = whole(fs(270588), 0, 1.3), whole(fs(270589), 0, 1.2)
    return layers((heavy, 0), (pitched(light, dice.uniform(1.0, 1.08)), -8, dice.uniform(0.3, 0.42)), *([(light, -5, 0.86)] if i % 2 else []))


@clip(A + "bell", 3, end=1.2)
def _(i, dice):
    return decay(whole(fs([131348, 94024, 668647][i]), 0.0, 5.0), 1.0, 5.5)


@clip(A + "bellows", 3, end=0.4, like=(-12, -4, -4, -9, -16))
def _(i, dice):
    breath = lambda k: swell_to(lowpass(whole(fs(378359), 0.6 + 1.7 * (i + k), 1.4), 3500), 0.5, 1.0)  # noqa: E731
    return layers((breath(0), 0), (breath(1), -3, 1.15))


@clip("base/sounds/work/hive", 3, end=0.4)
def _(i, dice):
    hum = swell_to(whole(fs(353198), 2.0 + 4 * i, 1.6), 0.5, 1.3)
    puff = swell_to(lowpass(whole(fs(378359), 0.6 + 1.7 * i, 0.6), 3000), 0.1, 0.35)
    return layers((hum, 0), (puff, -4), (puff, -5, 0.4))


@clip("base/sounds/work/skep_full", 3, end=0.5)
def _(i, dice):
    return swell_to(whole(fs(243011), 1.0 + 3 * i, 1.7), 0.6, 1.45)
