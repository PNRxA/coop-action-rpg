"""Named gear (docs/NAMED_GEAR.md): the 34 pieces, each the same object as its look in doll_named.py
(1733 and 1734: doll_giant.py), and the
marks of the five sets. The keys are the pieces' item ids."""
from __future__ import annotations

from icon_kit import *  # noqa: F401,F403
from redraw.icons_dusk import art
from redraw.icons_minis import IRON, STRAW
from redraw.icons_ranged import both

INDIGO = ramp("191338", "31246a", "4b3d9a", "6c62c2", "a09ade", "dcdcf8")

WEAPONS = {
    # The Other Hand: it helps.
    "1701": (key(n0=STEEL, a=RED, A=BONE, g=LEATHER), """
.
............55
...........455
..........4553
.........4553
.....ee.4553
....dee4553
...cddee53
...cdcdeed
..DEccddeed
..CDEccddd
...CDEcbc
.ijjCDEc
.hij.CD
..hi
"""),
    # The Last Straw: tied on where the other ones broke.
    "1708": (key(n0=STRAW, a=STEEL, A=WOOD, g=RED), """
.
....4.4..5
..4.34.444.5
..34344444455
...33344444.5
.4.3333444jj
..33333jjjii
...333jiiCD.ee
.......CD.dee
......CD..dee
.....CD..dde
....CD...cde
...CD...cdd
..CD....cd
.CD
"""),
    # Guest Fire: always one more seat.
    "1714": (key(n0=IRON, a=EMBER, A=COPPER, g=GOLD), """
.
....j.....jj
....i....ii34
.....j..j..34
.....i.i...34
......DE..34
....CCDDEE34
...CCDDDDEEE
..233344444445
..2333dddd4445
..233deffed445
..233defeed44
...233dddd444
....2333444
....2......3
"""),
    # Hand-Me-Down: everybody has worn it, nobody has finished it.
    "1713": (key(n0=ROSE, a=TEAL, A=GOLD, g=WOOD, M=RED), """
.
...........444
..........3445
.........EE44
.......dEEE5
.k....ddEEE
.jk.44ddEE
..jk344dd
...jk344
...ijk34.OPP
...hijk..NOPP
..hi.jk.OOPPP
.hi...jkNNOPQ
.h.....jkNOPP
.........NNO
"""),
    # Come-Along: just out of reach.
    "1712": (key(n0=BONE, a=COPPER, g=EMBER, A=RED), """
.
.....33444
....344..344
...334....44
...34......44
..334.cdde.DD
..34..cdde.CD
..34.cdkked
..34.dkllke
..34.dkllke
..34.cdkkde
..34..cddd
.334...cd
.34
.33
"""),
    # Knock-On Effect: nobody in? Somebody will be.
    "1711": (key(n0=GOLD, a=RED, A=BONE), """
.
.CC
.CDcd
...ccD
.....DD
......Dcd
......ccD
.........Dcd
.....3444ccd
....34455445
...344....45
...334....44
...233....44
...2233..344
....2233344
"""),
}



ARMOUR = {
    # Keyhole Helm: looks out, does not let in.
    "1715": (key(n0=IRON, a=GOLD), """
.
.....344445
...3344444455
..33444444445
..34cdddddde5
..34dd####ee5
..34d######e5
..34d######e5
..34dd####ee5
..33dcd##dde4
..33dc####de4
..33dc####de4
..23cccccccd4
..223333333344
....22223333
"""),
    # Doorkeeper's Coat: two rows of buttons, every key.
    "1716": (key(n0=CLOTH, a=IRON, g=GOLD), """
.
.....cddee
....2c334d3
..cde333343dee
.ccdd2j3j34dde
.cccd23334.cdd
.223.2j3j34344
.223.233344.34
.223.233344.34
.bcc.22333jj.d
....22333j..j
...2223343jj
...222333.jj
...22233.4j
...bbccc.djj
"""),
    # Heavy Welcome: wipe your feet.
    "1717": (key(n0=VIOLET, a=IRON, g=STRAW), """
.
...33333444
...333333445
..3333.33445
..333...3344
..333...3344
.cdddd.cdddde
.bcdde.bcddee
.bcdde.bcddee
.bcdddebcdddee
.bccddebcccdde
.hijijkhijijkk
.ghihijghihijj
"""),
    # Matron's Cap: starched, with a light on for whoever wakes.
    "1718": (key(n0=PAPER, a=RED, g=EMBER), """
.
.......k
......jll
.......4
...3...4....5
..3444344455555
..3344444445555
..2334444444555
...ccccddddde
...3334444444
.233.2334444
.2334
.223344
..22.344
..2...34
"""),
    # Nightwatch Blanket: off somebody's bed, with their leave.
    "1719": (key(n0=CLOTH, a=RED, g=STRAW), """
.
.....ccdd
...cccddddee
...33#cdd#jk
..333#ccd#jjk
..233#ccc#ijk
..###########
..iij#333#cdd
..hij#334#ccd
.hhij#233#ccdd
.#############
.bccd#hij#3344
.bccd#hij#3334
.bbcc#hhi#2333
"""),
    # Lamplit Apron: the pocket is for the light.
    "1720": (key(n0=PAPER, a=TEAL, g=EMBER), """
.
....3....4
....33..44
.....3444
.....34445
.....33445
..d.ccdddd.e
.cd3334444de
.c.23kkkk44.e
...23klll45
...23kllk445
..2233jj4445
..2233444445
..2223334444
...22233334
"""),
    # Prompter's Hat: the next line is in the band.
    "1721": (key(n0=VIOLET, a=GOLD, g=PAPER), """
.
.....33444
...3334cdde
...334c###de
.jkk34c####d
.jhk34ccdddd
.jkkk34444445
.ihkjkk444445
.ijkjhk444445
..ijjkk33444
...ggghhhiii
.333333444455
.233333444455
"""),
    # Echo Waistcoat: a waistcoat, a waistcoat.
    "1722": (key(n0=ROSE, a=VIOLET, g=PAPER), """
.
..de.....de
.cde33.ij44de
.cd.334ij44.e
.cd.3334444.e
.cd.333#444.e
.cd.333j444.e
.cd.333#444.e
.cd.333j444.e
.cd.233#344.e
.cd.223.334de
.ccd.2...4.de
..ccd.....de
...cc.....d
"""),
    # Cue Cloak: up it goes.
    "1723": (key(n0=RED, a=GOLD), """
.
...33344455
..3333444455
..ddeddeddee
...323433445
...323433445
..3234.33445
..3234de3345
.32334dd33445
.32334cd33445
.3234.de33445
.3234.de.3345
.dede....deded
"""),
    # Stilt Breeches: mostly leg.
    "1724": (key(n0=RED, a=PAPER, g=STEEL), """
.
..ccddddddee
..3333344445
.333333444455
.33333.344445
..3333..34444
...cd.....de
...bd.....ce
...cd.....de
...bd.....ce
...hjk....hjk
...ik.....ik
....ij.....ij
...hij....hij
"""),
    # Paper Wings: folded along the line.
    "1725": (key(n0=PAPER, a=RED), """
.
.34........45
.3345....4455
.33345..34455
.233345.33455
.2233443334455
.1223344334451
..12234d34451
...1223d3451
....33cde44
...233.c.345
..2233...3445
..233.....345
..23.......34
"""),
    # Juggler's Cap: all three are staying up.
    "1726": (key(n0=TEAL, a=RED, g=GOLD), """
.
......344
.dee..345..jkk
.cde...4...ijk
.ccd..4....iij
...4...4...3
....4.44..3
...3344444.4
..334444444
.33344444445
.33344444445
.bccccdddddde
.bbcccccdddd
"""),
    # Moth-Eaten Duster: more holes than coat.
    "1727": (key(n0=LEATHER, a=WOOD, A=BONE), """
.
.....bcdd
...33bccd44
..3333244444
.333332444444
.23.33244##44
.23##33244..34
.bc###3344..cd
...3#33244
..333332444
..33333#4444.E
.2333333##44DE
.23.333.44444E
.2..23...34.D
.....2....4
"""),
    # Quick Goodbyes: labels on, already leaving.
    "1728": (key(n0=LEATHER, a=PAPER, g=GOLD), """
.
.......3445
.dee...3345
.cddee.3345
...ccdehjjk
.dee...3345
.cddeee3345
...ccddhjjk
.......33445
......2334445
......23344455
.....223334445
.....111222222
"""),
    # Stand-In: it can hold the fort for a minute.
    "1729": (key(n0=TEAL, a=GOLD, g=PAPER), """
.
......dde
......c.e
.......e
......dd
....33cde44
..333cd34e444
.3333h33jk4444
.333.3333344.44
.233.3333#44.4
.23..3333d44.4
.23..3333#44.4
.hi..2333d34.jk
.....2333#34
.....2223334
"""),
    # Candle Thief: one is still lit.
    "1730": (key(n0=INDIGO, a=PAPER, g=EMBER), """
.
......33344
....333444445
....3333.34445
.c.333..334445
..c33....33445
..c.2....3344.k
.c..b....334#jl
......ee.334#jk
......de.334#de
....d.de#dd##de
....d#de#de#de
...bbbccccdddde
.....2333###
.....2233344
"""),
    # Long Shadow: it goes on by itself.
    "1731": (key(n0=NAVY, a=STAR, g=GOLD), """
.
.....3...44
....33#de.44
....32de##34
....32dd##34
...3222dee234
...322#jk#234
...3221jj1223
..322122122234
..321221221223
..321221221223
.3221221221223
.322.22..22.22
.32..12..12..2
.2...1....2..2
"""),
    # Yesterday's Coat: one half of it has not happened yet.
    "1732": (key(n0=CLOTH, a=ASH, g=GOLD, A=BONE), """
.
.....cc445
...ccdb3444
..cccdd34444
.bccddd344444
.bccddd344.44
.bb.ihhi44.34
.bb.hEFFj4.34
.33.hEEFj4.34
.bb.hDEEi4.34
....3hhi444
...c33d34444
...ccdd34444
...cccd34445
...b.cd33344
"""),
    # Deep Pockets: one of them is still warm.
    "1733": (key(n0=NAVY, a=LEATHER, g=EMBER), """
.
.....33445
...22#33#445
..2223#3#4445
..22333#344345
..22.33#344.44
..22.33#344.44
.....33#k44
...l.33#jl4.k
..jkj33#4jkjj
.ccdddd#ccddde
.bbbbbb#bbbbbb
.bcccdd#bcccdd
.bccc3d#bcc4dd
..bccd.#.bccd
"""),
    # Owed and Paid: long, itemised, and stamped at the end.
    "1734": (key(n0=PAPER, a=NAVY, g=RED), """
.
..bcccccdddee
..bccccccddde
...44445555
...4bbbbb55
...44445555
...4bbb4455
...44444555
...4bbbb4555
..344444jjj5
..34bb4jj5jj
..344444jjj5
.3344444555544
.2233333333444
..22222223333
"""),
}

MARKS = {
    # Night Door: shut, but there is light under it.
    "set_night_door": (key(n0=WOOD, a=IRON, g=EMBER), """
.
.....3344
....333444
...33344445
...33344445
...cccddd45
...33344445
...333444j5
...333444j5
...33344445
...cccddd45
...33344445
...33344445
...33344445
..ijkkkkkkkj
"""),
    # Sickroom Candles: one lit, in a saucer.
    "set_sickroom_candles": (key(n0=PAPER, a=GOLD, g=EMBER), """
.
.......j
......jk
......jkl
......jlk
.......k
......344
......345
......345
......345...de
......345..c..e
......345..c..d
..ccddddddddd
...bccccccdd
....bbbbcc
"""),
    # Call and Answer: two bubbles, one an echo of the other.
    "set_call_and_answer": (key(n0=ROSE, a=VIOLET), """
.
.3344444
.33444444
.33444444
.33444444
.23344444
..3344..
..33...cccddd
..3...cccddddd
......cccddddd
......cccddddd
......bccddddd
.........ccdd
...........dd
............d
"""),
    # Featherweight: a feather on a spring.
    "set_featherweight": (key(n0=PAPER, a=STEEL), """
.
..........445
........44455
......3444455
.....34444354
....334443544
....334435444
....33435444
....2334444
.....23333
....2
...cddde
......cde
...cddde
...ccddde
"""),
    # Close Shave: a razor, open.
    "set_close_shave": (key(n0=STEEL, a=RED), """
.
..........445
.........4455
........34455
.......34455
......34455
.....34455
....34455
...33445
...3345
...ddd4
....ccdde
......ccdde
........ccdd
..........cd
"""),
}


def diagonal(fn):
    """A stamp from fn(along, across): along = x - y (-13 the grip ... 13 the tip), across = x + y - 15, + = the lower
    right. Neighbours along the diagonal differ by 2, so a shape needs both parities."""
    return "\n".join("".join(fn(x - y, x + y - 15) if 0 < x < 15 and 0 < y < 15 else "." for x in range(16)) for y in range(16))


def pause(a, c):
    if a >= 1:                                              # the blade, cut off square
        return "354"[c + 1] if abs(c) <= 1 and a <= 12 else "."
    if a in (0, -1) or a in (-9, -8):
        return ("i" if c < -2 else "k" if c > 2 else "j") if abs(c) <= 4 else "."
    if -8 < a < -1:
        w = max(1, min(3, abs(a + 4.5) + 0.5))
        return "." if abs(c) > w else "d" if a < -5 else "C" if c < 0 else "E"
    return "gh"[c + 1] if c in (-1, 0) and a >= -13 else "."


def door(a, c):
    if -1 <= a <= 10 and -6 <= c <= 6 - (a in (-1, 10)) - (a in (-1, 0, 9, 10)):
        if 2 <= a <= 7 and abs(c) <= 3 and not (a in (2, 7) and abs(c) == 3):       # the ring
            return "#" if a in (4, 5) and abs(c) < 2 else "j" if c < 1 else "k"
        if c in (-5, 5):
            return "d" if c < 0 else "e"
        return "4" if a > 7 else "3" if a > 1 else "2"
    return "bc"[c + 1] if c in (-1, 0) and -13 <= a < -1 else "."


def arm(a, c):
    if a >= 4:
        w = {4: 1, 5: 2, 6: 3, 7: 3, 8: 2, 9: 2, 10: 1, 11: 1, 12: 0, 13: 0}[a]
        return "." if abs(c) > w else "f" if c < 0 and a > 5 else "d" if c > 1 else "e"
    if c not in (-1, 0):
        return "."
    return "j" if a in (2, 3) else "1" if c == 0 and a % 4 == 0 else "34"[c + 1]


def bell(a, c):
    if a in (8, 9):
        return "2" if abs(c) <= 1 else "."
    if 0 <= a < 8:
        w = 5 if a >= 6 else 3 if a >= 4 else 2
        return "." if abs(c) > w else "5" if a == 7 else "4" if c > 0 else "3" if c > -w else "2"
    if -5 <= a < 0:                                         # the bow and its two loops
        n = abs(c)
        w = {-1: (2, 5), -2: (0, 6), -3: (0, 6), -4: (0, 5), -5: (3, 4)}[a]
        return ("c" if n < 2 else "e" if a > -3 else "d") if w[0] <= n <= w[1] else "."
    return "CD"[c + 1] if c in (-1, 0) and a < 0 else "."


def letter(a, c):
    if -7 <= a <= -3 and abs(c) <= (1 if a in (-7, -3) else 2):
        return "e" if c < 0 and a > -6 else "c" if a < -5 else "d"
    if a >= -5:
        w = 5 - (a + 5) * 0.29
        return "." if abs(c) > w else "2" if c == 0 or c == 1 and a % 2 == 0 and a < 9 else "5" if c < 0 else "3"
    return "34"[c + 1] if c in (-1, 0) else "."


def trip():
    """A crescent whose horns both hold the haft: the hole is what is left between them."""
    s = K.Spr(16)
    ring = s.ell(7.5, 7.5, 6.5, 6.5) & ~s.ell(8.8, 8.8, 4.1, 4.1)
    out = []
    for y in range(16):
        row = ""
        for x in range(16):
            if x + y in (17, 18) and 0 < x < 15 and 0 < y < 15 and y > 2:
                row += "cd"[x + y - 17]
            elif ring[y, x] and x + y < 17:
                row += "5" if x + y < 8 and not ring[max(0, y - 1), max(0, x - 1)] else "4" if x > y else "3"
            else:
                row += "."
        out.append(row)
    return "\n".join(out)


# Mirrored over the diagonal, like the other bows and arbalests (icons_ranged.both).
HOMESICK = """
.
....c
...cdj444444
..cdhEj33344
..cdhEj..3ab
...cdh....a
....c.N
.......N
.
.
.
.
.
.
.
."""
REPAIRS = """
.
.....4555
.....33344555.
....D....3345
...D......34
...D.....aA
........cd
.......cd
......cd
.....bc
....bc
...bc
.
.
.
."""


def mended():
    """One arm of steel, one of ash, a strap, and a wheel for when it is too heavy."""
    rows_ = both(REPAIRS, ((7, 7, "jk"), (6, 8, "ijk"), (7, 9, "i"))).split("\n")
    wood = {"3": "c", "4": "d", "5": "e"}
    out = ["".join(wood.get(ch, ch) if x + y > 16 else ch for x, ch in enumerate(r)) for y, r in enumerate(rows_)]
    for y, r in enumerate(("..bccd.", ".bcaadd", ".ca5aad", ".b545ad", ".ca5aac", ".bcaacc", "..bbbc."), 8):
        out[y] = "".join(n if n != "." else o for n, o in zip(r, out[y])) + out[y][7:]
    return "\n".join(out)


ICONS = table(item, {
    **{f"gear_named_{k}": (c, art(a)) for part in (WEAPONS, ARMOUR) for k, (c, a) in part.items()},
    **{k: (c, art(a)) for k, (c, a) in MARKS.items()},
    # The Long Pause: the sand has all run to one side.
    "gear_named_1702": (key(n0=STEEL, a=EMBER, A=GLASS, g=GOLD), diagonal(pause)),
    # Cellar Door: planks, straps, a ring to pull.
    "gear_named_1703": (key(n0=WOOD, a=IRON, g=GOLD), diagonal(door)),
    # Arm's Length: so far, and no nearer.
    "gear_named_1704": (key(n0=PAPER, a=STEEL, g=RED), diagonal(arm)),
    # Small Print: please read before being stabbed.
    "gear_named_1705": (key(n0=PAPER, a=RED), diagonal(letter)),
    # Round Trip: it knows the way back.
    "gear_named_1706": (key(n0=COPPER, a=WOOD), trip()),
    # Kind Regards: ring if you need anything, or if it does.
    "gear_named_1707": (key(n0=GOLD, a=ROSE, A=BONE), diagonal(bell)),
    # Homesick: a house at either end.
    "gear_named_1709": (key(n0=WOOD, a=RED, g=GLASS, D=GOLD, M=BONE), both(HOMESICK)),
    # Running Repairs: hardly any of it is the first one.
    "gear_named_1710": (key(n0=STEEL, a=WOOD, A=BONE, g=RED), mended()),
})
