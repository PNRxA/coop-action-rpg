"""Rebuilds the whole bake-off slice and its comparison sheets into previews-tmp/bakeoff/.

    python3 tools/artgen/bakeoff/generate.py             # redrawn assets, then sheets and GIFs
    python3 tools/artgen/bakeoff/generate.py foes wick   # only these modules, no sheets

Never writes to godot/assets.
"""
from __future__ import annotations

import importlib
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

MODULES = ("player", "foes", "colossus", "ruins", "backdrop", "wick", "icons_ui")


def main(only):
    for m in only or MODULES:
        importlib.import_module(m).build()
        print("redrew", m)
    if not only:
        import compare
        compare.main()


if __name__ == "__main__":
    main(sys.argv[1:])
