"""Things worn on the hip. They hang from the belt below the near arm, swing back with the pose's
cloth motion and come to rest on the ground when the doll sits or lies."""
from __future__ import annotations

import raster as R
from redraw import doll_body
from redraw import doll_kit as D
from redraw.doll_kit import SECONDARY, TRIM, Art, Frame, edge

NEAR, BACK = -0.6, -3.0         # where a thing hangs, along the belt
DROP = 3                        # rows from the belt to the thing: clear of the resting forearm


def belt(sk, cv):
    F = D.torso_frame(sk)
    with cv.channel(TRIM):
        cv.put(D.torso_mask(sk, 0.3, 0.0) & F.band(-2.0, -1.0), D.T[3], 3)


def anchor(sk, x, height):
    """The whole pixel a thing hangs from; `height` rows below it stay above the ground."""
    px, py = D.torso_frame(sk).p(x, -1.5)
    return round(px), min(round(py), 45 - height)


def closed(draw):
    """The body cuts the near arm and the head out of these pieces. Where such a cut would leave
    an open edge against the background, the piece gets its outline back."""
    def fn(sk, cv):
        draw(sk, cv)
        body = D.Canvas()
        doll_body.draw_body(sk, body)
        cut = R.dilate(body.slot == 5) | (body.slot > 3)
        rim = cv.fill & ~cut & R.dilate(cut) & ~R.dilate(body.drawn)
        cv.rgba[rim] = D.T[1]
        cv.ink[rim] = True
        cv.dye[rim, 2] = 0
    return fn


def hanging(rows, x=NEAR, drop=DROP, cord="CC"):
    """A thing drawn as pixels, on a short strap from the belt. cord: the strap's row ('' = none)."""
    rows = rows.strip("\n").split("\n")
    w = len(rows[0])
    strap = [cord.center(w, ".")] * drop
    art = Art([r.ljust(w, ".") for r in strap + rows], w // 2, 0)
    top, high = len(strap), len(strap) + len(rows)

    def draw(sk, cv):
        belt(sk, cv)
        x0, y0 = anchor(sk, x, high - 1)
        sway = round((sk.pose.cape - 0.12) * 3)
        moved = art.moved(lambda c: {(i - (sway if j >= top else round(sway * j / max(1, top))), j): t for (i, j), t in c.items()})
        D.draw(cv, moved, Frame((x0, y0), 0), 3)
    return draw


POUCH = """
.5555.
555555
445544
34EF43
344443
.3333.
"""
LANTERN = """
..EE..
.EEDD.
DEEDDC
C@@@&C
C@@@&C
C@@&&C
DDDDCC
"""
TOME = """
344445e
34DD45f
3DEED4f
34DD45f
3DEED4f
333333e
"""
FLASK = """
..FE..
..DC..
.eedd.
eefddc
eeeddc
dddddc
.cccc.
"""
KEYS = """
.EEED..
EE.1DD.
E1111D.
DD.1DD.
.DDDC..
.E1.DD.
.EE1D1.
.E1.DD.
.EE1D..
"""
CREEL = """
ee..ee.
.eeee..
..dd...
5555555
2222222
4454444
3333333
4444443
.33333.
"""
SATCHEL = """
.ee.ed.
eedeedd
.ddcdc.
5555555
4555544
344EE43
3444433
.33333.
"""
HAMMER = """
EEEEEED
DDDDDDC
CDDDDCC
..edc..
..edc..
..edc..
..ddc..
"""
VIALS = """
33333333
34.34.34
**.@@.**
*+.@&.*+
++.&&.++
"""
LADLE = """
.E..eee
.E..eed
.D..ddd
.D...d.
.D...d.
FEEE.d.
EEED.c.
DDDC...
.CC....
"""
BELL = """
ee.dd.
.dee..
..FE..
.FEED.
.FEDD.
.EEDD.
FEEDDC
CCCCCC
"""
PURSE = """
.54.54.
..554..
.eeddc.
.55544.
555FE43
544EE43
.33333.
"""
SPRIG = """
...cd..
.**cdd.
*++.cee
.*+dc..
ddcc.**
.eec**+
..dc+*.
...cd..
...dd..
"""


def satchel(sk, cv):
    """The bag hangs behind the hip on a strap over the shoulder."""
    F = D.torso_frame(sk)
    with cv.channel(TRIM):
        strap = F.poly([(1.2, -7.4), (2.8, -7.4), (-2.0, -0.6), (-3.6, -0.6)]) & D.torso_mask(sk, 0.4)
        cv.put(strap, D.T[3], 3)
    hanging(SATCHEL, BACK, 1, "CC")(sk, cv)


def map_case(sk, cv):
    """A long tube slung slantwise behind the hip, a rolled chart sticking out."""
    belt(sk, cv)
    x, y = anchor(sk, BACK, 7)
    s = (sk.pose.cape - 0.12) * 2.4
    a, b = (x - 2.2 - s * 0.3, y + 0.6), (x + 2.2 - s, y + 6.6)
    with cv.channel(SECONDARY):
        cv.part(D.cap((a[0] - 1.4, a[1] - 2.6), a, 1.1), 3, 5)
    m = D.taper(a, b, 1.9, 1.9)
    cv.part(m, 3, 4, [(edge(m, 1, 0) | edge(m, 1, -1), 5), (edge(m, -1, 0) | edge(m, 0, 1), 3)])
    for k in (0.08, 0.9):
        c = D.lerp(a, b, k)
        cv.tone(R.capsule(D.W, D.H, (c[0] - 2, c[1] + 1.2), (c[0] + 2, c[1] - 1.2), 0.7) & m, 5, ch=TRIM)


HIP = [(name, closed(draw)) for name, draw in [
    ("Belt Pouch", hanging(POUCH, drop=2)), ("Belt Lantern", hanging(LANTERN, drop=2)), ("Chained Tome", hanging(TOME, cord="D..D")),
    ("Hip Flask", hanging(FLASK, drop=2)), ("Key Ring", hanging(KEYS, drop=2)), ("Fishing Creel", hanging(CREEL, BACK, 0, "")),
    ("Herb Satchel", satchel), ("Hammer Loop", hanging(HAMMER, drop=2, cord="C...C")),
    ("Bottle Bandolier", hanging(VIALS, drop=3, cord="")), ("Ladle and Spoon", hanging(LADLE, drop=2, cord="C...C")),
    ("Map Case", map_case), ("Bell Charm", hanging(BELL, drop=2, cord="cc")), ("Coin Purse", hanging(PURSE, drop=2, cord="cc")),
    ("Glowmoss Sprig", hanging(SPRIG, drop=1, cord="cc")),
]]
