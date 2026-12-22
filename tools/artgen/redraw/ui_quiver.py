"""The quiver of the ranged weapons on the HUD (docs/RANGED.md): one 8x12 cell per shot, standing upright.

Rows are the families' ammunition, columns the states. A state is told by its shape: `full` is the whole
shot, `empty` a hollow iron outline, `last` (the finisher) wears brass and two sparks at its shoulders, `filling` has its
lower half back and an outline above it.
"""
from __future__ import annotations

import artkit as kit
from artkit import BONE, BRASS, GOLD, INK, IRON, LEATHER, STEEL, TEAL, Spr
from redraw.fx_kit import DUST

R = kit.R
CELL = (8, 12)
ROWS = ("arrow", "bolt", "stone")
COLUMNS = ("full", "empty", "last", "filling")
ART = {
    "arrow": ("...WW...",
              "..lWWm..",
              ".llWWmm.",
              "...ss...",
              "...sd...",
              "...sd...",
              "...sd...",
              ".T.sd.t.",
              ".TTsdtt.",
              ".TTsdtt."),
    "bolt": ("..lWWm..",
             ".lWWWWm.",
             ".lWWWWm.",
             "..lWWm..",
             "..sddk..",
             "..sddk..",
             ".Tsddkt.",
             ".Tsddkt.",
             ".Tsddkt.",
             "..sddk.."),
    "stone": ("........",
              "........",
              "...lWW..",
              "..slWWW.",
              ".sslWWW.",
              ".sslcWl.",
              ".dsslcl.",
              "..dssl..",
              "........",
              "........"),
}
PLAIN = {"W": STEEL[5], "l": STEEL[4], "m": STEEL[3], "s": BONE[4], "d": BONE[3], "k": LEATHER[4], "T": TEAL[4], "t": TEAL[3]}
STONES = {"W": DUST[5], "l": DUST[4], "s": DUST[3], "d": DUST[2], "c": TEAL[3]}
LAST = {"W": GOLD[5], "l": GOLD[4], "m": GOLD[3], "s": GOLD[4], "d": GOLD[3], "k": GOLD[2], "T": GOLD[4], "t": GOLD[2], "c": BRASS[2]}


def cell(row, state):
    s = Spr(*CELL)
    s.stamp(ART[row], 0, 1, LAST if state == "last" else STONES if row == "stone" else PLAIN)
    body = s.alpha.copy()
    if state in ("empty", "filling"):
        hollow = body if state == "empty" else body & s.rect(0, 0, 7, 5)
        s.put(hollow, INK)
        s.put(hollow & ~(R.erode(body) if row != "arrow" else R.empty(*CELL)), IRON[3])
        if state == "filling":                              # the level it has reached
            s.put(body & s.rect(0, 6, 7, 6), TEAL[5])
    s.outline(INK)
    if state == "last":
        for x, y in {"arrow": ((0, 1), (7, 1)), "bolt": ((0, 1), (7, 1)), "stone": ((1, 2), (7, 2))}[row]:
            s.put(s.rect(x, y - 1, x, y + 1), GOLD[5])
    return s


def sheet():
    return kit.pack([[cell(r, c) for c in COLUMNS] for r in ROWS], CELL, len(COLUMNS))


def manifest():
    """Its entry in ui.json."""
    return {"path": "res://assets/ui/hud_quiver.png", "cell": list(CELL), "rows": {k: i for i, k in enumerate(ROWS)},
            "columns": {k: i for i, k in enumerate(COLUMNS)}}


FILES = {"ui/hud_quiver.png": sheet}
