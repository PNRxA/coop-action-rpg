"""Round-3 hairstyles. Each style is a front piece (layer `hair`) and optionally a back piece
(`hair_back`, drawn behind the body, same number). Hair is tinted with the hair dye; the
SECONDARY dye colours the tips / a gradient (see `parts.hair_tips`); beads and ties are TRIM.
Glow styles keep a few strands lit in the dark.
"""
from __future__ import annotations

import math

import numpy as np

import raster as R
import parts as P
from parts import SECONDARY, TRIM
from palette import GREY

W = H = P.W
hf_of = P.head_frame


def _px(hf, x, y):
    return P._px(hf, x, y)


def _strands(hf, segs):
    return P._strands(hf, segs)


def _seg(cv, m, det=(), base=None):
    cv.seg(R.clean(m), 4, top=1, bottom=1, back=1, base=base, details=list(det))


def _cap(hf, low=2.0, grow=0.0):
    return P._hair_cap(hf, low, grow)


def _fringe(hf, kind):
    if kind == "straight":
        return hf.poly([(0.0, -5.2), (4.5, -4.8), (6.2, -2.4), (6.0, -1.4), (0.5, -1.4)])
    if kind == "swept":
        return hf.poly([(-0.5, -5.2), (3.0, -5.0), (5.9, -2.6), (5.0, -1.5), (2.0, -2.2), (0.6, -0.4)])
    if kind == "curtain":
        return hf.poly([(0.0, -5.0), (3.0, -5.4), (3.4, -3.0), (2.4, -0.6), (1.2, -2.6)]) | \
            hf.poly([(3.0, -5.2), (5.8, -3.4), (6.0, -0.8), (4.6, -2.6)])
    if kind == "long":
        return hf.poly([(0.0, -5.2), (3.6, -5.0), (6.0, -2.6), (6.2, 1.0), (4.8, -0.6), (3.0, -1.2), (0.8, 0.0)])
    if kind == "spiky":
        return hf.poly([(0.6, -2.6), (1.9, 0.3), (2.9, -2.4)]) | hf.poly([(2.6, -2.6), (4.4, -0.2), (5.4, -2.1)])
    return R.empty(W, H)


def style(spec):
    def draw(sk, cv, v):
        hf = hf_of(sk)
        sw, lift = sk.pose.hair
        kind = spec["kind"]
        det = []
        m = R.empty(W, H)
        if kind == "buzz":
            m = _cap(hf, 0.6, grow=-0.6)
            dots = R.empty(W, H)
            for (yy, xx) in np.argwhere(m):
                if (xx + yy) % 2 == 0:
                    dots[yy, xx] = True
            cv.seg(m, 4, top=0, bottom=0, back=0, base=3, details=[(dots, 2)])
            return
        if kind == "bald":
            # shaved: a sparse stubble shadow over the scalp
            m = _cap(hf, 0.4, grow=-0.9)
            dots = R.empty(W, H)
            for (yy, xx) in np.argwhere(m):
                if (xx * 2 + yy) % 5 == 0:
                    dots[yy, xx] = True
            cv.put(dots, GREY[3], 4)
            return
        if kind == "cap":
            m = _cap(hf, spec.get("low", 2.0), spec.get("grow", 0.0))
        elif kind == "volume":
            m = hf.ell(-0.8, -1.4, 6.8, 6.0) & ~hf.poly([(0.8, -1.2), (3.0, -2.0), (9, -2.1), (9, 9), (0.0, 9), (0.0, 1.8)])
        elif kind == "side":
            m = _cap(hf, 1.2, grow=-0.4)
            top = hf.poly([(-5.4, -3.4), (-3.0, -6.4), (2.6, -6.8), (6.6, -3.6), (5.4, -2.0),
                           (2.0, -3.6), (-2.0, -4.4)])
            cv.seg(m & ~top, 4, top=0, bottom=0, back=0, base=3)
            m = top
        if spec.get("fringe"):
            m |= _fringe(hf, spec["fringe"])
        if spec.get("knot"):
            cv.seg(hf.ell(-1.6, -7.2, 2.2, 2.0), 4, top=1, bottom=1, back=1, base=4)
            cv.put(hf.line((-3.2, -5.6), (0.0, -5.6)) & ~R.empty(W, H), GREY[2], 4, ch=TRIM)
        if spec.get("spikes"):
            for (a, b, c) in (((-5.0, -2.5), (-9.0 - sw, -5.0), (-5.0, -5.0)),
                              ((-4.0, -4.6), (-6.0 - sw * .5, -9.0), (-1.5, -6.0)),
                              ((-1.5, -5.6), (0.4, -10.0 - lift * .2), (1.8, -5.6)),
                              ((1.0, -5.0), (4.8, -8.0), (3.8, -3.2))):
                m |= hf.poly([a, b, c])
        if spec.get("curls"):
            r = spec.get("curl_r", 1.6)
            for k in range(10):
                a = math.pi * (0.95 + 1.1 * k / 9)
                m |= hf.ell(-0.8 + 6.2 * math.cos(a), -1.6 + 5.6 * math.sin(a), r, r)
            m &= ~hf.poly([(0.8, -1.2), (3.0, -2.0), (9, -2.1), (9, 9), (0.0, 9), (0.0, 1.8)])
            dots = R.empty(W, H)
            for (x, y) in ((-5, -4), (-2.5, -6), (0.5, -5.5), (-4, -0.5), (-1.5, -2.5), (2.5, -3.5)):
                dots |= _px(hf, x, y)
            det.append((dots, 3))
        if spec.get("crownbraid"):
            br = R.empty(W, H)
            for k in range(7):
                t = k / 6
                br |= hf.ell(-6.0 + 11 * t, -4.6 - 1.4 * math.sin(math.pi * t), 1.2, 1.0)
            cv_br = br
        else:
            cv_br = None
        if spec.get("sidelock"):
            m |= hf.taper((0.6, 0.0), (0.4 - sw * 0.3, 6.0), 1.2, 0.8)
        if spec.get("slick"):
            det.append((_strands(hf, [((-5.0, -3.6), (2.0, -5.6)), ((-5.0, -2.0), (1.0, -4.2))]), 3))
        g = spec.get("glow")
        det.append((_strands(hf, [((-3.0, -3.5), (-1.5, -1.5))]), 3))
        det.append((hf.line((-4.2, -3.6), (-1.6, -4.6)), 6))
        _seg(cv, m, det)
        if cv_br is not None:
            cv.seg(cv_br, 4, top=1, bottom=1, back=0, base=5,
                   details=[(_strands(hf, [((-5.0, -4.0), (4.0, -5.4))]), 3)])
        if spec.get("beads"):
            for (x, y) in spec["beads"]:
                cv.put(R.dilate(_px(hf, x, y)) & (cv.rgba[..., 3] > 0), GREY[6], 4, ch=TRIM)
        if g:
            # a few strands lit at the tips (crystal / ember / spore hair)
            tips = _strands(hf, [((-6.0, -4.8), (-8.0 - sw, -6.0)), ((-0.8, -8.0), (0.0, -9.6)),
                                 ((3.6, -6.4), (4.4, -7.6)), ((-6.4, 0.4), (-7.4 - sw, 1.6))])
            tips &= cv.rgba[..., 3] > 0
            cv.rgba[tips] = GREY[6]
            cv.paint(tips, ch=TRIM, glow=True)

    return draw


def back(spec):
    def draw(sk, cv, v):
        hf = hf_of(sk)
        sw, lift = sk.pose.hair
        kind = spec["kind"]
        if kind == "long":
            n = spec.get("len", 12.0)
            tail_x = -4.2 - sw * 1.2
            tail_y = n - lift * 1.4
            m = hf.poly([(-6.0, -2.0), (-1.0, -1.0), (-0.2, 5.0), (tail_x + 3.6, tail_y - 0.8),
                         (tail_x + 2.0, tail_y + 0.6), (tail_x + 0.5, tail_y - 0.5),
                         (tail_x - 0.9, tail_y + 0.4), (tail_x - 1.8, tail_y - 1.6), (-6.8, 4.0)])
            det = [(_strands(hf, [((-3.0, 1.0), (tail_x + 1.5, tail_y - 1.5)), ((-5.0, 2.0), (tail_x - 0.5, tail_y - 2.5))]), 3)]
            if spec.get("wavy"):
                for k in range(3):
                    det.append((hf.line((-6.0 + k * 0.4, 1.0 + k * 3), (-3.0 + k * 0.4, 2.0 + k * 3)), 3))
            cv.seg(R.clean(m), -1, top=1, bottom=1, back=1, base=4, details=det)
        elif kind == "curly":
            m = R.empty(W, H)
            for k in range(9):
                t = k / 8
                m |= hf.ell(-4.4 - sw * t - 0.8 * math.sin(k), -1.0 + 10.0 * t - lift * t, 2.2, 2.0)
            cv.seg(R.clean(m), -1, top=1, bottom=2, back=1, base=4)
        elif kind == "twin":
            for k, x0 in enumerate((-4.6, -2.4)):
                a = (x0, -3.4)
                mid = (x0 - 2.8 - sw * 0.9, 0.6 - lift * 0.8)
                end = (x0 - 2.6 - sw * 1.8, 7.0 - lift * 1.8)
                m = hf.taper(a, mid, 1.7, 2.0) | hf.taper(mid, end, 2.0, 0.6)
                cv.seg(R.clean(m), -1, top=1, bottom=1, back=1, base=4 - k)
                cv.put(R.dilate(_px(hf, *a)), GREY[2], -1, ch=TRIM)
        elif kind == "braids":
            for k, x0 in enumerate((-4.8, -2.0)):
                m = R.empty(W, H)
                det = R.empty(W, H)
                for i in range(5):
                    t = i / 4
                    x = x0 - sw * 1.2 * t - 0.4 * t
                    y = 0.0 + 8.0 * t - lift * 1.4 * t
                    e = hf.ell(x + (0.4 if i % 2 else -0.4), y, 1.4, 1.3)
                    m |= e
                    det |= hf.line((x - 0.8, y + 0.4), (x + 0.8, y - 0.2)) & e
                cv.seg(m, -1, top=1, bottom=1, back=1, base=4 - k, details=[(det, 3)])
                cv.put(R.dilate(_px(hf, x0 - sw * 1.2 - 0.4, 8.6 - lift * 1.4)), GREY[6], -1, ch=TRIM)
        elif kind == "bun":
            cv.seg(hf.ell(-7.0, -0.6, 2.9, 2.8), -1, top=1, bottom=1, back=1, base=4,
                   details=[(hf.line((-9.0, -1.2), (-5.4, 0.6)), 3)])
            cv.put(hf.line((-9.2, -3.0), (-5.0, 2.2)), GREY[6], -1, ch=TRIM)
        elif kind == "locs":
            for k in range(5):
                x0 = -5.8 + k * 1.1
                ln = 9.0 + (k % 2) * 2.0
                end = (x0 - 1.0 - sw * 1.2, ln - lift * 1.2)
                cv.seg(hf.taper((x0, -2.0), end, 0.9, 0.7), -1, top=1, bottom=1, back=1, base=3 + (k % 2))
                if k % 2 == 0:
                    cv.put(R.dilate(_px(hf, end[0] + 0.2, end[1] - 2.0)), GREY[6], -1, ch=TRIM)
        elif kind == "wolf":
            pts = [(-1.0, -4.0), (-7.4 - sw, -2.6), (-5.4, -0.6), (-8.6 - sw, 1.6), (-5.6, 2.6),
                   (-7.2 - sw, 5.6), (-3.6, 4.2), (-2.4, 6.6), (-0.6, 2.0)]
            cv.seg(R.clean(hf.poly(pts)), -1, top=1, bottom=1, back=1, base=3)
        elif kind == "halfup":
            m = hf.taper((-5.4, -4.0), (-7.2 - sw, -1.6), 1.8, 1.4)
            m |= hf.poly([(-6.0, -1.0), (-1.0, 0.0), (-1.6, 7.0 - lift), (-6.6 - sw, 6.0 - lift)])
            cv.seg(R.clean(m), -1, top=1, bottom=1, back=1, base=4)
            cv.put(R.dilate(_px(hf, -5.4, -4.0)), GREY[6], -1, ch=TRIM)
    return draw


# name, front spec, back spec or None
STYLES = [
    ("Buzzcut", dict(kind="buzz"), None),
    ("Shaved", dict(kind="bald"), None),
    ("Long and Straight", dict(kind="cap", low=3.4, grow=0.2, fringe="straight"), dict(kind="long", len=13.0)),
    ("Top Knot", dict(kind="cap", low=1.4, grow=-0.2, knot=True, fringe="swept"), None),
    ("Twin Tails", dict(kind="cap", low=2.2, fringe="straight"), dict(kind="twin")),
    ("Short Curls", dict(kind="cap", low=1.6, curls=True, curl_r=1.4), None),
    ("Long Curls", dict(kind="cap", low=2.4, curls=True, curl_r=1.6), dict(kind="curly")),
    ("Side Shave", dict(kind="side"), None),
    ("Wavy Bob", dict(kind="volume", fringe="curtain"), dict(kind="long", len=4.0, wavy=True)),
    ("Spiky", dict(kind="cap", low=1.6, spikes=True, fringe="spiky"), None),
    ("Low Bun", dict(kind="cap", low=2.0, fringe="swept"), dict(kind="bun")),
    ("Pigtail Braids", dict(kind="cap", low=2.0, fringe="curtain"), dict(kind="braids")),
    ("Locs", dict(kind="cap", low=2.6, grow=0.2, fringe="swept", beads=((-5.0, -2.6),)), dict(kind="locs")),
    ("Cloud Fluff", dict(kind="volume", curls=True, curl_r=2.0), None),
    ("Wolf Cut", dict(kind="cap", low=2.2, spikes=True, fringe="long"), dict(kind="wolf")),
    ("Slicked Back", dict(kind="cap", low=1.2, grow=-0.2, slick=True), None),
    ("Curtain Fringe", dict(kind="cap", low=2.8, grow=0.2, fringe="curtain", sidelock=True), None),
    ("Crown Braid", dict(kind="cap", low=2.0, crownbraid=True, fringe="swept"), None),
    ("Mossy Tangle", dict(kind="cap", low=2.6, spikes=True, fringe="long", glow=True,
                          beads=((-6.0, -1.0), (1.0, -6.0))), dict(kind="wolf")),
    ("Crystal Crest", dict(kind="cap", low=1.4, spikes=True, glow=True), None),
    ("Ember Wisps", dict(kind="cap", low=2.0, spikes=True, fringe="spiky", glow=True), dict(kind="long", len=6.0)),
    ("Hood-Friendly Crop", dict(kind="cap", low=1.0, grow=-0.4, fringe="straight"), None),
    ("Half-Up", dict(kind="cap", low=2.6, fringe="straight", beads=((-5.4, -3.0),)), dict(kind="halfup")),
    ("Long Fringe", dict(kind="cap", low=2.4, fringe="long", sidelock=True), None),
]


def register(V):
    base = len(V["hair"])
    for i, (name, front, bk) in enumerate(STYLES):
        V["hair"].append((name, (lambda f: lambda sk, cv, v: f(sk, cv, v))(style(front))))
        if bk is not None:
            V["hair_back"].append((name + " (back)", (lambda f: lambda sk, cv, v: f(sk, cv, v))(back(bk)),
                                   base + i + 1))
