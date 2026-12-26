"""Old Fathom's beard: single lines and ropes, and everything that ever fell off the world to hang in them.

`THINGS` are single sprites with the point they hang by; `strand` is one line. The engine strings them (`ROOTS`) and lets
them sway; `compose` does the same for a still."""
from __future__ import annotations

import numpy as np

import artkit as K
import raster as R
from redraw.fathom_kit import BLOOD, INK, LINE, NIGHT, PEWTER, PLUM, STAR, rope, wax


def _part(s, m, ramp, tones=(1, 2, 3, 4), radius=3, **k):
    s.solid(m, ramp, tones=tones, radius=radius, outline=None, **k)


def _ink(s):
    s.outline()
    return s


def _big_lantern(lit):
    s = K.Spr(25, 34)
    a = (STAR[2], STAR[3], STAR[4], STAR[5]) if lit else (NIGHT[1], NIGHT[1], NIGHT[2], NIGHT[4])
    r = s.ell(12.5, 5, 4.4, 4.4) & ~s.ell(12.5, 5, 2.4, 2.4)
    s.put(r, PEWTER[3])
    s.put(r & s.rect(13, 0, 24, 9), PEWTER[4])
    roof = s.poly([(10, 8), (15, 8), (23, 15), (2, 15)])
    _part(s, roof, PEWTER, (1, 2, 3, 4), 4)
    s.put(s.rect(3, 15, 21, 16), PEWTER[4])
    s.put(s.rect(3, 16, 21, 16), PEWTER[1])
    s.put(s.rect(4, 17, 20, 28), PEWTER[2])
    s.put(s.rect(19, 17, 20, 28), PEWTER[4])
    s.put(s.rect(6, 17, 18, 28), a[0])
    s.put(s.rect(7, 17, 17, 28), a[1])
    s.put(s.ell(12.5, 23, 5, 5.4), a[2])
    s.put(s.ell(12.5, 24, 2.4, 3.4), a[3])
    s.put(s.rect(12, 17, 12, 19), PEWTER[1])
    s.put(s.rect(3, 29, 21, 31), PEWTER[2])
    s.put(s.rect(3, 29, 21, 29) | s.rect(18, 29, 21, 30), PEWTER[4])
    return _ink(s)


def lantern(size=1, lit=True):
    """A lost lantern in three sizes: 11x13, 15x18, 25x34."""
    if size == 2:
        return _big_lantern(lit)
    c = {"K": INK, "1": PEWTER[1], "2": PEWTER[2], "3": PEWTER[3], "4": PEWTER[4], "a": STAR[3], "b": STAR[4], "c": STAR[5], "d": STAR[2]}
    if not lit:
        c |= {"a": NIGHT[1], "b": NIGHT[2], "c": NIGHT[4], "d": NIGHT[1]}
    art = (["....KKK....", "...K3.3K...", "...K333K...", "..K12234K..", ".KKKKKKKKK.", ".K1aaaaa3K.", ".K1abbba3K.", ".K1abbba3K.", ".K1abbba3K.", ".K1aaaaa3K.",
            ".KKKKKKKKK.", ".K1223344K.", "..KKKKKKK.."],
           ["......KKK......", ".....K3.4K.....", ".....K3.4K.....", ".....KKKKK.....", "....K12344K....", "...K1223344K...", "..KKKKKKKKKKK..", "..K2aaaaaaa4K..",
            "..K2aabbbaa4K..", "..K2abbcbba4K..", "..K2abcccba4K..", "..K2abcccba4K..", "..K2abbcbba4K..", "..K2aabbbaa4K..", "..K2aaaaaaa4K..", "..KKKKKKKKKKK..",
            ".K11222333444K.", ".KKKKKKKKKKKKK."])[size]
    w = max(len(r) for r in art)
    s = K.Spr(w, len(art))
    s.stamp(art, 0, 0, c)
    return s


def kettle():
    s = K.Spr(30, 26)
    h = s.ell(14, 9, 8, 8) & ~s.ell(14, 9, 6, 6)
    _part(s, h, PEWTER, (2, 4), 2)
    sp = s.poly([(20, 17), (27, 9), (29, 10), (24, 20)])
    _part(s, sp, PEWTER, (2, 3, 4))
    b = s.blob([(5, 20), (6, 14), (14, 11), (22, 14), (23, 20), (20, 24), (8, 24)])
    s.put(R.dilate(b) & s.alpha & ~b, INK)
    _part(s, b, PEWTER, (1, 2, 3, 4, 5), 8)
    s.put(s.rect(11, 9, 17, 10), PEWTER[4])
    s.put(s.rect(13, 7, 15, 8), BLOOD[3])
    s.put(s.rect(7, 21, 21, 21) & b, PEWTER[1])
    return _ink(s)


def key():
    s = K.Spr(13, 27)
    m = s.ell(6.5, 6, 5, 5) & ~s.ell(6.5, 6, 2.4, 2.4) | s.rect(5, 10, 7, 24) | s.rect(8, 19, 10, 20) | s.rect(8, 22, 11, 24)
    s.put(m, PEWTER[3])
    s.put(m & ~R.shift(m, -1, 0), PEWTER[4])
    s.put(m & ~R.shift(m, 1, 0), PEWTER[2])
    s.put(m & ~R.shift(m, 0, 1), PEWTER[5])
    s.put(s.rect(5, 13, 7, 13), PEWTER[1])
    return _ink(s)


def chair():
    s = K.Spr(26, 36)
    d, c, b, a = PLUM[1], PLUM[2], PLUM[3], PLUM[4]
    s.put(s.rect(17, 19, 18, 31), d)                             # far legs
    s.put(s.rect(9, 21, 10, 30), d)
    s.put(s.rect(3, 2, 5, 34), c)                                # back
    s.put(s.rect(5, 2, 5, 34), a)
    s.put(s.rect(12, 1, 14, 20), c)
    s.put(s.rect(14, 1, 14, 20), a)
    for y in (3, 9, 14):
        s.put(s.rect(6, y, 11, y + 2), b)
        s.put(s.rect(6, y, 11, y), a)
    s.put(s.poly([(2, 23), (11, 18), (23, 18), (20, 23)]), b)
    s.put(s.rect(2, 23, 20, 25), c)
    s.put(s.rect(2, 23, 20, 23), PLUM[5])
    s.put(s.rect(18, 25, 20, 35), c)
    s.put(s.rect(20, 25, 20, 35), a)
    return _ink(s)


def door():
    s = K.Spr(26, 42)
    m = s.rect(2, 6, 23, 39) | s.ell(13, 8, 10.6, 6.6) & s.rect(0, 0, 25, 8)
    s.put(m, BLOOD[2])
    s.put(m & s.rect(17, 0, 25, 41), BLOOD[3])
    s.put(m & ~R.erode(R.erode(m)), PEWTER[2])
    s.put(m & ~R.shift(m, -2, 0) | m & ~R.shift(m, 0, 2), PEWTER[4])
    for x0, x1 in ((6, 11), (14, 19)):
        for y0, y1 in ((8, 17), (21, 35)):
            s.put(s.rect(x0, y0, x1, y1), BLOOD[1])
            s.put(s.rect(x0, y1, x1, y1) | s.rect(x1, y0, x1, y1), BLOOD[4])
    s.put(s.rect(6, 8, 11, 13), STAR[3])
    s.put(s.rect(14, 8, 19, 13), STAR[4])
    s.put(s.rect(6, 14, 11, 14) | s.rect(14, 14, 19, 14), BLOOD[4])
    s.put(s.rect(19, 22, 20, 24), PEWTER[5])
    return _ink(s)


def sign():
    """A street's name, whatever it was."""
    s = K.Spr(38, 21)
    s.put(s.rect(5, 0, 6, 6) | s.rect(31, 0, 32, 6), PEWTER[3])
    m = s.rect(2, 5, 35, 18) & ~s.px((2, 5), (35, 5), (2, 18), (35, 18))
    s.put(m, NIGHT[2])
    s.put(m & ~R.erode(m), LINE[4])
    s.stamp(["##...##..#...#....###..", "#.#.#..#.#...#......#..", "##..#..#.#.#.#.....#...", "#.#.#..#.#.#.#....#....", "#.#..##...#.#.....#...."], 7, 9, {"#": LINE[4]})
    return _ink(s)


def boot():
    s = K.Spr(22, 22)
    m = s.blob([(4, 2), (12, 2), (12, 12), (19, 14), (20, 19), (3, 19), (4, 11)])
    _part(s, m, PLUM, (1, 2, 3, 4), 4)
    s.put(s.rect(3, 19, 20, 20), PEWTER[1])
    s.put(s.rect(4, 2, 12, 4), PLUM[4])
    s.put(s.rect(9, 7, 12, 7) | s.rect(9, 10, 12, 10), LINE[4])
    return _ink(s)


def bell():
    s = K.Spr(24, 27)
    s.put(s.rect(10, 1, 13, 4), PEWTER[3])
    s.put(s.ell(12, 23.5, 2.6, 2.6), PEWTER[1])
    m = s.blob([(9, 4), (15, 4), (18, 9), (19, 16), (22, 21), (2, 21), (5, 16), (6, 9)])
    _part(s, m, PEWTER, (1, 2, 3, 4, 5), 9)
    s.put(s.rect(2, 20, 21, 21) & m, PEWTER[4])
    s.put(s.rect(5, 17, 19, 17) & m, PEWTER[1])
    return _ink(s)


def wheel(r=15):
    n = 2 * r + 4
    s = K.Spr(n, n)
    c = n / 2
    for a in range(0, 180, 45):
        p, q = K.polar(c, c, r - 1, a + 12), K.polar(c, c, r - 1, a + 192)
        s.put(s.limb([p, q], 1.1), PLUM[3])
    ring = s.ell(c, c, r, r) & ~s.ell(c, c, r - 3.4, r - 3.4)
    s.put(R.dilate(ring) & s.alpha & ~ring, INK)
    _part(s, ring, PEWTER, (2, 3, 4), 2)
    h = s.ell(c, c, 3.6, 3.6)
    s.put(R.dilate(h) & ~h, INK)
    _part(s, h, PEWTER, (2, 3, 5), 3)
    s.outline()
    return s


def cup():
    s = K.Spr(17, 14)
    s.put(s.ell(12.5, 7, 3.4, 3.4) & ~s.ell(12.5, 7, 1.6, 1.6), LINE[3])
    m = s.poly([(2, 3), (12, 3), (11, 10), (9, 12), (5, 12), (3, 10)])
    s.put(m, LINE[4])
    s.put(m & s.rect(0, 0, 5, 13), LINE[3])
    s.put(s.rect(2, 3, 11, 3), LINE[5])
    s.put(s.rect(3, 6, 11, 6) & m, BLOOD[3])
    return _ink(s)


def clock():
    s = K.Spr(21, 23)
    m = s.ell(10.5, 12.5, 8.6, 8.6)
    s.put(s.rect(9, 1, 11, 4), PEWTER[4])
    _part(s, m, PEWTER, (2, 3, 4, 5), 3)
    f = s.ell(10.5, 12.5, 6.2, 6.2)
    s.put(f, LINE[4])
    s.put(f & ~R.shift(f, 0, 1) | f & ~R.shift(f, 1, 0), LINE[2])
    s.put(s.line((10, 12), (10, 8)) | s.line((10, 12), (13, 14)), INK)
    return _ink(s)


def bucket():
    s = K.Spr(22, 24)
    s.put(s.ell(10.5, 10, 8, 8) & ~s.ell(10.5, 10.5, 7, 7) & s.rect(0, 0, 21, 9), PEWTER[4])
    m = s.poly([(2, 9), (19, 9), (16.5, 22), (4.5, 22)])
    _part(s, m, PLUM, (1, 2, 3, 4), 6)
    s.put(m & (s.rect(0, 12, 21, 13) | s.rect(0, 19, 21, 20)), PEWTER[3])
    s.put(s.rect(2, 9, 18, 9), PLUM[5])
    return _ink(s)


def umbrella():
    s = K.Spr(13, 38)
    s.put(s.rect(6, 1, 6, 5), PEWTER[4])
    m = s.poly([(6.5, 4), (9.8, 10), (10.6, 27), (6.5, 30), (2.6, 27), (3.4, 10)])
    _part(s, m, BLOOD, (1, 2, 3), 4)
    s.put(s.line((5, 9), (5, 28)) | s.line((8, 9), (8, 28)), BLOOD[1])
    s.put(s.rect(6, 30, 6, 34) | s.rect(7, 35, 9, 35) | s.rect(10, 33, 10, 34), PEWTER[4])
    return _ink(s)


def bob(h=22, w=11):
    from redraw.dusk_kit import bob as b
    s = K.Spr(w + 4, h + 4)
    b(s, (w + 4) / 2, 2, w, h, band=BLOOD[3])
    return s


THINGS = {                     # name: (draw, hang point)
    "lantern_s": (lambda: lantern(0), (5, 0)), "lantern_m": (lambda: lantern(1), (7, 0)), "lantern_l": (lambda: lantern(2), (12, 0)),
    "lantern_out": (lambda: lantern(1, False), (7, 0)), "kettle": (kettle, (14, 1)), "key": (key, (6, 1)), "chair": (chair, (13, 1)), "door": (door, (13, 1)),
    "sign": (sign, (18, 0)), "boot": (boot, (8, 1)), "bell": (bell, (12, 0)), "wheel": (wheel, (17, 1)), "wheel_s": (lambda: wheel(10), (12, 1)), "cup": (cup, (13, 3)),
    "clock": (clock, (10, 0)), "bucket": (bucket, (10, 1)), "umbrella": (umbrella, (6, 1)), "bob": (bob, (7, 1)), "bob_s": (lambda: bob(14, 8), (6, 1)),
}
SHADES = {"back": (0, 1, 2), "mid": (1, 2, 3), "front": (1, 3, 4)}


def brush(s, x, y, w, light, dark):
    """A rope's end below its whipping: the yarns lie together like a paintbrush."""
    x, y, r = int(round(x)), int(round(y)), max(w // 2, 1)
    m = s.rect(x - r, y, x + r, y + 4) | s.rect(x - r + 1, y + 5, x + r - (1 if r > 1 else 0), y + 6)
    s.put(R.dilate(m) & ~m & ~s.alpha, INK)
    s.put(m, light)
    s.put(s.rect(x - r, y, x - r, y + 4) | s.rect(x, y + 3, x, y + 6), dark)


def strand(s, x, y, n, w=3, shade="mid", sway=0.0, bend=3.0, phase=0, end="tuft"):
    """One line of `n` px from (x, y) down, drifting `sway` px to the right at its end. Returns its end."""
    pts = [(x + sway * (k / 6) ** 1.6 + bend * K.sin(3.14159 * k / 6 + phase), y + n * k / 6) for k in range(7)]
    t = SHADES[shade]
    rope(s, pts, w, LINE, t, INK, 5 if w < 4 else 6, phase * 3)
    e = pts[-1]
    if end == "tuft" and w > 1:                                  # whipped end, then the yarns come apart
        s.put(s.rect(e[0] - w / 2 - 1, e[1] - 4, e[0] + w / 2, e[1] - 2), INK)
        s.put(s.rect(e[0] - w / 2, e[1] - 3, e[0] + w / 2 - 1, e[1] - 3), LINE[1])
        brush(s, e[0], e[1] - 1, w + 1, LINE[t[1]], LINE[t[0]])
    return int(round(e[0])), int(round(e[1]))


def hang(s, name, x, y):
    fn, (ax, ay) = THINGS[name]
    s.over(fn(), int(x) - ax, int(y) - ay)


KEEP_W, KEEP_H = 112, 128


def keeping(state="full"):
    """The net under its chin with the lost lanterns in it. full / half / few. Anchor (56, 4), where it hangs."""
    s = K.Spr(KEEP_W, KEEP_H)
    cx = 56
    rx, ry, cy = {"full": (44, 41, 74), "half": (37, 38, 72), "few": (29, 34, 68)}[state]
    out = [(cx - 7, 25), (cx - rx * 0.62, cy - ry * 0.72), (cx - rx, cy - 2), (cx - rx * 0.86, cy + ry * 0.55), (cx - rx * 0.36, cy + ry * 0.97), (cx + rx * 0.30, cy + ry),
           (cx + rx * 0.84, cy + ry * 0.58), (cx + rx, cy), (cx + rx * 0.64, cy - ry * 0.70), (cx + 7, 25)]
    m = s.blob(out)
    s.put(R.dilate(m) & ~m, INK)
    s.put(m, NIGHT[0])
    low = {"full": 0, "half": 12, "few": 16}[state]              # the light lies where the lanterns lie
    s.put(m & s.ell(cx, cy + low, rx * 1.1, ry * 0.94), STAR[0])
    s.put(m & s.ell(cx + 1, cy + low + 3, rx * 0.92, ry * 0.74), STAR[1])
    s.put(m & s.ell(cx + 1, cy + low + 5, rx * 0.70, ry * 0.52), STAR[2])
    o = K.Spr(s.w, s.h)
    spots = {"full": [(-12, -40, 0), (12, -42, 0), (-26, -26, 1), (26, -28, 1), (-9, -27, 1), (9, -23, 1), (-40, -8, 1), (39, -9, 1), (-26, -4, 2), (0, -4, 2), (25, -5, 2),
                      (-37, 14, 1), (38, 13, 1), (-14, 18, 2), (13, 19, 2), (-27, 27, 0), (30, 27, 0), (-1, 34, 0)],
             "half": [(-20, -2, 1), (20, -4, 1), (0, -4, 2), (-30, 11, 1), (30, 9, 1), (-13, 15, 2), (13, 17, 2), (0, 32, 0)],
             "few": [(-15, 8, 1), (15, 10, 1), (0, 12, 2)]}[state]
    for x, y, k in spots:
        t = lantern(k)
        o.over(t, cx + x - t.w // 2 + (0 if k < 2 else 1), cy + y - t.h // 2 + (2 if k == 2 else 0))
    keep = m & R.erode(m) & o.alpha
    s.rgba[keep] = o.rgba[keep]
    X, Y = R.grid(s.w, s.h)                                      # the net: meridians both ways round the bag
    lines = R.empty(s.w, s.h)
    n = 4
    for d in (-1, 1):
        for i in range(-n, n + 1):
            pts = []
            for j in range(15):
                v = -1 + 2 * j / 14
                u = max(-1.0, min(1.0, i * 0.44 + d * v * 0.72))
                w = max(1 - v * v, 0.0) ** 0.5
                pts.append((cx + rx * K.sin(u * 1.5708) * max(w, 0.10), cy + ry * v))
            lines |= s.line(*[(int(round(a)), int(round(b))) for a, b in pts])
    lines &= m
    s.put(lines, LINE[2])
    s.put(lines & (X > cx), LINE[3])
    lit = R.empty(s.w, s.h)                                      # across a light the line stands dark
    for col in STAR[2:]:
        lit |= np.all(o.rgba[..., :3] == np.array(col[:3], np.uint8), axis=-1) & o.alpha
    s.put(lines & lit, LINE[1])
    rim = m & ~R.erode(m)
    s.put(rim, LINE[2])
    s.put(rim & (X > cx) & (Y < cy + ry * 0.4), LINE[4])
    s.put(rim & (X < cx) & (Y < cy), LINE[3])
    rope(s, [(cx - 3, 0), (cx - 5, 14), (cx - 2, 27)], 5, LINE, (1, 2, 3))
    rope(s, [(cx + 4, 0), (cx + 5, 14), (cx + 2, 27)], 5, LINE, (1, 3, 4), phase=3)
    for k in range(3):
        rope(s, [(cx - 10, 20 + k * 5), (cx, 23 + k * 5), (cx + 10, 19 + k * 5)], 5, LINE, (1, 3, 4), INK, 6, k * 2)
    if state == "full":
        wax(s, cx, 29, 10)
    return s


# The beard on the head's canvas (redraw/fathom_head.py): x, y of the root, length, thickness, shade, what hangs in it. Back to
# front; "back" lies behind the head, the others over it and under the moustache.
ROOTS = (
    (36, 160, 118, 4, "back", "door"), (236, 160, 110, 4, "back", "chair"), (60, 182, 150, 4, "back", "lantern_l"), (212, 182, 138, 4, "back", "wheel"),
    (92, 202, 166, 4, "back", "sign"), (180, 202, 158, 4, "back", "lantern_l"), (136, 208, 172, 5, "back", "bell"),
    (46, 178, 62, 3, "mid", "kettle"), (226, 178, 58, 3, "mid", "lantern_m"), (78, 186, 96, 3, "mid", "boot"), (196, 186, 104, 3, "mid", "umbrella"),
    (112, 186, 70, 3, "mid", "lantern_m"), (162, 186, 112, 3, "mid", "bucket"),
    (62, 184, 38, 2, "front", "key"), (212, 184, 34, 2, "front", "lantern_s"), (124, 188, 122, 2, "front", "clock"), (149, 188, 56, 2, "front", "cup"),
    (98, 188, 128, 2, "front", "lantern_m"),
)
DRIFT = (-8, -4, 0, 4, 8)          # the five frames of a strand: how far its end is blown aside
STRAND_AT = (20, 2)


def swaying(i, h):
    """The five frames of strand i, 40 px wide and h high, its root at STRAND_AT."""
    _, _, n, w, shade, _ = ROOTS[i]
    out = []
    for d in DRIFT:
        s = K.Spr(40, h)
        strand(s, *STRAND_AT, n, w, shade, d, 1.6 * K.sin(i * 2.1), i, "")
        out.append(s)
    return out


if __name__ == "__main__":
    import sys
    from PIL import Image
    bg = Image.new("RGBA", (700, 200), (43, 34, 57, 255))
    s = K.Spr(700, 200)
    x, y, hh = 4, 4, 0
    for n, (fn, _) in THINGS.items():
        t = fn()
        if x + t.w > 326:
            x, y, hh = 4, y + hh + 4, 0
        s.over(t, x, y)
        x, hh = x + t.w + 5, max(hh, t.h)
        print(n, t.w, t.h, 1000 * K.strays(t.rgba) // t.alpha.sum())
    for k in range(6):
        strand(s, 20 + k * 24, 110, 60, (1, 2, 3, 4, 5, 6)[k], ("back", "mid", "front")[k % 3], 4, 3, k)
    for k, st in enumerate(("full", "half", "few")):
        s.over(keeping(st), 335 + k * 116, 4)
    from redraw.fathom_head import snag
    s.over(snag(-1), 180, 110)
    s.over(snag(1), 260, 110)
    bg.alpha_composite(s.image())
    bg.resize((2100, 600), 0).save(sys.argv[1])
