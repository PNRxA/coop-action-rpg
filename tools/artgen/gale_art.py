"""The Galewell (act 4): props (gust vane, gust streak, updraft grate + column, the Sounding
well, windbanners, chime post, rope post) and the parallax backgrounds (far / mid / near,
640-periodic).

The Galewell reads apart from the other biomes by value and silhouette: a *pale* chasm (bone
sandstone, cold dawn-teal sky-glow from far above) instead of dark rock, thin wind-carved spires
and arches, rope bridges and streaming rose / saffron prayer cloth. Appended to `props.PROPS`
and to the backgrounds' layer list (new keys only).
"""
from __future__ import annotations

import math

import numpy as np

import raster as R
from painter import Painter, ramp
from palette import *  # noqa: F401,F403
from world2_art import BW, BH, _periodic, _wrap_poly, _wrap_rect, _vgrad

PALE_R = ramp(hx("3a3c4a"), hx("6a6c78"), hx("9a9aa2"), hx("cfd0d0"), hx("f2f0ea"))
SLATE_R = ramp(hx("1a1e2a"), hx("2c3444"), hx("44506a"), hx("6a7a92"), hx("9aaac0"))
ROSE_R = ramp(hx("4a2433"), hx("8a3c52"), hx("c06478"), hx("e8a0ae"), hx("ffd8dc"))
SAFF_R = ramp(hx("5a3a1a"), hx("a0702a"), hx("d8a43a"), hx("f0d080"), CREAM)
ROPE_R = ramp(hx("2e2a2c"), hx("5e5652"), hx("8e8276"), hx("bcae9c"), hx("e8dcc8"))
TEAL_R = ramp(TEAL_D, TEAL, CYAN, AQUA, WHITE)
OUT = hx("181a24")
WIND = (210, 245, 240)


# ---------------------------------------------------------------------------
# Props
# ---------------------------------------------------------------------------

def gust_vane(stage=0, f=0):
    """A pole with a long pennant at the upwind end of a gust lane (16x48, feet at the bottom).
    idle: hangs limp; warn: flutters; blow: streams flat."""
    p = Painter(16, 48)
    p.seg(p.rect(3, 6, 4, 47), ROPE_R, top=0, bottom=0, back=1, outline_color=OUT)
    p.seg(p.poly([(1, 44), (6, 44), (7, 47), (0, 47)]), PALE_R, top=1, back=1, outline_color=OUT)
    p.put(p.ell(3.5, 5, 1.6, 1.6), TEAL_R[5])
    if stage == 0:
        flag = p.poly([(5, 8), (8, 9), (8, 22), (6, 25), (5, 21)])
    elif stage == 1:
        w = [0, 1.5, -1, 1][f % 4]
        flag = p.poly([(5, 8), (11, 10 + w), (13, 16 + w), (9, 18), (5, 15)])
    else:
        w = [0, 1, 0, -1][f % 4]
        flag = p.poly([(5, 8), (15, 9 + w), (12, 11), (15, 13 + w), (5, 14)])
    p.seg(flag & p.rect(0, 0, 15, 47), ROSE_R, top=1, bottom=1, back=1, outline_color=OUT,
          details=[(p.line((5, 11), (14, 11)), 5)])
    if stage == 2:
        for y in (18, 24, 30):
            p.put(p.line((7 + (f + y) % 3, y), (14, y)) & (p.rgba[..., 3] == 0), (*WIND, 200))
    return p.rgba


def gust_streak():
    """One additive wind streak (24x6): a bright head with a fading tail."""
    p = Painter(24, 6)
    for x in range(24):
        a = int(40 + 200 * (x / 23) ** 1.6)
        p.rgba[3, x] = (*WIND, a)
        if x > 12:
            p.rgba[2, x] = (*WIND, a // 3)
    p.rgba[3, 22] = (255, 255, 255, 255)
    return p.rgba


def updraft_grate(on=False, f=0):
    """A carved stone vent in the floor, two tiles wide (32x16; feet at the bottom-left cell's
    bottom centre, the column rises from it)."""
    p = Painter(32, 16)
    base = p.poly([(1, 15.5), (3, 9), (29, 9), (31, 15.5)])
    p.seg(base, PALE_R, top=1, bottom=1, back=1, outline_color=OUT)
    for x in (8, 13, 18, 23):
        p.put(p.line((x, 10), (x + 1, 14)), OUT)
    p.put(p.line((4, 10), (27, 10)), PALE_R[6])
    for k, x in enumerate((10, 15, 20)):
        p.put(p.px(x, 12), (TEAL_R[5] if on and (k + f) % 2 == 0 else TEAL_R[3]) if on else PALE_R[2])
    if on:
        for k in range(3):
            y = 8 - ((f * 2 + k * 3) % 8)
            p.rgba[p.px(9 + k * 6, y) & (p.rgba[..., 3] == 0)] = (*WIND, 220)
    return p.rgba


def updraft_column(f=0):
    """32x64 rising column of wind (additive in game), stretched to the updraft's height; the
    bottom sits on the grate."""
    p = Painter(32, 64)
    for y in range(64):
        for x in range(32):
            # two soft walls and drifting motes rising
            edge = min(x, 31 - x)
            wall = edge < 3
            if wall and (y + f * 3 + x) % 9 < 4:
                p.rgba[y, x] = (*WIND, 70)
    for k in range(10):
        mx = 5 + (k * 11 + f * 3) % 22
        my = 63 - ((k * 17 + f * 9) % 64)
        p.rgba[int(my), int(mx)] = (220, 255, 245, 230)
        if my + 1 < 64:
            p.rgba[int(my) + 1, int(mx)] = (220, 255, 245, 110)
        if my + 2 < 64:
            p.rgba[int(my) + 2, int(mx)] = (220, 255, 245, 50)
    for y in range(0, 64, 2):         # faint core shimmer
        x = 16 + int(3 * math.sin(y * 0.3 + f))
        p.rgba[y, x] = (143, 240, 224, 60)
    return p.rgba


def sounding_well(active=False, f=0):
    """The Sounding: a ring of carved stones round a shaft into the dark, a lantern line
    paying out over a windlass (48x48, feet at the bottom)."""
    p = Painter(48, 48)
    rim = p.ell(24, 41, 20, 6) & p.rect(0, 0, 47, 47)
    p.seg(rim, PALE_R, top=1, bottom=1, back=1, outline_color=OUT)
    p.put(p.ell(24, 40, 14, 3.4), hx("0a0c14"))
    for k, x in enumerate((8, 16, 24, 32, 40)):
        st = p.ell(x, 42 + (1 if k % 2 else 0), 3.2, 2.6)
        p.seg(st, PALE_R, top=1, bottom=1, back=1, outline_color=OUT)
    # windlass frame
    for x in (9, 38):
        p.seg(p.rect(x, 14, x + 2, 40), ROPE_R, top=0, bottom=0, back=1, outline_color=OUT)
    p.seg(p.rect(9, 12, 40, 15), ROPE_R, top=1, bottom=1, back=1, outline_color=OUT)
    p.seg(p.ell(24, 13.5, 4, 4), PALE_R, top=1, bottom=1, back=1, outline_color=OUT)
    # the line and its lantern, swaying over the shaft
    sway = [0, 1, 0, -1][f % 4] * (1 if active else 0.5)
    ly = 30 + (f % 2 if active else 0)
    p.put(p.line((24, 17), (24 + sway, ly - 4)), ROSE_R[5])
    lan = p.rect(22 + sway, ly - 4, 26 + sway, ly)
    p.seg(lan, PALE_R, top=1, back=1, outline_color=OUT)
    p.put(p.rect(23 + sway, ly - 3, 25 + sway, ly - 1), AQUA if active else TEAL)
    if active:
        glow = p.ell(24 + sway, ly - 2, 9, 9) & (p.rgba[..., 3] == 0)
        p.put(glow, (143, 240, 224, 40))
        for k in range(3):
            y = 38 - ((f * 2 + k * 4) % 10)
            p.put(p.px(18 + k * 6, y) & (p.rgba[..., 3] == 0), (*WIND, 220))
    # rose pennants on the frame
    for x, col in ((11, ROSE_R), (36, SAFF_R)):
        p.seg(p.poly([(x, 16), (x + 5, 17 + sway), (x + 4, 19), (x + 5, 21 + sway), (x, 21)]), col, top=1, back=1,
              outline_color=OUT)
    return p.rgba


def windbanner(f=0):
    """Decorative: a tall pole with a long rose/saffron banner streaming in the wind (32x64)."""
    p = Painter(32, 64)
    p.seg(p.rect(5, 4, 6, 63), ROPE_R, top=0, bottom=0, back=1, outline_color=OUT)
    p.seg(p.poly([(2, 59), (9, 59), (10, 63), (1, 63)]), PALE_R, top=1, back=1, outline_color=OUT)
    for k, (y0, col) in enumerate(((6, ROSE_R), (20, SAFF_R))):
        pts = []
        for i in range(8):
            t = i / 7
            pts.append((7 + t * 22, y0 + math.sin(t * 5 + f * 1.4 + k) * 2.2 + t * 3))
        top = pts
        bot = [(x, y + 6 - (x - 7) * 0.12) for x, y in reversed(pts)]
        flag = p.poly(top + bot)
        p.seg(flag & p.rect(1, 1, 30, 62), col, top=1, bottom=1, back=1, outline_color=OUT,
              details=[(p.line((8, y0 + 3), (28, y0 + 5)), 5)])
    p.put(p.ell(5.5, 3.5, 1.6, 1.6), TEAL_R[5])
    return p.rgba


def chime_post(f=0):
    """Decorative: a carved post hung with bone wind-chimes (32x48); a teal chime glows."""
    p = Painter(32, 48)
    p.seg(p.rect(14, 8, 17, 47), PALE_R, top=1, bottom=0, back=1, outline_color=OUT,
          details=[(p.line((14, 20), (17, 20)), 2), (p.line((14, 32), (17, 32)), 2)])
    p.seg(p.rect(6, 6, 25, 9), ROPE_R, top=1, bottom=1, back=1, outline_color=OUT)
    for k, x in enumerate((8, 12, 19, 23)):
        sw = [0, 1, 0, -1][(f + k) % 4]
        ln = 10 + (k % 2) * 5
        p.put(p.line((x, 10), (x + sw, 10 + ln)), ROPE_R[4])
        tube = p.rect(x - 1 + sw, 10 + ln, x + 1 + sw, 16 + ln)
        p.seg(tube, TEAL_R if k == 2 else PALE_R, top=1, back=1, outline_color=OUT)
    return p.rgba


def rope_post():
    """Decorative: a bridge anchor post with a coil of rope (16x32)."""
    p = Painter(16, 32)
    p.seg(p.rect(5, 6, 10, 31), ROPE_R, top=1, bottom=0, back=1, outline_color=OUT,
          details=[(p.line((5, 12), (10, 12)), 2)])
    coil = p.ell(8, 15, 6, 2.5) & ~p.ell(8, 15, 3.5, 1.0)
    p.seg(coil, ROPE_R, top=1, bottom=1, back=1, outline_color=OUT)
    p.seg(p.poly([(10, 8), (15, 9), (14, 11), (10, 11)]), ROSE_R, top=1, back=1, outline_color=OUT)
    return p.rgba


PROPS = {
    "gust_vane": dict(cell=(16, 48), anchor=[8, 47], collision=None, rows=lambda: [
        ("idle", [gust_vane(0)], 1, False),
        ("warn", [gust_vane(1, f) for f in range(4)], 14, True),
        ("blow", [gust_vane(2, f) for f in range(4)], 14, True)],
        note="Galewell gust lane marker at the lane's bottom-left cell: limp, flutters (warning), streams (blowing)"),
    "gust_streak": dict(cell=(24, 6), anchor=[12, 3], collision=None, rows=lambda: [
        ("idle", [gust_streak()], 1, False)],
        note="additive wind streak scattered over gust lanes"),
    "updraft_grate": dict(cell=(32, 16), anchor=[8, 15], collision=None, rows=lambda: [
        ("idle", [updraft_grate(False)], 1, False),
        ("on", [updraft_grate(True, f) for f in range(4)], 10, True)],
        note="updraft base (2 tiles wide from the object's cell)"),
    "updraft_column": dict(cell=(32, 64), anchor=[16, 63], collision=None, rows=lambda: [
        ("rise", [updraft_column(f) for f in range(6)], 12, True)],
        note="rising wind column (4 tiles), stretched to the updraft's height; additive"),
    "sounding_well": dict(cell=(48, 48), anchor=[24, 47], collision=None, rows=lambda: [
        ("idle", [sounding_well(False, f) for f in range(4)], 3, True),
        ("active", [sounding_well(True, f) for f in range(4)], 8, True)],
        note="the Sounding (endgame entrance): Up = start / join a run"),
    "windbanner": dict(cell=(32, 64), anchor=[6, 63], collision=None, rows=lambda: [
        ("idle", [windbanner(f) for f in range(6)], 8, True)]),
    "chime_post": dict(cell=(32, 48), anchor=[16, 47], collision=None, rows=lambda: [
        ("idle", [chime_post(f) for f in range(4)], 4, True)]),
    "rope_post": dict(cell=(16, 32), anchor=[8, 31], collision=None, rows=lambda: [
        ("idle", [rope_post()], 1, False)]),
}

EDGE_OK = {"gust_vane": ("bottom", "top", "right", "left"), "gust_streak": ("left", "right", "top", "bottom"),
           "updraft_grate": ("bottom", "left", "right"), "updraft_column": ("top", "bottom", "left", "right"),
           "sounding_well": ("bottom",), "windbanner": ("bottom", "right", "left"), "chime_post": ("bottom",),
           "rope_post": ("bottom", "right")}


# ---------------------------------------------------------------------------
# Backgrounds: a pale chasm under a cold far-off sky-glow
# ---------------------------------------------------------------------------

GW_SKY = (hx("1c2a36"), hx("2a3e4c"), hx("3c5866"), hx("5a7c86"))     # top: the glow far above
GW_DEEP = (hx("222c3a"), hx("1a2230"), hx("141a26"))                  # bottom: the drop
GW_FAR, GW_FAR_RIM = hx("6a7e88"), hx("8aa0a6")
GW_MID, GW_MID_RIM, GW_MID_EDGE = hx("3a4856"), hx("5a6e7a"), hx("4a5a68")
GW_NEAR, GW_NEAR_EDGE = hx("10131c"), hx("232a36")


def gale_far():
    """Far: the sky-glow at the top of the chasm and distant pale spires dissolving in haze."""
    img = _vgrad([(0.0, GW_SKY[3]), (0.18, GW_SKY[2]), (0.4, GW_SKY[1]), (0.62, GW_SKY[0]),
                  (0.8, GW_DEEP[0]), (1.0, GW_DEEP[2])])
    yy, xx = np.indices((BH, BW))
    # long wind-streaked cloud bands near the top (dithered)
    for i in range(6):
        cy = 30 + i * 18 + 6 * R.hash01(i, 701)
        for x in range(BW):
            w = 2.5 + 2 * (0.5 + 0.5 * _periodic(x * 3 % BW, 702 + i))
            if w <= 0:
                continue
            y0, y1 = int(cy - w), int(cy + w)
            for y in range(max(0, y0), min(BH, y1)):
                if (x + y) % 2 == 0:
                    img[y, x] = GW_SKY[min(3, 2 + (i % 2))]
    # distant spires: tall thin pale needles, tops lit
    for i in range(14):
        sx = (i + R.hash01(i, 711)) * BW / 14
        top = 70 + R.hash01(i, 712) * 110
        w = 4 + R.hash01(i, 713) * 7
        _wrap_poly(img, [(sx - w, BH), (sx - w * 0.5, top + 20), (sx, top), (sx + w * 0.4, top + 24),
                         (sx + w, BH)], GW_FAR)
        _wrap_poly(img, [(sx - w * 0.5, top + 20), (sx, top), (sx + 1, top + 4), (sx - w * 0.4, top + 24)],
                   GW_FAR_RIM)
    # haze over the lower half: dithered darken toward the drop
    for y in range(BH // 2, BH):
        t = (y - BH // 2) / (BH // 2)
        m = ((xx[y] + y) % 3 == 0) & (np.array([R.hash01(x, y, 721) for x in range(BW)]) < t * 0.8)
        img[y, m] = GW_DEEP[1]
    img[..., 3] = 255
    return img


def gale_mid():
    """Mid: wind-carved arches and rope bridges strung between spires, banners streaming."""
    img = np.zeros((BH, BW, 4), dtype=np.uint8)
    sil, rim, edge = GW_MID, GW_MID_RIM, GW_MID_EDGE
    # a row of pillars joined by arches
    pillars = (40, 170, 300, 430, 560)
    for k, px_ in enumerate(pillars):
        w = 14 + (k % 2) * 6
        top = 90 + (k % 3) * 24
        _wrap_poly(img, [(px_ - w, BH), (px_ - w * 0.6, top), (px_ + w * 0.6, top - 6), (px_ + w, BH)], sil)
        _wrap_poly(img, [(px_ - w * 0.6, top), (px_ - w * 0.6 + 3, top), (px_ - w + 3, BH), (px_ - w, BH)], rim)
        # wind-scoured holes
        for j in range(2):
            hy = top + 50 + j * 70
            for ox in (-BW, 0, BW):
                m = R.ellipse(BW, BH, px_ + ox, hy, w * 0.35, 6)
                img[m] = (0, 0, 0, 0)
    # arches between neighbouring pillars (half-rings)
    for a, b in zip(pillars, pillars[1:] + (pillars[0] + BW,)):
        cx = (a + b) / 2
        r = (b - a) / 2
        cy = 250
        for ox in (-BW, 0, BW):
            outer = R.ellipse(BW, BH, cx + ox, cy, r, r * 0.55)
            inner = R.ellipse(BW, BH, cx + ox, cy + 6, r - 12, r * 0.55 - 10)
            band = outer & ~inner & (yy_full < cy)
            img[band] = sil
    # rope bridges (catenaries) with hanging cloth
    for k, (a, b) in enumerate(zip(pillars, pillars[1:] + (pillars[0] + BW,))):
        y0 = 150 + (k % 2) * 30
        for x in range(int(a), int(b)):
            t = (x - a) / (b - a)
            y = y0 + 18 * math.sin(math.pi * t)
            _wrap_rect(img, x, y, x + 1, y + 1, edge)
            if x % 9 == 0:
                _wrap_rect(img, x, y + 1, x + 1, y + 5, edge)
            if x % 23 == 0:
                col = hx("6a3a4a") if (x // 23) % 2 else hx("7a6a4a")
                _wrap_poly(img, [(x, y + 1), (x + 4, y + 2), (x + 3, y + 9), (x, y + 8)], col)
    img[..., 3] = np.where(img[..., :3].sum(-1) > 0, 255, 0)
    return img


yy_full = np.indices((BH, BW))[0]


def gale_near():
    """Near (in front): dark overhangs with frayed ropes and pennants top, jagged rims bottom."""
    img = np.zeros((BH, BW, 4), dtype=np.uint8)
    dark, edge = GW_NEAR, GW_NEAR_EDGE
    for x in range(BW):
        h = 8 + 7 * _periodic(x, 731)
        img[:max(0, int(h)), x] = dark
    for i in range(9):            # hanging ropes with a pennant
        sx = (i + R.hash01(i, 733)) * BW / 9
        ln = 24 + R.hash01(i, 734) * 46
        _wrap_rect(img, sx, 0, sx + 1, ln, dark)
        _wrap_poly(img, [(sx + 1, ln - 10), (sx + 9, ln - 8), (sx + 7, ln - 5), (sx + 9, ln - 2), (sx + 1, ln - 3)],
                   dark)
    for x in range(BW):
        h = 346 + 7 * _periodic(x, 741)
        img[int(h):, x] = dark
    for i in range(12):           # wind-sharpened rock fins leaning right
        cx = (i + R.hash01(i, 751)) * BW / 12
        w = 6 + R.hash01(i, 752) * 8
        hgt = 16 + R.hash01(i, 753) * 26
        _wrap_poly(img, [(cx - w, BH), (cx + w * 0.8, BH - hgt), (cx + w, BH)], dark)
        _wrap_poly(img, [(cx + w * 0.6, BH - hgt * 0.8), (cx + w * 0.8, BH - hgt), (cx + w * 0.7, BH - hgt * 0.6)], edge)
    img[..., 3] = np.where(img[..., :3].sum(-1) > 0, 255, 0)
    return img


BACKGROUNDS = ("gale", [("gale_bg_far", gale_far, 0.15), ("gale_bg_mid", gale_mid, 0.4),
                        ("gale_bg_near", gale_near, 1.25)])
