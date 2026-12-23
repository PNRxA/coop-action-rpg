"""Eyes, mouths and brows: a handful of placed pixels in the head frame.

Skin runs from very pale to very dark, so no feature is one flat tone: a dark pixel always has a
light neighbour (eye white, eyelid, lower lip) and one of the two stands out on any skin.

Every grid starts at column x 0. `pose.face` picks the expression: normal, hurt, dead, happy, calm.
Dyes: iris = second dye (the odd eye = trim), facial hair = second dye (beads = trim), brows = hair."""
from __future__ import annotations

from palette import hx
from redraw import doll_kit as D
from redraw.doll_kit import SECONDARY, T, TRIM, Art, hang

KEY = {
    "E": hx("1d1430"), "w": hx("f6efe4"), "v": hx("b98d70"),            # pupil / lash, eye white, eyelid
    "i": (T[5], SECONDARY), "k": (T[3], SECONDARY), "t": (T[5], TRIM), "g": (T[6], SECONDARY, True),
    "b": hx("cc7462"), "f": hx("b5694e"), "u": hx("8a6684"), "s": hx("d98a80"),    # blush, freckle, bag, scar
    "p": hx("35222e"), "q": hx("7a5058"), "l": hx("8a5a3a"),            # patch, its light, strap
    "M": hx("742a3c"), "L": hx("cf7c74"), "T": hx("c4536a"),            # mouth line, lower lip, tongue
    "x": (T[3], SECONDARY),                                             # stubble
}


def stamp(sk, cv, rows, y):
    D.stamp(cv, Art(rows, 0, -y), D.head_frame(sk), 4, KEY)


# --- eyes: rows from y -1 ----------------------------------------------------------------------
SHUT = {"hurt": ["", ".E...E", ".vE.Ev", ".E...E"], "dead": ["", ".vv.vv", ".EE.EE"],
        "happy": ["", "..E.E", ".EvEvE"], "calm": ["", ".vv.vv", ".EE.EE"]}
MOTH = {"hurt": ["", ".EE.EE", ".ik.ik"], "dead": ["", ".kk.kk", ".EE.EE"], "happy": ["", ".wk.wk", ".E.E.E"],
        "calm": ["", ".kk.kk", ".EE.EE"]}


def eyes(rows, over=(), swap="", shut=SHUT):
    """rows: the open eyes; over: (rows, y) drawn in every expression; swap: pairs of characters
    exchanged in the shut eyes ("Eg" = lashes that glow)."""
    sub = str.maketrans(swap[::2], swap[1::2])

    def draw(sk, cv):
        e = sk.pose.face
        stamp(sk, cv, rows if e == "normal" else [r.translate(sub) for r in shut[e]], -1)
        for extra, y in over:
            stamp(sk, cv, extra, y)
    return draw


PATCH = (["...ppp", "...pqp", "...ppp", "....p"], -1)
STRAP = {(2, -2): "l", (1, -2): "l", (0, -3): "l", (-1, -3): "l", (-2, -3): "l", (-3, -4): "l"}


def patched(sk, cv):
    eyes(["", ".wE", ".wE"], [PATCH])(sk, cv)
    D.stamp(cv, Art.of(STRAP), D.head_frame(sk), 4, KEY)


FACE = [
    ("Bright", eyes(["", ".wEwE", ".wEwE"])),
    ("Determined", eyes(["", ".EEEEE", ".wEwE"])),
    ("Gem-eyed", eyes(["..w.w", ".EiEi", ".EiEi"], swap="vi")),
    ("Sleepy", eyes(["", ".vv.vv", ".EE.EE"])),
    ("Plain", eyes(["", ".vEvE", ".vEvE"])),
    ("Cheery", eyes(SHUT["happy"])),
    ("Eyepatch", patched),
    ("Freckled", eyes([".wEwE", ".wEwE", ".wEwE"], [(["f.f.f", ".f"], 2)])),
    ("Lidded", eyes(["", ".EE.EE", ".wi.wi"], swap="vi")),
    ("Starry", eyes(["w..w", ".Ew.Ew", ".iE.iE"])),
    ("Slit-eyed", eyes(["", ".iEiE", ".iEiE"], swap="vi")),
    ("Big-eyed", eyes(["EE.EE", "wE.wE", "iE.iE"])),
    ("Glow-eyed", eyes(["", ".EgEg", ".EgEg"], swap="EgvE")),
    ("Lashes", eyes(["E..E", ".wEwE", ".wEwE"], [(["E"], 0)])),
    ("Tired", eyes(["", ".vv.vv", ".wEwE"], [([".uu.uu"], 2)])),
    ("Button", eyes(["", "", ".wEwE"])),
    ("Odd-eyed", eyes(["..E.E", ".wiwt", ".wiwt"])),
    ("Scarred", eyes(["", ".vEvE", ".vEvE"], [(["...s", "..s"], -2), ([".s", "s"], 2)])),
    ("Moth-eyed", eyes([".wk.wk", ".ki.ki", ".EE.EE"], shut=MOTH)),
    ("Squinting", eyes(["", ".Ev.Ev", ".vE.vE"])),
    ("Sparkly", eyes(["", ".wE.wE", ".Ew.Ew"], [(["b....b"], 2)])),
]


# --- mouths: rows from y 3 ---------------------------------------------------------------------
MOODS = {"hurt": ["..MMM", "..wwM"], "dead": ["", "...M"], "happy": ["..MMMM", "...TT"], "calm": ["...MM", "...L"]}
FANGS = {"hurt": ["..MMMM", "..wMw"], "dead": ["...MM", "...w"], "happy": ["..MMMM", "..wTw"], "calm": ["..MMM", "....w"]}
TUSKS = {"hurt": ["..wMMw", "..MwM"], "dead": ["..w..w", "...MM"], "happy": ["..wMMw", "..MTT"], "calm": ["..w..w", "...MM"]}


def mouth(rows, moods=MOODS, beard=None):
    """rows: the neutral mouth; moods: the others; beard: draws under it in every expression."""
    def draw(sk, cv):
        e = sk.pose.face
        if beard:
            beard(sk, cv)
        stamp(sk, cv, rows if e == "normal" else moods[e], 3)
    return draw


def worn(sk, cv, art, ch=0, line=False):
    """Draws a dyed piece on the face. Past the face it gets the outline; on the skin its edge is
    the drawing itself, or a soft line (line=True)."""
    fr = D.head_frame(sk)
    with cv.channel(ch):
        got = D.draw(cv, art, fr, 4, inner=D.flesh(sk))
    if not line:
        X, Y = fr.local()
        cv.erase(cv.drawn & ~got & D.flesh(sk) & (cv.slot == 4) & (Y < 5) & (X > -5) & (X < 6))
    low = fr.local()[1] > 5                            # below the chin: gone behind the near arm
    cv.erase(low & D.R.dilate(D.arm_mask(sk, True)))
    left = cv.drawn & ~low
    for _ in range(12):
        left |= D.R.dilate(left) & cv.drawn
    left |= D.R.dilate(left & cv.fill, diag=True) & cv.ink       # the outline's corners stay with what they close
    cv.erase(cv.drawn & ~left)
    return got


def dangle(art, sk, start):
    """`art` with the rows below `start` trailing like long hair."""
    sw, lift = sk.pose.hair
    return art.moved(lambda c: hang(c, max(-1.0, min(2.5, sw)), max(-1.0, min(2.0, lift)), start=start))


def facial_hair(rows, x0, y0, sway=99):
    """A beard: a grid whose first cell is (x0, y0), trailing below row `sway`."""
    art = Art(rows, -x0, -y0)
    return lambda sk, cv: worn(sk, cv, dangle(art, sk, sway), SECONDARY)


def stubble(sk, cv):
    stamp(sk, cv, ["x....x", "xx...x", "xxxxx", ".xxx"], 2)


SHORT = facial_hair(["c", "cc....", "ccdddde", "ccdddd", ".ccddd", "..ccd"], -1, 1)
LONG = facial_hair(["c", "cd....", "cddddde", "cddddee", "ccdddeee", ".cddcdee", ".ccdcdde", "..cddcde", "..ccddce", "...cddd",
                    "...ccd", "....c"], -1, 1, sway=5)
MOUSTACHE = facial_hair(["d", "ddeeed", "c....c"], 0, 2)
BRAID = facial_hair(["c", "cc....", "ccdddde", ".cddddd", "...cdd", ".....de", ".....cd", ".....ed", ".....dc", ".....EE", ".....FE",
                     ".....d"], -1, 1, sway=5)
GOATEE = facial_hair(["..de", ".ddee", ".cde", "..cd", "..c"], 1, 4)
WHISKERS = facial_hair([".d", "cde", "cdde", "ccdde", "ccddde", ".ccdd"], -2, 0)

MOUTH = [
    ("Smile", mouth(["b.M..M", "...MM"])),
    ("Firm", mouth(["..MMM"])),
    ("Small", mouth(["...MM"])),
    ("Soft", mouth(["...MM", "...LL"])),
    ("Fanged Grin", mouth(["..MMMM", "..w.w"], FANGS)),
    ("Cheery", mouth(["b.MMMb", "...TT"])),
    ("Wry", mouth(["..MM", "....M"])),
    ("Tiny", mouth(["", "...M"])),
    ("Smirk", mouth([".....M", "..MMM"])),
    ("Broad Grin", mouth(["..MwwM", "...MM"])),
    ("Surprised", mouth(["...MM", "...MM"])),
    ("Tusked", mouth(["..w..w", "..MMM"], TUSKS)),
    ("Pout", mouth(["...MM", "..MTT"])),
    ("Stubble", mouth(["...MM"], beard=stubble)),
    ("Short Beard", mouth(["...LL"], beard=SHORT)),
    ("Long Beard", mouth(["...LL"], beard=LONG)),
    ("Moustache", mouth(["", "...LL"], beard=MOUSTACHE)),
    ("Braided Beard", mouth(["...LL"], beard=BRAID)),
    ("Goatee", mouth(["...LL"], beard=GOATEE)),
    ("Side-whiskers", mouth(["....M"], beard=WHISKERS)),
]


# --- brows: rows from y -2 ---------------------------------------------------------------------
WORRY = ["..#.#", ".#...#"]


def brows(*rows):
    def draw(sk, cv):
        e = sk.pose.face
        if e != "dead":
            grid = WORRY if e == "hurt" else rows
            D.stamp(cv, Art(grid, 0, 3 if e == "happy" else 2), D.head_frame(sk), 4, {"#": T[3], "o": T[2]})
    return draw


BROWS = [
    ("Stern", brows(".#..#", "..#..#")),
    ("Soft Arch", brows("..#.#", ".#...#")),
    ("Thick", brows(".oo.oo", ".oo.oo")),
    ("Thin", brows(".##.##")),
    ("Raised", brows(".##", "....##")),
    ("Furrowed", brows(".#...#", "..#.#")),
    ("Bushy", brows("#oo.oo", "#..#")),
    ("Slanted", brows("..#..#", ".#..#")),
    ("Split Brow", brows("#.#.##")),
    ("Dot Brows", brows("..#..#")),
]
