"""Entry point: regenerates every asset deterministically.

    python tools/artgen/generate.py            # assets -> godot/assets/
    python tools/artgen/generate.py --preview  # also writes preview/ contact sheets
"""
from __future__ import annotations

import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
ROOT = os.path.abspath(os.path.join(HERE, "..", ".."))
OUT = os.path.join(ROOT, "godot", "assets")

import characters  # noqa: E402


def main():
    only = [a for a in sys.argv[1:] if not a.startswith("--")]
    steps = [("characters", characters.build)]
    for mod in ("enemies", "tiles", "backgrounds", "vfx", "ui", "frontend_art", "props", "font", "lighting_art",
                "npc_art", "cos_catalog", "ui_kit", "lodgings_art"):
        try:
            m = __import__(mod)
            steps.append((mod, m.build))
        except ModuleNotFoundError as e:
            if e.name != mod:
                raise
    for name, fn in steps:
        if only and name not in only:
            continue
        fn(OUT)
        print("built", name)
    if "--preview" in sys.argv:
        import preview_all
        preview_all.main(OUT, os.path.join(ROOT, "preview"))
        print("built preview")


if __name__ == "__main__":
    main()
