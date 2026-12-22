"""Notes that float up from a player (`instruments/notes.png`, 8x8, pale: the game tints them) and the
icons of the music window (`instruments/icons.png`, 16x16, order `ICON_ORDER`), drawn by the rules of the
item icons (docs/ART_STYLE.md, section 15) but kept in a sheet of their own.
"""
from __future__ import annotations

import artkit as kit
from artkit import BONE, CRIMSON, EMBER, GOLD, INK, MOSS, STEEL, TEAL, WOOD, Spr
from icon_kit import PAPER
from redraw.instruments_held import CLOTH, PALE, ROSE, VARNISH, lit

R = kit.R
KEY = {"w": WOOD[1], "x": WOOD[2], "y": WOOD[3], "z": WOOD[4], "p": PALE[2], "q": PALE[3], "r": PALE[4],
       "P": VARNISH[2], "Q": VARNISH[3], "R": VARNISH[4], "g": GOLD[1], "h": GOLD[2], "i": GOLD[3], "j": GOLD[4],
       "o": EMBER[2], "e": EMBER[3], "f": EMBER[4], "F": EMBER[5], "b": BONE[3], "B": BONE[4], "c": CLOTH[1],
       "d": CLOTH[3], "D": CLOTH[4], "l": PAPER[1], "m": PAPER[2], "n": PAPER[3], "N": PAPER[4], "s": STEEL[1],
       "S": STEEL[2], "T": STEEL[3], "U": STEEL[4], "k": CRIMSON[2], "K": CRIMSON[3], "L": CRIMSON[4],
       "t": TEAL[2], "u": TEAL[3], "v": TEAL[4], "#": INK}


def stamped(art, x=0, y=0):
    s = Spr(16)
    s.stamp(art, x, y, KEY)
    return s


def done(s):
    a = s.alpha
    assert not (a[0].any() or a[-1].any() or a[:, 0].any() or a[:, -1].any()), "body touches the cell edge"
    s.outline()
    return s


# --- instruments -----------------------------------------------------------------------------------
def lute():
    return stamped([
        "...........yz",
        "..........jxy",
        "...........xxj",
        "..........bw",
        ".........bw",
        "....rrrrbw",
        "..rrqqqqbq",
        ".rqqqwwbqr",
        ".rqqwffwqq",
        ".qqqwefwqq",
        ".qqwbwwqqp",
        ".pqbwqqqpp",
        "..pqqqqpp",
        "...pppp",
    ], 0, 1)


def whistle():
    s = Spr(16)
    m = s.limb([(2.6, 13.4), (13.2, 2.8)], 1.3, 1.7)
    s.put(m, PALE[3])
    s.put(lit(m, 1, 0) | lit(m), PALE[4])
    s.put(lit(m, 0, 1) | lit(m, -1, 0), PALE[2])
    s.stamp(["yz.", "xyz", "wxy"], 11, 1, KEY)                       # the mouthpiece
    for x, y in ((5, 10), (7, 8), (9, 6)):
        s.put(s.px((x, y)), WOOD[0])
    s.put(s.px((3, 11), (4, 12), (2, 12), (3, 13)) & m, CRIMSON[3])
    return s


def fiddle():
    return stamped([
        "...........QR",
        ".j.........PQ",
        ".zj.......bw",
        "..zj.RR..bw",
        "...zRQQRbw",
        "....zjQbQRR",
        "...RQzjQQ#QR",
        "..RQQbzjQQQP",
        "..Q##bQzj.P",
        "..QQbQQQzj",
        "..PQQQ#QPzj",
        "...PQQQP..zj",
        "....PPP....z",
    ], 1, 1)


def bars():
    s = Spr(16)
    s.stamp(["w.......w", ".x.....x", "..xx.xx.", "...xxx", "..xx.xx", ".x.....x", "x.......y"], 3, 8, KEY)
    s.put(s.rect(1, 4, 14, 4) | s.rect(1, 9, 14, 9), GOLD[2])
    for k, ramp in enumerate((TEAL, TEAL, MOSS, GOLD, ROSE)):
        m = s.rect(1 + 3 * k, 2 + (k + 1) // 2, 2 + 3 * k - (k == 4), 11 - (k + 1) // 2)
        if k == 4:
            m = s.rect(13, 4, 14, 9)
        s.put(R.dilate(m) & s.rect(1, 1, 14, 14), INK)
        s.put(m, ramp[3])
        s.put(lit(m), ramp[4])
    return s


def bellows():
    return stamped([
        "hij.........ij",
        "xyz.D.D.D.D.yz",
        "xyzcDcDcDcDcyz",
        "xBzcdcdcdcdcyB",
        "xyzcdcdcdcdcyz",
        "xBzcdcdcdcdcyB",
        "xyzcdcdcdcdcyz",
        "xBzcdcdcdcdcyB",
        "xyzcdcdcdcdcyz",
        "xyz.d.d.d.d.yz",
        "ghi.........hi",
    ], 1, 2)


def drum():
    s = Spr(16)
    rim, skin = s.ell(8, 8, 6.9, 6.9), s.ell(8, 8, 5.1, 5.1)
    s.put(rim, WOOD[3])
    s.put(rim & ~R.shift(rim, -1, 1), WOOD[4])
    s.put(rim & ~R.shift(rim, 1, -1), WOOD[2])
    for deg in (-90, -18, 54, 126, 198):
        x, y = kit.polar(8, 8, 6.4, deg)
        s.put(s.ell(x, y, 1.4, 1.4) & rim, GOLD[4])
    s.put(skin, BONE[3])
    s.put(skin & ~R.shift(skin, 1, -1), BONE[4])
    s.stamp(["..o.", ".oo.", "oeeo", "oefo", ".oo."], 6, 5, KEY)
    return s


# --- tunes, beat, buttons ----------------------------------------------------------------------------
SHEET = [
    ".nnnnnnnNN",
    ".nnnnnnnnNN",
    ".mllllllllN",
    ".mnnn##nnnN",
    ".mlll#l##lN",
    ".mnnn#nn#nN",
    ".ml##ll##lN",
    ".mn##nn##nN",
    ".mllllllllN",
    ".mnnnnnnnnN",
    ".mllllllllN",
    ".mmnnnnnnnn",
    ".mmmmmmmnn",
]


def sheet_music():
    return stamped(SHEET, 2, 1)


def own_tune():
    s = stamped([
        ".nnnnnnn",
        ".nnnnnnnn",
        ".mllllllln",
        ".mn#nnnnnn",
        ".ml#llllln",
        ".mn#nnnnnn",
        ".##llllln",
        ".##nnnnnnn",
        ".mllllllln",
        ".mnnnnnnnn",
        ".mmmmmmmm",
    ], 0, 3)
    quill = Spr(16)
    quill.stamp([
        ".......LL",
        ".....KLLL",
        "....KKLL",
        "...KKLK",
        "...kKK",
        "..BkK",
        "..B",
        ".b",
        "#",
    ], 6, 1, KEY)
    s.put(R.dilate(quill.alpha) & s.alpha, INK)
    s.over(quill)
    return s


def lamp(on):
    a = [
        "......hh",
        ".....h..h",
        "....hhhhi",
        "...ghhhhij",
        "....#####",
        "...hGGGGGi",
        "...hGHHHGi",
        "...hGHVHGi",
        "...hGHVHGi",
        "...hGHHHGi",
        "....#####",
        "...ghhhhij",
        "..gghhhhhij",
    ]
    s = Spr(16)
    c = {"G": EMBER[3], "H": EMBER[4], "V": EMBER[5]} if on else {"G": STEEL[0], "H": STEEL[1], "V": STEEL[1]}
    s.stamp(a, 1, 1, {**KEY, **c})
    if on:                                                              # three short rays each side
        s.put(s.px((2, 5), (1, 4), (2, 8), (1, 8), (2, 11), (1, 12), (13, 5), (14, 4), (13, 8), (14, 8), (13, 11), (14, 12)), EMBER[4])
    return s


def scale(steps, ramp):
    """A stair of note heads: three fat ones, or the whole eight."""
    s = Spr(16)
    if steps == 3:
        for k in range(3):
            x, y = 1 + 5 * k, 10 - 4 * k
            s.put(s.rect(x, y + 2, x + 3, 13), ramp[2])
            s.put(s.rect(x, y, x + 3, y + 1), ramp[4])
            s.put(s.rect(x, y + 2, x, 13), ramp[1])
    else:
        for k in range(7):
            x, y = 1 + 2 * k, 11 - (3 * k + 1) // 2
            r = ramp if k % 2 == 0 else GOLD
            s.put(s.rect(x, y + 1, x + 1, 13), r[2])
            s.put(s.rect(x, y, x + 1, y), r[4])
    return s


def record():
    s = Spr(16)
    m = s.ell(8, 8, 5.4, 5.4)
    s.put(m, CRIMSON[3])
    s.put(m & ~R.shift(m, -1, 1), CRIMSON[4])
    s.put(m & ~R.shift(m, 1, -1), CRIMSON[2])
    s.stamp(["L.", "LL"], 9, 4, KEY)
    return s


def play():
    return stamped([
        "vv", "uvvv", "uuvvvv", "uuuuvvvv", "uuuuuuvvvv", "uuuuuuuuvv", "tuuuuuuuut", "tuuuuuutt", "tuuuutt", "tuutt", "ttt", "t",
    ], 3, 2)


def put_away():
    """Down into the satchel."""
    return stamped([
        ".....ij",
        ".....ij",
        ".....ij",
        "...hiiiij",
        "....hiij",
        ".....hj",
        "yzz......zzz",
        "xyyy.#h.yyyz",
        "xyyyyyyyyyyz",
        "xxyyyiiyyyyy",
        "wxxxxhhxxxxy",
        "wxxxxxxxxxxx",
        ".wwwwwwwwww",
    ], 2, 1)


def mute():
    """A note struck through."""
    s = stamped([
        ".....TTTTUU",
        ".....TTTTTU",
        ".....S....T",
        ".....S....T",
        ".....S....T",
        ".....S....T",
        "..SSTS....T",
        ".SSTTS.SSTT",
        ".SSSS.SSTTT",
        "..SS..SSSS",
        ".......SS",
    ], 2, 2)
    bar = s.limb([(2.6, 2.8), (13.2, 13.4)], 1.1)
    s.put(R.dilate(bar) & s.alpha, INK)
    s.put(bar, CRIMSON[3])
    s.put(lit(bar, 1, 0), CRIMSON[4])
    return s


ICON_ORDER = [("lute", lute), ("whistle", whistle), ("fiddle", fiddle), ("bars", bars), ("bellows", bellows),
              ("drum", drum), ("tune", sheet_music), ("own_tune", own_tune), ("beat_off", lambda: lamp(False)),
              ("beat_on", lambda: lamp(True)), ("easy_scale", lambda: scale(3, MOSS)), ("full_scale", lambda: scale(7, TEAL)),
              ("record", record), ("play", play), ("put_away", put_away), ("mute", mute)]


def icons():
    cells = []
    for name, fn in ICON_ORDER:
        try:
            cells.append(done(fn()))
        except AssertionError as e:
            raise AssertionError(f"{name}: {e}") from None
    return kit.pack([cells], (16, 16), len(cells))


# --- notes in the air ----------------------------------------------------------------------------------
NOTES = [
    ["", "....a", "....a", "..b.a", ".bcba", ".bccb", "..bb"],                 # a drop of flame on a stem
    ["", "....aa", "....a.a", "....a.a", "..b.a", ".bcba", ".bccb"],                   # the same with a flag
    ["", "..aaaaa", "..a...a", "..a...a", ".ba..ba", ".cb..cb"],                 # two on one beam
    ["", ".aaaa", ".a..a", ".a.b", ".a.bcb", ".abccb", ".a.bb"],                 # a lantern on its hook
]


def notes():
    key = {"a": (232, 230, 238, 255), "b": (214, 210, 224, 255), "c": (255, 255, 255, 255)}
    out = []
    for art in NOTES:
        s = Spr(8)
        s.stamp(art, 0, 0, key)
        a = s.alpha
        assert not (a[0].any() or a[-1].any() or a[:, 0].any() or a[:, -1].any()), "a note touches the cell edge"
        s.outline()
        out.append(s)
    return kit.pack([out], (8, 8), len(out))


FILES = {"instruments/icons.png": icons, "instruments/notes.png": notes}
