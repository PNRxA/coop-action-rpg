"""Old Fathom's arms: one heavy sleeve of patched sailcloth in three pieces, and the bits of lost street caught in it,
which are the way up (whatever has the pale edge carries).

UPPER, ELBOW and FORE are drawn for every angle the arm may take, in small steps, so the light never turns with
the arm; the engine picks the nearest and sets the joints on whole pixels (`joint`). The gathered elbow covers the seam."""
from __future__ import annotations

import math

import numpy as np

import artkit as K
import raster as R
from redraw.fathom_kit import BLOOD, EDGE, INK, LINE, NIGHT, PEWTER, PLUM, Sculpt, rope, tidy

UPPER = dict(length=170, r0=47, r1=38, seed=1)
FORE = dict(length=88, r0=37, r1=29, seed=4)
# The angles that are drawn (0 right, 90 down): the forearm from elbow to wrist, of the left and of the right hand; the
# upper arm from shoulder to elbow, for both.
FORE_LEFT = [-80 + 5 * k for k in range(28)]                     # -80 .. 55
FORE_RIGHT = [125 + 5 * k for k in range(28)]                    # 125 .. 260
UPPER_BOTH = [247.5 + 7.5 * k for k in range(7)]                 # 247.5 .. 292.5
ELBOW_R = 41
CUT = (0.12, 0.38, 0.74, 0.975)
TONES = (0, 1, 2, 3, 4)


def cell(length):
    """Side of the square cell of a segment; its first joint is in the middle (the anchor)."""
    return 2 * (length + 56)


def snap(deg, drawn):
    """The nearest drawn angle."""
    return min(drawn, key=lambda d: (abs((d - deg + 180) % 360 - 180), d))


def tip(o, deg, length):
    """Where a segment that starts in o ends: whole pixels."""
    x, y = K.polar(o[0], o[1], length, deg)
    return int(round(x)), int(round(y))


def segment(deg, length, r0, r1, seed=0, far=False, cuffed=False):
    """A length of sleeve from its middle towards `deg`: a full tube, sagging folds from either side, patches, rope."""
    n = cell(length)
    mid = n / 2
    a = math.radians(deg)
    ca, sa = K.cos(a), K.sin(a)
    q = lambda u, v: (mid + u * ca - v * sa, mid + u * sa + v * ca)  # noqa: E731
    rad = lambda u: r0 + (r1 - r0) * min(max(u / length, 0), 1) + 2.5 * K.sin(u * 0.075 + seed)  # noqa: E731
    c = Sculpt(n, n)
    c.part([c.tube([(*q(length * k / 8, 0), 0, rad(length * k / 8)) for k in range(9)])], PLUM, tag="cloth", tones=TONES, bias=-0.17 if far else -0.02, cuts=CUT)
    u, k = 8.0, 0
    down = 1 if ca >= 0 else -1                                  # which edge hangs
    while u < length + 6:
        h = [R.hash01(seed, k, j) for j in range(5)]
        s = 1 if k % 2 else -1
        r = rad(u)
        reach = 0.35 + h[0] * 0.75
        lean = (h[1] - 0.5) * 16 + 7 * s
        sag = 5 + 6 * h[2]
        pts = [q(u + lean * t + sag * K.sin(3.14159 * t), s * r * (1.0 - reach * t)) for t in (0, 0.33, 0.66, 1)]
        c.groove(pts, 6.5 + 3 * h[3], 3.0)
        if h[4] > 0.45:                                          # a fork
            c.groove([pts[1], q(u + lean + 11, s * r * 0.35)], 4.5, 2.4, smooth=False)
        u += 13 + 9 * h[4]
        k += 1
    s = c.render(least=14, shadow=0.24)
    X, Y = R.grid(n, n)
    U, V = (X - mid) * ca + (Y - mid) * sa, -(X - mid) * sa + (Y - mid) * ca
    flip = down
    seam = c.a & (abs(V - 0.30 * flip * r1 - 3 * np.round(np.sin(U * 0.05 + seed), 6)) < 0.8) & (U > 14) & (U < length - 8)      # sewn along its length
    s.put(seam, PLUM[1])
    s.put(R.shift(seam, 0, 1) & c.a & (U.astype(int) % 6 < 2) & ~seam, LINE[2])
    for j, (pu, pv, w, h, rmp, sh) in enumerate(((0.30, -0.42, 26, 24, LINE, -1), (0.62, 0.30, 22, 27, NIGHT, 1), (0.84, -0.30, 19, 19, PEWTER, 0))):
        if (j + seed) % 3 == 2 and length < 120:
            continue
        u0, v0 = pu * length, pv * flip * rad(pu * length)
        m = (abs(U - u0 + (V - v0) * 0.10) < w / 2) & (abs(V - v0 - (U - u0) * 0.08) < h / 2) & c.a & (abs(V) < rad(u0) - 2)
        old = s.rgba.copy()
        for t in range(6):
            s.put(m & np.all(old == np.array(PLUM[t], np.uint8), axis=-1), rmp[min(max(t + sh, 0 if rmp is not NIGHT else 1), 3 if rmp is LINE else 4)])
        s.put(m & ~R.erode(m), rmp[1 if rmp is not NIGHT else 1])
        st = R.dilate(m) & ~m & c.a & (np.where(abs(abs(U - u0 + (V - v0) * 0.10) - w / 2) < 1.6, V, U).astype(int) % 5 < 2)
        s.put(st, LINE[2 if far else 3])
    dark = c.v < 0.40
    ropes = [(0.46, 2), (0.80, 1)] if length > 120 else [(0.52, 2)]
    for j, (pu, turns) in enumerate(ropes):
        for t in range(turns + 1):
            u0 = pu * length + t * 6
            w = rad(u0) + 0.5
            rope(s, [q(u0 + 9 * (1 - (i / 4 - 1) ** 2) + (i / 4 - 1) * (3 - 4 * (t % 2)), (i / 4 - 1) * w) for i in range(9)], 5, LINE, (0, 1, 2) if far else (1, 2, 3), INK, 6, j * 3 + t * 2, dark=dark)
    bow = 9 * (1 - np.clip(V / (r1 + 6), -1, 1) ** 2)
    if cuffed:                                                   # the turned-back hem; the hand comes out of it
        e = length
        s.rgba[U > e + 2 + bow] = 0
        d = Sculpt(n, n)
        d.part([d.tube([(*q(e - 6, 0), 0, r1 + 5), (*q(e + 6, 0), 0, r1 + 6)])], PLUM, tones=TONES, cuts=(0.10, 0.32, 0.66, 0.95),
               clip=(U > e - 9 + bow) & (U < e + 8 + bow) & (V * V / (r1 + 5.5) ** 2 + ((U - e - 6) / 22) ** 4 < 1))
        for v in (-26, -15, -3, 9, 20):
            d.groove([q(e - 4, v), q(e + 16, v + 3)], 3.6, 2.0, smooth=False)
        s.over(d.render(least=9))
    s = tidy(s)
    ink = np.all(s.rgba == np.array(INK, np.uint8), axis=-1)     # no line where the elbow goes on
    s.rgba[ink & ((U < 5) if cuffed else (U > length - 5)) & R.dilate(s.rgba[..., 3] == 0)] = 0
    return s


def elbow(far=False, r=ELBOW_R, seed=2):
    """The gathered bend: folds run together towards the inside. One sprite serves every angle."""
    n = 2 * r + 24
    c = Sculpt(n, n)
    m = n / 2
    c.part([c.ball(m, m, 0, r + 1, r, r * 0.9), c.ball(m - 6, m + 5, 0, r - 4, r - 5, r * 0.9)], PLUM, tones=TONES, bias=-0.17 if far else -0.02, cuts=CUT, melt=10)
    for k in range(7):
        a = 18 + k * 27 + 12 * R.hash01(seed, k)
        p, q_ = K.polar(m, m + 6, r * 0.30, a + 180), K.polar(m, m + 6, r * 1.02, a + 180 - 14)
        w = K.polar(m, m + 6, r * 0.66, a + 180 - 2)
        c.groove([p, w, q_], 7.5, 3.0)
    s = c.render(least=14)
    return tidy(s)


# --- the way up --------------------------------------------------------------------------------
def _lip(s, x0, x1, y, under=PEWTER[2]):
    """What carries is pale, straight and thick, wherever it is."""
    s.put(s.rect(x0, y, x1, y), EDGE[5])
    s.put(s.rect(x0, y + 1, x1, y + 1), EDGE[3])
    s.put(s.rect(x0, y + 2, x1, y + 4), under)


def _lashed(s, x, y0, y1, w=9):
    """The socket: rope round the sleeve and through an iron shoe, which holds the thing."""
    m = s.rect(x - w // 2, y0, x + w // 2, y0 + 6)
    s.put(R.dilate(m) & ~m, INK)
    s.put(m, PEWTER[1])
    s.put(s.rect(x - w // 2, y0, x + w // 2, y0), PEWTER[4])
    for d in (-2, 2):
        rope(s, [(x + d, y0 + 3), (x + d * 2, (y0 + y1) / 2), (x + d * 1.4, y1)], 3, LINE, (1, 2, 3), INK, 4, d)


def balcony():
    """56x44; one stands at y = 16, before the railing."""
    s = K.Spr(56, 44)
    _lashed(s, 14, 24, 40)
    _lashed(s, 41, 24, 41)
    m = s.poly([(7, 21), (49, 21), (42, 29), (14, 29)])
    s.put(R.dilate(m) & ~m, INK)
    s.put(m, NIGHT[1])
    s.put(m & s.rect(0, 21, 55, 24), NIGHT[2])
    for x in range(6, 51, 6):
        s.put(s.rect(x, 5, x, 15), PEWTER[2])
    s.put(s.rect(4, 3, 51, 4), PEWTER[3])
    s.put(s.rect(4, 3, 51, 3), PEWTER[4])
    r = s.rect(3, 16, 52, 21)
    s.put(R.dilate(r) & ~r & ~s.rect(4, 15, 51, 15), INK)
    s.put(r, NIGHT[3])
    _lip(s, 3, 52, 16, NIGHT[3])
    s.put(s.rect(3, 21, 52, 21), NIGHT[1])
    s.outline()
    return s


def shop_sign():
    """48x42: a pewter beam with a kettle's board under it; one stands on the beam, y = 2."""
    s = K.Spr(48, 42)
    b = s.rect(8, 11, 39, 30) & ~s.px((8, 11), (39, 11), (8, 30), (39, 30))
    _lashed(s, 5, 4, 30, 7)
    _lashed(s, 43, 4, 32, 7)
    s.put(R.dilate(b) & ~b, INK)
    s.put(b, BLOOD[2])
    s.put(b & ~R.erode(b), LINE[3])
    s.stamp(["...####...", "..#....#..", "..#....#..", "...####..#", ".########.", ".#######..", ".#######..", "..#####..."], 19, 16, {"#": LINE[4]})
    for x in (13, 34):
        s.put(s.rect(x, 7, x, 10), PEWTER[4])
    r = s.rect(2, 2, 45, 6)
    s.put(R.dilate(r) & ~r, INK)
    _lip(s, 2, 45, 2)
    s.put(s.rect(2, 6, 45, 6), PEWTER[1])
    s.outline()
    return s


def treads():
    """44x40: a stair's tread with the next, broken one under it; one stands at y = 2."""
    s = K.Spr(44, 40)
    _lashed(s, 32, 9, 36)
    for x0, x1, y in ((3, 22, 14), (3, 40, 2)):
        m = s.rect(x0, y, x1, y + 9)
        if y > 2:
            m &= ~(s.rect(20, y + 4, 22, y + 9) | s.rect(18, y + 7, 22, y + 9))
        s.put(R.dilate(m) & ~m, INK)
        s.put(m, PEWTER[2])
        s.put(m & s.rect(x0, y + 6, x1, y + 9), PEWTER[1])
        s.put(m & s.rect(x0, y, x1, y), EDGE[5 if y == 2 else 3])
        s.put(m & s.rect(x0, y + 1, x1, y + 1), EDGE[3 if y == 2 else 2])
    s.outline()
    return s


# Where they are held when the hand lies: out from the middle of the hand, up from the floor (pose.rs: STEPS, from the wrist, 70 out).
STEP_AT = ((84, 74), (112, 108), (136, 142))
STEPS = {"treads": (treads, (22, 2)), "shop_sign": (shop_sign, (24, 2)), "balcony": (balcony, (28, 16))}       # from the wrist upwards


if __name__ == "__main__":
    import sys
    from PIL import Image
    bg = Image.new("RGBA", (900, 420), (74, 40, 80, 255))
    def at(s, x, y):
        bg.alpha_composite(s.image(), (int(x) - s.w // 2, int(y) - s.h // 2))
    for i, d in enumerate((55, 0, -75)):
        x, y = 100 + i * 230, 130
        at(segment(270, **UPPER), x, y + 230)
        at(elbow(), x, y)
        at(segment(d, cuffed=True, **FORE), x, y)
    for i, (fn, a) in enumerate(STEPS.values()):
        bg.alpha_composite(fn().image(), (780, 40 + i * 60))
    bg.save(sys.argv[1])
