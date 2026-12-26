"""The corners of the two people of the Eaves (rows of npcs/stalls.png, laid out by hub_furniture.py): Nan Tallow's tea
table under the slope of the roof, Whisk's sorting place, and the sheet Whisk was found under. 32x32, two frames each."""
from __future__ import annotations

import artkit as kit
from artkit import EMBER, INK, Spr
from redraw.eaves_kit import BONE, DAY, DUST, LINEN, TICK, TIN, WALNUT, button

R = kit.R
ROSE = kit.ramp("2b1430", "50233f", "7c3b54", "a75d6b", "cf8f8c", "efc6b2")
KEY = {"K": INK, "a": WALNUT[1], "b": WALNUT[2], "c": WALNUT[3], "d": WALNUT[4], "e": WALNUT[5], "p": BONE[2], "q": BONE[3], "r": BONE[4], "s": BONE[5],
       "t": TICK[2], "T": TICK[3], "U": TICK[4], "i": TIN[1], "j": TIN[2], "k": TIN[3], "l": TIN[4], "o": EMBER[3], "y": EMBER[4], "w": DAY[5],
       "m": LINEN[2], "n": LINEN[3], "N": LINEN[4], "M": LINEN[1], "f": DUST[2], "g": DUST[3], "h": DUST[4], "R": ROSE[3], "Q": ROSE[2], "P": ROSE[4]}


def nan_stall(f=0):
    """A round table laid for whoever comes up: a cloth, a pot that is always just made, and saved candle ends on a shelf below."""
    s = Spr(32)
    for x in (6, 23):                                        # legs, turned
        s.stamp(["KKKKK", "KbcdK", "KabcK", ".KcK.", "KbcdK", "KabcK", ".KcK.", "KbcdK", "KKKKK"], x - 1, 22, KEY)
    s.stamp(["KKKKKKKKKKKKKKKKK", "KbcccccccccccdddK", "KKKKKKKKKKKKKKKKK"], 7, 27, KEY)
    for x, art in ((9, [".y.", "KrK", "KqK"]), (13, ["KKK", "KsK", "KrK"]), (17, ["KsK", "KrK", "KqK"])):      # one of them lit
        s.stamp(art, x, 25, KEY)
    top = s.poly([(2, 16), (30, 16), (31, 18), (29, 24), (26, 21.6), (23, 25), (19, 22), (16, 25.4), (12, 22), (9, 25), (6, 21.6), (3, 24), (1, 18)])
    s.put(R.dilate(top) & ~top, INK)
    s.put(top, LINEN[3])
    s.put(top & s.rect(0, 16, 31, 17), LINEN[5])
    s.put(top & s.rect(0, 16, 5, 31), LINEN[2])
    for x in (4, 10, 16, 22, 28):
        s.put(top & s.rect(x, 18, x, 31), TICK[3])
    s.put(top & s.rect(0, 18, 31, 18), LINEN[4])
    s.stamp(["....KKK.....",
             "...KlkKK....",
             "..KKKKKKKKK.",
             ".KjkklllKKlK",
             "KkKjkkkllK.K",
             "KkKjjkkklK..",
             ".KKijjkkkK..",
             "..KKKKKKK..."], 7, 8, KEY)                       # the pot, spout to the right
    s.stamp(["KKKKK.", "KstsKK", "KrtrsK", ".KqqK."], 21, 12, KEY)      # one cup
    steam = [[".h..", "..h.", ".h..", "h..."], ["..h.", ".h..", "h...", ".h.."]][f]
    s.stamp(steam, 23, 7, KEY)
    return s


def whisk_stall(f=0):
    """Everything under the dust, sorted: buttons, pins, things that might be a tooth. The dustpan stands by, not allowed to help."""
    s = Spr(32)
    # tray with three compartments
    s.stamp(["KKKKKKKKKKKKKKKKKKKKK",
             "KdddddddddddddddddddK",
             "KcKKKKKcKKKKKcKKKKKcK",
             "KcKfgfKcKKKKKcKqKpKcK",
             "KbccccccccccccccccccK",
             "KKKKKKKKKKKKKKKKKKKKK"], 1, 25, KEY)
    for x, y in ((4, 23), (6, 21)):
        button(s, x - 1, y, 4, outline=INK)
    s.stamp(["l...l.", ".l.l..", "..l...", "KKKKKK"], 9, 22, KEY)
    s.stamp([".KK.", "KgfK", "KKKK"], 16, 23, KEY)
    # the pan, on its edge against nothing in particular
    s.stamp(["KKKK", "KbdK", "KbdK", "KbdK", "KbdK", "KbdK"], 23, 9, KEY)
    s.stamp([[".U.", "U.U", ".U."], [".U.", "U.U", "UU."]][f], 24, 6, KEY)
    pan = s.poly([(22, 15), (28, 15), (31, 27), (31, 30), (18, 30), (18, 27)])
    s.put(R.dilate(pan) & ~pan & s.rect(0, 0, 31, 31), INK)
    s.put(pan, TIN[2])
    s.put(pan & s.poly([(20, 14), (22.6, 14), (19.6, 27), (19.6, 31), (17, 31), (17, 27)]), TIN[4])
    s.put(pan & s.poly([(27, 14), (30, 14), (32, 27), (32, 31), (30, 31), (30, 27)]), TIN[4])
    s.put(pan & s.rect(0, 15, 31, 16), TIN[4])
    s.put(pan & s.rect(20, 29, 29, 30), TIN[5])
    s.put(pan & (s.line((23, 19), (22, 26)) | s.line((26, 19), (27, 26))), TIN[1])
    # the list, on a nail
    s.stamp(["..KK...", ".KKKKK.", "KrrrrsK", "KrTTTsK", "KrrrrsK", "KrTTrsK", "KrrrrsK", "KrTTTsK", "KqrKKK.", "KKK...."], 7, 5, KEY)
    s.stamp(["K", "l"], 10, 4, KEY)
    s.put(s.rect(9, 8, 9, 8) | s.rect(9, 10, 9, 10), ROSE[3])
    return s


def whisk_sheet(f=0):
    """A sheet with something knee-high under it, which holds its breath, and now and then can't. Bristles look out below."""
    s = Spr(32)
    k = f
    for x in range(9, 23, 2):
        s.put(s.rect(x, 28, x + 1, 30), BONE[2 if x % 4 == 1 else 3])
    m = s.blob([(4, 30), (6.4, 26), (7.6, 18 - k), (9, 13 - k), (11.4, 7 - k), (14, 5 - k), (16.4, 8 - k), (17.4, 12.4 - k), (22, 13.4 - k), (24.4, 18 - k), (25, 25), (28, 30), (24, 28.4), (20, 30), (16, 28), (12, 30), (8, 28.4)])
    s.put(R.dilate(m) & ~m & s.rect(0, 0, 31, 31), INK)
    s.put((R.dilate(s.rect(9, 28, 23, 30)) & ~s.alpha) & s.rect(0, 0, 31, 31), INK)
    s.put(m, LINEN[3])
    s.put(m & s.blob([(2, 31), (5, 24), (8, 12), (12, 4), (12, 14), (10.4, 22), (9, 31)]), LINEN[2])
    s.put(m & s.blob([(14, 5 - k), (17, 8 - k), (19, 14 - k), (24, 16 - k), (25, 24), (27, 30), (23, 27), (21, 18 - k), (16, 14 - k)]), LINEN[4])
    for pts in (((13, 9 - k), (13, 16), (11, 27)), ((17, 15 - k), (17.4, 21), (16, 27)), ((21, 17 - k), (22, 22), (23.4, 27))):
        for a, b in zip(pts, pts[1:]):
            s.put(s.line(a, b) & R.erode(m), LINEN[1])
    s.put(m & s.rect(12, 5 - k, 15, 6 - k), DUST[4])
    s.put(s.line((6, 27), (12, 28)) & m, TICK[3])
    s.put(s.line((18, 28), (25, 27)) & m, TICK[3])
    if f:                                                   # two spots where it looks through the weave
        s.put(s.rect(18, 17, 18, 18) | s.rect(21, 17, 21, 18), LINEN[0])
    return s
