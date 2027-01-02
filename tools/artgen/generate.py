"""Entry point: regenerates every asset deterministically.

    python tools/artgen/generate.py                 # everything -> godot/assets/ (one process per core)
    python tools/artgen/generate.py enemies props   # only these steps
    python tools/artgen/generate.py -j1             # one after the other
    python tools/artgen/generate.py --preview       # also writes preview/ contact sheets
"""
from __future__ import annotations

import importlib
import os
import sys
import multiprocessing as mp
from concurrent.futures import ProcessPoolExecutor

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
ROOT = os.path.abspath(os.path.join(HERE, "..", ".."))
OUT = os.path.join(ROOT, "godot", "assets")

STEPS = ("characters", "enemies", "tiles", "backgrounds", "vfx", "ui", "frontend_art", "props", "font",
         "lighting_art", "npc_art", "cos_catalog", "ui_kit", "lodgings_art", "instruments_art", "giant_art", "haul_art", "own_lamps_art")
# Steps that read what another step wrote: the catalogue's thumbnails use the character sheets.
NEEDS = {"cos_catalog": ("characters",)}


def run_step(name, out):
    importlib.import_module(name).build(out)
    return name


def character_sheets(out, part, parts):
    import characters
    return characters.write_sheets(out, range(part, len(characters.layer_files()), parts))


def character_moves(part, parts):
    import characters
    return characters.move_art(characters.move_jobs()[part::parts])


def finish_characters(out, written, packed):
    import characters
    characters.build(out, written, packed)
    return "characters"


def generate(out=OUT, only=(), jobs=None):
    """Runs the steps (all, or the named ones) in dependency order and returns their names."""
    steps = [s for s in STEPS if not only or s in only]
    unknown = [s for s in only if s not in STEPS and s != "files"]
    assert not unknown, f"no such step: {unknown} (steps: {', '.join(STEPS)}, files)"
    jobs = jobs or os.cpu_count() or 1
    if jobs == 1 or len(steps) == 1 and steps[0] != "characters":
        for s in sorted(steps, key=lambda s: s in NEEDS):
            run_step(s, out)
    elif steps:
        # Fork where the platform has it: verify.py runs at import, so a forkserver or spawn worker
        # (the default from Python 3.14) would run the checks again and never start.
        fork = mp.get_context("fork") if "fork" in mp.get_all_start_methods() else None
        with ProcessPoolExecutor(jobs, mp_context=fork) as pool:
            parts = 4 * jobs
            sheets = [pool.submit(character_sheets, out, i, parts) for i in range(parts)] \
                if "characters" in steps else []
            packs = [pool.submit(character_moves, i, parts) for i in range(parts)] if sheets else []
            waiting = {s: pool.submit(run_step, s, out) for s in steps if s not in NEEDS and s != "characters"}
            later = [s for s in steps if s in NEEDS]
            # Quick dependencies first.
            for s in sorted(later, key=lambda s: "characters" in NEEDS[s]):
                if "characters" in NEEDS[s] and sheets:
                    finish_characters(out, set().union(*(f.result() for f in sheets)),
                                      [f.result() for f in packs])
                    sheets = []
                for n in NEEDS[s]:
                    if n in waiting:
                        waiting[n].result()
                waiting[s] = pool.submit(run_step, s, out)
            if sheets:
                finish_characters(out, set().union(*(f.result() for f in sheets)), [f.result() for f in packs])
            for f in waiting.values():
                f.result()
    import redraw
    redraw.write_files(out)
    return steps


def main(args):
    jobs = next((int(a[2:]) for a in args if a.startswith("-j")), None)
    for name in generate(OUT, [a for a in args if not a.startswith("-")], jobs):
        print("built", name)
    if "--preview" in args:
        import preview_all
        preview_all.main(OUT, os.path.join(ROOT, "preview"))
        print("built preview")


if __name__ == "__main__":
    main(sys.argv[1:])
