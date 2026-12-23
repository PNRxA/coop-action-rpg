"""The Plumbless (act 6): enemy materials, ore, herb, fish, pewter, bar, meals, tonic, bomb, the Starhung gear
and looks and six relics. The act's own materials: lead and pewter, night slate, silver-lilac steel, oxblood
thread, and the primrose white of a star that hangs from it."""
from __future__ import annotations

from icon_kit import *  # noqa: F401,F403
from redraw.dusk_kit import EDGE as SILVER, PEWTER as LEAD, STAR as PRIM
from redraw.icons_ranged import both

PEWTER = ramp("2a2844", "5c5a72", "8c8a9c", "bab8c2", "e2e0e0", "fffdf4")        # polished: paler than lead, a little warm
NIGHT = ramp("14122e", "272a58", "3e4884", "6270b0", "98a6d8", "d0daf4")         # night slate and its cloth
DUSK = ramp("2a1442", "56296c", "8a4894", "c07cba", "e8b6d8", "fde8f0")          # orchid
OX = ramp("2c0f24", "5a1a2e", "8e2a3c", "b84a4a", "de7e6c", "f6c0a4")            # oxblood thread and wax
CRUST = ramp("3c1e30", "744038", "b07444", "dca862", "f6d898", "fff4d0")         # baked


def art(text):
    """Rows may stop at their last pixel, and the last rows may be left out."""
    lines = text.strip("\n").split("\n")
    return "\n".join(r.ljust(16, ".") for r in lines + ["."] * (16 - len(lines)))


MATERIALS = {
    # What is left of a Thudkin's point after its last landing: a slug, mushroomed.
    "mat_thud_lead": (key(n0=LEAD), """
.
...3444
...4..5
...3444
.2233333444
.3333333344
.2222222233
.33331133444
.33333311344
..33113333445
..22333113344
...2223333344
.....222333344
.......2223333
..........222
"""),
    # The end of a wing: three stiff vanes, a point of light on each.
    "mat_glint_pinion": (key(n0=SILVER, a=PRIM, A=NIGHT), """
.
............cd
...........cfe
.........34dec
........23445
......4.23445
......344344
...4..23434.5
...34423344445
...2333434455
....234344
..44233444445
...334334455
..CD23.23
.CDC
"""),
    # A torn piece of nobody, with the far side showing through it.
    "mat_lacuna_scrap": (key(n0=DUSK, a=PRIM, A=NIGHT), """
.
.44
.3444....5
..3AA4444445
..3AAAA44AA45
.33AAAAeAAAA45
.3AAAAAAAAAAA45
.3AAeAAAAAAAA45
..3AAAAAAAAA45
..3AAAAAdAAA4
.33AdAAAAAA45
.3AAAAAAA4445
..33A3AA45
....3.345
.......34
"""),
    # A corner knocked off the wedge a Lintelhob carries.
    "mat_keystone_chip": (key(n0=NIGHT, a=SILVER), """
.
.ccdddddddeeee
.bccccccddddde
.2233333333444
..223333333344
..223311133344
..22333333344
...2233333334
...223333314
...22233331
....2233314
....223331
....22333
.....2222
"""),
    # Lodestone, with the filings standing up at both poles.
    "mat_lode_heart": (key(n0=NIGHT, a=LEAD, g=OX), """
.
........e..e.e
.......d.d.dee
.......dd.dde.
.....334dddeee
....33344dd...
...33344444dee
...3ijj4444d
..33hij34344..
..2333333344
.bb23333344
...bb22333
.bbbcc222
..b.bb.b
.b..b..b
"""),
    # A coil with the end of it still waxed to somebody.
    "mat_oxblood_line": (key(n0=OX, a=PRIM), """
.
....334445
..333344445
..32.....445
.332......44
.32........44
.32........34
.323......334
.3323....3344
..33333334443
...2333344.33
......22...33
.........33344
.........3bd44
.........2333
"""),
    # A true weight: knob, neck, and the star that says so.
    "mat_assay_weight": (key(n0=PEWTER, a=PRIM, g=NIGHT), """
.
......3445
.....233445
.....223344
......2334
......1234
....23334445
...2333344445
...2233h34444
...223hhh3344
...22hhehh344
...223hhh3344
...2233h33344
...2222333344
....22223333
"""),
    # It went on looking for a while.
    "mat_counterpoise_eye": (key(n0=LEAD, a=PRIM, g=NIGHT), """
.
.44........44
.34.33344..34
..333344444
..33gggggg44
.33ggghdggg44
.33gghcehgg44
.33ghdeffdh44
.22ghcdfedh34
.23gghcehgg34
.23ggghdggg34
..22gggggg33
..222222333.
.23...222..34
.22........33
"""),
}

GATHERED = {
    # Night rock, and the stars that were in it.
    "ore_starlead": (key(n0=NIGHT, a=PRIM, g=LEAD), """
.
.......44
.....3344d
....333.dfd4
...33334.d444
...33d33333444
..33dfd3344444
..333d3333344
.233333222333.
.2233322d23344
.223332dfd2334
.1222333d33334
..112222333344
...1112222333
"""),
    # It grows the wrong way up, or everything else does.
    "herb_duskbell": (key(n0=DUSK, a=PRIM, A=NIGHT), """
.
.3........4..4
.33.4d4..344445
..333d44..33d44
..2333344.3dd4
..2233344.2334
...22334...D
....222....D
.....C.D..CD
.....CD.D.C
.CD...CDDDC
.CCDD..CDC.DD
..BCCD.CDDDD
....BCCCDC
......CC
"""),
    # A slotted weight, off its hook.
    "mat_pewter": (key(n0=PEWTER), """
.
...2333.3444
..33333.344445
.333344.344445
.33344..334444
.3334....33444
.3333....33344
.33333..333344
.3333333333344
.23322222333344
.22333333333334
..222222222333
...222222333
.....22222
"""),
    # Nothing to see but the spine.
    "fish_glass_loach": (key(n0=GLASS, a=DUSK), """
.
.
.........444
.......3444444
......34444#44b
.....34444444bb
....334d44333.b
....34d443..bb
.4..34d443
.44.34d43
.3443d443
..3444433
.34333333
.44..22
.4
"""),
    # An angler with an empty hook. It does not want to talk about it.
    "fish_lanternless": (key(n0=DUSK, a=PRIM, A=LEAD), """
.
........DDD
.......D...D
.......D...EE
......DD....D
......34444
.4..3344444444
.34.334444e#444
.343334444e4444
..3333344444444
.333333334d.d.d
.3423333333111
.34.2233331.d.d
.2...2233333444
......23.2333
"""),
    # Cast on end, so it remembers which way is down.
    "bar_starlead": (key(n0=LEAD, a=PRIM), """
.
......44455
.....3444555
.....33334555
.44452333d444
.444552ddfdd4
.3333422dfd44
.33d34223d344
.3dfd42233344
.33d342233344
.333332233344
.233332233334
.233332223333
..22223.22222
"""),
}

PROVISIONS = {
    # Clear enough to see who it is.
    "meal_loach_broth": (key(n0=NIGHT, a=GLASS, m=DUSK), """
.
.....ddd
....dnne..dd
....dn...dnne
.....dn..dn.e
.4deeedeedneee4
.44ddddddddde44
.3444444444444
..2222333333444
..222222233344
...2222223333
.....22333
......2233
.....333344
....22233334
"""),
    # It looks up, since that is where it thinks you are.
    "meal_lanternless_pie": (key(n0=CRUST, a=DUSK, g=PRIM), """
.
..........dd
.dd......cdee
.cdd....cde#e
..cdd...ccdee
...ccd..bccd
....cc34bcc44
...33334444444
..333244424444
.33334442444244
.32333333444444
.b22b22b22b33bb
..3333333334444
..2222223333333
...22222222333
"""),
    # Nothing on it slides.
    "feast_level_table": (key(n0=NIGHT, a=CRUST, g=PRIM, m=OX, A=LEAD), """
.
.......j
......jkj
...dd..j....p
..dedd.C..ppq
.cddeed.D.opqp
.bccddd.D.oopp
.44444444444445
.33333333333344
..2.....34...2
..2....2334..2
......223334
......222333
.....22223333
.....22222233
"""),
    # A bottle that can only be hung up. The dose is the part that reaches the point.
    "tonic_plumbline": (key(n0=GLASS, a=DUSK, A=OX, g=PRIM), """
.
.....CDDE
......CD
..DD.3344.DD
.D...2345...E
.D..333445..E
..D33kkkkk4D
...3ccddkkk4
..3ccccdddkk4
..3bbcccdddd4
..2bbbcccddd4
...2bbbccdd4
....2bbccd4
......2bd4
.......23
"""),
    # Falls the way everything else ought to.
    "bomb_lead": (key(n0=LEAD, A=OX, g=PRIM), """
.
..........k.k
....CD.....l
...C..D..Dk.k
...C...DD
....33344
...3111444
..33444444
..3344444455
.23333444445
.2D3333444D4
.2DDDDDDDDD4
.2CDCDDDCDD4
.22222333334
..222233333
"""),
}

GEAR = {
    # Short, broad, and lighter than the weight on its pommel.
    "gear_starhung_shortblade": (key(n0=SILVER, a=NIGHT, g=PRIM, A=OX, M=LEAD), """
.
...........4445
..........44c45
.........44c345
.......44c345
......44c345
..cd.44c345
..ccd4k345
...ccjlk5
....ckcdd
...DC.ccdd
..DC....cc
.CC
.OPQ
.NOP
"""),
    # The guard is a beam with a star at each end, and level when you are.
    "gear_starhung_longblade": (key(n0=SILVER, a=NIGHT, g=PRIM, A=OX), """
.
.............45
............345
..........345
.........345
..k.....345
.klk...345
..kcd.345
....cd35
.....cd
....DCcd..k
...DC..cdklk
..DC......k
.dd
.cd
"""),
    # A plumb bob on a stick. The point was already there.
    "gear_starhung_maul": (key(n0=LEAD, a=SILVER, g=PRIM, A=NIGHT, M=OX), """
.
....334
...34445
..3344445
..23344445MN
...233444DCN45
....2333kC34445
.....22DDC34444
......DC2334445
.....DC..223444
....DC.....2334
...DC.......233
..DC.........23
.DC...........2
.C
"""),
    # A long point, and a bob on a thread to find the way down with.
    "gear_starhung_pike": (key(n0=SILVER, a=NIGHT, g=PRIM, A=OX, M=LEAD), """
.
.............45
...........3445
..........33445
.........33k45
.........3345
........c334
.......cdd
......cd..D
.....cd...D
....cd....D
...cd....OPQ
..cd.....NOP
.cd.......O
.cc
"""),
    # A spike, turned from one piece: what you drive in to hang things on.
    "gear_starhung_dagger": (key(n0=SILVER, a=NIGHT, A=OX, g=PRIM), """
.
.............5
............45
...........445
..........345
.........3345
........33445
...ee..23344
..d..e23344
..d..dD334
...ddDCD3
....DCDC
..Ck.DC
..jlkC
...k
"""),
    # A quarter moon, with the rest of the night still in the middle of it.
    "gear_starhung_hatchet": (key(n0=SILVER, a=NIGHT, g=PRIM, A=OX), """
.
......44445
....34...445
...33...cd445
...3..k.dd345
.....klkcd345
......kcd.345
......cd..345
....DC..3345
....cd.3334
...cd.333
..DC
..cd
.cd
.c
"""),
    # A mobile: whichever side is heavier, it is not the one you think.
    "gear_starhung_staff": (key(n0=NIGHT, a=SILVER, g=PRIM, A=OX), """
.
........k
.......klk
..d.....k
..ddd..34
..D.dddd4
.jkj..34ddd
.jlj..34..dddd
..j..34......D
.....34......D
....34......jkj
....34......jlj
...DC........j
...34
..23
"""),
    # It hangs a star in the bend, so you can see what you are cutting.
    "gear_starhung_scythe": (key(n0=SILVER, a=NIGHT, g=PRIM, A=OX), """
.
...344445
..cc3334445
..dc...33445
...cd..D.3345
...cd..D..345
....cd.k..3445
....cdklk..345
.....cdk...345
.....cd....345
......DC...34
......cd...4
.......cd
.......cd
........c
"""),
    # Night outside, dusk inside, one star to be known by.
    "gear_starhung_hood": (key(n0=NIGHT, a=SILVER, g=PRIM, A=DUSK), """
.
......3344
....333kk444
...333kllk444
..33333kk3444
..333deeed444
.333dA000Ae444
.333d00000d344
.33cd00000d344
.23cd00000d334
.233cd000dd334
.2233cdddd3334
..22333k33344
..ccdddddddee
...ccc.dd.ddd
"""),
    # A rigger's coat, laced with thread, weighted at the hem.
    "gear_starhung_coat": (key(n0=NIGHT, a=SILVER, g=PRIM, A=OX), """
.
.....dd.ee
..ddd3ed3eeee
.cdd3D3D3444de
.33333D33344444
.233.3D3D34.444
.233.33D334.344
.233.3D3D34.344
.cdd.33D334.dde
.jk..3D3D34..kl
....2333D344
....22333344
...222333334
...ccccddddde
....k..k..k
"""),
    # Every joint is tied on by hand.
    "gear_starhung_leggings": (key(n0=NIGHT, a=SILVER, g=PRIM, A=OX), """
.
...ccdddddee
...cckddkdde
...333333444
...33333.444
...3333..444
..DDDDD.DDDE
..cddde.cddde
..ccdde.ccdde
...CDD...DDE
...233...344
...233...344
..23333..3344
..ccddd..ddeee
..ccccc..ccddd
"""),
    # Cut from the far side. The bobs keep it from going home.
    "gear_starhung_cloak": (key(n0=NIGHT, a=DUSK, g=PRIM, A=LEAD), """
.
......3444
....DD3k44DE
....33333444
...3333k3444
...3kk333444
...3kk33333d4
..333333k33dd4
..3333333k33d4
.2333k33333kkd4
.223kk33333kkdd
.222333333333dd
..DD..DD..DD.D
.CDD..CDD.CDDE
"""),
}

RELICS = {
    # It has never been wrong. It has often been alone.
    "relic_plumb_bob": (key(n0=PEWTER, A=OX, g=PRIM), """
.
......CDD
.....C...D
......344
......234
....2333445
...223333445
...2DDDDDDD5
...222333344
....2233344
....2223334
.....22334
.....2234
......23
......2
"""),
    # Pull it.
    "relic_loose_thread": (key(n0=OX, a=SILVER), """
.
............ee
...........d.e
..........cde
..344.....de
.3...4...de.
.3....3.de..4
..3...34e..34
...33.d43.33
.....d3.33
....de..3
..de.3...33
.de..3....3
.d....333.3
.........3
"""),
    # Somebody carried it a long way down, and was right to.
    "relic_lead_heart": (key(n0=LEAD, A=OX, a=NIGHT), """
.
......344
......3.4
...33.34.444
..33333444445
.3333333444445
.3344333444444
.3343333334444
.223DDDD333344
..2223333333D
..DD222333334
....2223333
.....22233
......222
.......2
"""),
    # Two leaves of night glass with a star shut between them.
    "relic_star_glass_loupe": (key(n0=PEWTER, a=NIGHT, g=PRIM), """
.
.......33444
......3cdde45
.....3cddkde4
.....3cdkldk4
.....3cddkdd4
.....23cdddd4
..3333.3ccd34
.33333332333
.333343342.2
.2333333334
.2333333333
.2233333333
..22333333
....22222
"""),
    # It stays level in anyone's hand but a liar's.
    "relic_even_scale": (key(n0=PEWTER, a=SILVER, g=PRIM, A=OX), """
.
.......k
......klk
.......k
..333334444444
..D...34....D
.D.D..34...D.D
.D.D..34...D.D
.d.d..34...d.d
.3444.34..3445
..22..34...22
......23
.....2334
....223344
...22233444
"""),
    # Shut, for once.
    "relic_counterpoise_eye": (key(n0=LEAD, a=PRIM, g=NIGHT), """
.
.......34
......3..4
.......34
.....33344
...333333444
..333ggggg444
.3ggghdedhhgg4
.3ggdeeffedhh4
.2ggghdedhhgg4
.22ggghdhhgg34
..222ggggg333
...222222333
.....22233
.......2
"""),
}

# The ranged looks: half drawn, mirrored along the aim (icons_ranged.both).
LOOKS = {
    # A quarter moon. The stars at its horns are weights, or the other way round.
    "weapon_54": (key(n0=SILVER, a=PRIM, A=OX, g=NIGHT), """
.
..d...4445
.ded44444555
..D33333444gh
...D....334h
....D
.....D
......D
.......D
.
.
...D
..BD
.CD
.D
."""),
    # A balance for a prod: both pans have to agree.
    "weapon_55": (key(n0=NIGHT, a=SILVER, A=OX, g=PRIM), """
.
..ddddeeee
.dcccccddde.e
..d..D..cdded
..D...D..cd4
.DD....D.33
.jkj....D4
..j.....3
.......3
......3
....33
...33
..33
.33
.3
.
"""),
    # A star in a knotted net.
    "weapon_56": (key(n0=OX, a=PRIM, g=SILVER), """
.
.......j...d
......ij4.ded
.....j34deee
......3deff
.....3.dee
....3...3
....3.3
...3.3
...33
..3.3
..33
..3
.ij
.i
."""),
}

ICONS = table(item, {k: (c, art(a)) for part in (MATERIALS, GATHERED, PROVISIONS, GEAR, RELICS) for k, (c, a) in part.items()}
              | {k: (c, both(a)) for k, (c, a) in LOOKS.items()})
