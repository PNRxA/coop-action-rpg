"""The UI kit: the shared pieces every screen is built from (see docs/UI.md).

Writes `godot/assets/ui/kit/*.png` and `kit/kit.json` (9-slice margins). The panels, buttons and
tabs of `ui.py` / `ui2.py` stay the base; the kit adds what screens used to draw with ad-hoc flat
colours: list rows (normal / hover / selected), an inset (details) panel, a HUD strip (the
translucent backing of trackers and feeds), a toast / tracker frame, the onboarding hint card,
scrollbar track and grabber, and the focus ring.

Everything is built from the master palette, outlined in INK, with the gold accent reserved for
"this matters now" (focus, selected, toasts). Deterministic: no randomness.
"""
from __future__ import annotations

import json
import os

import numpy as np
from PIL import Image

import raster as R
from painter import Painter
from palette import *  # noqa: F401,F403


def _frame(w, h, fill, rim, top=None, bottom=None, corners=True, alpha=255):
    """A 1-px INK outline around a filled body with a 1-px rim; rounded corners."""
    p = Painter(w, h)
    body = p.rect(1, 1, w - 2, h - 2)
    if corners:
        for (x, y) in ((1, 1), (w - 2, 1), (1, h - 2), (w - 2, h - 2)):
            body[y, x] = False
    p.put(R.dilate(body) & ~body, INK)
    p.put(body, fill)
    edge = body & ~R.erode(body)
    p.put(edge, rim)
    if top is not None:
        p.put(edge & p.rect(0, 0, w, 2), top)
    if bottom is not None:
        p.put(p.rect(2, h - 3, w - 3, h - 3), bottom)
    if alpha < 255:
        a = p.rgba[..., 3]
        inner = R.erode(body)
        a[inner] = alpha
    return p.rgba


def row(state):
    """24x14 list row (margins 4): a quiet plate; hover lifts it, selected adds the gold rule."""
    fill, rim, top = {
        "normal": (NIGHT, DUSK, PLUM),
        "hover": (DUSK, PLUM, MAUVE),
        "selected": (DUSK, GOLD_D, GOLD),
    }[state]
    rgba = _frame(24, 14, fill, rim, top=top)
    if state == "selected":
        p = Painter(24, 14)
        p.rgba[:] = rgba
        # A gold tick on the left edge: selection reads without colour (shape + position).
        p.put(p.rect(2, 4, 3, 9), AMBER)
        rgba = p.rgba
    return rgba


def inset():
    """16x16 inset panel (margins 4): the details / description box inside a panel."""
    p = Painter(16, 16)
    b = p.rect(1, 1, 14, 14)
    p.put(R.dilate(b) & ~b, INK)
    p.put(b, hx("17121f"))
    p.put(b & ~R.erode(b), NIGHT)
    # Inner shadow on top and left (it sits below the panel surface).
    p.put(p.rect(2, 2, 13, 2) | p.rect(2, 2, 2, 13), hx("0f0b16"))
    for (x, y) in ((0, 0), (15, 0), (0, 15), (15, 15)):
        p.rgba[y, x] = 0
    return p.rgba


def hud_strip():
    """12x12 HUD backing (margins 3): translucent ink, no outline, so text reads over any zone."""
    p = Painter(12, 12)
    b = p.rect(0, 0, 11, 11)
    for (x, y) in ((0, 0), (11, 0), (0, 11), (11, 11)):
        b[y, x] = False
    p.put(b, (20, 14, 30, 150))
    p.put(p.rect(1, 0, 10, 0), (110, 90, 126, 150))
    return p.rgba


def toast():
    """20x16 toast / tracker frame (margins 5): dark plate, gold rim, notched corners."""
    p = Painter(20, 16)
    b = p.rect(1, 1, 18, 14)
    for (x, y) in ((1, 1), (18, 1), (1, 14), (18, 14)):
        b[y, x] = False
    p.put(R.dilate(b) & ~b, INK)
    p.put(b, (28, 21, 40, 235))
    edge = b & ~R.erode(b)
    p.put(edge, GOLD_D)
    p.put(edge & p.rect(0, 0, 20, 2), GOLD)
    p.put(p.px(3, 3) | p.px(16, 3), AMBER)
    return p.rgba


def hint():
    """24x20 onboarding hint card (margins 6): the toast plate with a lantern-teal rim, so
    "learn this" reads apart from "this happened" (gold)."""
    p = Painter(24, 20)
    b = p.rect(1, 1, 22, 18)
    for (x, y) in ((1, 1), (22, 1), (1, 18), (22, 18)):
        b[y, x] = False
    p.put(R.dilate(b) & ~b, INK)
    p.put(b, (24, 22, 40, 240))
    edge = b & ~R.erode(b)
    p.put(edge, TEAL)
    p.put(edge & p.rect(0, 0, 24, 2), CYAN)
    # A small lantern glyph in the top-left corner.
    p.put(p.rect(3, 3, 4, 3), AQUA)
    p.put(p.rect(3, 4, 4, 5), CYAN)
    return p.rgba


def scroll_track():
    """6x12 scrollbar track (margins 2 / 3)."""
    p = Painter(6, 12)
    b = p.rect(1, 0, 4, 11)
    p.put(b, (15, 11, 22, 200))
    p.put(p.rect(1, 0, 1, 11), NIGHT)
    return p.rgba


def scroll_grabber(hover):
    """6x12 scrollbar grabber (margins 2 / 3)."""
    p = Painter(6, 12)
    b = p.rect(1, 1, 4, 10)
    p.put(R.dilate(b) & ~b & p.rect(0, 0, 5, 11), INK)
    p.put(b, LILAC if hover else MAUVE)
    p.put(p.rect(2, 2, 2, 9), MIST if hover else LILAC)
    return p.rgba


def focus_ring():
    """12x12 focus ring (margins 4): a 1-px gold line with brighter corners, drawn over the
    control (no fill). Shape, not colour alone: the corners are thicker than the sides."""
    p = Painter(12, 12)
    ring = p.rect(0, 0, 11, 11) & ~p.rect(1, 1, 10, 10)
    for (x, y) in ((0, 0), (11, 0), (0, 11), (11, 11)):
        ring[y, x] = False
    p.put(ring, AMBER)
    corners = (p.rect(1, 1, 2, 1) | p.rect(1, 1, 1, 2) | p.rect(9, 1, 10, 1) | p.rect(10, 1, 10, 2)
               | p.rect(1, 10, 2, 10) | p.rect(1, 9, 1, 10) | p.rect(9, 10, 10, 10) | p.rect(10, 9, 10, 10))
    p.put(corners, CREAM)
    return p.rgba


PIECES = {
    # name: (builder, margins [l, t, r, b], note)
    "row_normal": (lambda: row("normal"), [4, 4, 4, 4], "list row"),
    "row_hover": (lambda: row("hover"), [4, 4, 4, 4], "list row under the mouse / focus"),
    "row_selected": (lambda: row("selected"), [4, 4, 4, 4], "the chosen row (gold rule + tick)"),
    "inset": (inset, [4, 4, 4, 4], "details / description box"),
    "hud_strip": (hud_strip, [3, 3, 3, 3], "translucent HUD backing (trackers, feed)"),
    "toast": (toast, [5, 5, 5, 5], "toasts, the world-event tracker and results"),
    "hint": (hint, [6, 6, 6, 6], "onboarding hint card"),
    "scroll_track": (scroll_track, [2, 3, 2, 3], "scrollbar track"),
    "scroll_grabber": (lambda: scroll_grabber(False), [2, 3, 2, 3], "scrollbar grabber"),
    "scroll_grabber_hover": (lambda: scroll_grabber(True), [2, 3, 2, 3], "grabber under the mouse"),
    "focus": (focus_ring, [4, 4, 4, 4], "focus ring (no fill)"),
}


def build(out_root):
    d = os.path.join(out_root, "ui", "kit")
    os.makedirs(d, exist_ok=True)
    meta = {"nine_slice": {}}
    for name, (fn, margins, note) in PIECES.items():
        rgba = np.asarray(fn(), dtype=np.uint8)
        Image.fromarray(rgba, "RGBA").save(os.path.join(d, name + ".png"))
        meta["nine_slice"][name] = {"path": f"res://assets/ui/kit/{name}.png", "margins": margins, "note": note}
    with open(os.path.join(d, "kit.json"), "w") as f:
        json.dump(meta, f, indent=1, sort_keys=True)
        f.write("\n")
