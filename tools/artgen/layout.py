"""The frozen sheet layouts of the art pass (`layout.json`).

A redrawn sheet must keep the cell size, anchor, columns, rows, frame counts and speeds of the
sheet it replaces, because the game (and saves, hitboxes, other sessions' work) counts on them.
`layout.json` holds the manifest entries of every enemy and prop sheet as they were before the
pass; `redraw.py` lays redrawn frames out by it and `verify.py` checks the shipped manifests
against it. New content (a new enemy, a new prop) does not need an entry: add one when it ships.

    python3 tools/artgen/layout.py --add enemies:mossback props:well    # freeze shipped entries
"""
from __future__ import annotations

import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
PATH = os.path.join(HERE, "layout.json")
ASSETS = os.path.join(HERE, "..", "..", "godot", "assets")
MANIFESTS = {"enemies": "enemies/enemies.json", "props": "props/props.json"}


def load():
    with open(PATH) as f:
        return json.load(f)


def shipped(group):
    with open(os.path.join(ASSETS, MANIFESTS[group])) as f:
        return json.load(f)


def differences():
    """[message] for every frozen entry the shipped manifest no longer matches."""
    out = []
    for group, entries in load().items():
        now = shipped(group)
        for key, want in entries.items():
            if key not in now:
                out.append(f"{group}/{key}: gone from the manifest")
                continue
            for field, value in want.items():
                if field == "fx":
                    for fk, fv in value.items():
                        got = now[key].get("fx", {}).get(fk, {})
                        out += [f"{group}/{key}/{fk}: {a} is {got.get(a)}, frozen as {v}"
                                for a, v in fv.items() if a != "note" and got.get(a) != v]
                elif field != "note" and now[key].get(field) != value:
                    out.append(f"{group}/{key}: {field} is {now[key].get(field)}, frozen as {value}")
    return out


def main(args):
    data = load() if os.path.exists(PATH) else {g: {} for g in MANIFESTS}
    if args[:1] == ["--add"]:
        for a in args[1:]:
            group, _, key = a.partition(":")
            entries = shipped(group)
            for k in entries if key == "*" else [key]:
                data[group][k] = entries[k]
        with open(PATH, "w") as f:
            json.dump(data, f, indent=1)
            f.write("\n")
    else:
        print("\n".join(differences()) or "layouts match")


if __name__ == "__main__":
    main(sys.argv[1:])
