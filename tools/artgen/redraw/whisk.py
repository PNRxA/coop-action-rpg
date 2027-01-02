"""Whisk, one of the Caretaker's hand-brushes: npcs/whisk.png and the portrait.

Knee-high. A block of walnut that stands on its own bristles, its handle up behind it like a tail with a loop of
thread, two eyes where the maker's stamp was, wire for arms, and always a list. The bristles do the feeling: they
spread when it is pleased, stand up when it isn't.
"""
from __future__ import annotations

import artkit as kit
from artkit import INK, Spr
from redraw import people_kit as P
from redraw.eaves_kit import BONE, LINEN, TICK, TIN, WALNUT

R = kit.R
WOOD = kit.ramp("3a2030", "5e3c40", "85585a", "ac7f72", "d0a78e", "ecd0b0")         # a brush is handled: paler than a beam
HAIR = kit.ramp("3c2f46", "6e5e68", "a89684", "d2c09c", "eedfb8", "fff4d6")         # horsehair
PAPER = BONE


# --- portrait --------------------------------------------------------------------------------
def portrait(talk):
    d = P.Bust(talk, kit.hx("4c4468"), tilt=-3.0)
    s = d.s
    # handle, going up out of the frame behind, a loop of thread through its end
    h = d.poly((13, 14), (9.4, 9), (8, 3), (9, -3), (17, -3), (17.4, 3), (20, 8), (24, 12))
    d.shape(h, WOOD[2], [(d.poly((14, -3), (18, -3), (18, 3), (21, 8), (26, 13), (20, 13), (15.4, 6)), WOOD[3])])
    e = d.poly((11.4, 1), (14.6, 1), (14.6, 5), (11.4, 5))
    s.put(e, INK)
    lp = s.limb([d.at(13, 3), d.at(7, 6), d.at(4.6, 12), d.at(7, 17)], 0.8)
    s.put(R.dilate(lp) & ~lp & ~h, INK)
    s.put(lp, TICK[3])
    s.put(lp & ~R.shift(lp, 0, 1), TICK[4])
    # bristles: a skirt of them, cut by the frame, two rows
    up = 1.6 if talk else 0
    br = s.poly([(8, 33), (41, 33), (45 + up, 41), (47 + up, 50), (0 - up, 50), (3 - up, 41)])
    d.shape(br, HAIR[3], [(s.poly([(-2, 33), (12, 33), (9, 50), (-2, 50)]), HAIR[2]), (s.poly([(35, 33), (48, 33), (48, 50), (40, 50)]), HAIR[4])])
    for i in range(9):
        x0, x1 = 10 + i * 3.6, 4 + i * 5 + (up if i > 4 else -up)
        s.put((s.line((x0, 36), (x1, 48)) | (s.line((x0 + 1, 36), (x1 + 1, 48)) if i % 3 == 0 else s.px((0, 0)))) & R.erode(br), HAIR[1 if i % 3 == 0 else 2])
    for x in (13, 22, 31, 37):
        s.put(s.rect(x, 41, x, 45) & br, HAIR[5])
    # the block: rounded, worn, dovetailed at one end
    m = d.h((6, 34), (5.4, 27), (6, 18), (9, 12.6), (16, 10.6), (27, 10), (37, 11.4), (41.6, 16), (42.6, 25), (41.6, 33.6), (36, 36), (12, 36.4))
    d.shape(m, WOOD[3], [(d.h((4, 36), (4, 14), (10, 11), (12, 20), (12, 37)), WOOD[2]),
                         (d.h((4, 31), (20, 33), (43, 30), (43, 38), (4, 38)), WOOD[2]),
                         (d.h((17, 11), (28, 9.4), (38, 12), (41, 16), (30, 14.4), (18, 14.6)), WOOD[4])])
    for pts in (((10, 17.6), (16, 16.4), (21, 17)), ((34, 28.6), (38, 28), (41, 28.6)), ((9, 30), (14, 30.6))):
        q = [d.at(*p) for p in pts]
        for a, b in zip(q, q[1:]):
            s.put(s.line(a, b) & m, WOOD[1])
    ch = d.poly((37, 12), (42, 12), (42, 17), (40, 16.6))                    # a chip out of the corner: a table leg, once
    s.put(ch & m, WOOD[5])
    # eyes: two round bone inlays, wide, one brow a tuft of dust it hasn't noticed
    for i, (x, rx) in enumerate(((19.5, 5.2), (32.6, 4.6))):
        cx, cy = d.pts([(x, 22.4)])[0]
        o = s.ell(cx, cy, rx + 0.9, 5.9)
        s.put(o & m, WOOD[0])
        w = s.ell(cx, cy, rx, 5.0)
        s.put(w, PAPER[4])
        s.put(w & ~s.ell(cx + 0.6, cy - 1, rx, 4.8), PAPER[3])
        lk = 1.4 if not talk else 0.4
        pu = s.ell(cx + lk, cy + (0.8 if not talk else -0.6), 2.7, 3.1)
        s.put(pu & w, TICK[1])
        s.put(s.ell(cx + lk + 0.3, cy + (1.4 if not talk else 0), 1.5, 1.7) & w, INK)
        s.put(s.rect(int(cx + lk), int(cy) - 2, int(cx + lk) + 1, int(cy) - 1) & w, PAPER[5])
    b = -1.6 if talk else 0
    for pts, k in (([(13.6, 16.6 + b), (18, 14.2 + b), (23.4, 15.4 + b), (23, 16.8 + b), (18, 16.2 + b), (14.6, 18 + b)], 2), ([(29, 15.6 + b), (33, 14 + b), (37, 15.8 + b), (36.4, 17 + b), (33, 15.8 + b), (29.4, 17 + b)], 2)):
        s.put(d.h(*pts) & R.dilate(m), HAIR[k - 1])
    if talk:
        o = d.h((23, 29.6), (27, 28.8), (30.4, 29.6), (29.6, 33), (26.6, 34), (23.8, 33))
        s.put(R.dilate(o) & m, WOOD[1])
        s.put(o, P.MOUTH)
        s.put(o & ~R.shift(o, 0, -1), P.TONGUE)
    else:
        d.stamp(["k....k", ".kkkk."], 24, 30.4, {"k": WOOD[0]})
    # the list, held up on a wire arm: ticks down one side of it, more to come
    arm = s.limb([(43, 36), (45, 33), (42, 30)], 0.9)
    P.fill(s, arm, TIN[3])
    ls = s.poly([(33, 31), (44, 30), (45, 46), (39, 48), (34, 48)])
    d.shape(ls, PAPER[4], [(s.poly([(31, 30), (36, 30), (37, 49), (31, 49)]), PAPER[3])])
    for i, y in enumerate((34, 37, 40, 43)):
        s.put(s.rect(39, y, 42 - i % 2, y), TICK[1])
        if i < 3:
            s.put(s.px((36, y), (37, y - 1)), kit.hx("a75d6b"))
            s.put(s.px((35, y - 1)), kit.hx("a75d6b"))
    s.stamp(["KKK", "KtT", "KtT", "KKK"], 41, 28, {"K": INK, "t": TIN[3], "T": TIN[4]})
    return d.done()


# --- sprite ----------------------------------------------------------------------------------
BLOCK = [".bcccddddde..",
         "bbcccccddddde",
         "bbcccccccdddd",
         "bbccccccccddd",
         "bbccccccccddd",
         "abbccccccccdd",
         ".abbbbbbbccc."]
WKEY = {"a": WOOD[1], "b": WOOD[2], "c": WOOD[3], "d": WOOD[4], "e": WOOD[5], "K": INK}


def frame(kind, f):
    talk = kind == "talk"
    s = Spr(48)
    dy = (0, 0, 1, 1)[f] if not talk else (0, -1, 0, -1)[f]
    lean = (0, 0, 1, 0)[f] if talk else 0
    spread = (0, 0, 1, 1)[f] if not talk else (0, 1, 0, 1)[f]
    x, y = 17 + lean, 30 + dy
    # handle with its loop of thread
    hd = s.poly([(x + 1, y + 3), (x - 1.4, y - 2), (x - 2, y - 8), (x + 1.6, y - 8.4), (x + 2.4, y - 3), (x + 6, y + 1)])
    P.shape(s, hd, WOOD[2], [(s.poly([(x, y - 9), (x + 3, y - 9), (x + 3, y - 3), (x + 7, y + 2), (x + 3, y + 2)]), WOOD[3])])
    s.put(s.px((x - 1, y - 7), (x - 1, y - 6)), INK)
    sw = (0, 1, 1, 0)[f]
    lp = s.line((x - 2, y - 6), (x - 5, y - 4)) | s.line((x - 5, y - 4), (x - 5 - sw, y))
    s.put(R.dilate(lp) & ~s.alpha, INK)
    s.put(lp, TICK[4])
    # bristles: what it stands on
    n = 13
    fl = 45
    top = y + 7
    br = s.poly([(x, top), (x + n - 1, top), (x + n + spread, fl + 1), (x - 1 - spread, fl + 1)])
    P.fill(s, br, HAIR[3])
    for i in range(-1, n + 2, 3):
        s.put(s.line((x + i, top), (x + i + (1 if i > 6 else -1) * spread, fl)) & br, HAIR[1])
        s.put(s.line((x + i + 1, top), (x + i + 1 + (1 if i > 6 else -1) * spread, fl)) & br, HAIR[2 if i < 5 else 4])
    s.put(br & s.rect(0, top, 47, top), HAIR[1])
    # block and face
    P.layer(s, lambda p: p.stamp(BLOCK, x, y, WKEY))
    blink = not talk and f == 3
    for ex in (x + 5, x + 9):
        if blink:
            s.put(s.rect(ex, y + 4, ex + 1, y + 4), WOOD[0])
        else:
            s.put(s.rect(ex - (1 if ex < x + 8 else 0), y + 2, ex + 1, y + 4), PAPER[4])
            s.put(s.rect(ex, y + 2 + (1 if not talk else 0), ex + 1, y + 3 + (1 if not talk else 0)), INK)
    if talk and f in (1, 3):
        s.put(s.rect(x + 7, y + 5, x + 8, y + 6), P.MOUTH)
    # near arm: wire, on the hip or ticking things off; far arm holds the list out
    ly = y + (3 if not talk else (3, 1, 2, 1)[f])
    a = s.line((x + 12, y + 5), (x + 15, ly + 3))
    s.put(R.dilate(a) & ~s.alpha, INK)
    s.put(a, TIN[4])
    P.layer(s, lambda p: p.stamp(["pppp.", "qtttp", "ppppp", "qttpp", "ppppp", "qtttp", ".pppp"], x + 14, ly, {"p": PAPER[4], "q": kit.hx("a75d6b"), "t": TICK[2]}))
    pts = [(x + 1, y + 5), (x - 2, y + 7), (x + 1, y + 9)] if not talk else [(x + 2, y + 6), (x + 6, y + 9 - (f % 2)), (x + 12, y + 6 - (0, 1, 3, 1)[f])]
    m = s.line(pts[0], pts[1]) | s.line(pts[1], pts[2])
    s.put(R.dilate(m) & ~m, INK)
    s.put(m, TIN[4])
    if talk:                                                                # a stub of pencil in it
        e = pts[2]
        s.stamp(["kKK", "Ktt", "KKK"], e[0], e[1] - 1, {"K": INK, "t": TICK[4], "k": INK})
    return s


FILES = {"npcs/whisk.png": lambda: P.sheet(frame)}
