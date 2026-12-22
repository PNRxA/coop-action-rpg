"""Signposts, travel beacons and checkpoint shrines of the later biomes (the ruins' own: `ruins_props.py`).

Every one keeps what players know them by: a board that ends in an arrow, a lantern cage with the
teal-and-gold flame over a stone with the eye rune, a wide bowl of teal fire on two stones with the cup
and the eye. Shape, materials and what settles on them are the biome's: frost and shards, soot on iron,
wind-bitten sandstone with cloth, salt, barnacles and weed. Cells, rows, anchors and frame counts are
those of `signpost`, `waypoint` and `checkpoint_shrine`; `nodes/props.rs` takes `<sheet>_<biome>` if it
exists.
"""
from __future__ import annotations

import artkit as kit
from artkit import EMBER, GOLD, INK, STONE, TEAL, Spr
from redraw.cinder_kit import ASH, IRON, SOOT
from redraw.cinder_kit import BRASS as PLATE
from redraw.dusk_kit import BLOOD, EDGE, LINE, NIGHT, PEWTER, bob, seal
from redraw.crystal_palette import FROST, QUARTZ, ROCK
from redraw.gale_kit import ROPE, ROSE, SAGE, SAND
from redraw.gale_props import ribbon
from redraw.ruins_props import BRASS, RUNE_CUP, RUNE_EYE, TARNISH, calm, flame, grounded, halo, ring
from redraw.tide_tiles import CORAL, KELP, SALT, TAR, VERD
from redraw.tide_tiles import ROPE as HAWSER

R = kit.R
FLAME = (TEAL[2], TEAL[3], EMBER[4], EMBER[5])
HOLLOW = kit.hx("1c1020")


def keyed(*ramps, **more):
    """Stamp key: digits for the first ramp, a-f for the second, p-u for the third."""
    key = {"K": INK}
    for names, r in zip(("012345", "abcdef", "pqrstu"), ramps):
        key.update(zip(names, r))
    return {**key, **more}


def rune(s, lit, cold, x=13, y=32, art=RUNE_EYE):
    m = s.px(*[(x + i, y + j) for j, r in enumerate(art) for i, c in enumerate(r) if c == "#"])
    if lit:
        s.put(R.dilate(m) & ~m, TEAL[1])
    s.put(m, TEAL[4] if lit else cold)


def cage(s, outer, inner, lo, hi):
    """The lantern's frame: a hoop of two tones, ink outside, open inside."""
    m = outer & ~inner
    s.put(R.dilate(outer) & ~outer & s.rect(0, 0, 31, 24), INK)
    s.put(m, lo)
    s.put(m & s.rect(16, 0, 31, 31), hi)


def coals(s, lit, f):
    """What lies on the dish: the fire's white root and the glow round the lantern, or cold ash."""
    if lit:
        s.put(s.rect(10, 24, 21, 24), EMBER[5])
        s.put(s.rect(8, 25, 23, 25), GOLD[5])
        halo(s, 16, 15, 14, 14, f, (*TEAL[3][:3], 50), (*TEAL[4][:3], 76))
    else:
        s.stamp(["..1111..", ".1111221"], 12, 22, {"1": STONE[0], "2": STONE[1]})


def shard(s, x, y, w, h, lean, r, tones=(1, 3, 5)):
    """A crystal on a foot at (x, y): a dark and a light facet that meet in a ridge, a cut tip."""
    k = 0.72
    pts = [(x - w, y), (x - w + lean * k, y - h * k), (x + lean, y - h), (x + w + lean * k, y - h * (k - .06)), (x + w, y)]
    m = s.poly(pts)
    old = s.alpha
    edge = R.dilate(m) & ~m
    s.put(edge & ~old, INK)
    s.put(edge & old, r[0])
    s.put(m, r[tones[0]])
    s.put(m & s.poly([(x, y), (x + lean * k, y - h * k), (x + lean, y - h), pts[3], (x + w, y)]), r[tones[1]])
    s.put(m & s.poly([(x + lean * k, y - h * k), (x + lean, y - h), pts[3]]), r[tones[2]])


# --- Crystal Caverns -------------------------------------------------------------------------
ICE = keyed(QUARTZ, FROST, ROCK)


def waypoint_crystal(f=None):
    """A pointed lantern on a six-sided quartz column, set in a clump of shards; ice hangs from the dish."""
    lit = f is not None
    s = Spr(32, 48)
    metal = BRASS if lit else TARNISH
    s.stamp([
        "KKKKKKKKKKKK",
        "K1122222334K",
        "K1122222334K",
        "K1122222334K",
        "K1122222334K",
        "K1122222334K",
        "K1122222334K",
        "K1122222334K",
        "K1111222233K",
        "K0111112222K"], 10, 30, ICE)
    s.stamp([
        "...KKKKKKKKKKKKKKKKKKKK...",
        "..KeeeeeeeeeeeeeeeeeeffK..",
        ".KKddddeddddddeedddddedKK.",
        "KttsdcsssdcsssscdsssdcttuK",
        "KrrrrcrrrrrrrrrrcrrrrrsstK",
        "KqqqqqqqqqqqqqqqqqqqrrrrsK",
        ".KKKKKKKKKKKKKKKKKKKKKKKK."], 3, 40, ICE)
    shard(s, 5.5, 44, 2.2, 13, -2.0, FROST)
    shard(s, 9, 45, 1.8, 7, 0.6, FROST)
    shard(s, 26.5, 45, 2.0, 9, 2.0, FROST)
    rune(s, lit, QUARTZ[0])
    outer = s.poly([(16, 4), (21, 7.6), (25, 13), (26.2, 19), (25.4, 25), (6.6, 25), (5.8, 19), (7, 13), (11, 7.6)])
    inner = s.poly([(16, 7), (19.6, 9.8), (22.8, 14.4), (23.8, 19), (23.2, 25), (8.8, 25), (8.2, 19), (9.2, 14.4), (12.4, 9.8)])
    cage(s, outer, inner, metal["g"], metal["h"])
    if lit:
        flame(s, 16, 25, 14.4, f, FLAME, 1.15)
        cage(s, outer, inner, metal["g"], metal["h"])
    shard(s, 16, 6.4, 2.0, 5.4, 0, FROST)
    s.stamp([
        "KKKKKKKKKKKKKKKKKKKKKK",
        "KhhhhhhhhhhhhhiiiiiiiK",
        "KgggggggggggggghhhhhhK",
        "KKKffffffffffffffffKKK",
        "...KKKKKKKKKKKKKKKK..."], 5, 24, {**metal, "K": INK})
    s.stamp([
        "KccdK........KcdKcdK",
        ".KcdK........KcdKcdK",
        ".KcdK.........KdKcdK",
        "..KdK..........K.KdK",
        "..KdK............KdK",
        "...K..............K."], 5, 28, ICE)
    coals(s, lit, f)
    return grounded(calm(s))


def signpost_crystal():
    """A split quartz slab lashed to a pit prop; frost on its back, ice under it, shards at the foot."""
    s = Spr(32)
    s.stamp(["KKKKKKKK", *["K112334K"] * 24], 12, 6, keyed(kit.WOOD))
    shard(s, 9.6, 31, 1.9, 8, -1.8, FROST)
    shard(s, 21.6, 31, 1.7, 5.4, 1.6, FROST)
    board = s.poly([(3, 10), (9, 8), (22, 9), (30, 15), (23, 20), (12, 21.4), (4, 20), (1.6, 15)])
    ring(s, board)
    s.put(board, QUARTZ[2])
    s.put(board & s.poly([(0, 7), (31, 7), (31, 15), (22, 14), (9, 15), (0, 14)]), QUARTZ[3])
    s.put(board & s.poly([(22, 14), (23, 8), (31, 15)]), QUARTZ[4])
    s.put(board & s.poly([(22, 14.6), (31, 15), (23, 21)]), QUARTZ[1])
    s.put(board & ~R.shift(board, 0, -1), QUARTZ[1])
    s.put(s.rect(6, 12, 19, 12) | s.rect(7, 17, 16, 17), QUARTZ[0])
    s.stamp([
        "....ffff.fffff......",
        ".eefeeeeeeeeeeeffff.",
        "eeeddeeeedddeeedddee",
        "dd..dd..d..dd...dd.."], 2, 7, ICE)
    s.stamp([
        "KcdKKKKKKcdKKKKcdK",
        "KcdK....KcdK...KdK",
        ".KdK.....KdK....K.",
        "..K.......K......."], 4, 21, ICE)
    s.stamp(["KKKKKKKK", "KbcddedK", "KKKKKKKK"], 12, 5, ICE)
    return calm(s)


# --- Cinderworks -----------------------------------------------------------------------------
FORGE = keyed(SOOT, IRON, PLATE, G=ASH[1], H=ASH[2], I=ASH[3], J=ASH[4], n=HOLLOW)


def waypoint_foundry(f=None):
    """A furnace lamp: a square iron cage under a hood with a flue, fed by a pipe up a brick pier."""
    lit = f is not None
    s = Spr(32, 48)
    metal = BRASS if lit else TARNISH
    s.stamp([                               # a cast pier between two brass straps, the rune on its face
        "KKKKKKKKKKKKKK",
        "KqrrrrrrrrsssK",
        "KabccccccccddK",
        "KabccccccccddK",
        "KabccccccccddK",
        "KabccccccccddK",
        "KabccccccccddK",
        "KabbbbbbbbbccK",
        "KqqrrrrrrrrrsK",
        "KKKKKKKKKKKKKK"], 9, 30, FORGE)
    s.stamp([
        "....KKKKKKKKKKKKKKKKKK....",
        "...K444444444444444555K...",
        "...K333323333333233333K...",
        ".KKKKKKKKKKKKKKKKKKKKKKKK.",
        "K344444144444441444444455K",
        "K223333133333331333333344K",
        "KKKKKKKKKKKKKKKKKKKKKKKKKK"], 3, 40, FORGE)
    rune(s, lit, IRON[0])
    s.stamp([                               # the feed pipe with its flange
        "KKKKKK",
        "KqrstK",
        "KKKKKK",
        ".KrsK.",
        ".KrsK.",
        ".KrsK.",
        "KKKKKK",
        "KqrstK",
        "KKKKKK",
        ".KrsK.",
        ".KrsK.",
        "KKKKKK"], 24, 28, FORGE)
    if lit:
        flame(s, 16, 25, 13.2, f, FLAME, 1.2)
    for x, tones in ((6, "bc"), (23, "cd")):
        s.stamp([f"K{tones}K" if x > 16 else f"K{tones}K"] * 16, x, 9, FORGE)
    s.stamp([
        ".......KKKKKKKK.......",
        ".......KghhhiiK.......",
        "........KffggK........",
        "........KffggK........",
        "....KKKKKKKKKKKKKK....",
        "..KKcccddddddddeeeKK..",
        ".KbbbbcccccccccdddddK.",
        "KggggggghhhhhhhhhiiiiK",
        "KKKKKKKKKKKKKKKKKKKKKK"], 5, 1, {**FORGE, **metal})
    s.stamp([
        "KKKKKKKKKKKKKKKKKKKKKK",
        "KhhhhhhhhhhhhhiiiiiiiK",
        "KgggggggggggghhhhhhhhK",
        "KffffffffffffffffffffK",
        "KKKKKKKKKKKKKKKKKKKKKK"], 5, 24, {**FORGE, **metal})
    s.stamp([                               # soot run down from the flue
        "..GGG.....",
        ".GGGGG.GG.",
        "HHGGGGHGG.",
        ".H.HGG.HH.",
        "...HH....."], 7, 5, {"G": ASH[0], "H": ASH[1]})
    s.stamp([                               # ash blown against the step
        "...KKKK......",
        ".KKJJJIKKK...",
        "KJJJIIIIIIKK.",
        "KIIIHHHHHHHHK",
        "KKKKKKKKKKKKK"], 2, 42, FORGE)
    coals(s, lit, f)
    return grounded(calm(s))


def signpost_foundry():
    """A riveted iron plate with a brass rim on a pipe; the lettering is cut right through it."""
    s = Spr(32)
    s.stamp([
        ".KKKKKKKK.",
        ".KrrssttK.",
        ".KKKKKKKK.",
        *["..KbcdeK.."] * 22,
        ".KKKKKKKK.",
        "KqrrssstuK",
        "KKKKKKKKKK"], 11, 4, FORGE)
    board = s.poly([(2, 9), (23, 9), (30, 15), (23, 21), (2, 21)])
    ring(s, board)
    s.put(board, PLATE[2])
    s.put(board & s.rect(0, 0, 31, 9) | board & ~R.shift(board, -1, 0) & s.rect(0, 0, 31, 15), PLATE[4])
    s.put(board & s.rect(0, 20, 31, 21) & ~R.shift(board, 0, -1), PLATE[1])
    face = s.poly([(4, 11), (22, 11), (27, 15), (22, 19), (4, 19)])
    s.put(face, IRON[2])
    s.put(face & s.rect(0, 0, 31, 14), IRON[3])
    s.put(face & s.rect(0, 0, 31, 11), IRON[4])
    s.put(s.rect(10, 13, 19, 13) | s.rect(9, 17, 16, 17), HOLLOW)
    for x, y in ((5, 17), (22, 12), (22, 17)):
        s.put(s.rect(x, y, x + 1, y + 1), PLATE[4])
        s.put(s.rect(x, y + 1, x, y + 1), PLATE[2])
    s.stamp([                               # soot over the top edge, run down the plate
        "GGGGGHHH",
        "GGGHH...",
        "GGGH....",
        "GGH.....",
        "HH......"], 4, 11, {"G": ASH[0], "H": ASH[1]})
    s.stamp([
        ".....KKK........",
        "...KKJJIKK......",
        ".KKJJIIIIIKKK...",
        "KIIIHHHHHHHHHKK."], 1, 28, FORGE)
    return calm(s)


# --- Galewell --------------------------------------------------------------------------------
WIND = keyed(SAND, SAGE, ROSE)


def waypoint_gale(f=None):
    """A beacon on a stone the wind has hollowed on its left side; a rose streamer flies from the ring."""
    lit = f is not None
    s = Spr(32, 48)
    metal = BRASS if lit else TARNISH
    s.stamp([
        "KKKKKKKKKKKKKKKK",
        "K22333333333444K",
        "KK1233333333444K",
        ".KK122222222344K",
        "..K123333333444K",
        "..K123333333444K",
        ".KK123333333444K",
        ".K1233333333444K",
        "K12222222222334K",
        "K11122222222223K"], 8, 30, WIND)
    s.stamp([
        "......KKKKKKKKKKKKKKKK....",
        "...KKK3334444444444444KK..",
        "..K111122222222222222222K.",
        ".KKKKKKKKKKKKKKKKKKKKKKKKK",
        "K23334444444444444444444K.",
        "K1111222222222222222222KK.",
        "KKKKKKKKKKKKKKKKKKKKKKKK.."], 3, 40, WIND)
    rune(s, lit, SAND[1], y=34)
    if lit:
        ph = f / 6
        ang = [44 * kit.sin(6.2832 * (ph - i * .3)) * (.3 + .25 * i) + 8 for i in range(4)]
        ribbon(s, 18, 4.5, ang, 3.0, 2.5, 1.9, ROSE, fork=2.2, tones=(2, 3, 4))
    outer = s.ell(16, 17, 10.4, 11.4) & s.rect(0, 7, 31, 24)
    inner = s.ell(16, 17, 8.4, 10)
    if lit:
        flame(s, 16, 25, 15.2, f, FLAME, 1.2)
    m = outer & ~inner
    s.put(R.dilate(outer) & ~outer & s.rect(0, 0, 31, 24) & ~s.alpha, INK)
    s.put(m, metal["g"])
    s.put(m & s.rect(16, 0, 31, 31), metal["h"])
    s.stamp([
        "...KKKK...",
        "..KhhiiK..",
        "..KgKKhK..",
        "..KgKKhK..",
        "KKKghhhKKK",
        "KgghhhhiiK",
        "KKffffffKK"], 11, 1, metal | {"K": INK})
    s.stamp([
        "KKKKKKKKKKKKKKKKKKKKKK",
        "KhhhhhhhhhhhhhiiiiiiiK",
        "KgggggggggggggggghhhhK",
        ".KKffffffffffffffffKK.",
        "...KKKKKKKKKKKKKKKK..."], 5, 24, metal | {"K": INK})
    if not lit:                             # no warmth, no draught: the streamer hangs over the hoop
        ribbon(s, 19, 5, [14, 44, 72, 90, 92], 3.0, 1.9, 1.7, ROSE, tones=(2, 3, 4))
    s.stamp([                               # a prayer cloth knotted round the neck, its ends to leeward
        "KKKKKKKKKKKKKKKKK..",
        "KqrrrrrrrrsssttKKKK",
        "KqqqrrrrrrrrsssKtsK",
        "KKKKKKKKKKKKKKKKssK",
        "...............KrsK",
        "...............KrK.",
        "................K.."], 8, 29, WIND)
    s.stamp([".....d..", ".d..dd..", ".dc.dc.d", "bccbccdc", "bbcbbccb"], 2, 41, WIND)
    coals(s, lit, f)
    return grounded(calm(s))


def signpost_gale():
    """A bleached board, its tail frayed by the wind, on a standing stone; cloth streams from the top."""
    s = Spr(32)
    ribbon(s, 18, 4.5, [14, -16, -6, 22], 2.9, 2.4, 1.9, ROSE, fork=2.2, tones=(2, 3, 4))
    s.stamp([
        "..KKKKK...",
        ".KqrsstK..",
        ".KKKKKKK..",
        ".K23344K..",
        ".K23344K..",
        *[".K12334K.."] * 22,
        ".K12334KK.",
        "K1223344K.",
        "K12233344K",
        "K11222334K",
        "KKKKKKKKKK"], 11, 1, WIND)
    s.stamp(["K12233444K", "K12223344K", "K11222334K", "K11222233K"], 11, 28, WIND)
    wood = ROPE
    board = s.poly([(3, 9), (23, 9), (30, 15), (23, 21), (5, 21), (2, 19.6), (5.4, 17.4), (1, 15), (5.4, 12.6), (1.6, 11)])
    ring(s, board)
    s.put(board, wood[3])
    s.put(board & s.rect(0, 0, 31, 14), wood[4])
    s.put(board & s.rect(0, 0, 31, 9), wood[5])
    s.put(board & s.rect(0, 15, 31, 15), wood[1])
    s.put(board & s.rect(0, 20, 31, 21), wood[2])
    s.put(s.rect(8, 12, 20, 12) | s.rect(8, 18, 17, 18), wood[1])
    s.stamp(["....d...", ".d.dd...", ".cddc.d.", "bccbcddc"], 5, 28, WIND)
    s.stamp([".d..", "dd.d", "ccdc"], 20, 29, WIND)
    return calm(s)


# --- the Slackwater --------------------------------------------------------------------------
REEF = keyed(CORAL, SALT, KELP)


def barnacle(s, x, y):
    s.stamp(["..KKKK..", ".KdaafK.", ".KdeefK.", "KccdeefK"], x, y, REEF)


def waypoint_tide(f=None):
    """A harbour lantern gone green, wired against the waves, on a coral block; salt runs off the dish
    and a strand of weed hangs where the last tide left it."""
    lit = f is not None
    s = Spr(32, 48)
    metal = BRASS if lit else TARNISH
    green = {"f": VERD[1], "g": VERD[2], "h": VERD[3], "i": VERD[4]} if lit else \
        {"f": VERD[0], "g": VERD[1], "h": VERD[2], "i": VERD[3]}
    s.stamp([
        "KKKKKKKKKKKKKK",
        "K122333333344K",
        "K122333333344K",
        "K122333333344K",
        "KK12333333344K",
        "K122333333344K",
        "K122333333344K",
        "K122333333344K",
        "K112233333334K",
        "K111222222233K"], 9, 30, REEF)
    s.stamp([
        "..KKKKKKKKKKKKKKKKKKKKKK..",
        ".KffffeefffffffeeffffffKK.",
        "KeeddeeddeeeeeddddeeeeeedK",
        "K3dd33dd33dd3333d333dd34dK",
        "K222332222333332233333344K",
        "K111122221111222222112223K",
        ".KKKKKKKKKKKKKKKKKKKKKKKK."], 3, 40, REEF)
    rune(s, lit, CORAL[1])
    outer = s.blob([(16, 6), (21, 7.4), (24.4, 11), (24.6, 15.6), (26.6, 20), (26.4, 25), (5.6, 25), (5.4, 20), (7.4, 15.6), (7.6, 11), (11, 7.4)])
    outer = outer & s.rect(0, 0, 31, 24)
    inner = R.shift(outer, 2, 0) & R.shift(outer, -2, 0) & R.shift(outer, 0, 2) & ~s.rect(0, 0, 31, 8)
    if lit:
        flame(s, 16, 25, 14.6, f, FLAME, 1.2)
    cage(s, outer, inner, green["g"], green["h"])
    s.put(s.rect(8, 15, 23, 15) & inner, green["g"])
    s.stamp([
        "....KKKK....",
        "...KhhiiK...",
        "...KgKKhK...",
        "KKKKgKKhKKKK",
        "KgghhhhhhiiK",
        "KffggggghhhK",
        "KKKKKKKKKKKK"], 10, 1, {"K": INK, **green})
    s.stamp([
        "KKKKKKKKKKKKKKKKKKKKKK",
        "KhhhhhhhhhhhhhiiiiiiiK",
        "KgggggggggggggghhhhhhK",
        "KKKffffffffffffffffKKK",
        "...KKKKKKKKKKKKKKKK..."], 5, 24, {"K": INK, **metal})
    s.stamp([                               # salt: a crust on the rim that drips
        "eeffff..",
        "deeeeffe",
        "KdeKKdeK",
        ".Kd.KdK.",
        "..K..K.."], 19, 26, REEF)
    s.stamp([                               # weed over the rim, down past the step
        ".KKKK.",
        "KqrssK",
        "KqrsK.",
        ".KrsK.",
        ".KqrsK",
        "..KrsK",
        ".KqrK.",
        "KqrsK.",
        "KqrK..",
        "KqsrK.",
        ".KqrsK",
        "..KqrK",
        ".KqrK.",
        ".KqK..",
        "..K..."], 4, 25, REEF)
    barnacle(s, 23, 37)
    coals(s, lit, f)
    return grounded(calm(s))


def signpost_tide():
    """A ship's plank on a tarred pile bound with rope: salt along the top, barnacles, weed on its tail."""
    s = Spr(32)
    s.stamp([".KKKKKKKK.", ".KeeffffK.", ".KddeeefK.", *[".K122334K."] * 24], 11, 5, keyed(TAR, SALT))
    s.stamp(["KKKKKKKKKK", "K12334445K", "K11223334K", "KKKKKKKKKK", "K12334445K", "K11223334K", "KKKKKKKKKK"], 11, 22, keyed(HAWSER))
    board = s.poly([(2, 9), (23, 9), (30, 15), (23, 21), (2, 21), (6, 15)])
    ring(s, board)
    wood = TAR
    s.put(board, wood[3])
    s.put(board & s.rect(0, 0, 31, 14), wood[4])
    s.put(board & s.rect(0, 15, 31, 15), wood[1])
    s.put(board & s.rect(0, 20, 31, 21), wood[2])
    s.put(s.rect(9, 12, 20, 12) | s.rect(9, 18, 17, 18), wood[1])
    s.stamp([
        "..ffffff..fffffff.....",
        "eeeeeeeeffeeeeeeeffff.",
        "ddeeddddeeddd.ddeeedde",
        "..dd....dd......dd...."], 2, 8, REEF)
    barnacle(s, 17, 18)
    s.stamp([
        "KKKKK.",
        "KqrssK",
        "KqrsK.",
        "KqrK..",
        ".KrsK.",
        ".KqrsK",
        "..KqrK",
        ".KqrK.",
        ".KqK..",
        "..K..."], 3, 17, REEF)
    s.stamp([                               # a knob of coral took root at the foot
        "..KKK..",
        ".K445K.",
        "K33444K",
        "K12334K"], 20, 28, REEF)
    return calm(s)


# --- the Plumbless -----------------------------------------------------------------------------
SQUARE = keyed(NIGHT, EDGE, PEWTER)


def waypoint_dusk(f=None):
    """A street lamp turned over, so its glass is wide above and narrow below, on dressed blocks. The bob at
    its side hangs dead straight while the lamp burns and lies on the step while it doesn't."""
    lit = f is not None
    s = Spr(32, 48)
    lead = dict(zip("fghi", PEWTER[1:5] if lit else PEWTER[0:4]), K=INK)
    s.stamp([
        "KKKKKKKKKKKKKK",
        "K222333333344K",
        "K122333333334K",
        "K122333333334K",
        "K122333333334K",
        "K122333333334K",
        "K122333333334K",
        "K122333333334K",
        "K112222222223K",
        "K111111111112K"], 9, 30, SQUARE)
    s.stamp([
        "KKKKKKKKKKKKKKKKKKKKKKKKKK",
        "KdeeeeeeeeeeeeeeeeeeeeeefK",
        "KbbbbbbbbbbbbbbbbbbbbbbbcK",
        "K222222223333333322222333K",
        "K222222213333333312222333K",
        "K111111111222222211111222K",
        "KKKKKKKKKKKKKKKKKKKKKKKKKK"], 3, 40, SQUARE)
    rune(s, lit, NIGHT[1], y=33)
    outer = s.poly([(4.6, 7), (27.4, 7), (24.6, 25), (7.4, 25)])
    inner = s.poly([(7, 9), (25, 9), (22.6, 25), (9.4, 25)])
    if lit:
        flame(s, 16, 25, 14.6, f, FLAME, 1.2)
    cage(s, outer, inner, lead["g"], lead["h"])
    s.stamp([
        "......KKKKKKKKK......",
        "......KgKKKKKhK......",
        "......KgK...KhK......",
        ".KKKKKKKKKKKKKKKKKKK.",
        "KhhhhhhhhiiiiiiiiiiiK",
        "KgggggggghhhhhhhhhhhK",
        "KffffffffffffffffgggK",
        "KKKKKKKKKKKKKKKKKKKKK"], 5, 1, lead)
    s.stamp([
        "KKKKKKKKKKKKKKKKKKKKKK",
        "KhhhhhhhhhhhhhiiiiiiiK",
        "KgggggggggggggghhhhhhK",
        "KKKffffffffffffffffKKK",
        "...KKKKKKKKKKKKKKKK..."], 5, 24, lead)
    if lit:
        s.put(s.rect(25, 28, 27, 32) & ~s.alpha, INK)
        s.put(s.rect(26, 28, 26, 32), LINE[4])
        bob(s, 26.5, 32, 5.6, 8, band=BLOOD[3])
    else:
        q = [(26, 28), (28, 31), (28, 35), (25, 37), (26, 39)]
        m = s.line(*q)
        s.put(R.dilate(m) & ~s.alpha, INK)
        s.put(m, LINE[2])
        lying = s.poly([(24, 36), (26, 35), (29, 36.4), (29, 39), (26, 40), (24, 39)])
        s.solid(lying, PEWTER, tones=(1, 2, 3), radius=2)
    coals(s, lit, f)
    return grounded(calm(s))


def signpost_dusk():
    """The board hangs from an iron arm on two short lines, level to a hair; a square slate post."""
    s = Spr(32)
    s.stamp([
        ".KKKK.",
        "KqrssK",
        "KKKKKK",
        *["K2344K"] * 23,
        "KdeefK",
        "K2344K",
        "K2334K",
        "K1223K",
        "KKKKKK"], 3, 1, SQUARE)
    s.stamp(["KKKKKKKKKKKKKKKKKKKKK.", "KsssssssssssssssssssrK", "KqqqqqqqqqqqqqqqqqqqqK", "KKKKKKKKKKKKKKKKKKKKK."], 7, 3, SQUARE)
    s.put(s.line((9, 12), (14, 7)), PEWTER[2])
    for x in (12, 24):
        s.put(s.rect(x - 1, 7, x + 1, 11), INK)
        s.put(s.rect(x, 6, x, 11), LINE[4])
    board = s.poly([(5, 11), (24, 11), (30.4, 16.5), (24, 22), (5, 22)])
    ring(s, board)
    s.put(board, NIGHT[3])
    s.put(board & s.rect(0, 0, 31, 15), NIGHT[4])
    s.put(board & s.rect(0, 0, 31, 11), EDGE[4])
    s.put(board & s.rect(0, 12, 31, 12), EDGE[2])
    s.put(board & s.rect(0, 21, 31, 22), NIGHT[2])
    s.put(s.rect(11, 15, 22, 15) | s.rect(11, 18, 18, 18), NIGHT[1])
    seal(s, 8, 17, 2.0)
    s.stamp(["KKKKKKKKKK", "KeeeeeeffK", "K22233333K"], 1, 29, SQUARE)
    return calm(s)


# --- checkpoint shrines ----------------------------------------------------------------------
def runes(s, lit, cold):
    """The two marks of a shrine: the cup on the neck, the eye on the stone under it."""
    rune(s, lit, cold, 13, 25, RUNE_CUP)
    rune(s, lit, cold, 13, 33)


def bowl(s, lit, f, metal, rim=None):
    """The votive bowl and what burns in it; `rim`: tones of the lip if it is of another metal."""
    s.stamp([
        "KKKKKKKKKKKKKKKKKKKKKKKK",
        "KHHHHHHHHHHHHHHIIIIIIIIK",
        "KGGGGGGGGGGGGGGGGGHHHHHK",
        ".KKffffggggggggggghhhKK.",
        "...KffffffffffffffffK...",
        "....KKKKKKKKKKKKKKKK...."], 4, 17, {"K": INK, **metal, **{k.upper(): v for k, v in (rim or metal).items()}})
    if lit:
        s.put(s.rect(7, 17, 24, 17), TEAL[4])
        s.put(s.rect(8, 18, 23, 18), GOLD[5])
    else:
        s.stamp(["...1111...", ".11112211."], 11, 16, {"1": STONE[0], "2": STONE[1]})


def votive(s, lit, f):
    """The fire comes last: nothing that grew on the bowl may cover it."""
    if lit:
        flame(s, 16, 18, 14.6, f, TEAL[2:6], 1.45)
        halo(s, 16, 12.5, 14, 12.5, f, (*TEAL[3][:3], 56), (*TEAL[4][:3], 84))
    return grounded(calm(s))


def shrine_crystal(f=None):
    """Two quartz drums cut to six sides on a frosted step; ice hangs from the bowl, shards crowd the foot."""
    lit = f is not None
    s = Spr(32, 48)
    s.stamp([
        "KKKKKKKKKKKK",
        "K1122222334K",
        "K1122222334K",
        "K1122222334K",
        "K1122222334K",
        "K1122222334K",
        "K1122222334K",
        "K1111222233K",
        "K0111112222K"], 10, 22, ICE)
    s.stamp([
        "KKKKKKKKKKKKKK",
        "KdeeeeeeeeeffK",
        "K112222222334K",
        "K112222222334K",
        "K112222222334K",
        "K112222222334K",
        "K112222222334K",
        "K111122222233K",
        "K011111122222K"], 9, 31, ICE)
    s.stamp([
        "...KKKKKKKKKKKKKKKKKKKK...",
        "..KeeeeeeeeeeeeeeeeeeffK..",
        ".KKddddeddddddeedddddedKK.",
        "KttsdcsssdcsssscdsssdcttuK",
        "KrrrrcrrrrrrrrrrcrrrrrsstK",
        "KqqqqqqqqqqqqqqqqqqqrrrrsK",
        ".KKKKKKKKKKKKKKKKKKKKKKKK."], 3, 40, ICE)
    shard(s, 5.6, 45, 2.0, 10, -1.8, FROST)
    shard(s, 25.4, 45, 2.2, 13, 2.0, FROST)
    shard(s, 22.4, 45, 1.7, 6, -0.4, FROST)
    runes(s, lit, QUARTZ[0])
    bowl(s, lit, f, BRASS if lit else TARNISH)
    s.stamp([
        "KccdK.........KdKcdK",
        ".KcdK.........KdKcdK",
        ".KcdK..........K.KdK",
        "..KdK............KdK",
        "..KdK.............K.",
        "...K................"], 6, 21, ICE)
    s.stamp(["eeffff", "deeeef", ".de.d."], 5, 18, ICE)
    return votive(s, lit, f)


def shrine_foundry(f=None):
    """A crucible on a cast stand: an iron neck between brass flanges, a riveted block, ash against the step."""
    lit = f is not None
    s = Spr(32, 48)
    metal = BRASS if lit else TARNISH
    s.stamp([
        "KKKKKKKKKKKK",
        "KqrrrrrrsstK",
        "KKKKKKKKKKKK",
        "KabbccccccdK",
        "KabbccccccdK",
        "KabbccccccdK",
        "KabbccccccdK",
        "KabbccccccdK",
        "KabbbbbbbccK"], 10, 22, FORGE)
    s.stamp([
        "KKKKKKKKKKKKKK",
        "KqrrrrrrrrsssK",
        "KabccccccccddK",
        "KabccccccccddK",
        "KabccccccccddK",
        "KabccccccccddK",
        "KabccccccccddK",
        "KabbbbbbbbbccK",
        "KqqrrrrrrrrrsK"], 9, 31, FORGE)
    s.stamp([
        "....KKKKKKKKKKKKKKKKKK....",
        "...K444444444444444555K...",
        "...K333323333333233333K...",
        ".KKKKKKKKKKKKKKKKKKKKKKKK.",
        "K344444144444441444444455K",
        "K223333133333331333333344K",
        "KKKKKKKKKKKKKKKKKKKKKKKKKK"], 3, 40, FORGE)
    runes(s, lit, IRON[0])
    s.stamp([                               # the feed pipe: out of the step, a bend, into the bowl
        ".KrsK.",
        ".KrsK.",
        ".KrsK.",
        "KKKKKK",
        "KqrstK",
        "KKKKKK",
        ".KrsK.",
        ".KrsK.",
        ".KrsK.",
        ".KrsK.",
        ".KrsK.",
        ".KrsK.",
        ".KrsK.",
        ".KrsK.",
        ".KrsK.",
        ".KrsK.",
        "KKKKKK",
        "KqrstK",
        "KKKKKK"], 23, 22, FORGE)
    bowl(s, lit, f, {"f": IRON[1], "g": IRON[2], "h": IRON[3], "i": IRON[4]}, metal)
    s.stamp(["GGGG..", "HGGHG.", ".HG.H.", "..H..."], 5, 18, {"G": ASH[0], "H": ASH[1]})     # soot over the lip
    s.stamp([
        "...KKKK......",
        ".KKJJJIKKK...",
        "KJJJIIIIIIKK.",
        "KIIIHHHHHHHHK",
        "KKKKKKKKKKKKK"], 2, 42, FORGE)
    return votive(s, lit, f)


def shrine_gale(f=None):
    """Sandstone the wind has eaten at the neck; a rose cloth is tied under the bowl and lifts when it burns."""
    lit = f is not None
    s = Spr(32, 48)
    s.stamp([
        "KKKKKKKKKKKK",
        "K1223333344K",
        "KK122333344K",
        ".K122333344K",
        ".K122333344K",
        ".K122333344K",
        ".K122333344K",
        "KK122333344K",
        "K1122222233K"], 10, 22, WIND)
    s.stamp([
        "KKKKKKKKKKKKKK",
        "K233333333444K",
        "K122333333344K",
        "KK12333333344K",
        ".K12333333344K",
        ".K12333333344K",
        "KK12333333344K",
        "K122222222334K",
        "K111222222223K"], 9, 31, WIND)
    s.stamp([
        "......KKKKKKKKKKKKKKKK....",
        "...KKK3334444444444444KK..",
        "..K111122222222222222222K.",
        ".KKKKKKKKKKKKKKKKKKKKKKKKK",
        "K23334444444444444444444K.",
        "K1111222222222222222222KK.",
        "KKKKKKKKKKKKKKKKKKKKKKKK.."], 3, 40, WIND)
    runes(s, lit, SAND[1])
    if lit:
        ph = f / 6
        ang = [18 + 34 * kit.sin(6.2832 * (ph - i * .3)) * (.3 + .25 * i) for i in range(3)]
        ribbon(s, 21, 24.5, ang, 3.0, 2.6, 2.1, ROSE, fork=2.2, tones=(2, 3, 4))
    else:
        ribbon(s, 22, 24, [70, 88, 92, 90], 2.9, 1.9, 1.7, ROSE, tones=(2, 3, 4))
    bowl(s, lit, f, BRASS if lit else TARNISH)
    s.stamp([
        "KKKKKKKKKKKKKKK",
        "KqrrrrrrrsssttK",
        "KKKKKKKKKKKKKKK"], 9, 22, WIND)
    s.stamp([".....d..", ".d..dd..", ".dc.dc.d", "bccbccdc", "bbcbbccb"], 2, 41, WIND)
    s.stamp([".d..", "dd.d", "ccdc"], 22, 43, WIND)
    return votive(s, lit, f)


def shrine_tide(f=None):
    """Coral blocks that stood under water: a green bowl crusted with salt, weed over its lip, barnacles."""
    lit = f is not None
    s = Spr(32, 48)
    v = VERD[1:5] if lit else VERD[0:4]
    s.stamp([
        "KKKKKKKKKKKK",
        "K1223333344K",
        "K1223333344K",
        "K1223333344K",
        "K1223333344K",
        "KK123333344K",
        "K1223333344K",
        "K1122333334K",
        "K1112222223K"], 10, 22, REEF)
    s.stamp([
        "KKKKKKKKKKKKKK",
        "K223333333444K",
        "K122333333344K",
        "K122333333344K",
        "K122333333344K",
        "K122333333344K",
        "K122333333344K",
        "K112233333334K",
        "K111222222233K"], 9, 31, REEF)
    s.stamp([
        "..KKKKKKKKKKKKKKKKKKKKKK..",
        ".KffffeefffffffeeffffffKK.",
        "KeeddeeddeeeeeddddeeeeeedK",
        "K3dd33dd33dd3333d333dd34dK",
        "K222332222333332233333344K",
        "K111122221111222222112223K",
        ".KKKKKKKKKKKKKKKKKKKKKKKK."], 3, 40, REEF)
    runes(s, lit, CORAL[1])
    bowl(s, lit, f, dict(zip("fghi", v)), BRASS if lit else TARNISH)
    s.stamp([
        "eeffff..",
        "deeeeffe",
        "KdeKKdeK",
        ".Kd.KdK.",
        "..K..K.."], 18, 19, REEF)
    s.stamp([
        ".KKKK.",
        "KqrssK",
        "KqrsK.",
        ".KrsK.",
        ".KqrsK",
        "..KrsK",
        ".KqrK.",
        "KqrsK.",
        "KqrK..",
        "KqsrK.",
        ".KqrsK",
        "..KqrK",
        ".KqrK.",
        ".KqK..",
        "..K..."], 4, 18, REEF)
    barnacle(s, 22, 37)
    return votive(s, lit, f)


def shrine_dusk(f=None):
    """Dressed blocks set to the hair under a pewter bowl; two bobs hang from its lip, straight as rules
    while it burns, slack on the step while it doesn't."""
    lit = f is not None
    s = Spr(32, 48)
    s.stamp([
        "KKKKKKKKKKKK",
        "KqrrrrrssstK",
        "KKKKKKKKKKKK",
        "K2333333344K",
        "K1233333334K",
        "K1233333334K",
        "K1233333334K",
        "K1233333334K",
        "K1122222223K"], 10, 22, SQUARE)
    s.stamp([
        "KKKKKKKKKKKKKK",
        "KdeeeeeeeeeefK",
        "K223333333344K",
        "K123333333334K",
        "K123333333334K",
        "K123333333334K",
        "K123333333334K",
        "K112222222223K",
        "K111111111112K"], 9, 31, SQUARE)
    s.stamp([
        "...KKKKKKKKKKKKKKKKKKKK...",
        "...KdeeeeeeeeeeeeeeeefK...",
        "...K222223333333222233K...",
        "KKKKKKKKKKKKKKKKKKKKKKKKKK",
        "KdeeeeeeeeeeeeeeeeeeeeeefK",
        "K222222223333333322222333K",
        "KKKKKKKKKKKKKKKKKKKKKKKKKK"], 3, 40, SQUARE)
    runes(s, lit, NIGHT[1])
    for x, side in ((6, -1), (25, 1)):
        if lit:
            s.put(s.rect(x - 1, 22, x + 1, 32) & ~s.alpha, INK)
            s.put(s.rect(x, 21, x, 32), LINE[4])
            bob(s, x + .5, 32, 5.2, 8, band=BLOOD[3])
        else:
            m = s.line((x, 21), (x + side, 26), (x + side, 32), (x, 36))
            s.put(R.dilate(m) & ~s.alpha, INK)
            s.put(m, LINE[2])
            s.solid(s.poly([(x - 2.4, 37), (x, 35.4), (x + 2.8, 37), (x + 2.4, 39.6), (x - 2, 39.6)]), PEWTER, tones=(1, 2, 3), radius=2)
    bowl(s, lit, f, dict(zip("fghi", PEWTER[1:5] if lit else PEWTER[0:4])), BRASS if lit else TARNISH)
    return votive(s, lit, f)


def beacon(draw):
    return lambda: {"dormant": [draw()], "lit": [draw(f) for f in range(6)]}


def altar(draw):
    return lambda: {"inactive": [draw()], "active": [draw(f) for f in range(6)]}


def board(draw):
    return lambda: {"idle": [draw()]}


PROPS = {
    "signpost_crystal": board(signpost_crystal), "waypoint_crystal": beacon(waypoint_crystal),
    "signpost_foundry": board(signpost_foundry), "waypoint_foundry": beacon(waypoint_foundry),
    "signpost_gale": board(signpost_gale), "waypoint_gale": beacon(waypoint_gale),
    "signpost_tide": board(signpost_tide), "waypoint_tide": beacon(waypoint_tide),
    "signpost_dusk": board(signpost_dusk), "waypoint_dusk": beacon(waypoint_dusk),
    "checkpoint_shrine_crystal": altar(shrine_crystal), "checkpoint_shrine_foundry": altar(shrine_foundry),
    "checkpoint_shrine_gale": altar(shrine_gale), "checkpoint_shrine_tide": altar(shrine_tide),
    "checkpoint_shrine_dusk": altar(shrine_dusk),
}
