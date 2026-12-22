"""The interface's frames: windows, buttons, tabs, rows, slots, bars, HUD plates, sliders, focus.

Style: docs/art/UI_STYLE.md (tarred boards bound in brass, lit from above). `PIECES` is the one
list: name -> (draw, margins, note). `ui.py` and `ui_kit.py` write the manifests from it, and a test
in `nodes/theme.rs` holds the engine's margins against `kit.json`.

The engine stretches the edges and the centre of a nine-slice, so between the margins every pixel
repeats its neighbour and all ornament sits inside the corner margins.
"""
from __future__ import annotations

import numpy as np

from artkit import BOARD, BONE, BRASS, CRIMSON, EMBER, INK, IRON, MOSS, NAVY, TEAL, VIOLET, Spr, hx

PIT, WELL, FACE, LIT, RAISED, EDGE = BOARD
CLEAR = (0, 0, 0, 0)
KEY = {"k": INK, "v": PIT, "w": WELL, "a": FACE, "b": LIT, "c": RAISED, "d": EDGE,
       "0": BRASS[0], "1": BRASS[1], "2": BRASS[2], "3": BRASS[3], "4": BRASS[4], "5": BRASS[5],
       "h": IRON[0], "i": IRON[1], "j": IRON[2], "l": IRON[3], "m": IRON[4], "n": IRON[5],
       "e": EMBER[2], "f": EMBER[3], "g": EMBER[4], "s": TEAL[1], "t": TEAL[2], "u": TEAL[3], "x": TEAL[4]}


def tone(c, a=255):
    c = KEY[c] if isinstance(c, str) else c
    return (*c[:3], a if a < 255 else c[3])


def frame(w, h, top, side, bottom, fill, tl=(), bl=(), alpha=255, tr=None, br=None):
    """A nine-slice source. `top`, `side`, `bottom` are the tones from the outside in, `fill` the rest.
    `tl` / `bl` draw the left corners over that ('_' keeps, '.' clears); the right ones mirror them
    unless given. `alpha` applies to the fill only."""
    s = Spr(w, h)
    s.put(s.rect(0, 0, w - 1, h - 1), tone(fill, alpha))
    for i in range(max(len(top), len(side), len(bottom))):
        x1, y1 = w - 1 - i, h - 1 - i
        if i < len(side) and side[i] != "_":
            s.put(s.rect(i, i, i, y1) | s.rect(x1, i, x1, y1), tone(side[i]))
        if i < len(bottom) and bottom[i] != "_":
            s.put(s.rect(i, y1, x1, y1), tone(bottom[i]))
        if i < len(top) and top[i] != "_":
            s.put(s.rect(i, i, x1, i), tone(top[i]))

    def corner(rows, x0, y0, flip):
        for y, row in enumerate(rows):
            for x, c in enumerate(row):
                if c != "_":
                    px = x0 - x if flip else x0 + x
                    s.rgba[y0 + y, px] = CLEAR if c == "." else tone(c)

    corner(tl, 0, 0, False)
    corner(tr if tr is not None else tl, w - 1, 0, True)
    corner(bl, 0, h - len(bl), False)
    corner(br if br is not None else bl, w - 1, h - len(bl), True)
    return s


# --- windows -------------------------------------------------------------------------------------
def panel():
    """32x32, margins 8: the window. Brass binding, corner straps with an ember rivet, a lit band."""
    return frame(32, 32, "k3vbbbba", "k2va", "k1va", "a",
                 tl=("..kkkkkk",
                     ".k444443",
                     "k443333v",
                     "k43fe2vb",
                     "k43e2vbb",
                     "k432vbbb",
                     "k43vbbbb",
                     "k2v_____"),
                 bl=("k2v_____",
                     "k32v____",
                     "k321v___",
                     "k32e1v__",
                     "k32ee1vv",
                     "k2222211",
                     ".k111111",
                     "..kkkkkk"))


def inset():
    """16x16, margins 4: the details box, sunk into a window. No brass: one brass line per level."""
    return frame(16, 16, "vvw", "vw", "iw", "w", tl=(".",), bl=(".",))


def tooltip():
    """16x16, margins 4."""
    return frame(16, 16, "k3v", "k1", "k1", "w", tl=(".k__", "k4__"), bl=("k1__", ".k__"))


def card(selected):
    """24x24, margins 6: a save slot."""
    if selected:
        return frame(24, 24, "k4vbbb", "k3v", "k2v", "b",
                     tl=(".kkkkk", "k55444", "k54vbb", "k4vb__", "k4b___", "k4____"),
                     bl=("k3____", "k3____", "k3v___", "k33v__", "k33322", ".kkkkk"))
    return frame(24, 24, "kjvb", "kiv", "khv", "a", tl=(".k", "k_"), bl=("k_", ".k"))


def hud_plate():
    """24x24, margins 6: behind the player frame. Quieter than a window."""
    return frame(24, 24, "k2v", "k1", "k0", "w",
                 tl=(".kkkkk", "k33332", "k3v___", "k3____", "k3____", "k2____"),
                 bl=("k1____", "k1____", "k1____", "k1____", "k11111", ".kkkkk"), alpha=236)


def toast():
    """20x16, margins 5: "this happened"."""
    return frame(20, 16, "k3v", "k2", "k1", "w",
                 tl=("..kkk", ".k443", "k4fv_", "k4v__", "k3___"),
                 bl=("k2___", "k2___", "k2v__", ".k221", "..kkk"), alpha=240)


def hint():
    """24x20, margins 6: "learn this". Teal, and the top left corner is a little lantern."""
    return frame(24, 20, "kuv", "kt", "ks", "w",
                 tl=("kkkkkk", "kuxxuk", "kxggxk", "kuggus", "kkuukv", "k_kk__"), tr=(".kkkkk", "kxuuuu", "ku____"),
                 bl=("kt____", "kt____", ".kssss"), alpha=242)


def hud_strip():
    """12x12, margins 3: behind loose text over the world. No rim, so it stays quiet."""
    s = Spr(12)
    s.put(s.rect(0, 0, 11, 11), tone("v", 176))
    s.put(s.rect(0, 0, 0, 11) | s.rect(11, 0, 11, 11), tone("v", 120))
    return s


def prompt():
    """16x14, margins 5: the interaction prompt over the world."""
    return frame(16, 14, "k1", "k0", "k0", "w", tl=("..kkk", ".k222", "k2___", "k2___"),
                 bl=("k1___", "k1___", ".k111", "..kkk"), alpha=232)


def nameplate():
    """32x12, margins 4."""
    return frame(32, 12, "kj", "ki", "kh", "w", tl=(".k", "k_"), bl=("k_", ".k"), alpha=226)


# --- buttons, tabs, rows -------------------------------------------------------------------------
def button(state):
    """24x18, margins 5 / 5 / 5 / 6. Normal and hover stand on a lip; pressed sinks; disabled is flat."""
    if state == "normal":
        return frame(24, 18, "kldc", "kjc", "khj", "c", tl=(".kk", "kl_"), bl=("kjc", "khh", ".kk"))
    if state == "hover":
        return frame(24, 18, "k44d", "k3d", "k12", "d", tl=(".kkk", "k454", "k4__"),
                     bl=("k3__", "k222", "k111", ".kkk"))
    if state == "pressed":
        return frame(24, 18, "kkv1", "k1v", "k22", "w", tl=(".kk", "kkk"), bl=("k1_", "k22", ".kk"))
    return frame(24, 18, "ki", "ki", "ki", "a", tl=(".k", "k_"), bl=("k_", ".k"))


def tab(state):
    """24x14, margins 5 / 5 / 5 / 2. The open tab is taller and has a lit rivet in each shoulder."""
    if state == "active":
        s = frame(24, 14, "k4bbb", "k3b", "", "b", tl=("..kkk", ".k444", "k44fv", "k3v__"))
        s.put(s.rect(2, 13, 21, 13), tone("a"))
        return s
    s = Spr(24, 14)
    inner = frame(24, 12, "kji" if state == "inactive" else "k2d", "ki" if state == "inactive" else "k1", "",
                  "w" if state == "inactive" else "c", tl=(".k", "k_"))
    s.rgba[2:, :] = inner.rgba
    s.put(s.rect(0, 13, 23, 13), tone("k"))
    return s


def row(state):
    """24x14, margins 6 / 4 / 4 / 4. The chosen row carries a brass tick at its left."""
    if state == "normal":
        return frame(24, 14, "vi", "vh", "vh", "w", tl=(".",), bl=(".",))
    if state == "hover":
        return frame(24, 14, "vl", "vj", "vj", "b", tl=(".",), bl=(".",))
    s = frame(24, 14, "k3", "k1", "k1", "b", tl=(".k", "k4"), bl=("k2", ".k"))
    s.put(s.rect(1, 2, 3, 11), tone("2"))
    s.put(s.rect(1, 2, 2, 11), tone("3"))
    s.put(s.rect(2, 4, 3, 9), tone("4"))
    s.put(s.rect(4, 2, 4, 11), tone("v"))
    return s


def focus():
    """20x20, margins 7, drawn 3 px outside the control: ink, a lantern-yellow line, and thick corner
    brackets, so focus reads by shape too."""
    s = Spr(20)
    ring = s.rect(1, 1, 18, 18) & ~s.rect(2, 2, 17, 17)
    s.put(s.rect(0, 0, 19, 19) & ~s.rect(3, 3, 16, 16), INK)
    s.put(ring, BRASS[4])
    for fx in (False, True):
        for fy in (False, True):
            def r(x0, y0, x1, y1):
                xs = (19 - x1, 19 - x0) if fx else (x0, x1)
                ys = (19 - y1, 19 - y0) if fy else (y0, y1)
                return s.rect(xs[0], ys[0], xs[1], ys[1])
            s.put(r(1, 1, 6, 2) | r(1, 1, 2, 6), BRASS[5])
            s.put(r(3, 3, 3, 6) | r(3, 3, 6, 3), INK)
            s.rgba[19 if fy else 0, 19 if fx else 0] = CLEAR
    # the straight runs are one pixel thick: open the ink inside so it hides nothing
    s.rgba[7:13, 2] = s.rgba[7:13, 17] = CLEAR
    s.rgba[2, 7:13] = s.rgba[17, 7:13] = CLEAR
    return s


def edit(focused):
    """16x16, margins 4: a text field."""
    if focused:
        return frame(16, 16, "k3v", "k3", "k4", "v", tl=(".k", "k4"), bl=("k4", ".k"))
    return frame(16, 16, "kiv", "kj", "kl", "v", tl=(".k", "k_"), bl=("k_", ".k"))


# --- slots ---------------------------------------------------------------------------------------
# rarity: rim, lit rim, well tint
RARITY = {"common": (IRON[2], IRON[3], WELL), "uncommon": (MOSS[2], MOSS[4], hx("1b2430")),
          "rare": (NAVY[3], NAVY[5], hx("1c2140")), "epic": (VIOLET[3], VIOLET[5], hx("2a1840")),
          "legendary": (BRASS[2], BRASS[4], hx("37202a"))}
STUDS = {"common": 0, "uncommon": 1, "rare": 2, "epic": 3, "legendary": 4}


def slot(rim="i", lit="j", well=WELL, studs=0, stud=None):
    """20x20, margins 6: a dark well for a 16x16 icon."""
    s = frame(20, 20, "kk", "kk", "kk", "w")
    s.put(s.rect(1, 1, 18, 18), tone(rim))
    s.put(s.rect(1, 18, 18, 18) | s.rect(18, 1, 18, 18), tone(lit))    # the far edge of a hole catches the light
    s.put(s.rect(2, 2, 17, 17), tone(well))
    s.put(s.rect(2, 2, 17, 2) | s.rect(2, 2, 2, 17), PIT)
    # studs in the corners: one more for every step of rarity, so the grade reads without colour
    for x, y in ((1, 1), (16, 16), (16, 1), (1, 16))[:studs]:
        s.put(s.rect(x - 1, y - 1, x + 3, y + 3) & s.rect(1, 1, 18, 18), PIT)
        s.put(s.rect(x, y, x + 2, y + 2), tone(stud))
    for x, y in ((0, 0), (19, 0), (0, 19), (19, 19)):
        s.rgba[y, x] = CLEAR
    return s


def slot_rarity(r):
    rim, lit, well = RARITY[r]
    return slot(rim, lit, well, STUDS[r], lit)


def slot_hover():
    return slot("2", "3", LIT)


def ability_slot():
    """22x22: a quick slot, 16x16 icon area at (3, 3)."""
    s = frame(22, 22, "kljk", "kjik", "khhk", "v", tl=("..k", ".kl", "kl_"), bl=("ki_", ".kh", "..k"))
    s.put(s.rect(3, 3, 18, 18), PIT)
    s.put(s.rect(9, 1, 12, 1), BRASS[3])          # the hook it hangs on
    return s


def status_frame():
    """14x14 with a 12x12 icon."""
    return frame(14, 14, "k", "k", "k", "w")


# --- bars ----------------------------------------------------------------------------------------
def bar_frame():
    """24x8, margins 3: a groove for a fill, 2 px in from every side."""
    return frame(24, 8, "kj", "ki", "kl", "v", tl=(".k", "k_"), bl=("k_", ".k"))


FILLS = {"hp": (CRIMSON[4], EMBER[2], CRIMSON[2], CRIMSON[1]), "xp": (BRASS[5], BRASS[4], BRASS[3], BRASS[2]),
         "mana": (NAVY[5], NAVY[4], NAVY[3], NAVY[2]), "kindle": (EMBER[5], EMBER[4], EMBER[3], EMBER[2])}


def bar_fill(kind):
    """8x4, tiled along the bar: lit top, dark foot."""
    s = Spr(8, 4)
    for y, c in enumerate(FILLS[kind]):
        s.put(s.rect(0, y, 7, y), c)
    return s


def boss_frame():
    """24x14, margins 6 / 4: the boss bar's trough, with a spike at each end."""
    return frame(24, 14, "k21k", "k1k", "k01k", "v", tl=(".kkkkk", "k43322", "k3ek__", "k3k___", "k3k___", "k2k___", "k2k___"),
                 bl=("k2k___", "k2k___", "k2k___", "k2ek__", "k22111", ".kkkkk"))


def pip(lit):
    """7x7 boss phase mark: a burning lantern pane or an empty one."""
    s = Spr(7)
    s.stamp(("..kkk..", ".kfgfk.", "kfgggfk", "kggggfk", "kfgffek", ".keeek.", "..kkk..") if lit else
            ("..kkk..", ".kjjjk.", "kjvvvjk", "kjvvvik", "kjvvvik", ".kiiik.", "..kkk.."), 0, 0, KEY)
    return s


# --- player frame --------------------------------------------------------------------------------
def portrait():
    """30x30: a plain brass ring round the 22x22 hole (4..25) where the engine draws the face."""
    s = frame(30, 30, "k43k", "k32k", "k21k", "v",
              tl=(".kkkkk", "k55444", "k5433k", "k43k__", "k43k__", "k4____"),
              bl=("k3____", "k32___", "k32k__", "k2221k", "k22111", ".kkkkk"))
    s.rgba[4:26, 4:26] = CLEAR
    return s


def portrait_back():
    """22x22: a dark niche with lantern light rising behind the head."""
    s = Spr(22)
    s.put(s.rect(0, 0, 21, 21), WELL)
    s.put(s.blob([(11, 3), (18, 9), (20, 22), (2, 22), (4, 9)]), LIT)
    s.put(s.blob([(11, 8), (16, 13), (17, 23), (5, 23), (6, 13)]), RAISED)
    return s


def level_badge():
    """16x10, margins 4: the level on a dark plate that hangs from the portrait."""
    return frame(16, 10, "k2v", "k1", "k1", "v", tl=(".k", "k3"), bl=("k1", ".k"))


# --- small fittings ------------------------------------------------------------------------------
def keycap():
    """12x13, margins 4 / 4 / 4 / 5: pale cap, dark front lip; the engine writes on it in dark ink."""
    s = frame(12, 13, "knmm", "kmm", "kjjl", "m", tl=(".kk", "kn_"), bl=("kl_", "kjj", "kjj", ".kk"))
    return s


def scroll_track():
    """6x12, margins 2 / 3."""
    s = Spr(6, 12)
    s.put(s.rect(1, 0, 4, 11), PIT)
    s.put(s.rect(4, 0, 4, 11), IRON[0])
    return s


def scroll_grabber(hover):
    """6x12, margins 2 / 3."""
    a, b, c = (BRASS[4], BRASS[3], BRASS[2]) if hover else (IRON[4], IRON[3], IRON[2])
    s = Spr(6, 12)
    s.put(s.rect(0, 0, 5, 11), INK)
    s.put(s.rect(1, 1, 4, 10), b)
    s.put(s.rect(1, 1, 1, 10) | s.rect(1, 1, 4, 1), a)
    s.put(s.rect(4, 2, 4, 10) | s.rect(2, 10, 4, 10), c)
    for x, y in ((0, 0), (5, 0), (0, 11), (5, 11)):
        s.rgba[y, x] = CLEAR
    return s


def slider_track(lit):
    """12x6, margins 3: a groove; the lit part left of the lantern is burning."""
    if lit:
        return frame(12, 6, "k43", "k3", "k2", "3", tl=(".k", "k4"), bl=("k2", ".k"))
    return frame(12, 6, "ki", "ki", "kj", "v", tl=(".k", "k_"), bl=("k_", ".k"))


def slider_grabber(hover):
    """11x13: a small lantern that slides along the groove."""
    art = (".....k.....",
           "....k2k....",
           "..kkk2kkk..",
           ".k3333332k.",
           "..kk111kk..",
           "..k1fgf1k..",
           "..k2ggg1k..",
           "..k2ggg1k..",
           "..k2fgf1k..",
           "..kk111kk..",
           ".k3333222k.",
           ".k2222111k.",
           "..kkkkkkk..")
    s = Spr(11, 13)
    s.stamp(art, 0, 0, dict(KEY, g=EMBER[5], f=EMBER[4], **{"3": BRASS[4], "2": BRASS[3], "1": BRASS[2]}) if hover else KEY)
    return s


def check(on, radio=False):
    """12x12 check box: an empty pane, or one with a flame in it."""
    s = frame(12, 12, "k3v" if on else "kl", "k2" if on else "kj", "k1" if on else "ki", "v", tl=(".k",), bl=("k_", ".k"))
    if on:
        s.stamp(("..g..", ".gg..", ".gfg.", "gfeeg", ".geg."), 3, 3, dict(KEY, g=EMBER[4], f=EMBER[5], e=EMBER[3]))
    return s


def arrow():
    """7x5: opens a list."""
    s = Spr(7, 5)
    s.stamp(("4444444", ".33333.", "..333..", "...2..."), 0, 0, KEY)
    return s


def separator():
    """8x3, stretched along its length: a scored line in the board."""
    s = Spr(8, 3)
    s.put(s.rect(0, 0, 7, 0), PIT)
    s.put(s.rect(0, 1, 7, 1), IRON[1])
    return s


def cooldown_mask():
    """16x16 white: the engine cuts a pie from it and tints it."""
    s = Spr(16)
    s.put(s.rect(0, 0, 15, 15), (255, 255, 255, 255))
    return s


PIECES = {
    # name: (draw, [left, top, right, bottom] margins or None, note); names with "kit/" live in ui/kit
    "panel": (panel, [8, 8, 8, 8], "windows"),
    "button_normal": (lambda: button("normal"), [5, 5, 5, 6], "button"),
    "button_hover": (lambda: button("hover"), [5, 5, 5, 6], "under the mouse"),
    "button_pressed": (lambda: button("pressed"), [5, 5, 5, 6], "label 1 px lower"),
    "button_disabled": (lambda: button("disabled"), [5, 5, 5, 6], "flat iron"),
    "tab_active": (lambda: tab("active"), [5, 5, 5, 2], "the open tab"),
    "tab_inactive": (lambda: tab("inactive"), [5, 5, 5, 2], "a closed tab"),
    "tab_hover": (lambda: tab("hover"), [5, 5, 5, 2], "a closed tab under the mouse"),
    "tooltip": (tooltip, [4, 4, 4, 4], "mouse tooltips"),
    "nameplate": (nameplate, [4, 4, 4, 4], "name tag"),
    "card": (lambda: card(False), [6, 6, 6, 6], "save slot"),
    "card_selected": (lambda: card(True), [6, 6, 6, 6], "the chosen save slot"),
    "hud_plate": (hud_plate, [6, 6, 6, 6], "behind the player frame"),
    "level_badge": (level_badge, [4, 4, 4, 4], "level under the portrait"),
    "hud_portrait": (portrait, None, "30x30, hole 4..25"),
    "hud_portrait_back": (portrait_back, None, "22x22, behind the face"),
    "slot": (slot, [6, 6, 6, 6], "empty slot"),
    "slot_hover": (slot_hover, [6, 6, 6, 6], "slot under the mouse"),
    "slot_selected": (lambda: slot("3", "4", LIT), [6, 6, 6, 6], "chosen slot"),
    "cell": (lambda: slot("i", "l", IRON[2]), [6, 6, 6, 6], "a pale well for dark things (wardrobe)"),
    "cell_hover": (lambda: slot("2", "4", IRON[3]), [6, 6, 6, 6], "the same under the mouse"),
    **{f"slot_{r}": (lambda r=r: slot_rarity(r), [6, 6, 6, 6], f"{r}: {STUDS[r]} studs") for r in RARITY},
    "ability_slot": (ability_slot, None, "22x22, icon at (3, 3)"),
    "status_frame": (status_frame, None, "14x14, icon at (1, 1)"),
    "cooldown_mask": (cooldown_mask, None, "16x16"),
    "bar_frame": (bar_frame, [3, 3, 3, 3], "fill 2 px inside, tiled"),
    **{f"bar_fill_{k}": (lambda k=k: bar_fill(k), None, "8x4, tiled") for k in FILLS},
    "keycap": (keycap, [4, 4, 4, 5], "dark ink on it"),
    "kit/row_normal": (lambda: row("normal"), [6, 4, 4, 4], "list row"),
    "kit/row_hover": (lambda: row("hover"), [6, 4, 4, 4], "list row under the mouse"),
    "kit/row_selected": (lambda: row("selected"), [6, 4, 4, 4], "the chosen row (brass tick)"),
    "kit/inset": (inset, [4, 4, 4, 4], "details / description box"),
    "kit/hud_strip": (hud_strip, [3, 3, 3, 3], "translucent HUD backing (trackers, feed)"),
    "kit/prompt": (prompt, [5, 5, 5, 5], "interaction prompt over the world"),
    "kit/toast": (toast, [5, 5, 5, 5], "toasts, the world-event tracker and results"),
    "kit/hint": (hint, [6, 6, 6, 6], "onboarding hint card"),
    "kit/scroll_track": (scroll_track, [2, 3, 2, 3], "scrollbar track"),
    "kit/scroll_grabber": (lambda: scroll_grabber(False), [2, 3, 2, 3], "scrollbar grabber"),
    "kit/scroll_grabber_hover": (lambda: scroll_grabber(True), [2, 3, 2, 3], "grabber under the mouse"),
    "kit/focus": (focus, [7, 7, 7, 7], "focus ring, 3 px outside the control"),
    "kit/edit": (lambda: edit(False), [4, 4, 4, 4], "text field"),
    "kit/edit_focus": (lambda: edit(True), [4, 4, 4, 4], "text field with the cursor"),
    "kit/slider": (lambda: slider_track(False), [3, 3, 3, 3], "slider groove"),
    "kit/slider_fill": (lambda: slider_track(True), [3, 3, 3, 3], "slider, the part below the value"),
    "kit/slider_grabber": (lambda: slider_grabber(False), None, "11x13"),
    "kit/slider_grabber_hover": (lambda: slider_grabber(True), None, "11x13"),
    "kit/check_off": (lambda: check(False), None, "12x12"),
    "kit/check_on": (lambda: check(True), None, "12x12"),
    "kit/arrow": (arrow, None, "7x5"),
    "kit/separator": (separator, [1, 1, 1, 1], "rule between groups"),
    "kit/boss_frame": (boss_frame, [6, 6, 6, 6], "boss bar trough, fill 3 px inside"),
    "kit/pip_on": (lambda: pip(True), None, "7x7 boss phase reached"),
    "kit/pip_off": (lambda: pip(False), None, "7x7 boss phase to come"),
}
FILES = {f"ui/{name}.png": fn for name, (fn, _, _) in PIECES.items()}


def nine_slice(kit):
    """The manifest entries of the pieces in `ui/kit` (kit=True) or in `ui` itself."""
    out = {}
    for name, (_, margins, note) in PIECES.items():
        if name.startswith("kit/") == kit and margins:
            out[name.removeprefix("kit/")] = {"path": f"res://assets/ui/{name}.png", "margins": margins, "note": note}
    return out


def stretch(rgba, margins, w, h):
    """The nine-slice at w x h, as the engine draws it (mock-ups)."""
    rgba = np.asarray(getattr(rgba, "rgba", rgba))
    l, t, r, b = margins
    sh, sw = rgba.shape[:2]

    def axis(n, src, lo, hi):
        return np.array([i if i < lo else src - (n - i) if i >= n - hi else lo + (i - lo) * (src - lo - hi) // max(n - lo - hi, 1)
                         for i in range(n)])

    return rgba[np.ix_(axis(h, sh, t, b), axis(w, sw, l, r))]
