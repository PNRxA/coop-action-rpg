"""Plants, trophies and the pieces that do something: mirror, mannequin, racks, companion bed, music box."""
from __future__ import annotations

import artkit as kit
from artkit import BONE, EMBER, GOLD, INK, MOSS, NAVY, SLATE, STEEL, STONE, TEAL, VIOLET, WOOD, Spr
from redraw.furnish_lights import FKEY, edge, ink
from redraw.furnish_wall import OAK, picture_frame
from redraw.hub_furniture import ROSE
from redraw.hub_stations import CLAY, KEY, PAPER, PLUM, beam, fire, post, slab

R = kit.R


# --- plants ----------------------------------------------------------------------------------
POT = [                                     # 12 x 8; a: dark, b, c, d: light
    "KKKKKKKKKKKK",
    "KbccccccddcK",
    "KabbbbbbbbbK",
    ".KKKKKKKKKK.",
    ".KabbbbbccK.",
    ".KaabbbbccK.",
    "..KaabbbcK..",
    "..KKKKKKKK..",
]


def pot(s, x, y, ramp, lo=1):
    """A flower pot with a thick rim; (x, y) is its upper left corner."""
    s.stamp(POT, x, y, {"K": INK, "a": ramp[lo], "b": ramp[lo + 1], "c": ramp[lo + 2], "d": ramp[lo + 3]})


def potted_fern():
    """Broad fronds that arch over a clay pot; the newest is still rolled up."""
    s = Spr(16, 24)
    s.stamp([
        "......KKK.......",
        ".KKK.KcddK.KKK..",
        "KbccKKdKKdKcddK.",
        "KabbcKcdKdKccbdK",
        ".KKabcKKKdcKKacK",
        ".KKKabKKcdcKKKK.",
        "KcddKKbKcdKKcddK",
        "KdccddKKcKKddccd",
        "KcbbccdKcKdccbbK",
        "KbKKbbcdcdccbKbK",
        "KbK.KabccccbaKaK",
        ".K.KKKabccbKKKK.",
        "..KcdKKbcKKcdK..",
        ".KbccddbccdccbK.",
        ".KabKbbbcbbKabK.",
        "..KKKabbbbaKKK..",
    ], 0, 0, FKEY)
    pot(s, 2, 16, CLAY)
    return s


BELL = [                                    # a cap that nods: 8 x 7
    "..KKKK..",
    ".KbccdK.",
    ".KbccdK.",
    "KabbccdK",
    "KabbccdK",
    "KKaKbKKK",
    "..KgiK..",
]
BELL_S = [".KKKK.", "KbccdK", "KbbcdK", "KabccK", "KKKKKK", ".KhK.."]


def potted_bellcaps():
    """Violet bells on bent stalks, each with a gold clapper."""
    s = Spr(16, 24)
    key = {**KEY, "a": VIOLET[1], "b": VIOLET[2], "c": VIOLET[3], "d": VIOLET[4]}
    for pts in ([(7, 17), (6, 8), (7.4, 2.6), (11.4, 3)], [(8, 17), (7, 13), (4, 9.6), (3, 11)]):
        m = s.limb(kit.spline(pts, closed=False, steps=5), .9)
        ink(s, m)
        s.put(m, BONE[2])
        s.put(edge(m, 0, -1) | edge(m, 1, 0), BONE[3])
    s.stamp(BELL, 8, 3, key)
    s.stamp(BELL_S, 0, 9, key)
    s.stamp([".KKK.", "KbcdK", "KbccK", "KabcK"], 9, 13, key)
    pot(s, 2, 16, NAVY)
    return s


def glowcap_pot():
    """Three teal caps in a dark pot; their gills light the stalks and the rim."""
    s = Spr(16, 24)
    s.stamp([
        "....KKKKKK......",
        "..KKIIJJJJKK....",
        ".KHIIJWWJJJIK...",
        "KHHIIIIJJJIIJK..",
        "KHHIIIIIIIIIIK..",
        "KKWWWWWWWWWWKK..",
        ".KKKKNWNKKKKKK..",
        "....KQOK.KIJJKK.",
        "....KQOKKHIJJJIK",
        ".KKKKNOKKHIIIIIK",
        "KIJJKNOKKKWWWWKK",
        "KIIJIKOKKKKNOKK.",
        "KWWWWKOKKKKNOK..",
        "KKNOKKNOK.KNOK..",
        "..KNOKNOK.KNOK..",
        "..KNOKNOKKNOK...",
    ], 0, 0, FKEY)
    pot(s, 2, 16, STONE)
    s.put(s.rect(5, 17, 10, 17), TEAL[4])
    return s


def flower_pot():
    """One brave rose, its head held high."""
    s = Spr(8, 24)
    s.stamp([
        "..KKKK..",
        ".K%&&%K.",
        "K$%$&&%K",
        "K$%$$&%K",
        "K$$%%%$K",
        ".K$$$$K.",
        "..KbcK..",
        "...KcK..",
        "...KcKK.",
        ".KKKcdcK",
        "KcdKccK.",
        "KbccbK..",
        ".KKbcK..",
        "...KcK..",
        "...KcK..",
        "...KbK..",
        "KKKKKKKK",
        "KCDDDEEK",
        "KBCCCCDK",
        "KKKKKKKK",
        ".KBCCDK.",
        ".KBCCDK.",
        ".KBBCCK.",
        ".KKKKKK.",
    ], 0, 0, FKEY)
    return s


def little_tree():
    """A round-headed tree in a square tub, one apple to its name."""
    s = Spr(24, 32)
    trunk = s.limb([(12, 24), (11.4, 19), (12.4, 13)], 1.5, 1.2)
    ink(s, trunk | s.limb([(12, 18), (16, 13)], 1.0))
    s.put(s.limb([(12, 18), (16, 13)], 1.0), WOOD[2])
    s.put(trunk, WOOD[2])
    s.put(edge(trunk, 1, 0), WOOD[4])
    clumps = [s.blob(p) for p in (
        [(1.5, 12), (2.6, 8), (7, 6.6), (11, 9), (11, 14), (6, 16.4), (2.6, 15)],
        [(12, 9), (17, 6.6), (21.4, 8.6), (22.4, 13), (19.6, 16), (14, 16)],
        [(5.6, 8), (7.6, 3), (12.4, 1.2), (17, 3), (18.4, 8), (15.6, 12.4), (9.6, 13)])]
    ink(s, clumps[0] | clumps[1] | clumps[2])
    for i, m in enumerate(clumps):
        s.put(R.dilate(m) & ~m & (clumps[0] | clumps[1]), MOSS[1])
        s.solid(m, MOSS, (1, 2, 3) if i == 0 else (2, 3, 4), outline=None, cuts=(.34, .84))
    for x, y, art in ((2, 9, ["bc.", "ccb"]), (17, 9, [".dd", "ddc", "c.."]), (8, 5, [".dd.", "ddcc", "c..."]),
                      (13, 9, [".bb", "bb."]), (9, 9, ["b..", ".bb"])):
        s.stamp(art, x, y, FKEY)
    s.stamp([".KK.", "KvmK", "KmmK", ".KK."], 4, 13, {**FKEY, "m": FKEY["l"], "v": FKEY["v"]})
    s.stamp([
        "KKKKKKKKKKKKKK",
        "KtuuuuuuuuuuuK",
        "KqrrrrrrrrrrsK",
        "KKKKKKKKKKKKKK",
        ".KrsqsssqttqK.",
        ".KghhhhhhhhiK.",
        ".KrsqsssqttqK.",
        ".KqrqrrrqssqK.",
        ".KKKKKKKKKKKK.",
    ], 5, 23, FKEY)
    return s


def glowfall_planter():
    """An oak trough with cuttings whose fat buds are still shining."""
    s = Spr(32, 16)
    stalks = s.rect(5, 6, 6, 9) | s.rect(15, 6, 16, 9) | s.rect(25, 6, 26, 9) \
        | s.rect(10, 7, 11, 9) | s.rect(20, 7, 21, 9)
    leaves = s.px(*[(x + dx, 9 - dy) for x in (7, 17, 27) for dx, dy in ((0, 0), (1, 0), (1, 1), (2, 1), (2, 2))])
    ink(s, stalks | leaves)
    s.put(stalks, MOSS[2])
    s.put(leaves, MOSS[3])
    for x in (3, 13, 23):
        s.stamp(["..KK..", ".KJWK.", "KIJWJK", "KIWWJK", "KIJWJK", "KHIIJK", ".KKKK."], x, 0, FKEY)
    for x in (9, 19):
        s.stamp(["KKKK", "KJWK", "KIJK", "KKKK"], x, 4, FKEY)
    s.stamp([
        "KKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKK",
        "KsttttttttttttttttttttttttuuuutK",
        "KKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKK",
        ".KghrrssssssssssssssssssssttghK.",
        ".KghqqrrrrrrrrrrrrrrrrrrrrssghK.",
        ".KKKKKKKKKKKKKKKKKKKKKKKKKKKKKK.",
    ], 0, 10, FKEY)
    return s


# --- curios and functional pieces -------------------------------------------------------------
def wind_chime():
    """Four glass pipes and a brass striker under a wooden bar, a gold drop for the wind to catch."""
    s = Spr(16, 24)
    s.stamp([
        ".......ff.......",
        "......KffK......",
        ".....KfKKfK.....",
        "...KKfKKKKfKK...",
        ".KKKKKKKKKKKKKK.",
        "KtttttttttttuuuK",
        "KqrrrrrrrrrrrssK",
        ".KKKKKKKKKKKKKK.",
    ], 0, 0, FKEY)
    for x, end, r in ((1, 16, TEAL), (4, 19, NAVY), (10, 18, TEAL), (13, 14, NAVY)):
        s.put(s.rect(x - 1, 8, x + 2, end + 1), INK)
        s.put(s.rect(x, 9, x, end), r[3])
        s.put(s.rect(x + 1, 9, x + 1, end), r[4])
    s.stamp(["KffK", "KffK", "KffK", "KffK", "KKKK", "KghK", "KghK", "KKKK", "KffK", ".KK.",
             ".KK.", "KhiK", "KhiK", "KghK", ".KK."], 6, 8, FKEY)
    return s


def dressing_mirror():
    """The small sister of the hub's mirror: oval glass, brass frame, the same rose scarf."""
    s = Spr(24, 48)
    for x in (1, 20):
        s.put(s.rect(x - 1, 18, x + 3, 45), INK)
        post(s, x, 18, x + 2, 44)
        s.stamp(["KKKKK", "KhihK", "KghgK"], x - 1, 15, KEY)
    s.put(s.rect(0, 40, 23, 44), INK)
    beam(s, 1, 41, 22, 43)
    for x, art in ((0, ["KtttsK", "KsssrK", "KKKKKK"]), (18, ["KstttK", "KrsssK", "KKKKKK"])):
        s.stamp(art, x, 45, KEY)
    frame = s.ell(12, 21.5, 9.6, 18)
    glass = s.ell(12, 21.5, 6.6, 15)
    ink(s, frame)
    s.put(frame, GOLD[2])
    s.put(frame & s.ell(12.8, 20, 9.2, 17.4), GOLD[3])
    s.put(edge(frame, 0, 1), GOLD[1])
    s.put(edge(frame, 0, -1) & s.rect(13, 4, 18, 8), GOLD[4])
    ink(s, glass)
    s.put(glass, TEAL[2])
    s.put(glass & s.ell(13.4, 17.4, 6.4, 12.4), TEAL[3])
    for a, b, tone in ((0, 5, TEAL[4]), (1.4, 3.6, TEAL[5])):
        s.put(glass & s.poly([(4 + a, 38), (4 + b, 38), (14 + b, 4), (14 + a, 4)]), tone)
    s.stamp([".KK...KK.", "KhiKKKihK", "KghiJihgK", ".KgiWigK.", "..KghgK..", "...KKK..."], 8, 1, KEY)
    s.stamp([".KKK.", "KhhhK", ".KgK."], 10, 38, KEY)
    scarf = s.blob([(16, 5), (19, 8), (22, 14), (22.6, 22), (22, 31), (19, 32.6), (17.8, 26), (18.4, 18),
                    (17, 11), (14, 7)])
    ink(s, scarf)
    s.put(scarf, ROSE[2])
    s.put(scarf & s.poly([(16, 5), (19, 8), (22.4, 14), (23, 24), (21, 24), (20, 14), (15, 7)]), ROSE[3])
    s.put(scarf & s.rect(16, 29, 23, 29), GOLD[3])
    return s


def mannequin():
    """A dress form: hat block, turned neck, pinned linen body, pole and foot.

    Everything above the pole lies inside the player's body in the first idle frame (cell anchor
    (24, 46) = (12, 46) here), so a saved outfit covers it.
    """
    s = Spr(24, 48)
    s.stamp([
        "...KKKK...",
        ".KKtuuuKK.",
        ".KsttuutK.",
        "KrsttttuuK",
        "KrssttttuK",
        "KqrrrrrrsK",
        "KrsstttttK",
        ".KrsssttK.",
        ".KKrrssKK.",
        "...KhiK...",
        "..KKghKKK.",
        ".KNNNOOOK.",
        ".KNNNQOOK.",
        ".KQNNQNOK.",
        ".KKQNQNKK.",
        "..KQNQNK..",
        "..KQNQNK..",
        ".KQNNQNNK.",
        ".KQNNQNNK.",
        ".KQQNQNNK.",
        ".KghhhhiK.",
        "..KKKKKK..",
        "...KrtK...",
        "...KrtK...",
        "...KghK...",
        "..KghhiK..",
        "...KKKK...",
        "..KrrttK..",
    ], 7, 17, FKEY)
    s.stamp(["hh"], 9, 35, FKEY)
    s.stamp(["hh"], 13, 30, FKEY)
    s.stamp([
        "...KKKKKKKKKK...",
        ".KKsttttttuutKK.",
        "KqrrsssssssssstK",
        "KKKKKKKKKKKKKKKK",
    ], 4, 44, FKEY)
    return s


def weapon_rack():
    """An oak frame round dark felt, two rows of brass pegs, a small shield as its crest."""
    s = Spr(40, 32)
    pic = picture_frame(s, 0, 3, 39, 29, OAK) | s.rect(3, 6, 36, 26)
    s.put(s.rect(3, 6, 36, 26), PLUM[0])
    s.put(s.rect(3, 6, 36, 7), INK)
    s.put(pic & s.rect(4, 13, 35, 13) | s.rect(4, 21, 35, 21), SLATE[1])
    for x in (5, 15, 25, 35):
        for y in (11, 20):
            s.stamp([".KK.", "KhiK", "KghK", ".KK."], x - 2, y, FKEY)
    s.stamp([
        "KKKKKKKKKK",
        "KghKTUKhiK",
        "KgKSTUVKhK",
        "KgKSTUVKhK",
        "KfgKSTKhgK",
        ".KfgKKhgK.",
        "..KfghgK..",
        "...KKKK...",
    ], 15, 0, FKEY)
    for x in (1, 36):
        s.stamp(["KKK", "ghK" if x < 9 else "Kgh", "KKK"], x, 28, FKEY)
    return s


def relic_shelf():
    """A narrow oak shelf with four plump velvet pads between two brass-capped ends."""
    s = Spr(40, 16)
    for x in (2, 12, 22, 32):
        s.stamp([".KKKKKK.", "K677788K", "K566677K"], x - 1, 9, FKEY)
    s.stamp([
        "KKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKK",
        "KsttttttttttttttttttttttttttttttuuuuuutK",
        "KKqrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrsKK",
        ".KKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKK.",
    ], 0, 12, FKEY)
    return s


def companion_bed():
    """A low wicker basket, wide open in front, with a flat blue cushion."""
    s = Spr(24, 8)
    s.stamp([
        ".KKKK..............KKKK.",
        "KtuutKKKKKKKKKKKKKKtuutK",
        "KsttKMMMMMMMMMMMMMMKttuK",
        "KrssKLLLMMLLLLLMMLLKsstK",
        "KqrrKKFFFFFFFFFFFFKKrrsK",
        "KttrrttrrttrrttrrttrruuK",
        ".KrrqqrrqqrrqqrrqqrrssK.",
        "..KKKKKKKKKKKKKKKKKKKK..",
    ], 0, 0, FKEY)
    return s


def music_box():
    """An open casket with a plum lining, a small gold bird that sings, a drum window and a crank."""
    s = Spr(16)
    s.stamp([
        ".KKKKKKKKKKKK...",
        "KqttttttttttuK..",
        "Kr5555555555tK..",
        "Kr55KKK55555tK..",
        "Kr5KiihK55KKtK..",
        "Kr6hKhhhKKhKtK..",
        "Kr66KhhhhhK6tK..",
        "Kr666KgggK66tK..",
        "KKKKKKKgKKKKKKK.",
        "KttttttttttuuuK.",
        "KKKKKKKKKKKKKKK.",
        "KqrKhihihiKrsKKK",
        "KqrKghghghKrsKhK",
        "KqrKKKKKKKKrKhhK",
        "KghhhhhhhhhhiKK.",
        "KKKKKKKKKKKKKKK.",
    ], 0, 0, FKEY)
    return s


# --- trophies --------------------------------------------------------------------------------
def colossus_core():
    """A block of the Colossus' chest: its round lantern window still burns, moss still grows."""
    s = Spr(24)
    body = s.poly([(3, 21), (1.6, 12), (4, 4), (10, 1.6), (18, 2.6), (22, 7), (22.4, 15), (20, 21)])
    ink(s, body)
    s.put(body, STONE[2])
    s.put(body & s.poly([(3, 21), (0, 12), (4, 3), (6, 3), (5, 12), (7, 22)]), STONE[1])
    s.put(body & s.poly([(16, 0), (23, 6), (23, 15), (20, 22), (18, 22), (20, 12)]), STONE[3])
    s.put(edge(body, 0, -1) & s.rect(10, 0, 23, 9), STONE[4])
    s.put(s.line((14, 2), (13, 5)) | s.line((3, 17), (6, 16)) | s.line((20, 17), (22, 16)), STONE[0])
    ring = s.ell(12, 12.5, 7.2, 7.2)
    pane = s.ell(12, 12.5, 5.2, 5.2)
    ink(s, ring)
    s.put(ring, GOLD[2])
    s.put(ring & s.ell(13, 11.6, 6.8, 6.8), GOLD[3])
    s.put(edge(ring, 0, 1) | edge(ring, -1, 0), GOLD[1])
    s.put(pane, EMBER[3])
    s.put(pane & s.ell(12, 13, 4, 4), EMBER[4])
    s.put(pane & s.ell(12, 14, 2.4, 2.4), EMBER[5])
    s.put(pane & (s.rect(11, 0, 12, 23) | s.rect(0, 12, 23, 12)), GOLD[0])
    s.stamp([".cddd..", "bccccd.", "bbcbbcc", "ab.bb.b", ".b..b..", ".b....."], 2, 2, FKEY)
    s.stamp([
        "..KKKKKKKKKKKKKKKKKK..",
        ".KsttttttttttttttuutK.",
        "KqrrrrrrrrrrrrrrrrrrsK",
        "KKKKKKKKKKKKKKKKKKKKKK",
    ], 1, 20, FKEY)
    return s


def kiln_mask():
    """The Kilnwraith's iron face between its horns, one ember left behind the eyes."""
    s = Spr(24)
    s.stamp([
        ".KK..................KK.",
        "KSTK................KUUK",
        "KSTTK..............KTUVK",
        ".KSTK.....KKKK.....KTUK.",
        ".KSTTK.KKKTUUUKKK.KTUUK.",
        "..KSTTKSTTTUUUUUUKTTUK..",
        "..KSSTTSTTTTUUUUUTTTUK..",
        "...KKSSSTTTTTUUUUUTKK...",
        ".....KSSTTTTTTUUUUK.....",
        "....KSKKKTTTTUKKKUVK....",
        "....KSSKKKKTTKKKUUVK....",
        "....KSKRooKTTKooRKUK....",
        "....KSSKKKTTUUKKKUUK....",
        "....KSSTTTTTUUUUUUUK....",
        ".....KSSTTTSSUTTUUK.....",
        ".....KSTKKKKKKKKUUK.....",
        ".....KSKRRooooRRKUK.....",
        ".....KSSKKKKKKKKTUK.....",
        "......KSSTTTTUUTUK......",
        "......KSSTTTTTUTTK......",
        ".......KKSSTTTTKK.......",
        ".........KKSTKK.........",
        "...........KK...........",
        "........................",
    ], 0, 0, FKEY)
    return s


def sough_fan():
    """Seven of the Soughmother's plumes, rose and pale in turn, in a brass clasp."""
    s = Spr(32, 24)
    order = ((-78, 0), (78, 0), (-52, 1), (52, 1), (-26, 0), (26, 0), (0, 1))
    pale = [STEEL[1], STEEL[2], STEEL[3], STEEL[4], STEEL[4]]
    for deg, kind in order:
        ramp = pale if kind else [ROSE[0], ROSE[1], ROSE[2], ROSE[3], ROSE[4]]
        n = 18.5 if abs(deg) < 40 else (16.4 if abs(deg) < 60 else 14)

        def at(d, w):
            return kit.xform([(w, -d)], (16, 19.6), deg)[0]
        m = s.blob([at(2, -1), at(n * .55, -2.5), at(n * .86, -2.7), at(n, 0), at(n * .86, 2.7),
                    at(n * .55, 2.5), at(2, 1)])
        m &= s.rect(1, 1, 30, 22)
        ink(s, m)
        s.put(m, ramp[2])
        right = s.poly([at(0, 0), at(n + 2, 0), at(n + 2, 5), at(0, 5)])
        s.put(m & right, ramp[3])
        s.put(m & s.ell(*at(n * .8, 0), 1.7, 1.7), ramp[1] if not kind else ROSE[2])
        s.put(s.line(at(2, 0), at(n * .62, 0)) & m, ramp[1])
    s.stamp([
        "...KKKK...",
        ".KKhhiiKK.",
        "KghKJWKhiK",
        "KfgKIJKhhK",
        ".KKfgghKK.",
        "...KKKK...",
    ], 11, 17, FKEY)
    return s


def vigil_beacon():
    """The great lantern of the Vigil, knee high: peaked roof, live fire, a red pennant."""
    s = Spr(16, 32)
    s.put(s.rect(6, 17, 9, 28), INK)
    s.put(s.rect(7, 17, 7, 28), WOOD[2])
    s.put(s.rect(8, 17, 8, 28), WOOD[4])
    glass = s.poly([(3, 15), (2, 11), (3, 7), (13, 7), (14, 11), (13, 15)])
    ink(s, glass)
    s.put(glass, EMBER[2])
    fire(s, 8, 14, 4.6, 8.4, 1, tones=(EMBER[3], EMBER[4], EMBER[5]), clip=glass)
    s.put(edge(glass, -1, 0), GOLD[2])
    s.put(edge(glass, 1, 0), GOLD[3])
    s.stamp([
        "......KhiK......",
        ".....KSTUUK.....",
        "....KSSTUUK.....",
        "...KSSTTUUUK....",
        "..KSSTTTUUUUK...",
        ".KSSSTTTTUUUUK..",
        "KKKKKKKKKKKKKKKK",
    ], 0, 0, FKEY)
    s.stamp(["KKKKKKKKKKKKKKKK", "KghhhhhhhhhiiihK", ".KKKfgggggggKKK."], 0, 14, FKEY)
    s.stamp(["KKKKKKK", "KmmmvvK", "KlmmvvK", "KlmmmvK", "KlmmmvK", "KlmKmmK", "KlK.KmK", ".K...K."], 9, 18, FKEY)
    s.stamp(["KKKK", "KhiK", "KKKK"], 6, 17, FKEY)
    s.stamp([
        "...KKKKKKKKKK...",
        "...K23333344K...",
        ".KKKKKKKKKKKKKK.",
        ".K123333331344K.",
        ".KKKKKKKKKKKKKK.",
    ], 0, 27, FKEY)
    return s


def hunt_trophy():
    """The quarry's great horns on an oak shield, bound with leather and a brass boss."""
    s = Spr(32, 24)
    shield = s.poly([(7, 4), (11, 3), (16, 1.4), (21, 3), (25, 4), (25, 14), (21, 20), (16, 23), (11, 20), (7, 14)])
    ink(s, shield)
    s.put(shield, WOOD[2])
    inner = shield & R.shift(shield, 2, 0) & R.shift(shield, -2, 0) & R.shift(shield, 0, -2)
    s.put(shield & s.rect(16, 0, 31, 23), WOOD[3])
    s.put(edge(shield, 1, 0), WOOD[4])
    s.put(R.dilate(inner) & ~inner & s.rect(9, 5, 22, 20), WOOD[1])
    for side in (-1, 1):
        pts = [(16 + side * x, y) for x, y in ((2, 12), (7, 13), (11.6, 11), (13.4, 7), (12.2, 2.6))]
        m = s.limb(kit.spline(pts, closed=False, steps=5), 2.7, .7)
        ink(s, m)
        s.put(m, BONE[3])
        s.put(edge(m, 0, 1) | R.shift(edge(m, 0, 1), 0, -1) & m, BONE[2])
        s.put(m & s.rect(0, 0, 31, 5), BONE[4])
        for x, y in ((6, 11), (10, 9)):
            s.put(m & s.line((16 + side * x - (side < 0), y), (16 + side * (x + 1) - (side < 0), y + 6)), BONE[1])
    s.stamp([
        ".KKKKKK.",
        "KrssttsK",
        "KqKKKKtK",
        "KKhiihKK",
        "KKhhihKK",
        "KKghhhKK",
        "KqKKKKsK",
        "KqrrrssK",
        ".KKKKKK.",
    ], 12, 8, FKEY)
    return s


def well_bucket():
    """A round stone well under a winch, the bucket halfway down."""
    s = Spr(32, 24)
    for x in (4, 25):
        s.put(s.rect(x - 1, 2, x + 3, 15), INK)
        post(s, x, 3, x + 2, 15)
    s.stamp([
        ".KKKKKKKKKKKKKKKKKKKKKKKKKKK....",
        "KsttttttttKhihihihKttttttuuuKKK.",
        "KqrrrrrrrrKghghghgKrrrrrrrssKhhK",
        ".KKKKKKKKKKKKgKKKKKKKKKKKKKKKKhK",
    ], 1, 1, FKEY)
    s.stamp(["KhhK", "KhhK", ".KK."], 28, 5, FKEY)
    s.put(s.rect(14, 4, 14, 8), GOLD[2])
    s.stamp([
        "...KhK...",
        "..KTKUK..",
        ".KTKKKUK.",
        "KKKKKKKKK",
        "KrssttutK",
        "KTTUUUVVK",
        ".KrssttK.",
        ".KqrsstK.",
    ], 10, 5, FKEY)
    lip = [(1, 6), (7, 6), (13, 7), (20, 5), (25, 6)]
    s.put(s.rect(1, 13, 30, 23), INK)
    s.put(s.rect(0, 12, 31, 16), INK)
    for x, w in lip:
        slab(s, x, 13, x + w - 1, 15, mid=3, hi=4)
        s.put(s.rect(x + w - 1, 13, x + w - 1, 15), STONE[1])
    for y0, y1, row in ((17, 19, ((2, 7), (9, 9), (18, 6), (24, 6))), (20, 22, ((2, 4), (6, 8), (14, 8), (22, 8)))):
        for x, w in row:
            slab(s, x, y0, x + w - 1, y1)
    s.put(s.rect(13, 12, 17, 12), INK)
    s.stamp(["cdd.", "bccd", "ab.b", ".b.."], 3, 13, FKEY)
    return s


def sounding_chart():
    """The well's depths as rings that darken towards the bottom, a scale beside them, the deepest flagged."""
    s = Spr(32, 24)
    pic = picture_frame(s, 0, 1, 31, 22, OAK, 0)
    s.put(pic, TEAL[3])
    sea = pic & s.rect(0, 0, 22, 23)
    for cx, cy, rx, ry, col in ((12, 13, 10.4, 8, TEAL[2]), (11.6, 13.8, 7, 4.9, TEAL[1]),
                                (11.4, 14.4, 3.6, 2.3, TEAL[0])):
        m = s.ell(cx, cy, rx, ry) & sea
        s.put(R.dilate(m) & ~m & sea, TEAL[4] if col is TEAL[2] else TEAL[3])
        s.put(m, col)
    s.stamp(["i....", "ill..", "illl.", "ill..", "i....", "i....", "i....", "i...."], 11, 7, FKEY)
    s.put(s.rect(23, 5, 27, 18), PAPER[3])
    s.put(s.rect(23, 5, 23, 18), INK)
    for y, x in ((7, 26), (10, 25), (13, 26), (16, 25)):
        s.put(s.rect(x, y, 27, y), WOOD[1])
    s.put(s.rect(24, 16, 27, 17), FKEY["l"])
    return s


FURNISH = {
    "potted_fern": potted_fern, "potted_bellcaps": potted_bellcaps, "glowcap_pot": glowcap_pot,
    "flower_pot": flower_pot, "little_tree": little_tree, "glowfall_planter": glowfall_planter,
    "wind_chime": wind_chime, "dressing_mirror": dressing_mirror, "mannequin": mannequin,
    "weapon_rack": weapon_rack, "relic_shelf": relic_shelf, "companion_bed": companion_bed,
    "music_box": music_box, "colossus_core": colossus_core, "kiln_mask": kiln_mask, "sough_fan": sough_fan,
    "vigil_beacon": vigil_beacon, "hunt_trophy": hunt_trophy, "well_bucket": well_bucket,
    "sounding_chart": sounding_chart,
}
