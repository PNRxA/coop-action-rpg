"""The Plumbless's nine pieces: what the riggers climb in, and what is left of the Counterpoise. `parts.py`
appends `ROWS` to the tables of their layers after doll_tide's; built from the same blocks as those."""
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
from redraw.doll_kit import SECONDARY, TRIM, Art, edge

# --- on the back -----------------------------------------------------------------------------
COIL = C.grid("""
.E.....F.....
.D.....E.....
.D..ddee.....
..cdeeeeeed..
.cdedccccded.
.dedc3334cded
cddc333444cde
cdc33344444ce
cdc33344445cd
cdc33344445cd
cddc33444cbdd
.cddc334cbdd.
.ccddcccddddc
..cccdddddcc.
....cccdcc...""")
BOB = Art("""
.d.
.d.
.d.
DEF
DEF
CDE
CDE
.D.
""", 1, 0)


def coil_pack(sk, cv):
    """A great coil of line lashed to a pack, two spikes stuck through it, a bob swinging off the side."""
    fr = C.strap(cv, sk, COIL, (-3.0, 2.6))
    x, y = fr.p(-12.0, -6.0)
    x, y = max(4.0, x - 3.0 * sk.pose.cape), max(3.0, min(36.0, y + 2.0 * max(0.0, -sk.pose.cape_lift)))
    D.draw(cv, BOB, D.Frame((x, y), 0), C.BACK)


def plumb_mantle(sk, cv):
    """A heavy cloak cut square like dressed stone. Two lines hang out from under it, each to its own
    weight, and a few stars have settled in the cloth."""
    p = sk.pose
    c = Cloth(sk, length=13.0, top=4.2, spread=5.6, stiff=0.12, swing=10, hem=((0, -0.4), (0.3, -0.4), (0.32, 1.0), (0.66, 1.0), (0.68, -0.4), (1, -0.4)))
    for t, l in ((0.04, 4.0), (0.44, 3.0)):                # drawn first: they come out from under the hem
        a = c.q(t, 0.94)
        x, y = max(4.0, a[0] - l * p.cape * 0.8), min(42.0, a[1] + l * (1 - 0.6 * p.cape))
        with cv.channel(SECONDARY):
            cv.part(D.line(a, (x, y)), C.BACK, 5)
        with cv.channel(TRIM):
            m = D.poly([(x - 1.6, y - 0.4), (x + 1.8, y - 0.4), (x + 1.8, y + 1.6), (x + 0.6, y + 3.8), (x - 0.4, y + 3.8), (x - 1.6, y + 1.6)])
            m[46:] = False
            cv.part(m, C.BACK, 4, [(edge(m, 1, 0), 6), (edge(m, -1, 0), 3)])
    m = C.cloak(cv, c)
    with cv.channel(SECONDARY):
        cv.tone(m & c.strip(-0.3, 1.3, 0.86), 4)
        cv.tone(m & c.strip(0.32, 0.46, 0.86), 3)
    with cv.channel(TRIM, glow=True):
        for t, l in ((0.10, 0.32), (0.34, 0.58), (0.0, 0.66)):        # the first stars of the evening
            cv.tone(D.disc(c.q(t, l), 0.9) & m, 6)
    C.clasp(cv, c.F, -5.4, -5.2)


# --- legs ------------------------------------------------------------------------------------
def ballast_breeches(sk, cv):
    """Loose breeches tied at the thigh with line, and boots with a slab of lead on the shin and sole."""
    for l in B.legs(sk, cv):
        l.boot(1.25, 2.1, 1.9, 1.75, 0.3, up=-1, cuff=None)
        l.piece(l.tube((0, 2.5), (0.5, 2.9), (0.98, 2.6), (1.2, 2.3)))
        l.piece(l.plate(1.3, 1.78, -0.2, 3.0, -0.2, 2.9), TRIM, 0)
        l.tone(l.plate(0.42, 0.56, 4, 4) | l.plate(1.06, 1.22, 4, 4), 5, SECONDARY)
    B.hips(sk, cv, 0.7)
    B.belt(sk, cv, SECONDARY, 5, None)


# --- coats -----------------------------------------------------------------------------------
def rigger_coat(sk, cv):
    """A short quilted climbing coat, the line worn across the chest, a turned-back rope hem."""
    g = T2.Gown(sk, 5.0, 1.3, cut=((0.0, 0.6), (0.5, 0.0), (1.0, 0.6)))
    F = g.F
    G.far_sleeve(sk, cv, 1.75, 2.1)
    m = T2.coat(sk, cv, g, 0.8)
    X, Y = F.local()
    body = m & (cv.slot == 3)
    cv.tone(body & F.line((3.0, -4.0), (3.0, 5.0)), 3)
    cv.tone(g.rim(2, m), 3, ch=TRIM)
    cv.tone(g.rim(1, m), 5, ch=TRIM)
    G.belt(sk, cv, 2)
    band = F.poly([(-5.8, -7.4), (-1.8, -8.8), (5.4, -2.2), (3.8, 1.2)]) & R.dilate(m)
    with cv.channel(SECONDARY):
        cv.part(band, 3, 4, inner=cv.fill)
        s = Y * 0.69 - X * 0.72                                # across the band: three turns of line
        cv.tone(band & (D.np.floor(s + 20) % 2 == 0), 5)
        cv.tone(band & (D.np.floor((X + Y) * 0.6 + 40) % 4 == 0) & (D.np.floor(s + 20) % 2 == 0), 3)
    T2.cuffed(sk, cv, 4, SECONDARY)
    T2.stand_collar(sk, cv, D.PRIMARY, 1.6, 1.0, 5)


SLAB = Art("""
.ddddeee.
cddddddee
cdDDDDDde
ccddddddd
.bcccccc.
""", 5, 3)


def course_coat(sk, cv):
    """Laid, not sewn: courses of dressed blocks to the shin, a slab on each shoulder, the pivot's light let
    into the breast and running down the seam."""
    g = T2.Gown(sk, 8.4, 1.2, split=True, cut=((0.0, 0.4), (1.0, 0.0)))
    F = g.F
    G.far_sleeve(sk, cv, 1.8, 2.0)
    T.pad(sk, cv, SLAB, False)
    T2.far_panel(sk, cv, g, 7.4, 0)
    m = T2.coat(sk, cv, g, 0.8)
    X, Y = F.local()
    row = D.np.floor((Y + 32) / 4)
    here = m & (cv.slot == 3)
    joint = (D.np.floor(Y + 32) % 4 == 0) | (D.np.floor(X + 40 + 3 * (row % 2)) % 6 == 0) & (Y < 9)
    lip = (D.np.floor(Y + 32) % 4 == 1) & ~joint
    cv.tone(here & lip & (X > -2.6), 5)
    cv.tone(here & joint, 2)
    cv.tone(g.rim(1, m), 4, ch=SECONDARY)
    cv.tone(F.band(-1.8, -0.4) & (cv.slot == 3), 3, ch=SECONDARY)
    seam = g.line(0.95, 0.1, 0.8) & (cv.slot == 3)
    cv.tone(seam, 5, ch=TRIM, glow=True)
    eye = F.ell(2.2, -4.6, 2.0, 2.0) & (cv.slot == 3)
    cv.tone(eye, 2)
    cv.tone((F.ell(2.2, -4.6, 0.8, 1.9) | F.ell(2.2, -4.6, 1.9, 0.8)) & eye, 6, ch=TRIM, glow=True)
    G.near_sleeve(sk, cv, 1.8, 2.0, cuff=3, cuff_ch=SECONDARY)
    T2.stand_collar(sk, cv, SECONDARY, 2.0, 1.2, 4)
    T.pad(sk, cv, SLAB, True)


# --- on the hip, on the face -----------------------------------------------------------------
HIP_BOB = """
..dd..
.d..e.
..DE..
.DDEF.
CDDEEF
CDDEEF
dddeee
.CDEE.
.CDDE.
..DE..
..CD..
"""
LEVEL = """
..44455..
.4444555.
344443455
34443+345
333+*+*+4
33444+445
.3344+445
.33344445
..333444.
...333...
"""

# --- on the head -----------------------------------------------------------------------------
RIG_CAP = Art("""
.....44455......
...444445555....
..334444445555..
.33444444445555.
.cdedcdedcdedce.
.dccdedcdedcdeed
3344444444444555
3333444444444455
33334...........
""", 8, 11)
JIB = Art("""
....DDEEE
DDDDD...D
CC.......
""", -2, 12)
JIB_BOB = Art("""
.d.
.d.
DEF
DEF
CDE
.D.
""", -9, 10)

COURSE = Art("""
.445..445..455
44445244524455
33222222222233
34442444424455
33344.........
""", 8, 7)
PIVOT = Art("""
....de....
...ddee...
..dd11ee..
.dd1*+1ee.
dd1*+*+1ee
.cd1+*1de.
..cd11dd..
...cdde...
...ccde...
...ccde...
""", 5, 17)
BEAM = Art("""
.......................FF
....................EEEEF
................EEEEE..d.
............DDDDD.....d.e
.........DDDD.........d.e
......DDDD...........FFFFF
..DDDDD...............EEE
DDDD.....................
.d.......................
d.e......................
d.e......................
DDDDE....................
.DDD.....................
""", 13, 16)

# Appended to the tables of their layers in this order: the numbers are saved.
ROWS = {
    "cape": [("Line-Coil Pack", coil_pack), ("Plumb-Line Mantle", plumb_mantle)],
    "bottom": [("Ballast Breeches", ballast_breeches, "")],
    "top": [("Rigger's Line Coat", rigger_coat, 1.75), ("Coursed Stone Coat", course_coat, 1.75)],
    "hip": [("Plumb Bob", W.closed(W.hanging(HIP_BOB, drop=1, cord="")))],
    "face_acc": [("Level Mask", A.piece(LEVEL, -2, -4, line=True))],
    "headgear": [("Rigger's Jib Cap", H.hat(RIG_CAP, [JIB, (JIB_BOB, H.fall(-10, 6.0, (0.5, 0.5)))])),
                 ("Balance Crown", H.hat(COURSE, [PIVOT], under=[BEAM]), "keep")],
}
