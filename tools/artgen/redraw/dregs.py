"""Dregs, wreck-diver of the Slackwater: npcs/dregs.png and the portrait.

About twenty, freckled, never dry. The great copper helmet hangs open behind the head like a hood,
porthole to the sky, patched once with verdigris plate; below it a small cheeky face in wet curls.
Cream jersey, green rubber waders on braces, and a net bag of finds that bulges at the back hip.
"""
from __future__ import annotations

import artkit as kit
from artkit import INK, Spr
from redraw import people_kit as P

R = kit.R
SKIN = kit.ramp("3a1a38", "6b3440", "9c5846", "c67f54", "e6aa70", "f9d59a")
FRECKLE = kit.hx("8a4a44")
HAIR = kit.ramp("4a1a30", "8c2e2a", "cb5226", "ee8436", "fcbc6a")
COPPER = kit.ramp("38182c", "6c3636", "a05c42", "c98a58", "ecc28a")
BRASS = kit.ramp("3a1c2c", "74402c", "a8682c", "d29a44", "eccb7c")
VERDI = kit.ramp("173040", "28585a", "448674", "7ab698", "b8dcba")
JERSEY = kit.ramp("4a3448", "87706e", "c0a68c", "e4d0aa", "f8ecca")
WADER = kit.ramp("122838", "1d4648", "2f6c5c", "4e9474", "86bc90")
GLASS = kit.ramp("16243c", "24506a", "4a90a0", "a4dcd4")
NET = kit.ramp("2a1830", "5a4444", "94785e", "c8ac7e")
SHELL = kit.ramp("8a5468", "d08c84", "f2c6a8")
COG = ["b.aa.b", ".bbba.", "bb..ba", "bb..ba", ".bbbb.", "b.bb.b"]


# --- portrait --------------------------------------------------------------------------------
def _helmet(d):
    """The dome behind the head: barred porthole up and back, a riveted patch, the neck ring round the
    hair. It lies on the shoulders, so it stands still while the head talks."""
    s = d.s
    dome = d.b((32, 5), (26, 0), (16, -3), (4, -2), (-4, 6), (-5, 18), (-2, 28), (5, 34), (13, 35), (18, 30))
    d.shape(dome, COPPER[2], [(d.b((-6, 14), (1, 17), (4, 25), (11, 31), (17, 32), (12, 40), (-6, 38)), COPPER[1]),
                              (d.b((10, -2), (24, -2), (30, 5), (20, 7), (14, 4)), COPPER[3])])
    # porthole
    cx, cy = 6.5, 12.5
    s.put(s.ell(cx, cy, 6.6, 6.6), INK)
    ring = s.ell(cx, cy, 5.6, 5.6)
    s.put(ring, BRASS[2])
    s.put(ring & s.poly([(5, 4), (14, 4), (14, 15), (10, 14)]), BRASS[4])
    s.put(ring & s.poly([(0, 14), (4, 16), (9, 20), (0, 21)]), BRASS[1])
    s.put(s.ell(cx, cy, 4, 4), INK)
    glass = s.ell(cx, cy, 3.4, 3.4)
    s.put(glass, GLASS[1])
    s.put(glass & s.poly([(5, 8), (11, 8), (11, 14)]), GLASS[2])
    s.put(s.rect(8, 10, 8, 11), GLASS[3])
    s.put(s.rect(6, 9, 6, 16), BRASS[2])
    # verdigris patch with its rivets
    patch = s.poly([(1, 22), (9, 21), (11, 25), (10.4, 30), (3, 31), (1, 28)])
    d.shape(patch, VERDI[2], [(s.poly([(4, 20), (12, 20), (12, 27), (8, 25)]), VERDI[3])], COPPER[0])
    s.put(s.rect(3, 23, 3, 24) | s.rect(8, 23, 9, 23) | s.rect(4, 28, 4, 29) | s.rect(8, 28, 9, 28), VERDI[1])
    # neck ring
    ring = d.b((33, 13), (32, 5.4), (28, 2.4), (21, 2.4), (15, 7), (11.8, 14), (11, 22), (12.6, 31), (18, 35), (30, 30))
    d.shape(ring, BRASS[2], [(d.b((8, 15), (15, 15), (15, 24), (18, 36), (8, 36)), BRASS[1]),
                              (d.b((19, 5), (22, 0), (32, 0), (40, 12), (28, 6)), BRASS[3])])
    s.put(d.b((34, 15), (31, 7), (27, 4.8), (22, 5.2), (17.4, 9), (15, 15), (14.2, 22), (15, 30), (20, 33), (30, 28)), COPPER[0])
    for x, y in ((28, 3), (21, 3), (15, 8), (12, 15), (12, 23)):            # bolts
        s.put(s.rect(x, y, x + 1, y + 1), BRASS[4 if y < 10 else 3])


def _find(d):
    """A cog, held up for a price."""
    s = d.s
    cog = s.ell(40, 28, 4, 4) | s.rect(39, 23, 41, 33) | s.rect(35, 27, 45, 29)
    for x, y in ((36, 24), (43, 24), (36, 31), (43, 31)):
        cog |= s.rect(x, y, x + 1, y + 1)
    d.shape(cog, BRASS[3], [(s.poly([(34, 29), (39, 30), (46, 32), (46, 36), (34, 36)]), BRASS[2]),
                            (s.poly([(39, 22), (47, 22), (47, 27), (42, 26)]), BRASS[4])])
    s.put(s.ell(40, 28, 1.6, 1.6), INK)
    d.shape(s.poly([(33, 50), (36, 41), (43, 41), (47, 50)]), JERSEY[3], [(s.rect(30, 45, 47, 47), JERSEY[2])])
    s.stamp([".kkkkkkkk.", "kllmssmssk", "kllmssmssk", "kssmmmmmmk", "ksssllllk.", "kmsssssmk.", ".kmmmmmk..",
            "..kkkkk..."], 35, 34,
            {"k": INK, "l": SKIN[4], "s": SKIN[3], "m": SKIN[2]})


def portrait(talk):
    d = P.Bust(talk, kit.hx("3c1c26"))
    s = d.s
    _helmet(d)
    P.neck(d, SKIN, -0.6)
    body = d.b((1, 53), (2.6, 44), (8, 39.6), (15, 37.6), (28, 38), (35, 40), (40, 45), (41, 53))
    d.shape(body, JERSEY[3], [(d.b((0, 54), (1, 42), (8, 38), (12, 42), (12, 54)), JERSEY[2]),
                              (d.b((30, 38), (37, 40), (42, 47), (42, 54), (35, 54)), JERSEY[4])])
    roll = d.b((12, 41), (12.4, 35.6), (15.6, 34), (21, 37.6), (28, 36.6), (31, 37.4), (31, 41), (24, 44), (16, 43.6))
    d.shape(roll, JERSEY[3], [(d.b((10, 44), (11, 34), (15, 33), (17, 38), (18, 46)), JERSEY[2])], JERSEY[0])
    for x in (17, 21, 25, 28):
        s.put(roll & s.line((x, 38), (x - 1, 43)), JERSEY[2])
    # waders: bib and braces
    d.shape(s.poly([(12, 50), (13, 45), (33, 44.6), (34, 50)]), WADER[2], [(s.rect(26, 44, 36, 48), WADER[3])], WADER[0])
    for pts in ([(6, 40), (10, 39), (17, 45), (17, 48), (13, 48)], [(31, 39), (35, 40), (32, 48), (28, 48), (28, 45)]):
        d.shape(s.poly(pts), WADER[2 if pts[0][0] < 10 else 3], [], WADER[0])
    face = P.face(d, SKIN, "slim", blush=kit.hx("cf7450"))
    P.hairline(d, face, [
        (d.h((9, 4), (10, 24), (14, 28), (16.6, 25), (16.6, 20), (18.6, 17.6), (21, 18.4), (23, 15.6), (26.4, 16.6),
                (28.6, 14.4), (32, 15.6), (36, 13.6),
             (36, 4)), HAIR[2]),
        (d.h((9, 12), (9, 26), (14, 28.6), (15, 22), (13, 12)), HAIR[1])])
    # wet curls: fat locks that end in hooks
    mop = d.h((14.4, 25), (13.6, 20), (14.8, 16), (15, 13), (17.6, 12), (18.8, 9.4), (22, 10), (24.6, 7.8), (27.6, 9),
            (31, 8.2), (33.4, 10.2), (37, 10.4),
              (36, 12.4), (37, 16), (34, 17), (32.4, 13.6), (31, 17.6), (28.4, 17), (27, 14), (25, 19), (21.6, 18.4),
                      (21, 15), (19, 21), (16.4, 20), (16, 26))
    d.s.put(R.dilate(mop) & ~face & ~mop, INK)
    d.shape(mop, HAIR[2], [(d.h((10, 25), (10, 11), (14.6, 12), (16, 17), (16, 28)), HAIR[1])], None)
    for lit, glow in (([(18, 14.4), (18.6, 10.6), (21, 10.4), (20.8, 13), (19, 17)], [(18.8, 12.4), (19.6, 10.8), (21, 11.4),
            (19.8, 13.6)]),
                      ([(23.4, 15), (22.8, 11), (25, 7.8), (27, 9.4), (25.4, 12), (25, 17)], [(23.8, 10.6), (25, 8.4),
                              (26.8, 9.4), (25, 11.4)]),
                      ([(30, 14.6), (28.8, 11.6), (31, 8.4), (34, 10), (35.6, 11), (34.6, 15), (32, 11.4)], [(30, 11),
                              (31.2, 9), (33.6, 10.6), (31.6, 11.6)])):
        s.put(mop & d.h(*lit), HAIR[3])
        s.put(mop & d.h(*glow), HAIR[4])
    for pts in (((22, 10), (21.4, 13), (20.4, 16)), ((28, 9), (27.4, 11), (28, 14))):
        s.put(mop & s.line(*[d.at(*p) for p in pts]), HAIR[1])
    P.ear(d, SKIN)
    P.nose(d, SKIN, "small")
    P.eyes(d, SKIN, (kit.hx("6ea07a"), kit.hx("35605a")), "open")
    if talk:
        P.mouth(d, SKIN, open_="grin", x=24.6, y=30)
    else:                                                          # a lopsided grin
        d.stamp(["......kd", "k...kwk.", ".kwwwk..", "..kkk...", "..mm...."], 24.6, 29.4, {"k": SKIN[0], "w": P.SCLERA,
                "d": SKIN[1], "m": SKIN[2]})
    P.brows(d, (HAIR[0], HAIR[1]), *P.BROW_THIN)
    for x, y in ((20.6, 26.4), (24, 26), (22.6, 28.2), (33, 26.6)):
        x, y = d.at(x, y)
        s.put(face & s.rect(x, y, x + 1, y), FRECKLE)
    _find(d)
    return d.done()


# --- sprite ----------------------------------------------------------------------------------
HAIR_ART = ["....ccdd..dd...",
            "..bccccddcccd..",
            ".bbccccccccccd.",
            ".bbbccbcccbccc.",
            ".abbcb.bcb.bc..",
            ".abbb..........",
            "..abb..........",
            "..ab..........."]


def _helmet_sprite(s, x, y):
    """Dome round (x, y), about 19 px across, the brass neck ring towards the face."""
    s.put(s.rect(x - 7, y - 10, x - 3, y - 7), INK)                     # air valve
    s.put(s.rect(x - 6, y - 9, x - 4, y - 8), BRASS[3])
    dome = s.blob([(x + 7, y - 7), (x + 2, y - 9), (x - 4, y - 8), (x - 8.6, y - 3), (x - 8.6, y + 3), (x - 4, y + 8),
            (x + 3, y + 9), (x + 8, y + 6)])
    P.shape(s, dome, COPPER[2], [
        (s.blob([(x - 10, y - 1), (x - 6, y + 2), (x - 2, y + 5), (x + 6, y + 6), (x + 6, y + 12), (x - 10, y + 12)]), COPPER[1]),
        (s.blob([(x - 3, y - 9), (x + 4, y - 10), (x + 10, y - 6), (x + 1, y - 6)]), COPPER[3])])
    s.stamp(["..kkkk..", ".kbaaak.", "kbgghhak", "kbggghak", "kbggggbk", "kbggggbk", ".kbbbbk.", "..kkkk.."], x - 7, y - 6,
            {"k": INK, "a": BRASS[4], "b": BRASS[2], "g": GLASS[1], "h": GLASS[3]})
    s.stamp(["VVv", "VVv", "vvv"], x - 4, y + 3, {"v": VERDI[2], "V": VERDI[3]})
    ring = s.blob([(x + 9, y - 6), (x + 6, y - 9.4), (x + 2, y - 8), (x, y - 3), (x, y + 4), (x + 3, y + 9), (x + 8, y + 9)])
    P.shape(s, ring, BRASS[2], [(s.rect(x + 3, y - 12, x + 12, y - 4), BRASS[3])])
    s.put(R.shift(ring, 2, 1) & R.shift(ring, -1, 2) & ring, COPPER[0])


def _bag(s, x, y):
    """Net bag on a rope: finds bulge out of its mouth, the mesh holds the rest."""
    m = s.blob([(x + 5, y - 5), (x, y - 4), (x - 5, y - 1), (x - 6, y + 4), (x - 2, y + 8), (x + 4, y + 7), (x + 7, y + 1)])
    s.stamp([".kkkk.", "kbabbk", "kbkkbk", "kbkkbk"], x + 1, y - 8, {"k": INK, "b": BRASS[3], "a": BRASS[4]})
    P.shape(s, m, NET[1], [(s.rect(0, y + 4, 47, 47), NET[0])])
    mesh = R.empty(48, 48)
    for k in range(-18, 19, 6):
        mesh |= s.line((x + k - 9, y - 7), (x + k + 9, y + 11)) | s.line((x + k + 9, y - 7), (x + k - 9, y + 11))
    s.put(m & mesh, NET[2])
    s.stamp([".hhS.", "hhSSS", "hSSSs", ".Sss."], x - 5, y, {"h": SHELL[2], "S": SHELL[1], "s": SHELL[0]})
    s.stamp([".gh.", "gghh", "gggg", ".gg."], x + 1, y + 2, {"g": GLASS[2], "h": GLASS[3]})
    s.put(m & ~R.shift(m, 0, 1), NET[3])


def frame(kind, f):
    b = P.beat(kind, f)
    (dx, dy), (hx, hy) = b["body"], b["head"]
    s = Spr(48)
    talk = kind == "talk"
    x, y = 21 + hx, 13 + hy
    far, pose, elbow = ((33 + dx, 34 + dy), "rest", (32, 31)) if not talk else (
        ((36, 30), "palm", (33, 33)), ((37, 23), "up", (34, 30)), ((38, 24), "up", (34, 30)), ((37, 29), "palm", (33, 33)))[f]
    P.sleeve(s, [(28 + dx, 27 + dy), elbow, far], JERSEY, far=True)
    P.hand(s, *far, pose, SKIN)
    if talk:
        P.layer(s, lambda p: p.stamp(COG, far[0] - 1, far[1] - 8 + (f in (0, 3)) * 2, {"a": BRASS[4], "b": BRASS[3]}))
    P.boots(s, WADER, (18, 25), top=36)
    body = s.blob([(24 + dx, 24 + dy), (19 + dx, 25 + dy), (17.4 + dx, 29 + dy), (17.6, 37), (24, 38.4), (30.6, 37),
            (30 + dx, 29 + dy), (28 + dx, 25 + dy)])
    P.shape(s, body, JERSEY[3], [(s.rect(10, 20, 19 + dx, 40), JERSEY[2])])
    bib = body & s.rect(0, 30 + dy, 47, 47)
    s.put(bib, WADER[2])
    s.put(bib & s.rect(0, 0, 20, 47), WADER[1])
    s.put(bib & s.rect(28, 0, 47, 47), WADER[3])
    for a, c in ((21, 2), (27, 3)):
        s.put(body & s.rect(a + dx, 20, a + 1 + dx, 30 + dy), WADER[c])
    _helmet_sprite(s, x - 3, y + 1)
    P.head(s, x, y, SKIN, b["mouth"], b["blink"])
    P.hair(s, HAIR_ART, x - 2, y - 3, {"a": HAIR[0], "b": HAIR[1], "c": HAIR[2], "d": HAIR[3]})
    P.layer(s, lambda p: p.stamp(["bccccdd", "bbcccdd"], x + 2, y + 10, {"b": JERSEY[2], "c": JERSEY[3], "d": JERSEY[4]}))
    _bag(s, 11, 33 + b["lag"])
    P.sleeve(s, [(20 + dx, 27.5 + dy), (17 + dx, 31.6 + dy), (20, 34)], JERSEY)
    P.hand(s, 21, 34, "fist", SKIN)
    return s


# Not wired yet: the fifth biome that brings Dregs is on its own branch. When npcs/dregs.png exists, add
# FILES = {"npcs/dregs.png": lambda: P.sheet(frame)} here and "dregs" at the end of P.PORTRAIT_ROWS.
