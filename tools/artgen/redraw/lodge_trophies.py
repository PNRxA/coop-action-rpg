"""What a lodging says about its owner: trophy board, plaques, the ledger's lectern; and the cursor of
the decorating mode (nine-patch frames, badges).

Every plaque is its own shape cut out of metal, so the kinds differ by outline before colour.
"""
from __future__ import annotations

import numpy as np

import artkit as kit
from artkit import CRIMSON, GOLD, GREY, INK, NAVY, VIOLET, WOOD, Spr, hx
from redraw.hub_stations import KEY, WOOD_HI, beam

R = kit.R
ROSE = kit.ramp("35173c", "68294c", "a0415a", "d86c7c", "f3a59c", "fcd9c4")

# --- plaques ---------------------------------------------------------------------------------
METAL = {**KEY, "1": CRIMSON[1], "2": CRIMSON[2], "3": CRIMSON[3], "4": CRIMSON[4], "l": NAVY[2], "m": NAVY[3], "M": NAVY[4],
         "7": VIOLET[2], "8": VIOLET[3], "9": VIOLET[4]}

BOSS = [                                    # a shield with the horned skull of the beaten
    ".KKKKKKKKKKKKKK.",
    "KhiiiiiiiiiiiijK",
    "KgN2222222222NhK",
    "KgNN22222222NNhK",
    "KgQNNNNNNNNNNNhK",
    "Kg2QOOOOOOOON2hK",
    "Kg22OKKOOKKO22hK",
    "Kg22OKKOOKKO22hK",
    ".Kg2NOOOOOON2hK.",
    ".Kg22NOKKON22hK.",
    ".Kgg22OOOO22hhK.",
    "..Kg22NKNK22hK..",
    "..Kgg222222hhK..",
    "...Kgg2222hhK...",
    "....KKgghhKK....",
    "......KKKK......",
]
TRIAL = [                                   # a round medal on two ribbon ends
    ".....KKKKKK.....",
    "...KKhiiiijKK...",
    "..KhiihhhhiijK..",
    ".KhihKKKKKKiijK.",
    ".KhhKHHIIIJKiiK.",
    "KghKGHHIIJJJKhiK",
    "KghKGHHIJWJJKhiK",
    "KghKGHHIJJJIKhiK",
    "KghKGGHHIIIIKhhK",
    ".KghKGHHHIIKhhK.",
    ".KgghKKKKKKhhhK.",
    "..KgghhhhhhhhK..",
    ".K2KKggggggKK3K.",
    ".K222KKKKKK333K.",
    "K22K22K..K33K33K",
    ".KK.KK....KK.KK.",
]
SOUNDING = [                                # a diver's plumb weight
    "......KKKK......",
    ".....KUVVVK.....",
    ".....KUKKVK.....",
    ".....KTUUVK.....",
    "......KTUK......",
    "....KKKTUKKK....",
    "...KTTUUUVVVK...",
    "..KSTTUUUUVVVK..",
    "..KSTTUUUUVVVK..",
    "..KGHHIIIIJJJK..",
    "..KGHHIIIIJJJK..",
    "...KSTTUUUVVK...",
    "....KSTTUUVK....",
    ".....KSTTUK.....",
    "......KSTK......",
    ".......KK.......",
]
COMPENDIUM = [                              # an open book
    "................",
    ".KKKKKK..KKKKKK.",
    "KNOOOOOKKOOOOOOK",
    "KNPPPPOQKOPPPPOK",
    "KNOOOOOQKOOOOOOK",
    "KNPPPPOQKOPPPPOK",
    "KNOOOOOQKOOOOOOK",
    "KNPPPOOQKOPPPOOK",
    "KNOOOOOQKOOOOOOK",
    "KQNNNNNQKNNNNNNK",
    "KllQQQQQKQQQQmmK",
    "KllllllllmmmmmMK",
    "KKKKKKK23KKKKKKK",
    "......K23K......",
    "......K2KK......",
    "......KK........",
]
SKILL = [                                   # a cut star: each point has a lit and a shaded side
    ".......KK.......",
    "......KhiK......",
    "......KhiK......",
    ".....KhhiiK.....",
    "KKKKKKhhiiKKKKKK",
    "KjjiiihhiiijjjjK",
    ".KghiihhiiiiihK.",
    "..KghhhiiiihhK..",
    "...KghhiiihhK...",
    "...KhhhiihhhK...",
    "..KghhhhhggiiK..",
    "..KghhhhgggiiK..",
    ".KghhgKKKKgghiK.",
    ".KggKK....KKghK.",
    ".KKK........KKK.",
    "................",
]
PROFESSION = [                              # crossed hammer and pick
    "....KKK.KKKKK...",
    "...KZZzKUVVVVK..",
    "..KZZzXXKKTUVVK.",
    ".KZZzXXK.KtKUVVK",
    "KZZzXXKKKttKKUVK",
    "KzzXXKrsKtsK.KVK",
    ".KXXKKrrtsK..KUK",
    "..KK..KttsK..KTK",
    "......KtsrsK..K.",
    ".....KttKrrsK...",
    "....KttK.KrrsK..",
    "...KttK...KrrsK.",
    "..KttK.....KrrsK",
    ".KttK.......KrrK",
    ".KsK.........KK.",
    "..K.............",
]
TOTAL = [                                   # a crown over a violet cap
    "................",
    ".K.....KK.....K.",
    "KjK...KjjK...KjK",
    "KiK.KKKijKKK.KiK",
    "KiiK78KijK89KijK",
    "KhiiK7hiij9KiijK",
    "KhhiiKhiijKiiijK",
    "KghhiihiijiiiijK",
    "KghhhihiijiiiiiK",
    "KgghhhhiiiiiiiiK",
    "KffffffffffffffK",
    "Khh88hh99hh88ijK",
    "KgghhhhhhhhhhiiK",
    ".KKKKKKKKKKKKKK.",
    "................",
    "................",
]


def rings():
    """Two linked rings, gold and rose: each passes over the other once."""
    s = Spr(16)
    full = s.rect(0, 0, 15, 15)
    gold, rose = ((s.ell(c, c, 5.2, 5.2) & ~s.ell(c, c, 2.9, 2.9), c, ramp) for c, ramp in ((5.5, GOLD), (9.5, ROSE)))
    for (ring, c, ramp), clip in ((gold, full), (rose, full), (gold, s.rect(8, 2, 13, 7))):
        s.put(R.dilate(ring) & clip, INK)
        s.put(ring & clip, ramp[3])
        s.put(ring & clip & ~s.ell(c + 1, c - 1, 5.2, 5.2), ramp[2])
        s.put(ring & clip & ~R.shift(ring, -1, 1) & s.rect(c, 0, 15, c), ramp[4])
    return s


def plaques():
    cells = []
    for art in (BOSS, TRIAL, SOUNDING, COMPENDIUM, SKILL, PROFESSION, None, TOTAL):
        s = Spr(16) if art else rings()
        s.stamp(art or [], 0, 0, METAL)
        cells.append(s)
    return kit.pack([cells], (16, 16), 8)


# --- the board -------------------------------------------------------------------------------
EMBLEM = [                                  # the house lantern on the header
    "......KKKK......",
    ".....KhiijK.....",
    "...KKghiijiKK...",
    "..KghhiiiiiijK..",
    "..KKKKKKKKKKKK..",
    "...KgoywwyohK...",
    "...KgoywwyohK...",
    "...KgoyywyohK...",
    "..KKKKKKKKKKKK..",
    "..KghhhhiiiijK..",
    "...KKKKKKKKKK...",
]
SCROLL = [                                  # carved leaves that run away from the lantern
    "..qqqqqqqqqqq..qqqq..",
    ".qtttttttttsq.qttssqq",
    "qttssssssssqq.qtsssqq",
    ".qqqqqqqqqqq...qqqqq.",
]
CORNER = ["KKKKKKK", "KjiihhK", "KihggK.", "KhgKK..", "KhgK...", "KgKK...", "KKK...."]
HOOK = [".hh.", ".gf.", "agfa", ".aa."]
FELT = [hx("191226"), hx("21182f"), hx("281d38")]


def board():
    """Oak header with the lantern, brass-cornered frame, dark felt on rails with a hook for every plaque."""
    s = Spr(128, 184)
    s.put(s.rect(1, 10, 126, 183), INK)
    s.put(s.rect(2, 11, 125, 182), WOOD[2])
    s.put(s.rect(2, 11, 2, 182), WOOD[1])
    s.put(s.rect(124, 11, 125, 182), WOOD[3])
    s.put(s.rect(2, 180, 125, 180), WOOD[4])
    s.put(s.rect(2, 181, 125, 181), WOOD[2])
    s.put(s.rect(2, 182, 125, 182), WOOD[1])
    s.put(s.rect(4, 11, 123, 179), INK)
    s.put(s.rect(5, 12, 122, 178), FELT[1])
    s.put(s.rect(5, 12, 122, 14), FELT[0])      # shadow of the header and of the left stile
    s.put(s.rect(5, 12, 5, 178), FELT[0])
    for row in range(10):
        y = 13 + 17 * row
        if row < 9:
            s.put(s.rect(5, y + 16, 122, y + 16), FELT[2])
        for col in range(7):
            s.stamp(HOOK, 11 + 17 * col, y + 2, {"h": GOLD[2], "g": GOLD[1], "f": GOLD[0], "a": FELT[0]})
    for right in (False, True):
        art = [row[::-1] for row in CORNER] if right else CORNER
        s.stamp(art[::-1], 120 if right else 1, 177, KEY)
    # header
    s.put(s.rect(0, 0, 127, 11), INK)
    beam(s, 1, 1, 126, 8, 4)
    s.put(s.rect(1, 1, 126, 1), WOOD_HI)
    s.put(s.rect(1, 9, 126, 9), WOOD[4])
    s.put(s.rect(1, 10, 126, 10), WOOD[2])
    s.stamp(SCROLL, 74, 3, KEY)
    s.stamp([row[::-1] for row in SCROLL], 33, 3, KEY)
    for x in (5, 119):
        s.stamp([".KK.", "KijK", "KghK", ".KK."], x, 3, KEY)
    s.stamp(EMBLEM, 56, 0, KEY)
    return s


# --- the ledger ------------------------------------------------------------------------------
STAND = [                                   # top board and carved body of the lectern, x 3..28
    "KKKKKKKKKKKKKKKKKKKKKKKKKK",
    "KuuuuuuuuuuuuuuuuuuuuuuuuK",
    "KssssssssssssssssssssssssK",
    "KKKKKKKKKKKKKKKKKKKKKKKKKK",
    "....KqrrrrrrrrrrrrrrsK....",
    "....KqrqqqqqqqqqqqqtsK....",
    ".....KrqrrrrrrrrrstsK.....",
    ".....KrqrrrghhhrrstsK.....",
    ".....KrqrrrgyyhrrstsK.....",
    ".....KrqrrrffghrrstsK.....",
    ".....KrqssssssssssssK.....",
    "...KKKKKKKKKKKKKKKKKKKK...",
    "..KtttttttttttttttttuuuK..",
    "..KrrrrrrrrrrrrrrrrrrrrK..",
]
BOOK = [[
    "..KKKKKKKK.KKKKKKKK..",
    ".KNOOOOOOOKOOOOOOOOK.",
    ".KNPPPPPONKOPPPPPOOK.",
    ".KNOOOOOONKOOOOOOOOK.",
    "KKNPPPPOONKOPPPPPOOKK",
    "K3NOOOOOONKOOOOOOOO4K",
    "K3NNNNNNNQKQNNNNNNN4K",
    "K22233333KKK33333344K",
    "KKKKKKKKKKKKKKKKKKKKK",
], [
    "............KKKKKK...",
    "..KKKKKKKKKKOOOOOOK..",
    ".KNOOOOOOOKQNNOOOOK..",
    ".KNPPPPPONKPQQNNNKK..",
    ".KNOOOOOONKOPPQQQOOK.",
    "KKNPPPPOONKOPPPPPOOKK",
    "K3NNNNNNNQKQNNNNNNN4K",
    "K22233333KKK33333344K",
    "KKKKKKKKKKKKKKKKKKKKK",
]]
CANDLE = [[
    "..K..",
    ".KyK.",
    "KowyK",
    "KowyK",
    ".KKK.",
    "KNOOK",
    "KNOOK",
    "KNOOK",
    "KhhiK",
    "KKKKK",
], [
    "...K.",
    "..KyK",
    ".KywK",
    "KowyK",
    ".KKK.",
    "KNOOK",
    "KNOOK",
    "KNOOK",
    "KhhiK",
    "KKKKK",
]]
QUILL = [                                   # goose quill in its ink pot
    "KK....",
    "KVK...",
    "KVVK..",
    "KVVVK.",
    ".KUVK.",
    ".KUVK.",
    "..KUK.",
    "KKKKKK",
    "KllmmK",
    "KKKKKK",
]


def ledger(f=0):
    """A sturdy lectern: the guest book lies open between ink pot and candle, its ribbon hangs down."""
    s = Spr(32)
    s.stamp(STAND, 3, 18, KEY)
    s.stamp(QUILL, 1, 9, METAL)
    s.stamp(CANDLE[f], 26, 9, KEY)
    s.stamp(BOOK[f], 5, 10, METAL)
    s.stamp((["K3K", "K3K", "K34K", ".K4K", "..K."], ["K3K", "K3K", "K34", "K34K", ".KK."])[f], 14, 18, METAL)
    return s


# --- decorating mode -------------------------------------------------------------------------
TINT = {"K": INK, "a": GREY[1], "b": GREY[3], "c": GREY[4], "w": GREY[5], "g": GOLD[2], "h": GOLD[3], "i": GOLD[4], "j": GOLD[5]}
# Top left corner and one tile of the top edge; the other sides are mirrored and turned.
FREE = (["KKKKKKKK", "KjjjiihK", "KjiiihhK", "KjiKKKKK", "KiiK....", "KihK....", "KhhK....", "KKKK...."],
        [".KKKKKK.", ".KhiihK.", ".KKKKKK.", "........", "........", "........", "........", "........"])
OK = (["...KKKKK", ".KKwwwww", ".Kwwwccc", "KwwcKKKK", "KwcK....", "KwcK....", "KwcK....", "KwcK...."],
      ["KKKKKKKK", "wwwwwwww", "cccccccc", "KKKKKKKK", "........", "........", "........", "........"])
NO = (["KKKKKKKK", "Kwwwwwww", "Kwcccccc", "KwcKKKKK", "KwcKcccK", "KwcKccK.", "KwcKcK..", "KwcKK..."],
      ["KKKKKKKK", "wwwwwwww", "cccccccc", "KKKKKKKK", "ccccK..K", "KccccK..", ".KccccK.", "..KKKKK."])


def frame(corner, edge):
    """A 24x24 nine-patch from its top left corner and its top edge."""
    c, e = Spr(8), Spr(8)
    c.stamp(corner, 0, 0, TINT)
    e.stamp(edge, 0, 0, TINT)
    c, e = c.rgba, e.rgba
    gap = np.zeros_like(c)
    side = e.transpose(1, 0, 2)
    return np.vstack([np.hstack([c, e, c[:, ::-1]]), np.hstack([side, gap, side[:, ::-1]]),
                      np.hstack([c[::-1], e[::-1], c[::-1, ::-1]])])


def edit():
    """free, ok, no; the fourth cell of the sheet is spare."""
    return np.hstack([frame(*FREE), frame(*OK), frame(*NO), np.zeros((24, 24, 4), np.uint8)])


BADGES = ([
    "....KK......",
    "...KwwKKK...",
    ".KKKwwKwwKK.",
    "KwwKwwKwwKwK",
    "KwwKwwKwwKwK",
    "KKwwwwwwwwwK",
    "KcKwwwwwwwwK",
    "KccwwwwwwwcK",
    ".KccwwwwwwcK",
    "..KccwwwwcK.",
    "...KcccccK..",
    "...KKKKKKK..",
], [
    ".........KK.",
    "........KwwK",
    ".......KwwwK",
    "......KwwwK.",
    ".KK..KwwwK..",
    "KwwKKwwwK...",
    "KwwwwwwK....",
    "KcwwwwK.....",
    ".KcwwK......",
    "..KcK.......",
    "...K........",
    "............",
], [
    ".KK......KK.",
    "KwwK....KwwK",
    "KwwwK..KwwwK",
    ".KwwwKKwwwK.",
    "..KwwwwwwK..",
    "...KwwwwK...",
    "...KwwwwK...",
    "..KwwwwwwK..",
    ".KwwcKKcwwK.",
    "KwwcK..KcwwK",
    "KccK....KccK",
    ".KK......KK.",
])


def badges():
    cells = []
    for art in BADGES:
        s = Spr(12)
        s.stamp(art, 0, 0, TINT)
        cells.append(s)
    return kit.pack([cells], (12, 12), 3)


PROPS = {"lodge_ledger": lambda: {"idle": [ledger(f) for f in range(2)]}}
FILES = {"lodgings/trophy_board.png": board, "lodgings/trophies.png": plaques, "lodgings/edit.png": edit,
         "lodgings/edit_badges.png": badges}
