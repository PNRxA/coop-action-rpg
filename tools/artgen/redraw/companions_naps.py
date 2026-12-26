"""The pets asleep, breathing in and out: `lodgings/naps.png` (in their owner's room, one row of two frames
each in catalogue order, cosmetics.json `num`) and the `sleep` row of their own sheets. They lie on row 14
(the cushion is drawn apart); the ones with a light have turned it down (`companions_kit.LOW`).
"""
from __future__ import annotations

from artkit import hx
from redraw.companions_kit import CELL, LOW, pet, worn

DOZE = {"Z": hx("b4a6cc"), "z": hx("7d6f9c")}                       # the little sleep curls, in every key
CURL_IN = ["ZZ.", ".Z.", ".ZZ"]
CURL_OUT = ["zz", ".z"]


def nap(art, swell, head, neck, puff=None, low=None, skip=""):
    """(breathing out, breathing in): as drawn, and with row `swell` doubled, so the back rises by a
    pixel. head, neck, skip: the anchors as in `worn`. low: {letter: the duller one it takes}."""
    dull = str.maketrans(low or {})
    art = [row.translate(dull) for row in art]
    full = art[:swell] + [art[swell]] + art[swell:]
    puffs = ([(CURL_OUT, puff[0], puff[1] + 1)], [(CURL_IN, puff[0], puff[1] - 1)]) if puff else ((), ())
    return worn([pet([(rows, 2, CELL - 1 - len(rows))], loose) for rows, loose in ((art, puffs[0]), (full, puffs[1]))],
                [head, (head[0], head[1] - 1) if isinstance(head, tuple) else head], [neck, neck], skip)


NAPS = {
    # wings folded over the back like a blanket
    "glow_moth": nap([
        "..333...ff..",
        ".344433..f..",
        "2444443cddd.",
        "244s444ddddd",
        "2444443dKKKd",
        "2334433cdddd",
        ".oyo2bbbccc.",
        ".XoX.aabbb.."], 2, 11, (8, 11), low=LOW, skip="f"),
    # nothing but the lid, a claw and two shut eyes under the rim
    "potlid_crab": nap([
        ".....hh.....",
        ".....gg.....",
        "...223344...",
        "..22333334..",
        ".2222333334.",
        ".1111111111.",
        "bbcKKcKKcdd.",
        "bbbbccccccdd"], 4, 8, (11, 10)),
    # a dim coal in its own little heap of ash
    "spark": nap([
        "....334.....",
        "...233344...",
        "..22333r34..",
        "..12rror33..",
        ".b11r22233b.",
        "bbcb1122bccb",
        "abbbccbbbbba"], 1, 7, (7, 11), low={"r": "x", "o": "r"}),
    # sunk into itself, the sprouts hang
    "moss_sprite": nap([
        "..33....33..",
        ".3.334443.3.",
        "5.23344444.5",
        "w.23334444.w",
        ".22nnnnnnn3.",
        ".12nKKnKKn2.",
        "112nnnnnnn22",
        ".1112222221."], 3, 8, (8, 13), (12, 2), {"K": "k", "5": "3", "w": "4"}),
    # the bell has settled over its arms
    "lantern_jelly": nap([
        "....3444....",
        "..33344455..",
        ".333ww44455.",
        ".233yy444444",
        "2233oo444443",
        "222333333333",
        "122222333332",
        "3.21.2.12.23"], 2, 8, (10, 11), low=LOW),
    # drawn into the shell, eyes in
    "pebble_snail": nap([
        "..3444......",
        ".334455.....",
        "33111444....",
        "23122144.dd.",
        "23131134dddd",
        "22133313dKKd",
        "12211133cddd",
        "bccccccccddb"], 1, 11, (8, 11), (11, 5)),
    # flat on its belly, chin down, the coal on its tail gone dull
    "ember_newt": nap([
        "....333.444.",
        "...33r334444",
        "cc.33333KK34",
        "cc2233r33333",
        ".21112222333",
        "..33...33..."], 1, 11, (7, 10), low={"r": "c"}),
    # wrapped in its own wings
    "ink_bat": nap([
        "...2....3...",
        "...23..34...",
        "...233344...",
        "..23333344..",
        "..2KK3KK34..",
        ".3223t33224.",
        ".32233332244",
        ".22122221224",
        "..111221112."], 6, 8, (8, 11), (12, 3)),
    # rolled up into its own tail
    "breath_wisp": nap([
        "......44....",
        ".....4..4...",
        "...3344.....",
        "..33445554..",
        ".33445555554",
        "2t34455nn5nn",
        "t23344555554",
        "211112233344",
        ".2233332211."], 3, (7, 7), (6, 11), low={"5": "4", "4": "6"}),
    # draped over the cushion like a cloth
    "fathom_ray": nap([
        "....23344...",
        "..122333344.",
        ".1223yy33334",
        ".122ywwy3KK3",
        "11223yy33333",
        "1.122333333.",
        "q..1122223.2",
        "qqpp.111..11"], 1, 11, (9, 11), low=LOW),
    # the bubble has settled, the flame is down to its pilot light
    "drowned_wisp": nap([
        "....33444...",
        "..332222W44.",
        ".32222222W44",
        "322222222224",
        "3222ffff2224",
        "322fFFFFf223",
        "312fFeFeF223",
        ".33333333333"], 2, 8, (6, 10), low={"f": "x", "F": "X"}),
    # the skiff turned over for the night, the crab under it, the light in the gap
    "ferry_crab": nap([
        "...uuuuvv...",
        "..tgggGGGu..",
        ".tuuuuuuuvv.",
        "ttttttttuuuu",
        ".assssssssF.",
        "abcKKcKKcFFf",
        "aabbbccccbbb"], 1, 5, (11, 9), low={"f": "x", "F": "X"}),
    # melted down flat, the flame no more than a bead
    "wickling": nap([
        ".....XX.....",
        ".....Xo.....",
        "......k.....",
        "...344553...",
        "..33455444..",
        ".2334444444.",
        ".23KK44KK44.",
        "223p4444p443",
        "222333333333"], 4, (4, 10), (8, 13), low={"5": "4"}),
    # rolled up under its loaf, nose in its tail
    "crumb_mouse": nap([
        "....3344....",
        "..33544544..",
        ".2333554444.",
        ".2233553344.",
        "2225334533cc",
        "122222233cpd",
        "qbbbbbccKKdd",
        ".qqqqqqqqccp"], 1, 12, (7, 11), (12, 3)),
    # nothing out but the shut eyes: the pad is the blanket
    "lily_hopper": nap([
        ".....r......",
        "....qrr.....",
        "...2qrr44...",
        ".2233333444.",
        "222331333344",
        "111bb222ccd1",
        ".bKKcccKKcd.",
        "aabbcccccccd"], 3, 10, (6, 11), (12, 3)),
    # all feathers, the lamp set down beside it
    "vigil_owl": nap([
        "..2.....4...",
        "..2333344...",
        ".223333344..",
        ".2ddd3ddd3..",
        ".2KKdeKKd3GG",
        "22ddceed33yG",
        "122cc3cc3goG",
        ".12223333.gg"], 2, 7, (7, 12), low=LOW),
    # drawn in, spines down
    "geode_urchin": nap([
        "...b..c..d..",
        "...b233c.d..",
        "bb.23333cc.d",
        ".b2233cddcd.",
        "..223cddddc.",
        "b122bKKdKKc.",
        ".b112bcddcc.",
        "..111bbbccc."], 3, 6, (9, 13), (12, 2), {"e": "d", "d": "c"}, "bcd"),
    # come apart into its stones, the lamp set down against them
    "lamp_bearer": nap([
        "..23344.....",
        ".1223334.GG.",
        ".#######GGGG",
        "23333344goyG",
        "12233334oyyo",
        "12222333KyyK",
        "01122223goyG",
        "34##22##gGGG"], 0, 12, (6, 11), low=LOW),
    # run down: the key has stopped, the seam is almost dark
    "rivet_beetle": nap([
        "..gGGG......",
        "..g.GG......",
        "...gG344....",
        "..23544544..",
        ".223333444..",
        "2253333354c.",
        "122233333ccc",
        "XooyyyyooKKc",
        ".bb.bb.bbbbb"], 3, 13, (8, 10), low=LOW),
    # a ball of down with a tail in it
    "thistle_wren": nap([
        ".......q.r..",
        "23....pqr...",
        "23..3333q...",
        "12.2333344..",
        ".122333KK4..",
        "1222bbbb4ee.",
        "12222bbccc..",
        ".1122bbbbc.."], 3, 8, (7, 12), (12, 3), skip="pqr"),
    # the beam laid across its knees, one pan for a pillow
    "pennyweight": nap([
        "......F.....",
        ".....fFf....",
        "....2334....",
        "...223444...",
        "...233334...",
        "q..23KK4KK..",
        "bbbccccccddd",
        "tuv.12233tuv"], 3, (8, 8), (8, 13), (13, 2), LOW | {"F": "X", "f": "x"}),
    # come down flat with the line wound round it
    "kiteling": nap([
        "......55....",
        "....34P55...",
        "..3334P4555.",
        ".33334P44KK5",
        "ppppppPKKPPP",
        ".bbbbbpccxd.",
        "...bbqqqqR..",
        "rRqqq.pc.rq."], 2, 9, (8, 12), (12, 2)),
    # run out over the cushion, the rest of it wound round the button
    "ravel": nap([
        "...44255....",
        "..4424455...",
        ".442444455..",
        ".424KKKK45..",
        ".244rRRW42..",
        "2433444423..",
        "3.1222233.44",
        ".444422244.3"], 2, 8, (8, 13), (11, 4)),
    # legs tucked in, fringe on the floor: a cushion, for once
    "tuffet": nap([
        "...55s55....",
        ".444s4B4s55.",
        "34s444s444s5",
        "3s4444s4444s",
        "33s3KK3KKs44",
        "qrqrrqrrqrrr",
        ".q.r.q.r.q.r"], 2, 9, (8, 13), (12, 3), skip="B"),
    # turned right down, its shade pulled over its eyes
    "nightlight": nap([
        ".....rq.....",
        "...qrrrrt...",
        "..pqqrrrtt..",
        "..phyooyHH..",
        "..ghKKgKKH..",
        "..pggyygHq..",
        ".ppqqrrrttt."], 2, 8, (8, 13), (12, 2), low=LOW | {"g": "x", "h": "x", "H": "X", "o": "x", "y": "X", "w": "o"}, skip="r") ,
}
