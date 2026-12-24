"""Named gear on the paper doll (docs/NAMED_GEAR.md): one weapon for each of the fourteen classes
(looks 81-94) and fifteen pieces of armour, then three more that only a darkened world gives up. Every one is an everyday thing of the lamplit world that
took up fighting: a cellar door on a stick, a sickroom bell, a coat hanger with somebody's coat on it.

`parts.py` appends this module after doll_tally's, so these rows have the highest numbers of their
layers. The numbers are fixed (items refer to them): newer pieces go into a module appended after this one."""
from __future__ import annotations

import numpy as np

import artkit as K
import raster as R
from redraw import doll_bottoms as B
from redraw import doll_capes as C
from redraw import doll_garment as G
from redraw import doll_hats2 as H
from redraw import doll_kit as D
from redraw import doll_tops as T
from redraw import doll_tops2 as T2
from redraw.doll_cloth import Cloth
from redraw.doll_kit import CRIMSON, EMBER, GOLD, LEATHER, NAVY, SECONDARY, STEEL, STONE, TEAL, TRIM, Art, edge
from redraw.doll_magic import COPPER, FULL, LOOSE, REST, Stamp, censer, light, shaft, sparks, spindle
from redraw.doll_magic import disc as whorl
from redraw.doll_ranged import GLASS, HEMP, IVORY, ROSE, Aimed, arbalest, bow, grip, limb, sling, thread
from redraw.doll_weapons import BARK, SOOT, cut, haft, paint, part, scabbard, trace, weapon

WOOD = D.own(K.WOOD)
IRON = D.own(K.ramp("1c1a30", "3a3c58", "5e6684", "8e9ab0", "c4d0d8", "f2f8f4"))
PAPER = D.own(K.ramp("33283c", "8f7a74", "c9b18f", "ecdcb2", "fbf3d6", "fffbea"))
STRAW = D.own(K.ramp("35203a", "6e4a38", "a87c40", "d8b050", "f4dc84", "fff8c8"))
BRASS = {**GOLD, 1: BARK[1]}


# --- blades and hafts ------------------------------------------------------------------------
def glove():
    """A gloved fist round the blade, one finger laid along it."""
    return [part(IVORY, (5, 4, 3), (0.6, -2.8), (0.6, 2.4), (2.4, 1.6), (2.4, -2.0)),
            part(CRIMSON, (5, 4, 3), (2.2, -1.6), (2.2, 1.6), (3.2, 2.6), (6.0, 2.6), (6.0, -2.0), (5.0, -2.8), (3.2, -2.6)),
            part(CRIMSON, (5, 4, 3), (4.4, 1.4), (4.4, 3.2), (9.4, 3.0), (9.4, 1.6)),
            cut(CRIMSON, 2, (4.2, -3.0), (4.2, 0.6), (5.0, 0.6), (5.0, -3.0))]


def hourglass():
    """Two bulbs of glass between brass plates, the sand all run to one side."""
    return [part(LEATHER, (4, 4, 4), (-4.4, -0.75), (-4.4, 0.75), (1.0, 0.75), (1.0, -0.75)),
            part(GLASS, (5, 4, 3), (1.0, -2.6), (1.0, 2.6), (3.4, 0.7), (5.8, 2.6), (5.8, -2.6), (3.4, -0.7)),
            cut(EMBER, 5, (4.2, -2), (4.2, 2), (5.8, 2.4), (5.8, -2.4), glow=True),
            part(BRASS, (5, 4, 3), (0.0, -3.2), (0.0, 3.2), (1.0, 3.2), (1.0, -3.2)),
            part(BRASS, (5, 4, 3), (5.8, -3.2), (5.8, 3.2), (6.9, 3.2), (6.9, -3.2))]


MELEE = [
    ("The Other Hand", weapon(
        [part(STEEL, (6, 4, 3), (5.0, -1.6), (5.0, 1.6), (10.4, 1.6), (13.4, -0.4), (12.0, -1.6))],
        [part(LEATHER, (4, 4, 4), (-3.4, -0.75), (-3.4, 0.75), (1.0, 0.75), (1.0, -0.75)), *glove()],
        scabbard(9.4, 1.6, CRIMSON))),
    ("The Long Pause", weapon(
        [part(STEEL, (6, 5, 3), (6.0, -1.05), (6.0, 1.05), (15.4, 1.05), (15.4, -1.05))],
        hourglass(), scabbard(15.0, 1.3, SOOT, GOLD))),
    ("Cellar Door", weapon(                                 # rounded at the top, straps, a ring to pull
        [haft(-6, 6.5, SOOT),
         part(WOOD, (5, 4, 3), (5.4, -6.0), (5.4, 3.6), (6.8, 5.8), (9.4, 6.6), (12.0, 5.8), (13.4, 3.6), (13.4, -6.0)),
         trace(WOOD, 2, (8.0, -6), (8.0, 6)), trace(WOOD, 2, (10.8, -6), (10.8, 6)),
         cut(IRON, 4, (5, -4.6), (5, -3.0), (12, -3.0), (12, -4.6)), cut(IRON, 4, (5, 2.4), (5, 4.0), (12, 4.0), (12, 2.4)),
         part(BRASS, (6, 5, 4), (7.6, -2.6), (7.6, 2.0), (10.9, 2.0), (10.9, -2.6)),
         cut(SOOT, 1, (8.5, -1.6), (8.5, 1.0), (10.0, 1.0), (10.0, -1.6))])),
    ("Arm's Length", weapon(                                # a yardstick with a point
        [haft(-15, 16, PAPER, (5, 4, 4)),
         *[cut(BARK, 3, (a - 0.45, -2), (a - 0.45, -0.4), (a + 0.45, -0.4), (a + 0.45, -2)) for a in range(-13, 14, 4)],
         cut(CRIMSON, 4, (12.6, -2), (12.6, 2), (14.6, 2), (14.6, -2)),
         part(STEEL, (6, 4, 3), (13.8, -1.05), (13.8, 0.6), (15.6, 2.4), (17.0, 1.8), (20.4, 0.3), (20.4, -0.7), (17.0, -2.4), (15.6, -3.0))])),
    ("Small Print", weapon(                                 # a letter folded to a point, sealed at the hilt
        [part(PAPER, (6, 5, 4), (2.0, -3.4), (2.0, 3.4), (5.0, 2.6), (10.6, 0.4), (10.6, -0.6), (5.0, -2.6)),
         cut(PAPER, 3, (1, -4), (1, -0.6), (12, -0.6), (12, -4))],
        [part(PAPER, (5, 4, 3), (-3.6, -0.75), (-3.6, 0.75), (1.4, 0.75), (1.4, -0.75)),
         part(CRIMSON, (6, 5, 4), (1.2, -1.0), (1.2, 1.0), (2.0, 1.7), (3.4, 1.7), (4.2, 1.0), (4.2, -1.0), (3.4, -1.7), (2.0, -1.7))],
        scabbard(8.4, 2.1, PAPER, CRIMSON))),
    ("Round Trip", weapon(                                  # two horns that nearly meet, a hole between them and the haft
        [haft(-5, 11.6),
         part(COPPER, (5, 4, 3), (11.6, -2.4), (11.6, 1.8), (10.6, 4.4), (8.0, 5.0), (5.2, 4.2), (2.6, 1.6), (2.4, 5.4), (5.2, 8.4),
              (9.0, 9.0), (12.6, 7.0), (14.6, 3.2), (14.4, -1.2)),
         trace(COPPER, 6, (3.2, 5.6), (5.6, 7.6), (9.0, 8.0), (11.8, 6.4), (13.6, 3.0))])),
    ("Kind Regards", weapon(                                # a sickroom bell, tied on with a bow
        [haft(-8, 8, IVORY),
         part(ROSE, (6, 5, 4), (6.6, 0.4), (4.2, 3.0), (4.8, 6.0), (8.4, 5.4), (8.4, 0.4)),
         part(ROSE, (6, 5, 4), (6.6, -0.8), (4.2, -3.6), (4.8, -6.6), (8.4, -6.0), (8.4, -0.8)),
         part(BRASS, (6, 5, 4), (12.6, -1.4), (12.6, 0.8), (14.6, 0.8), (14.6, -1.4)),
         part(BRASS, (6, 5, 4), (7.8, -1.4), (7.8, 0.8), (9.0, 2.2), (11.4, 2.4), (13.0, 4.0), (13.0, -4.6), (11.4, -3.0), (9.0, -2.8)),
         cut(ROSE, 3, (6.4, -1.4), (6.4, 0.8), (7.8, 0.8), (7.8, -1.4))])),
    ("The Last Straw", weapon(                              # a sheaf where blade meets shaft
        [haft(-8, 12, BARK),
         part(STEEL, (6, 4, 3), (9.4, 0.4), (13.4, -1.0), (13.4, 2.8), (11.6, 6.8), (7.4, 10.0), (9.4, 5.6)),
         part(STRAW, (6, 5, 4), (9.0, 1.4), (7.4, 1.6), (8.0, -1.4), (5.0, -5.6), (7.4, -5.2), (8.0, -7.4), (10.2, -5.6), (12.4, -7.6),
              (12.8, -5.0), (15.0, -5.2), (12.8, -1.0), (13.4, 1.6), (11.0, 1.4)),
         trace(STRAW, 3, (9.6, -2.2), (8.4, -5.2)), trace(STRAW, 3, (11.0, -2.2), (12.2, -5.2)),
         cut(CRIMSON, 5, (7, -2.0), (7, -0.4), (14, -0.4), (14, -2.0))])),
]


# --- bow, arbalest, sling --------------------------------------------------------------------
def gable(b):
    """A bird house at the end of a limb, its roof outwards, somebody at home."""
    return [part(GLASS, (5, 4, 3), (-4.6, b), (-4.6, b + 3.2), (0.4, b + 3.2), (0.4, b)),
            part(CRIMSON, (5, 4, 4), (-6.2, b + 2.8), (-6.0, b + 3.6), (-2.8, b + 6.6), (-1.6, b + 6.6), (1.8, b + 3.6), (2.0, b + 2.8)),
            cut(EMBER, 5, (-3.0, b + 0.8), (-3.0, b + 2.4), (-1.4, b + 2.4), (-1.4, b + 0.8), glow=True)]


def wheel(a, b, r=3.3):
    """A barrow wheel seen from the side."""
    k = r * 0.45
    return [part(WOOD, (5, 4, 3), (a - r, b - k), (a - r, b + k), (a - k, b + r), (a + k, b + r), (a + r, b + k), (a + r, b - k), (a + k, b - r),
                 (a - k, b - r)),
            cut(WOOD, 1, (a - 1.5, b - 1.5), (a - 1.5, b + 1.5), (a + 1.5, b + 1.5), (a + 1.5, b - 1.5)),
            trace(IRON, 5, (a, b - 1.2), (a, b + 1.2)), trace(IRON, 5, (a - 1.2, b), (a + 1.2, b))]


RING = [part(CRIMSON, (6, 5, 4), (4.6, -0.8), (4.6, 0.8), (6.6, 1.2), (6.6, -1.2)),
        part(BRASS, (6, 5, 4), (-1.0, -1.6), (-1.0, 1.6), (0.6, 3.4), (3.6, 3.4), (5.2, 1.6), (5.2, -1.6), (3.6, -3.4), (0.6, -3.4)),
        cut(SOOT, 1, (0.8, -1.4), (0.8, 1.4), (1.4, 2.0), (2.8, 2.0), (3.4, 1.4), (3.4, -1.4), (2.8, -2.0), (1.4, -2.0)),
        part(BRASS, (6, 5, 4), (-1.4, -1.4), (-1.4, 1.4), (0.2, 1.4), (0.2, -1.4))]
KNOCK = [part(STONE, (6, 5, 4), (1.0, -1.2), (1.0, 1.2), (3.2, 1.2), (3.2, -1.2))]


def knotted(draw, ramp, at=(2.0, 5.2)):
    """`draw` is a sling; ties a knot into its cord at each of the distances from the hand."""
    def knots(sk, cv):
        draw(sk, cv)
        hx, hy = sk.hand_f if sk.pose.tool != "sheathed" else (sk.sh_b[0] - 4.5, sk.sh_b[1] - 0.5)
        cord = cv.fill & (cv.rgba[..., :3] == HEMP[4][:3]).all(axis=-1)
        ys, xs = np.nonzero(cord)
        if not len(xs):
            return
        far = np.sqrt((xs + 0.5 - hx) ** 2 + (ys + 0.5 - hy) ** 2)
        for q in at:
            i = min(range(len(xs)), key=lambda j: (round(abs(far[j] - q), 3), ys[j], xs[j]))
            if abs(far[i] - q) < 1.2:
                x, y = int(xs[i]), int(ys[i])
                m = R.rect(D.W, D.H, x, y, x + 1, y + 1)
                ring = R.dilate(m) & ~cv.drawn
                cv.put(ring, ramp[1], 6)
                cv.ink |= ring
                cv.thread |= ring
                cv.put(m, ramp[4], 6)
                cv.thread &= ~m
    return knots


RANGED = [
    ("Homesick", bow(
        [limb(WOOD, (0.6, 0), (1.0, 3.4), (-0.2, 5.8), (-2.0, 7.8), w=(1.2, 1.0)), *gable(6.8)],
        [grip(CRIMSON)], nock=(-4.4, 7.2))),
    ("Running Repairs", arbalest(
        [part(WOOD, (5, 4, 3), (-5.4, -2.6), (-5.4, 0.9), (9.6, 0.9), (9.6, -1.0), (0, -1.0), (-2.6, -2.6)),
         part(IRON, (6, 5, 4), (9.0, -1.9), (9.0, 1.8), (11.0, 1.8), (11.0, -1.9)),
         limb(WOOD, (7.8, 0.8), (7.6, 3.4), (6.2, 5.4), w=(1.4, 1.3), tones=(6, 5, 4)),    # the arm that broke, in ash
         part(CRIMSON, (6, 5, 4), (4.0, -1.6), (4.0, 1.5), (5.6, 1.5), (5.6, -1.6)),  # the strap
         *wheel(-0.6, -3.6)],
        [limb(STEEL, (7.8, 0), (7.4, 3.4), (5.2, 6.8), w=(1.3, 0.8), tones=(5, 4, 3))])),
    ("Knock-On Effect", knotted(sling(RING, KNOCK, tail=[part(CRIMSON, (6, 5, 4), (-1, -1), (-1, 1), (1, 1), (1, -1))]), CRIMSON)),
]


# --- lamp, spindle, censer -------------------------------------------------------------------
BECKON = Stamp("""
..445..
.34445.
bxyyzyd
bxyzzyd
bxyyzyd
.34445.
..344..""", EMBER, COPPER, GOLD)


def come_along(sk, cv):
    """The handle is a long crooked finger; the lamp hangs in the crook of it, just out of reach."""
    p = sk.pose
    state = light(sk) if p.draw is not None else REST
    if p.tool == "sheathed":
        x, y = sk.sh_b[0] - 7.5, min(41.0, sk.sh_b[1] + 8.0)
        g = Aimed((x + 3.0, y + 2.0), (0.0, -1.0))
        paint_finger(cv, g, 1)
        BECKON.draw(cv, x, y, REST)
        return
    h = sk.hand_b if p.draw is not None else sk.hand_f
    if p.draw is not None:
        cv.fingers.append((h, 1))
    d = D.direction(sk.weapon_dir)
    g = Aimed(h, d)
    side = 1 if d[0] >= -0.3 else -1                       # the finger curls over from above, or from ahead
    if abs(d[0]) < 0.35:
        side = -1 if d[1] < 0 else 1
    pts = [(a, b * side) for a, b in FINGER]
    g.fit(pts, d)
    paint_finger(cv, g, side)
    x, y = g.at(6.4, -0.6 * side)
    x, y = min(42.0, max(5.5, x)), min(41.5, max(5.5, y))
    BECKON.draw(cv, x, y, state)
    if state in (FULL, LOOSE):
        sparks(cv, x, y, EMBER, ((0, 6, 5), (5, 4, 4), (-5, 4, 4)) if state == FULL else ((0, 6, 6), (5, 5, 5), (-5, 5, 5), (6, 0, 5), (0, 7, 4)))


FINGER = ((-3.6, 0.0), (1.0, 0.6), (2.2, 3.6), (4.2, 6.4), (7.4, 7.2), (10.4, 5.6), (11.6, 2.6))


def paint_finger(cv, g, side):
    pts = [(a, b * side) for a, b in FINGER]
    paint(cv, g, [limb(IVORY, *pts, w=(1.2, 1.0), tones=(6, 5, 4)),
                  trace(IVORY, 3, (3.2, 4.0 * side), (2.2, 5.4 * side)), trace(IVORY, 3, (7.4, 6.4 * side), (7.4, 8.2 * side)),
                  cut(CRIMSON, 5, (10.4, 3.8 * side), (13.4, 4.8 * side), (13.4, 1.4 * side), (10.4, 1.4 * side))])


MITTEN = Stamp("""
aabb.
bbcc.
.34..
3445.
34455
3445.
.44..""", EMBER, CRIMSON, IVORY, mid=(1, 0))

PATCHED = spindle(
    [shaft(LEATHER),
     part(ROSE, (6, 5, 4), (3.4, -3.2), (3.4, 3.2), (5.0, 3.2), (9.4, 0.7), (9.4, -0.7), (5.0, -3.2)),
     cut(TEAL, 4, (4.6, -4), (4.6, 4), (5.9, 4), (5.9, -4)), cut(GOLD, 5, (5.9, -4), (5.9, 4), (7.2, 4), (7.2, -4)),
     cut(NAVY, 5, (7.2, -4), (7.2, 4), (8.4, 4), (8.4, -4)),
     whorl(WOOD, 2.6, 4.2)], (ROSE, 5), 9.4)
PATCHED_PTS = [(-6.0, 0.75), (9.4, 0.7), (2.6, 4.2), (2.6, -4.2)]


def hand_me_down(sk, cv):
    """Thread of everybody's old jumpers, and the one mitten that is left of a pair."""
    p = sk.pose
    PATCHED(sk, cv)
    if p.tool == "sheathed":
        x, y = sk.sh_b[0] - 7.5 - 4.0, min(37.0, sk.sh_b[1] + 7.0)
    else:
        d = D.direction(sk.weapon_dir)
        g = Aimed(sk.hand_b if p.draw is not None else sk.hand_f, d).fit(PATCHED_PTS, d)
        x, y = g.at(2.6, 4.0 if abs(d[1]) > 0.8 else (-4.0 if d[0] > 0 else 4.0))
        x -= round(2.0 * min(1.0, p.cape))
    x, y = min(42.0, max(4.0, x)), min(37.4, max(3.0, y))
    thread(cv, [(x, y), (x, y + 2)], ROSE, 5)
    MITTEN.draw(cv, x, y + 2)


MAGIC = [
    ("Come-Along", come_along),
    ("Hand-Me-Down", hand_me_down),
    ("Guest Fire", censer(Stamp("""
......34.
......34.
...e..34.
.bccdd35.
bccddddee
.3344455.
33wxxw445
33xyzx445
33xyyx445
.3344445.
..33444..
..2...3..""", EMBER, IRON, COPPER, mid=(4, 6)), EMBER, (BRASS, 5, 3), length=3.5)),
]

WEAPON = MELEE + RANGED + MAGIC
CLASSES = ("short_blade", "long_blade", "hammer", "spear", "dagger", "axe", "staff", "scythe", "bow", "arbalest", "sling",
           "wisplamp", "spindle", "censer")
FIRST = 81                  # number of the first one in the weapon layer


# --- on the head -----------------------------------------------------------------------------
KEYHOLE = Art("""
....4445555.....
..3444444455555.
.33444444445555.
.334444EEEEEE55.
.33444DEE11EEF5.
.33444DE1111EF5.
.33444D111111F5.
.33444D111111F5.
.33444DE1111EF5.
.33444DEE11EEF5.
.33444DEE11EEF5.
.33344DE1111EF5.
.33344DE1111EE5.
.33334DDDDDDDE4.
..3333444444444.
...22333333334..
""", 8, 9)

MATRON = Art("""
55................55.
44555.........555555.
.3444444555555555555.
.3444444444455555555.
..34444444444555555..
..34444444444455555..
...cccccdddddddeee...
...3333344444444444..
..3333444............
..33333444...........
..33333344...........
..33333344...........
..33333344...........
..33333344...........
...3333333...........
...3333333...........
....33333............
""", 10, 11)
MATRON_CANDLE = Art("""
*.
**
+*
45
45
45
""", 0, 15)
MATRON_TAILS = Art("""
..344444
.3344.44
.3344.44
.334..44
.334..344
.334..344
3344..344
3344..344
334...344
33.3..344
""", 15, 3)

PROMPTER = Art("""
....444555.......
..44444455555....
.3444443CDDDE5...
.344443C1111DE...
3344443C11111D...
3344443C11111D...
3344443CCDDDDE...
.3344444444455...
.3344444444455...
.bbbccccccdddd...
.bbbccccccdddd...
33444444444445555
33333344444444555
333..............
""", 9, 16)
CUES = Art("""
ffff....
fbbf.dd.
fffd.eee
fbfdeeee
ffffdeee
.fffdeee
""", 8, 11)

JUGGLER = Art("""
......44555......
....444444555....
...33444444555...
..3344444444555..
..3344444444445..
.33ccccdddddddee.
.333cccccddddddde
.333.............
""", 9, 10)


def ball(tones, stalk, ox, oy):
    """A ball on a coiled stalk; tones = its dark, middle and light character."""
    a, b, c = tones
    return Art("\n".join([f".{b}{c}{c}.", f"{a}{b}{c}{c}{c}", f"{a}{b}{b}{c}{c}", f".{a}{b}{b}."] + stalk), ox, oy)


BALLS = [ball("cde", ["..5..", "...5.", "..4..", "...4."], 10, 15),
         ball("345", ["..D..", ".D...", "..D.."], 3, 17),
         ball("CDE", ["..5..", ".5...", "..4..", ".4..."], -4, 15)]


# --- coats -----------------------------------------------------------------------------------
IRON_PAD = Art("""
..eeeef.
.ddeeeef
ddd1ee1e
cdddddde
cccccccd
.33.33..
""", 4, 3)
KEYS = Art("""
.EE.
E..F
E..F
.EF.
.E.F
DE.F
.E.FF
DE.F
...FF
""", 1, 0)


def doorkeeper_coat(sk, cv):
    """Long and buttoned twice, iron on the shoulders, and every key there is."""
    g = T2.Gown(sk, 8.8, 1.4, split=True, cut=((0.0, 0.4), (1.0, 0.0)))
    F = g.F
    G.far_sleeve(sk, cv, 1.8, 2.1)
    T.pad(sk, cv, IRON_PAD, False)
    T2.far_panel(sk, cv, g, 7.8)
    m = T2.coat(sk, cv, g, 1.0)
    here = m & (cv.slot == 3)
    cv.tone(here & (F.line((-0.6, -7.0), (-0.2, -1.8)) | g.line(0.62, 0.0, 1.0)), 2)
    cv.tone(g.rim(1, m), 3, ch=SECONDARY)
    G.belt(sk, cv, 2)
    T2.dots(cv, [F.p(x, y) for y in (-5.4, -3.2) for x in (0.6, 3.2)] + [g.at(t, l) for l in (0.24, 0.48) for t in (0.72, 0.94)], 6)
    x, y = g.at(0.30, 0.10)
    with cv.channel(TRIM):
        D.draw(cv, KEYS, D.Frame((x - 1.5 * sk.pose.cape, min(35.5, y)), 0), 3)
    G.near_sleeve(sk, cv, 1.8, 2.1, cuff=3, cuff_ch=SECONDARY)
    T2.stand_collar(sk, cv, D.PRIMARY, 2.0, 1.2, 5)
    T.pad(sk, cv, IRON_PAD, True)


def lamplit_apron(sk, cv):
    """A sickroom apron to the shins with a light in its pocket, for the rounds at night."""
    F = D.torso_frame(sk)
    g = T2.Gown(sk, 5.0, 0.6)
    ap = T2.Gown(sk, 8.4, 1.2, waist=4.0)
    G.far_sleeve(sk, cv, 1.75, 1.9)
    T2.tails(sk, cv, (-3.4, 0.2), 7.0, 1.2, spread=0.4)
    m = T2.coat(sk, cv, g)
    bib = D.torso_mask(sk, 0.9) & F.poly([(-0.6, -6.0), (9, -6.0), (9, 1), (-1.4, 1)]) | ap.mask & ap.strip(0.22, 1.6)
    with cv.channel(SECONDARY):
        cv.part(R.clean(bib), 3, 5, [(ap.strip(0.2, 0.42), 4), (ap.strip(0.2, 0.42, 0.7), 3), (ap.rim(1), 3)], inner=cv.fill)
    cv.tone(F.band(-1.6, -0.6) & (cv.slot == 3), 3, ch=SECONDARY)
    cv.tone(F.line((-0.4, -6.0), (-2.8, -7.8)) & m, 5, ch=SECONDARY)
    a, b, c, d = ap.at(0.52, 0.24), ap.at(0.98, 0.24), ap.at(0.98, 0.62), ap.at(0.52, 0.62)
    pocket = D.poly([a, b, c, d]) & (cv.slot == 3)
    cv.tone(R.dilate(pocket), 3, ch=SECONDARY)
    cv.tone(pocket, 5, ch=TRIM, glow=True)
    q = D.lerp(D.lerp(a, b, 0.5), D.lerp(c, d, 0.5), 0.3)
    cv.tone(D.disc(q, 1.3) & pocket, 6, ch=TRIM, glow=True)
    G.near_sleeve(sk, cv, 1.75, 1.95, 1.7, cuff=5, cuff_ch=SECONDARY)
    G.collar(sk, cv, 6)


def echo_waistcoat(sk, cv):
    """Cut twice from one pattern and not quite put on the same way: everything on it happens again, two
    pixels later."""
    F = D.torso_frame(sk)
    cut_ = [(-4.4, -7.8), (3.0, -7.8), (4.2, -3.4), (4.4, 0.4), (3.0, 3.8), (1.2, 1.4), (-2.0, 1.8), (-4.4, 4.4), (-4.8, 0.0)]

    def shape(dx, dy):
        return F.poly([(x + dx, y + dy) for x, y in cut_])
    with cv.channel(SECONDARY):
        G.far_sleeve(sk, cv, 1.6, 1.9)
    with cv.channel(TRIM):                                  # the echo, on both sides
        for dx, dy in ((-2.6, 1.0), (2.2, -0.6)):
            far = shape(dx, dy)
            far[46:] = False
            cv.part(far, 3, 4, [(edge(far, 0, 1), 3)], soft=1)
    m = R.clean(shape(0, 0) | D.torso_mask(sk, 0.7, 1.6))
    cv.part(m, 3, 4, G.light(F)[:2], inner=D.flesh(sk), soft=1)
    here = m & (cv.slot == 3)
    cv.tone(here & F.poly([(0.6, -8), (4.6, -8), (3.6, -3.4), (2.6, -3.0)]), 5, ch=SECONDARY)       # the shirt
    for dx, t, ch in ((-2.0, 3, TRIM), (0.0, 6, TRIM)):                                             # two pairs of lapels
        cv.tone(here & (F.line((0.6 + dx, -7.4), (2.4 + dx, -3.2)) | F.line((1.4 + dx, -7.4), (3.0 + dx, -3.6))), t, ch=ch)
    cv.tone(here & F.line((2.2, -2.6), (2.0, 2.0)), 2)
    T2.dots(cv, [F.p(1.0, -1.4), F.p(1.0, 0.6)], 6)
    T2.dots(cv, [F.p(-1.2, -1.0), F.p(-1.2, 1.0)], 3)
    with cv.channel(SECONDARY):
        G.near_sleeve(sk, cv, 1.6, 1.95, cuff=3)
    G.collar(sk, cv, 6)


HEM_MOTH = Art("""
D...F
DD.FF
DDCEF
.DCE.
""", 2, 2)


def moth_duster(sk, cv):
    """More holes than coat. The moths came with it."""
    g = T2.Gown(sk, 9.2, 1.8, cut=((0.0, 1.8), (0.14, -2.2), (0.3, 1.2), (0.48, -2.8), (0.66, 1.4), (0.84, -2.0), (1.0, 0.6)))
    F = g.F
    G.far_sleeve(sk, cv, 1.75, 2.0)
    m = T2.coat(sk, cv, g, 0.9)
    here = m & (cv.slot == 3)
    for t, l, r in ((0.22, 0.34, 1.5), (0.76, 0.42, 1.8), (0.44, 0.74, 1.6)):
        hole = D.disc(g.at(t, l), r, r * 1.15) & here
        cv.tone(R.dilate(hole) & here, 5)
        cv.tone(hole, 2)
        cv.tone(R.shift(hole, 0, 1) & hole & R.shift(hole, 1, 0), 1)
    cv.tone(g.rim(1, m), 3)
    cv.tone(F.line((1.6, -6.6), (1.8, 0.4)) & here, 2)
    G.belt(sk, cv, 3, SECONDARY)
    beat = int(sk.hand_f[0] * 2 + sk.hip[1] * 3) % 2
    for t, l, dx, dy in ((0.0, 0.8, -3.5, -0.5), (1.0, 0.95, 2.5, 0.0)):
        x, y = g.at(t, l)
        x, y = min(43.0, max(4.0, x + dx)), min(43.4, max(4.0, y + dy - beat))
        with cv.channel(TRIM):
            D.draw(cv, HEM_MOTH, D.Frame((x, y), 0), 3)
    G.near_sleeve(sk, cv, 1.75, 2.05, cuff=3, cuff_ch=SECONDARY)
    T2.drape(sk, cv, [(-5.6, -6.2), (-4.4, -9.0), (-1.6, -7.6), (2.6, -7.8), (4.8, -7.0), (2.8, -4.6), (0.8, -5.6), (-3.2, -4.6)], SECONDARY, 4)


# --- legs ------------------------------------------------------------------------------------
def sole(l, thick=1.3, back=1.8, reach=1.6):
    """The strip under a boot, from heel to toe."""
    d = B.unit(l.to[0] - l.an[0], l.to[1] - l.an[1])
    n = (-d[1], d[0])

    def c(p, x, y):
        return p[0] + d[0] * x + n[0] * y, p[1] + d[1] * x + n[1] * y
    m = D.poly([c(l.an, -back, 1.6 - thick), c(l.to, reach, 1.6 - thick), c(l.to, reach, 1.7), c(l.an, -back, 1.7)])
    m[46:] = False
    return m


def bristles(m):
    X, Y = R.grid(D.W, D.H)
    return m & (np.floor(X).astype(int) % 2 == 0)


def heavy_welcome(sk, cv):
    """Padded trousers, boots of boiler iron, a doormat under each: wipe them on somebody."""
    for l in B.legs(sk, cv):
        l.boot(1.2, 2.7, 2.6, 2.1, 0.6, ch=TRIM, up=0, cuff=None)
        l.tone(l.plate(1.5, 1.62, 4, 4), 2, TRIM)
        l.tone(l.plate(1.7, 1.86, 0.2, 1.0), 6, TRIM)
        m = l.piece(sole(l, 1.8, 2.6, 2.6), SECONDARY, 0)
        l.tone(bristles(m), 2, SECONDARY)
        l.piece(l.tube((0, 2.7), (0.6, 3.2), (1.1, 2.8)))
        l.tone(l.plate(0.5, 0.62, 4, 4), 3)
        l.piece(l.plate(1.12, 1.32, 3.4, 3.4), TRIM, 1)
    B.hips(sk, cv, 1.0)
    B.belt(sk, cv, SECONDARY, 3)


def stilt_breeches(sk, cv):
    """All leg: breeches that stop at once, shins wound thin, a coil spring under each heel."""
    for l in B.legs(sk, cv):
        l.boot(1.7, 1.6, 1.65, 1.3, 0.0, up=-1, cuff=None)
        m = l.piece(sole(l, 1.9, 1.6, 1.0), TRIM, 1)
        l.tone(bristles(m), 2, TRIM)
        m = l.piece(l.tube((0.4, 1.6), (1.0, 1.45), (1.75, 1.35)), SECONDARY, 1)
        for t in (0.72, 0.94, 1.2, 1.42, 1.64):
            l.tone(l.plate(t, t + 0.1, 3, 3) & m, 3, SECONDARY)
        m = l.piece(l.tube((0, 2.7), (0.32, 3.3), (0.42, 3.0)))
        l.tone(edge(m, 0, 1), 3)
    B.hips(sk, cv, 1.0)
    B.belt(sk, cv, TRIM, 4)


def quick_goodbyes(sk, cv):
    """Light trousers, running boots with two buckles, and luggage labels tied to the heels like wings."""
    for l in B.legs(sk, cv):
        l.piece(l.tube((0, 2.1), (0.8, 2.1), (1.45, 1.7)))
        l.boot(1.3, 1.9, 1.8, 1.6, 0.7, up=0, cuff=None)
        l.piece(l.plate(1.26, 1.42, 2.4, 2.4), SECONDARY, 1)
        for t in (1.58, 1.82):
            l.tone(l.plate(t, t + 0.1, 3, 3), 2, SECONDARY)
            l.tone(l.plate(t - 0.04, t + 0.16, -0.4, 1.4), 6, TRIM)
        w = D.none()
        for t, q, b in ((1.6, 1.12, 4.6), (1.86, 1.62, 4.8)):
            w |= D.taper(l.at(t, -1.6), l.at(q, -b), 0.4, 0.8)
        w[45:] = False
        l.piece(w, TRIM, 2 if l.near else 1)
    B.hips(sk, cv, 0.3)
    B.belt(sk, cv, SECONDARY, 3)


# --- on the back -----------------------------------------------------------------------------
def nightwatch_blanket(sk, cv):
    """A quilt off somebody's bed, squares of everything, worn like a uniform."""
    c = Cloth(sk, length=13.4, top=4.4, spread=4.6, stiff=0.1, hem=((0, 0.2), (0.5, 0.6), (1, 0)))
    m = C.cloak(cv, c, 4, [(c.strip(0.8, 1.2), 3)])
    ts, ls = (-0.3, 0.24, 0.52, 1.3), (0.04, 0.36, 0.68, 1.0)
    dye = ((SECONDARY, 4), (TRIM, 4), (None, 5))
    for j in range(3):
        for i in range(3):
            ch, t = dye[(i + 2 * j) % 3]
            q = c.strip(ts[i], ts[i + 1], ls[j], ls[j + 1]) & m
            cv.tone(q, t if i < 2 else t - 1, ch=ch)
    for j in ls[1:3]:                                       # the quilting between the squares
        cv.tone(D.none() | D.line(c.q(0, j), c.q(1, j)) & m, 2)
    for t in ts[1:3]:
        pts = [c.q(t, l / 6) for l in range(1, 7)]
        for a, b in zip(pts, pts[1:]):
            cv.tone(D.line(a, b) & m, 2)
    cv.tone(c.hem(1), 5, ch=SECONDARY)
    roll = c.F.taper((-7.2, -6.4), (2.0, -8.0), 2.1, 1.6)
    with cv.channel(SECONDARY):
        cv.part(roll, C.BACK, 4, [(edge(roll, 0, -1), 5), (edge(roll, 0, 1), 3)])


TASSEL = Art("""
.D.
.E.
DEF
.E.
DEF
DEF
""", 1, 0)


def cue_cloak(sk, cv):
    """The house curtain, drawn back on a cord, with its fringe and its valance."""
    c = Cloth(sk, length=14.4, top=4.2, spread=5.8, stiff=0.1,
              hem=((0, 0.6), (0.12, 1.2), (0.25, 0.0), (0.38, 1.2), (0.5, 0.0), (0.63, 1.2), (0.75, 0.0), (0.88, 1.0), (1, 0)))
    m = C.cloak(cv, c, 4, [q for t in (0.02, 0.27, 0.52, 0.77) for q in ((c.strip(t, t + 0.09, 0.2), 5), (c.strip(t + 0.14, t + 0.24, 0.2), 2))])
    with cv.channel(TRIM):
        cv.tone(c.hem(1) & m, 5)
    x, y = c.q(-0.02, 0.56)                                 # the cord that holds it back
    with cv.channel(TRIM):
        for a, b in ((c.q(-0.04, 0.5), c.q(0.4, 0.62)), (c.q(0.4, 0.62), c.q(1.0, 0.5))):
            cv.tone(D.line(a, b) & m, 5)
        D.draw(cv, TASSEL, D.Frame((max(4.0, x - 1.0), min(37.0, y)), 0), C.BACK)
    k = 1 - min(1.0, max(0.0, sk.pose.cape_lift))
    up = Cloth(sk, length=4.4, top=4.2 + 1.6 * k, spread=1.0 + 2.6 * k, n=6,
               hem=((0, -0.8), (0.17, 1.6), (0.34, -0.8), (0.5, 1.6), (0.67, -0.8), (0.84, 1.6), (1, -0.6)))
    v = up.mask | C.neck(up, 5.2, 2.2)
    with cv.channel(SECONDARY):
        cv.part(v, C.BACK, 4, [(up.strip(-0.2, 0.3), 5)])
    cv.tone(edge(v, 0, 1) & v, 5, ch=TRIM)


WING_TOP = C.grid("""
55...............
5555.............
456555...........
4456555..........
.4456655.........
.44445655........
..334456555......
..3334455655.....
...33344456655...
...233334445655..
....2333344456655
.....223333444566
.......2233334445
.........22333344
............22333""")
WING_LOW = C.grid("""
.........33344555
.....333344455564
..33334445556644.
334444555664443..
.44555666444333..
..3356644443332..
...33444433322...
....3344333......
.....33332.......
......332........""")


def paper_wings(sk, cv):
    """Two sheets folded along the same creases as a letter, and stiff enough to lean on."""
    a = C.flap(sk)
    C.strap(cv, sk, WING_LOW, (-3.0, 6.0), -a * 0.4)
    C.strap(cv, sk, WING_TOP, (-3.0, -1.0), a)
    F = D.torso_frame(sk)
    with cv.channel(TRIM):
        cv.part(F.ell(-4.4, -2.2, 1.5, 1.5), C.BACK, 4, [(F.ell(-4.0, -2.8, 0.7, 0.7), 6)])


SPARE = C.grid("""
.......EE....
......E..E...
.........E...
........E....
.......DE....
.....DDEEED..
...4DD445DD5.
..444cdd4455.
.4444ccd44455
344444c444455
334444E444.55
334.44444..45
333.4444E..45
33..4444...44
33..3444E..44
ee..34444..dd
d...34444..d.
....33444....
....33344....""")


def stand_in(sk, cv):
    """A spare coat on its hanger, buttoned up and ready to go on for you."""
    p = sk.pose
    C.strap(cv, sk, SPARE.moved(lambda q: {(x - int(round(2.0 * p.cape * max(0, y + 9) / 9.0)), y): ch for (x, y), ch in q.items()}),
            (-4.0, 7.0), -4)


# --- from a darkened world (items 1730-1732): ink, plum and moonlight, one small warm light on each -----
THIEF = Art("""
.....344455.........
...3344444555.......
..334444444455......
.33444..3444455.....
.3344....3444455....
.334.....34444455...
.334....3344444455..
..34....3344444445..
.......33444444444..
......334444444444..
.....bbbbbbccccccddd
.....abbbbbbbccccccd
......3334444.......
......333444........
......333444........
......333444........
......333444........
......333344........
.......33334........
........3333........
""", 12, 15)
THIEF_WICK = Art("""
a.
aa
""", 10, 7)
THIEF_SMOKE = Art("""
..d.
.cd.
cc..
cc..
.cc.
..b.
""", 15, 12)
ENDS = Art("""
......*....
.....+*....
.....++....
de....b....
de...de....
ce...de..de
ce.de.ce.ce
""", 5, 11)


def candle_thief(sk, cv):
    """Every one of them was still good. One of them is still lit."""
    H.hat(THIEF, [ENDS, (THIEF_WICK, H.bend(-7, 6.0, 0.5))], under=[(THIEF_SMOKE, H.bend(-6, 5.0, 0.8))])(sk, cv)


MOON = Art("""
.eff
ef..
ee..
def.
.dee
....
.*..
""", 3, 2)


def long_shadow(sk, cv):
    """Longer than it should be at this hour, and it goes on along the floor by itself."""
    c = Cloth(sk, length=15.6, top=5.2, spread=4.2, stiff=0.1,
              hem=((0, 2.6), (0.1, 0.4), (0.2, -2.6), (0.34, 1.6), (0.46, -2.4), (0.6, 1.8), (0.74, -2.2), (0.88, 1.4), (1, 0)))
    fingers = D.none()
    for t, reach, lift in ((0.0, 8.0, 0.0), (0.3, 6.0, 1.6)):
        x, y = c.q(t, 0.94)
        fingers |= D.taper((x + 1.5, y), (max(2.6, x - reach), min(45.0, y + 1.4 - lift)), 1.5, 0.5)
    fingers[46:] = False
    m = C.cloak(cv, c, 2, [(c.strip(-0.2, 0.08), 4), (c.strip(0.08, 0.2, 0.1), 3), (c.strip(0.44, 0.56, 0.3), 3)], grow=fingers)
    cv.tone(edge(m, -1, 0) & m, 4)
    x, y = c.F.p(-5.6, -4.4)
    with cv.channel(SECONDARY):
        D.draw(cv, MOON, D.Frame((x, y), 0), C.BACK, soft=1)


CLOCK = Art("""
.D*D.
DfffE
CffeE
DfeeE
.CDC.
""", 2, 2)


def yesterdays_coat(sk, cv):
    """Bought tomorrow, worn since yesterday. The clock on it has given up on both."""
    g = T2.Gown(sk, 8.8, 1.6, cut=((0.0, 1.0), (0.14, -1.2), (0.3, 0.8), (0.46, -0.6), (0.5, 0.4), (1.0, 0.2)))
    F = g.F
    G.far_sleeve(sk, cv, 1.8, 2.1)
    m = T2.coat(sk, cv, g, 0.9)
    here = m & (cv.slot == 3)
    old = here & (F.poly([(-14, -12), (0.4, -12), (0.4, -1.0), (-14, -1.0)]) | g.strip(-0.8, 0.5))
    cv.tone(old, 4, ch=SECONDARY)
    cv.tone(old & (g.strip(-0.8, 0.16) | F.poly([(-14, -12), (-2.8, -12), (-2.4, -1), (-14, -1)])), 3, ch=SECONDARY)
    cv.tone(here & (F.line((0.6, -7.4), (0.6, -1.0)) | g.line(0.5, 0.0, 1.0)), 2)
    for t0, t1, l0, l1 in ((0.14, 0.36, 0.55, 0.82),):
        patch = here & D.poly([g.at(t0, l0), g.at(t1, l0), g.at(t1, l1), g.at(t0, l1)])
        cv.tone(R.dilate(patch) & old, 2, ch=SECONDARY)
        cv.tone(patch, 4)
    cv.tone(g.rim(1, m) & ~old, 5)
    G.belt(sk, cv, 2, D.PRIMARY, 0)
    with cv.channel(TRIM):
        D.draw(cv, CLOCK, D.Frame(g.at(0.6, 0.42), 0), 3)
    with cv.channel(SECONDARY):
        G.near_sleeve(sk, cv, 1.8, 2.1, cuff=3)
    sh, el, hd = D.arm(sk, True)
    cv.tone(D.disc(el, 1.3) & (cv.slot == 5), 5)
    T2.stand_collar(sk, cv, D.PRIMARY, 2.0, 1.2, 5)


# Appended to the tables of their layers in this order: the numbers are saved.
ROWS = {
    "cape": [("Nightwatch Blanket", nightwatch_blanket), ("Cue Cloak", cue_cloak), ("Paper Wings", paper_wings), ("Stand-In", stand_in),
             ("Long Shadow", long_shadow)],
    "bottom": [("Heavy Welcome", heavy_welcome, ""), ("Stilt Breeches", stilt_breeches, ""), ("Quick Goodbyes", quick_goodbyes, "")],
    "top": [("Doorkeeper's Coat", doorkeeper_coat, 1.75), ("Lamplit Apron", lamplit_apron, 1.7),
            ("Echo Waistcoat", echo_waistcoat, 1.55), ("Moth-Eaten Duster", moth_duster, 1.6),
            ("Yesterday's Coat", yesterdays_coat, 1.75)],
    "headgear": [("Keyhole Helm", H.hat(KEYHOLE), "tuck"),
                 ("Matron's Cap", H.hat(MATRON, [(MATRON_CANDLE, H.bend(-10))], under=[(MATRON_TAILS, H.fall(-1))]), "tuck"),
                 ("Prompter's Hat", H.hat(PROMPTER, [CUES])),
                 ("Juggler's Cap", H.hat(JUGGLER, under=[(b, H.bend(-9, 6.0, 0.8)) for b in BALLS])),
                 ("Candle Thief", candle_thief, "tuck")],
    "weapon": WEAPON,
}
