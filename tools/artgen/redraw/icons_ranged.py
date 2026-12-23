"""Bows, arbalests and slings (looks weapon_33 ... weapon_53; 54-56: icons_dusk.py; docs/RANGED.md) and the plates of their skills.

They aim along the diagonal to the upper right, straight into the light, so both sides of the aim are lit
alike: a stamp here is only the half above that line (row y holds columns 0 to 15 - y) and `both` mirrors
it over the diagonal. `extra` rows go on top for what is not the same on both sides."""
from __future__ import annotations

from icon_kit import *  # noqa: F401,F403

PEARLSTEEL = ramp("2c2c4a", "586682", "94a8a8", "c6d6c8", "eef4de", "ffffff")
CORAL = ramp("3a1a3c", "74304c", "b04c54", "d8705c", "f0a07c", "fcd8b0")
LAMP = ramp("24403c", "4c7a3c", "8cb844", "c4e45c", "e6ff80", "fbffd8")
HEMP = ramp("2a1f38", "64505a", "9a8878", "cdbf9c", "ece2c0", "fffbea")
SHARD = ramp("2a1a56", "4a3f9c", "6a78d8", "8cbcf4", "c4ecfc", "ffffff")


def both(half, extra=()):
    """16 full rows from the half above the aim line."""
    lines = half.strip("\n").split("\n")
    assert len(lines) == 16, f"{len(lines)} rows, not 16"
    grid = [["."] * 16 for _ in range(16)]
    for y, row in enumerate(lines):
        row = row.rstrip(".")
        assert len(row) <= 16 - y, f"row {y}: {row!r} crosses the aim line"
        for x, ch in enumerate(row):
            if ch != ".":
                grid[y][x] = grid[15 - x][15 - y] = ch
    for x, y, chars in extra:
        for i, ch in enumerate(chars):
            if ch != " ":
                grid[y][x + i] = ch
    return "\n".join("".join(r) for r in grid)


BOWS = {
    # A bent withy, a red grip.
    "weapon_33": (key(n0=LEATHER, a=RED, A=HEMP), """
.
...444444
..3333344444
..D....33cdee
...D.....ccd
....D
.....D
......D
.......D
.
.
.
.
.
.
."""),
    # Iron limbs that flick forward at the tips, brass where they meet.
    "weapon_36": (key(n0=STEEL, a=GOLD, A=HEMP), """
.
.55....4455
.344..334445
..3334433.cde
...D22...ccd
....D
.....D
......D
.......D
.
.
.
.
.
.
."""),
    # Soot slabs, the seams still burn.
    "weapon_39": (key(n0=SOOT, a=EMBER), """
.
..4444.4444.45
.3333343333d44
.3222cd222cde
.2.d......bc
....d
.....d
......d
.......d
.
.
.
.
.
.
."""),
    # Glass limbs, feathered along the back.
    "weapon_42": (key(n0=GLASS, a=GOLD, A=SKY, p=ROSE), """
.
.44..44..45
..344.344.345
..3334334444d
.rrD.....2cc
.r..D
.....D
......D
.......D
.
.
.
.
.
.
."""),
    # Two ferry hooks back to back, a drowned light in the grip.
    "weapon_45": (key(n0=PEARLSTEEL, a=CORAL, g=LAMP, A=HEMP), """
.
..344444
.33cc3444444
.3.bcd..33ijk
.33.D....2hi
..3..D
......D
......D
.......D
.
.
.
.
.
.
."""),
    # A living root.
    "weapon_48": (key(n0=HIDE, m=MOSS, A=MOSS), """
.
.qq...qq..qq
.pqq44ppq.ppq
..23344433444
...C.22..233
.pp.C....pp
.....C
......C
.......C
.
.
.
.
.
.
."""),
    # Shards break out of violet stone.
    "weapon_51": (key(n0=VIOLET, a=SHARD, A=SKY), """
.
..e...f....f
..de.dee..dee
..dcdddc3ddde
...D22333223
....D
.....D
......D
.......D
.
.
.
.
.
.
."""),
}

ARBALESTS = {
    # Ash stock, a short steel prod.
    "weapon_34": (key(n0=LEATHER, a=STEEL, A=HEMP), """
.
....deee
...cd..dde...f
...D.....dde4
....D.....d4
....D....34
.....D..34
.....D.34
......D4
.....34
....34
...34
..34
.34
.3
.""", ((7, 11, "22"), (8, 12, "2"))),
    # Double prod, brass collar, a stirrup in front.
    "weapon_37": (key(n0=WOOD, a=STEEL, g=GOLD, A=HEMP), """
.
...ef......ff
..deeee....f
..c.ddeee.ef
..c..ccdeejk
...D...cdij
....D...ci
.....D.c3
......D4
.....34
....34
..334
.334
.33
.3
.""", ((9, 11, "d"), (8, 12, "dd"))),
    # A square slab across a slab.
    "weapon_40": (key(n0=SOOT, a=EMBER), """
.
.
.444444....34
.3333344.33de
..2223333333
..d...22334
....d..223
......d23
......23
.....23
....23
...33
..33
.33
.3
."""),
    # Wings.
    "weapon_43": (key(n0=GLASS, a=GOLD, A=SKY, p=ROSE), """
.
.4444444....e
..3344444..de
...22334444d
...344.3344d
....2344.cd
.....D22.d
......D.d
......Dd
......d
.....d
..r.d
.rrd
.sr
.
."""),
    # An anchor, spanned.
    "weapon_46": (key(n0=PEARLSTEEL, a=CORAL, g=LAMP, A=HEMP), """
.
....44
..4444......45
.33344....345
.3.344.234d5
...D3443.cd
....D233cd
.....D.ij
......Dj
......3
.....3
....3
..c3
.cd
.b
."""),
    # A forked branch with its leaves on.
    "weapon_49": (key(n0=HIDE, m=MOSS, A=MOSS), """
.
.qq..qq
.pqq.pqq....4
.op4.pq4...44
...344.34.34
...C.244333
....C..234
.....C..3
......C4
.....34
....34
..q34
.pp4
.pp
.p
."""),
    # The whole front end is a geode.
    "weapon_52": (key(n0=VIOLET, a=SHARD, A=SKY), """
.
..f...f...f
..ee..ee..ee.f
...de.dde.dde
....dcddcddd
.....33332d
.....D.233
......D
.......D
......3
....33
...34
..34
.34
.3
."""),
}

SLINGS = {
    # Two hemp cords, a leather cradle, a pebble.
    "weapon_35": (key(n0=LEATHER, m=STONE, A=HEMP), """
.
.........444
.......344445
.......34ppq5
......D3opqq
......D.opp
......D.oo
.....D
.....D
....D
....D
...D
..DD
.DD
.D
."""),
    # Braided to one strap, an iron cup.
    "weapon_38": (key(n0=STEEL, a=GOLD, A=LEATHER, m=STONE), """
.
.........455
.......344455
.....334opq45
.....3.3opqr
....CD3.oop
....CD..no
...CD
...CD
...CD
..CD
..CD
.ddd
.de
.d
.""", ((3, 13, "de"), (1, 13, "cd"))),
    # Claws round a live coal.
    "weapon_41": (key(n0=SOOT, a=EMBER), """
.
......44..44
......344.344
.......2cde.4
.......cdeef
......3bdde
......3bcc
.......4b
.....34
.....3
....3
...43
..34
.3d
.3
.""", ((3, 12, "d"), (4, 11, "d"))),
    # A glass bead in a gold ring, the cord ends in plumes.
    "weapon_44": (key(n0=GLASS, a=GOLD, p=ROSE, A=SKY), """
.
........dddd
.......d3344e
.......d34455
.......d2344
......Dd.23
......D..2
.....D
.....D
....D
...D
..rD
.rsr
.rr
.r
."""),
    # A shell on a net line, a coral float at the end.
    "weapon_47": (key(n0=CORAL, a=PEARLSTEEL, A=HEMP, g=LAMP), """
.
.......4.4.4
......3434344
.....33434344
......233433
.......2334
......D.22
.....D.D
....D.D
....DD
...D.D
...D
..34
.23
.2
."""),
    # A leaf for a cradle, a vine for a cord.
    "weapon_50": (key(n0=MOSS, a=HIDE, A=MOSS), """
.
......34....4
.....3344444
......2333444
.......dee34
......cddee
...33.cccd
...4BC.bc
.....C
....CC
...C
...C3
...C
.CC
.C
."""),
    # A geode, split, on a cord of light.
    "weapon_53": (key(n0=VIOLET, a=SHARD, A=SKY), """
.
......3..e..f
.....33d.ed.e
.....3cddeeee
.....2ccddde
......2bccd
......D2bc
......D.2
.....D
....D
...D
...D
..e
.de
.c
."""),
}


def look(entry):
    colours, half, *extra = entry
    return colours, both(half, *extra)


SKILLS = {
    "skill_quickstring": ("weapon", key(n0=STEEL, a=GOLD, A=TEAL, p=PAPER), """
................
................
....ddddee......
..ddddccdeef....
...r....ddeef...
....r....ddee...
.....r....ddee..
......r....dde..
....E..r....cd..
...E..E.r...cd..
..E..E...r..dd..
....E..E..r.dd..
...E..E....rd...
.....E......d...
................
................"""),
    "skill_windlass": ("weapon", key(n0=STEEL, a=GOLD, A=WOOD, p=PAPER), """
................
................
...445....55....
..34445.4454....
..3..3444EE.45..
......344E.E55..
........EEEE4...
.......EEE444...
......EEE.44....
.....DEE..345...
....DED.D..345..
...DED..de..44..
..DDD...cde.44..
..DD.......33...
................
................"""),
    "skill_skipstone": ("weapon", key(n0=STEEL, a=GOLD, A=TEAL, p=PAPER), """
................
................
..........tt....
.........stuu...
.........sttu...
.........rsst...
..........rr....
.........E......
....EE..E.......
...E..E.E.......
..E...E.E.......
......FFF.......
..DDDDFFFDDDDD..
..CCCCCCCCCCCC..
................
................"""),
}

ICONS = table(item, {k: look(v) for part in (BOWS, ARBALESTS, SLINGS) for k, v in part.items()}) | table(plaque, SKILLS)
