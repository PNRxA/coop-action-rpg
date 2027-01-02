"""The world map: a chart of the underground on a tarred board (`nodes/world_map.rs` draws it).

Pieces under godot/assets/ui/map/: `board` tiles behind everything, `frame` is the neatline
around the view, `title` the cartouche, `tag` / `tag_here` the strips under zone names, `here`
the ring around the zone you are in, `compass` an ornament, `marks` one row of 16x16 symbols
(MARKS below, same order as `Mark` in world_map.rs) and `zone_<biome>` one plate per biome.

A plate is 28x28 with 6 px margins; edges and centre repeat every 16 px. Every biome has its own
hue, its own pattern and its own edge, so plates differ without colour. A new biome: one `plate()`
entry in PLATES and one line in `biome_art` (world_map.rs); without them it gets `zone_default`.
"""
from __future__ import annotations

import artkit as kit
from artkit import BOARD, BONE, BRASS, EMBER, INK, IRON, LEATHER, MOSS, NAVY, STONE, TEAL, Spr

R = kit.R
M, TILE, N = 6, 16, 28          # plate margin, repeat, size
CHAT = kit.ramp("1a2138", "33486a", "5f82a8", "93b4d4", "c3dcf5", "f2f8ff")   # party (theme COL_CHAT)


def grid(s, fn):
    """Mask of the pixels where fn(x, y) holds."""
    return s.px(*[(x, y) for y in range(s.h) for x in range(s.w) if fn(x, y)])


# --- zone plates -----------------------------------------------------------------------------
def plate(cut, pattern, fill, rim):
    """cut(t, d, side): True where the plate is cut away; t runs along the edge (0..15 repeats,
    None in the corners), d is the distance from it. pattern(u, v): index into `fill`, repeating
    every 16 px. rim = (top, side, bottom, inner shadow)."""
    s = Spr(N)

    def gone(x, y):
        along = lambda c: (c - M) % TILE if M <= c < N - M else None
        return (cut(along(x), y, "top") or cut(along(x), N - 1 - y, "bottom")
                or cut(along(y), x, "left") or cut(along(y), N - 1 - x, "right")
                or cut(None, min(x, N - 1 - x) + min(y, N - 1 - y), "corner"))

    body = grid(s, lambda x, y: not gone(x, y))
    inner = R.erode(body)
    face = R.erode(inner)
    well = R.erode(face)
    s.put(body, INK)
    s.put(inner, rim[1])
    s.put(inner & ~R.shift(inner, 0, -1), rim[2])
    s.put(inner & ~R.shift(inner, 0, 1), rim[0])
    s.put(face, rim[3])
    for k, tone in enumerate(fill):
        s.put(well & grid(s, lambda x, y: pattern((x - M) % TILE, (y - M) % TILE) == k), tone)
    return s


def ruins():
    """Broken masonry: a battlement on top, courses of stone."""
    def cut(t, d, side):
        if side == "top":
            return d < 2 and t is not None and t % 8 in (5, 6, 7)
        return side == "corner" and d < 1

    def courses(u, v):
        if v % 8 == 7 or u == (3 if v < 8 else 11) and v % 8 < 7:
            return 0
        return 2 if (v < 8 and 5 <= u <= 9 and 1 <= v <= 2) or (v >= 8 and 13 <= u and 9 <= v <= 10) else 1

    return plate(cut, courses, (MOSS[0], MOSS[1], kit.hx("2a5a3c")), (MOSS[4], MOSS[3], MOSS[2], MOSS[0]))


def crystal():
    """Cut stone: corners chamfered, sharp facets."""
    def cut(t, d, side):
        if side == "corner":
            return d < 5
        return side in ("top", "bottom") and t is not None and d < 1 and t % 16 in (7, 8)

    def facets(u, v):
        a, b = (u + v) % 16, (u - v) % 16
        if a == 0 or b == 0:
            return 2
        return 1 if b < 8 else 0

    return plate(cut, facets, (NAVY[1], kit.hx("2a3468"), NAVY[2]), (TEAL[4], NAVY[4], NAVY[3], NAVY[0]))


def foundry():
    """Boiler plate: square corners, a toothed foot, riveted seams."""
    def cut(t, d, side):
        return side == "bottom" and d < 2 and t is not None and t % 8 in (2, 3, 4, 5)

    def seams(u, v):
        if v == 11 or u == 7:
            return 0
        if u in (9, 10, 4, 5) and v in (13, 14):
            return 2
        return 1

    return plate(cut, seams, (LEATHER[0], LEATHER[1], LEATHER[3]), (EMBER[3], LEATHER[3], LEATHER[2], LEATHER[0]))


def gale():
    """Wind-worn sandstone: round corners, a scalloped edge, long gusts."""
    def cut(t, d, side):
        if side == "corner":
            return d < 3
        return side in ("top", "bottom") and t is not None and d < 1 and t % 8 in (0, 1, 2)

    def gusts(u, v):
        line = {3: range(1, 10), 2: range(10, 13), 11: range(7, 15), 12: range(4, 7)}
        lee = {4: range(3, 9), 12: range(9, 14)}
        if u in line.get(v, ()):
            return 2
        return 0 if u in lee.get(v, ()) else 1

    fill = kit.hx("33474a"), kit.hx("435a59"), kit.hx("6d8a80")
    return plate(cut, gusts, fill, (BONE[4], BONE[3], BONE[2], kit.hx("26343c")))


def tide():
    """Coral reef: rounded corners, a crust of salt that drips over the edge, slow swells."""
    def cut(t, d, side):
        if side == "corner":
            return d < 3
        return side == "bottom" and t is not None and d < 2 and t % 16 not in (3, 4, 5, 10, 11)

    def swells(u, v):
        crest = {3: (2, 3, 4, 5), 2: (6, 7), 10: (9, 10, 11, 12), 9: (13, 14)}
        if u in crest.get(v, ()):
            return 2
        return 0 if u in {4: (2, 3, 4, 5, 6), 11: (9, 10, 11, 12, 13)}.get(v, ()) else 1

    return plate(cut, swells, (kit.hx("2c1522"), kit.hx("4c2230"), kit.hx("7c3a40")),
                 (BONE[4], BONE[3], kit.hx("a84c4a"), kit.hx("280f1f")))


def dusk():
    """Dressed slate: square corners, straight courses, one thin silver edge, dentils underneath."""
    def cut(t, d, side):
        return side == "bottom" and d < 2 and t is not None and t % 8 in (6, 7)

    def courses(u, v):
        if v in (7, 15) or u == (10 if v < 7 else 3):
            return 0
        return 2 if v == 0 and 2 <= u <= 6 or v == 8 and 7 <= u <= 12 else 1

    return plate(cut, courses, (kit.hx("191c3a"), kit.hx("272d54"), kit.hx("3a4270")),
                 (kit.hx("d6d2e4"), kit.hx("7b769e"), kit.hx("3a4270"), kit.hx("0d0b20")))


def eaves():
    """Walnut boards: sawn ends that stand out unevenly at the sides, long grain, grey dust along the top."""
    def cut(t, d, side):
        if side in ("left", "right"):
            return t is not None and d < 1 and t % 8 in ((5, 6, 7) if side == "left" else (1, 2, 3))
        return side == "top" and t is not None and d < 1 and t in (4, 5, 6, 11, 12)

    def boards(u, v):
        if v % 8 == 7 or v < 7 and u == 12:
            return 0
        return 0 if (v == 3 and 2 <= u <= 8) or (v == 11 and 6 <= u <= 14) else 2 if v % 8 == 0 else 1

    return plate(cut, boards, (kit.hx("35232f"), kit.hx("4e3841"), kit.hx("634a50")),
                 (kit.hx("dad6cb"), kit.hx("9a9296"), kit.hx("6d4f51"), kit.hx("1d1326")))


def default():
    """Rough-hewn rock, for a place nobody has drawn a plate for yet."""
    def cut(t, d, side):
        if side == "corner":
            return d < 2
        if t is None or d > 0:
            return False
        return {"top": t in (3, 4, 10, 11, 12), "bottom": t in (0, 1, 7, 8, 9),
                "left": t in (4, 5, 13), "right": t in (1, 2, 9, 10)}.get(side, False)

    def chips(u, v):
        if (u, v) in ((2, 3), (3, 3), (4, 4), (10, 11), (11, 11), (11, 12), (12, 12)):
            return 0
        return 2 if (u, v) in ((9, 4), (10, 4), (11, 5), (3, 12), (4, 12), (5, 11)) else 1

    return plate(cut, chips, (STONE[0], STONE[1], STONE[2]), (STONE[4], STONE[3], STONE[2], STONE[0]))


PLATES = {"ruins": ruins, "crystal": crystal, "foundry": foundry, "gale": gale, "tide": tide, "dusk": dusk, "eaves": eaves, "default": default}


# --- the chart -------------------------------------------------------------------------------
def board():
    """Tarred board with a faint survey grid; one long grain line in each half."""
    s = Spr(64)
    line, tick = kit.hx("211829"), kit.hx("33253a")
    s.put(s.rect(0, 0, 63, 63), BOARD[1])
    s.put(s.rect(0, 0, 63, 0) | s.rect(0, 0, 0, 63) | s.rect(32, 0, 32, 63) | s.rect(0, 32, 63, 32), line)
    for x in (0, 32):
        for y in (0, 32):
            s.put(s.px((x, y), (x + 1, y), (x - 1 if x else 63, y), (x, y + 1), (x, y - 1 if y else 63)), tick)
    dark = kit.hx("17101f")
    s.put(s.rect(6, 13, 25, 13) | s.rect(22, 14, 29, 14) | s.rect(38, 50, 55, 50) | s.rect(34, 51, 41, 51), dark)
    return s


def frame():
    """The neatline: brass moulding, then a scale of dark and light bars, 8 px each."""
    n, m = 64, 16
    s = Spr(n)

    def ring(d):
        return s.rect(d, d, n - 1 - d, n - 1 - d) & ~s.rect(d + 1, d + 1, n - 2 - d, n - 2 - d)

    s.put(s.rect(0, 0, n - 1, n - 1) & ~s.rect(7, 7, n - 8, n - 8), BOARD[0])
    s.put(ring(0), INK)
    s.put(ring(1), BRASS[2])
    s.put(ring(1) & s.rect(0, 0, n, 1), BRASS[3])
    s.put(ring(1) & s.rect(0, n - 2, n, n), BRASS[1])
    bar = lambda c: (c - m) % 16 < 8
    scale = (ring(3) | ring(4)) & ~s.rect(0, 0, 5, 5) & ~s.rect(n - 6, 0, n, 5) & ~s.rect(0, n - 6, 5, n) & ~s.rect(n - 6, n - 6, n, n)
    lit = grid(s, lambda x, y: bar(x) if min(y, n - 1 - y) < 5 else bar(y))
    s.put(scale, BOARD[2])
    s.put(scale & lit, IRON[2])
    s.put(ring(6), IRON[1])
    # corner straps, one ember rivet each
    for cx in (0, 1):
        for cy in (0, 1):
            k = Spr(12)
            shape = k.rect(1, 1, 10, 4) | k.rect(1, 1, 4, 10)
            k.put(R.dilate(shape), INK)
            k.put(shape, BRASS[2])
            k.put(k.rect(1, 1, 10, 1) if not cy else k.rect(1, 4, 10, 4) & ~k.rect(1, 1, 3, 9), BRASS[3])
            k.put(k.rect(4, 5, 4, 10) | k.px((10, 4)), BRASS[1])
            k.put(k.rect(2, 2, 3, 3), EMBER[2])
            k.put(k.px((2, 2)), EMBER[4])
            a = k.rgba[:, ::-1] if cx else k.rgba
            s.over(a[::-1] if cy else a, cx * (n - 12), cy * (n - 12))
    return s


def title():
    """Cartouche with swallow-tail ends."""
    w, h, m = 48, 24, 12
    s = Spr(w, h)
    body = s.rect(m - 6, 0, w - m + 5, h - 1)
    tail = lambda x, y: x >= 1 + max(0, 5 - abs(y - 12)) and 4 <= y <= 20
    ends = grid(s, lambda x, y: (x < m - 4 and tail(x, y)) or (x > w - m + 3 and tail(w - 1 - x, y)))
    s.put(ends, INK)
    s.put(R.erode(ends), BRASS[1])
    s.put(body, INK)
    s.put(R.erode(body), BRASS[2])
    s.put(s.rect(m - 5, 1, w - m + 4, 1), BRASS[3])
    s.put(s.rect(m - 5, h - 2, w - m + 4, h - 2), BRASS[1])
    s.put(s.rect(m - 4, 2, w - m + 3, h - 3), BOARD[0])
    s.put(s.rect(m - 3, 3, w - m + 2, h - 4), BOARD[2])
    s.put(s.rect(m - 3, 3, w - m + 2, 4), BOARD[3])
    return s


def tag(rim, face):
    s = Spr(11, 11)
    s.put(s.rect(0, 0, 10, 10), INK)
    s.put(s.rect(1, 1, 9, 9), face)
    if rim is not None:
        s.put(s.rect(0, 0, 10, 0) | s.rect(0, 0, 0, 10) | s.rect(10, 0, 10, 10), rim[3])
        s.put(s.rect(0, 10, 10, 10), rim[1])
    s.put(s.px((0, 0), (10, 0), (0, 10), (10, 10)), (0, 0, 0, 0))
    return s


def here():
    """Lantern ring outside the plate of the zone you are in: thick corner brackets."""
    n = 28
    s = Spr(n)

    def ring(d):
        return s.rect(d, d, n - 1 - d, n - 1 - d) & ~s.rect(d + 1, d + 1, n - 2 - d, n - 2 - d)

    s.put(ring(1), BRASS[3])
    corner = grid(s, lambda x, y: min(x, n - 1 - x) < 8 and min(y, n - 1 - y) < 8)
    s.put((ring(0) | ring(1) | ring(2)) & corner, BRASS[4])
    s.put(ring(2) & corner, BRASS[2])
    return s


def compass():
    """A quiet rose: four long points, four short ones, north marked."""
    n = 49
    s = Spr(n)
    c = 24
    dim, mid, lit = BOARD[2], BOARD[3], BOARD[4]
    s.put(s.ell(c, c, 17.5, 17.5) & ~s.ell(c, c, 16.4, 16.4), mid)
    s.put(s.ell(c, c, 13.4, 13.4) & ~s.ell(c, c, 12.4, 12.4), dim)
    for dx, dy in ((1, 1), (1, -1), (-1, 1), (-1, -1)):
        s.put(s.poly([(c + dx * 11, c + dy * 11), (c + dx * 4, c), (c, c + dy * 4)]), dim)
    for dx, dy in ((0, -1), (1, 0), (0, 1), (-1, 0)):
        tip = (c + dx * 22, c + dy * 22)
        a, b = (c + 4 * (dx + dy), c + 4 * (dy - dx)), (c + 4 * (dx - dy), c + 4 * (dy + dx))
        s.put(s.poly([tip, a, (c, c)]), mid)
        s.put(s.poly([tip, b, (c, c)]), lit)
    s.put(s.rect(c - 1, c - 1, c + 1, c + 1), BRASS[1])
    s.stamp(["#...#", "##..#", "#.#.#", "#..##", "#...#"], c + 5, 2, {"#": BOARD[5]})
    return s


# --- marks -----------------------------------------------------------------------------------
KEY = {"K": INK, "W": kit.hx("ffffff"),
       "a": BRASS[1], "b": BRASS[2], "c": BRASS[3], "d": BRASS[4], "e": BRASS[5],
       "r": EMBER[2], "o": EMBER[3],
       "s": CHAT[2], "t": CHAT[3], "u": CHAT[4], "v": CHAT[5],
       "i": IRON[1], "j": IRON[2], "k": IRON[3], "l": IRON[4]}
# (art, column and row of its anchor: the pixel that sits on the place itself)
MARKS = {
    # you: a map pin holding a flame, its point on your feet
    "you": ([
        "..KKKKK..",
        ".KdeeedK.",
        "KdeeeeedK",
        "KdeKKKedK",
        "KdeKrKedK",
        "KcdKKKdcK",
        ".KcdddcK.",
        "..KcdcK..",
        "..KbdbK..",
        "...KcK...",
        "....K...."], 4, 9),
    # party: head and shoulders
    "party": ([
        "..KKKK..",
        ".KuvvuK.",
        ".KuvuuK.",
        ".KtuutK.",
        "KKKttKKK",
        "KuuuuutK",
        "KtuuutsK",
        "KKKKKKKK"], 4, 7),
    # lit waypoint: a hanging lantern
    "waypoint": ([
        "..KKK..",
        ".KcKcK.",
        "KKcccKK",
        "KbbbbbK",
        "KbdedbK",
        "KbeWebK",
        "KbdodbK",
        "KaaaaaK",
        "KKKKKKK"], 3, 8),
    # chosen destination: the lantern inside a target ring
    "chosen": ([
        ".....KKKKK.....",
        "...KKWWWWWKK...",
        "..KWWKKKKKWWK..",
        ".KWKK.....KKWK.",
        ".KWK.KKKKK.KWK.",
        "KWK.KKcccKK.KWK",
        "KWK.KbbbbbK.KWK",
        "KWK.KbdedbK.KWK",
        "KWK.KbeWebK.KWK",
        "KWK.KaaaaaK.KWK",
        ".KWKKKKKKKKKWK.",
        ".KWKK.....KKWK.",
        "..KWWKKKKKWWK..",
        "...KKWWWWWKK...",
        ".....KKKKK....."], 7, 9),
    # quest: a diamond with a bang cut out of it
    "quest": ([
        ".....K.....",
        "....KdK....",
        "...KdddK...",
        "..KddKddK..",
        ".KdddKdddK.",
        "KcdddKdddcK",
        ".KcddddccK.",
        "..KcdKccK..",
        "...KcccK...",
        "....KbK....",
        ".....K....."], 5, 5),
    # a way on that nobody has walked yet: a passage breaking up
    "unexplored": ([
        "KKKKK......",
        "KlllKKK....",
        "KkkkKkkKKK.",
        "KkkkKkkKjjK",
        "KjjjKjjKKK.",
        "KjjjKKK....",
        "KKKKK......"], 5, 3),
    # a mini-boss one has met: a horned head with two lit eyes
    "mini": ([
        "KK.......KK",
        "KoK.....KoK",
        "KorK.K.KroK",
        ".KrrKrKrrK.",
        ".KrrrrrrrK.",
        "KrrerrrerrK",
        "KrrerrrerrK",
        ".KrrrrrrrK.",
        "..KrWrWrK..",
        "...KKKKK..."], 5, 5),
    # one that is beaten: the same head, cold and hollow-eyed, with a tick
    "mini_done": ([
        "KK.......KK",
        "KkK.....KKK",
        "KkjK.K.KKWK",
        ".KjjKjKKWWK",
        ".KjjjjKWWK.",
        "KKKKjKWWKjK",
        "KWWKKWWKjjK",
        ".KWWWWKjjK.",
        "..KWWKjjK..",
        "...KKKKK..."], 5, 5),
    # a lamp of one's own that burns
    "lamp": ([
        "..KKK..",
        ".KkdkK.",
        "KKKKKKK",
        "KeeWeeK",
        "KKeeeKK",
        ".KKKKK.",
        "..KkK..",
        "..KkK..",
        ".KkkkK.",
        ".KKKKK."], 3, 8),
    # a dead post one has seen: the same, dark, and it leans
    "dead_lamp": ([
        "...KKK.",
        "..KjjjK",
        ".KKKKKK",
        ".KKKKKK",
        ".KKKKK.",
        "..KKK..",
        "..KjK..",
        ".KjK...",
        ".KjjjK.",
        ".KKKKK."], 3, 8),
}
MARK_CELL = 16
MARK_AT = (8, 9)                # where every anchor sits in its cell


def marks():
    cells = []
    for art, ax, ay in MARKS.values():
        s = Spr(MARK_CELL)
        assert ay <= MARK_AT[1] and len(art) - ay <= MARK_CELL - MARK_AT[1], "mark leaves its cell"
        s.stamp(art, MARK_AT[0] - ax, MARK_AT[1] - ay, KEY)
        cells.append(s)
    return kit.pack([cells], (MARK_CELL, MARK_CELL), len(cells))


FILES = {f"ui/map/zone_{name}.png": fn for name, fn in PLATES.items()} | {
    "ui/map/board.png": board,
    "ui/map/frame.png": frame,
    "ui/map/title.png": title,
    "ui/map/tag.png": lambda: tag(None, BOARD[0]),
    "ui/map/tag_here.png": lambda: tag(BRASS, BOARD[0]),
    "ui/map/here.png": here,
    "ui/map/compass.png": compass,
    "ui/map/marks.png": marks,
}
