"""UI: the icon atlas (drawn in `redraw/icons_*.py`), health pips, 9-slice panel/button, slot frame, cursor."""
from __future__ import annotations

import json
import math
import os

import numpy as np
from PIL import Image

import raster as R
import redraw
import ui2 as _ui2
from icon_names import ICONS
from painter import Painter, ramp
from palette import *  # noqa: F401,F403

RED_R = ramp(EMBER_D, RUST, RED, hx("ee8a6e"), CREAM)


def health_pip(full):
    p = Painter(12, 12)
    heart = p.ell(4, 4.6, 2.7, 2.7) | p.ell(8, 4.6, 2.7, 2.7) | p.poly([(1.4, 5.5), (10.6, 5.5), (6, 10.8)])
    if full:
        p.seg(heart, RED_R, details=[(p.px(3, 3) | p.px(3, 4) | p.px(4, 3), 6)])
    else:
        p.put(R.dilate(heart) & ~heart, INK)
        p.put(heart, NIGHT)
        p.put(heart & ~R.erode(heart), DUSK)
    return p.rgba


def panel(kind, state="normal"):
    """9-slice sources. panel: 24x24 margin 6. button: 24x16 margin 5."""
    if kind == "panel":
        w, h = 24, 24
        fill, rim, hi = DUSK, PLUM, MAUVE
    else:
        w, h = 24, 16
        fill, rim, hi = {"normal": (PLUM, MAUVE, LILAC), "hover": (MAUVE, LILAC, MIST),
                         "pressed": (DUSK, PLUM, MAUVE)}[state]
    p = Painter(w, h)
    body = p.rect(1, 1, w - 2, h - 2)
    # rounded corners
    for (x, y) in ((1, 1), (w - 2, 1), (1, h - 2), (w - 2, h - 2)):
        body[y, x] = False
    p.put(R.dilate(body) & ~body, INK)
    p.put(body, fill)
    inner = R.erode(body)
    edge = body & ~inner
    p.put(edge, rim)
    top = edge & p.rect(0, 0, w, 2)
    p.put(top, hi)
    if kind == "panel":
        # gold corner rivets + inner bevel line
        for (x, y) in ((3, 3), (w - 4, 3), (3, h - 4), (w - 4, h - 4)):
            p.put(p.px(x, y), GOLD)
        p.put(p.rect(2, h - 3, w - 3, h - 3), NIGHT)
    else:
        if state == "pressed":
            p.put(p.rect(2, 2, w - 3, 2), NIGHT)
        else:
            p.put(p.rect(2, h - 3, w - 3, h - 3), DUSK if state == "normal" else PLUM)
    return p.rgba


def slot_frame(selected=False):
    p = Painter(20, 20)
    b = p.rect(1, 1, 18, 18)
    p.put(R.dilate(b) & ~b, INK)
    p.put(b, NIGHT)
    p.put(b & ~R.erode(b), PLUM if not selected else AMBER)
    p.put(p.rect(2, 2, 17, 2) | p.rect(2, 2, 2, 17), hx("1e1830"))
    for (x, y) in ((0, 0), (19, 0), (0, 19), (19, 19)):
        p.rgba[y, x] = 0
    return p.rgba


def cursor(f):
    """24x24 selector brackets (fits around a 20x20 slot), 2 frames pulse."""
    p = Painter(24, 24)
    o = f
    col = AMBER if f == 0 else CREAM
    for sx, sy in ((0, 0), (1, 0), (0, 1), (1, 1)):
        x0 = o if sx == 0 else 23 - o
        y0 = o if sy == 0 else 23 - o
        dx = 1 if sx == 0 else -1
        dy = 1 if sy == 0 else -1
        arm = R.empty(24, 24)
        for k in range(5):
            arm[y0, x0 + dx * k] = True
            arm[y0 + dy * k, x0] = True
            arm[y0 + dy, x0 + dx * k] = True if k < 4 else arm[y0 + dy, x0 + dx * k]
            arm[y0 + dy * k, x0 + dx] = True if k < 4 else arm[y0 + dy * k, x0 + dx]
        p.put(R.dilate(arm) & ~arm, INK)
        p.put(arm, col)
    return p.rgba


def pointer():
    p = Painter(16, 16)
    m = p.poly([(1, 1), (1, 12), (4, 9.5), (6.5, 14), (8.5, 13), (6.5, 8.5), (10.5, 8.5)])
    p.seg(m, ramp(GOLD_D, GOLD, AMBER, CREAM, WHITE), top=1, bottom=1, back=0)
    return p.rgba


def build(out_root):
    d = os.path.join(out_root, "ui")
    os.makedirs(d, exist_ok=True)
    cols = 8
    rows = math.ceil(len(ICONS) / cols)
    sheet = np.zeros((rows * 16, cols * 16, 4), dtype=np.uint8)
    meta = {"icons": {"sheet": "res://assets/ui/icons.png", "cell": [16, 16], "columns": cols, "items": []}}
    new = redraw.tables()["ICONS"]
    assert set(new) == {k for k, _ in ICONS}, f"icon_names.py and redraw/icons_*.py differ: {sorted(set(new) ^ {k for k, _ in ICONS})}"
    for i, (key, name) in enumerate(ICONS):
        r, c = divmod(i, cols)
        sheet[r * 16:(r + 1) * 16, c * 16:(c + 1) * 16] = redraw.pixels(new[key]())
        meta["icons"]["items"].append({"id": key, "name": name, "atlas": [c, r]})
    Image.fromarray(sheet, "RGBA").save(os.path.join(d, "icons.png"))
    singles = {
        "health_pip_full": health_pip(True), "health_pip_empty": health_pip(False),
        "panel": panel("panel"), "button_normal": panel("button", "normal"),
        "button_hover": panel("button", "hover"), "button_pressed": panel("button", "pressed"),
        "slot": slot_frame(False), "slot_selected": slot_frame(True),
        "selector_0": cursor(0), "selector_1": cursor(1), "pointer": pointer(),
    }
    for k, v in singles.items():
        Image.fromarray(v, "RGBA").save(os.path.join(d, k + ".png"))
    for k in ("headgear", "top", "bottom", "cape", "weapon", "accessory"):
        singles[f"slot_placeholder_{k}"] = _ui2.slot_placeholder(k)
    for r in _ui2.RARITY:
        singles[f"slot_{r}"] = _ui2.slot_rarity(r)
    singles["bar_frame"] = _ui2.bar_frame()
    for k in ("xp", "hp", "mana"):
        singles[f"bar_fill_{k}"] = _ui2.bar_fill(k)
    singles["tab_active"] = _ui2.tab(True)
    singles["tab_inactive"] = _ui2.tab(False)
    singles["tooltip"] = _ui2.tooltip()
    singles["nameplate"] = _ui2.nameplate()
    singles["party_frame"] = _ui2.party_frame()
    singles["menu_background"] = _ui2.menu_background(out_root)
    for k in list(singles)[11:]:
        Image.fromarray(singles[k], "RGBA").save(os.path.join(d, k + ".png"))
    meta["nine_slice"] = {"panel": {"path": "res://assets/ui/panel.png", "margins": [6, 6, 6, 6]},
                          "button_normal": {"path": "res://assets/ui/button_normal.png", "margins": [5, 5, 5, 5]},
                          "button_hover": {"path": "res://assets/ui/button_hover.png", "margins": [5, 5, 5, 5]},
                          "button_pressed": {"path": "res://assets/ui/button_pressed.png", "margins": [5, 5, 5, 5],
                                             "content_offset": [0, 1]}}
    meta["misc"] = {"health_pip_full": "12x12", "health_pip_empty": "12x12", "slot": "20x20 inventory slot",
                    "slot_selected": "20x20", "selector_0/1": "24x24 pulse frames, centre on slot",
                    "pointer": "16x16 mouse cursor, hotspot (1,1)"}
    meta["nine_slice"].update({
        "bar_frame": {"path": "res://assets/ui/bar_frame.png", "margins": [3, 3, 3, 3],
                      "note": "fill interior (4px tall) with bar_fill_* tiled horizontally"},
        "tab_active": {"path": "res://assets/ui/tab_active.png", "margins": [4, 4, 4, 2]},
        "tab_inactive": {"path": "res://assets/ui/tab_inactive.png", "margins": [4, 5, 4, 2]},
        "tooltip": {"path": "res://assets/ui/tooltip.png", "margins": [4, 4, 4, 4]},
        "nameplate": {"path": "res://assets/ui/nameplate.png", "margins": [4, 4, 4, 4]}})
    meta["slots"] = {"placeholders": {k: f"res://assets/ui/slot_placeholder_{k}.png" for k in
                                      ("headgear", "top", "bottom", "cape", "weapon", "accessory")},
                     "rarity_frames": {r: f"res://assets/ui/slot_{r}.png" for r in _ui2.RARITY},
                     "rarity_colours": {r: "#%02x%02x%02x" % c[1][:3] for r, c in _ui2.RARITY.items()}}
    meta["bars"] = {"frame": "res://assets/ui/bar_frame.png",
                    "fills": {k: f"res://assets/ui/bar_fill_{k}.png" for k in ("xp", "hp", "mana")}, "fill_tile": [8, 4]}
    meta["party_frame"] = {"path": "res://assets/ui/party_frame.png", "size": [80, 24], "portrait_rect": [3, 3, 18, 18],
                           "name_rect": [24, 4, 52, 6], "hp_rect": [24, 12, 52, 4], "mana_rect": [24, 17, 52, 4]}
    meta["menu_background"] = {"path": "res://assets/ui/menu_background.png", "size": [640, 360],
                               "note": "left ~260px kept dark for menu buttons; no logo"}
    meta["icon_note"] = "Icons are full colour in a default dye; engine may modulate cloth items to match dye."
    with open(os.path.join(d, "ui.json"), "w") as f:
        json.dump(meta, f, indent=2)
