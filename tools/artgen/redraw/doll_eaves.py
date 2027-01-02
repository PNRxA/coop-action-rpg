"""The Eaves' nine pieces (docs/EAVES.md) and the six looks of the Daybright bows, arbalests, slings and focuses.
*Housekeeper*: what Nan Tallow's people clean in. *Caretaker*: what is left of the Caretaker, worn by somebody shorter.
`parts.py` appends this module after doll_giant's, so these rows have the highest numbers of their layers. Once
released those numbers are fixed: newer pieces go into a module appended after this one."""
from __future__ import annotations

import raster as R
from redraw import doll_bottoms as B
from redraw import doll_capes as C
from redraw import doll_face_acc as A
from redraw import doll_garment as G
from redraw import doll_hats2 as H
from redraw import doll_hip as W
from redraw import doll_kit as D
from redraw import doll_tops2 as T2
from redraw import eaves_kit as EAVES
from redraw.doll_cloth import Cloth
from redraw.doll_kit import SECONDARY, TRIM, Art, edge, lerp
from redraw.doll_magic import Stamp, censer, cop, disc, lamp, shaft, spindle
from redraw.doll_ranged import arbalest, bow, grip, limb, mirrored, sling, stock  # noqa: F401
from redraw.doll_weapons import cut, part, trace

WOOD = D.own(EAVES.WALNUT)
CLOTH = {**D.own(EAVES.LINEN), 1: EAVES.WALNUT[0]}          # one dark outline for all of it
BLUE = {**D.own(EAVES.TICK), 1: EAVES.WALNUT[0]}
IVORY = {**D.own(EAVES.BONE), 1: EAVES.WALNUT[0]}
TIN = D.own(EAVES.TIN)
DAY = {**D.own(EAVES.DAY), 1: EAVES.WALNUT[0], 5: EAVES.K.hx("fae092"), 6: EAVES.K.hx("fff4c0")}      # a tone warmer: small lights go white


# --- on the head -----------------------------------------------------------------------------
# A mob cap: a great soft puff, a ribbon, a starched frill all round.
MOB = Art("""
.......455.4555......
....4454555545555....
...344553445544555...
..34445544455544555..
.3344445344445344555.
.33444444344443445555
.33344444344444344555
..3334444433444434455
...33344444344443455.
....bcccdddddddee....
..5445545544554555...
.45544554455445545555
..44.344.344.344.44..
""", 10, 13)
MOB_BOW = Art("""
.de..ed
dddeedd
.cdeec.
..d.d..
.dd..d.
.c...dd
""", 12, 5)

# A lamp snuffer, worn: the tin cone in three bands, its knob, the linen it stands on.
CONE = Art("""
.....de.....
.....cd.....
....ccde....
....ccde....
...bcccde...
...BCCDDE...
..bbcccdde..
..bbcccddde.
..BBCCCDDDE.
.bbbcccddddee
.bbbccccdddde
BBBCCCCDDDDEEE
""", 7, 16)
DRAPE = Art("""
33333444444455
33334444444445
33344444444455
33344444444433
33334444222222
33334444......
.33344444.....
.33343444.....
33343344......
3333.334......
.33...3.......
""", 7, 5)


# --- coats -----------------------------------------------------------------------------------
def stripes(cv, m, g, ts, ch=SECONDARY, tone=3):
    """Ticking: thin stripes that run down the cloth."""
    F = g.F
    for t in ts:
        x = -3.4 + 7.0 * t
        cv.tone((g.line(t, 0.0) | F.line((x, -7.4), (x, -1.0))) & m & (cv.slot == 3), tone, ch=ch)


def smock(sk, cv):
    """A ticking frock with the sleeves pushed up, and over it an apron with a bib, a frill and one big pocket."""
    g = T2.Gown(sk, 7.4, 1.7, cut=((0.0, 0.2), (0.5, 0.5), (1.0, 0.2)))
    F = g.F
    G.far_sleeve(sk, cv, 1.1, 2.4, 2.1)
    m = T2.coat(sk, cv, g, 0.7)
    stripes(cv, m, g, (0.06, 0.30))
    apron = m & (cv.slot == 3) & (g.strip(0.42, 1.6, 0.0, 0.9) | F.poly([(-1.0, -5.6), (6, -5.6), (6, -0.6), (-1.6, -0.6)]))
    with cv.channel(SECONDARY):
        cv.tone(apron, 5)
        cv.tone(apron & (edge(apron, -1, 0) | g.line(0.7, 0.3)), 4)
        cv.tone(apron & g.rim(3, m), 6)
        cv.tone(F.line((-0.6, -5.4), (-1.6, -7.6)) & m, 5)
    pocket = [g.at(0.62, 0.30), g.at(0.98, 0.30), g.at(0.98, 0.62), g.at(0.62, 0.62)]
    p = D.poly(pocket) & apron
    cv.tone(p, 4, ch=SECONDARY)
    cv.tone(edge(p, 0, -1), 4, ch=TRIM)
    G.belt(sk, cv, 4, TRIM, 0, (-1.7, -0.5))
    if F.deg < 50:                                          # the apron strings, tied behind
        T2.tails(sk, cv, (-3.6, -1.0), 5.0, 0.9, SECONDARY, base=5)
    s = G.near_sleeve(sk, cv, 1.1, 2.5, 2.2)
    sh, el, hd = D.arm(sk, True)
    cv.tone(D.taper(lerp(sh, el, 0.86), lerp(el, hd, 0.2), 3.0, 3.0) & s, 5, ch=SECONDARY)
    T2.stand_collar(sk, cv, SECONDARY, 0.8, 0.8, 5)


KEYS = Art("""
.E.
E.E
.E.
.E.
.EE
""", 1, 0)


def hundred_keys(sk, cv):
    """A long robe of grey sheet over a deep apron, hung with every key there is; a walnut rail across the shoulders."""
    g = T2.Gown(sk, 9.0, 1.3, cut=((0.0, 0.8), (0.2, -0.4), (0.42, 0.8), (1.0, 0.2)))
    F = g.F
    T2.bell(sk, cv, False, 2.6)
    m = T2.coat(sk, cv, g, 1.0)
    here = m & (cv.slot == 3)
    cv.tone(here & F.line((-1.6, -6.0), (2.8, -3.6)), 3)
    cv.tone(here & F.line((-2.8, -4.0), (1.8, -2.0)), 3)
    apron = here & g.strip(0.34, 1.6, 0.04, 0.84)
    cv.tone(apron, 4, ch=SECONDARY)
    cv.tone(apron & edge(apron, -1, 0), 3, ch=SECONDARY)
    cv.tone(apron & edge(apron, 0, 1), 2, ch=SECONDARY)
    keys = D.none()
    for l in (0.10, 0.48):                                  # two rows, a gap between every two keys
        for k, t in enumerate((0.44, 0.66, 0.88)):
            a = g.at(t, l)
            keys |= D.line(a, (a[0], a[1] + 1 + k % 2))
    cv.tone(keys & apron, 6, ch=TRIM)
    G.belt(sk, cv, 3, TRIM, 6, (-2.0, -0.4))
    T2.bell(sk, cv, True, 2.8)
    T2.cowl(sk, cv, D.PRIMARY, 0.5)


# --- legs ------------------------------------------------------------------------------------
def slippers(sk, cv):
    """Knee breeches with scrubbing pads, striped stockings, and felt slippers with a bobble."""
    for l in B.legs(sk, cv):
        l.piece(l.tube((1.0, 1.75), (2, 1.55)), SECONDARY, 1)
        for t in (1.3, 1.56, 1.82):
            l.tone(l.plate(t - 0.06, t + 0.07, 4, 4), 3)
        l.boot(2, 1.7, 1.75, 1.75, 0.7, ch=D.PRIMARY, up=0, cuff=None)
        l.piece(D.disc((l.to[0] + 0.6, l.to[1] - 1.3), 1.0), TRIM, 1)
        l.piece(l.tube((0, 2.5), (0.5, 2.8), (0.96, 2.3), (1.1, 2.0)))
        l.piece(l.block(1.0, 0.4, 2.7, 1.6, 1.6), TRIM, 0)
    B.hips(sk, cv, 0.6)
    B.belt(sk, cv, SECONDARY, 4, None)


# --- on the back -----------------------------------------------------------------------------
BEATER = Art("""
....dde....
..ddd.dee..
.dd.ddd.ee.
.d.d.d.d.e.
ddd..d..dde
.d.d.d.d.d.
.dd.ddd.dd.
..cdd.ddd..
....cdc....
.....d.....
....DDD....
.....d.....
.....d.....
.....d.....
""", 5, 13)
BROOM = Art("""
..DE..
..DE..
..DE..
..DE..
..DE..
..CD..
.bbcc.
.ddee.
dddeee
ddedee
cdcded
cdcded
c.cd.d
""", 3, 0)
PAN = C.grid("""
.44455555
.45555555
.44444455
3444444445
3344444444
3333444444
.222222222""")


def broom_and_beater(sk, cv):
    """A carpet beater up over the shoulder, a hand broom the other way, a dustpan between them."""
    F = D.torso_frame(sk)
    x, y = F.p(-6.4, -7.4)
    lean = -34 - 10 * sk.pose.cape
    D.draw(cv, BEATER, D.Frame((max(8.0, x), max(16.0, y)), (F.deg if F.deg < 50 else 0) + lean), C.BACK)
    fr = C.strap(cv, sk, PAN, (-2.6, 1.6))
    x, y = fr.p(-7.6, -1.6)
    D.draw(cv, BROOM, D.Frame((max(5.0, x), max(3.0, min(45.0 - BROOM.bottom, y - 3.0))), 0), C.BACK)


LEAD = Art("""
34
23
""", 1, 0)
PEG = Art("""
DE
DE
CD
C.
""", 1, 1)


def dust_sheet(sk, cv):
    """The great sheet, cut down: it hangs from a walnut rail by pegs and drags its weights along the floor."""
    lying = D.torso_frame(sk).deg > 50
    c = Cloth(sk, length=20.0, top=5.4, spread=5.0 - 2.0 * sk.pose.cape, n=12, stiff=0.1, swing=8,
              hem=((0, 1.4), (0.18, 0.2), (0.4, 1.2), (0.62, 0.0), (0.84, 1.0), (1, 0.0)))
    m = C.cloak(cv, c, 4, [(c.strip(-0.2, 0.12), 5), (c.strip(0.20, 0.28, 0.14), 3), (c.strip(0.28, 0.42, 0.1), 5),
                           (c.strip(0.50, 0.60, 0.2), 3), (c.strip(0.78, 1.3), 3)])
    with cv.channel(SECONDARY):
        cv.tone(m & c.strip(-0.3, 1.3, 0.58, 0.67), 4)
    for t in (0.0, 0.4, 0.84):
        x, y = c.q(t, 1.06)
        D.draw(cv, LEAD, D.Frame((max(4.0, min(43.0, x)), max(3.0, min(43.6, y))), 0), C.BACK, soft=1)
    F = c.F
    if not lying:
        a, b = F.p(-8.4, -7.2), F.p(1.0, -8.6)
        rail = D.cap((max(4.0, a[0]), a[1]), b, 1.0)
        with cv.channel(TRIM):
            cv.part(rail, C.BACK, 4, [(edge(rail, 0, -1), 5), (edge(rail, 0, 1), 3)], soft=1)
            for x, y in ((-7.2, -6.8), (-4.4, -7.2)):
                D.draw(cv, PEG, D.Frame(F.p(x, y), 0), C.BACK, soft=2)


# --- on the hip, on the face -----------------------------------------------------------------
DUSTER = """
...DD..
...CD..
...CD..
..ddde.
.4.5555
4454554
3445455
3344.55
.334344
3.33.4.
...3...
"""
FOLD = """
..3444455.
.344444555
.3442@2@25
.3442@2@24
..34424444
..3442445.
...344245.
...334244.
....3323..
....3..3..
"""

# --- the Daybright looks ---------------------------------------------------------------------
# Waxed heartwood with a crack of morning in it, hyacinth thread, a bone button where it is held together.
BEAM = (DAY, 5, True)
DAY_SHOT = dict(shaft=(WOOD, 5), head=(DAY, 6), fletch=(BLUE, 5), glow=True)


def button(a, b, r=1.3):
    k = r * 0.5
    return part(IVORY, (6, 5, 4), (a - r, b - k), (a - r, b + k), (a - k, b + r), (a + k, b + r), (a + r, b + k), (a + r, b - k),
                (a + k, b - r), (a - k, b - r))


ORB = [part(DAY, (6, 5, 5), (-0.8, -1.4), (-0.8, 1.4), (0.6, 2.4), (2.4, 2.4), (3.6, 1.2), (3.6, -1.2), (2.4, -2.4), (0.6, -2.4), glow=True)]

WEAPON = [
    ("Daybright Bow", bow(                                  # two shutter slats with the light coming in between them
        [part(WOOD, (5, 4, 3), (3.0, 0), (3.6, 3.6), (2.2, 7.0), (-0.4, 9.8), (-3.8, 11.8), (-4.6, 10.2), (-2.6, 7.6), (-1.2, 4.4), (-0.8, 0)),
         trace(DAY, 5, (1.2, 3.4), (0.8, 5.4), (-0.6, 7.8), glow=True)],
        [grip(BLUE, half=1.9)], string=BEAM, nock=(-3.6, 9.8), shot=DAY_SHOT, one=[button(-0.2, 10.0, 1.2)])),
    ("Daybright Arbalest", arbalest(                        # a coat hanger, spanned; its hook is the stirrup
        stock(WOOD, cut(DAY, 5, (2.0, -0.5), (2.0, 0.5), (6.6, 0.5), (6.6, -0.5), glow=True),
              cut(BLUE, 5, (-3.6, -4), (-3.6, 2), (-2.2, 2), (-2.2, -4)),
              part(TIN, (6, 5, 4), (9.4, -0.8), (9.4, 0.8), (10.8, 0.8), (10.8, 2.6), (12.4, 2.6), (13.4, 1.2), (13.4, -1.4), (12.2, -2.6),
                   (11.4, -1.6), (12.0, -0.8), (12.0, 0.8), (11.4, -0.8)), butt=2.8, tones=(5, 4, 3)),
        [limb(WOOD, (8.8, 0), (7.8, 3.4), (5.6, 7.0), (4.4, 8.4), w=(1.5, 1.2), tones=(5, 4, 3))],
        string=BEAM, nock=(4.6, 7.6), shot=DAY_SHOT)),
    ("Daybright Sling", sling(                              # a ticking napkin with a piece of the morning in it
        [part(CLOTH, (6, 5, 4), (-3.4, -1.0), (-3.4, 1.0), (-1.4, 2.8), (1.6, 3.8), (0.4, 1.6), (0.0, 0), (0.4, -1.6), (1.6, -3.8), (-1.4, -2.8)),
         trace(BLUE, 4, (-3, 0.7), (-0.6, 2.4)), trace(BLUE, 4, (-3, -0.7), (-0.6, -2.4))],
        ORB, cord=(CLOTH, 5, False), tail=[button(0.4, 0, 1.3)])),
    ("Daybright Wisplamp", lamp(Stamp("""
....4....
...455...
.4555566.
455555556
3wxbyzx45
3xybzyx45
3bbbbbb45
3yzbyxw45
3zybxyx45
344444455
.3.....4.""", DAY, WOOD, WOOD, mid=(4, 6)), DAY, (WOOD, (5, 4, 3)))),
    ("Daybright Spindle", spindle([shaft(WOOD, tones=(6, 5, 4)), *cop(BLUE, 2.2),     # a cotton reel with a needle through it
                                   part(WOOD, (6, 5, 4), (1.0, -3.8), (1.0, 3.8), (2.8, 3.8), (2.8, -3.8)),
                                   part(WOOD, (6, 5, 4), (6.4, -2.8), (6.4, 2.8), (7.8, 2.8), (7.8, -2.8)),
                                   part(IVORY, (6, 6, 5), (7.8, -0.7), (7.8, 0.7), (11.4, 0.0))], (DAY, 5), 11.0)),
    ("Daybright Censer", censer(Stamp("""
...a...
..bcd..
.45556.
4555566
3xy4yx5
3yz4zy5
3xy4yx5
3444455
.34445.
..bcd..""", DAY, WOOD, IVORY, mid=(3, 5)), DAY, (TIN, 6, 4))),
]
FIRST = 95                  # number of the first one in the weapon layer: one row of each, in this order
CLASSES = ("bow", "arbalest", "sling", "wisplamp", "spindle", "censer")

# Appended to the tables of their layers in this order: the numbers are saved.
ROWS = {
    "cape": [("Broom and Beater", broom_and_beater), ("The Great Dust Sheet", dust_sheet)],
    "bottom": [("Scrubbing Breeches", slippers, "")],
    "top": [("Ticking Smock", smock, 1.0), ("Coat of a Hundred Keys", hundred_keys, 1.6)],
    "hip": [("Feather Duster", W.closed(W.hanging(DUSTER, drop=2, cord="CC")))],
    "face_acc": [("A Fold for a Face", A.piece(FOLD, -3, -2, line=True))],
    "headgear": [("Housekeeper's Mob Cap", H.hat(MOB, [(MOB_BOW, H.fall(2, 5.0, (0.6, 0.4)))])),
                 ("Lamp-Snuffer Cap", H.hat(CONE, under=[(DRAPE, H.fall(2, 6.0, (0.5, 0.4)))]), "tuck")],
    "weapon": WEAPON,
}
