"""Builds creature models from their scripts:

    blender -b --factory-startup -P tools/models/build.py -- wolf fox      (or: all)

Each species is `tools/models/species/<name>.py`, whose `make()` returns a kit Model; it is
written to assets/models/creatures/<name>.glb. `people` is everyone's body and wardrobe
(tools/models/people), written to assets/models/people. See docs/models.md."""

import importlib
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
OUT = HERE.parent.parent / "assets" / "models" / "creatures"


def main():
    names = sys.argv[sys.argv.index("--") + 1 :] if "--" in sys.argv else []
    out = OUT
    if "--out" in names:
        i = names.index("--out")
        out = Path(names[i + 1])
        del names[i : i + 2]
    if names == ["all"] or not names:
        names = sorted(p.stem for p in (HERE / "species").glob("*.py") if not p.stem.startswith("_")) + ["people"]
    from kit.export import export

    for name in names:
        # `people` is everyone's body and wardrobe (tools/models/people).
        people = name == "people"
        model = importlib.import_module("people.model" if people else f"species.{name}").make()
        path = out.parent / "people" / "person.glb" if people and out == OUT else out / f"{model.name}.glb"
        tris = export(model, path)
        print(f"{name}: {tris} triangles, {len(model.rig.names)} bones, {len(model.clips)} clips, skin {model.skin.size[0]}x{model.skin.size[1]}, {path.stat().st_size // 1024} KB")


if __name__ == "__main__":
    try:
        main()
    except Exception:
        import traceback

        traceback.print_exc()
        sys.stdout.flush()
        import os

        os._exit(1)
