"""What stands on Old Fathom's head: the lost street, and the wardens' old line wound round its foot."""
from __future__ import annotations

import artkit as K
import raster as R
from redraw.fathom_kit import BLOOD, EDGE, INK, LINE, NIGHT, PEWTER, PLUM, STAR, rope, tidy

W, H = 224, 128
GROUND = 74                       # the top of the skull on this canvas; CROWN_AT in fathom_head puts it there
CX = 112


def ground(x):
    """The height of the skull under x."""
    u = min(abs(x - CX) / 113, 0.98)
    return GROUND + 106 * (1 - (1 - u * u) ** 0.5)


def _q(o, deg):
    return lambda *p: K.xform(p, o, deg)


def _plane(s, m, col, edge=None, foot=None):
    s.put(m, col)
    if edge:
        s.put(m & ~R.shift(m, 0, 1), edge)
    if foot:
        s.put(m & ~R.shift(m, 0, -1), foot)


WIN = ["KKKKKK", "KcCKCK", "KcCKCK", "KKKKKK", "KccKCK", "KccKcK", "KKKKKK", "eeeeee"]
WIN_S = ["KKKKK", "KcKCK", "KcKCK", "KcKcK", "KKKKK", "eeeee"]


def window(s, x, y, small=False, lit=True):
    on = {"K": INK, "c": STAR[3], "C": STAR[4], "e": LINE[3]}
    off = {"K": INK, "c": NIGHT[2], "C": NIGHT[3], "e": LINE[2]}
    s.stamp(WIN_S if small else WIN, x, y, on if lit else off)


def gable(s, o, deg, w, h, rh, roof, wall=(1, 2, 3), depth=9, over=3):
    """A narrow house seen on its gable, with a slice of its right side and the roof running back."""
    q = _q(o, deg)
    f = s.poly(q((-w / 2, 0), (w / 2, 0), (w / 2, -h), (0, -h - rh), (-w / 2, -h)))
    side = s.poly(q((w / 2, 0), (w / 2 + depth, -2), (w / 2 + depth, -h - 1), (w / 2, -h)))
    slope = s.poly(q((0, -h - rh - 4), (depth + 1, -h - rh - 5), (w / 2 + depth + over, -h + 1), (w / 2 + over, -h + 4)))
    left = s.poly(q((0, -h - rh - 4), (-w / 2 - over, -h + 4), (-w / 2 - over + 4, -h + 5), (1, -h - rh + 3)))
    a = f | side | slope | left
    s.put(R.dilate(a) & ~a, INK)
    _plane(s, side, LINE[wall[2]])
    _plane(s, f, LINE[wall[1]])
    s.put(f & s.poly(q((-w / 2, 0), (-w / 2 + w * 0.3, 0), (-w / 2 + w * 0.3, -h - rh), (-w / 2, -h - rh))), LINE[wall[0]])
    s.put(s.line(*q((w / 2, 0), (w / 2, -h))) & a, LINE[1])
    s.put(slope, roof[3])
    for k in range(1, 9):                                        # courses of shingles
        t = k / 6.5
        x0, y0 = (w / 2 + over) * t, -h - rh - 4 + (rh + 8) * t
        s.put(s.line(*q((x0, y0), (x0 + depth, y0 - 2))) & slope, roof[2])
    s.put(slope & ~R.shift(slope, -1, 0) & ~R.shift(slope, 0, -1), roof[2])
    s.put(slope & ~R.shift(slope, 0, 1), roof[5])
    s.put(left, roof[2])
    s.put(left & ~R.shift(left, 0, 1), roof[3])
    under = R.shift(left | slope, 0, 2) & f & ~left & ~slope
    s.put(under, LINE[1])
    return q


def longhouse(s, o, deg, w, h, rh, roof, over=4):
    """A broad house seen on its eaves."""
    q = _q(o, deg)
    f = s.poly(q((-w / 2, 0), (w / 2, 0), (w / 2, -h), (-w / 2, -h)))
    r = s.poly(q((-w / 2 - over, -h + 3), (w / 2 + over, -h + 3), (w / 2 - 5, -h - rh), (-w / 2 + 7, -h - rh)))
    a = f | r
    s.put(R.dilate(a) & ~a, INK)
    s.put(f, LINE[2])
    s.put(f & s.poly(q((-w / 2, 0), (-w * 0.22, 0), (-w * 0.22, -h), (-w / 2, -h))), LINE[1])
    s.put(f & s.poly(q((w * 0.34, 0), (w / 2, 0), (w / 2, -h), (w * 0.34, -h))), LINE[3])
    s.put(r, roof[3])
    s.put(r & s.poly(q((-w, 9), (-w * 0.30, 9), (-w * 0.17, -h - rh - 3), (-w, -h - rh - 3))), roof[2])
    for k in range(1, 5):
        y = -h + 3 - (rh + 3) * k / 5
        ln = s.line(*q((-w, y), (w, y))) & r
        s.put(ln, roof[2])
    for k, u in enumerate((-0.34, -0.1, 0.16, 0.36, -0.2, 0.05, 0.27)):       # a few loose slates
        x, y = q((u * w, -h + 1 - (rh + 3) * (1 + k % 4) / 5))[0]
        s.put(s.rect(x, y, x + 3, y) & r, roof[4])
    s.put(r & ~R.shift(r, 0, 1), roof[5])
    s.put(r & ~R.shift(r, 0, -1), roof[1])
    s.put(R.shift(r, 0, 2) & f & ~r, LINE[1])
    return q


def chimney(s, x, y, h=13, w=6):
    m = s.rect(x, y - h, x + w - 1, y)
    s.put(R.dilate(m) & ~m, INK)
    s.put(m, PLUM[2])
    s.put(s.rect(x + w - 2, y - h, x + w - 1, y), PLUM[4])
    s.put(s.rect(x, y - h // 2, x + w - 3, y - h // 2), PLUM[1])
    cap = s.rect(x - 1, y - h, x + w, y - h + 2)
    s.put(R.dilate(cap) & ~cap, INK)
    s.put(cap, PEWTER[3])
    s.put(s.rect(x - 1, y - h, x + w, y - h), PEWTER[4])


def washing(s, a, b, sag=7):
    pts = [(a[0] + (b[0] - a[0]) * t / 10, a[1] + (b[1] - a[1]) * t / 10 + sag * K.sin(3.14159265 * t / 10)) for t in range(11)]
    ln = s.line(*pts)
    free = ~s.alpha
    s.put(ln & free, LINE[4])
    shirt = [".aa.aa.", "aaaaabb", ".aaaab.", ".aaaab.", ".aaaab."]
    sock = ["ab", "ab", "abb"]
    sheet = ["aaaaaaa", "aaaaaab", "aaaaaab", "aaaabab", "aaaaaab", "aa.aaab"]
    for art, i, (l, d) in ((shirt, 2, (LINE[5], LINE[3])), (sock, 5, (BLOOD[4], BLOOD[2])), (sheet, 7, (PLUM[5], PLUM[4]))):
        x, y = pts[i]
        o = K.Spr(s.w, s.h)
        o.stamp(art, x - 3, y + 1, {"a": l, "b": d})
        m = o.alpha
        s.put(R.dilate(m) & ~m & ~ln, INK)
        s.over(o)


def street_lamp(s, x, y, lean=10, h=34, lit=True):
    q = _q((x, y), lean)
    pole = s.poly(q((-1, 0), (1, 0), (1, -h), (-1, -h)))
    foot = s.poly(q((-3, 0), (3, 0), (2, -5), (-2, -5)))
    m = pole | foot
    s.put(R.dilate(m) & ~m, INK)
    s.put(m, PEWTER[2])
    s.put(m & R.shift(~m, -1, 0), PEWTER[4])
    tx, ty = q((0, -h))[0]
    tx, ty = int(tx) - 5, int(ty) - 13
    c, d = (STAR[3], STAR[4]) if lit else (NIGHT[2], NIGHT[3])
    s.stamp(["....KKKK...", "...K3445K..", "..K233445K.", ".KKKKKKKKK.", ".KcccdddcK.", ".KcccdddcK.", ".KccddddcK.", "..KcddddK..", "..KcddddK..",
             "..KKKKKKK..", "...K234K...", "....KKK...."], tx, ty, {"K": INK, "2": PEWTER[2], "3": PEWTER[3], "4": PEWTER[4], "5": PEWTER[5], "c": c, "d": d})


def stair(s, x, y, n=4, step=8, rise=6):
    """A bit of stair that goes down over the temple and ends."""
    for k in range(n):
        x0, y0 = x + k * step, y + k * rise
        r = s.rect(x0, y0, x0 + step, y0 + rise + 5)
        s.put(R.dilate(r) & ~r, INK)
    for k in range(n):
        x0, y0 = x + k * step, y + k * rise
        s.put(s.rect(x0, y0, x0 + step, y0 + rise + 5), PEWTER[2])
        s.put(s.rect(x0, y0 + rise, x0 + step, y0 + rise + 5), PEWTER[1])
        s.put(s.rect(x0, y0, x0 + step, y0 + 1), EDGE[4])
        s.put(s.rect(x0, y0 + 2, x0 + step, y0 + 2), PEWTER[1])
    for k in range(0, n + 1, 2):                                 # its rail
        x0, y0 = x + k * step, y + k * rise
        s.put(s.rect(x0 - 1, y0 - 11, x0 + 1, y0 - 1) & ~s.alpha, INK)
        s.put(s.rect(x0, y0 - 11, x0, y0 - 1), PEWTER[3])
    a = s.line((x, y - 11), (x + n * step, y - 11 + n * rise))
    s.put(R.dilate(a) & ~s.alpha, INK)
    s.put(a, PEWTER[4])


# Where one stands on it, on this canvas: x0, x1, y (crates/sim/src/giant/pose.rs: ROOFS). Two of them are planks in the old line.
WALKS = ((30, 70, 35), (82, 130, 29), (152, 188, 35))
PLANKS = ((30, 90, 119), (146, 206, 119))


def walk(s, x0, x1, y, posts=()):
    """A sweep's boards along a roof: the pale edge that says one can stand here."""
    for x, y1 in posts:
        s.put(s.rect(x - 1, y + 3, x + 2, y1), INK)
        s.put(s.rect(x, y + 3, x + 1, y1), PLUM[2])
    m = s.rect(x0, y, x1, y + 3)
    s.put(R.dilate(m) & ~m, INK)
    s.put(m, PEWTER[2])
    s.put(s.rect(x0, y, x1, y), EDGE[5])
    s.put(s.rect(x0, y + 1, x1, y + 1), EDGE[3])
    for x in range(x0 + 9, x1 - 4, 11):
        s.put(s.rect(x, y + 1, x, y + 3), PEWTER[1])


def plank(s, x0, x1, y):
    """Two turns of the old line drawn together and flat: a hawser one can stand on, lit along its top."""
    dark = R.grid(s.w, s.h)[0] < CX - 48
    rope(s, [(x0 + 1, y + 9), (x1 - 1, y + 9)], 6, LINE, (1, 2, 3), INK, 7, dark=dark, smooth=False)
    rope(s, [(x0 + 1, y + 3.5), (x1 - 1, y + 3.5)], 7, LINE, (1, 3, 4), INK, 7, 3, dark=dark, smooth=False)
    s.put(s.rect(x0, y, x1, y), EDGE[5])
    s.put(s.rect(x0 + 1, y + 1, x1 - 1, y + 1), EDGE[4])
    for x in (x0 + 7, x1 - 7):
        for d in (-2, 2):
            rope(s, [(x + d - 1, y + 13), (x + d, y + 6), (x + d, y + 2)], 4, LINE, (1, 2, 4), INK, 5, d, dark=dark)
        s.put(s.rect(x - 5, y, x + 5, y), EDGE[5])


def street(lit=True):
    """The crooked row. `lit`: the windows' second frame has one window out and the lamp dim."""
    s = K.Spr(W, H)
    g = ground
    stair(s, 171, int(g(171)) - 5, 3)
    chimney(s, 36, 44, 19)
    q = gable(s, (56, g(56) + 10), -7, 27, 27, 27, PEWTER)
    x, y = q((-6, -31))[0]
    window(s, x, y)
    x, y = q((-6, -17))[0]
    window(s, x, y, lit=lit)
    x, y = q((3, -12))[0]                                        # its door, ajar, light in the gap
    s.stamp(["KKKKKK", "KrrrcK", "KrRrcK", "KrRrcK", "KrRrcK", "KrrRcK", "KrRrcK", "KrRrcK", "KrRrcK", "KrRrcK", "KrRrcK"], x, y, {"K": INK, "r": BLOOD[2], "R": BLOOD[3], "c": STAR[3]})
    chimney(s, 91, 40, 21)
    chimney(s, 122, 41, 19, 5)
    q = longhouse(s, (106, g(106) + 11), 3, 46, 25, 27, PLUM)
    for u, v, sm, on in ((-18, -19, False, True), (-7, -19, False, True), (13, -20, False, lit)):
        x, y = q((u, v))[0]
        window(s, x, y, sm, on)
    x, y = q((3, -17))[0]
    s.stamp(["KKKKKKKK", "KeeeeeeK", "KrrrrrrK", "KrRrrRrK", "KrRrrRrK", "KrrrrrrK", "KrRrrRrK", "KrRrrRrK", "KrRrrRsK", "KrRrrRrK", "KrRrrRrK", "KrRrrRrK", "KrrrrrrK"],
            x, y, {"K": INK, "e": STAR[3], "r": PLUM[1], "R": PLUM[2], "s": STAR[2]})
    d = q((-4, -39))[0]                                          # a dormer
    m = s.poly([(d[0] - 7, d[1] + 11), (d[0] + 7, d[1] + 11), (d[0] + 7, d[1] + 1), (d[0], d[1] - 6), (d[0] - 7, d[1] + 1)])
    s.put(R.dilate(m) & ~m, INK)
    s.put(m, LINE[2])
    s.put(m & (R.grid(W, H)[1] < d[1] + 2), PLUM[4])
    s.put(m & ~R.shift(m, 0, 1), PLUM[5])
    window(s, d[0] - 2, d[1] + 3, True)
    street_lamp(s, 139, int(g(139)) + 5, 9, 34, True)
    chimney(s, 180, 50, 24, 5)
    q = gable(s, (156, g(156) + 13), 9, 21, 21, 31, PLUM, depth=8)
    x, y = q((-5, -26))[0]
    window(s, x, y)
    x, y = q((-3, -12))[0]
    window(s, x, y, True, lit)
    for w, posts in zip(WALKS, (((34, 47), (65, 52)), ((86, 40), (126, 40)), ((156, 50), (184, 54)))):
        walk(s, *w, posts)
    washing(s, (43, 29), (90, 24), 8)
    return tidy(s, (BLOOD[4], PEWTER[5]))


LINE_H = 156


def old_line(state="whole"):
    """The wardens' line, five turns round the crown under the street, sealed in front. whole / slack / loose."""
    s = K.Spr(W, LINE_H)
    dark = R.grid(W, LINE_H)[0] < CX - 48
    turns = 5
    for k in range(turns):
        w = 94 + k * 3.2                                       # half width of this turn where it goes round the skull
        y0 = GROUND + 41 + k * 4.4 - (4 if k == 1 else 0) * 0
        sag = 13 - k * 0.6
        off = (0, 1, -1, 1, 0)[k]
        if state != "whole" and k in ((1, 3) if state == "slack" else (0, 1, 3, 4)):
            sag += (7, 11, -6, 5, -9)[k] if state == "loose" else (0, 8, 0, 5, 0)[k]
            off += 3
        ends = (ground(CX - w) + 2 + k * 0.6, ground(CX + w) + 2 + k * 0.6)
        pts = []
        for i in range(17):
            t = i / 16
            x = CX - w + 2 * w * t
            u = (x - CX) / w
            y = y0 - sag - 0 + 0 * off
            base = (ends[0] * (1 - t) + ends[1] * t)
            y = base + (y0 - sag - base) * (1 - abs(u) ** 2.4) + off * (0.6 if state == "whole" else K.sin(t * 6.28))
            pts.append((x, y))
        rope(s, pts, 4, LINE, (1, 3, 4), INK, 6, k * 2, dark=dark)
    for x0, x1, y in PLANKS:
        plank(s, x0, x1, y)
    return s


if __name__ == "__main__":
    import sys
    from PIL import Image
    bg = Image.new("RGBA", (W * 4 + 10, H * 6), (74, 40, 80, 255))
    a = street()
    b = old_line()
    for i, x in enumerate((a, b)):
        im = x.image()
        bg.alpha_composite(im.resize((W * 3, H * 3), 0), (0, i * H * 3))
        bg.alpha_composite(im, (W * 3 + 10, i * H * 3))
        print("strays/1000", 1000 * K.strays(x.rgba) / x.alpha.sum())
    bg.save(sys.argv[1])
