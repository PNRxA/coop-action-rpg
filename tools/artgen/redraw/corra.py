"""Corra Windlass, last warden of the Galewell: npcs/corra.png and her portrait.

The wind of the shaft never stops, so everything loose on her points back: short white hair and a
long rose prayer-cloth scarf. The rest is lashed down: slate canvas coat, a thick coil of rope across
the body, rope-wound forearms, and a small teal wind-lantern swinging on a line at the hip.
"""
from __future__ import annotations

import artkit as kit
from artkit import INK, TEAL, Spr
from redraw import people_kit as P

R = kit.R
SKIN = P.BROWN
HAIR = kit.ramp("3a3260", "6c6690", "a5a0b8", "d6cecb", "f5ecd6")
SCARF = kit.ramp("35173c", "68294c", "a0415a", "cf6a68", "eda287")
COAT = kit.ramp("1a1a36", "2b3658", "41587c", "6684a0", "98b4bc")
ROPE = kit.ramp("3a2438", "6e4a48", "a47c58", "d2ae7a", "eed8a4")
BOOT = kit.ramp("1b1424", "35242f", "583c3e", "7c5a4c")


def _rope(s, pts, r, step, clip=None):
    """A strand of rope: a tube with a lit upper side and even slanted twists."""
    m = s.limb(pts, r)
    if clip is not None:
        m &= clip
    P.shape(s, m, ROPE[2], [(m & ~R.shift(m, 0, 2), ROPE[3])], ROPE[0])
    for (x0, y0), (x1, y1) in zip(pts, pts[1:]):
        n = max(int(max(abs(x1 - x0), abs(y1 - y0)) / step), 1)
        for i in range(n):
            x, y = x0 + (x1 - x0) * i / n, y0 + (y1 - y0) * i / n
            s.put(m & s.line((round(x + r / 2), round(y - r)), (round(x - r / 2), round(y + r))), ROPE[1])


# --- portrait --------------------------------------------------------------------------------
def portrait(talk):
    d = P.Bust(talk, kit.hx("24343f"))
    s = d.s
    # scarf tails blown back behind the shoulder
    t1 = d.b((14, 33), (10, 30), (5, 31.4), (-3, 27), (-3, 35), (3, 38), (9, 36.4), (14, 40))
    d.shape(t1, SCARF[2], [(d.b((-4, 32), (3, 35), (9, 33.6), (15, 37), (14, 43), (-4, 40)), SCARF[1])])
    # hair streaming back in thick locks
    hair = d.poly((34, 12), (31, 7.4), (25, 5), (18, 4.6), (11, 6), (3, 5), (7, 8.6), (2, 11), (6.6, 13.6), (1.6, 17.6),
                  (7.6, 18.6), (4, 23.6), (10, 23.4), (9, 28),
                  (14, 27), (18, 20), (32, 15))
    d.shape(hair, HAIR[3], [(d.poly((2, 17), (9, 15), (15, 17), (20, 14), (20, 30), (0, 30)), HAIR[2]),
                            (d.poly((13, 8), (22, 6), (30, 8), (33, 11.6), (26, 9.6), (18, 9.8)), HAIR[4]),
                            (d.poly((4, 24), (9, 20), (14, 21), (18, 20), (16, 30), (4, 30)), HAIR[1])])
    P.neck(d, SKIN)
    coat = d.b((0, 52), (2, 42), (8, 38), (16, 37), (28, 38), (37, 41), (42, 46), (43, 52))
    d.shape(coat, COAT[2], [(d.b((-2, 54), (0, 41), (7, 37), (9, 42), (8, 54)), COAT[1]),
                            (d.b((29, 38), (37, 40), (44, 47), (44, 54), (35, 54), (34, 44)), COAT[3])])
    face = P.face(d, SKIN, "slim")
    P.hairline(d, face, [
        (d.poly((9, 4), (9, 26), (14.6, 28), (16, 23), (17.4, 18), (21, 15), (25, 16), (28, 14.4), (32, 15), (36, 13.6),
                (36, 4)), HAIR[2]),
        (d.poly((12, 12), (18, 14), (23, 11.4), (28, 12), (32, 13), (36, 11), (36, 4), (12, 4)), HAIR[3])])
    P.ear(d, SKIN)
    # scarf round the neck
    wrap = d.b((9, 41), (9.4, 34.6), (13, 32.4), (18, 36), (26, 38.4), (32, 35.4), (34.6, 38), (33, 43), (25, 46), (15, 45))
    d.shape(wrap, SCARF[2], [(d.b((7, 44), (8, 33), (13, 31), (15, 37), (17, 47), (9, 47)), SCARF[1]),
                             (d.b((22, 40), (30, 38), (34, 35), (36, 39), (30, 42), (24, 43)), SCARF[3])])
    s.put(wrap & s.line((12, 38), (18, 41), (26, 42), (33, 40)), SCARF[1])
    P.nose(d, SKIN, "hook")
    P.eyes(d, SKIN, (kit.hx("5aa09a"), kit.hx("2c5a66")), "soft")
    P.mouth(d, SKIN, "smirk", "grin", 25, 30)
    P.brows(d, (HAIR[2], HAIR[3]), *P.BROW_THIN, lift=0.8, y=0.6)
    # weather: crow's feet, cheek crease, brow line
    for a, b in (((17.4, 27.4), (19, 26.4)), ((22.4, 29), (23.4, 32)),
                 ((20.4, 26.6), (23, 27.4)), ((23, 18), (27, 17.4))):
        s.put(face & s.line(d.at(*a), d.at(*b)), SKIN[1] if a[1] > 28 else SKIN[2])
    # rope coil over the near shoulder and across the chest
    for o in (0, 1, 2):
        _rope(s, [(-2, 40 + 5 * o), (5, 40.6 + 5 * o), (13, 45 + 5 * o), (20, 51 + 5 * o)], 2, 4)
    return d.done()


# --- sprite ----------------------------------------------------------------------------------
HAIR_ART = [["....cccccccc....", "cccccccccccdd...", ".bbcccccccccdd..", "bbbbbccccccccdd.", "..bbbbbccccbb.c.",
             "bbbbbbbbbbb.....",
             "..aabbbbb.......", ".aaaabb.........", "...aaab.........", "....aa.........."],
            ["...ccccccccc....", ".ccccccccccdd...", "bbbcccccccccdd..", ".bbbbccccccccdd.", "bbbbbbbccccbb.c.",
             ".bbbbbbbbbb.....",
             "aaaabbbbb.......", "..aaabb.........", ".aaaaab.........", "....aa.........."]]


def _tail(s, x, y, f, n, w, tones, amp=1.6, phase=0.0):
    """A cloth streaming to the left: the wave runs along it, one column at a time."""
    for part in range(2):
        for i in range(n):
            c = y + i * 0.06 + kit.wave(f, 4, i / 15 + phase, amp * min(1, i / 6))
            top = int(round(c))
            h = w if i < n - 3 else w - (i - n + 3) // 2
            fold = kit.wave(f, 4, i / 15 + phase + 0.25)
            col = s.rect(x - i, top, x - i, top + h - 1)
            if part == 0:
                s.put(R.dilate(col), INK)
            else:
                s.put(col, SCARF[tones[1] if fold > -0.2 else tones[0]])
                s.put(s.rect(x - i, top, x - i, top), SCARF[tones[2] if fold > -0.2 else tones[1]])


def _hair(s, art, x, y):
    """Hair on the head: ink only on the outside, so no line cuts it off from the face."""
    p = Spr(48)
    p.stamp(art, x, y, {"a": HAIR[1], "b": HAIR[2], "c": HAIR[3], "d": HAIR[4]})
    s.put(R.dilate(p.alpha) & ~s.alpha, INK)
    s.over(p)


def frame(kind, f):
    b = P.beat(kind, f)
    (dx, dy), (hx, hy) = b["body"], b["head"]
    s = Spr(48)
    talk = kind == "talk"
    far, pose, elbow = ((34 + dx, 36 + dy), "rest", (33, 33)) if not talk else (
        ((36, 34), "palm", (33, 36)), ((37, 27), "up", (34, 34)), ((38, 30), "wide", (34, 35)), ((37, 34), "palm", (33, 36)))[f]
    _tail(s, 20 + dx, 29 + dy, f, 14, 3, (1, 1, 2), phase=0.3)
    P.sleeve(s, [(29 + dx, 28 + dy), elbow, far], COAT, far=True)
    P.hand(s, *far, pose, SKIN)
    P.boots(s, BOOT, (17, 26), top=38, trousers=COAT)
    lag = b["lag"]
    body = s.blob([(25 + dx, 25 + dy), (19 + dx, 26 + dy), (17 + dx, 30 + dy), (18, 35), (15 - lag, 40), (22, 41), (31, 40),
                   (30, 35), (31.6 + dx, 30 + dy), (30 + dx, 26 + dy)])
    P.shape(s, body, COAT[2], [(s.blob([(14, 25), (19, 25), (20, 34), (19, 42), (12, 42)]), COAT[1]),
                               (s.blob([(28, 24), (34, 24), (34, 42), (28, 42), (27, 34)]), COAT[3]),
                               (s.rect(24, 36, 24, 41), COAT[0])])
    # rope coil across the body
    clip = R.dilate(body)
    for k in (1, 0):
        _rope(s, [(18 + dx, 27 + dy + 4 * k), (24 + dx, 30 + dy + 4 * k), (31 + dx, 36 + dy + 4 * k)], 1.5, 4, clip)
    x, y = 21 + hx, 14 + hy
    P.head(s, x, y, SKIN, b["mouth"], b["blink"])
    _hair(s, HAIR_ART[f % 2], x - 5, y - 3)
    _tail(s, x - 1, 23 + hy, f, 17, 4, (1, 2, 3))
    P.layer(s, lambda p: p.stamp([".bcccddd.", "abbcccddd", ".abbbccc."], x + 1, y + 9,
                                 {"a": SCARF[1], "b": SCARF[2], "c": SCARF[2], "d": SCARF[3]}))
    # wind-lantern, blown back on its line, behind the near arm: forearm wound with rope
    lx = 8 + (0, 1, 1, 0)[f]
    s.put(s.line((18, 35), (lx + 2, 36 - (f == 1))), ROPE[3])
    s.stamp([".kkk.", "kbbbk", "ktTtk", "kTWTk", "kTWTk", "ktTtk", "kbbbk", ".kkk."], lx, 36,
            {"k": INK, "b": BOOT[3], "t": TEAL[3], "T": TEAL[4], "W": TEAL[5]})
    P.hand(s, 17 + dx, 39 + dy, "rest", SKIN)
    s.stamp([".kkkk.", "kabbbk", "kccaak", "kabbbk", "kccaak", ".kkkk."], 14 + dx, 33 + dy,
            {"k": ROPE[0], "a": ROPE[1], "b": ROPE[3], "c": ROPE[2]})
    P.sleeve(s, [(20 + dx, 29 + dy), (17.4 + dx, 32 + dy)], COAT, r0=2.7, r1=2.4)
    return s


FILES = {"npcs/corra.png": lambda: P.sheet(frame)}
