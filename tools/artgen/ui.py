"""UI: 16x16 item icons, health pips, 9-slice panel/button, slot frame, cursor."""
from __future__ import annotations

import json
import math
import os

import numpy as np
from PIL import Image

import raster as R
import redraw
from painter import Painter, ramp
from palette import *  # noqa: F401,F403

STEEL_R = ramp(STEEL_D, STEEL_D, STEEL, STEEL_L, WHITE)
GOLD_R = ramp(GOLD_D, GOLD_D, GOLD, GOLD_L, CREAM)
WOOD_R = ramp(WOOD_D, WOOD_D, WOOD, WOOD_L, CREAM)
LEATH_R = ramp(EARTH_D, EARTH, EARTH_L, WOOD_L, CREAM)
CRYS_R = ramp(TEAL_D, TEAL, CYAN, AQUA, WHITE)
BLUE_R = ramp(hx("1e2f5a"), hx("2b4785"), hx("3f6fb0"), hx("78a6da"), hx("c4dcf5"))
RED_R = ramp(EMBER_D, RUST, RED, hx("ee8a6e"), CREAM)
GREEN_R = ramp(MOSS_D, MOSS, LEAF, LIME, SPRING)
PURP_R = ramp(NIGHT, DUSK, hx("6a4a98"), hx("9a7ac8"), MIST)
CLOTH_R = ramp(EARTH_D, hx("5a4238"), hx("8a6a50"), hx("b8946a"), CREAM)
STONE_R = ramp(STONE_D, STONE, STONE_L, STONE_LL, MIST)


def icon(name):
    import ui2
    import econ_art
    import kit_art
    import skill_art
    import prof_art
    import gale_icons
    import tide_icons
    for key, _, fn in (ui2.NEW_ICONS + econ_art.ICONS + kit_art.ICONS + skill_art.ICONS + prof_art.ICONS
                       + gale_icons.ICONS + tide_icons.ICONS):
        if key == name:
            return ui2._icon(fn)
    p = Painter(16, 16)
    if name == "weapon_01":   # shortblade, diagonal
        p.seg(p.taper((6, 10), (13, 3), 1.2, 0.8), STEEL_R, details=[(p.line((7, 9), (12, 4)), 6)])
        p.seg(p.cap((3.5, 7.5), (8.5, 12.5), 0.8), GOLD_R)
        p.seg(p.cap((3, 13), (5, 11), 0.8), LEATH_R)
        p.seg(p.ell(2.5, 13.5, 1, 1), GOLD_R)
    elif name == "weapon_02":  # longblade
        p.seg(p.taper((5, 11), (14, 2), 1.3, 0.7), STEEL_R, details=[(p.line((6, 10), (13, 3)), 6)])
        p.seg(p.cap((2.5, 8.5), (7.5, 13.5), 0.8), GOLD_R)
        p.seg(p.cap((2.5, 13.5), (4.5, 11.5), 0.8), LEATH_R)
        p.seg(p.ell(2, 14, 1.1, 1.1), CRYS_R)
    elif name == "weapon_03":  # maul
        p.seg(p.cap((2.5, 13.5), (10, 6), 0.9), WOOD_R)
        head = p.poly([(7, 2.5), (13.5, 9), (10.5, 12), (4, 5.5)])
        p.seg(head, STEEL_R, details=[(p.line((6, 6), (10, 10)), 3)])
        p.put(p.line((8, 4), (12, 8)), GOLD)
    elif name == "headgear_01":  # cap
        p.seg(p.ell(7, 9, 5.5, 4.5) & p.rect(0, 0, 15, 10), RED_R)
        p.seg(p.poly([(8, 9), (15, 9.5), (14.5, 11.5), (8, 11)]), RED_R)
        p.put(p.line((2, 8), (12, 8)), RUST)
        p.seg(p.taper((4, 6), (1, 2), 1.2, 0.4), ramp(GOLD_D, AMBER, AMBER, CREAM, WHITE))
    elif name == "headgear_02":  # witch hat
        p.seg(p.poly([(3.5, 12), (12, 12), (9, 5), (12.5, 1.5), (6, 4)]), PURP_R)
        p.seg(p.ell(8, 12.5, 7, 1.8), PURP_R)
        p.put(p.line((5, 10), (11, 10)), NIGHT)
        p.put(p.px(8, 10), GOLD_L)
    elif name == "headgear_03":  # horned helm
        p.seg(p.taper((4, 8), (1.5, 2), 1.4, 0.4), ramp(LILAC, MIST, BONE, WHITE, WHITE))
        p.seg(p.taper((12, 8), (14.5, 2), 1.4, 0.4), ramp(LILAC, MIST, BONE, WHITE, WHITE))
        dome = p.ell(8, 10, 5, 5) & p.rect(0, 0, 15, 14)
        p.seg(dome, STEEL_R, details=[(p.line((8, 5), (8, 14)), 5), (p.rect(5, 10, 11, 11), 2)])
        p.put(p.rect(7, 10, 9, 14), STEEL_L)
    elif name == "top_01":  # tunic
        body = p.poly([(4, 3), (12, 3), (15, 7), (12.5, 8), (12, 14), (4, 14), (3.5, 8), (1, 7)])
        p.seg(body, BLUE_R, details=[(p.rect(4, 10, 12, 10), 2)])
        p.put(p.px(8, 10), GOLD_L)
        p.put(p.line((7, 3), (8, 5)) | p.line((8, 5), (9, 3)), hx("1e2f5a"))
    elif name == "top_02":  # jacket
        body = p.poly([(4, 2.5), (12, 2.5), (15, 13), (12, 13.5), (11.5, 8), (11.5, 15), (4.5, 15),
                       (4.5, 8), (4, 13.5), (1, 13)])
        p.seg(body, GREEN_R, details=[(p.line((8, 3), (8, 15)), 2)])
        p.put(p.rect(6, 2, 10, 3), LIME)
    elif name == "top_03":  # cuirass
        body = p.poly([(4, 3), (12, 3), (13, 9), (12, 14), (4, 14), (3, 9)])
        p.seg(body, STEEL_R, details=[(p.line((4, 10), (12, 10)), 2), (p.line((5, 5), (7, 8)), 6)])
        p.seg(p.ell(3, 4.5, 2.6, 2.2), STEEL_R)
        p.seg(p.ell(13, 4.5, 2.6, 2.2), STEEL_R)
    elif name == "bottom_01":  # trousers
        m = p.poly([(4, 2), (12, 2), (12.5, 13), (9, 13), (8, 6), (7, 13), (3.5, 13)])
        p.seg(m, CLOTH_R, details=[(p.rect(4, 2, 12, 3), 2)])
        p.seg(p.rect(3, 13, 7, 14) | p.rect(9, 13, 13, 14), LEATH_R)
    elif name == "bottom_02":  # shorts + boots
        p.seg(p.poly([(4, 1.5), (12, 1.5), (12.5, 6.5), (9, 6.5), (8, 4.5), (7, 6.5), (3.5, 6.5)]), RED_R)
        p.seg(p.rect(3.5, 9, 6.5, 14) | p.rect(9.5, 9, 12.5, 14), LEATH_R, details=[(p.rect(3, 9, 13, 9), 5)])
    elif name == "bottom_03":  # kilt
        p.seg(p.poly([(4.5, 2), (11.5, 2), (14, 12), (2, 12)]), GREEN_R,
              details=[(p.line((6, 4), (5, 12)) | p.line((10, 4), (11, 12)) | p.line((8, 4), (8, 12)), 3),
                       (p.rect(4, 3, 12, 3), 2)])
    elif name == "cape_01":
        m = p.poly([(5, 2), (11, 2), (13.5, 13), (2.5, 13)])
        p.seg(m, RED_R, details=[(p.line((8, 4), (8, 13)), 3), (p.rect(4, 2, 12, 3), 5)])
        p.put(p.px(8, 3), GOLD_L)
    elif name == "cape_02":
        pts = [(5, 1.5), (11, 1.5), (14, 14), (12, 12), (10, 14.5), (8, 12), (6, 14.5), (4, 12), (2, 14)]
        p.seg(p.poly(pts), PURP_R, details=[(p.line((6, 3), (5, 12)) | p.line((10, 3), (11, 12)), 3)])
    elif name == "coin":
        c = p.ell(8, 8, 5, 5.5)
        p.seg(c, GOLD_R, details=[(p.ell(8, 8, 3, 3.5) & ~p.ell(8, 8, 2, 2.5), 3), (p.line((7, 6), (7, 10)), 6)])
    elif name == "potion_health":
        p.seg(p.rect(6, 1, 9, 3), WOOD_R)
        p.seg(p.rect(6.5, 4, 8.5, 5), ramp(LILAC, MIST, BONE, WHITE))
        b = p.ell(7.5, 10.5, 5, 4.5)
        liquid = b & p.rect(0, 9, 15, 15)
        p.seg(b, ramp(LILAC, MIST, hx("dfe9f0"), WHITE))
        p.put(liquid & R.erode(b), RED)
        p.put(liquid & R.erode(R.erode(b)) & p.rect(0, 12, 15, 15), RUST)
        p.put(p.px(5, 9) | p.px(5, 10), WHITE)
        p.put(p.line((3.5, 9), (11.5, 9)) & R.erode(b), hx("ee8a6e"))
    elif name == "mat_moss":
        m = p.ell(8, 9.5, 6, 4.5)
        p.seg(m, GREEN_R, details=[(p.px(5, 7) | p.px(9, 6) | p.px(11, 9), 6)])
        p.put(p.px(7, 12) | p.px(10, 11), MOSS_D)
    elif name == "mat_crystal":
        for pts in ([(3, 14), (5, 6), (7.5, 14)], [(6, 14), (9, 1.5), (12, 14)], [(10.5, 14), (13, 8), (14.5, 14)]):
            p.seg(p.poly(pts), CRYS_R, front=1)
    elif name == "mat_amber":
        m = p.poly([(4, 13), (3, 7), (7, 2.5), (12, 5), (13, 11), (9, 14)])
        p.seg(m, ramp(RUST, ORANGE, AMBER, CREAM, WHITE), details=[(p.line((6, 5), (5, 9)), 6)])
        p.put(p.px(9, 9) | p.px(10, 9), RUST)
    elif name == "mat_shell":
        m = p.ell(8, 9, 6.5, 5) & p.rect(0, 0, 15, 12)
        p.seg(m, STONE_R, details=[(p.line((5, 12), (6, 5)) | p.line((10, 12), (10, 5)), 2)])
        p.put(p.ell(7, 5.5, 4, 1.6) & m, LEAF)
    elif name == "mat_wing":
        m = p.poly([(2, 13), (5, 3), (13, 2), (14, 7), (8, 13)])
        p.seg(m, CRYS_R, details=[(p.ell(9, 6, 2, 2), 6), (R.dilate(p.ell(9, 6, 2, 2)) & ~p.ell(9, 6, 2, 2), 2),
                                  (p.line((2, 13), (12, 4)), 3)])
    return p.rgba


ICONS = [("weapon_01", "Shortblade"), ("weapon_02", "Longblade"), ("weapon_03", "Maul"),
         ("headgear_01", "Wanderer Cap"), ("headgear_02", "Hedge-Witch Hat"), ("headgear_03", "Horned Helm"),
         ("top_01", "Tunic"), ("top_02", "Field Jacket"), ("top_03", "Plate Cuirass"),
         ("bottom_01", "Trousers & Boots"), ("bottom_02", "Shorts & Tall Boots"), ("bottom_03", "Kilt"),
         ("cape_01", "Short Mantle"), ("cape_02", "Tattered Cloak"),
         ("coin", "Coin"), ("potion_health", "Health Potion"),
         ("mat_moss", "Glowmoss"), ("mat_crystal", "Cave Crystal"), ("mat_amber", "Lantern Amber"),
         ("mat_shell", "Shellgrub Plate"), ("mat_wing", "Gloam Wing")]


import ui2 as _ui2  # noqa: E402
ICONS = ICONS + [(k, n) for k, n, _ in _ui2.NEW_ICONS]
import econ_art as _econ_art  # noqa: E402
ICONS = ICONS + [(k, n) for k, n, _ in _econ_art.ICONS]
import kit_art as _kit_art  # noqa: E402
ICONS = ICONS + [(k, n) for k, n, _ in _kit_art.ICONS]
import skill_art as _skill_art  # noqa: E402
ICONS = ICONS + [(k, n) for k, n, _ in _skill_art.ICONS]
import prof_art as _prof_art  # noqa: E402
ICONS = ICONS + [(k, n) for k, n, _ in _prof_art.ICONS]
import gale_icons as _gale_icons  # noqa: E402
ICONS = ICONS + [(k, n) for k, n, _ in _gale_icons.ICONS]
import tide_icons as _tide_icons  # noqa: E402
ICONS = ICONS + [(k, n) for k, n, _ in _tide_icons.ICONS]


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
    for i, (key, name) in enumerate(ICONS):
        r, c = divmod(i, cols)
        sheet[r * 16:(r + 1) * 16, c * 16:(c + 1) * 16] = redraw.pixels(new[key]()) if key in new else icon(key)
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
