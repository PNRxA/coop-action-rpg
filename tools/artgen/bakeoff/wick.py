"""Wick Amberly, the old lamplighter: world sprite (idle, talk) and dialogue portrait.

Sprite cells are 48x48, feet at (24, 46), facing right. He leans forward under a round back, the
near hand holds the lighting pole planted behind him and the far hand is free to talk with. Head,
hat, coat and arms are separate small canvases, each with its own outline, so they can lag behind
one another. The portrait lives in `wick_portrait.py`.

Lantern light in the hub multiplies the sprite by about 4 and clips it, so the materials sit in
low mid tones with wide steps, and near-black joints separate hat, face, beard, arm and coat.
"""
from __future__ import annotations

import numpy as np

import kit as K
import raster as R
from kit import INK, hx, ramp
from wick_portrait import portrait

CELL = 48
ROW = 10                                                   # Wick's row in portraits.png
# Kept below the emissive thresholds, so only the flame glows in the dark.
SKIN = ramp("4b2038", "7a3a40", "a85c48", "d08a60", "ecc098", "fbe3c4")
COAT = ramp("2a1430", "4a2a2c", "84562a", "ac7c2c", "cca044")
FELT = ramp("1c1026", "2e1a2a", "472630", "643632", "8c563a")
WHITE = ramp("2c2650", "4a4474", "8a84a6", "cfc6c4", "f0e6d2")
BOOT = ramp("1b1424", "2a2030", "40303c", "5c4648")
POLE = ramp("2a1830", "4a2c38", "7a4838", "a06c44")

HAT = ["......bbccc..........",
       "...bbbbccccdd........",
       ".bbbbbabccccdd.......",
       ".aabbaabbcccddd......",
       "..aa.aabbbcccdd......",
       ".....eeeeffffgg..dd..",
       "...bbbbcccccccccdddd.",
       ".bbbbbccccccccccccddd",
       "abbbaaaaaaaaaaaaaaaa.",
       "aaa..................",
       "a...................."]
HAT_KEY = {"a": FELT[1], "b": FELT[2], "c": FELT[3], "d": FELT[4], "e": COAT[1], "f": COAT[2], "g": COAT[3]}

FACE = ["Hhmmmmmmmm...",
        "Hhmmsssssl...",
        "HhsdWWWlWW...",
        "HhmssPslPs...",
        "HhdslldNNNN..",
        "HhdslldNNLLN.",
        "HHmDDDDnNNNn.",
        "HHmmmmm.nnn.."]
FACE_KEY = {"H": WHITE[1], "h": WHITE[2], "W": WHITE[4], "m": SKIN[2], "s": SKIN[3], "l": SKIN[4], "d": SKIN[1],
            "P": INK, "N": SKIN[3], "L": SKIN[5], "n": SKIN[2], "D": SKIN[0]}

# moustache rows, then the beard; the beard is a separate part so that it can drop and lag
STACHE = ["..wWWWaaa.",
          "wwWWWaaWWWW"]
BEARD = {
    "shut": ["gwwWWWWWWW", "gwwWWWWWW.", "ggwWWgWWW.", "..gwWgWW..", "...gwWW...", "....gW...."],
    "half": ["gwwWkkkkWW", "gwwWWWWWW.", "ggwWWgWWW.", "..gwWgWW..", "...gwWW...", "....gW...."],
    "open": ["gwwWkkkkWW", "gwwWkrrkW.", "ggwWkkkkW.", "ggwWWWWWW.", "..gwWgWW..", "...gwWW...", "....gW...."],
}
HAIR_KEY = {"g": WHITE[1], "w": WHITE[2], "a": WHITE[2], "W": WHITE[4], "k": hx("3a1230"), "r": hx("a04048")}

FLAMES = [["..o..", "..o..", ".oyo.", ".oyyo", "oywyo", "oywwo", ".owo."],
          ["...o.", ".o.o.", "..oo.", ".oyyo", ".oywo", "oywwo", ".owo."],
          [".....", "..o..", ".oo..", "ooyo.", "oyyyo", "oywwo", ".owo."],
          [".o...", ".oo..", ".oyo.", "oyyo.", "oywyo", "oywwo", ".owo."]]
FLAME_KEY = {"o": K.EMBER[3], "y": K.EMBER[4], "w": K.EMBER[5]}


def _part():
    return K.Spr(CELL)


def _boots(s):
    for x, r in ((19, BOOT[:3]), (25, BOOT[1:])):
        leg = s.rect(x, 38, x + 3, 45) | s.rect(x, 43, x + 5, 45) | s.rect(x + 6, 44, x + 6, 45)
        s.put(R.dilate(leg) & ~leg, INK)
        s.put(leg, r[1])
        s.put(s.rect(x, 38, x, 45), r[0])
        s.put(s.rect(x + 3, 43, x + 5, 43), r[2])
        s.put(s.rect(x, 45, x + 6, 45), r[0])


def _coat(s, dx, dy, hem, bag):
    """Round-backed coat with a front edge, a deep hem fold and the satchel on its strap."""
    body = s.blob([(23 + dx, 25.6 + dy), (18.4 + dx, 26.4 + dy), (15.6 + dx, 30.6 + dy), (16.4, 35.6 + dy / 2), (15.8 + hem, 40.8),
                   (22 + hem, 41.6), (30 + hem, 40.8), (29.6, 36), (31 + dx, 32 + dy), (29.4 + dx, 28 + dy)])
    s.put(R.dilate(body) & ~body, INK)
    s.put(body, COAT[2])
    s.put(body & s.blob([(13 + dx, 26 + dy), (16.6 + dx, 29 + dy), (18 + dx, 34 + dy), (19.4, 38), (18.4 + hem, 42), (13 + hem, 42)]), COAT[1])
    s.put(body & s.blob([(23.4 + dx, 28 + dy), (30 + dx, 27 + dy), (32.6 + dx, 33 + dy), (31, 37), (32.6 + hem, 43), (24 + hem, 43), (24.4, 36)]), COAT[3])
    # hem fold: a dark valley between the shaded back and the lit front
    s.put(body & s.poly([(22.4, 36), (24, 36), (23.6 + hem, 42), (21.4 + hem, 42)]), COAT[0])
    s.put(body & s.rect(0, 41, 47, 41), COAT[1])
    # strap and satchel
    s.put(body & (s.line((22 + dx, 29 + dy), (27 + dx, 35 + dy)) | s.line((23 + dx, 29 + dy), (28 + dx, 35 + dy))), FELT[0])
    x, y = 24 + bag, 36 + dy
    s.stamp([".kkkkkk.", "kcccddck", "kbccccck", "kbbggbbk", "kabbbbbk", ".kkkkkk."], x, y,
            {"k": INK, "a": FELT[1], "b": FELT[2], "c": FELT[3], "d": FELT[4], "g": COAT[4]})


def _sleeve(s, shoulder, elbow, hand, far):
    arm = s.limb([shoulder, elbow, hand], 2.5, 1.7)
    s.put(R.dilate(arm) & ~arm, INK if far else COAT[0])
    s.put(arm, COAT[2 if far else 3])
    s.put(arm & ~R.shift(arm, 0, -1), COAT[1 if far else 2])
    if not far:
        s.put(arm & ~R.shift(arm, 0, 1), COAT[4])


HANDS = {
    "rest": (["kkkk", "kslk", "kmsk", ".kk."], (-1, -1)),
    "palm": ([".....k.", "kkkkksk", "klllssk", "kmmssk.", ".kkkk.."], (-2, -2)),
    "up": ([".k.k.k.", "kskskSk", "klslsk.", "kmsssk.", ".kkkk.."], (-2, -3)),
    "wide": (["..kkkkk", "kksllsk", "klsskk.", "kmssllk", ".kkkkk."], (-2, -2)),
}
HAND_KEY = {"k": INK, "s": SKIN[3], "S": SKIN[3], "l": SKIN[4], "m": SKIN[2]}


def _hand(s, x, y, kind):
    art, (ox, oy) = HANDS[kind]
    s.stamp(art, x + ox, y + oy, HAND_KEY)


def _pole(s, flick):
    """Planted pole with a cup and an open flame."""
    s.put(s.rect(10, 9, 13, 46), INK)
    s.put(s.rect(11, 9, 11, 45), POLE[2])
    s.put(s.rect(12, 9, 12, 45), POLE[1])
    s.put(s.rect(11, 12, 11, 20), POLE[3])
    s.stamp([".kkkkkk.", "kddccbak", ".kcbbak.", "..kbak.."], 8, 8, {"k": INK, "d": COAT[4], "c": COAT[3], "b": COAT[2], "a": COAT[1]})
    s.stamp(FLAMES[flick], 9, 2, FLAME_KEY)


def _head(s, x, y, mouth, front, back, beard, brow):
    """Head with its top-left hair pixel at (x, y). front / back = vertical lag of the brim ends,
    beard = sideways lag of the beard tip, brow = raised brows."""
    b = _part()
    rows = BEARD[mouth]
    for j, row in enumerate(rows):
        b.stamp([row], x + 2 + (beard if j >= len(rows) - 3 else 0), y + 8 + j, HAIR_KEY)
    b.outline()
    f = _part()
    f.stamp(FACE, x, y, FACE_KEY)
    if brow:
        f.stamp(["dWWWlWW", "sssslss"], x + 3, y + 1, FACE_KEY)
    f.outline()
    m = _part()
    m.stamp(STACHE, x + 1, y + 7, HAIR_KEY)
    s.over(f)
    s.over(b)
    # the beard's outline must not cut through the face: the row under the nose is drawn again
    s.stamp(FACE[6:7], x, y + 6, FACE_KEY)
    s.put(R.dilate(m.alpha) & ~m.alpha & ~s.alpha, INK)
    s.over(m)
    h = _part()
    for j, row in enumerate(HAT):
        for i, ch in enumerate(row):
            if ch != ".":
                lag = back if i < 4 else front if i > 16 else 0
                h.put(h.px((x - 4 + i, y - 8 + j + lag)), HAT_KEY[ch])
    h.outline()
    s.over(h)


def frame(kind, f):
    s = _part()
    if kind == "idle":
        # weight rolls forward and down, then back up; hat ends, beard, hem and bag follow late
        dx, dy = [0, 1, 1, 0][f], [0, 0, 1, 1][f]
        hx_, hy = 22 + dx, 22 + dy
        front, back, beard = [1, 0, -1, 0][f], [1, 0, -1, 0][f], [1, 0, -1, 0][f]
        mouth, brow = "shut", 0
        hem, bag = [0, 0, 1, 1][f], [0, 0, 1, 1][f]
        far, hand, elbow = (32 + dx, 37 + dy), "rest", (32 + dx, 33 + dy)
    else:
        dx, dy = [0, 0, 1, 1][f], [0, -1, 0, 1][f]
        hx_, hy = 22 + [0, -1, 1, 1][f], 22 + dy
        front, back, beard = [0, 1, -1, -1][f], [0, 1, 0, -1][f], [0, 1, -1, 0][f]
        mouth, brow = ["shut", "open", "open", "half"][f], [0, 1, 1, 0][f]
        hem, bag = [0, 0, 0, 1][f], [0, 0, 1, 1][f]
        far, hand = [((36, 34), "palm"), ((37, 28), "up"), ((39, 31), "wide"), ((37, 36), "palm")][f]
        elbow = [(33, 36), (34, 34), (34, 35), (33, 36)][f]
    _sleeve(s, (28 + dx, 32 + dy), elbow, far, True)
    _hand(s, *far, hand)
    _boots(s)
    _coat(s, dx, max(dy, 0), hem, bag)
    _pole(s, f)
    _head(s, hx_, hy, mouth, front, back, beard, brow)
    # near arm reaches back to the pole; the fist closes over the shaft
    _sleeve(s, (20.4 + dx, 30.5 + max(dy, 0)), (17.4 + dx, 34.5), (14.5, 34), False)
    s.stamp([".kkkk.", "klsssk", "kmmmsk", "klsssk", ".kkkk."], 9, 32, HAND_KEY)
    return s


def build():
    K.save(K.pack([[frame(k, f) for f in range(4)] for k in ("idle", "talk")], (CELL, CELL), 4), "npcs/wick.png")
    sheet = np.array(K.current("npcs/portraits.png"))
    for k in (0, 1):
        sheet[ROW * 48:(ROW + 1) * 48, k * 48:(k + 1) * 48] = portrait(k)
    K.save(sheet, "npcs/portraits.png")


if __name__ == "__main__":
    build()
