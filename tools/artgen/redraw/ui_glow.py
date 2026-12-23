"""The glow meter of the focuses on the HUD (docs/MAGIC.md): it sits where the quiver of a ranged weapon does.

`frame` is the whole empty meter: iron up to 60 %, then the gold band (brass rails, a tick where it starts, a tinted
well) and a red, notched tip at 100 %. The three fills are drawn in the same place of a cell of their own: cut the
`inner` rectangle of one to the glow's width and lay it over the frame. A state is told by its shape too: `fill` is
smooth, `fill_bright` carries a white core line, `fill_out` is broken into cold slabs. Below them the lights a caster
has out: `on` is the thing itself, `off` a hollow outline.
"""
from __future__ import annotations

import artkit as kit
from artkit import BOARD, BRASS, CRIMSON, EMBER, GOLD, INK, IRON, Spr
from redraw.fx_magic import MOTH, SOOT, THREAD

R = kit.R
SIZE = (56, 10)
INNER = (3, 3, 50, 4)                                      # x, y, w, h of the fill inside a meter cell
GOLD_FROM, GOLD_TO = 0.6, 1.0
BARS = ("frame", "fill", "fill_bright", "fill_out")
LIGHT = (8, 8)
LIGHTS = ("wisp", "knot", "coal")
STATES = ("on", "off")
X0, Y0, X1, Y1 = INNER[0], INNER[1], INNER[0] + INNER[2] - 1, INNER[1] + INNER[3] - 1
BAND = X0 + round(INNER[2] * GOLD_FROM)                    # first pixel column of the gold band


def frame():
    s = Spr(*SIZE)
    s.put(s.rect(1, 0, 54, 9) | s.rect(0, 1, 55, 8), INK)
    s.put(s.rect(1, 1, BAND - 2, 8), IRON[2])
    s.put(s.rect(1, 1, BAND - 2, 1), IRON[4])
    s.put(s.rect(BAND, 1, 54, 8), BRASS[3])
    s.put(s.rect(BAND, 1, 54, 1), BRASS[4])
    s.put(s.rect(BAND, 8, 54, 8), BRASS[2])
    s.put(s.rect(X0 - 1, Y0 - 1, X1 + 1, Y1 + 1), INK)
    s.put(s.rect(X0, Y0, X1, Y1), BOARD[1])
    s.put(s.rect(BAND, Y0, X1, Y1), GOLD[1])
    s.put(s.rect(BAND - 1, 0, BAND, 1) | s.rect(BAND - 1, 8, BAND, 9), BRASS[5])     # the ticks where gold begins
    s.put(s.rect(X1 - 1, Y0, X1, Y1), CRIMSON[2])                                     # and where it ends badly
    s.put(s.rect(X1 + 1, 1, 54, 8) | s.rect(X1 - 1, 1, 54, 1) | s.rect(X1 - 1, 8, 54, 8), CRIMSON[3])
    s.put(s.rect(54, 4, 55, 5), INK)
    return s


def fill(kind):
    s = Spr(*SIZE)
    rows = {"fill": (EMBER[4], EMBER[3], EMBER[3], EMBER[2]), "fill_bright": (GOLD[4], GOLD[5], GOLD[5], GOLD[3]),
            "fill_out": (IRON[4], IRON[3], IRON[3], IRON[2])}[kind]
    for i, col in enumerate(rows):
        s.put(s.rect(X0, Y0 + i, X1, Y0 + i), col)
    if kind == "fill_out":
        for x in range(X0 + 4, X1, 5):
            s.put(s.rect(x, Y0, x, Y1), IRON[0])
    return s


ART = {
    "wisp": ("........", ".ll..ll.", ".lgWWgl.", ".ggWWgg.", "..gWWg..", ".ggWWgg.", ".g.gg.g.", "........"),
    "knot": ("........", ".dd..dd.", "..dddd..", "..dggd..", "..dggc..", "..dccc..", ".dd..cc.", "........"),
    "coal": ("........", "...ee...", "..eyye..", ".seywys.", ".seyyes.", ".sseess.", "..ssss..", "........"),
}
KEY = {"W": MOTH[5], "l": MOTH[4], "g": MOTH[3], "s": SOOT[3], "e": EMBER[3], "y": EMBER[4], "w": EMBER[5]}
THREADS = {"d": THREAD[3], "c": THREAD[2], "g": GOLD[4]}


def light(kind, state):
    s = Spr(*LIGHT)
    s.stamp(ART[kind], 0, 0, THREADS if kind == "knot" else KEY)
    body = s.alpha.copy()
    if state == "off":
        s.put(body, IRON[3])
        s.put(R.erode(body), INK)
    s.outline(INK)
    return s


def sheet():
    out = Spr(SIZE[0], SIZE[1] * len(BARS) + LIGHT[1] * len(LIGHTS))
    for i, k in enumerate(BARS):
        out.over(frame() if k == "frame" else fill(k), 0, i * SIZE[1])
    for r, k in enumerate(LIGHTS):
        for c, state in enumerate(STATES):
            out.over(light(k, state), c * LIGHT[0], SIZE[1] * len(BARS) + r * LIGHT[1])
    return out


def manifest():
    """Its entry in ui.json. Every rectangle is [x, y, w, h]; `rects` and `lights.rects` are places in the sheet."""
    top = SIZE[1] * len(BARS)
    return {"path": "res://assets/ui/hud_glow.png",
            "size": list(SIZE), "inner": list(INNER), "gold_band": [GOLD_FROM, GOLD_TO],
            "rects": {k: [0, i * SIZE[1], *SIZE] for i, k in enumerate(BARS)},
            "lights": {"size": list(LIGHT),
                       "rects": {k: {s: [c * LIGHT[0], top + r * LIGHT[1], *LIGHT] for c, s in enumerate(STATES)}
                                 for r, k in enumerate(LIGHTS)}},
            "note": "draw rects.frame, then of a fill only the part `inner` (offset into its rect) cut to glow/100 of its width"}


FILES = {"ui/hud_glow.png": sheet}
