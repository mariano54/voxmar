"""The bench the recipes work at: recordings by where they come from, the good hits found in
them, layers put together, and a clip finished and written.

A recipe is a function of a take's number and a dice of its own, so the same recipe always
makes the same clip; what it used is noted for the credits (`used`)."""

import functools
import json
import subprocess
from pathlib import Path

import numpy as np

from dsp import RATE, balance, bandpass, centroid, db, decay, drive, envelope, fade, gain, highpass, hits, level_to, load, loudest, lowpass, pitched, quietened, room, save, seconds
from find import CACHE, MOST_BYTES, get

ROOT = Path(__file__).resolve().parents[2]
SOURCES = json.loads((Path(__file__).parent / "sources.json").read_text()) if (Path(__file__).parent / "sources.json").exists() else {"freesound": {}, "packs": {}}
CONTENT = ROOT / "assets/content"
# Loudness every clip is made at (RMS of its loudest 50 ms): the game's ACTION_LOUDNESS.
LOUD = 0.22

# What each clip was made from: {clip path: {source keys}}.
used = {}
_now = set()


def fs(number):
    """A Freesound recording by its number, from the cache or fetched."""
    known = CACHE / "source" / f"{number}.ogg"
    if known.exists():
        return known
    for found in (CACHE / "find").glob(f"*/{number}.ogg"):
        return found
    known.parent.mkdir(parents=True, exist_ok=True)
    known.write_bytes(get(SOURCES["freesound"][str(number)]["preview"], MOST_BYTES))
    return known


def pack(path):
    """A file of a CC0 pack: `rubberduck-rpg/blade_01`, whatever folder it is in there."""
    return packed(path)[0]


def packed(path):
    """Every file of a pack whose name fits, in order (`fantozzi-steps/Fantozzi-Stone*`)."""
    name, stem = path.split("/", 1)
    folder = CACHE / "packs" / name
    if not folder.exists():
        fetch_pack(name)
    found = sorted(f for f in folder.rglob(f"{stem}.*") if f.suffix in (".ogg", ".wav", ".flac", ".mp3") and not f.name.startswith("._"))
    if not found:
        raise FileNotFoundError(path)
    return found


def fetch_pack(name):
    url = SOURCES["packs"][name]["url"]
    folder = CACHE / "packs" / name
    folder.mkdir(parents=True, exist_ok=True)
    archive = folder.with_suffix(".arc")
    archive.write_bytes(get(url))
    subprocess.run(["bsdtar", "-xf", archive, "-C", folder], check=True)


def ours(path):
    """A clip already in the game, `base/sounds/creatures/wolf/attack_1`, credited there."""
    return next((CONTENT / path).parent.glob(Path(path).name + ".*"))


@functools.lru_cache(maxsize=400)
def _read(path, stereo=False):
    return load(path, stereo)


def _uses(path):
    """Notes that the clip being made uses a recording, by where it is from."""
    parts = path.parts
    if "packs" in parts:
        _now.add(f"pack:{parts[parts.index('packs') + 1]}")
    elif CONTENT in path.parents:
        _now.add(f"ours:{path.relative_to(CONTENT)}")
    else:
        _now.add(f"fs:{path.stem}")


def whole(source, start=0.0, length=None):
    """All of a recording, or `length` seconds of it from `start`."""
    _uses(source)
    sound = _read(source)
    return sound[seconds(start) : None if length is None else seconds(start + length)].copy()


@functools.lru_cache(maxsize=400)
def _good(source, length, apart, spread):
    """The hits in a recording worth cutting out: left alone for long enough, and within
    `spread` dB of the usual one."""
    sound = _read(source)
    found = hits(sound, apart=apart)
    ends = found[1:] + [len(sound)]
    level = [np.abs(sound[a : a + seconds(0.1)]).max() for a in found]
    alone = [i for i in range(len(found)) if ends[i] - found[i] >= seconds(min(length, 0.9) * 0.7) and found[i] + seconds(length * 0.6) <= len(sound)] or list(range(len(found)))
    usual = np.median([level[i] for i in alone])
    good = [i for i in alone if abs(db(level[i]) - db(usual)) <= spread] or alone
    return [found[i] for i in good], [ends[i] for i in good]


def count(source, length=0.4, apart=0.12, spread=7.0):
    return len(_good(source, length, apart, spread)[0])


def hit(source, take, length=0.4, apart=0.12, spread=7.0, clean=0.6):
    """The `take`th good hit of a recording, `length` seconds from its onset (less if the next
    comes sooner), its hiss taken down. Takes run through all there are before any repeats."""
    _uses(source)
    starts, ends = _good(source, length, apart, spread)
    sound = _read(source)
    i = take % len(starts)
    # Quietened with what is round it, which tells the hiss from the sound.
    a, b = max(starts[i] - seconds(0.05), 0), min(max(ends[i], starts[i] + seconds(length)) + seconds(0.05), len(sound))
    cut = quietened(sound[a:b], strength=clean)[starts[i] - a :][: min(seconds(length), ends[i] - starts[i] if ends[i] - starts[i] > seconds(0.08) else 10**9)]
    return fade(cut, 0.0008, min(0.04, len(cut) / RATE / 3))


def struck(sound, length, lead=0.03):
    """Cut so that its loudest moment comes `lead` seconds in at the latest, dying away over the
    rest of `length`: a step or a tap is felt as it lands, however slowly it was recorded."""
    level = envelope(sound, 0.012)
    top = int(level.argmax())
    sound = sound[max(top - seconds(lead), 0) :][: seconds(length)]
    t = np.arange(len(sound)) / RATE
    fall = 10 ** (-1.1 * np.clip((t - lead - 0.05) / max(length - lead - 0.05, 0.02), 0, 1) ** 1.2)
    return fade(sound * fall, 0.003 if top > seconds(lead) else 0.0005, min(0.05, length / 3))


def thump(low=48.0, high=150.0, long=0.16, click=0.0):
    """A body's weight: a low tone falling in pitch as it dies, which few recordings kept."""
    t = np.arange(seconds(long * 1.6)) / RATE
    pitch = low + (high - low) * np.exp(-t / (long * 0.2))
    tone = np.sin(2 * np.pi * np.cumsum(pitch) / RATE) * np.minimum(t / 0.002, 1) * 10 ** (-3 * t / (long * 1.6))
    return tone


def norm(sound):
    return sound / max(np.abs(sound).max(), 1e-9)


def layers(*parts):
    """Layers added up: each `(sound, decibels)` or `(sound, decibels, at seconds)`, every sound
    first brought to a peak of one so the decibels say all."""
    placed = [(norm(p[0]) * gain(p[1]), seconds(p[2]) if len(p) > 2 else 0) for p in parts]
    out = np.zeros(max(at + len(sound) for sound, at in placed))
    for sound, at in placed:
        out[at : at + len(sound)] += sound
    return out


def swell_to(sound, peak_at, length, sharp=1.0):
    """A whoosh cut and shaped so that it is heard from the start, is loudest `peak_at` seconds
    in and gone by `length`: its own swell evened out, and that one put on it."""
    level = envelope(sound, 0.03)
    top = int(level.argmax())
    start = top - seconds(peak_at)
    even = 1 / (level / level.max() + 0.1)
    sound = sound * even
    sound = np.concatenate([np.zeros(max(-start, 0)), sound[max(start, 0) :]])[: seconds(length)]
    t = np.arange(len(sound)) / RATE
    rise = 10 ** (-1.5 * (1 - np.clip(t / peak_at, 0, 1)) ** (1.1 * sharp))
    fall = np.clip((length - t) / (length - peak_at), 0, 1) ** 1.7
    return sound * np.minimum(rise, fall)


def finish(sound, loud=LOUD, end=0.03, lead=0.002, low=35, like=None, even=0.85, timed=False):
    """Trimmed to start on its first sound (nothing may be heard late; a whoosh or a wind-up is
    `timed`, and keeps its rise), rid of rumble, evened out to be `like` a balance, faded out
    and brought to `loud`."""
    sound = highpass(sound, low)
    if like is not None:
        sound = balance(sound, like, share=even)
    if timed:
        return level_to(fade(sound, 0.003, min(end, len(sound) / RATE / 2)), loud)
    start = np.nonzero(np.abs(sound) > np.abs(sound).max() * 0.012)[0]
    sound = sound[max(start[0] - seconds(lead), 0) :] if len(start) else sound
    level = envelope(sound, 0.01)
    last = np.nonzero(level > level.max() * 0.006)[0]
    sound = sound[: min(last[-1] + seconds(0.01), len(sound))] if len(last) else sound
    return level_to(fade(sound, 0.0004, min(end, len(sound) / RATE / 2)), loud)


BOOK = {}


# How blows lie: a weight a small speaker can do without, the most in the body of it, and an
# edge that cuts through; and lighter things.
BLOW = (-9, -3.5, -6, -8, -15)
HEAVY_BLOW = (-6, -3.5, -7, -10, -17)
SHARP = (-12, -5, -4.5, -6, -11)
AIR = (-18, -4, -4, -9, -16)


def clip(path, takes=1, loud=LOUD, end=0.03, quality=4, lead=0.002, low=35, like=None, even=0.85, timed=False):
    """Marks a recipe: `def make(i, dice)` for `takes` takes of `base/sounds/...`."""

    def mark(make):
        BOOK[path] = (make, dict(takes=takes, loud=loud, end=end, quality=quality, lead=lead, low=low, like=like, even=even, timed=timed))
        return make

    return mark


def bake(path):
    make, how = BOOK[path]
    made = []
    for i in range(how["takes"]):
        _now.clear()
        seed = sum(ord(c) * (k + 1) for k, c in enumerate(path)) * 31 + i
        sound = np.asarray(make(i, np.random.default_rng(seed)), dtype=float)
        # A bed comes as it is to be.
        sound = sound if how.get("raw") else finish(sound, how["loud"], how["end"], how["lead"], how["low"], how["like"], how["even"], how["timed"])
        out = CONTENT / f"{path}_{i + 1}.ogg"
        save(out, sound, how["quality"])
        used[f"{path}_{i + 1}.ogg"] = sorted(_now)
        made.append(out)
    return made
