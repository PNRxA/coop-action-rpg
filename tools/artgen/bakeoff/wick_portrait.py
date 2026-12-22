"""Wick's dialogue portrait: a native 48x48 bust, neutral and talking.

Three-quarter view facing right. The flame of his lighting pole stands at the right edge and is
the key light; the back of the head, the neck and the coat fall into violet shadow. Every form is
an outline of hand-chosen points with its light and shadow planes laid on top as separate shapes.
The head shapes go through one tilt transform, so both cells share the same volumes.
"""
from __future__ import annotations

import numpy as np

import kit as K
import raster as R
from kit import INK, hx, ramp
from palette import GOLD_D, GOLD_L
from palette import INK as FRAME_INK

SKIN = ramp("4b2342", "823f49", "b9684e", "dd9763", "f5c78c", "ffe9b8")
WHITE = ramp("342c56", "625c88", "9a94b0", "cfc6c4", "f3e8cf", "fffbe6")
FELT = ramp("22132a", "40222f", "663834", "8f563a", "bd8248", "e4b468")
COAT = ramp("33182e", "62352e", "96602b", "c78e33", "ebbe50", "fbe08a")
POLE = ramp("2a1830", "553034", "8a5238", "c08448")
BACK = hx("4a3a28")


def background():
    """The panel shared by all portraits: vignetted colour and a dithered corner."""
    s = K.Spr(48)
    base = np.array(BACK[:3], dtype=np.float32)
    yy, xx = np.mgrid[0:48, 0:48]
    d = np.hypot(xx - 23.5, yy - 20) / 34.0
    shade = np.clip(1.25 - d, 0.55, 1.2)[..., None]
    s.rgba[..., :3] = np.clip(base * shade, 0, 255).astype(np.uint8)
    s.rgba[..., 3] = 255
    s.put(((xx + yy) % 4 == 0) & (xx + yy < 18), tuple(int(min(255, c * 1.35)) for c in BACK[:3]) + (255,))
    return s


def frame(s):
    s.put(s.rect(0, 0, 47, 0) | s.rect(0, 47, 47, 47) | s.rect(0, 0, 0, 47) | s.rect(47, 0, 47, 47), FRAME_INK)
    s.put(s.rect(1, 1, 46, 1) | s.rect(1, 1, 1, 46), GOLD_L)
    s.put(s.rect(1, 46, 46, 46) | s.rect(46, 1, 46, 46), GOLD_D)


class Bust:
    """Drawing helpers of one cell: `h` takes head points (tilted), `b` takes fixed points."""

    def __init__(self, tilt, shift):
        self.s = background()
        self.tilt, self.shift = tilt, shift

    def pts(self, pts):
        return K.xform(pts, (22 + self.shift[0], 33 + self.shift[1]), self.tilt, pivot=(22, 33))

    def at(self, x, y):
        px, py = self.pts([(x, y)])[0]
        return int(round(px)), int(round(py))

    def h(self, *pts):
        return self.s.blob(self.pts(pts))

    def b(self, *pts):
        return self.s.blob(pts)

    def fill(self, mask, col, outline=INK):
        if outline is not None:
            self.s.put(R.dilate(mask) & ~mask, outline)
        self.s.put(mask, col)

    def stamp(self, art, x, y, key):
        x, y = self.at(x, y)
        self.s.stamp(art, x, y, key)


def _coat(d):
    """Stooped shoulders, satchel strap, big turned-up collar."""
    s = d.s
    body = d.b((-2, 49), (0, 40), (4, 35), (12, 32), (26, 34), (34, 38), (38, 43), (39, 49), (20, 54))
    d.fill(body, COAT[2])
    s.put(body & d.b((-3, 50), (-1, 38), (4, 33.6), (7, 35), (4, 40), (4, 50)), COAT[1])
    s.put(body & d.b((31, 38), (35, 40), (38, 45), (38, 50), (32, 50), (32, 43)), COAT[3])
    s.put(body & d.b((33, 39), (36, 41), (38, 45), (36, 46), (34, 42)), COAT[4])
    strap = body & s.poly([(3, 33), (7, 33), (12, 48), (8, 48)])
    s.put(R.shift(strap, 1, 0) & body, COAT[0])
    s.put(strap, FELT[2])
    s.put(strap & ~R.shift(strap, 1, 0), FELT[3])
    collar = d.b((8, 34), (9.4, 31), (12, 32), (17, 38), (23, 44), (22, 48), (17, 46), (11, 40))
    d.fill(collar, COAT[3], COAT[0])
    s.put(collar & d.b((11, 31), (17, 36), (25, 44), (23, 46), (15, 39), (10, 34)), COAT[1])


def _pole(d, flick):
    """The lighting pole at the right edge with its hook and flame."""
    s = d.s
    # warm haze on the panel behind the flame, two flat steps
    glow = s.ell(40.5, 9, 9, 9)
    s.put(glow, hx("6b4a2a"))
    s.put(s.ell(40.5, 9, 6, 6.5), hx("8f5f2c"))
    s.put(s.rect(39, 16, 42, 47), INK)
    s.put(s.rect(40, 16, 40, 46), POLE[2])
    s.put(s.rect(41, 16, 41, 46), POLE[1])
    s.put(s.rect(40, 17, 40, 22), POLE[3])
    cup = ["kkkkkk", "kabbck", ".kabk."]
    s.stamp(cup, 38, 13, {"k": INK, "a": K.GOLD[4], "b": K.GOLD[3], "c": K.GOLD[1]})
    flames = [["...o....", "...oo...", "..oyo...", "..oyyo..", ".oyyyo..", ".oywyyo.", ".oywwyo.", "..owwo.."],
              ["....o...", "..o.oo..", "..ooyo..", "..oyyo..", ".oyyyyo.", ".oywyyo.", ".oywwyo.", "..owwo.."]]
    s.stamp(flames[flick], 37, 5, {"o": K.EMBER[3], "y": K.EMBER[4], "w": K.EMBER[5]})


def _hand(d):
    """Fist round the pole at the lower right."""
    s = d.s
    cuff = s.poly([(34, 47), (35, 43), (45, 43), (46, 47)])
    d.fill(cuff, COAT[3])
    s.put(s.rect(35, 45, 38, 47), COAT[2])
    art = [".kkkkkk.",
           "kdcccddk",
           "kcssssbk",
           "kddccdak",
           "kcsssbbk",
           "kbdccbak",
           "kcssbbak",
           ".kkkkkk."]
    s.stamp(art, 36, 37, {"k": INK, "s": SKIN[4], "c": SKIN[3], "d": SKIN[2], "b": SKIN[2], "a": SKIN[1]})


def _head(d, talk):
    s = d.s
    dy = 2 if talk else 0
    # hair behind the ear
    hair = d.h((10, 16), (8.4, 22), (6, 27), (7.4, 29.6), (5.6, 32), (9, 33.6), (13, 34), (18, 32), (18, 16))
    d.fill(hair, WHITE[2])
    s.put(hair & d.h((9, 14), (7, 24), (4, 28), (7, 30), (4, 33), (9, 35), (10.4, 28), (11.6, 16)), WHITE[1])
    s.put(hair & d.h((13.2, 17), (12, 23), (12.4, 28), (10.4, 32.6), (14, 32), (15, 26), (16, 17)), WHITE[3])

    # face: base, shadowed temple and jaw, shade under the brim, lit cheek and forehead
    face = d.h((15, 13), (14.5, 20), (15.5, 28), (18, 33), (26, 35), (32, 32), (34.4, 28), (34.4, 25), (35, 20.6), (34, 13))
    d.fill(face, SKIN[3])
    s.put(face & d.h((12, 12), (12, 30), (18, 36), (21, 32), (18.6, 27), (19, 21), (21, 12)), SKIN[2])
    s.put(face & d.h((12, 10), (12, 18), (24, 17.6), (36, 16.6), (37, 10)), SKIN[1])
    s.put(face & d.h((20.4, 27.4), (22, 25.6), (26, 25.4), (28, 27.4), (27, 30.6), (22, 31)), SKIN[4])
    s.put(face & d.h((34, 25), (37, 24), (37, 30), (34, 30)), SKIN[4])

    # ear
    ear = d.h((13.2, 20.4), (15.6, 19.4), (17.4, 22), (16.8, 26), (14.8, 27.6), (13.2, 25))
    d.fill(ear, SKIN[3], None)
    s.put(ear & d.h((14.8, 21.6), (16.4, 22.4), (15.8, 25.4), (14.4, 24.6)), SKIN[1])

    # beard: one mass with wavy ends, its shadow side, then three big locks
    beard = d.h((15.4, 26), (13.8, 31), (12.6, 36 + dy / 2), (15, 38 + dy), (15.4, 41 + dy), (19, 41 + dy), (21, 45 + dy),
                (25, 43 + dy), (28.6, 44.4 + dy), (31, 39.6 + dy), (34.6, 37.4 + dy), (36, 31), (31, 29.6), (25, 31), (19.5, 30.6))
    d.fill(beard, WHITE[3])
    s.put(beard & d.h((14, 24), (11, 33), (11, 38 + dy), (15, 43 + dy), (20, 43 + dy), (18.6, 37 + dy), (19, 33), (18, 28)), WHITE[2])
    s.put(beard & d.h((12, 32), (11, 37), (15, 43 + dy), (17.4, 42 + dy), (15.6, 38 + dy), (15, 33)), WHITE[1])
    s.put(beard & d.h((26, 39 + dy), (31, 35 + dy), (37, 31), (35, 38 + dy), (31, 41 + dy), (28, 45 + dy), (27, 42 + dy)), WHITE[4])
    s.put(beard & d.h((20, 37 + dy), (22.6, 37 + dy), (24, 40 + dy), (22, 44 + dy), (20.4, 41 + dy)), WHITE[4])
    s.put(beard & d.h((24.6, 38.4 + dy), (26, 38.4 + dy), (25.8, 42 + dy), (24.4, 45 + dy), (23.4, 44 + dy), (24.8, 41 + dy)), WHITE[2])

    # mouth
    if talk:
        mouth = d.h((24.6, 32.4), (29, 32), (33.4, 32.4), (32.6, 36.6), (29, 38.2), (25.4, 36.6))
        s.put(R.shift(mouth, 0, 1) & beard, SKIN[2])
        s.put(mouth, hx("3a1230"))
        s.put(mouth & d.h((26.4, 36.6), (29, 35.4), (32, 36.4), (29, 40)), hx("b84a4c"))
    else:
        smile = ["d......d", "kd....dk", ".kkkkkk.", "..mccm..", "..aaaa.."]

    # moustache: two swept masses with upturned tips, meeting under the nose
    m = d.h((30.6, 30), (26, 29), (22, 30.6), (19.4, 33), (17.4, 32.6), (16.8, 34.6), (20.4, 36), (25, 35), (30.6, 33),
            (34, 34.4), (37.4, 33.8), (37.8, 31.4), (36, 31.6), (34, 29.6))
    s.put(R.dilate(m) & ~(beard | face | hair | m), INK)
    s.put(R.shift(m, 0, 1) & (beard | face) & ~m, WHITE[2])
    s.put(R.shift(m, 0, -1) & (beard | face) & ~m, SKIN[1])
    s.put(m, WHITE[4])
    s.put(m & d.h((16, 34), (20, 37), (26, 36), (30.6, 34), (29.6, 32.6), (24, 33.6), (20, 34.6)), WHITE[3])
    if not talk:
        s.stamp(smile, 26, 33, {"k": SKIN[0], "d": WHITE[2], "m": SKIN[2], "c": SKIN[3], "a": WHITE[2]})

    # nose: narrow lit bridge, big round bulb that breaks the far cheek line
    bridge = d.h((29.4, 17), (31.6, 17), (32.4, 21), (34, 25), (30, 26), (29.6, 21))
    bulb = d.h((28.6, 27), (30, 24.6), (33, 23.2), (36.4, 24), (37.8, 26.6), (37, 29.4), (34, 30.8), (30.6, 30.4), (28.8, 29))
    nose = bridge | bulb
    inside = face | m | beard
    s.put(R.dilate(bulb) & ~nose & ~inside, INK)
    s.put(R.shift(bridge, -1, 0) & ~nose & face, SKIN[2])
    s.put((R.shift(bulb, -1, 0) | R.shift(bulb, 0, 1)) & ~nose & inside, SKIN[1])
    s.put(nose, SKIN[3])
    s.put(bridge & d.h((30.4, 18), (32, 18), (33, 23), (34, 26), (31, 26)), SKIN[4])
    s.put(bulb & d.h((31, 25.8), (33, 23), (37, 23), (39, 26), (37, 28.4), (34, 28.8), (31.4, 27.8)), SKIN[4])
    s.put(bulb & d.h((28, 28.4), (31, 29.4), (35, 29.6), (38, 28.4), (35, 32), (29, 32)), SKIN[2])
    x, y = d.at(34, 25)
    s.put(s.px((x, y), (x + 1, y), (x + 1, y + 1)), SKIN[5])


def _eyes(d, talk):
    key = {"k": SKIN[0], "d": SKIN[1], "m": SKIN[2], "w": WHITE[4], "g": WHITE[5], "i": hx("8a4a2a"), "p": INK, "l": SKIN[4]}
    if talk:
        near = ["...kkkk.", "..kwppgk", "m.kwipwk", ".m.wiiw.", "m...mmm."]
        far = ["kkk.", "wpgk", "wiwk", ".mm."]
    else:
        near = ["...kkkk.", "m.kwpgwk", ".mkwiiwk", "m..mllm.", ".m.lmml."]
        far = ["kkk.", "wpgk", "wiwk", "mlm."]
    d.stamp(near, 19, 21, key)
    d.stamp(far, 32, 21, key)


def _brows(d, talk):
    up = -2.2 if talk else -1.2
    s = d.s
    near = d.h((17, 22 + up), (17.6, 19.4 + up), (20.6, 17 + up), (24, 16.4 + up), (28.4, 18 + up), (28, 20 + up), (24, 18.8 + up),
               (20.6, 20.4 + up), (18.6, 22.4 + up))
    far = d.h((31.6, 18 + up), (34, 17 + up), (37, 18.4 + up), (38.2, 21 + up), (36, 20.6 + up), (32, 19.8 + up))
    for m in (near, far):
        # the shadow stays on the face: only where skin continues below it
        skin = np.zeros((48, 48), bool)
        for c in SKIN[1:5]:
            skin |= np.all(s.rgba[..., :3] == np.array(c[:3]), axis=-1)
        s.put(R.shift(m, 0, 1) & ~m & R.shift(skin, 0, -1), SKIN[1] if talk else SKIN[2])
        s.put(m, WHITE[4])
    s.put(near & d.h((16, 23 + up), (16.6, 18 + up), (20.4, 16 + up), (20.6, 21 + up)), WHITE[2])
    s.put(near & d.h((20, 21.4 + up), (24, 19 + up), (29, 19.4 + up), (28, 21 + up)), WHITE[3])


def _hat(d):
    s = d.s
    # crown, folded over backwards into a soft drooping tip
    crown = d.h((9, 14), (8.6, 10.6), (6.4, 9), (3.4, 8.6), (3, 6.2), (6.4, 4.6), (12, 4), (19, 3.4), (25, 5.4), (29, 9.4), (31, 14), (20, 16))
    d.fill(crown, FELT[2])
    s.put(crown & d.h((1, 10), (5, 7.6), (9, 7), (12, 10), (12, 16), (7, 15), (8, 12)), FELT[1])
    s.put(crown & d.h((12, 4), (19, 2.6), (25, 4), (31, 11), (32, 16), (27, 15), (24, 9), (19, 6.6)), FELT[3])
    s.put(crown & d.h((20, 3.6), (25, 5), (29, 9), (31, 13), (28, 12), (24, 7.4)), FELT[4])
    s.put(crown & d.h((14, 6), (17, 8), (18.4, 13), (16, 13), (15.4, 9.6)), FELT[1])
    band = crown & d.h((7, 10.4), (20, 11.6), (33, 9.6), (34, 15), (20, 17), (7, 15))
    s.put(band, COAT[1])
    s.put(band & d.h((19, 11), (34, 8), (34, 16), (20, 17)), COAT[2])
    s.put(band & d.h((26, 10), (34, 8), (34, 16), (27, 16)), COAT[3])
    # brim: a wide floppy leaf, drooping at the back, front edge dipping toward the light
    brim = d.h((2.6, 18.4), (3.6, 14.6), (8, 13), (18, 13.8), (26, 12.8), (31, 10.6), (35, 10.4), (37.4, 12), (36.4, 13.4), (33.6, 14.8), (28, 16.6),
               (20, 17.2), (11, 17), (6, 19), (3.8, 20.6))
    d.fill(brim, FELT[3])
    s.put(brim & d.h((1, 21), (2, 14), (8, 12), (12, 14), (11, 19)), FELT[2])
    s.put(brim & d.h((3, 22), (8, 16), (20, 15.8), (29, 15), (34, 13), (38, 12.4), (35, 17), (20, 19)), FELT[1])
    s.put(brim & d.h((23, 13), (31, 10), (37, 10), (36, 12), (31, 13.2), (26, 14.4)), FELT[4])


def portrait(k):
    """48x48 RGBA array: k = 0 neutral, 1 talking."""
    talk = k == 1
    d = Bust(-5.0 if talk else 0.0, (0, 0))
    _pole(d, k)
    _coat(d)
    _head(d, talk)
    _eyes(d, talk)
    _hat(d)
    _brows(d, talk)
    _hand(d)
    frame(d.s)
    return d.s.rgba.copy()
