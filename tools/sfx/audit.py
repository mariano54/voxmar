#!/usr/bin/env python3
"""Measures the game's clips, and draws them, since nobody here could listen.

    python3 tools/sfx/audit.py PATH...               a line of numbers for each clip
    python3 tools/sfx/audit.py --sheet OUT.png PATH...   waveforms over spectrograms

PATH is a clip or a folder. The numbers: seconds long; milliseconds from first sound to the
peak; seconds to its loudest moment; loudness of the loudest 50 ms (dBFS, what the game's
bands are in) and momentary LUFS; the peak; and how its energy lies, dB under the whole, in
sub (<120 Hz), body (-500), middle (-2k), presence (-6k) and air. `!` marks what is likely
wrong: starts late, clipped, a click at the end, or all of it in one band.
"""

import argparse
import sys
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from dsp import RATE, attack_ms, bands, db, envelope, load, loudest, lufs, seconds  # noqa: E402


def measure(file):
    sound = load(file)
    level = envelope(sound, 0.005)
    top = level.max()
    first = np.nonzero(level > top * 0.05)[0][0] / RATE
    b = bands(sound)
    faults = []
    if first > 0.03:
        faults.append(f"starts {first * 1000:.0f} ms late")
    if np.abs(sound).max() > 0.97:
        faults.append("clipped")
    if np.abs(sound[-seconds(0.002) :]).max() > 0.02:
        faults.append("ends on a click")
    if max(b) > -0.15:
        faults.append("all in one band")
    return {"seconds": len(sound) / RATE, "attack": attack_ms(sound), "peak_at": int(envelope(sound, 0.02).argmax()) / RATE, "loud": float(db(loudest(sound))), "lufs": lufs(sound),
            "peak": float(db(np.abs(sound).max())), "bands": b, "faults": faults}


def line(name, m):
    return (f"{name:<38} {m['seconds']:5.2f}s att{m['attack']:5.0f} top{m['peak_at']:5.2f} {m['loud']:6.1f} dB {m['lufs']:6.1f} LUFS pk{m['peak']:5.1f} |" + "".join(f"{x:6.0f}" for x in m["bands"])
            + (" ! " + ", ".join(m["faults"]) if m["faults"] else ""))


def picture(file, width=230, height=120):
    """A clip's waveform over its spectrogram (60 Hz to 16 kHz, evenly in octaves; 70 dB)."""
    from PIL import Image

    sound = load(file)
    span = max(len(sound), seconds(0.25))
    px = np.zeros((height, width, 3), np.uint8)
    wave = 30
    for x in range(width):
        part = sound[int(x * span / width) : max(int((x + 1) * span / width), int(x * span / width) + 1)]
        if len(part):
            hi, lo = np.clip([part.max(), part.min()], -1, 1)
            px[int(wave / 2 * (1 - hi)) : int(wave / 2 * (1 - lo)) + 1, x] = (120, 190, 235)
    n = 1024
    padded = np.concatenate([np.zeros(n // 2), sound, np.zeros(span - len(sound) + n)])
    pitch = np.geomspace(60, 16000, height - wave - 2)[::-1]
    freqs = np.fft.rfftfreq(n, 1 / RATE)
    columns = np.array([np.abs(np.fft.rfft(padded[int(x * span / width) : int(x * span / width) + n] * np.hanning(n))) for x in range(width)])
    level = db(np.array([np.interp(pitch, freqs, c) for c in columns]).T + 1e-9)
    shade = np.clip((level - level.max() + 70) / 70, 0, 1)
    px[wave + 2 :] = (np.stack([shade**0.8, shade**1.8, 0.35 * shade + 0.65 * (shade > 0.85) * shade], -1) * 255).astype(np.uint8)
    return Image.fromarray(px)


def sheet(files, out, across=6):
    from PIL import Image, ImageDraw

    w, h = 236, 142
    page = Image.new("RGB", (across * w, ((len(files) - 1) // across + 1) * h), (18, 18, 22))
    draw = ImageDraw.Draw(page)
    for i, file in enumerate(files):
        x, y = i % across * w, i // across * h
        page.paste(picture(file), (x + 3, y + 14))
        m = measure(file)
        draw.text((x + 4, y + 1), f"{file.stem} {m['seconds']:.2f}s {m['lufs']:.0f}LU", fill=(235, 235, 235))
    page.save(out)


def main():
    args = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    args.add_argument("paths", nargs="+", type=Path)
    args.add_argument("--sheet", type=Path)
    args.add_argument("--faults", action="store_true", help="only the clips with something wrong")
    a = args.parse_args()
    files = [f for p in a.paths for f in (sorted(p.rglob("*")) if p.is_dir() else [p]) if f.suffix in (".ogg", ".mp3", ".wav")]
    if a.sheet:
        sheet(files, a.sheet)
        return
    for file in files:
        m = measure(file)
        if m["faults"] or not a.faults:
            print(line("/".join(file.parts[-2:]) if len(file.parts) > 1 else file.name, m))


if __name__ == "__main__":
    main()
