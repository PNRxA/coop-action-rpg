"""Dropped loot: the satchel or lump on the ground (one per rarity) and the pillar of light behind it.

Rarity is told twice: by colour (the interface's rarity colours) and by shape, so it reads without colour.
"""
from __future__ import annotations

import artkit as kit
from artkit import EMBER, GOLD, INK, MOSS, STEEL, TEAL, WOOD, Spr
from redraw.fx_kit import SMEAR, SOLID, VEIL, a, glint

R = kit.R
CLOTH = {
    "common": kit.ramp("33263f", "5a4a56", "8a7672", "b7a48f", "dccdac", "f6ecd0"),       # raw linen
    "uncommon": kit.ramp("14323a", "1f5a45", "379058", "64c86a", "a4ea84", "e6ffc0"),
    "rare": kit.ramp("1a1c4c", "273a86", "3b66c6", "5a9eff", "98ccff", "e2f6ff"),
    "epic": kit.ramp("2a1450", "522088", "8a3cc8", "c46cff", "e0a4ff", "f8e2ff"),
    "legendary": kit.ramp("4a1c30", "8a3c30", "d0742c", "ffaa3c", "ffd668", "fff6bc"),
}
KEY = {"K": INK, "p": WOOD[1], "q": WOOD[2], "r": WOOD[3], "s": WOOD[4], "e": GOLD[1], "f": GOLD[2], "g": GOLD[3],
       "h": GOLD[4], "i": GOLD[5], "m": MOSS[2], "n": MOSS[3], "o": MOSS[4], "A": STEEL[1], "B": STEEL[2], "C": STEEL[3],
       "D": STEEL[4], "T": TEAL[2], "U": TEAL[3], "V": TEAL[4], "W": TEAL[5], "R": EMBER[2], "O": EMBER[3]}

# 1..5 are the cloth's tones. The last row of every drawing stands on the ground.
SACK = [
    "....KKK.KK....",
    "...K34KK45K...",
    "...K234445K...",
    "....KqrssK....",
    "....KpqrrK.K..",
    "...K23344KsK..",
    "..K22334445K..",
    ".K2233344444K.",
    ".K1223334444K.",
    ".K1222333344K.",
    ".K1122233333K.",
    "..K112222223K.",
    "...KKKKKKKKK..",
]
LEAF_BAG = [
    ".KKK......KKK.",
    "KnooKK..KKooK.",
    "KmnnoKKKnnooK.",
    ".KKmnnghnnnK..",
    "...KKmfgmKK...",
    "...K23344K....",
    "..K2233445K...",
    ".K223334445K..",
    ".K1223334444K.",
    ".K1222333344K.",
    ".K1122233334K.",
    "..K11222233K..",
    "...KKKKKKKK...",
]
CLASP_BAG = [
    ".....KKKK.....",
    "...KKsrrsKK...",
    "..KsKK..KKsK..",
    ".KKKKKKKKKKKK.",
    "K344444444455K",
    "K233333333344K",
    "K23333KK33334K",
    "K1K33KWVK33K3K",
    "K2KKKWWVUKKK4K",
    "K222KKVUTK334K",
    "K1222KUTK3333K",
    "K11222KK33333K",
    "K111122222223K",
    ".KKKKKKKKKKKK.",
]
HORN_BAG = [
    "KK..........KK",
    "K4K........K5K",
    "K34KK....KK45K",
    "K2344KKKK4445K",
    ".K2334444445K.",
    ".K2233333344K.",
    "..KKK2333KKK..",
    ".K12KKhiKK34K.",
    "K1222KghK3334K",
    "K12222KK33344K",
    "K112222333334K",
    ".K1122223333K.",
    "..KKKKKKKKKK..",
]
CASKET = [
    "..K...KK...K..",
    ".KhK.KiiK.KiK.",
    ".KghKKhiKKhiK.",
    ".KghhghihhhiK.",
    ".KKKKKKKKKKKK.",
    "K344hi4444hi5K",
    "K233gh3333gh4K",
    "KffffKKKKgggfK",
    "KeeeKWVUUKeefK",
    "K122KVVUTK334K",
    "K122fKUTK3gh3K",
    "K112ffKK33gh3K",
    "KefffffgggghhK",
    ".KKKKKKKKKKKK.",
]
ORE = [
    "..........KK..",
    ".....KKK.KrsK.",
    "....KCDDKrsK..",
    "...KBCCDDKKK..",
    "..KABBCCDDCK..",
    ".KAABKVWKCCBK.",
    ".KABKUVVVKCBK.",
    ".KAAKTUUVKBBK.",
    "KKKAAKTTKBBAK.",
    "KrsKKAABBBAKsK",
    ".KqrrKKKKKKrsK",
    "KpqqhgrrrrrrK.",
    ".KKKKKKKKKKKK.",
]
DROPS = {"common": SACK, "uncommon": LEAF_BAG, "rare": CLASP_BAG, "epic": HORN_BAG, "legendary": CASKET, "material": ORE}
# where the glint ends as a small star, per kind
SPARKLE = {"common": (11, 8), "uncommon": (11, 9), "rare": (13, 5), "epic": (13, 4), "legendary": (8, 3), "material": (10, 5)}


def loot_drop():
    """A tied satchel per rarity, a lump of ore on twigs for materials; a glint slides over it."""
    out = {}
    for name, art in DROPS.items():
        ramp = CLOTH.get(name, STEEL)
        key = {**KEY, **{str(k): ramp[k] for k in range(1, 6)}}
        body = [tuple(ramp[k][:3]) for k in range(1, 4 if name == "material" else 5)]
        out[name] = []
        for f in range(4):
            s = Spr(16)
            s.stamp(art, 1, 15 - len(art), key)
            if f in (1, 2):
                shine(s, body, ramp, 14 if f == 1 else 21)
            if f == 3:
                x, y = SPARKLE[name]
                glint(s, x, y, 1, CLOTH["legendary"] if name == "legendary" else ramp)
            out[name].append(s)
    return out


def shine(s, tones, ramp, at):
    """A slanted band, 3 px wide, in which every cloth tone is one step lighter."""
    X, Y = R.grid(s.w, s.h)
    band = (X + Y - 1 >= at) & (X + Y - 1 < at + 3)
    old = s.rgba.copy()
    for k, tone in enumerate(tones):
        s.put(band & (old[..., :3] == tone).all(axis=-1), ramp[ramp.index(next(c for c in ramp if tuple(c[:3]) == tone)) + 1])


# --- the pillar ------------------------------------------------------------------------------
def pillar(s, ramp, f, half, top):
    """Tapering column of light from the ground up to row `top`: wide veil, narrower smear, broken core."""
    breath = (0, 0.5, 0.9, 0.4)[f]
    for k, (w, h, tone, alpha) in enumerate(((half, 1.0, 3, VEIL), (half * 0.62, 0.8, 3, VEIL), (half * 0.5, 0.5, 3, SMEAR))):
        y1 = 63 - (63 - top) * h + (breath * 3 if k else 0)
        s.put(s.poly([(8 - w, 64), (8 - w * 0.72, 40), (8 - w * 0.3, y1), (8 + w * 0.3, y1), (8 + w * 0.72, 40), (8 + w, 64)]),
              a(ramp[tone], alpha))
    # the core: solid near the ground, then dashes that climb
    s.put(s.rect(7, 47 - breath * 3, 8, 62), ramp[4])
    s.put(s.rect(7, 56 - f % 2, 8, 62), ramp[5])
    for k in range(3):
        y = 44 - 12 * k - 3 * f
        if y > top + 4:
            s.put(s.rect(7, y - (4 - k), 8, y), a(ramp[4], SOLID if k < 1 else SMEAR))


def climb(f, xs, gap, foot, top=3):
    """Places of the shapes that rise one gap per loop while they sway through the columns `xs`."""
    for k in range(len(xs) - 1):
        y = foot - gap * k - gap * f // 4
        if y >= top:
            yield xs[k] + ((xs[k + 1] - xs[k]) * f + 2) // 4, y


DIAMOND = [".2.", "232", "343", "232", ".2."]
MOON = [".33", "34.", "4..", "34.", ".33"]
FOOT = ["..3......3..", ".343....343.", "344434434443"]


def loot_beam():
    """A pillar of light behind the drop. What climbs in it tells the rarity: motes, diamonds, moons, stars."""
    out = {}
    shape = {"uncommon": (4.6, 18), "rare": (5.4, 10), "epic": (6, 5), "legendary": (6.9, 1)}
    for name, (half, top) in shape.items():
        ramp = CLOTH[name]
        key = {str(k): ramp[k + 1] for k in range(1, 5)}
        out[name] = []
        for f in range(4):
            s = Spr(16, 64)
            pillar(s, ramp, f, half, top)
            if name == "uncommon":
                for x, y in climb(f, (3, 11, 5, 9), 16, 54):
                    s.put(s.rect(x, y, x + 1, y + 1), ramp[4])
            elif name == "rare":
                for x, y in climb(f, (2, 10, 3, 7), 18, 55):
                    s.stamp(DIAMOND, x, y - 2, key)
            elif name == "epic":
                for x, y in climb(f, (1, 2, 3, 4), 20, 55):
                    s.stamp(MOON, x, y - 2, key)
                    s.stamp([row[::-1] for row in MOON], 13 - x, y - 2, key)
            else:
                for x, y in climb(f, (4, 11, 5, 8), 20, 56, 4):
                    glint(s, x, y, 2, ramp)
                s.stamp(FOOT, 2, 60, key)
            out[name].append(s)
    return out


VFX = {
    "loot_beam": dict(cell=(16, 64), anchor=(8, 63), fps=8, loop=True, draw=loot_beam,
                      note="Behind a dropped item, by rarity."),
    "loot_drop": dict(cell=(16, 16), anchor=(8, 15), fps=6, loop=True, draw=loot_drop,
                      note="The item on the ground, by rarity."),
}
