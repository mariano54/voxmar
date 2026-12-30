"""Writes the models of what the hand holds, and the hand, to assets/models/held/*.glb.

    blender -b --factory-startup -P tools/models/held/build.py [-- NAME...] [--sheet DIR]

NAMEs pick models (all without any). `--sheet` also renders each from a few sides to
DIR/NAME.png, to look at. The same scripts always write the same bytes."""

import importlib
import pathlib
import sys

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
sys.dont_write_bytecode = True

import hand  # noqa: E402

MODELS = {"hand": hand.hand, "arm": hand.arm}
for module in ("weapons", "tools_"):
    if (HERE / f"{module}.py").exists():
        MODELS.update(importlib.import_module(module).MODELS)

args = sys.argv[sys.argv.index("--") + 1 :] if "--" in sys.argv else []
sheet = None
if "--sheet" in args:
    at = args.index("--sheet")
    sheet = pathlib.Path(args[at + 1])
    del args[at : at + 2]
out = HERE.parents[2] / "assets" / "models" / "held"
out.mkdir(parents=True, exist_ok=True)
built = []
for name in args or MODELS:
    model = MODELS[name]()
    data = model.glb()
    (out / f"{name}.glb").write_bytes(data)
    print(f"held model {name}: {len(model.tris)} triangles, {model.poses} poses, atlas 128x{model.height}, {len(data) // 1024} KB")
    built.append(model)
if sheet:
    import sheets

    sheets.render(built, sheet)
