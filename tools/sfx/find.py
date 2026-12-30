#!/usr/bin/env python3
"""Looks for recordings on Freesound (CC0 only) and downloads their previews to audition.

    python3 tools/sfx/find.py KEY "query" [--most 6] [--min 0.2] [--max 20] [--relevant]
    python3 tools/sfx/find.py --list wants.txt      # lines of: key | query | min | max

Each candidate lands in the cache (~/.cache/voxmar-sfx/find/KEY/<id>.ogg) with its
author, title and licence beside it in KEY/index.json. Freesound's search page needs no
account; its previews are Ogg Vorbis at about 192 kbit/s. `audition.py` then measures and
listens to them, and the ones chosen go into sources.json.
"""

import argparse
import concurrent.futures
import html
import json
import re
import time
import urllib.parse
import urllib.request
from pathlib import Path

CACHE = Path.home() / ".cache/voxmar-sfx"
AGENT = {"User-Agent": "Mozilla/5.0 (X11; Linux x86_64) voxmar-sfx/1.0"}
# The first of a long recording is enough: about a minute and a half.
MOST_BYTES = 2_000_000


def get(url, most=None):
    for attempt in range(4):
        try:
            headers = AGENT | ({"Range": f"bytes=0-{most - 1}"} if most else {})
            with urllib.request.urlopen(urllib.request.Request(url, headers=headers), timeout=40) as reply:
                return reply.read()
        except Exception as error:  # noqa: BLE001 (any network trouble: wait and ask again)
            last = error
            time.sleep(2.0 * (attempt + 1))
    raise last


def search(query, low, high, most, relevant=False):
    fields = {
        "q": query,
        "f": f'license:"Creative Commons 0" duration:[{low} TO {high}]',
        "g": "0",
    }
    if not relevant:
        fields["s"] = "Downloads (most first)"
    page = get("https://freesound.org/search/?" + urllib.parse.urlencode(fields)).decode("utf-8", "replace")
    found = []
    for block in page.split('data-sound-id="')[1:]:
        field = lambda name: html.unescape(m.group(1)) if (m := re.search(rf'data-{name}="([^"]*)"', block)) else ""  # noqa: E731
        sound = {
            "id": int(block.split('"', 1)[0]),
            "user": field("username"),
            "title": field("title"),
            "seconds": float(field("duration") or 0),
            "preview": field("ogg").replace("-lq.ogg", "-hq.ogg"),
            "downloads": int(field("num-downloads") or 0),
            "licence": "CC0",
        }
        if sound["preview"] and all(s["id"] != sound["id"] for s in found):
            found.append(sound)
    return found[:most]


def fetch(key, queries, most, relevant=False):
    """Everything asked for under one key, one query after another."""
    folder = CACHE / "find" / key
    folder.mkdir(parents=True, exist_ok=True)
    index_file = folder / "index.json"
    index = json.loads(index_file.read_text()) if index_file.exists() else {}
    for query, low, high in queries:
        for sound in search(query, low, high, most, relevant):
            out = folder / f"{sound['id']}.ogg"
            if not out.exists():
                out.write_bytes(get(sound["preview"], MOST_BYTES))
            index[str(sound["id"])] = sound
            index_file.write_text(json.dumps(index, indent=1))
    return key, len(index)


def main():
    args = argparse.ArgumentParser(description=__doc__)
    args.add_argument("key", nargs="?")
    args.add_argument("query", nargs="?")
    args.add_argument("--list", type=Path)
    args.add_argument("--most", type=int, default=6)
    args.add_argument("--min", type=float, default=0.1)
    args.add_argument("--max", type=float, default=20)
    args.add_argument("--relevant", action="store_true", help="best match first, not most downloaded")
    a = args.parse_args()
    wants = {a.key: [(a.query, a.min, a.max)]} if a.key else {}
    if a.list:
        for line in a.list.read_text().splitlines():
            if line.strip() and not line.startswith("#"):
                key, query, low, high = [part.strip() for part in line.split("|")]
                wants.setdefault(key, []).append((query, float(low), float(high)))
    # Three at a time: we are guests there.
    with concurrent.futures.ThreadPoolExecutor(3) as pool:
        jobs = {pool.submit(fetch, key, queries, a.most, a.relevant): key for key, queries in wants.items()}
        for job in concurrent.futures.as_completed(jobs):
            try:
                print(*job.result(), flush=True)
            except Exception as error:  # noqa: BLE001
                print("FAILED", jobs[job], error, flush=True)


if __name__ == "__main__":
    main()
