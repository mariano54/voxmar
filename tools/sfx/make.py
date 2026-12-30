#!/usr/bin/env python3
"""Makes the game's sound clips from the recordings in sources.json.

    python3 tools/sfx/make.py [WORD...]     every clip, or those whose path holds a word
    python3 tools/sfx/make.py --credits     rewrites sources.json and the notices' tables

Recipes are in combat.py, blocks.py, actions.py, ui.py and ambience.py. Needs numpy, scipy,
ffmpeg and (for the packs) bsdtar; recordings are fetched into ~/.cache/voxmar-sfx once.
"""

import json
import sys
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import kit  # noqa: E402

RECIPES = ["combat", "blocks", "actions", "ui", "ambience"]
USED = Path(__file__).parent / "used.json"


def load_recipes():
    for name in RECIPES:
        if (Path(__file__).parent / f"{name}.py").exists():
            __import__(name)


def bake(path):
    load_recipes()
    kit.used.clear()
    try:
        made = kit.bake(path)
        return path, len(made), dict(kit.used), None
    except Exception as error:  # noqa: BLE001 (one bad recipe should not hide the others)
        import traceback

        return path, 0, {}, "".join(traceback.format_exception(error)[-3:])


def main():
    load_recipes()
    words = [w for w in sys.argv[1:] if not w.startswith("--")]
    paths = [p for p in kit.BOOK if not words or any(w in p for w in words)]
    used = json.loads(USED.read_text()) if USED.exists() else {}
    failed = 0
    with ProcessPoolExecutor(6) as pool:
        for path, made, credits, error in pool.map(bake, paths):
            used.update(credits)
            if error:
                failed += 1
                print(f"FAILED {path}\n{error}")
    # What no recipe makes any more is forgotten.
    known = {p for p in used if p.rsplit("_", 1)[0] in kit.BOOK}
    USED.write_text(json.dumps({p: used[p] for p in sorted(known)}, indent=0) + "\n")
    print(f"{len(paths) - failed} of {len(paths)} recipes made")
    if failed:
        raise SystemExit(1)


if __name__ == "__main__":
    main()
