"""The Eaves (act 7): enemy materials, heartwood, beeswort, button, fish, meals, tonic, bomb, the Daybright gear
and its looks, six relics, and what its mini-bosses leave. The act's own materials are the kit's (eaves_kit.py): walnut, linen,
hyacinth thread, bone buttons, tin, and the butter yellow of a morning that comes through a crack."""
from __future__ import annotations

from icon_kit import *  # noqa: F401,F403
from redraw.eaves_kit import BONE as IVORY, DAY as MORN, DUST, LINEN, TICK, TIN, WALNUT
from redraw.eaves_nodes import DRY, HEART
from redraw.icons_dusk import art
from redraw.icons_ranged import both

WOOD = ramp("2a1a30", "553a48", "80585a", "a87a6c", "cda388", "ecd0b0")          # walnut, waxed: lighter than the beams
SUN = ramp("5a4858", "a07a58", "d8b068", "f6d884", "fdeeb0", "fffbe2")           # daylight, for small shapes
CRUMB = ramp("3c2434", "70463e", "a87650", "d4a86c", "f0d49a", "fdf2cc")         # toast and pastry
TARNISH = ramp("2e1a30", "5c3f40", "8c6a4c", "b8966a", "dec692", "f8ecc4")       # old brass
PLUM = ramp("241228", "48223e", "743656", "9c5470", "c88496", "ecbcc0")          # the pincushion's velvet
IRONWORK = ramp("1e1e30", "3c4058", "626a84", "8e98ac", "bcc6d0", "eef2f2")

MATERIALS = {
    # Wound up small. It is all one thread, and most of it is yours.
    "mat_dust_skein": (key(n0=DUST), """
.
......344
....33444.45
..3323344445
.33233434444.
..32334334445
.332334433444
.332333443344
..32333344334
.333223334434
...3322333344
....233322333.4
......2333...34
............344
..........333
"""),
    # Off its pole, and dark inside, however you hold it.
    "mat_dousers_cone": (key(n0=TIN, a=IRONWORK), """
.
..........344
........33114
......3331114
....333341114
..33333411114
.333334411114
.3333444111144
.233344411114
..23344441114
....233441114
......2334114
........22344
..........224
"""),
    # Torn off the end that dragged.
    "mat_linen_hem": (key(n0=LINEN, a=TICK, A=TIN), """
.
....4.44.4
..344444445
..3444344455
..34433444455
..33443344445
..334443444445
..333443344444
..ddddddddddee
..3334443344444
...3344443444
...ddddddddddee
...CD.CDE..DE
...BC.BCD..CD
...BC......CD
"""),
    # Came back on its own.
    "mat_castor_wheel": (key(n0=TIN, a=WOOD, A=TARNISH), """
.
..33333344444
..22233333444
......2334
....2233444
...223333444
..22##dde#44
..2#ccddde#4
..2#cc44dd#4
..2bcc34ddd4
...bcc23ddd
...#bcccdd
....bbccdd
.....bbcc
"""),
    # It meant them for you.
    "mat_bent_pins": (key(n0=TIN, a=TICK, A=IVORY, M=PLUM), """
.
.ddd......EEF
.cddd....DEEE
.ccdd4...4DEE
....44..44
.....4444.PPQ
......44..PPP
.....4445.OPP
....44..444
...44...44
...4...44.4
..44..44...4
..4...4....45
.44..44.....4
.4...4
"""),
    # Two tons at the end of an arm. This is the small one.
    "mat_jacks_hammer": (key(n0=IRONWORK, a=TIN, A=WOOD), """
.
.....2344
...22d3345
..2223d3445
.22223dd3445
.222233d3344
..222233d344
...22223344
....C22234
....CD.22
...CD
...CD
..CD
..CD
.CD
"""),
    # Off the drawer that was never opened when there were guests.
    "mat_tallboy_handle": (key(n0=TARNISH), """
.
.
..34........45
.33344333444445
.33443333344345
.22333333333334
..23.223333.33
...3........4
..33........44
..33........44
..233......344
...2333333344
....22333334
"""),
    # One of the hundred. It will not say which door.
    "mat_caretakers_key": (key(n0=IVORY, a=TICK), """
.
.........344
.......33.445
.......3....45
.......33..344
......dd333344
.....ddd3344
....d.3344
...dd3344
...33344
..3334
.33333
..3.334
.....33
"""),
}

GATHERED = {
    # The part of the tree that was still warm.
    "ore_heartwood": (key(n0=HEART, a=WOOD), """
.
......4..5
...3.34.45..5
.c.3334445.45
.cd3334445445d
.cd333444544dd
.cd333444544dd
.cd333434544dd
.bd333434544dd
.bd333434544dd
.bd333434544dd
.bd333344544dd
.bcd33344544cd
.bbcd3334444cd
..bbcccccddd
"""),
    # Leave it alone and it hums. So does everything, up there.
    "herb_beeswort": (key(n0=SUN, a=DRY, m=SOOT), """
.
.......344
......23344
......nnnoo
......23344
.233..nnnoo
.2233..233
.nnoo..cd..34
.2233..cd.2344
.nno...cd.nnoo
..cd...cd.2344
...cd..cd..no
....cddcdd.cd
..ccdddcddcd
.....ccccdd
"""),
    # Good bone, four holes, one thread that is still trying.
    "mat_bone_button": (key(n0=IVORY, a=TICK), """
.
.....3444
...33444444
..3344444445
..3433333344
.3343d33d3444
.33433dd33444.
.33433dd33444d
.3343d33d344dd
..34333333d4d
..33444444dd
...3333333.d
.....333...dd
............dd
.............d
"""),
    # It has lived on what fell between the boards.
    "fish_rafter_bream": (key(n0=WOOD, a=SUN, m=TICK), """
.
......pq
.....ppqq
....33444
...3334444
.4.3d333444
.443dd334#45
..433d3344445
..433dd3344m
..433d3334444
.443dd333344
.4.33d33334
....333333
.....2pp
......pq
"""),
    # Mostly fin. It swims through what it is made of.
    "fish_dustfin": (key(n0=DUST, a=SUN, m=TICK), """
.
..3444
...33444.4
....3344444
.....33444
.4....33444
.44.33334444
.444333344e44
..433333344444
.44433333444
.44.23333344
.4.334422
..33444
.33444
..344
"""),
    # Rubbed with beeswort till the light went in and stayed.
    "bar_heartwood": (key(n0=HEART, a=TICK, g=WOOD), """
.
.........445
.......4445ij
.....34455ijj
...344455cdhj
..34455544cdj
.3445554433cd
.33dc55433hh
.333dd433hh
.2333cd3hh
.h333d3hh
.hh33hh
..hhgh
...hg
"""),
}

PROVISIONS = {
    # Tied with the good string. Mind the head.
    "meal_bream_paper": (key(n0=PAPER, a=WOOD, g=TICK), """
.
...........dd
..........dde
.........cdee
....3344bcdd
...334445cd
..33443jj4
..344jj445
.33jj44455
.3j44j4445
.3343j345
.dd33j34
.ddd33
.cd3d
..d
"""),
    # It stood up in the rack all by itself.
    "meal_dustfin_toast": (key(n0=CRUMB, a=DUST, g=SUN), """
.
...33333344
..3334444444
.333444444444
.334444444d.dd
.3344.cddddde
..34ccccdddd#d
..344cddddddde
..34dcccdddddd
..33d44cdddd4
..334444d.d44
..334444444444
..33444h444444
..333444444444
...2222222233
"""),
    # Nobody has ever been late for it.
    "feast_long_breakfast": (key(n0=LINEN, a=TICK, g=SUN, m=IVORY), """
.
.......jk
.....34d44
....34d4d45
.r.334d4d445.
.qr34d44d4d5qr
..q34d44d4d5.q
..qrd444d4d5.q
...qd444d4d5qr
...ddddddddde
....opqqqqqr
....oppqqqqr
.....oopppq
....ijjjjjjk
...ihhiiijjjk
"""),
    # One spoon in the morning, and you creak less.
    "tonic_beeswax": (key(n0=SUN, a=TICK, A=WOOD), """
.
......DDE
......CDD
.....2334
....233445
....222334
...23333445
...22223334
..2333333445
..22222233334
..2ddccdd3344
..2222223333
...233333344
....22222333
"""),
    # Somebody very patient made this very angry.
    "bomb_pin": (key(n0=PLUM, a=IVORY, g=SUN, A=TIN, M=TICK), """
.
...........kk
..ee..PP..C.
..eD..DD.CC
....D3D33..PP
.PP.334444DPP
.PDD3344444
...33344444Dee
...33344444Dee
.ee23334444
.eDD2333344.
....223333D
...PDD22D.DPP
...PP.DD..DPP
......ee
"""),
}

GEAR = {
    # For bread, it says on the box. It doesn't say whose.
    "gear_daybright_shortblade": (key(n0=SUN, a=WOOD, g=TICK, m=IVORY), """
.
..........445
.........44445
........344445
.......344445
......344445
.....344445
.....34445
..p..3445
..qp.345
...pq35
...dcqp
..dii.qr
.cdj...q
.cc
"""),
    # A crack of morning between two boards.
    "gear_daybright_longblade": (key(n0=SUN, a=WOOD, g=TICK, m=IVORY), """
.
............de
...........d5e
..........d5de
.........d5dc
........d5dc
.......d5dc
......d5dc
..i..d5dc
..jid4dc
...ijdc
...cji
..cd.ji
.qr...j
.pq
"""),
    # The end of a beam. The rest of the house is behind it.
    "gear_daybright_maul": (key(n0=WOOD, a=SUN, g=TICK, m=TIN), """
.
.....3344
....344445
...34bbbb445
...34bddb4pq5
..334bddb44pq5
..qq4bbbb44455
..pqq444445544
....qq344444
....cdqq33
...cdd.qq
...cd
..cd
.hi
.hi
"""),
    # A curtain pole. Somebody drew the curtain.
    "gear_daybright_pike": (key(n0=SUN, a=WOOD, g=TICK, m=IVORY), """
.
............45
..........3445
.........33445
.........3345
.......qr345
.......pqr3
......dcpq
.....dc..jj
....dc..iij
...dc...ii.
..dc...ii
.dc
.cc
"""),
    # An awl. It has been through worse than you.
    "gear_daybright_dagger": (key(n0=SUN, a=WOOD, g=TICK, m=IVORY), """
.
............5
...........45
..........345
.........345
........345
.......345
.....qr45
....jiqr
...ddji
..ddddj
.qpddd
.pqpd
.opp
"""),
    # Half a sunrise, on a stick.
    "gear_daybright_hatchet": (key(n0=SUN, a=WOOD, g=TICK, m=IVORY), """
.
......44.4455
.....d.444445
....cd34444455
...4cd3444445
...44cd344455
...333cd34445
....333cd344
...33.33cd.4
.......dccd
......ij...
.....dci
....dc
..qdc
..pq
"""),
    # The window at the end of the landing, cut out and taken along.
    "gear_daybright_staff": (key(n0=SUN, a=WOOD, g=TICK), """
.
.......cdde
.....cd4455d
.....c44d55d
....dc44d555d
....ddddddddd
....dc34d445d
.....c34d44c
.....cc34cd
.....jicdc
....dcji
...dc
..dc
.jc
.ii
"""),
    # Blind slats. It cuts in stripes.
    "gear_daybright_scythe": (key(n0=SUN, a=WOOD, g=TICK, m=IVORY), """
.
..444555
.dd3445555
.cdd..34455
..cd....3455
..cdd44..345
...cd3445.345
...cdd..45.45
....cdii.45.5
....hiid..4.
.....cdd..4
......cd
......cdd
.......cd
.......qq
"""),
    # A cap you could keep a loaf warm in.
    "gear_daybright_hood": (key(n0=LINEN, a=TICK, g=SUN), """
.
.....4445455
...3444544555
..33445444555
..334454444455
.3334454444455
.3334445444445
..333444544445
.dcddddddeeeed
.d4544545545455
.d.44.44.44.44
.cd
.d.d
"""),
    # Sleeves up.
    "gear_daybright_coat": (key(n0=LINEN, a=TICK, m=IVORY, A=WOOD), """
.
.....45.45
...dd445ddee
..ddcd444dcdee
.cddcd444dcdde
.cddcc444dcdde
.45.cc444dc.45
.44.CDDDDDE.44
....444444c
...c4444444d
...c4433344d
..cc443444cdd
..cc4444444dd
..cdc444444dde
"""),
    # The knees go first, so they have knees of their own.
    "gear_daybright_leggings": (key(n0=TICK, a=WOOD, m=LINEN), """
.
...qqqqrrr
...33344444
...333444444
...3333.3444
..33333.33444
..cccd...cddd
..cccd...cddd
...ppq...qqq
...222...333
...ppq...qqq
...222...333
..2233...3344
..22333..33444
"""),
    # A broom, a beater and a pan. Between them, a cloak's worth of warning.
    "gear_daybright_cloak": (key(n0=WOOD, a=SUN, g=TIN, m=TICK), """
.
...445......34
..4.4.5.....34
.4.444.5...34
.44.4.45..34
.4.444.4.34
..4.4.4j34k
...444jj34kk
....34ijpqjk
....34iccdjk
.....3ccdde
.....ccdddde
.....bcdcde.
....bcdcdde
.....b.c.d
"""),
}

# The ranged and magic pieces, each the same object as its look in doll_eaves.py; the bow is half drawn, mirrored along the aim.
LOOKS = {
    "gear_daybright_bow": (key(n0=WOOD, a=SUN, A=TICK, g=IVORY), """
.
.jj.44455
.kj3dd4455
..e3333dd445
...e..333d4C
....e...33C
.....e
......e
.......e
.
.
...3
..23
.33
.3
.
"""),
    "gear_daybright_arbalest": (key(n0=WOOD, a=SUN, A=TICK, g=TIN), """
.
.3444......jj
.3344444....ij
..e..34444.jj
..e....344jj
...e.....3j
...e....3d44
....e..3d.344
.....e3d..344
.....3ee...44
....33..ee.33
...DD.....e.34
..CD.......333
.33.........3
.33
"""),
    "gear_daybright_sling": (key(n0=LINEN, a=SUN, g=TICK, m=IVORY), """
.
.......344
......3jdd4
.....3jdeed4
.....4ddeeed
.....3ddeed4
....3.3jdd44
....3.3.444
...3..3
...3.3
..3.3
..33
.pq
.op
"""),
    "gear_daybright_wisplamp": (key(n0=WOOD, a=SUN, g=TICK), """
.
.......34
......3445
.....334445
....33344455
...3333444455
....de4def4
....de4dee4
....3344444
....cd4def4
....cd4dee4
....3333444
...hi
..hj
.33
"""),
    "gear_daybright_spindle": (key(n0=WOOD, a=SUN, g=TICK, m=IVORY), """
.
............qr
...........qr
.......34.qr
......3444r.ee
.....33.jj4..e
.....3ijjjk4.e
......iijjj44
......hiijj34
....33.hii33
....3333h33
......3333
....33.33
...33
..33
"""),
    "gear_daybright_censer": (key(n0=WOOD, a=SUN, g=IVORY, A=TIN), """
.
..........DD
.........DD
........DD
.......DD
......hii
....33344
...3334444
..333344444
..3cc3dd3dd
..3cc3dd3dd
..3cc3dd3dd
...33333444
....222333
......hh
"""),
}

RELICS = {
    # It burns a little longer for you than it does for anyone.
    "relic_wake_taper": (key(n0=IVORY, a=SUN, A=TIN), """
.
.......d
.......de
......cee
......cef
.......d
......344
......344
......344
......3344
......344
...DE33444DE
..C..CDDDE.E
..CCCDDDDDDE
....CCCDDD
"""),
    # It has had every shelf in the house on it once.
    "relic_dust_cloth": (key(n0=LINEN, a=TICK), """
.
........44
....34.344.45
...3344344445
..3d33443445
.33dd33444455
..33dd3344dd5
...33ddddddd44
..3333ddd33445
.3344333d33344
..444433dd3344
..34.4333dd44
.....34433d4
.....44.334
.........4
"""),
    # Everything it was ever stuck with, it kept.
    "relic_pin_cushion": (key(n0=PLUM, a=IVORY, A=TICK, M=TIN), """
.
...e....E..
...P..E.P.ee
...P..P.P.P
...3343P344
..3344434444
.33344433444
.33344433444
.23344433444
.23334433344
.22333433344
..2233433334
...22233333
...DD.222.DE
..DDDDDDDDDE
"""),
    # On the hour, and on you.
    "relic_bellmans_beat": (key(n0=TARNISH, a=IRONWORK, A=WOOD), """
.
.........cdd
........bcdde
.....34..bcdd
.....34...D
....3445..D
...334445.D
..33344445D
..33344445D
..333444455
..3333444455
.333334444455
.222222333334
....CDD
....CCD
"""),
    # Leave it on. That is the whole of the instructions.
    "relic_landing_light": (key(n0=LINEN, a=SUN, A=WOOD, M=TICK), """
.
......455
.....44555
....4445555
...34445555
...344445555
..3344444555
..PPPPPQQQQQ
.ddeddeffeee
.....CDD
......CD..d
......CD..d
.....CCDD.P
....CCCDDD
....CCDDDE
"""),
    # There is somebody in it. There are a lot of somebodies in it.
    "relic_night_light": (key(n0=SUN, a=TIN, m=WOOD, g=TICK), """
.
......cde
.....c...e
....bccdddd
...bbccdddde
....33444455
...334455544
...33445p544
...334nppo44
...3nnnoopo4
...3n3noo4o4
...nnnnooooo
...bccccdddd
..bbccccdddde
...m......n
"""),
    # Old Bellpull's: pull it, and somebody comes.
    "relic_frayed_tassel": (key(n0=PLUM, a=TARNISH, g=LINEN), """
.
.......jj
......j..k
......j..k
.......jj
......cdde
.....ccddee
.....bccdde
......3344
.....33344
....3.34.44
....3334344
...33.34.344
...3.334344.4
..33.3..34..4
"""),
    # The Lodger's. It was on its way back.
    "relic_borrowed_teaspoon": (key(n0=IRONWORK, a=TICK), """
.
.........3444
.......3322445
.......3222345
......33222345
......3322344
......333344
......33344
......344
.....34
....34
...34
.dd34
.344d
.334
"""),
}

MINI = {
    # The Good Chair's: a crocheted square, kept clean at everybody's expense.
    "gear_mini_wingchair": (key(n0=LINEN, a=PLUM), """
.
.....45445
....4544545
...445444544
...444a44a44
..45a4a4a4a44
..444a44a444
..4a44a44a4a4
.444a44a4a444
.4a4a4a44a4a4
.44a444a444a45
.4444444444444
.4.44.44.44.44
..4..4..4..4
"""),
    # The Tallboy's: the coat that was being kept for something.
    "gear_mini_tallboy": (key(n0=TICK, a=LINEN, g=SUN, A=TARNISH), """
.
....34de.44
..3343dde344
.333443de34444
.3333443d34444
.33.3334334j44
.33.3334D34.44
.33.3333434.44
.cd.3334D34.de
....3333434
...33333.344
...3333..344
...333....344
..333.....344
"""),
    # Half-Past's: the other one is still in use.
    "gear_mini_halfpast": (key(n0=IRONWORK, a=TARNISH), """
.
.............5
...........445
..........4445
..........445
.....33..345
....3.3444
....33.44
....3344.44
...33.33..4
..44...3.44
..44....33
.334
.33
"""),
}

ICONS = table(item, {k: (c, art(a)) for part in (MATERIALS, GATHERED, PROVISIONS, GEAR, RELICS, MINI) for k, (c, a) in part.items()}
              | {k: (c, both(a) if k == "gear_daybright_bow" else art(a)) for k, (c, a) in LOOKS.items()})
