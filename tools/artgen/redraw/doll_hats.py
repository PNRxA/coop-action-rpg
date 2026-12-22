"""Headgear 1-22: hand-placed grids in the head frame (rules in doll_kit.py), and what of them moves
with the pose: plumes, tails and soft tips trail like hair. 23-44 are in doll_hats2.py."""
from __future__ import annotations

from redraw import doll_hats2
from redraw import doll_kit as D
from redraw.doll_kit import Art


def still(cells, sw, lift):
    return cells


def hat(body, behind=(), front=(), sway=still, corner=()):
    """Draw function of a hat: `body` is a grid; `behind` and `front` are (grid, mover) pieces drawn
    before and after it; `sway` moves the body's own loose end. `corner`: outline pixels that
    square off the lower back edge of a brimless hat, where hair would show a raw pixel. The hat
    lands on the lowest row of `body` when it is knocked off."""
    def draw(sk, cv):
        fr = D.hat_frame(sk, body.bottom)
        for art, move in behind:
            D.draw(cv, art.moved(lambda c: move(c, *sk.pose.hair)), fr, 4, inner=D.none())
        D.draw(cv, body.moved(lambda c: sway(c, *sk.pose.hair)), fr, 4, inner=D.none())
        for m in Art.of({c: "1" for c in corner}).place(fr).values():
            cv.put(m, D.T[1], 4)
            cv.ink |= m
        for art, move in front:
            D.draw(cv, art.moved(lambda c: move(c, *sk.pose.hair)), fr, 4)
    return draw


def ribbon(start, span=4.0, gain=(0.5, 0.8)):
    """Cloth or feather behind column `start`: the further back, the more it trails and rises."""
    return lambda cells, sw, lift: D.trail(cells, sw, lift, start, span, gain)


def quill(cells, sw, lift):
    """A stiff feather: its far end only bobs up and down."""
    k = max(-1.0, min(2.0, 0.6 * lift))
    return {(x, y - int(round(k * max(0, -x) / 9.0))): ch for (x, y), ch in cells.items()}


def nod(foot, span):
    """A soft upright tip: the higher above row `foot`, the more it leans back."""
    return lambda cells, sw, lift: {(x - int(round(max(-1.0, min(2.0, 0.6 * sw)) * max(0, foot - y) / span)), y): ch
                                    for (x, y), ch in cells.items()}


CAP = Art("""
....33444..........
..3344444455.......
.334444444455......
33444444444555.....
33bbbbbbbbbbbb.....
3333444444444455555
22223333..22233344.
2222...............
""", 7, 10)
CAP_FEATHER = Art("""
.FF........
.EFF.......
..EEFF.....
...DEEF....
....DDEE...
......DD...
""", 12, 12)

WITCH = Art("""
...3333444445.......
...bbbbccEFFc.......
...bbbbccEDFc.......
33334444444444455555
.3322333333..2223344
..32222.............
""", 10, 8)
WITCH_TIP = Art("""
..344......
.34445.....
33.34444...
3...34445..
....334445.
....334445.
....3344445
...33444445
...33344444
""", 10, 16)

HORNED = Art("""
.....444444...
...34444444444
..334444444444
.3334444444444
.3334444444444
.ccccccccdddddd
.bbbbbbbbcccccc
.3334443.....dd
.33344443....cd
.33344443....cd
.33344443....c
.33344443......
.33344443......
.33344443......
..3344443......
...333443......
""", 8, 10)
HORN = Art("""
.......66.
......666.
.....566..
....5566..
...4555...
..44555...
..444555..
..4445555.
...4445555
....444455
......444.
""", 8, 15)
HORN_FAR = Art("""
.....5
....55
....5.
...45.
..445.
..444.
.3444.
.3444.
""", -1, 15)

HOOD = Art("""
...........344444.......
.........334444444555...
.......33333444444455555
.3...3333334444444445555
.333333333444444445555..
...3333333444444445.....
.....33333444444445.....
.......33344444445......
.......33334444445......
.......33334444445......
.......33334444445......
.......33334444445......
.......33334444445......
........3333444445......
.......33333344445......
......333333344445......
""", 16, 9)

HEADBAND = Art("""
.......4455FFE5
4444444444EFEE5
3333333........
""", 7, 5)
BAND_TAILS = Art("""
......44.
..444454.
444433.34
33...334.
....334..
...334...
...33....
""", 15, 5)

CIRCLET = Art("""
..5....5......
..5...55.....5
..55.555....55
.5555555555555
4444444.......
""", 7, 7)

CIRCLET_GEM = Art([".F.", "FFE", "FEE", "EED", ".D."], -3, 8)

TOADSTOOL = Art("""
......3444455.......
....34444444555.....
..3334444eee4445555.
.333ee444eee444ee555
.33eeee4444444eeee55
333eeee4444444eee455
3333ee44444444444455
.22cccbcccbcccbccc22
...bbbbb............
""", 10, 11)

GOGGLES = Art("""
.......5555.555.
......5bbbf5bbf5
......5bbff5bff5
3344444bbbc5bbc5
33333334555.455.
333333..........
""", 7, 8)

GREAT = Art("""
...33444445555.
..3344444444555
.33344444444555
.33344444444555
.33344444444555
.33344444444555
.bbbccccccccddd
.33344555555dd5
.333441111111dd
.333441111111dd
.33344444444cdd
.33334442424cdd
.33334444444cdd
.33333442424ccd
.33333344444ccd
.2223333333333.
""", 8, 9)
GREAT_PLUME = Art("""
....55544....
..44444444...
.44433344444.
4433...33444.
433......333.
33........33.
33...........
""", 13, 13)

LEAF_BAND = Art(["......44444444", "33344444444444", "3333333......."], 7, 5)
LEAF = Art(["5..", "45.", "455", "445", "344", ".3."], 0, 5)
LEAVES = [(LEAF.shifted(x, y), still) for x, y in ((3, -5), (-7, -4), (0, -6), (-3, -5))]
BERRIES = Art(["EF.", "DEE", ".DD"], 8, 5)

BERET = Art("""
......33...........
.......3...........
....34444445.......
..333444444455.....
.33334444444455555.
3333344444444444555
2333334444444444455
.22333333344444445.
..2222223333333333.
...22222...........
""", 10, 12)
BERET_PIN = Art([".E.", "EFE", ".E."], 5, 8)

STRAW = Art("""
.......34444455.......
......3344433455......
......34433444335.....
......bbbcccccccd.....
......bbbcccccccd.....
..33444333444334445555
.443334444333444333444
332.22223333.322233.44
.....3333.............
.....3333.............
""", 11, 10)

BANDANA = Art("""
.....3444455...
...3344444455..
..334ee44444455
.3334ee44ee4455
.33344444ee4445
.333344444444555
.333333334555555
.3333333.......
..2333.........
""", 8, 9)
BANDANA_TAILS = Art("""
.......dd
..ddd.ccd
ddccccccc
cbb..cbbc
....ccb..
...ccb...
...bb....
""", 15, 6)

BUCKET = Art("""
......4445555......
.....344444455.....
.....344444445.....
....33444444455....
....bbbcccccccc....
...3334444444455...
..333444444444455..
3333222222....23455
.................44
""", 10, 10)

TALL = Art("""
...33444445555...
...33444444555...
...33444444455...
....3344444455...
....3344444455...
....334444445....
....334444445....
....334444445....
....bbbcccccd....
....bbbcccccd....
33334444444455555
.2222333333..2334
..22222..........
""", 9, 15)
TALL_FEATHER = Art("""
.FF.....
.EFF....
..EEFF..
..DEEEF.
....DEEE
.....DD.
""", 12, 12)

BEANIE = Art("""
....34344435...
...3443444355..
..344434443455.
..344344434455.
.55555555566666
.344344344344455
.344344344344455
.333333333333334
....3333.......
""", 8, 11)
POMPOM = Art("""
..ddee.
.cddeee
ccdddee
bcccddd
.bbccc.
""", 5, 15)

FLOWERS = Art("""
......55......5
..55.4455.55.55
.44544445445544
334443334444444
33333333.......
""", 8, 7)
BLOOM = [".ee.ee.", "eeeeeee", ".eeFFe.", ".deFFe.", "ddeeeed", ".dd.dd."]
BUD = [".E.", "EeE", ".D."]
BLOOMS = [(Art(BUD, 7, 6), still), (Art(BUD, -4, 7), still), (Art(BLOOM, 4, 10), still)]

FEATHERED = Art("""
......34445........
....33444455.......
...3344444455......
...33444444455.....
45.bbbcccccccd.....
44433344444444555..
.4433333444444445555
..33222222....2233..
...2222............
""", 10, 10)
PLUME = Art("""
.......EEEEFF....
....EEEEFFFFFFF..
...EEFFFEEEDDEEF.
..EEFE.DD.DD.DEE.
.EEF.DD.......DE.
.EFD..........DD.
EED..............
.D.D.............
""", 17, 14)

MOSSHOOD = Art("""
......334444444.....
....33333444444455..
...3333444444444ddd.
..33334444444dddddde
..3333444444dddccddd
..33334444ddddbb.cc.
..3333444dddcb......
..3333444ddcb.......
..33334444dc........
..33334444dc........
..33334444dc........
..33334444dc........
...3333444dd........
...3333444dd........
..cc333444dd........
..ccc.3cc.cc........
...c...cc..c........
""", 11, 9)
SHROOMS = Art("""
......***....
.....*+++*...
.***..EE.....
*+++*.EE.....
..EE..EE.....
..EE.........
""", 9, 14)

GEODE = Art("""
.55444555445555
3344433444334445
3333444333444344
33333333........
""", 8, 6)
CRYSTALS = [(Art(rows, ox, oy), still) for rows, ox, oy in (
    (["*...", "**..", "+*D.", "+**D", ".+*D"], 8, 10), (["..*", ".**", "+*D", "+*D", "+*D"], -3, 10),
    (["..*.", ".**.", "+**D", "+**D", "+**D", "+*+D", "+*+D", ".++D"], 2, 13))]

CINDER = Art("""
.....3444455.......
...334444444455....
..33344444444455...
..333444444444555..
..333444444444555..
..DDEEEEEEEEEEEFFFF
..222233333.223333.
..2222.............
""", 9, 10)
CINDER_SPIKES = Art("""
......F.....
.....EF.....
.....EEF....
.F...DEE....
.EF.DDEE....
.DEF.DEEE...
F.DEEDDEE...
EF.DEE......
DEEDDE......
.DDE........
""", 10, 15)
CINDER_GOGGLES = Art("""
.EEE.EEE.
E&@@E&@@E
E&&@E&&@E
.DDD.DDD.
""", 1, 10)

CAGE = Art("""
.....244524455.
...34424452445.
..344244452445.
..344244452444.
.cccccccccdddddd
.bbbbbbbbccccccc
.....444.......
.....344.......
""", 8, 9)
CAGE_LAMP = Art("""
....55....
..444555..
.44444555.
.3+4**5+5.
.3+4**5+5.
.3+4**5+5.
.3+4++5+5.
3344444555
""", 6, 16)


def draw_cap(sk, cv):
    fr = D.hat_frame(sk, CAP.bottom)
    D.draw(cv, CAP, fr, 4, inner=D.none())
    D.draw(cv, CAP_FEATHER.moved(lambda c: quill(c, *sk.pose.hair)), fr, 4)


# (name, draw[, "keep" | "tuck"]): how it treats the hair, see characters.hair_cut
HEADGEAR = [
    ("Wanderer Cap", draw_cap),
    ("Hedge-Witch Hat", hat(WITCH, behind=[(WITCH_TIP, nod(-9, 5.0))])),
    ("Horned Helm", hat(HORNED, [(HORN_FAR, still)], [(HORN, still)]), "tuck"),
    ("Traveller's Hood", hat(HOOD, sway=ribbon(-9, 5.0)), "tuck"),
    ("Headband", hat(HEADBAND, [(BAND_TAILS, ribbon(-8))]), "keep"),
    ("Silver Circlet", hat(CIRCLET, front=[(CIRCLET_GEM, still)]), "keep"),
    ("Toadstool Cap", hat(TOADSTOOL)),
    ("Delver Goggles", hat(GOGGLES), "keep"),
    ("Great Helm", hat(GREAT, [(GREAT_PLUME, ribbon(-4, 6.0))]), "tuck"),
    ("Leaf Crown", hat(LEAF_BAND, front=LEAVES + [(BERRIES, still)]), "keep"),
    ("Beret", hat(BERET, front=[(BERET_PIN, still)])),
    ("Straw Hat", hat(STRAW)),
    ("Bandana", hat(BANDANA, [(BANDANA_TAILS, ribbon(-8))])),
    ("Bucket Hat", hat(BUCKET)),
    ("Tall Hat", hat(TALL, front=[(TALL_FEATHER, quill)])),
    ("Knit Beanie", hat(BEANIE, front=[(POMPOM, still)], corner=[(-8, -3)])),
    ("Flower Crown", hat(FLOWERS, front=BLOOMS), "keep"),
    ("Feathered Cap", hat(FEATHERED, [(PLUME, ribbon(-3, 8.0))])),
    ("Mossbound Hood", hat(MOSSHOOD, [(SHROOMS, still)]), "tuck"),
    ("Geode Circlet", hat(GEODE, CRYSTALS), "keep"),
    ("Cinderforged Helm", hat(CINDER, [(CINDER_SPIKES, still)], [(CINDER_GOGGLES, still)])),
    ("Lantern-Cage Helm", hat(CAGE, [(CAGE_LAMP, still)], corner=[(-8, -3)])),
] + doll_hats2.HEADGEAR
