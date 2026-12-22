"""What a companion may wear: `companions/accessories.png` and `accessories_glow.png` (the lit pixels). Cells
of 12x12, a row of 4 frames (a small swing) for each of companions_data.ACCESSORIES. A cell is laid with its
pivot on the anchor of the companion's frame: HEAD on the ink pixel on top of the head, so the thing's own
bottom ink line falls on it; NECK on the pixel at the throat, so it wraps around and hangs below the face.
"""
from __future__ import annotations

import artkit as kit
from artkit import BONE, EMBER, GOLD, INK, MOSS, TEAL, hx
from companions_data import ACCESSORIES

CELL = 12
PIVOT = {"head": (6, 11), "neck": (6, 2)}
KEY = {"r": hx("8c2c5c"), "R": hx("d8527c"), "P": hx("ff9cac"),            # ribbon
       "g": GOLD[1], "G": GOLD[2], "h": GOLD[3], "H": GOLD[4],               # brass
       "o": EMBER[3], "y": EMBER[4], "w": EMBER[5],                           # a flame
       "c": hx("7c2434"), "C": hx("c4443c"), "e": BONE[3], "E": BONE[4],      # wool, red and cream; paper
       "m": MOSS[2], "M": MOSS[3], "t": TEAL[4], "T": TEAL[5], "K": INK,
       "b": hx("5878b8"), "B": hx("90b4e0")}
LIT = "oywtT"

# id: four (rows, x, y)
WEAR = {
    "bow": [(["RP.PP",
              "rRhRP",
              "rr.RR"], 4, 8),
            (["R...P",
              "RRhPP",
              "rr.RR"], 4, 8),
            (["RP.PP",
              "rRhRP",
              "rr.RR"], 4, 8),
            ([".P.P.",
              "RRhRP",
              "r...R"], 4, 8)],
    "bell": [(["rRRRP",
               "..h..",
               ".hHH.",
               ".GhH.",
               "..g.."], 4, 2),
             (["rRRRP",
               "...h.",
               "..hHH",
               ".GGhH",
               "..g.."], 4, 2),
             (["rRRRP",
               "..h..",
               ".hHH.",
               ".GhH.",
               "..g.."], 4, 2),
             (["rRRRP",
               ".h...",
               "hHH..",
               "GhHH.",
               "..g.."], 4, 2)],
    "lantern": [([".GG.",
                  "GhhG",
                  "gywG",
                  "goyG",
                  ".gG."], 5, 2),
                (["GG..",
                  "GhhG",
                  "gwyG",
                  "gyoG",
                  ".gG."], 5, 2),
                ([".GG.",
                  "GhhG",
                  "gwwG",
                  "gyyG",
                  ".gG."], 5, 2),
                (["..GG",
                  "GhhG",
                  "gywG",
                  "goyG",
                  ".gG."], 5, 2)],
    "scarf": [(["cCCECCE",
                "ccCeCC.",
                "Ce.....",
                "ee....."], 3, 2),
              ([".cCCECCE",
                ".ccCeCC.",
                ".Ce.....",
                "ee......"], 2, 2),
              (["..cCCECCE",
                "..ccCeCC.",
                "eCCe.....",
                "ecc......"], 1, 2),
              ([".cCCECCE",
                ".ccCeCC.",
                "eCe.....",
                "ecC....."], 2, 2)],
    "sprig": [(["..T..",
                "T.t.T",
                "tm.mt",
                ".mMM.",
                "..m.."], 4, 6),
              (["...T.",
                ".T.tT",
                ".tmMt",
                "..mM.",
                "..m.."], 4, 6),
              (["..T..",
                "T.t.T",
                "tm.mt",
                ".mMM.",
                "..m.."], 4, 6),
              ([".T...",
                "Tt.T.",
                "tmMt.",
                ".mM..",
                "..m.."], 4, 6)],
    "crown": [(["e.E.E",
                "eEbEE",
                "bbBBB"], 4, 8),
              (["e.E.E",
                "eEbEE",
                "bbBBB"], 4, 8),
              (["..E..",
                "eE.EE",
                "eEbEE",
                "bbBBB"], 4, 7),
              (["e.E.E",
                "eEbEE",
                "bbBBB"], 4, 8)],
}
assert list(WEAR) == [a[0] for a in ACCESSORIES]


def frame(art, x, y, lit=False):
    s = kit.Spr(CELL)
    s.stamp(art, x, y, KEY)
    if lit:
        s = kit.Spr(CELL)
        s.stamp([[ch if ch in LIT else "." for ch in row] for row in art], x, y, KEY)
        return s
    s.outline(INK)
    if y == PIVOT["neck"][1]:              # nothing above the throat: a line there would shut the eyes
        s.rgba[:y] = 0
    return s


def sheet(lit=False):
    return kit.pack([[frame(*f, lit=lit) for f in WEAR[aid]] for aid, *_ in ACCESSORIES], (CELL, CELL), 4)


FILES = {"companions/accessories.png": sheet, "companions/accessories_glow.png": lambda: sheet(True)}
