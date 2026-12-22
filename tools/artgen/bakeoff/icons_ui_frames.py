"""Panel, button, tab, slot, tooltip and HUD frames: dark lacquered wood behind a thin brass edge,
with a small lantern-warm rivet in the corners.

The theme draws these as nine-slices whose edges and centre are STRETCHED (only the bar fills
tile), so every pixel between the margins repeats its neighbour along the stretch direction and all
ornament sits inside the corner margins. Sizes, margins and content areas equal the present files.
"""
from __future__ import annotations

import numpy as np

import kit
from kit import INK, R, hx

# lacquered wood, from the groove up to the lit rim
GROOVE = hx("170f1d")
WELL = hx("1b1423")        # sunken surface: slots, bars, inactive tabs
SHADE = hx("241a2c")
FACE = hx("2e2234")        # panel surface behind text
WOOD_D = hx("3f2a36")
WOOD_M = hx("55383f")
WOOD_L = hx("75504a")
# brass
B0, B1, B2, B3, B4 = (hx(c) for c in ("4c2c30", "7c4c30", "b47c3a", "e2b052", "fae09a"))
E1, E2 = hx("d2602c"), hx("f8a840")       # ember rivet
IRON_D, IRON_M, IRON_L = hx("3a3648"), hx("5c5870"), hx("8d8a9c")

KEY = {"k": INK, "g": GROOVE, "s": SHADE, "p": FACE, "v": WELL, "w": WOOD_D, "x": WOOD_M, "y": WOOD_L,
       "0": B0, "1": B1, "2": B2, "3": B3, "4": B4, "e": E1, "f": E2, "i": IRON_D, "j": IRON_M, "l": IRON_L}


def frame(w, h, fill, rings, corners=None, keys=None):
    """Concentric 1 px rings, outside in, each (top, side, bottom), around a flat fill.
    corners: (top-left rows, bottom-left rows); the right side is their mirror image. '_' keeps
    what the rings drew, '.' clears the pixel."""
    s = kit.Spr(w, h)
    s.put(s.rect(0, 0, w - 1, h - 1), fill)
    for i, (top, side, bottom) in enumerate(rings):
        x1, y1 = w - 1 - i, h - 1 - i
        if side is not None:
            s.put(s.rect(i, i, i, y1) | s.rect(x1, i, x1, y1), side)
        if bottom is not None:
            s.put(s.rect(i, y1, x1, y1), bottom)
        if top is not None:
            s.put(s.rect(i, i, x1, i), top)
    k = dict(KEY, **(keys or {}))
    for rows, y0 in zip(corners or (), (0, h - len(corners[1]) if corners else 0)):
        for j, row in enumerate(rows):
            for i, ch in enumerate(row):
                if ch != "_":
                    c = (0, 0, 0, 0) if ch == "." else k[ch]
                    s.rgba[y0 + j, i] = s.rgba[y0 + j, w - 1 - i] = c
    return s.rgba


def panel():
    """24x24, margins 6."""
    return frame(24, 24, FACE,
                 [(INK, INK, INK), (B2, B1, B0), (WOOD_L, WOOD_M, WOOD_D), (GROOVE, GROOVE, GROOVE),
                  (SHADE, None, None)],
                 (("..kkkk", ".k3432", "k3fe3y", "k4e2gg", "k33gss", "k2xg__"),
                  ("k1xg__", "k22gpp", "k3e1gg", "k2ee2w", ".k2220", "..kkkk")))


def button(state):
    """24x16, margins 5: a raised lacquer key; pressed sinks and its rim dims."""
    face, top, side, low, edge, corner = {
        "normal": (hx("4a3040"), hx("7d5550"), hx("5f3e46"), hx("33202f"), (WOOD_L, WOOD_M, WOOD_D), "1"),
        "hover": (hx("63404a"), hx("a8765c"), hx("7e5450"), hx("452b38"), (B3, B2, B1), "4"),
        "pressed": (hx("2f1f2e"), GROOVE, hx("291a29"), hx("3f2a36"), (WOOD_D, WOOD_D, B1), "1"),
    }[state]
    k = {"a": top, "c": side, "d": low, "n": edge[0], "m": edge[1], "o": edge[2], "z": KEY[corner]}
    return frame(24, 16, face, [(INK, INK, INK), edge, (top, side, low)],
                 (("..kkk", ".kzzn", "kzz__", "kz___", "km___"),
                  ("km___", "km___", "kz___", ".kzzo", "..kkk")), k)


def slot(selected=False):
    """20x20 item slot: a sunken well. The client multiplies the plain slot with a dim blue-grey
    when it is empty, so its rim is light enough to survive that."""
    if selected:
        return frame(20, 20, WELL, [(INK, INK, INK), (B4, B3, B2), (GROOVE, GROOVE, WELL)],
                     ((".kkkk", "kff43", "kf4__", "k4___", "k3___"),
                      ("k3___", "k3___", "k33__", "kff32", ".kkkk")))
    return frame(20, 20, hx("251b2c"), [(INK, INK, INK), (WOOD_M, WOOD_M, WOOD_L), (GROOVE, GROOVE, None)],
                 ((".kkkk", "kyx__", "kx___", "k____", "k____"),
                  ("k____", "k____", "ky___", "k11__", ".kkkk")))


def tooltip():
    """16x16, margins 4: near-black, one brass rule under the top edge."""
    return frame(16, 16, hx("17101c"), [(INK, INK, INK), (B2, WOOD_D, WOOD_D)],
                 ((".kkk", "k32_", "k2__", "k1__"), ("kw__", "k1__", "k11w", ".kkk")))


def tab(active):
    """24x14, margins 4,4,4,2, open at the bottom; the closed tab stands two pixels lower."""
    if active:
        a = frame(24, 16, FACE, [(INK, INK, None), (B3, B1, None), (WOOD_L, WOOD_M, None)],
                  (("..kk", ".k33", "k3f_", "k3__"), ("____",)))[:14]
        a[13, [0, 23]] = 0
        return a
    a = np.zeros((14, 24, 4), dtype=np.uint8)
    a[2:] = frame(24, 14, WELL, [(INK, INK, None), (WOOD_D, hx("2a1c2a"), None)],
                  (("..kk", ".kw_", "k___", "____"), ("____",)))[:12]
    return a


def bar_frame():
    """24x8, margins 3, 4 px interior between brass end caps."""
    a = frame(24, 8, WELL, [(INK, INK, INK), (WOOD_M, B2, WOOD_D)],
              ((".kk", "kk1", "k3_"), ("k2_", "kk1", ".kk")))
    a[2, 2:22] = GROOVE
    return a


def bar_fill(kind):
    """8x4 tile. The HP bar shows 5 rows and repeats the third one, thin bars show only the lower
    half, so the third row carries the full colour. Rows are flat, so the tile has no seam."""
    rows = {"hp": ("f78d70", "e04a48", "c42f3f", "7c1f3c"),
            "mana": ("8cc0ea", "5088cc", "3a66b2", "263f7e"),
            "xp": ("fff0a8", "f6cf62", "dda03c", "93592c")}[kind]
    a = np.zeros((4, 8, 4), dtype=np.uint8)
    for y, c in enumerate(rows):
        a[y] = hx(c)
    return a


def hud_plate():
    """24x24, margins 6: the darkest lacquer, brass on the top edge only."""
    return frame(24, 24, hx("1a121f"),
                 [(INK, INK, INK), (B1, WOOD_D, WOOD_D), (hx("2b1d2b"), None, hx("130c17"))],
                 (("..kkkk", ".k321_", "k3e___", "k2____", "k1____", "k_____"),
                  ("k_____", "k_____", "k_____", "k1____", ".k10__", "..kkkk")))


def portrait():
    """30x30 brass picture frame, 22x22 opening at (4,4), a lantern bail on the top edge."""
    a = frame(30, 30, (0, 0, 0, 0), [(INK, INK, INK), (B3, B2, B1), (B1, B1, B0), (INK, INK, INK)],
              (("..kkkkk_", ".k34332_", "k3fe2110", "k4e2kkkk", "k32k", "k31k", "k21k", "k_0k"),
               ("k_0k", "k21k", "k21k", "k21k", "k3e1kkkk", "k2ee2110", ".k222211", "..kkkkk_")))
    for x, col in ((12, "124"), (13, "3f1"), (14, "4f2"), (15, "4f2"), (16, "3e1"), (17, "121")):
        a[1, x], a[2, x] = KEY[col[0]], KEY[col[1]]
    return a


def portrait_back():
    """22x22 cave alcove behind the head: a lantern hangs in the upper right corner."""
    s = kit.Spr(22)
    s.put(s.rect(0, 0, 21, 21), hx("1d1730"))
    s.put(s.blob([(9, 0), (22, -2), (23, 16), (14, 18), (7, 11)]), hx("2f2445"))
    s.put(s.blob([(12, 0), (23, -1), (23, 11), (15, 12), (11, 6)]), hx("4c3350"))
    s.put(s.blob([(14, 1), (22, 0), (22, 8), (16, 9), (14, 5)]), hx("744650"))
    s.stamp(["..k..", ".k1k.", "k323k", "kf4fk", "ke4ek", "k121k", ".kkk."], 16, 0, KEY)
    s.put(s.blob([(-1, 14), (3, 12), (5, 16), (9, 18), (15, 17), (22, 15), (23, 23), (-1, 23)]), hx("15101f"))
    s.stamp(["ii", "ii.", "i.."], 0, 15, {"i": hx("2a2038")})
    return s.rgba


def level_badge():
    """16x10, margins 4: a dark red enamel plate."""
    return frame(16, 10, hx("5a2030"), [(INK, INK, INK), (hx("9c4238"), hx("74303a"), hx("38142a"))],
                 (("..kk", ".k__", "k___", "____"), ("____", "k___", ".k__", "..kk")))


def pip(full):
    """12x12 heart: two lobes, a point, light upper right."""
    s = kit.Spr(12)
    if full:
        art = ["............", "..bcc.cdd...", ".bccccddfd..", ".bccccddffd.", ".bbcccccddc.", ".abbcccccc..",
               "..abbcccc...", "...abbcc....", "....abb.....", ".....a......"]
        k = dict(zip("abcdf", (hx("6e1c3a"), hx("a02c40"), hx("d43e44"), hx("f27a5c"), hx("ffe0c0"))))
        art = ["............", "..bcc..cdd..", ".bccccccddd.", ".bcccccddfd.", ".bccccccddc.", ".abbccccccb.",
               "..abbccccb..", "...abbccb...", "....abbb....", ".....aa....."]
    else:
        art = ["............", "..iis..iii..", ".issssssssi.", ".isvvvvvvsi.", ".svvvvvvvvs.", ".svvvvvvvvs.",
               "..svvvvvvs..", "...svvvvs...", "....svvs....", ".....ss....."]
        k = {"i": hx("4d3a50"), "s": hx("33263c"), "v": WELL}
    s.stamp(art, 0, 0, k)
    s.outline()
    return s.rgba


def ability_slot():
    """22x22 quick slot: iron ring with brass corner clips, 16x16 well at (3,3)."""
    return frame(22, 22, hx("120c18"), [(INK, INK, INK), (IRON_L, IRON_M, IRON_D), (IRON_D, IRON_D, hx("262233"))],
                 (("..kkkk", ".k32__", "k31___", "k2____", "k_____", "k_____"),
                  ("k_____", "k_____", "k1____", "k10___", ".k11__", "..kkkk")))


def pieces():
    return {"panel": panel(), "button_normal": button("normal"), "button_hover": button("hover"),
            "button_pressed": button("pressed"), "slot": slot(), "slot_selected": slot(True),
            "tooltip": tooltip(), "tab_active": tab(True), "tab_inactive": tab(False),
            "bar_frame": bar_frame(), "bar_fill_hp": bar_fill("hp"), "bar_fill_mana": bar_fill("mana"),
            "bar_fill_xp": bar_fill("xp"), "hud_plate": hud_plate(), "hud_portrait": portrait(),
            "hud_portrait_back": portrait_back(), "level_badge": level_badge(), "health_pip_full": pip(True),
            "health_pip_empty": pip(False), "ability_slot": ability_slot()}
