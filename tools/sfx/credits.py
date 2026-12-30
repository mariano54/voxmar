#!/usr/bin/env python3
"""Credits every recording the clips were made from.

    python3 tools/sfx/credits.py

Reads used.json (which make.py keeps: each clip and what it was made from), checks on each
Freesound sound's own page that it is CC0, writes sources.json (what make.py fetches from)
and rewrites the tables of THIRD_PARTY_NOTICES.md between their markers.
"""

import concurrent.futures
import html
import json
import re
from pathlib import Path

from find import CACHE, get

HERE = Path(__file__).resolve().parent
NOTICES = HERE.parents[1] / "THIRD_PARTY_NOTICES.md"
CONTENT = HERE.parents[1] / "assets/content"
OGA = "https://opengameart.org"
PACKS = {
    "artisticdude-swishes": ("Swishes Sound Pack", "artisticdude", f"{OGA}/content/swishes-sound-pack", f"{OGA}/sites/default/files/swishes.zip"),
    "fantozzi-steps": ("Fantozzi's Footsteps (Grass/Sand & Stone)", "Fantozzi", f"{OGA}/content/fantozzis-footsteps-grasssand-stone", f"{OGA}/sites/default/files/Fantozzi-footsteps.7z"),
    "kenney-rpg": ("50 RPG sound effects", "Kenney (kenney.nl)", f"{OGA}/content/50-rpg-sound-effects", f"{OGA}/sites/default/files/RPGsounds_Kenney.zip"),
    "rubberduck-breaking": ("75 CC0 breaking / falling / hit sfx", "rubberduck", f"{OGA}/content/75-cc0-breaking-falling-hit-sfx", f"{OGA}/sites/default/files/sfx_breaking_and_falling.zip"),
    "rubberduck-creature": ("80 CC0 creature SFX", "rubberduck", f"{OGA}/content/80-cc0-creature-sfx", f"{OGA}/sites/default/files/80-CC0-creature-SFX_0.zip"),
    "rubberduck-metalwood": ("100 CC0 metal and wood SFX", "rubberduck", f"{OGA}/content/100-cc0-metal-and-wood-sfx", f"{OGA}/sites/default/files/100-CC0-wood-metal-SFX.zip"),
    "rubberduck-rpg": ("80 CC0 RPG SFX", "rubberduck", f"{OGA}/content/80-cc0-rpg-sfx", f"{OGA}/sites/default/files/80-CC0-RPG-SFX_0.zip"),
    "rubberduck-water": ("40 CC0 water / splash / slime SFX", "rubberduck", f"{OGA}/content/40-cc0-water-splash-slime-sfx", f"{OGA}/sites/default/files/water-splash-slime-sfx.zip"),
}


def known(number, before):
    """What is known of a Freesound sound, its licence read off its own page."""
    if before.get(str(number), {}).get("checked"):
        return before[str(number)]
    page = get(f"https://freesound.org/s/{number}/").decode("utf-8", "replace")
    if "creativecommons.org/publicdomain/zero/1.0" not in page:
        raise SystemExit(f"{number} is not CC0: {re.findall(r'creativecommons.org/[a-z/0-9.-]+', page)[:3]}")
    field = lambda name: html.unescape(m.group(1)) if (m := re.search(rf'data-{name}="([^"]*)"', page)) else ""  # noqa: E731
    whole, page = page, page[page.find(f'data-sound-id="{number}"') :]
    return {"title": field("title"), "user": html.unescape(re.search(r'og:audio:artist" content="([^"]*)"', whole).group(1)), "preview": field("ogg").replace("-lq.ogg", "-hq.ogg"), "licence": "CC0", "checked": "2026-12-29"}


def main():
    used = {clip: keys for clip, keys in json.loads((HERE / "used.json").read_text()).items() if (CONTENT / clip).exists()}
    (HERE / "used.json").write_text(json.dumps(dict(sorted(used.items())), indent=0) + "\n")
    keys = {key for keys in used.values() for key in keys}
    file = HERE / "sources.json"
    before = json.loads(file.read_text()) if file.exists() else {"freesound": {}}
    numbers = sorted((int(k[3:]) for k in keys if k.startswith("fs:")))
    with concurrent.futures.ThreadPoolExecutor(4) as pool:
        sounds = dict(zip(numbers, pool.map(lambda n: known(n, before["freesound"]), numbers)))
    packs = {k[5:]: dict(zip(("title", "author", "page", "url"), PACKS[k[5:]])) | {"licence": "CC0"} for k in sorted(keys) if k.startswith("pack:")}
    file.write_text(json.dumps({"freesound": {str(n): sounds[n] for n in numbers}, "packs": packs}, indent=1, ensure_ascii=False) + "\n")

    def safe(text):
        return text.replace("|", "/").replace("[", "(").replace("]", ")").strip()

    by_author = {}
    for n in numbers:
        by_author.setdefault(sounds[n]["user"], []).append(f"[{safe(sounds[n]['title'])}](https://freesound.org/s/{n}/)")
    rows = [f"| {safe(user)} | {', '.join(titles)} |" for user, titles in sorted(by_author.items(), key=lambda kv: kv[0].lower())]
    table = "| recordist | recordings |\n|---|---|\n" + "\n".join(rows) + "\n\n| pack (OpenGameArt) | author | page |\n|---|---|---|\n"
    table += "\n".join(f"| {p['title']} | {p['author']} | {p['page']} |" for p in packs.values())
    text = NOTICES.read_text()
    start, end = "<!-- tools/sfx/credits.py writes from here -->", "<!-- to here -->"
    a, b = text.index(start) + len(start), text.index(end)
    NOTICES.write_text(text[:a] + "\n\n" + table + "\n\n" + text[b:])
    print(f"{len(used)} clips from {len(numbers)} recordings by {len(by_author)} people and {len(packs)} packs, all CC0")


if __name__ == "__main__":
    main()
