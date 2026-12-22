"""Wisplamps, spindles and censers (looks weapon_57 ... weapon_80; docs/MAGIC.md), three to a tier: plain, Tempered,
Cinderforged, Galeborn, Tidewrought, Starhung, then the skins Mossbound and Geode.

A lamp stands upright on a handle that comes in from the lower left; a censer hangs from a chain that leaves
to the upper right. Both are hand-placed. A spindle lies on the diagonal, point to the upper right: straight
into the light, so its two sides are alike and it is given by its cross-sections (`turned`)."""
from __future__ import annotations

from icon_kit import *  # noqa: F401,F403
from redraw.dusk_kit import BLOOD, EDGE, NIGHT, PEWTER, STAR as PRIM
from redraw.icons_ranged import CORAL, LAMP, PEARLSTEEL, SHARD

HONEY = ramp("2c2420", "7c5a24", "c8942c", "f4c848", "ffec8c", "fffbe0")


def full(text):
    """16 rows of 16 from rows that may end early."""
    lines = text.strip("\n").split("\n")
    assert len(lines) <= 16, f"{len(lines)} rows"
    lines += ["."] * (16 - len(lines))
    return "\n".join(r.ljust(16, ".") for r in lines)


def turned(*parts, extra=()):
    """A thing on the diagonal. parts, back to front: (s0, s1, half width at s0, at s1, characters): s runs from
    -13 (lower left) to 13 (upper right); the characters repeat along it, two steps of s each. A half width may
    be a pair (inner, outer): then only the two bands between them. extra: (x, y, characters) on top."""
    grid = [["."] * 16 for _ in range(16)]
    for s0, s1, w0, w1, chars in parts:
        for y in range(1, 15):
            for x in range(1, 15):
                s, v = x - y, abs(15 - x - y)
                if not s0 <= s <= s1:
                    continue
                t = (s - s0) / max(1, s1 - s0)
                (a0, b0), (a1, b1) = (w if isinstance(w, tuple) else (0, w) for w in (w0, w1))
                if a0 + (a1 - a0) * t <= v <= b0 + (b1 - b0) * t:
                    grid[y][x] = chars[(s - s0) // 2 % len(chars)]
    for x, y, chars in extra:
        for i, ch in enumerate(chars):
            if ch != " ":
                grid[y][x + i] = ch
    return "\n".join("".join(r) for r in grid)


def loose(ch):
    """The thread's free end, down from the tip."""
    return ((13, 1, ch * 2), *((14, y, ch) for y in range(2, 6)), (13, 6, ch), (13, 7, ch), (14, 8, ch))


LAMPS = {
    # A reed basket under a brass cap; the fenlight looks out between the reeds.
    "weapon_57": (key(n0=GOLD, a=HIDE, g=TEAL), """
.
.........4
........345
.......33445
......2333445
.....cijkcjkld
.....cijkcklld
.....cijlcllld
.....cijlcllkd
.....chijcjkkd
....dc2333344
...dc..23334
..dc
.dc
.c
"""),
    # A watch lantern: navy roof with wide eaves, steel posts.
    "weapon_60": (key(n0=STEEL, a=CLOTH, g=EMBER, A=GOLD), """
.
.........E
.........D
........cde
.......bccde
.....bbbccddee
......3jjkkj4
......3jkllk4
......3jkllk4
......3ijkkj4
....33CCDDDDE
...32..CDDDE
..32
.32
.2
"""),
    # A furnace block with horns; the light is behind bars.
    "weapon_63": (key(n0=SOOT, g=EMBER, a=GOLD), """
.
.....34.....45
.....344...445
.....333444445
.....3ijkkkjj5
.....3333444445
.....3ijkllkj5
.....2333344445
.....2ijkkkjj4
.....223333444
....332.....34
...32
..32
.32
.2
"""),
    # A glass bird holds it in its wings.
    "weapon_66": (key(n0=GLASS, a=GOLD, g=SKY, m=ROSE), """
.
........de
....4..cdde..5
....34.3445.45
....334455555
.....33jkkl45
......3jkll4
......3jkkl4
.......3kk4
......ccdde
....dc..cd
...dc...q
..dc...qp
.dc....p
.c
"""),
    # A net float: a ball of drowned light in a pearl ring, coral at its foot.
    "weapon_69": (key(n0=PEARLSTEEL, a=CORAL, g=LAMP), """
.
.........34
........3..4
.........34
.......34445
......3ijjk45
.....3ijkkkj4
.....3ijkllk4
.....3ijkkkj4
.....23ijjj34
....dc33344.d
...dc.c...d.d
..dc...c.d
.dc
.c
"""),
    # A moon that keeps a star.
    "weapon_72": (key(n0=EDGE, a=BLOOD, g=PRIM), """
.
........3445
......3344.45
.....334
.....33...k
....333...k
....333.jkllk
....333...k
.....333..k
.....2333....4
....d.2333.34
...dc...3344
..dc
.dc
.c
"""),
    # A ripe pod, its husk half open.
    "weapon_75": (key(n0=HIDE, m=MOSS, g=HONEY), """
.
.........3
...pq...34.qr
...opq..3.pqr
....opp.oqqq
.....opjkpqr
.....ojkkkpq
.....ojkllkq
.....ojkllkq
......ojkkp
....33.okp
...32...o
..32
.32
.2
"""),
    # Half a druse, the crystals upright in it.
    "weapon_78": (key(n0=VIOLET, a=SHARD), """
.
.........e
........de...e
.....d..df..de
.....de.def.de
.....cde.dfdef
.....ccdeddeef
....33ccddeee4
....2333ccd344
.....233333344
......22333344
....33.222233
..332
.32
.2
"""),
}

CENSERS = {
    # Copper, pierced, on an iron chain.
    "weapon_59": (key(n0=COPPER, a=STEEL, g=EMBER), """
.
...........ddd
...........d.e
..........ddee
.........c
......3.d
......4c
....23344
...2233344
..222222333
..3kj3kj3k4
..23jk3kj34
..2k3kj3kj4
...2233334
....2..3
"""),
    # A riveted steel pot under a navy roof.
    "weapon_62": (key(n0=STEEL, a=CLOTH, g=EMBER, A=GOLD), """
.
...........DDD
...........D.E
..........4DDE
......D..3
......d.4
.....bcd
....bccdd
..bbbcccdde
..CCCDDDDDE
..3kj3kj4k5
...3jk3jk4
....33344
.....CDD
......D
"""),
    # A cracked cauldron on three legs.
    "weapon_65": (key(n0=SOOT, g=EMBER), """
.
...........444
...........4.5
..........3445
.........3
........4
..3...43..4
..333344445
...3jj3344
..333kj3445
..33kkl3jj4
..23jk3kk34
..223jj3334
..2.22333.3
..2......3
"""),
    # A glass bell, rose fire in it, two ribbons.
    "weapon_68": (key(n0=GLASS, a=GOLD, g=ROSE), """
.
...........ddd
...........d.e
..........cdde
.........c
......d.d
.....cde
......4
.....345
....34k45
...3jk4kl5
..33kj4kk45
..3jk3jk4k5
...ccdddde
....j...k
"""),
    # A sea urchin's shell with a coral belt.
    "weapon_71": (key(n0=PEARLSTEEL, a=CORAL, g=LAMP), """
.
...........444
...........4.5
..........3445
.........3
......d.4
.....cde
....33445
...3344445
..33kk4kk44
..ccccdddde
..3kk3kk4k4
...33jj344
....23334
....c..d
"""),
    # A lead bob, hollow, with a star in it.
    "weapon_74": (key(n0=PEWTER, a=BLOOD, g=PRIM), """
.
...........ddd
...........d.d
..........cddd
.........c
......3.d
.....234c
..333444555
..333444455
...334k455
...33jkk45
....34k45
.....345
.....34
......4
"""),
    # An acorn with a warm heart.
    "weapon_77": (key(n0=HIDE, m=MOSS, g=HONEY), """
.
...........pqq
...........p.r
..........opqq
......2..3
......3.4..qr
.....2334.pq
...22333444
..2323232434
..2232323244
...opkpkpq
...opjkkpq
....opkpq
.....opq
......p
"""),
    # A hollow stone, crystals through the holes.
    "weapon_80": (key(n0=VIOLET, a=SHARD), """
.
...........333
...........3.4
..........2334
.........3
......3.4
.....334
....33344
...33dee44
..33cddee44
..2cddefee4
..23cddee34
.d.23dde3.e
.dc.2233.de
.d.......e
"""),
}

SPINDLES = {
    # Ash, a bone whorl, red wool.
    "weapon_58": (key(n0=HIDE, a=BONE, g=RED), turned(
        (-13, 3, 1, 1, "3334"), (2, 11, 7, 1, "jkji"), (-2, 1, 9, 9, "cd"), extra=loose("k"))),
    # Steel, a navy whorl tipped with gold.
    "weapon_61": (key(n0=STEEL, a=CLOTH, g=TEAL, A=GOLD), turned(
        (-13, 3, 1, 1, "3344"), (2, 11, 6, 1, "jkji"), (-3, 0, 11, 11, "CD"), (-3, 0, 7, 7, "cd"),
        extra=loose("l"))),
    # A bracket of soot iron, thread still burning.
    "weapon_64": (key(n0=SOOT, g=EMBER), turned(
        (-13, 3, 1, 1, "3344"), (2, 11, 4, 1, "jkji"), (-4, -1, 9, 9, "34"), (-4, 5, (7, 10), (7, 10), "334"),
        extra=loose("l"))),
    # Wings for a whorl.
    "weapon_67": (key(n0=GOLD, a=GLASS, g=ROSE), turned(
        (-13, 3, 1, 1, "2334"), (2, 11, 6, 1, "jkji"), (-7, 1, (9, 12), (0, 6), "ddee"), (-2, 1, 5, 5, "de"),
        extra=loose("l"))),
    # A scallop on pearl steel.
    "weapon_70": (key(n0=PEARLSTEEL, a=CORAL, g=LAMP), turned(
        (-13, 3, 1, 1, "3344"), (2, 11, 5, 1, "jkji"), (-3, 0, 4, 8, "cd"), (0, 5, (5, 9), (7, 10), "dee"),
        extra=loose("l"))),
    # A new moon behind red thread, a star at the point.
    "weapon_73": (key(n0=EDGE, a=NIGHT, g=PRIM, m=BLOOD), turned(
        (-13, 3, 1, 1, "ddee"), (1, 9, 4, 1, "pqpo"), (-4, -1, 4, 7, "34"), (-2, 5, (3, 8), (9, 10), "3344"),
        extra=((12, 1, "k"), (11, 2, "klk"), (12, 3, "k"), (14, 3, "k"), (14, 4, "k"), (13, 5, "k"), (13, 6, "k"), (14, 7, "k")))),
    # Two leaves and a root.
    "weapon_76": (key(n0=HIDE, m=MOSS, g=HONEY), turned(
        (-13, 3, 1, 1, "2334"), (-5, 2, (6, 12), (0, 5), "opq"), (2, 11, 6, 1, "jkji"), (-3, 0, 4, 4, "34"),
        extra=loose("l"))),
    # Shards out of violet stone, more of it wound on.
    "weapon_79": (key(n0=VIOLET, a=SHARD, g=TEAL), turned(
        (-13, 3, 1, 1, "3334"), (2, 11, 5, 1, "jkji"), (-3, 5, (0, 4), (9, 10), "cddef"), (-4, 0, 5, 4, "34"),
        extra=loose("l"))),
}

ICONS = table(item, {k: (c, full(a)) for part in (LAMPS, CENSERS) for k, (c, a) in part.items()} | SPINDLES)
