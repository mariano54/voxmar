#!/usr/bin/env python3
"""Measures candidate recordings and asks a model that knows sounds what each is.

    audition.py KEY...              candidates found by find.py (all keys if none named)
    audition.py --files a.ogg ...   any files (our own clips), against the shared words
    audition.py --show KEY...       prints what is known, best match first

Nobody working on this could listen, so a choice rests on what the recordist wrote, on
numbers (length, level, attack, brightness, noise floor, hits found) and on CLAP
(laion/clap-htsat-unfused), which scores a sound against words. On 45 sounds of known kind
from CC0 packs it named the kind first in 27 and in its first two in 33, out of 15 kinds
(chance: 3 and 6); eight language models that take audio did no better, so it is a sieve,
not an ear. Needs torch and transformers beside numpy and scipy.
"""

import argparse
import json
import sys
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from dsp import RATE, attack_ms, centroid, db, hits, load, loudest  # noqa: E402
from find import CACHE  # noqa: E402

# What spoils a recording, scored beside what is wanted of it.
SPOILS = ["a person speaking", "music playing", "loud background hiss and hum", "traffic and city noise", "an electronic synthesizer beep", "a gunshot or explosion", "birds singing"]


def numbers(sound):
    return {"s": round(len(sound) / RATE, 2), "peak": round(float(db(np.abs(sound).max())), 1), "loud": round(float(db(loudest(sound))), 1),
            "attack": round(attack_ms(sound), 1), "centroid": int(centroid(sound)), "hits": len(hits(sound)),
            "floor": round(float(db(np.percentile(np.abs(sound), 10) + 1e-6)), 1)}


class Ear:
    """CLAP, loaded once."""

    def __init__(self, name="laion/clap-htsat-unfused"):
        import torch

        torch.set_num_threads(4)
        from transformers import ClapModel, ClapProcessor

        self.torch, self.model, self.reads = torch, ClapModel.from_pretrained(name).eval(), ClapProcessor.from_pretrained(name)

    def words(self, texts):
        with self.torch.no_grad():
            out = self.model.get_text_features(**self.reads(text=texts, return_tensors="pt", padding=True))
        out = getattr(out, "pooler_output", out)
        return (out / out.norm(dim=-1, keepdim=True)).numpy()

    def sound(self, sound):
        from scipy import signal

        at48 = signal.resample_poly(sound[: RATE * 10], 160, 147).astype(np.float32)
        with self.torch.no_grad():
            out = self.model.get_audio_features(**self.reads(audio=at48, sampling_rate=48_000, return_tensors="pt"))
        out = getattr(out, "pooler_output", out)
        return (out / out.norm(dim=-1, keepdim=True)).numpy()[0]


def audition(ear, files, want):
    """Each file's numbers, how well it matches `want`, and the spoiler it matches best if
    better than that."""
    record = files[0].parent / "audition.json"
    known = json.loads(record.read_text()) if record.exists() else {}
    words = ear.words([f"the sound of {want}"] + [f"the sound of {s}" for s in SPOILS])
    for file in files:
        if file.name in known and known[file.name].get("want") == want:
            continue
        try:
            sound = load(file, length=40)
        except Exception:  # noqa: BLE001 (not a sound after all)
            continue
        if len(sound) < RATE // 50:
            continue
        match = words @ ear.sound(sound)
        worst = int(match[1:].argmax())
        known[file.name] = numbers(sound) | {"want": want, "match": round(float(match[0]), 3), "spoils": SPOILS[worst] if match[1 + worst] > match[0] else ""}
    record.write_text(json.dumps(known, indent=1))
    return known


def show(folder):
    known = json.loads((folder / "audition.json").read_text())
    index = folder / "index.json"
    titles = json.loads(index.read_text()) if index.exists() else {}
    print(f"== {folder.name}: {next(iter(known.values()))['want'] if known else ''}")
    for name, k in sorted(known.items(), key=lambda kv: -kv[1]["match"]):
        t = titles.get(name.split(".")[0], {})
        print(f"{name.split('.')[0]:>8} {k['match']:.2f} {k['s']:6.2f}s h{k['hits']:<3} pk{k['peak']:6.1f} fl{k['floor']:6.1f} at{k['attack']:5.0f} c{k['centroid']:5} d{t.get('downloads', 0):<6} {t.get('title', name)[:60]} [{t.get('user', '')}]" + (f"  !{k['spoils']}" if k["spoils"] else ""))


def main():
    args = argparse.ArgumentParser(description=__doc__)
    args.add_argument("names", nargs="*")
    args.add_argument("--files", action="store_true")
    args.add_argument("--show", action="store_true")
    a = args.parse_args()
    base = CACHE / "find"
    folders = [base / n for n in a.names] if a.names and not a.files else sorted(d for d in base.iterdir() if d.is_dir())
    if a.show:
        for folder in folders:
            if (folder / "audition.json").exists():
                show(folder)
        return
    ear = Ear()
    if a.files:
        audition(ear, [Path(n) for n in a.names], "a game sound effect")
        return
    wants = json.loads((Path(__file__).parent / "wants.json").read_text())
    for folder in folders:
        files = sorted(folder.glob("*.ogg"))
        if files:
            audition(ear, files, wants.get(folder.name, folder.name.replace("_", " ")))


if __name__ == "__main__":
    main()
