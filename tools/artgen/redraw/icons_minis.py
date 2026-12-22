"""What the mini-bosses leave behind (docs/MINIBOSSES.md, the reward column): twelve relics and sixteen pieces
of gear, each a piece of the one who carried it. The gear keys are the mini-bosses' own."""
from __future__ import annotations

from icon_kit import *  # noqa: F401,F403
from redraw.dusk_kit import PEWTER as LEAD
from redraw.icons_dusk import art
from redraw.icons_ranged import both

BRONZE = ramp("2c1c2c", "5a3832", "8e6038", "bf9048", "e6c470", "fff0b8")        # bell metal
IRON = ramp("1c1a30", "3a3c58", "5e6684", "8e9ab0", "c4d0d8", "f2f8f4")          # cold, blued
WAX = ramp("3c2036", "7c4a3c", "c08850", "e8c078", "f8e4ac", "fffbe0")
STRAW = ramp("35203a", "6e4a38", "a87c40", "d8b050", "f4dc84", "fff8c8")
SALT = ramp("3a3860", "7078a0", "a8b4cc", "d4dfe8", "f2f6f4", "ffffff")
SAFFRON = ramp("401c34", "843a2c", "c8662c", "f09c3c", "fccc68", "fff2b0")
MOURNING = ramp("201a32", "3c3254", "5c4e78", "80729c", "aca0c4", "dcd4ea")        # black that has been cried on
RUBBER = ramp("162830", "2c4a48", "4a7060", "749a74", "a8c48c", "e0ecb4")        # oiled cloth
SHARD = ramp("2a1a56", "4a3f9c", "6a78d8", "8cbcf4", "c4ecfc", "ffffff")

RELICS = {
    # Tollbar's: folded by one blow of the bar, and still good.
    "relic_bent_toll_penny": (key(n0=COPPER), """
.
.....3444
...3333331
..333333315
..3333333145
.333333331445
.3333333314445
.33330003144445
.33330003311114
.23330003333334
.23333333333333
..223333333334
..222333333333
...2223333332
.....122222
"""),
    # The Cracked Bell's tongue.
    "relic_cracked_clapper": (key(n0=BRONZE), """
.
......3444
.....33..44
.....23..34
......2334
.......34
.......34
.....223344
....23333#444
...233333#4445
...22333#44445
...22233##3444
...122233#33.
....122233#33
......2222
"""),
    # Wickweaver's: it spins tallow, and the end is always lit.
    "relic_wick_spinneret": (key(n0=WAX, a=EMBER), """
.
.....34444
...3333444445
..333333344445
..111112222334
..233333333444
..111112222334
...2333333344
...1111222233
....22333334
......2334....e
.......23....ef
.......2.....de
.......23...3dd
........233334
"""),
    # The Twice-Heard's: one tine is short, so it says everything again a little flat.
    "relic_second_tone": (key(n0=SHARD), """
.
..........345
..........345
..34......345
..344.....345
..344.....345
..234.....345
..234.....345
..2334...3445
..23344444445
...223334445
.....22344
......234
......234
......2344
"""),
    # The Snuffer's own.
    "relic_snuffers_cone": (key(n0=IRON, a=GOLD, g=EMBER), """
.
.........dde
........d3445
.......c23344
......c.23344
.....d..233445
....c..2233444
...d...2233444
..dd..22233444
.d..d222333444
.c.dbccccddddee
..c.bccccdddde
....200hiij0004
.....222233344
"""),
    # The Slagwife's, and the last of what she was pouring.
    "relic_slag_ladle": (key(n0=SOOT, a=EMBER, A=IRON), """
.
......cdddee
....ccdeeffede
...344444444445
...d33333444445
...e.3333344445
...d.2333334445
.....223333344
......22333334
.....CD222233
....CD
...CD
.CCD
.C.D
.BC
"""),
    # The Strongbox's: the wheel is the key.
    "relic_vault_key": (key(n0=IRON, a=GOLD), """
.
....334444
...33333444
..333####444
..23##dd##44
..23#cdde#44
..23##cd##34
...22####34
....223334
......34
..33..34..44
..3333344444
..23#334#444
..2.2.34.3.4
......23
"""),
    # The Weathercock's sickle feather, beaten out of sheet iron.
    "relic_cobs_tailfeather": (key(n0=IRON, a=RUST), """
.
.....3344444
...33333444444
..3333ddddd3444
..333d33333d344
.333d3334.33d44
.23d33344..3344
.22d3333.....34
.2d3334
..d2333
..d223
..2d23
...d
...cd
....cd
"""),
    # What The Held Breath was holding.
    "relic_held_breath": (key(n0=SAND, a=WOOD, A=CRIMSON), """
.
.......cdee
.......bcde
......33444
......CCDDD
.....2334444
...3333BB4444
..33333B3344444
..3333BB3344444
.23333B33333444
.23333BB3333344
.223333B3333344
..222333BB33334
...22223B3333
.....2222333
"""),
    # The Figurehead hung by it for forty years.
    "relic_prow_nail": (key(n0=RUST, a=SALT), """
.
.........334
........33344
.........33444
.........334445
........3343344
.......334..33
......334
.....d34
....dee4
....cde
...23
..23
.23
.2
"""),
    # The Upstairs Neighbour's opinion of you.
    "relic_broom_end": (key(n0=STRAW, a=WOOD, A=CRIMSON), """
.
.......d.e
......cde
......cde
......cde
.....CCDDE
....2334344
....BCCDDDE
...233434344
...2334343445
..22334334444
..2333.343.344
.223.33.434.34
.22..23.34..34
.2...2...3...4
"""),
    # Deadweight's. It has nothing to add.
    "relic_dead_weight": (key(n0=LEAD), """
.
.....34444
....33...44
....23...34
....233.344
....33344444
...3333444444
..333333444444
..3#3#3444#4#4
.333#333344#444
.33#3#3334#4#44
.23333333333444
.22333333333344
.12222222222333
"""),
}

GEAR = {
    # A root that never learnt to grow straight.
    "gear_mini_tangle": (key(n0=WOOD, a=MOSS), """
.
.......3444
......3...44.de
.....34.344.4e
.....3.34.434
.....33.4434
......3344.34
.....34344.34
....34..3444
...34....33
..334
...34
..34
.234
.23
"""),
    # Bib, braces, and boots that have been in it before.
    "gear_mini_siphon": (key(n0=RUBBER, a=GOLD, A=LEATHER), """
.
...CCD..DDE
...C.CDDD.E
...C.....D
...cd3344de
...3333cd44
...3333bc44
...333333444
..2333333444
..2333.33444
..2333..3444
..CCDD..CDDD
..CCDD..CDDE
..BCCDD.CCDDE
..BBCCC.BCCDD
"""),
    # It hears you reading this.
    "gear_mini_eavesdrop": (key(n0=HIDE, a=ROSE), """
.
.3............
.33...344...44
.3d3.33444.4e4
.3cd33334444de4
.3ccd3331444de4
.2bcd3100144dd4
..2bd31000144d4
...233000014.4
....330000144
....330000144
...33300001444
..233330013444
..2333333344444
..22.233.33.44
"""),
    # Cut from the only one of the seven that was there.
    "gear_mini_sevenfold": (key(n0=ICE, a=ROSE, A=LEATHER), """
.
............55
..........4455
........34455d
.......334455d
......23344edd
......2334eed
.....22344edc
.....2234edc
..D..223eddc
..CD.23edc
...CD23dc
...BCD2.
..CD.CDD
.CD....C
"""),
    # Cold stone outside.
    "gear_mini_clutchstone": (key(n0=STONE, a=VIOLET, g=GOLD), """
.
....33...344
..333333444444
.33333ddee44444
.3333cdeeed3444
.2333cdkked3444
.23.3dkllked.44
.22.3dkllkee.44
.22.3cdkked4.34
....33cdeed44
...3333cde3444
...2333cdd3444
...22333cd3344
...2233.dd3344
....22...3334
"""),
    # Folds up small, breathes out slowly.
    "gear_mini_wheeze": (key(n0=LEATHER, a=GOLD, A=SAND), """
.
......cdde
....33cdde44
...3333#34444
...ABBB#CCCC
..33333#344444
.c23333#34444d
...ABBB#CCCC
..23333#344444
.c23333##34444d
..ABBB###CCCC
.23333#0#344444
.c2333#0##3444d
.2.23#.0.#34.4
.2..2.....3..4
"""),
    # Holy orders, and very light ones.
    "gear_mini_kiteabbot": (key(n0=SAFFRON, a=CRIMSON, A=PAPER), """
.
.......DE
......DcdE
.....D3cd4E
....D33cd44E
...CccccddddE
....Caabc33E
....Caabc33E
.....Cabc3D
.....Cabc3D
......CbcD
......CbD
...d...C
..cdC.C
.cd..C
"""),
    # It fits.
    "gear_mini_saintnobody": (key(n0=GOLD), """
.
.......45
..3...3444..4
...3334444444
...33......44
..33........44
..33........44
.34.........445
.23.........344
..23........34
..23........34
...233....344
..2.23...34.4
......3...3
"""),
    # Salt, all the way down.
    "gear_mini_saltwidow": (key(n0=MOURNING, a=SALT), """
.
....d..e..f
....dd.e.ef
.....ddeef
....3333444
...333ddd444
..233d###e344
..23d#####e44
..23d#####e44
..23d#####e44
.223d#####e344
.2233d###e3344
.22333d#e33344
.223333.3333444
.cdcddcdedeefe
"""),
    # Shut at low water, and at anything else it does not like.
    "gear_mini_sluicejaw": (key(n0=TEAL, a=GOLD, g=CRIMSON), """
.
...344..344
..33344334444
.3323234434444
.2332333443434
.22333333444434
...cdddddddee
...3333344444
...33g33443k4
...3gg3hj4jk4
...22ghhjjj44
...2233hj3344
...2233334444
...ccdddddddee
....2233.3344
"""),
    # One step at a time.
    "gear_mini_divernought": (key(n0=LEAD, a=GOLD), """
.
.
.
.cdde...cdde
.2344...2344
.2334...2344
.cddd...cdde
.2334...2344
.23344..23344
.233344.233344
.222333.222334
.bccccd.bccccd
.111122.111122
"""),
    # Up is only a matter of putting one on top of another.
    "gear_mini_stairwright": (key(n0=IRON, a=WOOD, g=STONE), """
.
.44
.3344
..33444
..2333445
...233344l
....2233jkl
.....22ijjkl
......diijjkkl
.....cdhiijjkk
....cd..hiijj
...cd....hij
..cd......h
.cd
.c
"""),
    # The middle is the part to hold.
    "gear_mini_linewalker": (key(n0=PAPER, a=RED), """
.
............cd
...........4cd
..........344
.........dd4
........cdd
.......34d
......344.44
.....ddd44d
....cdd..d
...34d
..344
.cd4
.cd
"""),
}

LOOKS = {
    # Both jaws of the crane, and a cable to let go of.
    "gear_mini_gantry": (key(n0=IRON, a=GOLD, A=RUST), """
.
....dddee
...cddddee4
..cdd....344
..cdd......
..ccdd...3
..Dccddd34
...D.ccd3
....D.33
.....de
....#e
...de
..#e
.de
.3
.
"""),
}



def chimes():
    """The Ninth Chime: three tubes along the staff, each longer than the last, a red binding across them."""
    out = []
    for y in range(16):
        row = ""
        for x in range(16):
            across, along = x + y, x - y
            tube = next((k for k, first in enumerate((9, 13, 17)) if first <= across < first + 4), None)
            ch = "."
            if tube is not None and -5 <= along <= (3, 7, 9)[tube]:
                ch = "b" if along in (-1, 0) else "#353"[across - (9, 13, 17)[tube]]
                if ch == "#" and tube == 0:
                    ch = "."
            elif across in (14, 15, 16) and along < -5 and 0 < x and y < 15:
                ch = "ghi"[across - 14]
            row += ch
        out.append(row)
    return "\n".join(out)


def shovel():
    """The Foreman's Shovel: a square pan with a rim on three sides, its lip still hot, and a D grip."""
    out = []
    for y in range(16):
        row = ""
        for x in range(16):
            across, along = x + y - 15, x - y
            ch = "."
            if abs(across) <= 5 and -3 <= along <= 8 and abs(across) - along <= 6:
                ch = "2" if across < 2 else "1"
                if along >= 7:
                    ch = "f" if across > 1 else "e"
                elif along >= 5:
                    ch = "d"
                elif across <= -4:
                    ch = "4"
                elif across >= 4:
                    ch = "5"
                elif along <= -2 or abs(across) - along >= 5:
                    ch = "3"
            elif across in (-1, 0) and -11 <= along < -3:
                ch = "CD"[across + 1]
            row += ch
        out.append(row)
    for x, y, c in ((1, 11, "C"), (2, 11, "D"), (1, 12, "C"), (3, 12, "D"), (1, 13, "B"), (4, 13, "D"), (2, 14, "C"), (3, 14, "C"), (4, 14, "D"), (2, 13, "."), (2, 12, "."), (3, 13, ".")):
        out[y] = out[y][:x] + c + out[y][x + 1:]
    return "\n".join(out)


ICONS = table(item, {k: (c, art(a)) for part in (RELICS, GEAR) for k, (c, a) in part.items()}
              | {k: (c, both(a)) for k, (c, a) in LOOKS.items()}
              # It sounds only what comes last.
              | {"gear_mini_cantor": (key(n0=BRONZE, a=CRIMSON, g=WOOD[2:]), chimes()),
                 # Square, so it takes a square amount.
                 "gear_mini_grist": (key(n0=IRON, a=EMBER, A=WOOD), shovel())})
