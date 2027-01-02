"""Weapon moves: attack animations of one weapon class each, and the packs the game reads them from.

The base sheets (`rig.ANIMS`) hold what everybody does, with one plain slash per direction. A class
with an entry in `moves_poses.MOVES` has its own blows instead: a few cells (`Pose`) and rows that
play them, each frame for its own time.

    MOVES[class] = (cells, rows)
    cells = {name: Pose}                                      up to 6 x 5 of them
    rows  = {row: (strike, [(cell, seconds), ...])}           strike = index of the frame that hits

Rows: `side` (first swing), `side_b` (every other one), `finish` (last swing of a combo, charged
blows), `up`, `down`, and `air_` + any of them for the same blow off the ground. What a class leaves
out falls back: `side_b` to `side`, `finish` to those two in turn, `air_x` to `x`. `side`, `up` and `down`
must exist. BACK: side rows that come from below (the arc is drawn upside down).

Times are the simulation's (`logic/movement.rs`): a blow is live from the press for ACTIVE s, so its
striking frame has to show by STRIKE_BY; whatever comes after SWING s is only seen standing still.

The swing's effect begins with the striking frame, never before: weapon, body and smear are one movement.

Files: `characters/moves/<class>.pack`, all layers' variants for one class: `LBMOVES1`, the
length of a JSON index (u32, little endian), the index `{"rows": n, "files": {stem: [offset, length]}}`
(offsets from the end of the index) and the PNGs, each 6 cells wide like the base sheets. A weapon's
art is only in the pack of its own class. The game reads only the class a look carries.

    python3 tools/artgen/moves.py hammer        # draw one class's pack again (all: no argument)
    python3 tools/artgen/moves_preview.py ...   # look at it first
"""
from __future__ import annotations

import io
import json
import math
import os
import struct

import numpy as np
from PIL import Image

import rig
from rig import Pose

MAGIC = b"LBMOVES1"
ACTIVE, SWING, STRIKE_BY = 0.12, 0.26, 0.056
ROWS = ("side", "side_b", "finish", "up", "down")
ROWS = ROWS + tuple("air_" + r for r in ROWS if r != "down")


def table():
    """{class: (cells, rows)}, checked."""
    import moves_poses
    for cls, (cells, rows) in moves_poses.MOVES.items():
        assert len(cells) <= rig.COLS * 5, f"{cls}: {len(cells)} cells"
        assert {"side", "up", "down"} <= set(rows) <= set(ROWS), f"{cls}: {sorted(rows)}"
        used = set()
        for name, (strike, frames) in rows.items():
            at = sum(s for _, s in frames[:strike])
            assert at <= STRIKE_BY, f"{cls}.{name}: strikes after {at:.3f} s"
            assert at + frames[strike][1] >= ACTIVE - 0.02, f"{cls}.{name}: the striking frame is gone too early"
            assert sum(s for _, s in frames) >= SWING, f"{cls}.{name}: shorter than the swing"
            used |= {c for c, _ in frames}
        assert used == set(cells), f"{cls}: unused or unknown cells {used ^ set(cells)}"
    return moves_poses.MOVES


def height(cls):
    """Rows of cells in the class's sheets."""
    return -(-len(table()[cls][0]) // rig.COLS)


def frames(cls):
    """Yield (row, col, name, Skeleton) of every cell."""
    for i, (name, p) in enumerate(table()[cls][0].items()):
        yield i // rig.COLS, i % rig.COLS, name, rig.build(p)


# Classes that thrust: their effect is a line out of the hand, not an arc about the body.
THRUSTS = ("spear", "dagger")


def effect(cls, row, pose, back):
    """How the swing's effect hangs on the striking pose. `lead`: how much of it has happened by then (an arc
    that ends low is full once the weapon is below the level, else it has got as far as the level); `off`: how
    far beside its usual line a thrust is."""
    out, sk, row = {}, rig.build(pose), row.removeprefix("air_")
    if cls in THRUSTS:
        dx, dy = round(sk.hand_f[0] - 24.5), round(sk.hand_f[1] - 28.5)
        out["off"] = [dx, 0] if row in ("up", "down") else [0, dy]
    elif row not in ("up", "down") and (sk.weapon_dir > 91 if back else sk.weapon_dir < 89):
        out["lead"] = round(1 / 18, 4)                                        # one picture of `vfx/slash_*`
    return out


def manifest():
    """The `moves` entry of anim.json."""
    import moves_poses
    out = {}
    for cls, (cells, rows) in table().items():
        at = {n: i for i, n in enumerate(cells)}
        out[cls] = {"rows": height(cls), "moves": {
            n: {"strike": strike, "cells": [at[c] for c, _ in fr], "secs": [s for _, s in fr],
                **effect(cls, n, cells[fr[strike][0]], n.removeprefix("air_") in moves_poses.BACK.get(cls, ())),
                **({"back": True} if n.removeprefix("air_") in moves_poses.BACK.get(cls, ()) else {})}
            for n, (strike, fr) in rows.items()}}
    return out


def png(a):
    """RGBA pixels as a PNG, with a palette where 256 colours do (a third of the size)."""
    a = a.copy()
    flat = a.reshape(-1, 4)
    colours, index = np.unique(flat, axis=0, return_inverse=True)
    out = io.BytesIO()
    if len(colours) > 256:
        Image.fromarray(a, "RGBA").save(out, "PNG", optimize=True)
    else:
        im = Image.fromarray(index.reshape(a.shape[:2]).astype(np.uint8), "P")
        im.putpalette(colours[:, :3].tobytes())
        im.save(out, "PNG", optimize=True, transparency=bytes(colours[:, 3]))
    return out.getvalue()


def pack(path, rows, files):
    """files = {stem: PNG bytes}"""
    index, at = {}, 0
    for stem in sorted(files):
        index[stem] = [at, len(files[stem])]
        at += len(files[stem])
    head = json.dumps({"rows": rows, "files": index}, separators=(",", ":")).encode()
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "wb") as f:
        f.write(MAGIC + struct.pack("<I", len(head)) + head + b"".join(files[s] for s in sorted(files)))


def unpack(path):
    """(rows, {stem: RGBA array}) of a pack."""
    with open(path, "rb") as f:
        data = f.read()
    assert data[:8] == MAGIC, path
    n = struct.unpack("<I", data[8:12])[0]
    head = json.loads(data[12:12 + n])
    return head["rows"], {stem: np.array(Image.open(io.BytesIO(data[12 + n + a:12 + n + a + k])).convert("RGBA"))
                          for stem, (a, k) in head["files"].items()}


# --- posing by hands -------------------------------------------------------------------------
def _reach(sh, to, bend):
    """(upper, forearm, length factor) of an arm whose hand is at `to`; the elbow lies on the side
    `bend` (+1: behind or below the line from shoulder to hand, -1: the other)."""
    l1, l2 = rig.UPPER_ARM, rig.FOREARM
    d = math.dist(sh, to)
    k = max(1.0, d / (l1 + l2 - 0.1))
    l1, l2 = l1 * k, l2 * k
    d = max(d, abs(l1 - l2) + 0.05)
    a = math.acos(max(-1.0, min(1.0, (l1 * l1 + d * d - l2 * l2) / (2 * l1 * d))))
    u = math.atan2(to[1] - sh[1], to[0] - sh[0]) + bend * a
    el = (sh[0] + math.cos(u) * l1, sh[1] + math.sin(u) * l1)
    deg = lambda p, q: round(math.degrees(math.atan2(q[0] - p[0], q[1] - p[1])), 4)
    return deg(sh, el), deg(el, to), round(k, 6)


def hold(weapon, hand, far=None, grip=None, bend=(1, 1), edge=None, **body):
    """A pose given by its hands (cell coordinates). `far`: where the far hand is, or `grip`: how far
    along the weapon it holds on (+ towards the head, - towards the butt)."""
    import poses
    weapon = min(poses.CLEAN, key=lambda a: (abs(a - weapon), a))
    sk = rig.build(Pose(**body))
    hand = (math.floor(hand[0]) + 0.5, math.floor(hand[1]) + 0.5)
    if grip is not None:
        r = math.radians(weapon)
        far = (hand[0] + math.sin(r) * grip, hand[1] + math.cos(r) * grip)
    f = _reach(sk.sh_f, hand, bend[0])
    b = _reach(sk.sh_b, far, bend[1])
    return poses.pose(**body, arm_f=f[:2], arm_b=b[:2], reach=(f[2], b[2]), weapon=weapon,
                      both=grip is not None, edge=edge)


def main(classes):
    """Writes the packs of `classes` (default: all) and the manifest: quicker than `generate.py characters`."""
    from concurrent.futures import ProcessPoolExecutor

    import characters as CH
    root = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "godot", "assets", "characters")
    jobs = [j for j in CH.move_jobs() if not classes or j[0] in classes]
    packs = {}
    with ProcessPoolExecutor(os.cpu_count()) as pool:
        for part in pool.map(CH.move_art, [jobs[i::32] for i in range(32)]):
            for cls, files in part.items():
                packs.setdefault(cls, {}).update(files)
    for cls, files in packs.items():
        pack(os.path.join(root, "moves", cls + ".pack"), height(cls), files)
        print(cls, len(files), "files", sum(map(len, files.values())) // 1024, "KB")
    with open(os.path.join(root, "anim.json")) as f:
        anim = json.load(f)
    anim["moves"] = manifest()
    with open(os.path.join(root, "anim.json"), "w") as f:
        json.dump(anim, f, indent=2)


if __name__ == "__main__":
    import sys
    main(sys.argv[1:])
