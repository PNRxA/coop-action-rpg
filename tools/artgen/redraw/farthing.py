"""Farthing, a new spark that came up too light: npcs/farthing.png and the portrait.

A child-sized heap of hair and coat. The hair has no weight and stands straight up in a slow plume twice as tall
as the face; the coat has far too much, with a ballast stone in every pocket. A line round the waist
runs down to one more stone on the ground, because one never knows.
"""
from __future__ import annotations

import artkit as kit
from artkit import INK, Spr
from redraw import people_kit as P
from redraw.dusk_kit import LINE

R = kit.R
SKIN = P.DARK
HAIR = kit.ramp("4a3454", "80667c", "b89e96", "dfcaa8", "f4e8c6")          # no colour yet, like an unlit candle
COAT = kit.ramp("161a38", "2e3a68", "4c5f98", "7488ba", "a6b6d6")          # somebody's good blue coat, once
LINING = kit.ramp("2a1230", "6a3458", "9a5c7c", "c890a4")
ROCK = kit.ramp("1b1629", "3c3648", "625c6c", "8f8a92", "beb8b6")
BOOT = kit.ramp("17131f", "322a38", "54464e", "7e6c6a")


def stone(s, x, y, w, h, line=INK):
    """A ballast stone looking out of a pocket: flat top, one lit corner."""
    m = s.blob([(x, y + h), (x + 0.4, y + h * 0.35), (x + w * 0.35, y), (x + w * 0.8, y + 0.4), (x + w, y + h * 0.5), (x + w, y + h)])
    P.shape(s, m, ROCK[2], [(s.rect(0, 0, int(x + w * 0.3), 47), ROCK[1]), (s.poly([(x + w * 0.4, y - 1), (x + w + 1, y - 1), (x + w + 1, y + h * 0.5),
            (x + w * 0.6, y + h * 0.4)]), ROCK[3])], line)


# --- portrait --------------------------------------------------------------------------------
def portrait(talk):
    d = P.Bust(talk, kit.hx("5a2c42"))
    s = d.s
    # the plume behind the head: locks of different height, all of them going up
    plume = d.h((11, 28), (8, 23), (9, 17), (7, 12), (9, 7), (12, 10), (12.6, 3), (16, -1), (18.6, 5), (21, -4), (25, -5), (26.4, 2), (30, -3), (33, 1),
                (32.6, 6), (36.6, 3), (38.6, 8), (36.6, 13), (39, 17), (36, 22), (34, 26), (22, 20))
    d.shape(plume, HAIR[2], [(d.h((6, 30), (6, 6), (11, 11), (12.6, 18), (12, 30)), HAIR[1]),
                             (d.h((27, 4), (30, -4), (40, 2), (40, 20), (34, 18), (33, 9)), HAIR[3])])
    P.neck(d, SKIN, -3)
    # the coat: collar up to the ears, shoulders like a cupboard
    coat = d.b((-1, 53), (0, 42), (6, 37.6), (13, 35), (22, 38), (31, 36), (39, 39), (45.6, 44), (47, 53))
    d.shape(coat, COAT[2], [(d.b((-2, 54), (-1, 41), (7, 37), (10, 44), (9, 54)), COAT[1]),
                            (d.b((34, 37), (41, 40), (48, 46), (48, 54), (39, 54), (38, 45)), COAT[3])])
    face = P.face(d, SKIN, "child", blush=kit.hx("a85c4c"))
    P.hairline(d, face, [
        (d.poly((8, 4), (8, 28), (12.6, 27), (14.6, 21), (16.4, 16.4), (18.6, 18), (20, 14), (23.4, 16), (25, 12.6), (28.6, 15), (30.4, 12.4),
                (33, 15.4), (36, 13), (37, 4)), HAIR[2]),
        (d.poly((20, 13), (23.4, 15), (25, 11.6), (28.6, 14), (30.4, 11.4), (33, 14.4), (36, 12), (37, 4), (20, 4)), HAIR[3])])
    crown = d.h((11.6, 18), (11, 11), (14, 8), (15.6, 2), (19, 6), (22, -1), (25, 4), (29, 0), (31, 6), (35, 6), (35, 12), (31, 11), (28, 13), (24.6, 11),
                (21, 14), (18, 13.6), (15, 19))
    d.shape(crown, HAIR[3], [(d.h((9, 20), (10, 9), (14, 7), (15.6, 12), (14, 20)), HAIR[2]),
                             (d.h((21, 3), (24, 0), (25.6, 6), (23.6, 10)), HAIR[4]), (d.h((28, 3), (31, 3), (34, 8), (30, 9)), HAIR[4])], None)
    for pts in (((17, 13), (18, 8), (16.6, 4)), ((26, 11), (26.6, 6), (28, 3)), ((32, 11), (33.6, 7))):        # strands, upward
        s.put(crown & s.line(*[d.at(*q) for q in pts]), HAIR[2])
    P.nose(d, SKIN, "button")
    P.eyes(d, SKIN, (kit.hx("e0c07a"), kit.hx("9a6e4c")), "wide", y=20.4)
    if talk:
        P.mouth(d, SKIN, open_="round", x=25, y=29.4)
    else:
        d.stamp(["d......", ".kkkkkd", "..www..", "...mm.."], 25, 29.4, {"k": SKIN[0], "d": SKIN[1], "w": P.SCLERA, "m": SKIN[2]})
    P.brows(d, (HAIR[1], HAIR[2]), [(19, 18.4), (21.4, 16.2), (25, 16.2), (26.8, 17.8), (24.6, 17.8), (21.4, 17.8)],
            [(31, 17.4), (33, 16), (35, 17.2), (33, 17.8)], lift=1.2)
    for p in ((20, 27), (22, 28.4), (24, 27), (33.4, 27.4)):                  # freckles
        s.put(s.px(d.at(*p)) & face, SKIN[2])
    # collar in front, both points up, buttoned wrong
    near = s.poly([(4, 38), (8, 31), (12, 32), (18, 40), (24, 48), (10, 48), (4, 45)])
    far = s.poly([(38, 33), (41, 35), (42, 41), (36, 48), (24, 48), (32, 41)])
    d.shape(near, COAT[3], [(s.poly([(3, 30), (8, 30), (10, 40), (16, 49), (3, 49)]), COAT[2])], COAT[0])
    d.shape(far, COAT[4], [(s.poly([(33, 41), (43, 38), (43, 49), (24, 49)]), COAT[3])], COAT[0])
    # a stone in the breast pocket and a turn of the line across
    stone(s, 32, 36.6, 8, 8, COAT[0])
    pocket = s.poly([(29, 42), (43, 41), (43, 48), (29, 48)])
    d.shape(pocket, COAT[3], [(s.rect(28, 41, 31, 47), COAT[2])], COAT[0])
    s.put(pocket & s.rect(30, 43, 42, 43), COAT[4])
    s.stamp([".kk.", "kabk", "kbck", ".kk."], 21, 43, {"k": COAT[0], "a": LINING[3], "b": LINING[2], "c": LINING[1]})
    return d.done()


# --- sprite: the smallest head of all, under the tallest hair ----------------------------------
HEAD = ["..mmsssss..",
        ".mmsssslll.",
        "mmmssslllll",
        "mmsssllllll",
        "mmsssllllll",
        "dmmssslllll",
        ".dmmssslll.",
        "..dmmsss..."]
# The plume: three locks that lean on each other like candle flames; its tips drift, its roots don't.
PLUME = {0: ["........d......",
             "........dd.....",
             "...c...cdd.....",
             "...cc..cdd..d..",
             "...cc.ccdd..d..",
             "..bcc.cccd.dd..",
             "..bccccccddd...",
             "...bcccccddd...",
             "...bbccccddd...",
             "..bbbcccccddd..",
             ".bbbcccccccddd.",
             ".bbbcccccccddd.",
             ".bbbccccccccdd.",
             ".bbbcc.cc.cc.d.",
             ".bbbc..........",
             ".bbb...........",
             "..bb...........",
             "..b............"],
         1: [".........d.....",
             "........dd.....",
             "....c..cdd.....",
             "...cc..cdd.d...",
             "..bcc.ccdd.dd..",
             "..bcc.cccd.dd..",
             "..bccccccddd...",
             "...bcccccddd...",
             "...bbccccddd...",
             "..bbbcccccddd..",
             ".bbbcccccccddd.",
             ".bbbcccccccddd.",
             ".bbbccccccccdd.",
             ".bbbcc.cc.cc.d.",
             ".bbbc..........",
             ".bbb...........",
             "..bb...........",
             "..b............"],
         2: [".......d.......",
             ".......dd......",
             "..c....cdd.....",
             "..cc..ccdd..d..",
             "..bcc.ccdd.dd..",
             "..bcc.cccd.dd..",
             "..bccccccddd...",
             "...bcccccddd...",
             "...bbccccddd...",
             "..bbbcccccddd..",
             ".bbbcccccccddd.",
             ".bbbcccccccddd.",
             ".bbbccccccccdd.",
             ".bbbcc.cc.cc.d.",
             ".bbbc..........",
             ".bbb...........",
             "..bb...........",
             "..b............"]}
HAIR_KEY = {"b": HAIR[1], "c": HAIR[2], "d": HAIR[3]}


def frame(kind, f):
    b = P.beat(kind, f)
    (dx, dy), (hx, hy) = b["body"], b["head"]
    talk = kind == "talk"
    # so light that every breath lifts the heels
    lift = (0, 1, 1, 0)[f] if not talk else (0, 1, 1, 0)[f]
    s = Spr(48)
    # the line runs down in front to a stone that keeps the pair of them here
    pts = [(28, 35), (33, 38 - lift), (37, 35 + lift), (39, 41)]
    q = [(int(round(u)), int(round(v))) for u, v in kit.spline(pts, closed=False, steps=6)]
    m = s.line(*q)
    s.put(R.dilate(m) & ~m, INK)
    s.put(m, LINE[4])
    stone(s, 36, 41, 6.6, 5)
    s.put(s.rect(39, 41, 39, 45), LINE[3])
    P.boots(s, BOOT, (19, 25), top=40 - lift, y=45 - lift)
    dy -= lift
    hy -= lift
    # the coat: one straight-sided bell from the ears to the ankles
    lag = b["lag"]
    coat = s.poly([(20 + dx, 29 + dy), (28 + dx, 29 + dy), (30.6 + dx, 32 + dy), (32.4, 41.6 + dy), (15.4 - lag, 41.6 + dy), (17.4 + dx, 32 + dy)])
    P.shape(s, coat, COAT[2], [(s.poly([(10, 28), (19 + dx, 28), (18.6, 44), (10, 44)]), COAT[1]),
                               (s.poly([(28 + dx, 28), (36, 28), (36, 44), (29.4, 44)]), COAT[3])])
    s.put(coat & s.rect(26 + dx, 30, 26 + dx, 44), COAT[0])                  # where it is buttoned over
    s.put(s.px((28 + dx, 33 + dy), (28 + dx, 38 + dy)), LINING[3])
    s.put(coat & s.rect(10, 41 + dy, 40, 41 + dy), COAT[1])
    belt = coat & s.rect(10, 35 + dy, 40, 35 + dy)                            # the line, twice round
    s.put(belt | coat & s.rect(10, 36 + dy, 40, 36 + dy), LINE[2])
    s.put(belt & s.rect(20, 0, 40, 47), LINE[4])
    stone(s, 28.4, 36.4 + dy, 4.4, 3.6, COAT[0])                              # the pocket on this side is full
    s.put(s.rect(28, 39 + dy, 32, 40 + dy) & coat, COAT[4])
    # head deep in a collar with both points up
    x, y = 18 + hx, 22 + hy
    P.head(s, x, y, SKIN, b["mouth"], b["blink"], art=HEAD)
    P.hair(s, PLUME[(0, 1, 0, 2)[f]], x - 3, y - 13, HAIR_KEY)
    P.layer(s, lambda p: p.stamp(["bb.........", "bbb.....ddd", ".bbbcccddd.", "..bbccccd.."], x, y + 6, {"b": COAT[2], "c": COAT[3], "d": COAT[4]}))
    # arms: sleeves that end past the hands; talking, one of them points at whatever comes next
    if talk:
        end = ((32, 33), (34, 28), (35, 27), (34, 29))[f]
        P.sleeve(s, [(27 + dx, 32 + dy), (30, 32 + dy), end], COAT, far=True, r0=1.8, r1=2.0, tones=(2, 3, 4))
        P.hand(s, end[0] + 1, end[1] - 1, "point" if f in (1, 2) else "rest", SKIN)
    a = (20.6 + dx, 32 + dy)
    P.sleeve(s, [a, (19 + dx, 35 + dy), (19.4 + dx, 38 + dy)], COAT, r0=2.0, r1=2.2, tones=(1, 2, 3))
    cuff = s.rect(17 + dx, 38 + dy, 21 + dx, 39 + dy)
    s.put(R.dilate(cuff) & ~cuff & s.rect(0, 38 + dy, 47, 47), COAT[0])
    s.put(cuff, LINING[2])
    s.put(s.rect(20 + dx, 38 + dy, 21 + dx, 38 + dy), LINING[3])
    s.stamp(["ksk", ".k."], 18 + dx, 40 + dy, {"k": INK, "s": SKIN[3]})        # one fingertip
    return s


FILES = {"npcs/farthing.png": lambda: P.sheet(frame)}
