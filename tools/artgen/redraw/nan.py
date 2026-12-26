"""Nan Tallow, the first lamp there ever was: npcs/nan.png and the portrait.

A stub of candle grown into a small round old woman: a tin chamberstick for a skirt, with its ring for a hand on
the hip, a ticking shawl, runs of wax for hair, and on top of it all a flame that bends when she laughs. She stands
as still as a candle does; only the flame is never quite the same twice.
"""
from __future__ import annotations

import artkit as kit
from artkit import INK, Spr
from redraw import people_kit as P
from redraw.eaves_kit import DAY, LINEN, TICK, TIN

R = kit.R
WAX = kit.ramp("5a3048", "95595c", "c98f74", "e2b088", "f2d0a6", "fff0d0")          # warm through, thin at the edges
RUN = kit.ramp("6e4458", "a88078", "d8bc9e", "f4e4c4", "fff8e2")                    # what has run and set again
SHAWL = LINEN
FLAME = [kit.EMBER[2], kit.EMBER[3], kit.EMBER[4], DAY[5]]
WICK = kit.hx("3a2434")
FKEY = {"r": FLAME[0], "o": FLAME[1], "y": FLAME[2], "w": FLAME[3], "k": WICK}


# --- portrait --------------------------------------------------------------------------------
def _flame(s, x, y, bend):
    """The flame over the middle of her head; bend: how far its tip leans."""
    b = bend
    m = s.blob([(x - 4.4, y), (x - 5, y - 3.4), (x - 2.4 + b * 0.4, y - 6.4), (x + b, y - 10), (x + 2.8 + b * 0.5, y - 6.4), (x + 4.8, y - 3.4), (x + 4.2, y), (x, y + 1.6)])
    m &= s.rect(2, 2, 45, 45)
    s.put(m, FLAME[1])
    s.put(m & ~R.erode(m) & s.rect(0, 0, int(x), 47), FLAME[0])
    s.put(m & s.blob([(x - 3, y), (x - 3, y - 4), (x + b * 0.5, y - 7.4), (x + 3.4, y - 4), (x + 3, y)]), FLAME[2])
    s.put(m & s.blob([(x - 1.6, y), (x - 1.6, y - 3), (x + 0.4 + b * 0.2, y - 6), (x + 2, y - 3), (x + 1.8, y)]), FLAME[3])


class Low(P.Bust):
    """She is short, and there is a flame to fit in: her head sits three pixels lower than most."""

    def pts(self, pts):
        return [(x, y + 3) for x, y in super().pts(pts)]


def portrait(talk):
    d = Low(talk, kit.hx("54405c"), tilt=-3.0)
    s = d.s
    # the light she gives: a flat round of it on the wall behind
    halo = s.ell(25, 9, 17, 13)
    s.put(halo, kit.hx("7c6070"))
    s.put(s.ell(25, 8, 11, 9), kit.hx("a88874"))
    P.neck(d, WAX, 1)
    # tin rim of her holder, the shawl over it, crossed and pinned with a button
    rim = d.b((-2, 54), (0, 44), (7, 40.4), (24, 41.6), (40, 40.4), (47, 44), (49, 54))
    d.shape(rim, TIN[2], [(d.b((-3, 54), (-1, 42), (6, 40), (8, 54)), TIN[1]), (d.b((38, 39), (48, 42), (50, 54), (42, 54)), TIN[3])])
    sh = d.b((2, 54), (4, 43), (10, 39), (17, 38), (24, 42), (31, 38), (38, 39.4), (43, 44), (45, 54))
    d.shape(sh, SHAWL[3], [(d.b((0, 54), (2, 41), (9, 37), (12, 44), (11, 54)), SHAWL[2]), (d.b((33, 36), (39, 38), (44, 44), (45, 54), (40, 54), (38, 44)), SHAWL[4])], INK)
    for a, b in (((7, 40), (5, 48)), ((11.4, 38), (12.6, 48)), ((16.4, 37), (20, 48)), ((32.6, 37), (28.6, 48)), ((37, 39), (35.6, 48)), ((41, 42), (41.6, 48))):
        l = s.line(a, b) & sh & R.erode(sh)
        s.put(l, TICK[3])
    ed = s.line((16, 37), (24, 43)) | s.line((24, 43), (31.6, 37)) | s.line((24, 43), (24, 48))
    s.put(ed & sh, SHAWL[1])
    s.stamp([".kkk.", "kbccd", "kcKcd", "kbccd", ".kkk."], 22, 42, {"k": INK, "b": kit.hx("a8988e"), "c": kit.hx("eee4cc"), "d": INK, "K": INK})
    # wax at the back of her head: long runs that set years ago
    back = d.h((10.6, 30), (9, 22), (9.4, 14), (13, 9.6), (20, 7.6), (29, 7.6), (35, 10), (37.4, 15), (36.4, 21), (34, 22), (20, 16), (17, 30), (14.6, 33.4))
    d.shape(back, RUN[2], [(d.h((8, 32), (7, 12), (12, 9), (13, 20), (14, 33)), RUN[1])])
    face = P.face(d, WAX, "round", brow_shade=16.5, blush=kit.hx("e89a86"))
    P.hairline(d, face, [
        (d.poly((8, 4), (8, 26), (12, 30.4), (14.6, 30), (15.4, 24), (17, 17), (19.4, 20.4), (21.4, 15.4), (24.4, 17.6), (26.4, 14.4), (29.4, 18), (31.4, 14.6), (33.6, 17), (37, 15), (37, 4)), RUN[3]),
        (d.poly((8, 8), (8, 26), (12, 30.4), (13.4, 24), (13.6, 14), (16, 8)), RUN[2]),
        (d.poly((26, 13), (29, 15), (31, 12.4), (34, 14), (37, 12), (37, 4), (24, 4)), RUN[4])])
    # the crown: a lip of melted wax with a hollow in the middle, drops hanging off it
    top = d.h((10, 15), (10.6, 10.6), (15, 8), (20, 9), (25, 7.8), (31, 8.6), (36, 10.4), (37.4, 14.4), (35.4, 16), (33, 13.6), (30.4, 16.4), (27, 13.4), (24, 16.6), (21, 13.6), (18, 18.6), (15, 14.6), (12.6, 19.4))
    d.shape(top, RUN[3], [(d.h((9, 18), (9, 11), (13, 8.6), (14.6, 12), (12.6, 20)), RUN[2]), (d.h((25, 9), (31, 9), (35.6, 11.4), (31, 11.4), (26, 10.8)), RUN[4])], WAX[0])
    pool = d.h((18.4, 10.6), (21, 8.8), (27, 8.6), (30, 10.2), (27, 11.6), (21, 11.8))
    s.put(pool, WAX[1])
    s.put(pool & ~R.shift(pool, 0, -1), WAX[5])
    x, y = d.at(24, 9.4)
    s.put(s.rect(x, y - 2, x + 1, y + 1), WICK)
    _flame(s, x + 0.6, y - 1.4, 4.6 if talk else 1.2)
    s.put(s.rect(x, y - 1, x + 1, y), WICK)
    # she has smiled so much that it has set
    P.nose(d, WAX, "bulb")
    P.eyes(d, WAX, (kit.hx("8a7ac0"), kit.hx("4c4080")), "smile" if talk else "soft", y=20.6)
    for a, b in (((16.6, 24.4), (18.4, 25.4)), ((16.4, 26.6), (18.4, 26.6)), ((20.4, 29.4), (22, 31.4))):
        s.put(face & s.line(d.at(*a), d.at(*b)), WAX[2])
    P.brows(d, (RUN[1], RUN[2]), [(18.6, 18.6), (21, 16.6), (25, 16.6), (27, 18.2), (24.6, 18.2), (21.4, 18.4)], [(31, 17.8), (33, 16.4), (35, 17.6), (33, 18.2)], lift=1.0)
    if talk:
        P.mouth(d, WAX, open_="grin", x=24, y=31)
    else:
        P.mouth(d, WAX, shut="smile", x=24, y=31)
    # one long drop at her temple, like a curl; one that never fell off her chin of an evening
    for pts in ([(11.6, 17), (14.6, 16.4), (15.4, 22), (15, 28), (13.4, 31.4), (11.6, 28), (11.4, 22)],):
        m = d.h(*pts)
        d.shape(m, RUN[3], [(d.h((10, 16), (12.6, 16), (13, 32), (10, 32)), RUN[2])], WAX[0])
        s.put(s.px(d.at(14, 27)), RUN[4])
    return d.done()


# --- sprite ----------------------------------------------------------------------------------
FLAMES = {0: ["...o...",
              "..ro...",
              "..oyo..",
              ".royyo.",
              ".oywyo.",
              ".oywyo.",
              "..yky.."],
          1: ["....o..",
              "...oo..",
              "..oyo..",
              ".royyo.",
              ".oywyo.",
              ".oywyo.",
              "..yky.."],
          2: [".......",
              "...ro..",
              "..oyyo.",
              ".royyo.",
              ".oywyo.",
              ".oywyo.",
              "..yky.."],
          3: [".....o.",          # laughing: it lies right over
              "...ooyo",
              "..oyyo.",
              ".oyywo.",
              ".oywyo.",
              "..yky.."],
          4: [".......",
              "....oo.",
              "..oyyyo",
              ".oyywo.",
              ".oywyo.",
              "..yky.."]}
HEAD = [     # rounder than most and sunk between the shoulders
    "..mmsssss..",
    ".mmsssslll.",
    "mmmssslllll",
    "mmsssllllll",
    "mmsssllllll",
    "mmsssllllll",
    "dmmssslllll",
    ".dmmssslll.",
    "..dmmsss..."]
RUNS = ["..ccddddee...",
        ".ccdddddddee.",
        "bccdddddddde.",
        "bccd.dd.dd.e.",
        "bbc...d......",
        "bbc..........",
        ".bc..........",
        ".bb..........",
        ".b..........."]
RUN_KEY = {"b": RUN[1], "c": RUN[2], "d": RUN[3], "e": RUN[4]}


def frame(kind, f):
    b = P.beat(kind, f)
    (dx, dy), (hx, hy) = b["body"], b["head"]
    talk = kind == "talk"
    s = Spr(48)
    # the chamberstick: a deep tin dish on a foot, its ring handle behind
    hd = s.ell(13.5, 37, 4.2, 4.4) & ~s.ell(13.5, 37, 1.9, 2.1)
    P.fill(s, hd, TIN[2])
    s.put(hd & ~R.shift(hd, 0, 1), TIN[4])
    dish = s.poly([(14, 38), (35, 38), (36, 40), (33.4, 45), (30, 46), (19, 46), (15.6, 45), (13, 40)])
    P.shape(s, dish, TIN[2], [(s.poly([(12, 38), (18, 38), (20, 47), (12, 47)]), TIN[1]), (s.poly([(29, 38), (37, 38), (37, 44), (31, 45)]), TIN[3])])
    s.put(s.rect(14, 38, 34, 38), TIN[4])
    s.put(s.rect(24, 38, 33, 38), TIN[5])
    s.put(dish & s.rect(17, 43, 31, 43), TIN[1])
    # body: a stub of wax under a shawl
    body = s.poly([(18 + dx, 27 + dy), (30 + dx, 27 + dy), (32.4 + dx, 31 + dy), (32.6, 38), (16.4, 38), (16 + dx, 31 + dy)])
    P.shape(s, body, WAX[3], [(s.poly([(14, 27), (20, 27), (20, 39), (14, 39)]), WAX[2]), (s.poly([(29, 28), (34, 28), (34, 39), (30, 39)]), WAX[4])])
    for x, l in ((18, 40), (22, 39), (30, 41)):                              # wax over the edge of the dish
        s.put(s.rect(x, 37, x + 1, l), RUN[3])
        s.put(s.rect(x, l, x + 1, l), RUN[2])
    sh = s.poly([(17 + dx, 26 + dy), (31 + dx, 26 + dy), (34 + dx, 31 + dy), (33 + dx, 35 + dy), (25 + dx, 37 + dy), (24 + dx, 37 + dy), (15 + dx, 35 + dy), (14.4 + dx, 31 + dy)])
    P.shape(s, sh, SHAWL[3], [(s.poly([(13, 26), (19 + dx, 26), (19 + dx, 38), (13, 38)]), SHAWL[2]), (s.poly([(30 + dx, 27), (35, 27), (35, 37), (31 + dx, 37)]), SHAWL[4])])
    for x0, x1 in ((18, 16), (21, 20), (28, 29), (31, 32)):
        s.put(s.line((x0 + dx, 28 + dy), (x1 + dx, 34 + dy)) & R.erode(sh), TICK[3])
    s.put(s.line((22 + dx, 29 + dy), (25 + dx, 34 + dy)) & sh, SHAWL[1])
    s.stamp(["kkkk", "kcck", "kcck", "kkkk"], 23 + dx, 32 + dy, {"k": INK, "c": kit.hx("eee4cc")})
    # hands: folded before her; talking, one of them opens
    if talk:
        end = ((33, 33), (35, 30), (36, 29), (35, 31))[f]
        P.sleeve(s, [(30 + dx, 30 + dy), (32, 33), end], SHAWL, far=True, r0=2.0, r1=1.6, tones=(2, 3, 4))
        P.hand(s, end[0] + 1, end[1] - 1, "up" if f in (1, 2) else "palm", WAX)
        P.hand(s, 20 + dx, 36 + dy, "rest", WAX)
    else:
        P.hand(s, 21 + dx, 36 + dy, "rest", WAX)
        P.hand(s, 27 + dx, 36 + dy, "rest", WAX)
    x, y = 19 + hx, 17 + hy
    P.head(s, x, y, WAX, b["mouth"], b["blink"] or (talk and f == 3), art=HEAD)
    s.put(s.px((x + 5, y + 6), (x + 6, y + 6)), kit.hx("e89a86"))
    P.hair(s, RUNS, x - 1, y - 2, RUN_KEY)
    s.put(s.px((x + 4, y + 2), (x + 5, y + 2), (x + 7, y + 2), (x + 9, y + 2)), WAX[2])
    k = (3, 4, 3, 1)[f] if talk else (0, 1, 0, 2)[f]
    art = FLAMES[k]
    s.stamp(art, x + 2, y - 1 - len(art), FKEY)
    return s


FILES = {"npcs/nan.png": lambda: P.sheet(frame)}
