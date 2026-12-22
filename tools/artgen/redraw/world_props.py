"""Props every biome shares (gates: doors.py): spikes, moving platform, crumbling ledge, coins and potions.

Neutral stone, iron and wood, so they sit in the ruins, the caverns and the Cinderworks alike. Cells,
rows, frame counts and anchors come from layout.json. State is always a change of shape:
retracted spikes are bare slots, a crumbling ledge falls apart in three stones.
"""
from __future__ import annotations

import artkit as kit
from artkit import BONE, CRIMSON, EMBER, GOLD, INK, MOSS, NAVY, STEEL, STONE, TEAL, WOOD, Spr, hx

from .doors import IRON
from .ruins_props import WOOD_HI, calm, ring

R = kit.R
GRIT = (STONE[2], STONE[3])


# --- spikes ----------------------------------------------------------------------------------
def spikes(out):
    """out: 0..1. Two broad iron teeth of uneven height; at 0 only a slotted sill is left."""
    s = Spr(16)
    s.put(s.rect(0, 12, 15, 15), INK)
    s.put(s.rect(0, 13, 15, 14), STONE[1])
    s.put(s.rect(0, 13, 15, 13), STONE[2])
    for x in (3, 11):                       # sockets
        s.put(s.rect(x - 2, 12, x + 2, 13), INK)
    if out <= 0:
        s.put(s.rect(0, 12, 0, 12) | s.rect(6, 12, 8, 12) | s.rect(14, 12, 15, 12), STONE[3])
        return s
    live = out >= 0.6                       # frames that hurt are bright, the others dull iron
    dark, face, edge = (STEEL[2], STEEL[3], STEEL[5]) if live else (IRON[1], IRON[2], IRON[2])
    for cx, half, tall in ((11, 3.6, 8.6), (3, 3.9, 10.6)):
        h = tall * out
        m = s.poly([(cx + 0.5 - half, 13.5), (cx + 0.3, 13 - h), (cx + 0.9, 13 - h), (cx + 0.7 + half, 13.5)])
        m |= s.rect(cx, int(13 - h), cx, 13)
        ring(s, m & s.rect(0, 1, 15, 12))
        s.put(m, face)
        s.put(m & s.rect(0, 0, cx - 1, 15), dark)
        s.put(m & s.rect(cx, 0, cx, 15), edge)
    s.put(s.rect(0, 13, 15, 13), STONE[2])
    s.put(s.rect(0, 14, 15, 14), STONE[1])
    s.put(s.rect(0, 15, 15, 15), INK)
    return calm(s)


# --- moving platform -------------------------------------------------------------------------
def moving_platform(f):
    """A plank deck in an iron tray, carried by a lift crystal. The top surface is row 3."""
    s = Spr(48, 16)
    deck = s.rect(1, 3, 46, 8)
    ring(s, deck)
    s.put(s.rect(1, 3, 46, 3), WOOD_HI)
    s.put(s.rect(1, 4, 46, 4), WOOD[4])
    s.put(s.rect(1, 5, 46, 5), WOOD[3])
    for x in (15, 32):
        s.put(s.rect(x, 4, x, 5), WOOD[1])
    s.put(s.rect(1, 6, 46, 6), INK)
    s.put(s.rect(1, 7, 46, 7), IRON[3])
    s.put(s.rect(1, 8, 46, 8), IRON[1])
    for x0 in (1, 42):                      # end caps hold the planks: iron shoes with a lamp
        s.put(s.rect(x0, 3, x0 + 4, 8), IRON[2])
        s.put(s.rect(x0, 3, x0 + 4, 3), IRON[4])
        s.put(s.rect(x0, 8, x0 + 4, 8), IRON[1])
        s.put(s.rect(x0 + 5 if x0 < 9 else x0 - 1, 3, x0 + 5 if x0 < 9 else x0 - 1, 8), INK)
        s.put(s.rect(x0 + 1, 5, x0 + 3, 6), TEAL[4] if f else TEAL[3])
    # the cradle: two struts and the crystal
    cradle = s.poly([(14, 9), (34, 9), (30, 12), (18, 12)])
    ring(s, cradle & s.rect(0, 9, 47, 14))
    s.put(cradle, IRON[2])
    s.put(cradle & s.rect(0, 11, 47, 11), IRON[1])
    gem = s.poly([(19.6, 8), (28.4, 8), (28.4, 11), (24, 15.2), (19.6, 11)])
    ring(s, gem)
    s.put(s.rect(0, 15, 47, 15), 0)
    s.put(gem, TEAL[4] if f else TEAL[3])
    s.put(gem & s.rect(0, 0, 23, 15), TEAL[3] if f else TEAL[2])
    s.put(gem & s.rect(22, 9, 25, 10 + f), TEAL[5] if f else TEAL[4])
    return calm(s)


# --- crumbling ledge -------------------------------------------------------------------------
# Three loose stones on a rotten batten. Outlines around their own top centre; the surface is row 0.
STONES = [
    (2.5, [(-2.5, 0), (2.5, 0), (2.5, 3.4), (1.2, 4.6), (-1.4, 4.6), (-2.5, 3.2)]),
    (8.0, [(-2.0, 0), (2.9, 0), (2.9, 4.2), (1.4, 6.6), (-1.0, 6.6), (-2.0, 5.0)]),
    (13.5, [(-1.9, 0), (2.5, 0), (2.5, 3.4), (1.0, 4.8), (-0.8, 5.4), (-1.9, 4.4)]),
]


def loose(s, k, dx=0.0, dy=0.0, deg=0.0, tones=(STONE[2], STONE[3], STONE[4])):
    cx, pts = STONES[k]
    m = s.poly(kit.xform(pts, (cx + dx, 2.5 + dy), deg, pivot=(0, 2.5))) & s.rect(0, 0, 15, 14)
    if not m.any():
        return
    ring(s, m & s.rect(0, 0, 15, 13), tones[-1] if len(tones) > 3 else INK)
    s.put(m, tones[1])
    s.put(m & ~R.shift(m, 0, 1), tones[2])
    s.put(m & ~R.shift(m, 0, -1), tones[0])


def grains(s, pts):
    for k, (x, y) in enumerate(pts):
        s.put(s.rect(x, y, x + 1, y + (k % 2)) & ~s.alpha, GRIT[1])


def crumble(stage, f=0):
    s = Spr(16)
    if stage == "solid":
        for k in range(3):
            loose(s, k)
    elif stage == "shake":                  # the stones jolt against each other, grit pours
        for k in range(3):
            loose(s, k, 0, (k + f) % 2)
        grains(s, [(3, 8 + f * 3), (9, 11 - f * 2), (12, 8 + f * 4)])
    elif stage == "fall":                   # the middle goes first, the ends tip after it
        path = [((0, 1, -8), (0, 3, 6), (0, 1, 8)), ((0.6, 4, -24), (0, 7, 18), (-0.6, 3, 22)),
                ((1.2, 9, -50), (0.4, 12, 40), (-1.0, 8, 46))][f]
        for k, (dx, dy, deg) in enumerate(path):
            loose(s, k, dx, dy, deg)
        grains(s, [[(5, 9), (10, 8)], [(3, 1), (12, 13)], [(6, 2), (11, 5)]][f])
    elif stage == "gone":                   # a faint memory of the stones: it comes back
        for k in range(3):
            cx, pts = STONES[k]
            s.put(s.poly(kit.xform(pts, (cx, 0))) & s.rect(0, 0, 15, 2), (*STONE[3][:3], 60))
        return s
    else:                                   # reform: the stones float up and click in one by one
        path = [((0, 6), (0, 9), (0, 8)), ((0, 1), (0, 5), (0, 4)), ((0, 0), (0, 2), (0, 1))][f]
        for k, (dx, dy) in enumerate(path):
            loose(s, k, dx, dy, 0, (STONE[1], STONE[2], STONE[3]) if dy > 1 else (STONE[2], STONE[3], STONE[4]))
    return calm(s)


# --- drops -----------------------------------------------------------------------------------
def coin(f):
    """A thick coin with a lantern flame struck on one side and a ring on the other."""
    s = Spr(16)
    w = (5.3, 4.4, 2.5, 1.0, 2.5, 4.4)[f]
    m = s.ell(8, 8, w, 5.3)
    ring(s, m)
    s.put(m, GOLD[3])
    if f == 3:                              # on edge: the milled rim catches the light
        s.put(m, GOLD[4])
        s.put(m & s.rect(0, 9, 15, 15), GOLD[2])
        return s
    s.put(m & ~R.shift(m, 1, 0), GOLD[2])
    s.put(m & ~R.shift(m, 0, -1), GOLD[2])
    s.put(m & ~R.shift(m, 0, 1), GOLD[4])
    s.put(m & ~R.shift(m, -1, 0) & s.rect(0, 0, 15, 8), GOLD[4])
    if f == 0:
        s.stamp([".gg.", "gggg", "gggg", ".gg."], 6, 6, {"g": GOLD[1]})
    elif f in (1, 5):
        s.put(s.rect(7, 6, 8, 9) if f == 1 else s.rect(7, 7, 8, 8), GOLD[1])
    else:
        s.put(s.rect(8 if f == 2 else 7, 6, 8 if f == 2 else 7, 9), GOLD[1])
    return calm(s)


GLASS = {"K": INK, "g": BONE[3], "w": BONE[5], "q": hx("8d8aa6"), "s": WOOD[2], "t": WOOD[4]}
FLASKS = {
    # round and fat, a heart of red
    "health": (["....KKKK....", "....KttK....", "...KKssKK...", "...KqggqK...", "..KKqggqKK..", ".KqqggggqqK.",
                "Kq33333333qK", "Kq2w33333 qK".replace(" ", "3"), "Kq2w222222qK", "Kq12222221qK", ".Kq111111qK.",
                "..KKKKKKKK.."], (CRIMSON[2], CRIMSON[3], CRIMSON[4])),
    # a tall drop of blue, pointed foot in a stand
    "mana": (["....KKKK....", "....KttK....", "....KssK....", "...KqggqK...", "..Kq3333qK..",
              "..K2w3333K..", "..K2w2222K..", "..K122222K..", "...K1222K...".replace("1222", "1122"), "...KK11KK...",
              "...KssssK...", "...KKKKKK..."], (NAVY[2], NAVY[3], NAVY[4])),
    # a wide wedge of green with a slanted neck
    "swift": (["......KKKK..", "......KttK..", ".....KKssK..", "....KqggK...", "....KqggK...", "...Kq33qK...",
               "..Kq2333qK..", "..K2w3333K..", ".K22w22223K.", "K1122222223K", "K1111111111K", "KKKKKKKKKKKK"],
              (MOSS[2], MOSS[3], MOSS[4])),
}


def potion(kind, f):
    """Three bottles with their own outline: round, tall, wedge. They bob; a glint runs up the glass."""
    s = Spr(16)
    art, (lo, mid, hi) = FLASKS[kind]
    y = 14 - len(art) + (0, -1, -1, 0)[f]
    s.stamp(art, 2, y, {**GLASS, "1": lo, "2": mid, "3": hi})
    if f in (1, 2):                         # the liquid lags the bob: bubbles
        x, yy = ((7, y + 8), (8, y + 6))[f - 1]
        s.put(s.rect(x, yy, x + 1, yy), GLASS["w"])
    return s


PROPS = {
    # hurts at 0.6 and more (frames 0 and 1); the last frame is the warning
    "spikes": lambda: {"static": [spikes(1.0)], "retract_cycle": [spikes(t) for t in (1.0, 0.65, 0.2, 0.0, 0.0, 0.35)]},
    "moving_platform": lambda: {"idle": [moving_platform(f) for f in range(2)]},
    "crumble_ledge": lambda: {"solid": [crumble("solid")], "shake": [crumble("shake", f) for f in range(2)],
                              "fall": [crumble("fall", f) for f in range(3)], "gone": [crumble("gone")],
                              "reform": [crumble("reform", f) for f in range(3)]},
    "coin_drop": lambda: {"spin": [coin(f) for f in range(6)]},
    "potion_drop": lambda: {k: [potion(k, f) for f in range(4)] for k in ("health", "mana", "swift")},
}
