"""The Slackwater's twelve pieces, one per row of `ROWS`: what the ferry folk wear, what the salt
has eaten and what the Falselight left behind. `parts.py` appends them to the tables of their layers.

They are built from the same blocks as the pieces they sit beside: coats on a `Gown`, trousers on a
`Leg`, cloth on a `Cloth`, everything on the head from `Art` grids."""
from __future__ import annotations

import raster as R
from redraw import doll_bottoms as B
from redraw import doll_capes as C
from redraw import doll_face_acc as A
from redraw import doll_garment as G
from redraw import doll_hats2 as H
from redraw import doll_hip as W
from redraw import doll_kit as D
from redraw import doll_tops as T
from redraw import doll_tops2 as T2
from redraw.doll_cloth import Cloth
from redraw.doll_kit import SECONDARY, TRIM, Art, edge, lerp


# --- on the back -----------------------------------------------------------------------------
TOWER = C.grid("""
.....dd.......
....cdee......
...ccddee.....
..bccdddee....
...C**+*C.....
...C*++*C.....
...C**+*C.....
..bbccccdd....
...344455.....
...344455.....
...cdddee.....
...cdddee.....
..3444555.....
..34411455....
..34411455....
..34444555....
..cddddeee....
..cddddeee....
.334444555....
.334444555cd..
bccd444ddeedc.
bbcddccdddeddc
.bbcccbcccddcc
...bbbbbbccbb.""")


def lighthouse(sk, cv):
    """A striped lighthouse on its own rock, strapped on and lit; its beam sweeps out behind."""
    fr = C.strap(cv, sk, TOWER, (-2.6, 2.0))
    beam = Art("+*..\n....\n.+*.\n....\n+*..", 15, 20) if abs(fr.deg) < 9 else Art("+*\n..\n+*", 14, 19)
    with cv.channel(TRIM, glow=True):
        for ch, m in sorted(beam.place(fr).items()):
            m[:, :2] = m[:2] = m[46:] = False
            cv.put(m & ~cv.drawn, D.T[D.KEY[ch][0]], C.BACK)


def tide_net(sk, cv):
    """A fishing net worn as a cape: open meshes, a rope edge and glass floats along the hem."""
    c = Cloth(sk, length=14.0, top=4.0, spread=5.4, swing=7,
              hem=((0, 0.6), (0.5, 0.8), (1, 0.2)))
    mesh = D.none()
    n = 12
    for k in range(-3, 4):
        for s in (1, -1):
            q = [(0.5 + 0.42 * k + s * (i / n - 0.5) * 1.6, i / n) for i in range(n + 1)]
            for a, b in zip(q, q[1:]):
                mesh |= D.line(c.q(*a), c.q(*b))
    cv.part(mesh & c.mask, C.BACK, 4)
    rope = c.mask & ~R.erode(c.mask) & c.strip(-0.4, 1.4, 0.1)
    with cv.channel(SECONDARY):
        cv.part(rope, C.BACK, 4, [(edge(c.mask, 0, 1), 5)])
        cv.part(C.neck(c, 4.6, 1.9), C.BACK, 4, [(c.F.ell(-1.6, -7.9, 4.0, 1.0), 5)])
    for t in (0.02, 0.5, 0.98):
        x, y = c.q(t, 1.03)
        f = D.disc((max(4.5, x), min(43.6, y)), 2.0)
        with cv.channel(TRIM):
            cv.part(f, C.BACK, 4, [(edge(f, 0, 1) | edge(f, -1, 0), 3), (D.disc((max(4.5, x) + 0.7, min(43.6, y) - 0.7), 0.8), 6)],
                    soft=1)


# --- legs ------------------------------------------------------------------------------------
def crust(cv, pts, where):
    """Barnacles: small pale cones with a dark mouth."""
    for x, y in pts:
        m = D.disc((x, y), 1.4) & where
        cv.tone(m, 6, ch=SECONDARY)
        cv.tone(m & edge(m, -1, 0), 5, ch=SECONDARY)
        cv.tone(D.disc((x, y), 0.6) & where, 2, ch=SECONDARY)


def salt_breeches(sk, cv):
    """Full breeches stuffed into tall turned-down boots, barnacles grown on the knee."""
    for l in B.legs(sk, cv):
        l.boot(1.2, 2.0, 1.8, 1.65, 0.2, up=0, cuff=None)
        l.tone(l.plate(1.66, 1.82, 3, 3), 3, TRIM)
        m = l.piece(l.tube((0, 2.5), (0.55, 3.0), (1.0, 2.7)))
        l.tone(D.line(l.at(0.35, -0.6), l.at(0.95, -1.0)), 3)
        l.piece(l.plate(1.08, 1.42, 3.0, 3.0, 2.5, 2.5), SECONDARY, 1)
        if l.near:
            crust(cv, [l.at(0.62, 1.4)], m)
    B.hips(sk, cv, 0.7)
    B.belt(sk, cv)


# --- coats -----------------------------------------------------------------------------------
SCALLOP = Art("""
...fff...
.feffeef.
feefeefee
ebeebeebe
dbddbddbd
.cbccbcc.
..eeeee..
""", 5, 3)


def shell_coat(sk, cv):
    """Rows of overlapping shell, a scallop on each shoulder, a drowned light down the seam and hem."""
    g = T2.Gown(sk, 7.8, 1.5, split=True, cut=((0.0, 0.8), (0.5, 0.4), (1.0, 0.0)))
    G.far_sleeve(sk, cv, 1.8, 2.0)
    T.pad(sk, cv, SCALLOP, False)
    T2.far_panel(sk, cv, g, 6.8, 0)
    m = T2.coat(sk, cv, g, 0.7)
    T.scales(cv, g.F, m, 3)
    F = g.F
    seam = (F.line((2.6, -7.0), (3.0, -1.6)) | g.line(0.93, 0.0, 1.0)) & (cv.slot == 3)
    cv.tone(R.shift(seam, -1, 0) & m, 2)
    cv.tone(g.rim(1, m), 6, ch=TRIM, glow=True)
    cv.tone(seam, 6, ch=TRIM, glow=True)
    G.near_sleeve(sk, cv, 1.8, 2.0, cuff=None)
    T2.stand_collar(sk, cv, SECONDARY, 2.0, 1.2, 4)
    T.pad(sk, cv, SCALLOP, True)


def oilcoat(sk, cv):
    """A sea coat the salt has climbed: a white crust up from the hem, a shoulder cape rimmed with it."""
    g = T2.Gown(sk, 8.0, 1.9, swing=0.85)
    G.far_sleeve(sk, cv, 1.8, 2.1)
    m = T2.coat(sk, cv, g, 0.7)
    salt = D.none()
    for t0, t1, l in ((-0.6, 0.14, 0.80), (0.14, 0.34, 0.62), (0.34, 0.56, 0.86), (0.56, 0.76, 0.70), (0.76, 1.6, 0.84)):
        salt |= g.strip(t0, t1, l)
    salt &= g.mask
    cv.tone(salt, 5, ch=SECONDARY)
    cv.tone(salt & edge(salt, 0, -1), 6, ch=SECONDARY)
    cv.tone(g.rim(1, m), 4, ch=SECONDARY)
    G.belt(sk, cv, 3)
    T2.cuffed(sk, cv, 4)
    cape = [(-5.6, -7.2), (-2, -8.8), (3.4, -8.4), (5.4, -5.6), (4.6, -3.2), (1.4, -3.8), (-1.4, -2.2), (-3.6, -3.2), (-6.4, -1.8)]
    c = T2.drape(sk, cv, cape, D.PRIMARY, 4)
    cv.tone(edge(c, 0, 1), 6, ch=SECONDARY)
    T2.stand_collar(sk, cv, D.PRIMARY, 1.4, 1.2, 5)
    b = T2.over(sk, g.F.ell(3.0, -6.0, 1.1, 1.1))
    cv.tone(b, 5, ch=TRIM)


def ferry_coat(sk, cv):
    """A heavy watch coat to the ankles: collar turned up to the ears, two rows of buttons, a rope
    for a belt with its end hanging."""
    g = T2.Gown(sk, 9.8, 1.4, split=True)
    F = g.F
    G.far_sleeve(sk, cv, 1.8, 2.1)
    T2.far_panel(sk, cv, g, 8.4)
    m = T2.coat(sk, cv, g, 0.8)
    for t in (0.22, 0.46):
        cv.tone(g.line(t, 0.3) & m, 3)
    cv.tone(g.rim(2, m), 3)
    T2.dots(cv, [F.p(x, y) for x in (1.0, 3.6) for y in (-5.2, -3.2)] + [g.at(t, l) for t in (0.7, 0.96) for l in (0.24, 0.46)])
    rope = F.band(-1.9, -0.3) & (cv.slot == 3)
    cv.tone(rope, 5, ch=SECONDARY)
    X, _ = F.local()
    cv.tone(rope & ((X + 20) % 3 < 1), 3, ch=SECONDARY)
    a = F.p(-1.6, -0.8)
    sway = sk.pose.cape * 2.5
    end = (a[0] - 0.4 - sway, min(44.5, a[1] + 5.2))
    with cv.channel(SECONDARY):
        cv.part(D.line(a, end) | D.disc(end, 1.0), 3, 4, [(D.disc(end, 1.0), 5)], inner=cv.fill)
        k = D.disc(a, 1.3)
        cv.part(k, 3, 5, [(edge(k, 0, 1), 3)], inner=cv.fill)
    G.near_sleeve(sk, cv, 1.8, 2.1, cuff=3)
    T2.drape(sk, cv, [(-5.0, -10.2), (-3.0, -10.0), (-1.4, -7.8), (2.2, -8.0), (5.0, -8.8), (4.8, -6.0), (2.2, -4.0), (-1.4, -4.6),
                      (-5.0, -4.6)], D.PRIMARY, 4)
    li = T2.over(sk, F.poly([(-1.8, -8.2), (4.8, -9), (4.2, -7.0), (1.6, -5.8), (-0.8, -6.4)])) & (cv.slot == 5)
    cv.tone(li, 5, ch=SECONDARY)


# --- on the hip ------------------------------------------------------------------------------
FLOAT = """
..ddd..
..dcd..
.DdEE..
DEdE**.
DEEdE*D
ddddddd
DDEdEDD
.DDdDC.
..CdC..
"""
PEARLS = """
6........5
66......65
.46....64.
..664466..
6..6446..6
46......64
.664..466.
..664466..
...e@@....
...@@@&...
...&@&&...
....&&....
"""


# --- on the face -----------------------------------------------------------------------------
BARNACLE = """
.....ff..
...eeefe.
..deefbf.
.deeeeff.
.efeeeee.
.fbfe22e.
.efee2*2.
..deeefe.
..ceefbf.
...cdee..
....cd...
"""


# --- on the head -----------------------------------------------------------------------------
BEACON_BAND = Art("""
..5.........5..
4545.......4555
34543.....34555
333444444444555
34444444444555.
33344444.......
""", 8, 8)
BEACON_SHELL = Art("""
...666...
.6645466.
565545565
445545544
.4454544.
..44444..
""", 3, 9)
BEACON_LAMP = Art("""
....de...
...dee...
..cddee..
.ccdddee.
..C*+*C..
..C*+*C..
..C*+*C..
.bbcccdd.
""", 4, 17)
BEACON_RAYS = Art("""
+..........+
.*+......+*.
............
*+........+*
""", 6, 15)

TRICORN_CROWN = Art("""
...4455555...
..344444555..
.33444444555.
.33444444455.
.33444444455.
.33444444455.
""", 6, 12)
TRICORN = Art("""
ff...................ff.
4eff................eff.
44eeff............eeff55
34444eef.......eeeff4555
334444eeeeffeeeeef445555
.33444deed444d44EFE4555.
..333debbe444444FCF455..
....3deed3444...EFE.....
""", 12, 11)

SOUWESTER = Art("""
.......4455555......
.....34445455555....
....3344454445555...
....3344454444555...
....3344454444555...
...33344454444555...
...22333333344444...
..333444444444455555
.33344444444444444445
333444444444.....ddde
33344cccccc.........
33444..............
.ddde..............
""", 11, 12)
SOUWESTER_BADGE = Art("""
.F.
FEF
.D.
""", -2, 9)
STRAP = Art("c\nc\nc\nc\nc\nc\nc\nd", 1, 4)

souwester_hat = H.hat(SOUWESTER, [(SOUWESTER_BADGE, H.FLAT)])


def souwester(sk, cv):
    """The chin strap is only drawn while the hat is on. It hangs straight: a hat hides the hair above
    its lowest pixel in each column, so a strap that ran under the chin would bald the fringe."""
    souwester_hat(sk, cv)
    if sk.pose.hat is None:
        D.draw(cv, STRAP, D.head_frame(sk), 4, ring=False)


# Appended to the tables of their layers in this order: the numbers are saved.
ROWS = {
    "cape": [("Lighthouse Pack", lighthouse), ("Tide-Net Cape", tide_net)],
    "bottom": [("Saltworn Breeches", salt_breeches, "")],
    "top": [("Lampkeeper's Shell Coat", shell_coat, 1.75), ("Saltworn Oilcoat", oilcoat, 1.75),
            ("Ferrykeeper's Coat", ferry_coat, 1.75)],
    "hip": [("Glass Float", W.closed(W.hanging(FLOAT, drop=2, cord=""))),
            ("Pearl String", W.closed(W.hanging(PEARLS, 0.4, 0, "")))],
    "face_acc": [("Barnacle Half-Mask", A.piece(BARNACLE, -4, -5, line=True))],
    "headgear": [("Beacon Crown", H.hat(BEACON_BAND, [BEACON_LAMP, (BEACON_RAYS, H.FLAT), BEACON_SHELL]), "keep"),
                 ("Saltworn Tricorn", H.hat(TRICORN, under=[TRICORN_CROWN])),
                 ("Ferrykeeper's Souwester", souwester)],
}
