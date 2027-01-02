"""Lanternrest's furniture: dressing mirror, event beacon, Trial Gate, lodging door, furnisher's
cart, the players' market, the friends' chest and the stalls of the rescued NPCs (npcs/stalls.png).
Same town look as hub_stations.py.
"""
from __future__ import annotations

import numpy as np

import artkit as kit
from artkit import CRIMSON, EMBER, GOLD, INK, MOSS, NAVY, SLATE, STEEL, STONE, TEAL, WOOD, Spr
from redraw.eaves_stalls import nan_stall, whisk_sheet, whisk_stall
from redraw.hub_stations import CLAY, KEY, PAPER, SOOT, beam, fire, lantern, loop, post, slab

R = kit.R
ROSE = kit.ramp("35173c", "68294c", "a0415a", "cf6a68", "eda287", "fbd9b4")


# --- dressing mirror -------------------------------------------------------------------------
def mirror(f=0):
    """A tall oval glass in a brass frame on a wooden stand, a rose scarf thrown over one side."""
    s = Spr(32, 48)
    # stand: two posts, a stretcher and splayed feet
    for x in (3, 26):
        s.put(s.rect(x - 1, 17, x + 3, 44), INK)
        post(s, x, 17, x + 2, 43)
        s.stamp(["KKKKK", "KhihK", "KghgK"], x - 1, 14, KEY)
    s.put(s.rect(2, 39, 29, 43), INK)
    beam(s, 3, 40, 28, 42)
    for x, art in ((1, [".KttsK.", "KtttssK", "KsssrrK", "KKKKKKK"]), (24, [".KstsK.", "KstttsK", "KrssssK", "KKKKKKK"])):
        s.stamp(art, x, 43, KEY)
    frame = s.ell(16, 21, 10.8, 17.5)
    glass = s.ell(16, 21, 7.8, 14.5)
    s.put(R.dilate(frame), INK)
    s.put(frame, GOLD[2])
    s.put(frame & s.ell(16.8, 19.6, 10.4, 17.0), GOLD[3])
    s.put(frame & ~R.shift(frame, 0, -1), GOLD[1])
    s.put(frame & s.rect(17, 4, 23, 8) & ~R.shift(frame, 0, 1), GOLD[4])
    s.put(R.dilate(glass), INK)
    # glass: deep teal below, pale above, a broad gleam that slides across
    s.put(glass, TEAL[2])
    s.put(glass & s.ell(17.5, 17, 7.5, 12), TEAL[3])
    x = (40, 4, 11, 40)[f]
    for a, b, tone in ((0, 6, TEAL[4]), (2, 4.4, TEAL[5])):
        s.put(glass & s.poly([(x + a, 38), (x + b, 38), (x + b + 10, 4), (x + a + 10, 4)]), tone)
    # crest and foot of the frame
    s.stamp([".KK...KK.", "KhiKKKihK", "KghiJihgK", ".KgiWigK.", "..KghgK..", "...KKK..."], 12, 1, KEY)
    s.stamp([".KKK.", "KhhhK", ".KgK."], 14, 37, KEY)
    if f == 3:                              # the gleam leaves by the rim
        s.stamp(["..w..", "..w..", "wwwww", "..w..", "..w.."], 6, 5, KEY)
    # scarf
    cloth = s.blob([(21, 5), (25, 8), (28.6, 14), (29, 22), (28, 31), (25, 32.5), (23.6, 26), (24, 18), (22, 11), (19, 7)])
    s.put(R.dilate(cloth) & s.rect(1, 1, 30, 46), INK)
    s.put(cloth, ROSE[2])
    s.put(cloth & s.poly([(21, 5), (25, 8), (28.5, 14), (29, 24), (27, 24), (25.6, 14), (20, 7)]), ROSE[3])
    s.put(cloth & s.line((25, 15), (25, 31)), ROSE[1])
    s.put(cloth & s.rect(23, 29, 29, 29), GOLD[3])
    return s


# --- world-event beacon ----------------------------------------------------------------------
def beacon(state, f=0):
    """The great lantern on its mast. Dormant: dark glass, pennant hanging limp. Lit: fire in the
    glass, pennant flying. Triumph: the fire breaks out of the cage and throws rays."""
    s = Spr(32, 64)
    lit, win = state != "dormant", state == "triumph"
    # stepped foot
    s.put(s.rect(4, 58, 27, 63) | s.rect(7, 53, 24, 58), INK)
    for x0, x1 in ((5, 14), (15, 26)):
        slab(s, x0, 59, x1, 62)
    for x0, x1 in ((8, 17), (18, 23)):
        slab(s, x0, 54, x1, 57)
    s.stamp([".cd", "bcc", "abb"], 4, 60, KEY)
    # mast
    s.put(s.rect(12, 28, 19, 53), INK)
    post(s, 13, 28, 18, 53)
    s.put(s.rect(14, 28, 14, 53), WOOD[2])
    s.put(s.rect(17, 28, 17, 53), WOOD[3])
    for y in (31, 48):
        s.stamp(["KKKKKKKKKK", "KghhhhiihK", "KfgggggggK", "KKKKKKKKKK"], 11, y, KEY)
    # banner on a yard under the lantern: furled / hanging / one on either side
    for side in (1, -1) if win else (1,):
        x0 = 20 if side > 0 else 4
        s.put(s.rect(19, 34, 29, 36) if side > 0 else s.rect(2, 34, 12, 36), INK)
        s.put(s.rect(19, 35, 28, 35) if side > 0 else s.rect(3, 35, 12, 35), GOLD[2])
        if not lit:
            s.stamp(["KDDCDDCK", "KCCBCCBK", ".KKKKKK."], x0, 36, KEY)
            continue
        sway = (0, .8, 1.6, 1.0, 0, -.8)[f if side > 0 else (f + 3) % 6]
        cells = [(x0 + i + int(round(sway * r / 13)), 37 + r, i) for r in range(15) for i in range(8)
                 if r < 10 + abs(i - 3.5) * 1.3]
        cloth = s.px(*[(x, y) for x, y, _ in cells])
        s.put(R.dilate(cloth) & s.rect(1, 36, 30, 57), INK)
        s.put(cloth, CRIMSON[3])
        s.put(s.px(*[(x, y) for x, y, i in cells if i < 2]), CRIMSON[2])
        s.put(s.px(*[(x, y) for x, y, i in cells if i > 5]), CRIMSON[4])
        s.stamp([".hh.", "hiih", "hiih", ".hh."], x0 + 2, 40, KEY)
    # lantern: glass between a brass dish and a peaked roof
    glass = s.poly([(8, 25), (6.5, 17), (8, 11), (24, 11), (25.5, 17), (24, 25)])
    if win:                                 # the fire breaks out on both sides
        for cx, k in ((7, 0), (25, 3)):
            fire(s, cx, 24, 5.4, 17, f + k, 6, clip=s.rect(1, 8, 30, 24) & ~s.rect(5, 1, 26, 12))
    s.put(R.dilate(glass), INK)
    s.put(glass, EMBER[1] if lit else SLATE[1])
    if lit:
        s.put(glass & s.ell(16, 20, 8 if win else 7, 8 if win else 6.5), EMBER[2])
        fire(s, 16, 24, 7.6 if win else 5.6, 14.5 if win else 11.5, f, 6,
             tones=(EMBER[3], EMBER[4], EMBER[5]), clip=glass)
    else:
        s.put(glass & s.poly([(18, 25), (22, 11), (25, 11), (21, 25)]), SLATE[2])
        s.stamp(["..1..", ".121.", "12221"], 14, 22, KEY)
    for a, b in (((11, 11), (11, 25)), ((20, 11), (20, 25))):
        s.put(s.line(a, b), GOLD[2] if lit else GOLD[1])
    for a, b, tone in (((7, 11), (6, 17), 2), ((6, 17), (7, 25), 2), ((24, 11), (25, 17), 3), ((25, 17), (24, 25), 3)):
        s.put(s.line(a, b), GOLD[tone])
    s.stamp([
        "KKKKKKKKKKKKKKKKKKKKKK",
        "KghhiihhhhhhhhhhhiihgK",
        ".KKfgggggggggggggffKK.",
        "...KKKffggggggffKKK...",
        "......KKKKKKKKKK......"], 5, 24, KEY)
    roof = s.poly([(4.6, 12), (10, 7.2), (14, 3), (18, 3), (22, 7.2), (27.4, 12)])
    s.put(R.dilate(roof), INK)
    s.put(roof, STEEL[1])
    s.put(roof & s.poly([(16, 2), (18, 3), (27.4, 12), (19, 12)]), STEEL[2])
    s.put(s.rect(5, 11, 26, 11), GOLD[2] if lit else GOLD[1])
    s.stamp([".KK.", "KijK" if lit else "KghK", ".KK."], 14, 1, KEY)
    if lit:                                 # sparks escape past the roof
        side = ((4, 9), (3, 7), (4, 5), (28, 9), (29, 7), (28, 5))[f]
        s.put(s.px(side, (side[0], side[1] + 1)), EMBER[4])
        air = ~s.alpha & s.rect(1, 1, 30, 40)           # the engine has no light for it: a small halo
        for r, a in ((14 + f % 2, 45), (11 + f % 2, 40)):
            s.put(air & s.ell(16, 17, r, r), (*GOLD[3][:3], a if r > 12 else 85))
    return s


# --- the two doors ----------------------------------------------------------------------------
# Their masonry is a step darker than the stations' and its outer line is the wall's own shadow, so
# they sit in the piece of wall behind them (doors.py); lamps, seal and leaf keep their light.
WALL = [STONE[0], kit.hx("2f2844"), kit.hx("473e5e"), kit.hx("655a78"), kit.hx("857a8c")]
WALL_LINE = kit.hx("1f1830")


def settle(s, keep):
    """The outer ink line turns into WALL_LINE, but not where `keep` (lamps) needs it."""
    rim = s.alpha & R.dilate(~s.alpha, diag=True) & (s.rgba[..., :3] == INK[:3]).all(axis=-1) & ~keep
    s.put(rim, WALL_LINE)
    return s


# --- Trial Gate ------------------------------------------------------------------------------
def trial_gate(f=0):
    """Two pillars, a peaked lintel and a sealed door; the seal's light climbs the seam."""
    s = Spr(48, 64)
    lintel = s.poly([(2, 17), (2, 11), (12, 5), (24, 2), (36, 5), (46, 11), (46, 17), (38, 19), (24, 15), (10, 19)])
    s.put(s.rect(3, 14, 44, 63), INK)
    # door leaves, set back in shadow
    for x0, x1 in ((11, 23), (24, 36)):
        s.put(s.rect(x0, 16, x1, 62), SLATE[1])
        for y0, y1 in ((20, 32), (34, 48), (50, 61)):
            slab(s, x0 + 1, y0, x1 - 1, y1, SLATE, 0, 2, 2)
            s.put(s.rect(x0 + 2, y0, x1 - 1, y0), SLATE[3])
    # seal: a ring over both leaves, and the seam with a pulse that climbs through it
    ring = s.ell(24, 41, 9, 9) & ~s.ell(24, 41, 6.4, 6.4)
    s.put(R.dilate(ring), SLATE[0])
    s.put(ring, TEAL[2])
    s.put(s.rect(22, 25, 25, 61), SLATE[0])
    s.put(s.rect(23, 25, 24, 61), TEAL[3])
    head = 61 - f * 6
    s.put(s.rect(23, max(25, head - 9), 24, head), TEAL[5])
    s.put((s.rect(22, max(26, head - 7), 25, head - 2)) & ~s.rect(23, 0, 24, 63), TEAL[3])
    hot = ring & s.rect(0, head - 11, 47, head - 1)
    s.put(hot, TEAL[4])
    s.put(ring & s.rect(23, 0, 24, 63), TEAL[4])
    s.stamp(["..KK..", ".KJJK.", "KJWWJK", "KJWWJK", ".KJJK.", "..KK.."] if f in (2, 3) else
            ["..KK..", ".KIIK.", "KIJJIK", "KIJJIK", ".KIIK.", "..KK.."], 21, 38, KEY)
    # pillars
    for x0 in (4, 37):
        s.put(s.rect(x0 - 1, 14, x0 + 7, 63), INK)
        for y0, y1 in ((16, 27), (28, 41), (42, 56)):
            slab(s, x0, y0, x0 + 6, y1, WALL)
        s.put(s.rect(x0 - 2, 56, x0 + 8, 63), INK)
        slab(s, x0 - 1, 57, x0 + 7, 62, WALL)
        s.put(s.rect(x0 - 1, 29, x0 + 7, 32), INK)
        s.put(s.rect(x0, 30, x0 + 6, 30), GOLD[3])
        s.put(s.rect(x0, 31, x0 + 6, 31), GOLD[1])
    # lintel
    s.put(R.dilate(lintel), INK)
    s.put(lintel, WALL[2])
    s.put(lintel & ~R.shift(R.shift(lintel, 0, 1), 0, 1), WALL[3])
    s.put(lintel & ~R.shift(lintel, 0, 1), WALL[4])
    s.put(lintel & ~R.shift(lintel, 0, -1), WALL[1])
    for a, b in (((12, 6), (13, 17)), ((35, 6), (34, 17))):
        s.put(s.line(a, b) & lintel, WALL[1])
    s.stamp([
        ".KKKKKKKKKK.",
        "KghhiiiihhgK",
        "KghKKKKKKhgK",
        "KgKHIJJIHKgK",
        ".KgKIWWIKgK.",
        ".KgKHJJHKgK.",
        "..KgKHHKgK..",
        "...KgKKgK...",
        "....KggK....",
        ".....KK....."], 18, 3, KEY)
    s.stamp([".cdd.", "bccdd", "abbcc", ".ab.b", ".a..."], 3, 9, KEY)
    s.stamp([".cd.", "bccd", "abbb"], 41, 60, KEY)
    s.stamp(["..d..", ".ccd.", "bcccd", "abbcb"], 1, 59, KEY)
    for x, y, k in ((14, 18, 0), (24, 13, 2), (33, 18, 3)):
        lantern(s, x, y, f + k, (0, 1, 1, 0, -1, -1))
    return settle(s, s.rect(9, 18, 38, 40))


# --- lodging door ----------------------------------------------------------------------------
def lodge_door(f=0):
    """A round-topped oak door with a lit pane, a tiled porch roof and a lantern on a bracket."""
    s = Spr(32, 48)
    wall = s.rect(3, 15, 26, 47)
    s.put(wall | s.rect(2, 43, 27, 47), INK)
    for y0, y1 in ((16, 22), (23, 30), (31, 37), (38, 43)):
        slab(s, 4, y0, 7, y1, WALL)
        slab(s, 22, y0, 25, y1, WALL)
    s.put(s.rect(7, 16, 22, 22), WALL[1])
    slab(s, 3, 44, 26, 46, WALL, mid=3, hi=4)
    door = s.rect(8, 21, 21, 43) | s.ell(15, 21, 7, 6)
    s.put(R.dilate(door), INK)
    s.put(door, WOOD[3])
    s.put(door & (s.rect(8, 0, 8, 47) | s.rect(12, 0, 12, 47) | s.rect(17, 0, 17, 47)), WOOD[1])
    s.put(door & (s.rect(9, 0, 9, 47) | s.rect(13, 0, 13, 47) | s.rect(18, 0, 18, 47)), WOOD[4])
    for y in (31, 40):
        s.put(s.rect(8, y, 18, y), GOLD[2])
        s.put(s.rect(8, y + 1, 18, y + 1), GOLD[0])
    # pane with the hearth's light behind it
    s.put(s.ell(15, 23, 5, 5), INK)
    s.put(s.ell(15, 23, 4, 4), EMBER[4])
    glow = ((15, 24.5, 2.6, 2), (15.6, 24, 3, 2.4), (14.6, 24.4, 2.6, 2.4), (14.4, 25, 2.2, 1.6))[f]
    s.put(s.ell(15, 23, 4, 4) & s.ell(*glow), EMBER[5])
    s.put(s.ell(15, 23, 4, 4) & (s.rect(14, 0, 14, 47) | s.rect(0, 22, 31, 22)), WOOD[1])
    s.stamp(["KK.", "hiK", "ghK", "KK."], 19, 34, KEY)
    # porch roof
    roof = s.poly([(2, 16), (6, 8), (12, 4), (18, 4), (24, 8), (28, 16)])
    s.put(R.dilate(roof), INK)
    s.put(roof, CLAY[2])
    for y in (7, 11, 15):
        s.put(roof & s.rect(0, y, 31, y), CLAY[1])
    for y in (4, 8, 12):
        s.put(roof & s.rect(0, y, 31, y), CLAY[4] if y == 4 else CLAY[3])
    s.put(roof & s.px(*[(x, y) for y, xs in ((9, (9, 15, 21)), (10, (9, 15, 21)), (13, (6, 12, 18, 24)), (14, (6, 12, 18, 24)),
                                             (5, (13, 18)), (6, (13, 18))) for x in xs]), CLAY[1])
    s.stamp([".cdd", "bccd", "abb.", ".a.."], 4, 9, KEY)
    s.stamp(["..d.", ".ccd", "bccc"], 2, 45, KEY)
    lantern(s, 26, 17, f)
    return settle(s, s.rect(23, 17, 31, 30))


# --- furnisher's cart ------------------------------------------------------------------------
def lodge_cart(f=0):
    """A striped awning over a cart of wares: an armchair, a lamp and rolled rugs."""
    s = Spr(48, 40)
    for x in (4, 41):
        s.put(s.rect(x - 1, 10, x + 3, 27), INK)
        post(s, x, 10, x + 2, 27)
    # wares
    s.put(s.rect(8, 11, 39, 24), SOOT)
    s.put(s.rect(8, 11, 39, 24), WOOD[0])
    s.stamp(["KKKK.....", "KLLLK....", "KLLLK....", "KLLLKKKKK", "KLLLLLLLK", "KMMLLLLMK", "KMMMMMMMK", "KqKKKKKqK"],
            10, 16, {**KEY, "L": ROSE[3], "M": ROSE[2]})
    lamp = ["..KKKK..", ".KyyyyK.", "KoywwyoK", "KooyyyoK", "KKKKKKKK", "...gK...", "...gK...", "..KgKK..", ".KghhgK."]
    s.stamp(lamp if f == 0 else [r.replace("o", "y") if i < 4 else r for i, r in enumerate(lamp)], 20, 15, KEY)
    s.stamp([".KKK.KKK.", "KbcdKUVWK", "KbcdKUVWK", "KbcdKUVWK", "KiiiKiiiK", "KbcdKUVWK", "KbcdKUVWK", "KbcdKUVWK", "KbcdKUVWK"],
            30, 15, {**KEY, "U": NAVY[2], "V": NAVY[3], "W": NAVY[4]})
    # tray and wheels
    s.put(s.rect(1, 23, 46, 27) | s.rect(3, 23, 44, 33), INK)
    beam(s, 2, 24, 45, 26)
    s.put(s.rect(4, 27, 43, 32), WOOD[2])
    for x in (11, 19, 27, 35):
        s.put(s.rect(x, 27, x, 32), WOOD[1])
        s.put(s.rect(x + 1, 27, x + 1, 32), WOOD[3])
    s.put(s.rect(4, 32, 43, 32), WOOD[1])
    for cx in (11, 37):
        w = s.ell(cx, 32.5, 6, 6)
        s.put(R.dilate(w) & s.rect(0, 0, 47, 39), INK)
        s.put(w, WOOD[3])
        s.put(w & s.ell(cx, 31.8, 5.9, 5.6) & ~s.ell(cx, 33, 5.9, 5.9), WOOD[4])
        s.put(s.ell(cx, 32.5, 4, 4), WOOD[0])
        s.put(s.rect(cx - 4, 32, cx + 3, 32) | s.rect(cx, 29, cx, 35), WOOD[3])
        s.stamp([".hh.", "hiih", "ghhg", ".gg."], cx - 2, 30, KEY)
    # awning: five broad stripes, scalloped hem that ripples
    top = s.poly([(8, 3), (40, 3), (46, 11), (2, 11)])
    hem = [(2, 9), (11, 9), (20, 9), (29, 9), (38, 9)]
    s.put(R.dilate(top), INK)
    for i, (x0, w) in enumerate(hem):
        drop = 14 - ((i + f) % 2)
        x1 = min(x0 + w - 1, 45)
        lobe = s.rect(x0, 11, x1, drop - 1) | s.rect(x0 + 1, drop, x1 - 1, drop)
        s.put(R.dilate(lobe) & s.rect(1, 11, 46, 39), INK)
    for i, (x0, w) in enumerate(hem):
        drop = 14 - ((i + f) % 2)
        x1 = min(x0 + w - 1, 45)
        lobe = s.rect(x0, 11, x1, drop - 1) | s.rect(x0 + 1, drop, x1 - 1, drop)
        a, b = 24 + (x0 - 24) * .73, 24 + (x1 + 1 - 24) * .73
        strip = top & s.poly([(a, 2), (b, 2), (x1 + 1, 11.5), (x0, 11.5)])
        ramp_ = CRIMSON if i % 2 == 0 else PAPER
        mid, lo, hi = (3, 2, 4) if i % 2 == 0 else (3, 2, 4)
        s.put(strip, ramp_[mid])
        s.put(strip & s.rect(0, 3, 47, 4), ramp_[hi])
        s.put(lobe, ramp_[lo])
    s.put(s.rect(2, 11, 45, 11), GOLD[2])
    return s


# --- players' market -------------------------------------------------------------------------
# Tarred boards: darker and cooler than the town's bare wood, still lit enough to stand in the dark.
TAR = kit.ramp("1b1226", "302138", "4a3247", "6b4753", "95685a", "c4966a")
TAG = ["QOQ", "OOO", "OOO", "NNN", "PPP"]


WARES = {                                       # 7 x 7, by (row, column) of the locker
    (0, 1): ["...q...", "...W...", "..IJI..", ".HIIJI.", ".HIIII.", ".GHHHI.", "..GGG.."],
    (1, 0): [".......", ".......", "..ChD..", ".CDhDE.", "ghhihhi", ".CDhDE.", ".BChCD."],
    (1, 2): ["...f...", "..RRf..", ".TUUV..", "TUUUVV.", "TUnUVV.", "TnnnnV.", "TUn.UV."],
    (2, 1): [".......", ".......", "...Z...", "..zZY..", ".Xz4zZ.", "xXz34zX", "1xX23Xx"],
}


def market_stall(f=0):
    """A tarred cabinet of lockers with price tags on strings; a brass scale on the counter beside
    it, under a lantern on an arm. The tags stir, the scale weighs, the lantern swings."""
    s = Spr(48)
    # counter: a plank let into the cabinet, one leg, a money box under it
    s.put(s.rect(40, 34, 44, 46), INK)
    post(s, 41, 34, 43, 45)
    s.put(s.rect(30, 38, 40, 46), INK)
    slab(s, 31, 39, 39, 45, TAR, 1, 3, 4)
    s.put(s.rect(31, 42, 39, 42), TAR[1])
    s.stamp(["hih", "gKg", "fgf"], 34, 41, KEY)
    s.put(s.rect(28, 30, 45, 35), INK)
    beam(s, 28, 31, 44, 34)
    # corner post and lamp arm
    s.put(s.rect(26, 3, 30, 14), INK)
    post(s, 27, 4, 29, 14)
    s.put(s.rect(26, 4, 42, 7) | R.dilate(s.line((30, 11), (34, 7))), INK)
    s.put(s.line((30, 11), (34, 7)) | s.line((30, 10), (33, 7)), WOOD[3])
    beam(s, 27, 5, 41, 6)
    s.stamp(["KKKK", "KhiK", "KghK", "KKKK"], 26, 3, KEY)
    lantern(s, 39, 7, f, (0, 1, 1, 0, -1, -1))
    # cabinet
    s.put(s.rect(1, 13, 31, 46), INK)
    s.put(s.rect(2, 14, 30, 45), TAR[2])
    s.put(s.rect(2, 14, 2, 45), TAR[1])
    s.put(s.rect(30, 14, 30, 45), TAR[4])
    s.put(s.rect(30, 14, 30, 28), TAR[5])       # the lantern is on this side
    for r in range(3):
        for c in range(3):
            x, y = 4 + c * 9, 16 + r * 9
            if (r + c) % 2:                     # open: something for sale in the dark
                s.put(s.rect(x, y, x + 6, y + 6), SOOT)
                s.put(s.rect(x, y + 7, x + 6, y + 7), TAR[4])
                s.stamp(WARES[(r, c)], x, y, KEY)
            else:                               # a locked door with a brass pull
                slab(s, x, y, x + 6, y + 6, TAR, 1, 3, 4)
                s.put(s.rect(x, y + 7, x + 6, y + 7), TAR[0])
                s.stamp(["i", "g"], x + 5, y + 3, KEY)
    s.put(s.rect(2, 43, 30, 45), TAR[1])
    s.put(s.rect(2, 43, 30, 43), GOLD[2])
    # cornice bound in brass
    s.put(s.rect(0, 10, 32, 14), INK)
    s.put(s.rect(1, 11, 31, 11), TAR[5])
    s.put(s.rect(1, 12, 31, 12), TAR[3])
    s.put(s.rect(1, 13, 31, 13), GOLD[2])
    # the sign: one great price tag with a coin on it
    s.stamp([
        "...KKKKKKKKKKKKK",
        "..KOOOOOOOOOOOOK",
        ".KOOOOOOhhhOOOOK",
        "KNOKKOOhiihgOOOK",
        "KNNKKNNhihhgNNNK",
        ".KNNNNNNgggNNNNK",
        "..KQQQQQQQQQQQQK",
        "...KKKKKKKKKKKKK"], 7, 3, KEY)
    s.put(s.px((10, 6), (9, 6), (8, 7), (7, 8), (6, 8), (5, 9), (4, 9)), CRIMSON[3])
    # price tags on strings: every locked door but one, which is free
    for k, (x, y) in enumerate(((5, 16), (14, 25), (23, 34), (23, 16))):
        d = (0, 0, 1, 1, 0, 0)[(f + 2 * k) % 6]
        s.put(s.px((x + 1, y - 1), (x + 1, y)), CRIMSON[3])
        s.stamp(TAG, x + d, y + 1, KEY)
    # scale: a post, a beam that tips, two pans
    tip = (0, 1, 1, 0, -1, -1)[f]
    s.stamp(["..KK..", "..hK..", "..gK..", "..gK..", "..gK..", "..gK..", "..gK..", ".KhgK.", "KhhggK"], 36, 22, KEY)
    for side in (-1, 1):
        x, y = 38 + side * 4, 23 + side * tip
        s.put(s.line((38, 23), (x, y)), GOLD[4 if side > 0 else 3])
        s.stamp([".g.", "g.g", "hih", "KgK"], x - 1, y + 1, KEY)
    s.stamp(["hi"], 38, 22, KEY)
    s.stamp([".cd", "bcc", "abb"], 1, 43, KEY)
    s.stamp(["cd.", "bcd"], 43, 44, KEY)
    s.rgba = np.roll(s.rgba, 1, axis=1)     # in the middle of its cell, a free column on either side
    return s


# --- friends' chest --------------------------------------------------------------------------
# One ribbon for each friend: tails, band, knot.
RIBBONS = ((8, (CRIMSON[2], CRIMSON[3], CRIMSON[4])), (16, (TEAL[2], TEAL[3], TEAL[4])),
           (30, (MOSS[2], MOSS[3], MOSS[4])), (38, (NAVY[2], NAVY[3], NAVY[4])))


def bow(s, x, y, tones, d):
    """A bow at (x, y), its tails blown `d` px aside, a paper name tag on one of them."""
    key = {**KEY, "1": tones[0], "2": tones[1], "3": tones[2]}
    s.stamp([".KK.KK.", "K33K32K", "K23222K", ".K222K."], x - 3, y - 2, key)
    s.stamp(["K1K2K", "K1K2K"], x - 2, y + 2, key)
    s.stamp(["K1KNNK", "KKKOOK", ".KNNK."], x - 2 + d, y + 4, key)


def friends_chest(is_open=False, f=0):
    """A long, low sea chest with rope handles; every friend has tied a ribbon round its lid."""
    s = Spr(48, 40)
    if is_open:                             # the lid stands up behind, ribbons still round it
        lid = s.rect(2, 7, 45, 21) | s.rect(3, 5, 44, 6) | s.rect(5, 4, 42, 4)
        s.put(R.dilate(lid), INK)
        s.put(lid, GOLD[2])
        s.put(lid & ~R.shift(lid, 0, 1), GOLD[4])
        s.put(s.rect(6, 7, 41, 21), TAR[1])
        s.put(s.rect(6, 7, 41, 8), TAR[0])
        for x, tones in RIBBONS:
            s.put(s.rect(x - 1, 4, x + 1, 21), tones[1])
            s.put(s.rect(x - 1, 4, x - 1, 21), tones[0])
        s.put(s.rect(6, 15, 41, 22), SOOT)
        # what friends left for each other: a flask, a rolled map, a helmet, a parcel, coins
        s.stamp(["..KKK..", "..KqK..", ".KKWKK.", "KIJJWIK", "KHIIJIK", "KHHIIIK", "KGHHHHK"], 7, 13, KEY)
        s.stamp(["....KKK", "..KKOOK", "KKNNOPK", "KNNRNKK", "KQNNK..", "KKKK..."], 14, 15, KEY)
        s.stamp(["..KKKKK..", ".KUUVVVK.", "KTUUUVVVK", "KTUUUUVVK", "KghhhhhiK", "KTnnUnnVK"], 20, 14, KEY)
        s.stamp(["KKKKKKKK", "KEEooEEK", "KDDooDDK", "KooooooK", "KDDooDDK", "KDDooDDK"], 28, 14,
                {**KEY, "o": CRIMSON[3]})
        s.stamp([".KKK..", "KhiiK.", "KghhKK", "KhiihK", "KghhgK"], 36, 16, KEY)
    # body: three planks, brass on the corners and round the rim
    s.put(s.rect(1, 20, 46, 38), INK)
    s.put(s.rect(2, 21, 45, 37), TAR[3])
    for y in (28, 33):
        s.put(s.rect(2, y, 45, y), TAR[1])
        s.put(s.rect(2, y + 1, 45, y + 1), TAR[4])
    s.put(s.rect(2, 37, 45, 37), TAR[1])
    s.put(s.rect(2, 21, 45, 21), GOLD[4 if is_open else 1])
    s.put(s.rect(2, 22, 45, 23), GOLD[2])
    s.put(s.rect(2, 24, 45, 24), TAR[1])
    for x in (2, 42):
        s.put(s.rect(x, 22, x + 3, 37), GOLD[2])
        s.put(s.rect(x, 22, x, 37), GOLD[1])
        s.put(s.rect(x + 3, 22, x + 3, 37), GOLD[3])
        s.stamp(["ii", "hi"], x + 1, 34, KEY)
    if not is_open:                         # the lid: a low barrel
        lid = s.rect(2, 14, 45, 21) | s.rect(3, 12, 44, 13) | s.rect(5, 11, 42, 11) | s.rect(8, 10, 39, 10)
        s.put(R.dilate(lid), INK)
        s.put(lid, TAR[3])
        s.put(lid & s.rect(0, 0, 47, 12), TAR[4])
        s.put(lid & ~R.shift(lid, 0, 1), TAR[5])
        s.put(lid & s.rect(0, 15, 47, 15), TAR[1])
        for x in (2, 42):
            s.put(lid & s.rect(x, 0, x + 3, 21), GOLD[2])
            s.put(lid & s.rect(x + 3, 0, x + 3, 21), GOLD[3])
        s.put(s.rect(2, 19, 45, 20), GOLD[3])
        s.put(s.rect(2, 21, 45, 21), INK)
        for x, tones in RIBBONS:
            s.put(lid & s.rect(x - 1, 0, x + 1, 20), tones[1])
            s.put(lid & s.rect(x - 1, 0, x - 1, 20), tones[0])
            s.put(lid & s.rect(x - 1, 0, x + 1, 10), tones[2])
        for k, (x, tones) in enumerate(RIBBONS):
            bow(s, x, 21, tones, (0, 1, 0, 0)[(f + k) % 4])
    # clasp: a brass ring, no lock
    s.stamp([".KKKK.", "KhiihK", "KhKKhK", "KghhgK", ".KggK.", "..KK.."], 21, 19, KEY)
    # rope handles
    for x in (3, 43):
        s.stamp(["KK", "NN", "QN", "PQ", "KK"], x, 28, KEY)
    s.stamp([".cd.", "bccd"], 1, 36, KEY)
    return s


# --- stalls of the rescued ------------------------------------------------------------------
def fen_stall(f=0):
    """Sister Fen's corner: a cot with a moss blanket under a rack of drying herbs that stir."""
    s = Spr(32)
    # herb rack over the cot
    for x in (3, 27):
        s.put(s.rect(x - 1, 6, x + 2, 31), INK)
        post(s, x, 6, x + 1, 30)
    s.put(s.rect(1, 5, 30, 8), INK)
    beam(s, 2, 6, 29, 7)
    herb = [".KKK.", "KcddK", "KbcdK", "KbccK", ".KbK.", "..K.."]
    rose = {"K": INK, "L": ROSE[3], "M": ROSE[2]}
    s.stamp(herb, 6 + f, 8, KEY)
    s.stamp([".KKK.", "KLLLK", "KMLLK", "KMMLK", ".KMK.", "..K.."], 13, 8, rose)
    s.stamp(herb, 20 - f, 8, KEY)
    # cot
    s.put(s.rect(1, 21, 30, 29), INK)
    s.put(s.rect(1, 28, 5, 31) | s.rect(26, 28, 30, 31), INK)
    beam(s, 2, 26, 29, 28)
    post(s, 2, 28, 4, 30)
    post(s, 27, 28, 29, 30)
    s.stamp([".KKKKKK.", "KNOOOOOK", "KQNNOONK", "KQQNNNNK"], 2, 21, KEY)
    cover = s.poly([(9, 22), (12, 20.6), (26, 21), (29.6, 23), (30, 28), (9, 28)])
    s.put(R.dilate(cover) & s.rect(1, 1, 30, 30), INK)
    s.put(cover, MOSS[2])
    s.put(cover & ~R.shift(R.shift(cover, 0, 1), 0, 1), MOSS[3])
    s.put(cover & (s.rect(14, 21, 15, 30) | s.rect(24, 21, 25, 30)), MOSS[4])
    s.put(cover & s.rect(9, 27, 30, 27), MOSS[1])
    return s


def nell_stall(f=0):
    """Nell's workbench: a brass bird half built, flapping its one wing, tools and cogs about."""
    s = Spr(32)
    # tool board
    s.put(s.rect(18, 4, 30, 20), INK)
    s.put(s.rect(19, 5, 29, 19), WOOD[2])
    s.put(s.rect(19, 5, 29, 5), WOOD[4])
    s.stamp(["VVV", "UUU", ".t.", ".t.", ".t.", ".t."], 20, 8, KEY)
    s.stamp([".hh.", "h..h", "h..h", ".hh."], 25, 8, KEY)
    s.stamp(["UU", "U.", "UU"], 26, 14, KEY)
    # bench
    s.put(s.rect(1, 20, 30, 24), INK)
    beam(s, 2, 21, 29, 23)
    for x in (3, 25):
        s.put(s.rect(x - 1, 24, x + 4, 31), INK)
        post(s, x, 24, x + 3, 30)
    s.put(s.rect(7, 28, 24, 30), INK)
    beam(s, 7, 28, 24, 29)
    s.stamp(["KKKKKKKKK", "KDDDhDDDK", "KCCCgCCCK", "KCCCCCCCK"], 11, 25, KEY)
    # the bird
    wing = [["KK......", "KhKK....", "KghhK...", ".KghhK..", "..KghhK."],
            ["........", "........", "KKKK....", "KghhKK..", ".KgghhhK"]][f]
    s.stamp([
        "......KKK...",
        ".....KhiiK..",
        "K....KhJJKK.",
        "gKKKKhhhhKiK",
        "KghhhhhhhKK.",
        ".KfgghhhgK..",
        "..KKfggKK...",
        "....KgKgK..."], 5, 13, KEY)
    s.stamp(wing, 4, 11, KEY)
    s.stamp([["W"], ["J"]][f], 12, 15, KEY)
    s.stamp(["hh", "gh"], 20, 19, KEY)
    return s


def tamsin_stall(f=0):
    """Tamsin's map table: the great map on an easel, charts and a candle on the desk."""
    s = Spr(32)
    # easel and map
    s.put(s.rect(25, 18, 29, 31), INK)
    post(s, 26, 18, 28, 30)
    s.put(s.rect(8, 3, 30, 19), INK)
    s.put(s.rect(9, 4, 29, 18), PAPER[3])
    s.put(s.rect(9, 4, 29, 4), PAPER[4])
    s.put(s.rect(9, 18, 29, 18) | s.rect(9, 4, 9, 18), PAPER[2])
    s.put(s.blob([(12, 9), (15, 6), (19, 7), (19, 11), (15, 13)]), TEAL[3])
    s.put(s.blob([(21, 12), (25, 9), (28, 11), (27, 16), (22, 16)]), CLAY[4])
    s.stamp(["q.......", ".q.q....", "....q.q.", "......."], 14, 14, KEY)
    s.stamp(["R.R", ".R.", "R.R"], 24, 11, {"R": CRIMSON[2]})
    # table
    s.put(s.rect(1, 22, 25, 26), INK)
    beam(s, 2, 23, 24, 25)
    for x in (3, 20):
        s.put(s.rect(x - 1, 26, x + 3, 31), INK)
        post(s, x, 26, x + 2, 30)
    s.stamp([".KKKKKKKKKKK.", "KOONNNNNNNOOK", "KQKNPPNPPNKQK", ".KKKKKKKKKKK."], 7, 19, KEY)
    s.stamp([[".y.", ".w.", "KNK", "KNK", "KhK"], ["y..", ".w.", "KNK", "KNK", "KhK"]][f], 3, 18, KEY)
    return s


def stalls():
    """32x32 cells, two frames each; rows as npcs.json lists them."""
    return kit.pack([[fn(f) for f in range(2)] for fn in (fen_stall, nell_stall, tamsin_stall, nan_stall, whisk_stall, whisk_sheet)], (32, 32), 2)


PROPS = {
    "dressing_mirror": loop(mirror, 4),
    "event_beacon": lambda: {"dormant": [beacon("dormant")], "lit": [beacon("lit", f) for f in range(6)],
                             "triumph": [beacon("triumph", f) for f in range(6)]},
    "trial_gate": loop(trial_gate, 6),
    "lodge_door": loop(lodge_door, 4),
    "lodge_cart": loop(lodge_cart, 2),
    "market_stall": loop(market_stall, 6),
    "friends_chest": lambda: {"closed": [friends_chest(f=f) for f in range(4)], "open": [friends_chest(True)]},
}
FILES = {"npcs/stalls.png": stalls}
