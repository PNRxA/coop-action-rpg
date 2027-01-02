"""Checks that a full generate gives exactly the committed art, on this machine.

    python3 tools/artgen/verify.py --reproduce      # or: python3 tools/artgen/reproduce.py

Generates everything into a temporary copy of godot/assets + godot/data and compares every PNG,
JSON and move pack byte for byte. A difference means one of: the art code changed without a regenerate, a
sheet was edited by hand, the code depends on the machine (unrounded trigonometry, set order,
time), or Pillow / numpy are not the pinned versions of requirements.txt.
"""
from __future__ import annotations

import os
import re
import shutil
import sys
import tempfile

import numpy as np
import PIL
from PIL import Image

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
GODOT = os.path.abspath(os.path.join(HERE, "..", "..", "godot"))


def versions():
    """[message] for each installed library that isn't the pinned one."""
    with open(os.path.join(HERE, "requirements.txt")) as f:
        pins = dict(re.findall(r"^(\w+)==(\S+)", f.read(), re.M))
    have = {"Pillow": PIL.__version__, "numpy": np.__version__}
    return [f"{k} {have[k]} is installed, {v} is pinned: pip install -r tools/artgen/requirements.txt"
            for k, v in pins.items() if have[k] != v]


def art_files(root):
    """PNG and JSON files under assets (audio manifests excluded) and the generated data files."""
    for base, _, files in os.walk(os.path.join(root, "assets")):
        if os.path.relpath(base, os.path.join(root, "assets")).split(os.sep)[0] == "audio":
            continue
        for f in files:
            if f.endswith((".png", ".json", ".pack")):
                yield os.path.relpath(os.path.join(base, f), root)
    yield "data/cosmetics.json"
    yield "data/furnishings.json"


def read(path):
    with open(path, "rb") as f:
        return f.read()


def differences(jobs=None):
    """[message], empty if the committed art is what the code draws."""
    import generate
    bad = versions()
    if bad:
        return bad
    with tempfile.TemporaryDirectory(prefix="artgen-") as tmp:
        shutil.copytree(os.path.join(GODOT, "assets"), os.path.join(tmp, "assets"),
                        ignore=lambda d, names: [n for n in names if n == "audio"])
        shutil.copytree(os.path.join(GODOT, "data"), os.path.join(tmp, "data"))
        committed = sorted(art_files(GODOT))
        # Old times: whatever still has them afterwards was not written by the generator.
        for rel in committed:
            os.utime(os.path.join(tmp, rel), (0, 0))
        generate.generate(os.path.join(tmp, "assets"), jobs=jobs)
        for rel in committed:
            path = os.path.join(tmp, rel)
            if not os.path.exists(path):
                bad.append(f"{rel}: committed, but the generator deletes it")
            elif os.path.getmtime(path) == 0:
                bad.append(f"{rel}: committed, but nothing generates it")
            elif read(path) != read(os.path.join(GODOT, rel)):
                same = rel.endswith(".png") and np.array_equal(
                    np.asarray(Image.open(path).convert("RGBA")),
                    np.asarray(Image.open(os.path.join(GODOT, rel)).convert("RGBA")))
                bad.append(f"{rel}: " + ("same pixels, different PNG encoding" if same else
                                         "differs from the generated file"))
        for rel in sorted(set(art_files(tmp)) - set(committed)):
            bad.append(f"{rel}: generated, but not in the tree")
    return bad


if __name__ == "__main__":
    found = differences()
    print("\n".join(found) or "every asset is reproduced byte for byte")
    sys.exit(1 if found else 0)
