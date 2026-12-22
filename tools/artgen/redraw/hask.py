"""Warden Hask, keeper of the bounty board: npcs/hask.png and his portrait.

An old lamp on legs. The helm is built like a lantern housing: a tall vented cone with a chimney
and finial, and the two shutters folded open as cheek louvres. Grizzled jaw and a milky eye, quilted
steel-grey coat with a brass lantern badge, a short red cape, and an upright leaf-bladed spear.
"""
from __future__ import annotations

import artkit as kit
from artkit import INK, Spr
from redraw import people_kit as P

R = kit.R
SKIN = P.DARK
BEARD = kit.ramp("342c4c", "655f80", "948fa4", "c0bab8", "e4dccb")
HELM = kit.ramp("232342", "444c6e", "71809c", "a0b2be", "cfdcd6", "f2f4e4")
COAT = kit.ramp("1f1d38", "383c58", "555d78", "78839a", "a0acb4")
CAPE = kit.ramp("2e1230", "5e1c3a", "962e3e", "c24a44", "e0785a")
BRASS = kit.ramp("3a1c2c", "74402c", "a8682c", "d29a44", "eccb7c")
WOOD = kit.ramp("2a1830", "553034", "8a5238", "c08448")
BOOT = kit.ramp("1b1424", "2c2438", "46384a", "685660")


# --- portrait --------------------------------------------------------------------------------
def _spear(d):
    s = d.s
    P.fill(s, s.rect(42, 14, 43, 47), WOOD[2])
    s.put(s.rect(43, 14, 43, 47), WOOD[3])
    d.shape(s.poly([(42.5, 2), (45.6, 7), (45.6, 11), (43.6, 15), (41.4, 15), (39.4, 11), (39.4, 7)]), BRASS[2],
            [(s.poly([(42.5, 1), (47, 6), (47, 12), (43.6, 16), (42.5, 16)]), BRASS[3])])
    d.shape(s.poly([(40, 17), (45.6, 17), (45, 21), (46, 28), (43.6, 25), (42.6, 31), (40, 27), (41, 21)]), CAPE[2],
            [(s.poly([(40, 21), (43, 20), (43, 33), (38, 28)]), CAPE[1]), (s.rect(41, 17, 45, 18), CAPE[3])])


def portrait(talk):
    d = P.Bust(talk, kit.hx("44302f"))
    s = d.s
    _spear(d)
    P.neck(d, SKIN, 1)
    coat = d.b((-3, 52), (0, 42), (8, 37), (16, 37), (24, 42), (31, 39), (38, 41), (42, 46), (42, 52))
    d.shape(coat, COAT[2], [(d.b((30, 38), (38, 40), (44, 47), (44, 54), (33, 54), (32, 44)), COAT[3])])
    for x0 in (22, 34):                                        # quilting: long seams
        s.put(coat & s.line((x0, 40), (x0 + 1, 47)), COAT[1])
    s.stamp(["..kkk..", ".kbabk.", "kbbaabk", "kbeeeak", "kbeeeak", "kbbaabk"], 25, 41,
            {"k": INK, "a": BRASS[4], "b": BRASS[3], "e": BRASS[1]})
    cape = d.b((-3, 52), (-3, 41), (4, 36), (12, 35.4), (18, 39), (19, 43), (14, 46), (12, 52))
    d.shape(cape, CAPE[2], [(d.b((-4, 54), (-4, 42), (2, 38), (4, 44), (4, 54)), CAPE[1]),
                            (d.b((6, 37), (12, 35), (18, 39), (18, 42), (12, 40)), CAPE[3])])
    face = P.face(d, SKIN, "broad")
    # grizzled jaw: short beard and moustache
    dy = 1.4 if talk else 0
    jaw = d.h((13, 24), (16.4, 26), (19, 30), (23, 31), (25, 28.6), (31, 28.4), (34, 30), (35.8, 26), (35.8, 31),
              (32.8, 36 + dy), (28, 38.4 + dy),
              (21, 37.6 + dy), (16, 34 + dy), (13.4, 30))
    s.put(R.dilate(jaw) & ~jaw & ~face, INK)
    s.put(jaw, BEARD[2])
    s.put(jaw & d.h((11, 22), (15, 25), (17, 31), (22, 35), (24, 41), (12, 38)), BEARD[1])
    s.put(jaw & d.h((26, 34 + dy), (31, 33 + dy), (36, 27), (37, 34), (31, 38 + dy), (26, 37 + dy)), BEARD[3])
    P.nose(d, SKIN, "broad")
    P.eyes(d, SKIN, (kit.hx("c08a4a"), kit.hx("6b3a34")), "stern")
    d.stamp(["wgmw", "wmmw"], 21, 22.6, {"w": P.SCLERA, "g": P.GLINT, "m": BEARD[2]})     # the milky eye and its scar
    s.put(face & ~jaw & d.h((18, 26), (23, 25.6), (27, 26.4), (26, 30), (19, 30)), SKIN[3])
    s.put(face & ~jaw & (s.line(d.at(24, 26), d.at(21, 30)) | s.line(d.at(25, 26), d.at(22, 30))), SKIN[5])
    P.mouth(d, SKIN, "grim", "talk", 25, 31 if not talk else 32)
    P.brows(d, (BEARD[2], BEARD[3]), *P.BROW_STERN, y=0.4)
    # helm: rim, vented drum, the roof running up into the chimney; then the open shutter at the cheek
    drum = d.poly((12, 16), (13, 8), (31.6, 7.4), (32.6, 15))
    d.shape(drum, HELM[2], [(d.poly((9, 17), (9, 7), (16, 7), (15.6, 17)), HELM[1]),
                            (d.poly((27, 7), (35, 7), (35, 16), (27, 16)), HELM[3])])
    x, y = d.at(17, 10)
    for x0 in (x, x + 5, x + 10):
        s.put(s.rect(x0, y, x0 + 2, y + 3), HELM[0])
    roof = d.poly((9.6, 9.6), (10, 8), (15, 6.6), (19, 4), (26, 3.8), (29.6, 6), (34.4, 7.4), (34.8, 8.8), (22, 9.4))
    d.shape(roof, HELM[3], [(d.poly((6, 11), (12, 5), (19, 3), (20, 4), (15, 11)), HELM[2]),
                            (d.poly((24, 3), (28, 3), (36, 8), (28, 8)), HELM[4])])
    d.stamp(["kabbccdk", ".kabcck.", ".kabcck.", "kkabcckk"], 19, 1, {"k": INK, "a": HELM[1], "b": HELM[2], "c": HELM[3],
                                                            "d": HELM[4]})
    rim = d.poly((5.6, 18.4), (6.4, 14.8), (35.6, 13.4), (37.4, 14.8), (37, 17), (20, 17.6))
    d.shape(rim, HELM[3], [(d.poly((4, 20), (5, 13), (13, 13), (13, 20)), HELM[2]),
                           (d.poly((5, 17), (20, 16.6), (39, 15.6), (40, 19), (5, 20)), HELM[1])])
    d.stamp(["kkkkkkkkkk.", "kabbbbbbbck", "kabccccdddk", "kabkkkkkkck", "kabccccdddk", "kabbbbbbbck", "kabkkkkkkck",
             "kabccccdddk", "kabbbbbbbck", "kabkkkkkkck",
             "kabccccdddk", "kabbbbbbbck", ".kaaaaaaakk", "..kkkkkkk.."], 5, 18, {"k": HELM[0], "a": HELM[1], "b": HELM[2],
                                                            "c": HELM[3], "d": HELM[4]})
    return d.done()


# --- sprite ----------------------------------------------------------------------------------
HELM_ART = [".......c.........",
            "......bcd........",
            "......bcd........",
            "......kkk........",
            ".....bbccd.......",
            "....bbcccddd.....",
            "..aaaaabbbbbbb...",
            "...bkkckkckkd....",
            "...bkkckkckkd....",
            "...abbbbccccc....",
            ".bbcccccccddddd..",
            ".aaabbbbbbbbbbb.."]
LOUVRE = ["abbcc", "accdd", "akkkk", "accdd", "akkkk", "accdd", "akkkk", ".abbb"]


def frame(kind, f):
    b = P.beat(kind, f)
    (dx, dy), (hx, hy) = b["body"], b["head"]
    s = Spr(48)
    talk = kind == "talk"
    lag = b["lag"]
    key = {"k": HELM[0], "a": HELM[1], "b": HELM[2], "c": HELM[3], "d": HELM[4]}
    if talk:
        far, pose, elbow = (((36, 33), "palm", (33, 35)), ((38, 28), "wide", (34, 33)), ((38, 30), "palm", (34, 34)),
                            ((36, 34), "palm", (33, 35)))[f]
        P.sleeve(s, [(29 + dx, 28 + dy), elbow, far], COAT, far=True)
        P.hand(s, *far, pose, SKIN)
    P.boots(s, BOOT, (18, 25), top=38, trousers=COAT)
    body = s.blob([(24 + dx, 24 + dy), (17 + dx, 25 + dy), (15 + dx, 29 + dy), (16.6, 34), (15.6, 40), (23, 41), (31, 40),
                   (30, 34), (31.4 + dx, 29 + dy), (30 + dx, 25 + dy)])
    P.shape(s, body, COAT[2], [(s.rect(12, 24, 18, 42), COAT[1]), (s.blob([(27, 24), (34, 24), (34, 42), (28, 42)]), COAT[3]),
                               (s.rect(12, 34 + dy, 34, 35 + dy), BOOT[1]), (s.rect(23, 36 + dy, 23, 41), COAT[0])])
    s.stamp([".kk.", "kaak", "keek", "kbbk", ".kk."], 25 + dx, 27 + dy, {"k": COAT[0], "a": BRASS[4], "b": BRASS[3],
                                                            "e": BRASS[1]})
    x, y = 19 + hx, 14 + hy
    P.head(s, x, y, SKIN, b["mouth"], b["blink"])
    bk = {"a": BEARD[1], "b": BEARD[2], "c": BEARD[3], "m": P.MOUTH}
    s.stamp(["aa..bbbb", "aabbmmcc", "aabbbbcc", ".aabbcc."], x + 3, y + 6, bk)
    if b["mouth"]:
        s.put(s.rect(x + 7, y + 7, x + 8, y + 6 + b["mouth"]), P.MOUTH)
    P.layer(s, lambda p: p.stamp(HELM_ART, x - 3, y - 10, key))
    P.layer(s, lambda p: p.stamp(LOUVRE, x - 1, y + 2, key))
    # the short cape over the near shoulder
    top = s.blob([(23 + dx, 24 + dy), (17 + dx, 24 + dy), (13 + dx, 27 + dy), (12.4 + lag, 36.4), (16 + lag, 35.6),
                  (19.6 + lag, 37), (21.6 + dx, 31 + dy), (24 + dx, 27 + dy)])
    # spear, upright on the near side, thumped once while he talks
    up = (0, 1, 0, 0)[f] if talk else 0
    sx = 10
    P.fill(s, s.rect(sx, 12 - up, sx + 1, 45 - up), WOOD[2])
    s.put(s.rect(sx, 12 - up, sx, 45 - up), WOOD[3])
    s.stamp(["..kk..", ".kbck.", ".kbck.", "kbbcck", "kbbcck", "kbbcck", ".kbck.", ".kbck.", "kaaaak"], sx - 2, 3 - up,
            {"k": INK, "a": BRASS[1], "b": BRASS[1], "c": BRASS[2]})
    sw = b["sway"]
    P.layer(s, lambda p: p.stamp([".rRR", "rrR.", "rr..", ".rr."] if sw else [".rRR", ".rR.", "rr..", "rr.."], sx - 3, 13 - up,
                                 {"r": CAPE[2], "R": CAPE[3]}))
    P.sleeve(s, [(18 + dx, 28 + dy), (15 + dx, 34 + dy), (12, 33 - up)], COAT)
    P.shape(s, top, CAPE[2], [(s.blob([(11, 27), (15 + dx, 28 + dy), (15.4 + lag, 38), (10, 38)]), CAPE[1]),
                              (s.blob([(15 + dx, 25 + dy), (19 + dx, 23 + dy), (24 + dx, 24 + dy), (21 + dx, 27 + dy)]),
                               CAPE[3])])
    P.hand(s, sx + 1, 32 - up, "grip", SKIN)
    return s


FILES = {"npcs/hask.png": lambda: P.sheet(frame)}
