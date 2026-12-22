"""The working stations of Lanternrest: forge, stash, notice board, kitchen hearth, still, camp-fire.

One town look, shared with hub_furniture.py: violet block stone, warm wood, brass, amber fire. Each
station is three or four big flat shapes; what it does is the brightest thing on it. Cells, rows
and anchors are the frozen ones of props.json.
"""
from __future__ import annotations

import artkit as kit
from artkit import BONE, CRIMSON, EMBER, GOLD, INK, MOSS, STEEL, STONE, TEAL, WOOD, Spr, hx

R = kit.R
WOOD_HI = hx("d9ae68")
CLAY = [hx("3f1c2c"), hx("6e3034"), hx("9c4c3b"), hx("c67249"), hx("e2a56c"), hx("f3d3a0")]
COPPER = kit.ramp("3a1730", "713034", "ad5535", "dc8748", "f7bd74", "ffeebc")
PAPER = kit.ramp("5a4652", "8f7a74", "c9b18f", "ecdcb2", "fbf3d6", "fffbea")
SOOT = hx("1c1020")

# one letter per colour for hand-placed pixels
KEY = {"K": INK, "n": SOOT,
       "0": STONE[0], "1": STONE[1], "2": STONE[2], "3": STONE[3], "4": STONE[4],
       "p": WOOD[0], "q": WOOD[1], "r": WOOD[2], "s": WOOD[3], "t": WOOD[4], "u": WOOD_HI,
       "e": GOLD[0], "f": GOLD[1], "g": GOLD[2], "h": GOLD[3], "i": GOLD[4], "j": GOLD[5],
       "R": EMBER[2], "o": EMBER[3], "y": EMBER[4], "w": EMBER[5],
       "a": MOSS[1], "b": MOSS[2], "c": hx("5a8f3b"), "d": hx("8fbb45"),
       "S": STEEL[1], "T": STEEL[2], "U": STEEL[3], "V": STEEL[4],
       "B": CLAY[1], "C": CLAY[2], "D": CLAY[3], "E": CLAY[4],
       "x": COPPER[1], "X": COPPER[2], "z": COPPER[3], "Z": COPPER[4], "Y": COPPER[5],
       "G": TEAL[1], "H": TEAL[2], "I": TEAL[3], "J": TEAL[4], "W": TEAL[5],
       "P": PAPER[1], "Q": PAPER[2], "N": PAPER[3], "O": PAPER[4]}


# --- shared pieces ---------------------------------------------------------------------------
def slab(s, x0, y0, x1, y1, ramp=STONE, lo=1, mid=2, hi=3, clip=None):
    """One cut block: flat front, lit top edge and right corner, dark foot and left side."""
    m = s.rect(x0, y0, x1, y1)
    for area, tone in ((m, mid), (s.rect(x0, y0, x0, y1), lo), (s.rect(x0, y1, x1, y1), lo),
                       (s.rect(x1, y0, x1, y1), hi), (s.rect(x0 + 1, y0, x1, y0), hi)):
        s.put(area if clip is None else area & clip, ramp[tone])
    return m


def beam(s, x0, y0, x1, y1, hi=4):
    """A squared timber lying flat: lit top, dark underside."""
    s.put(s.rect(x0, y0, x1, y1), WOOD[3])
    s.put(s.rect(x0, y1, x1, y1), WOOD[1])
    if y1 - y0 > 2:
        s.put(s.rect(x0, y1 - 1, x1, y1 - 1), WOOD[2])
    s.put(s.rect(x0, y0, x1, y0), WOOD[hi])


def post(s, x0, y0, x1, y1):
    s.put(s.rect(x0, y0, x1, y1), WOOD[2])
    s.put(s.rect(x0, y0, x0, y1), WOOD[1])
    s.put(s.rect(x1, y0, x1, y1), WOOD[3])


# Three tongues: height of the left, middle and right one and the lean of the middle one. Every
# frame another tongue leads, so the fire boils instead of bobbing.
TONGUES = {4: ((.62, .92, .40, .05), (.42, 1.12, .55, .18), (.50, .88, .78, .10), (.80, 1.0, .46, -.16)),
           6: ((.60, .92, .40, .0), (.44, 1.08, .50, .16), (.40, 1.14, .66, .20), (.52, .94, .80, .06),
               (.70, .88, .60, -.12), (.80, 1.02, .44, -.18))}


def fire(s, cx, base, w, h, f, n=4, tones=(EMBER[2], EMBER[3], EMBER[4], EMBER[5]), clip=None):
    """A bed of flames of half width w and height h standing on row `base`."""
    left, mid, right, lean = TONGUES[n][f % n]
    for k, (kw, kh) in enumerate(((1.0, 1.0), (.76, .74), (.52, .50), (.28, .28))[:len(tones)]):
        ww, hh = w * kw, h * kh
        m = s.poly([(cx - ww * .8, base + 1), (cx - ww, base - hh * .22), (cx - ww * .62, base - hh * left),
                    (cx - ww * .34, base - hh * .42), (cx + ww * lean, base - hh * mid),
                    (cx + ww * .34, base - hh * .40), (cx + ww * .66, base - hh * right),
                    (cx + ww, base - hh * .20), (cx + ww * .8, base + 1)])
        s.put(m if clip is None else m & clip, tones[k])


def puffs(s, path, f, n=4, col=(STONE[3], STONE[4])):
    """Steam / smoke that climbs along `path`: [(x, y, radius)], one step a frame, closed loop."""
    for k, (x, y, r) in enumerate(path):
        if k % n == f % n:
            m = s.ell(x, y, r, r * .85) & ~s.alpha & s.rect(1, 1, s.w - 2, s.h - 2)
            s.put(m, col[0])
            s.put(m & s.ell(x + .5, y - .7, r * .75, r * .6), col[1])


LANTERN = ["..KgK..", ".KhihK.", "KghhhgK", "KoyyyoK", "KoywyoK", "KywwwyK", "KgghggK", ".KKKKK."]
LANTERN_B = [*LANTERN[:3], "KoooyoK", "KoywyoK", "KyywyyK", *LANTERN[6:]]


def lantern(s, x, y, f, swing=(0, 1, 0, -1)):
    """A little brass lantern hanging from the hook at (x, y); the body swings, the hook stays."""
    d = swing[f % len(swing)]
    s.put(s.px((x, y), (x, y + 1)), GOLD[2])
    s.stamp(LANTERN_B if f % 2 else LANTERN, x - 3 + d, y + 2, KEY)


# --- forge -----------------------------------------------------------------------------------
ANVIL = [
    ".....KKKKKKKKKKKKKKK",
    "..KKKVVVVVVVVVVVVVVK",
    "KKVVVUUUUUUUUUUUUUUK",
    ".KKUUUUUUUUUUUUUUUKK",
    "..KKTTTTTTTTTTTTKKK.",
    "....KKKSSTTTTSKK....",
    ".......KSTTTSK......",
    "......KSSTTTTSK.....",
    "....KKVVVVVVVVVKK...",
    "....KSTTTTTTTTTSK...",
    "....KKKKKKKKKKKKK...",
    "....KqrssssssttsK...",
    "....KggghhhhhhhhK...",
    "....KqrssrssrsssK...",
    "....KqrssrssrsssK...",
    "....KqqrrqrrqrrrK...",
    "....KKKKKKKKKKKKK...",
]


def forge(f=0):
    """A stone furnace under a brick hood; the anvil in front carries a bar at white heat."""
    s = Spr(48)
    body = s.rect(22, 25, 45, 45)
    hood = s.poly([(21, 25), (46, 25), (41, 14), (28, 14)])
    stack = s.rect(30, 10, 38, 14)
    cap = s.rect(28, 8, 40, 10)
    s.put(R.dilate(body | hood | stack | cap), INK)
    slab(s, 30, 10, 38, 14)
    slab(s, 28, 8, 40, 10, mid=3, hi=4)
    for y0, y1, xs in ((25, 31, (22, 28, 41)), (32, 38, (22, 26, 41)), (39, 45, (22, 28, 38))):
        for x0, x1 in zip(xs, (*(x - 1 for x in xs[1:]), 45)):
            slab(s, x0, y0, x1, y1)
    # hood: three courses of warm brick with a brass lip
    s.put(hood, CLAY[2])
    s.put(hood & (s.rect(0, 18, 47, 18) | s.rect(0, 22, 47, 22)), CLAY[1])
    s.put(hood & (s.rect(0, 15, 47, 15) | s.rect(0, 19, 47, 19)), CLAY[3])
    s.put(hood & s.px((32, 15), (32, 16), (32, 17), (38, 15), (38, 16), (38, 17), (28, 19), (28, 20), (28, 21), (35, 19),
                      (35, 20), (35, 21), (41, 19), (41, 20), (41, 21)), CLAY[1])
    s.put(s.rect(22, 23, 45, 23), GOLD[3])
    s.put(s.rect(22, 24, 45, 24), GOLD[1])
    # mouth
    arch = s.rect(27, 33, 41, 44) | s.ell(34.5, 33, 7.5, 6)
    hole = s.rect(29, 33, 39, 44) | s.ell(34.5, 33, 5.5, 4)
    s.put(arch, CLAY[3])
    s.put(arch & (s.px((30, 28), (31, 28), (38, 28), (39, 28)) | s.rect(27, 36, 28, 36) | s.rect(40, 36, 41, 36)
                  | s.rect(27, 41, 28, 41) | s.rect(40, 41, 41, 41) | s.rect(27, 31, 28, 31) | s.rect(40, 31, 41, 31)), CLAY[1])
    s.put(hole, EMBER[0])
    s.put(hole & s.rect(0, 36, 47, 47), EMBER[1])
    fire(s, 34.5, 43, 6.2, 13.5, f, clip=hole)
    s.put(s.rect(28, 44, 40, 45), INK)
    s.stamp(["oooyyyywwyyyo"], 28, 44, KEY)
    s.stamp([".cd", "bcc", ".ab"], 43, 43, KEY)
    # anvil, hot bar
    s.stamp(ANVIL, 3, 30, KEY)
    s.stamp([["KKKKKKKKKK.", "KoyywwwyyoK"], ["KKKKKKKKKK.", "KRoyywyyoRK"]][f in (2, 3)], 10, 29, KEY)
    puffs(s, [(34.5, 6, 1.9), (36, 4, 2.4), (38.5, 3, 2.2), (41, 2.6, 1.5)], f)
    puffs(s, [(41, 2.6, 1.5), (43, 2.4, 1.1), (34, 6, 1.5), (35.5, 4.4, 2)], f)
    sparks = (((17, 26), (21, 23)), ((15, 25), (22, 20)), ((18, 27), (24, 18)), ((19, 25), (13, 23)))[f]
    s.put(s.px(*sparks), EMBER[4])
    return s


# --- stash -----------------------------------------------------------------------------------
PLUM = kit.ramp("231740", "3b2a5c", "594280", "7f64a2", "ab8fc0", "dcc8e0")      # the painted planks
STASH_KEY = {**KEY, "1": PLUM[0], "2": PLUM[1], "3": PLUM[2], "4": PLUM[3], "5": PLUM[4]}
COFFER = [                                  # 26 x 13: painted planks behind brass straps
    "KKKKKKKKKKKKKKKKKKKKKKKKKK",
    "KhhhhhhhhhhhhhhhhhhhhhhhhK",
    "KffffffffffffffffffffffffK",
    "K2gh344444444444444443ghfK",
    "K2gh333333333333333333ghfK",
    "K2gg333333333333333333ggfK",
    "K1gg222222222222222222gg1K",
    "K2gh344444444444444443ghfK",
    "K2gh333333333333333333ghfK",
    "K2gg333333333333333333ggfK",
    "K1gg222222222222222222gg1K",
    "KggggggggggggggggggggggggK",
    "KKKKKKKKKKKKKKKKKKKKKKKKKK",
]
COVER = [                                   # 26 x 7: a flat, heavy lid
    "..KKKKKKKKKKKKKKKKKKKKKK..",
    ".KhhhhhhhhhhhhhhhhhhhhhhK.",
    "Kghh55555555555555555ghhgK",
    "K3gh44444444444444444ghh3K",
    "K3gg33333333333333333ggg3K",
    "KhhhhhhhhhhhhhhhhhhhhhhhhK",
    "KffffffffffffffffffffffffK",
]
PADLOCK = ["..KKKK..", ".KiihhK.", "KiiJJhhK", "KiWWJJhK", "KhJJIIgK", "KhgIIggK", ".KggggK.", "..KKKK.."]


def stash(is_open=False):
    """The strongbox: square and violet beside the wooden loot chests, a teal lock, coins inside."""
    s = Spr(32)
    key = STASH_KEY
    if not is_open:
        s.stamp(COVER, 3, 11, key)
        s.stamp(COFFER, 3, 18, key)
        s.stamp(["KggK"], 4, 31, key)
        s.stamp(["KggK"], 24, 31, key)
        s.stamp(PADLOCK, 12, 15, key)
        s.stamp([".cd.", "bccd"], 2, 30, KEY)
        return s
    # lid stood up behind the box: brass rim round a dark lining
    s.put(s.rect(4, 4, 27, 20), INK)
    s.put(s.rect(5, 5, 26, 20), GOLD[2])
    s.put(s.rect(5, 5, 26, 5), GOLD[3])
    s.put(s.rect(7, 7, 24, 20), PLUM[1])
    s.put(s.rect(7, 7, 24, 8), PLUM[0])
    s.put(s.rect(12, 7, 12, 20) | s.rect(19, 7, 19, 20), PLUM[0])
    # the hoard
    heap = s.poly([(5, 19), (8, 15), (12, 13), (16, 10.5), (20, 12), (24, 15), (27, 19)])
    s.put(R.dilate(heap) & s.rect(5, 6, 26, 19), INK)
    s.put(heap, GOLD[2])
    s.stamp([
        ".........hiih.........",
        ".......hiigghih.......",
        ".....hhghiihgghih.....",
        "....hiihgghhhiihgg....",
        "..hhgghhiihgghhghiih..",
        ".hiihgghgghhiihgghggh.",
        "hhgghiihghhggghhiihghh",
    ], 5, 11, key, clip=heap)
    s.stamp([".KK.", "KJWK", "KIJK", ".KK."], 18, 11, key)
    s.stamp(COFFER, 3, 18, key)
    s.stamp(["KggK"], 4, 31, key)
    s.stamp(["KggK"], 24, 31, key)
    s.stamp(PADLOCK[3:], 12, 19, key)
    s.stamp([".cd.", "bccd"], 2, 30, KEY)
    return s


# --- notice board ----------------------------------------------------------------------------
def note(s, x, y, w, h, tint=0, lines=()):
    """A pinned sheet: light paper, dark foot; `lines` = (row, length) of writing."""
    s.put(s.rect(x - 1, y, x + w, y + h), WOOD[1])
    s.put(s.rect(x, y, x + w - 1, y + h - 1), PAPER[3 + tint])
    s.put(s.rect(x, y + h - 1, x + w - 1, y + h - 1), PAPER[2])
    for r, n in lines:
        s.put(s.rect(x + 1, y + r, x + n, y + r), PAPER[1])


def notice_board(f=0):
    """A roofed board; the big bounty has a red seal and its loose corner flaps."""
    s = Spr(32, 48)
    for x in (4, 24):
        s.put(s.rect(x - 1, 10, x + 4, 46), INK)
        post(s, x, 10, x + 3, 45)
    s.put(s.rect(1, 13, 30, 37), INK)
    s.put(s.rect(2, 13, 29, 36), WOOD[1])
    s.put(s.rect(4, 15, 27, 33), WOOD[2])
    s.put(s.rect(4, 21, 27, 21) | s.rect(4, 28, 27, 28), WOOD[1])
    beam(s, 2, 34, 29, 36)
    s.put(s.rect(2, 13, 3, 36), WOOD[2])
    s.put(s.rect(28, 13, 29, 36), WOOD[3])
    # roof: two slopes of shingles, a lit ridge
    roof = s.poly([(0.6, 13), (2, 10), (15, 2.4), (17, 2.4), (30, 10), (31.4, 13), (31.4, 15), (16, 8), (0.6, 15)])
    roof &= s.rect(1, 1, 30, 46)
    s.put(R.dilate(roof) & s.rect(1, 1, 30, 46), INK)
    s.put(roof, CLAY[2])
    s.put(roof & ~R.shift(roof, 0, 1), CLAY[4])
    s.put(roof & R.shift(roof, 0, 1) & ~R.shift(R.shift(roof, 0, 1), 0, 1), CLAY[3])
    s.put(roof & ~R.shift(roof, 0, -1), CLAY[1])
    s.stamp([".cd..", "bccd.", "abbcd", ".a.b."], 3, 8, KEY)
    # gable with the bounty office's coin
    gable = s.poly([(4, 13.6), (16, 8), (28, 13.6)]) & ~roof
    s.put(gable, WOOD[1])
    s.stamp([".KKK.", "KhihK", "KhghK", ".KKK."], 14, 9, KEY)
    # papers
    note(s, 5, 17, 6, 8, 0, ((3, 4), (5, 3)))
    note(s, 21, 16, 6, 7, 0, ((3, 4),))
    note(s, 5, 27, 6, 6, -1, ((3, 3),))
    note(s, 12, 15, 8, 16, 1, ((8, 6), (10, 4)))
    s.stamp([".qq.", "qqqq", "qPPq", ".qq."], 14, 18, KEY)                 # the wanted beast
    s.stamp(["RR", "RR"], 16, 27, {"R": CRIMSON[3]})
    for x, y in ((7, 17), (23, 16), (7, 27), (15, 15)):
        s.stamp(["ff"], x, y, {"f": CRIMSON[2]})
    # the loose sheet: hangs, lifts sideways, streams out over the frame, falls back
    lift, rows = ((0, 9), (2, 8), (4, 6), (1, 8))[f]
    for r in range(rows):
        dx = (r * lift + rows // 2) // rows
        s.put(s.rect(20 + dx, 25 + r, 27 + dx, 25 + r), WOOD[1])
    for r in range(rows):
        dx = (r * lift + rows // 2) // rows
        s.put(s.rect(21 + dx, 25 + r, 26 + dx, 25 + r), PAPER[4] if r < rows - 1 else PAPER[2])
        if r in (3, 5) and r < rows - 1:
            s.put(s.rect(22 + dx, 25 + r, 24 + dx, 25 + r), PAPER[1])
    s.stamp(["ff"], 23, 25, {"f": CRIMSON[2]})
    s.stamp(["cd.", "bcd", "abb"], 2, 43, KEY)
    s.stamp([".cd", "ccb"], 27, 44, KEY)
    return s


# --- kitchen hearth --------------------------------------------------------------------------
POT = [                                     # 20 x 12, hangs in the fireplace
    ".........KK.........",
    ".......KTTTTK.......",
    ".....KT......TK.....",
    "..KUUUUUUUUUUUUUUK..",
    ".KVUdcddccddcddcUVK.",
    ".KKTUUUUUUUUUUUTTKK.",
    "..KSTTTTTTTTUUTSK...",
    "..KSTTTTTTTUUTTSK...",
    "..KSSTTTTTTTTTSSK...",
    "...KRSSSSSSSSSRK....",
    "....KRooRRRooRK.....",
    ".....KKKKKKKKK......",
]


def kitchen(f=0):
    """A broad fireplace: stone jambs, an oak mantel with crockery, the stew pot over the fire."""
    s = Spr(48)
    hood = s.poly([(13, 5), (35, 5), (41, 20), (7, 20)])
    s.put(R.dilate(hood | s.rect(12, 3, 35, 5) | s.rect(4, 24, 43, 46) | s.rect(2, 19, 45, 23)), INK)
    s.put(hood, STONE[2])
    for y0, y1, xs in ((5, 9, (12, 22)), (10, 14, (8, 18, 30)), (15, 19, (5, 14, 25, 35))):
        for x0, x1 in zip(xs, (*(x - 1 for x in xs[1:]), 41)):
            slab(s, x0, y0, x1, y1, clip=hood)
    slab(s, 12, 2, 35, 4, mid=3, hi=4)
    for y0, y1 in ((24, 30), (31, 38), (39, 46)):
        slab(s, 4, y0, 10, y1)
        slab(s, 37, y0, 43, y1)
    # fireplace
    hole = s.rect(11, 24, 36, 46)
    s.put(hole, SOOT)
    s.put(s.rect(13, 36, 34, 46), EMBER[0])
    s.put(s.rect(10, 24, 10, 46), CLAY[1])
    s.put(s.rect(37, 24, 37, 46), CLAY[2])
    fire(s, 24, 45, 10.5, 12.5, f, clip=hole)
    s.stamp(["..KKKKKKKKKKKKKKKKKKKK..", ".KsttssqrsttsssqrttssK.", "KtuKqqrrrqqrrrrqqrrKutK",
             "KqqKKKKKKKKKKKKKKKKKqqK"], 12, 43, KEY)
    # mantel with its shadow
    beam(s, 2, 19, 45, 23)
    s.put(s.rect(11, 24, 36, 24), INK)
    s.put(s.rect(9, 21, 15, 21) | s.rect(28, 21, 36, 21), WOOD[2])
    # pot
    s.stamp(POT, 14, 26, KEY)
    bub = (((20, 29), (27, 29)), ((23, 29), (24, 29)), ((21, 29), (29, 29)), ((26, 29), (19, 29)))[f]
    s.put(s.px(*bub), MOSS[4])
    # a copper pan on the hood, a loaf and a jug on the shelf, the ladle on the jamb
    s.stamp([
        "...KKK...",
        "...KgK...",
        "...KgK...",
        "...KgK...",
        "..KKgKK..",
        ".KZZZZZK.",
        "KZZxxxzzK",
        "KZxXXXXzK",
        "KzxXXXZzK",
        "KzXXXZZzK",
        ".KzzzzzK.",
        "..KKKKK.."], 20, 5, KEY)
    s.stamp(["..KKKK..", ".KEEEEK.", "KEEDDEEK", "KDDDDDDK", "KCCCCCCK"], 35, 14, KEY)
    s.stamp([".KKK..", ".KOK..", "KNOOKK", "KNOOKK", "KQNNK."], 6, 14, KEY)
    s.stamp([".KK.", "KgK.", "KgK.", "KgK.", "KgKK", "KhiK", "KghK", ".KK."], 39, 25, KEY)
    s.stamp(["cd..", "bccd", "abbc"], 3, 44, KEY)
    # steam curls out in front of the hood
    curls = (["44..", "444.", ".33."], [".44.", "4444", "33.."], ["..44", ".443", ".33."], [".44.", ".33."])
    for x, k in ((15, 0), (28, 2)):
        k = (f + k) % 4
        s.stamp(curls[k], x + (0, 1, 0, 1)[k], 25 - 5 * k, {"3": STONE[4], "4": BONE[3]})
    return s


# --- copper still ----------------------------------------------------------------------------
def still(f=0):
    """Onion boiler on a small firebox, swan neck, worm coil, and a green drop into the jar."""
    s = Spr(32, 40)
    jar = {**KEY, "c": MOSS[3], "d": MOSS[4], "b": MOSS[2]}
    # firebox
    s.put(s.rect(1, 29, 19, 39), INK)
    slab(s, 2, 30, 18, 33)
    slab(s, 2, 34, 6, 38)
    slab(s, 14, 34, 18, 38)
    s.put(s.rect(7, 33, 13, 38), INK)
    s.put(s.rect(7, 34, 13, 38), EMBER[1])
    fire(s, 10.5, 38, 3.6, 6.5, f, tones=(EMBER[3], EMBER[4], EMBER[5]), clip=s.rect(7, 34, 13, 38))
    # bench for the jar
    s.put(s.rect(19, 34, 30, 39), INK)
    beam(s, 19, 35, 29, 36)
    post(s, 20, 37, 21, 38)
    post(s, 27, 37, 28, 38)
    # neck, drawn behind the head: up, over and down into the coil
    neck = kit.spline([(10, 12), (11, 5.5), (15, 3.2), (20, 4), (24, 8), (25.5, 14)], closed=False, steps=5)
    m = s.limb(neck, 1.9, 1.3)
    s.solid(m, COPPER, (2, 3, 4), outline=INK)
    # boiler
    pot = s.blob([(10.5, 14), (16, 16), (18.8, 22), (17, 28), (10.5, 30), (4, 28), (2.2, 22), (5, 16)])
    s.solid(pot, COPPER, (1, 2, 3, 4), cuts=(.24, .56, .88))
    s.put(s.rect(3, 23, 17, 23) & pot, COPPER[1])
    s.put(s.rect(3, 24, 17, 24) & pot, COPPER[4])
    head = s.blob([(10.5, 8.5), (14, 11), (13.6, 15), (10.5, 16), (7.4, 15), (7, 11)])
    s.solid(head, COPPER, (1, 2, 3, 4), cuts=(.24, .56, .88))
    s.stamp(["YY", "Y."], 13, 18, KEY)
    # coil: three bright turns round the drop line
    for k in range(3):
        y = 13 + k * 4
        s.stamp([".KKKKKKK.", "KzzZZZzzK", "KKXXXXXKK", "..KKKKK.."], 21, y, KEY)
    s.stamp(["KzK"], 24, 25, KEY)
    s.stamp(["zzK", "zzK"], 22, 15, KEY)
    s.stamp(["Kzz", "Kzz"], 26, 19, KEY)
    # jar and drop
    s.stamp(["..K.K..", ".KIJIK.", "KIJJJWK", "KcddddK", "KbccdcK", "KbcccbK", ".KKKKK."], 22, 28, jar)
    s.stamp([["d"], ["d", "d"], [".", ".", "d"], [".", ".", ".", "."]][f], 25, 26, jar)
    if f == 3:
        s.stamp(["d", "d"], 25, 29, jar)
        s.stamp(["d.d"], 24, 30, jar)
    s.stamp([["J..", "..."], ["...", "J.."], [".J.", "..."], ["...", "..J"]][f], 24, 31, KEY)
    return s


# --- camp-fire -------------------------------------------------------------------------------
def campfire(f=0):
    """Crossed logs in a ring of stones; tall, lively flames and two sparks on their way up."""
    s = Spr(32, 24)
    fire(s, 16, 18, 9.5, 15, f)
    for a, b in (((8, 21.5), (25, 18)), ((24, 21.5), (7, 18))):
        log = s.limb([a, b], 2.0)
        s.put(R.dilate(log), INK)
        s.put(log, WOOD[2])
        s.put(log & ~R.shift(log, 0, 1), WOOD[4])
        s.put(log & ~R.shift(log, 0, -1), WOOD[1])
        end = s.ell(b[0] + (.8 if b[0] > 16 else -.2), b[1] + .5, 1.6, 1.9)
        s.put(R.dilate(end), INK)
        s.put(end, WOOD_HI)
    for x, art in ((1, [".KKKK.", "K3443K", "K2332K", "K1222K"]), (8, [".KKKKK.", "K34433K", "K12222K"]),
                   (17, [".KKKKK.", "K33443K", "K12222K"]), (25, [".KKKK.", "K3444K", "K2333K", "K1222K"])):
        s.stamp(art, x, 24 - len(art) - 1, KEY)
    s.put(s.rect(2, 23, 29, 23), INK)
    sparks = (((9, 6), (22, 9)), ((8, 4), (23, 6)), ((10, 9), (22, 3)), ((9, 7), (24, 11)))[f]
    for x, y in sparks:
        s.put(s.px((x, y), (x, y + 1)), EMBER[4])
    return s


def loop(fn, n):
    return lambda: {"idle": [fn(f) for f in range(n)]}


PROPS = {
    "forge": loop(forge, 4),
    "stash_chest": lambda: {"closed": [stash()], "open": [stash(True)]},
    "notice_board": loop(notice_board, 4),
    "kitchen_hearth": loop(kitchen, 4),
    "copper_still": loop(still, 4),
    "campfire": loop(campfire, 4),
}
