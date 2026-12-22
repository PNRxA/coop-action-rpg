"""Round-3 headgear: a parametric hat builder (`hat(spec)`): a crown shape, a brim and
ornaments. PRIMARY = the hat, SECONDARY = band / lining / second material, TRIM = metal bits,
gems, feathers; ornaments listed in `glow` stay lit in the dark.

Head frame: origin at the head centre, x forward, y down; the skull is ~5.5 x 5 px.
"""
from __future__ import annotations

import math

import numpy as np

import raster as R
import parts as P
from parts import PRIMARY, SECONDARY, TRIM
from palette import GREY

W = H = P.W


def _px(f, x, y):
    return P._px(f, x, y)


def _below(hf, y):
    return hf.poly([(-14, y), (14, y), (14, 14), (-14, 14)])


def _cocked(hf):
    """The tricorn's brim, seen from the side: a boat with its prow and stern up."""
    return hf.poly([(-9.8, -7.6), (-9.0, -3.6), (-6.0, -1.4), (0.0, -1.0), (6.0, -1.8), (9.4, -3.8), (10.6, -7.4),
                    (6.4, -5.2), (0.2, -4.0), (-5.6, -5.0)])


def _crown(hf, kind, sw, lift):
    """(mask, details) of the crown."""
    det = []
    if kind == "dome":
        m = hf.ell(-0.4, -1.8, 6.3, 4.6) & ~_below(hf, -1.2)
    elif kind == "beret":
        m = hf.ell(-1.6, -4.4, 6.8, 2.6) | (hf.ell(-0.4, -2.0, 6.0, 3.6) & ~_below(hf, -1.8))
        m |= _px(hf, -1.0, -7.4)
    elif kind == "beanie":
        m = hf.ell(-0.6, -1.6, 6.4, 5.2) & ~_below(hf, -0.8)
        det.append((hf.poly([(-7, -2.4), (7, -2.4), (7, -0.8), (-7, -0.8)]), 3))
    elif kind == "cone":
        tip = (-4.8 - sw * 0.8, -11.0 - lift * 0.3)
        m = hf.poly([(-5.0, -2.4), (4.6, -2.8), (1.4, -8.0), tip, (-3.4, -7.4)])
    elif kind == "tall":
        m = hf.poly([(-4.4, -3.0), (4.2, -3.4), (4.0, -10.6), (-4.0, -10.4)])
        det.append((hf.poly([(-4.6, -4.8), (4.6, -5.2), (4.6, -3.6), (-4.6, -3.2)]), 2))
    elif kind == "flat":
        m = hf.poly([(-5.6, -2.6), (5.2, -3.4), (4.8, -5.6), (-5.0, -5.0)])
    elif kind == "bucket":
        m = hf.poly([(-5.6, -1.8), (5.0, -2.4), (4.0, -6.4), (-4.4, -6.0)])
    elif kind == "toque":
        m = hf.poly([(-4.6, -2.4), (4.4, -3.0), (5.4, -7.4), (3.6, -11.0), (-1.0, -11.2),
                     (-4.6, -9.6), (-5.6, -6.4)])
        det.append((hf.line((0.0, -10.4), (0.4, -3.6)), 3))
        det.append((hf.line((-3.2, -9.0), (-2.8, -3.4)), 3))
    elif kind == "kettle":
        m = hf.ell(-0.4, -1.6, 6.2, 5.0) & ~_below(hf, -0.6)
        det.append((hf.line((-5.6, -3.0), (4.0, -5.6)), 5))
    elif kind == "hood":
        m = hf.ell(-0.7, -0.9, 6.9, 6.3)
        m |= hf.poly([(-5.0, -3.6), (-10.2 - sw, -0.2 - lift * .3), (-6.4, 1.6)])
        m |= hf.poly([(-6.8, 0.0), (0.0, 1.5), (1.6, 6.8), (-6.6, 7.2)])
        m &= ~hf.poly([(0.6, -2.6), (3.0, -3.4), (9, -3.6), (9, 9), (1.6, 9), (1.2, 3.0)])
        det.append((hf.line((-3.0, -4.0), (-4.5, 2.0)), 3))
    elif kind == "deephood":
        m = hf.ell(-0.9, -1.2, 7.2, 6.6)
        m |= hf.poly([(-5.0, -4.6), (-9.0 - sw, -6.6 - lift * .3), (-7.2, -1.0)])
        m |= hf.poly([(-6.8, 0.0), (0.0, 1.5), (2.4, 7.0), (-6.6, 7.4)])
        m &= ~hf.poly([(1.6, -2.0), (4.4, -2.6), (9, -2.8), (9, 9), (2.6, 9), (2.0, 3.6)])
    elif kind == "band":
        m = hf.poly([(-6.6, -2.8), (6.4, -3.6), (6.4, -2.0), (-6.6, -1.2)]) & hf.ell(-0.4, -1.0, 6.7, 6.0)
    elif kind == "crown":
        m = hf.poly([(-5.6, -2.6), (5.2, -3.4), (5.0, -5.2), (3.6, -4.4), (2.6, -6.8), (1.2, -4.6),
                     (-0.6, -7.0), (-1.8, -4.4), (-3.4, -6.6), (-4.2, -4.0), (-5.8, -5.0)])
    elif kind == "helm":
        m = hf.ell(-0.3, -0.8, 6.5, 6.0) | hf.poly([(-6.0, 0), (1.0, 0), (1.0, 5.0), (-5.6, 5.4)])
        m &= ~hf.poly([(1.2, -2.0), (9, -2.4), (9, 9), (1.4, 9)])
        det.append((hf.line((-1.0, -6.4), (5.4, -2.6)), 5))
    elif kind == "cage":
        m = hf.ell(-0.3, -1.2, 6.6, 5.8) & ~_below(hf, 0.2)
        bars = R.empty(W, H)
        for x in (-4.0, -1.4, 1.2, 3.8):
            bars |= hf.line((x, -6.4), (x, 0.0))
        det.append((bars, 2))
    elif kind == "cap":
        m = hf.ell(-0.6, -2.4, 6.2, 4.0) & ~_below(hf, -1.6)
    elif kind == "tricorn":   # a low crown inside a brim cocked up fore and aft
        m = (hf.ell(-0.6, -5.6, 4.2, 3.4) & ~_below(hf, -3.0)) | _cocked(hf)
    elif kind == "oilskin":   # a ribbed sou'wester crown
        m = hf.ell(-0.6, -2.6, 6.0, 5.2) & ~_below(hf, -1.6)
        det.append((hf.line((-0.4, -7.6), (0.6, -2.2)) | hf.line((-3.4, -6.6), (-4.0, -2.0)), 3))
    else:
        raise ValueError(kind)
    return R.clean(m), det


def _brim(hf, kind):
    if kind == "short":
        return hf.poly([(1.0, -2.7), (8.4, -2.0), (8.0, -0.9), (1.0, -1.3)])
    if kind == "wide":
        return hf.ell(0.0, -2.6, 9.2, 1.6)
    if kind == "mid":
        return hf.ell(0.0, -2.6, 7.6, 1.4)
    if kind == "back":   # long back brim (sou'wester)
        return hf.poly([(-9.6, -0.6), (-3.0, -2.4), (6.6, -2.8), (7.0, -1.8), (-3.0, -1.2), (-9.4, 1.0)])
    if kind == "peak":
        return hf.poly([(2.0, -2.8), (8.8, -3.4), (8.6, -2.4), (2.0, -1.6)])
    if kind == "souwester":   # short upturned front, a long flap down the neck
        return hf.poly([(8.4, -4.2), (8.2, -2.2), (1.0, -1.4), (-4.0, 0.0), (-10.2, 5.0), (-11.2, 3.4),
                        (-6.4, -2.8), (1.0, -3.0)])
    return R.empty(W, H)


def hat(spec):
    kind = spec["crown"]

    def draw(sk, cv, v):
        bottom = spec.get("ground", -1.5)
        hf = P.hat_frame(sk, bottom)
        sw, lift = sk.pose.hair
        g = spec.get("glow", ())
        orn = spec.get("orn", ())
        # things behind the crown first
        if "plume" in orn:
            pl = hf.taper((-1.0, -6.2), (-6.0 - sw, -8.0 - lift * .2), 1.4, 0.8) | \
                hf.taper((-6.0 - sw, -8.0 - lift * .2), (-9.4 - sw * 1.5, -4.4 - lift * .3), 0.8, 0.4)
            with cv.channel(TRIM):
                cv.seg(pl, 4, base=4, top=1, bottom=0, back=0)
        if "tails" in orn:
            t1 = hf.taper((-6.0, -2.2), (-9.4 - sw * 1.2, -1.6 + lift * -.3), 1.0, 0.6)
            t2 = hf.taper((-6.0, -1.6), (-8.8 - sw * 0.9, 1.6 - lift * .4), 0.9, 0.5)
            with cv.channel(SECONDARY):
                cv.seg(t2, 4, base=3, top=0, bottom=0, back=0)
                cv.seg(t1, 4, base=4, top=0, bottom=1, back=0)
        if "veil" in orn:
            vl = hf.poly([(-6.8, -1.0), (-1.0, -1.0), (0.2, 7.4), (-7.6 - sw, 7.0)])
            with cv.channel(SECONDARY):
                cv.seg(R.clean(vl), 4, base=5, top=0, bottom=1, back=1,
                       details=[(hf.line((-3.6, 0.0), (-4.0, 6.6)), 4)])
        if "scallop" in orn:   # a fan of shell points standing up behind a band
            fan = R.empty(W, H)
            for (x, tx, ty) in ((-5.6, -7.4, -5.2), (-2.8, -3.6, -6.4), (5.2, 6.8, -5.8)):
                fan |= hf.poly([(x - 1.6, -3.0), (tx - 0.9, ty + 0.4), (tx + 0.9, ty), (x + 1.6, -3.2)])
            cv.seg(fan, 4, base=5, top=1, bottom=0, back=0)
        crown, det = _crown(hf, kind, sw, lift)
        brim = _brim(hf, spec.get("brim", "none"))
        with cv.channel(PRIMARY):
            if spec.get("brim_first"):
                cv.seg(brim, 4, top=1, bottom=1, back=0, base=3)
            cv.seg(crown, 4, top=1, bottom=1, back=1, base=spec.get("base", 4), details=det)
            if not spec.get("brim_first"):
                cv.seg(brim, 4, top=1, bottom=1, back=0, base=3)
        if spec.get("band"):
            y0 = {"tall": -4.8, "bucket": -3.6, "cone": -4.0, "dome": -3.0}.get(kind, -3.2)
            band = hf.poly([(-8, y0 - 0.9), (8, y0 - 1.3), (8, y0 + 0.3), (-8, y0 + 0.7)]) & crown
            cv.rgba[band] = GREY[3]
            cv.paint(band, ch=SECONDARY)
        if spec.get("rim"):
            rim = crown & ~R.erode(crown) & R.shift(crown, 0, -1) & ~R.shift(crown, 0, 1)
            cv.paint(crown & ~_below(hf, 30) & ~R.shift(crown, 0, -2), ch=PRIMARY)
            edge = crown & ~R.shift(crown, 0, -1)
            cv.paint(edge | R.shift(edge, 0, -1) & crown, ch=TRIM)
        # ornaments in front
        if "feather" in orn:
            fe = hf.taper((-3.5, -4.4), (-8.6, -6.6), 1.1, 0.5)
            with cv.channel(TRIM):
                cv.seg(fe, 4, top=1, bottom=0, back=0, base=5)
        if "gem" in orn:
            gm = hf.ell(3.8, -4.4, 1.2, 1.4)
            with cv.channel(TRIM, glow="gem" in g):
                cv.seg(gm, 4, base=5, top=1, bottom=1, back=1)
            cv.put(_px(hf, 3.4, -5.0) & gm, GREY[6], 4, ch=TRIM, glow="gem" in g)
        if "crystals" in orn:
            cr = (hf.poly([(-4.4, -3.6), (-3.6, -8.6), (-2.6, -3.8)]) | hf.poly([(-1.2, -4.0), (0.2, -10.2), (1.4, -4.4)])
                  | hf.poly([(2.6, -4.2), (3.4, -8.0), (4.4, -4.0)]))
            with cv.channel(TRIM, glow="crystals" in g):
                cv.seg(cr, 4, base=5, top=1, bottom=1, back=1)
        if "lamp" in orn:
            # a small lamp: on the brow (headlamp) or on top (lantern cage)
            if kind == "cage":
                fl = hf.ell(-0.4, -8.2, 1.4, 1.8)
                cv.seg(hf.poly([(-2.0, -6.4), (1.2, -6.4), (0.6, -7.0), (-1.4, -7.0)]), 4, ch=TRIM)
                cv.seg(fl, 4, base=6, top=0, bottom=0, back=0, ch=TRIM, glow="lamp" in g)
                cv.put(hf.line((-0.4, -10.0), (-0.4, -11.0)), GREY[2], 4, ch=TRIM)
            else:
                lp = hf.ell(4.4, -3.6, 1.4, 1.4)
                cv.seg(lp, 4, base=5, top=1, bottom=1, back=0, ch=TRIM)
                cv.put(hf.ell(4.8, -3.6, 0.8, 0.8), GREY[6], 4, ch=TRIM, glow="lamp" in g)
        if "beacon" in orn:   # a small lamp room: gallery, lit glass, a domed cap
            cv.seg(hf.poly([(-0.6, -4.0), (3.2, -4.2), (2.8, -6.6), (-0.2, -6.4)]), 4, base=5, top=0, bottom=0,
                   back=1)
            cv.seg(hf.poly([(-0.6, -7.2), (3.2, -7.4), (3.2, -10.4), (-0.6, -10.2)]), 4, base=6, top=0,
                   bottom=0, back=0, ch=TRIM, glow="beacon" in g)
            cv.put(hf.line((-1.4, -6.8), (4.0, -7.0)), GREY[2], 4, ch=SECONDARY)
            cv.seg(hf.poly([(-1.8, -10.4), (4.4, -10.6), (1.3, -13.4)]), 4, base=4, top=1, bottom=0,
                   back=1, ch=SECONDARY)
            for (x, y) in ((6.0, -9.2), (7.6, -9.8), (-3.4, -9.4)):
                cv.put(_px(hf, x, y), GREY[6], 4, ch=TRIM, glow="beacon" in g)
        if "crust" in orn:   # salt along the cocked edge, a few barnacles, a cockade
            boat = R.clean(_cocked(hf))
            cv.seg(boat, 4, base=4, top=0, bottom=1, back=1)
            edge = boat & ~R.shift(boat, 0, 1)
            cv.put(edge, GREY[6], 4, ch=SECONDARY)
            for (x, y) in ((-6.4, -3.6), (-1.6, -2.4)):
                cv.put(R.dilate(_px(hf, x, y)) & boat, GREY[5], 4, ch=SECONDARY)
                cv.put(_px(hf, x, y) & boat, GREY[2], 4)
            cv.put(hf.ell(3.6, -3.2, 1.3, 1.3) & boat, GREY[6], 4, ch=TRIM)
            cv.put(_px(hf, 3.6, -3.2) & boat, GREY[3], 4, ch=TRIM)
        if "lining" in orn:   # the pale lining shows where the brim turns
            low = brim & ~R.shift(brim, 0, -1)
            cv.rgba[low] = GREY[5]
            cv.paint(low, ch=SECONDARY)
            strap = hf.line((1.2, -1.4), (2.0, 4.8)) | hf.line((2.0, 4.8), (4.0, 5.8))
            cv.put(strap, GREY[3], 4, ch=SECONDARY)
            cv.put(R.dilate(_px(hf, 4.0, -4.0)) & crown, GREY[5], 4, ch=TRIM)
            cv.put(_px(hf, 4.0, -4.0) & crown, GREY[6], 4, ch=TRIM)
        if "flame" in orn:
            fl = hf.poly([(2.6, -3.8), (3.2, -7.4), (4.4, -5.8), (4.6, -3.8)])
            cv.seg(R.clean(fl), 4, base=6, top=0, bottom=0, back=0, ch=TRIM, glow="flame" in g)
        if "goggles" in orn:
            for (x, y, r) in ((0.4, -3.6, 1.5), (3.4, -3.8, 1.7)):
                rim = hf.ell(x, y, r, r)
                lens = hf.ell(x, y, r - 0.7, r - 0.7)
                cv.seg(rim, 4, base=5, top=1, bottom=1, back=0, ch=TRIM, details=[(lens, 3)])
                cv.paint(lens, ch=SECONDARY, glow="goggles" in g)
                if "goggles" in g:
                    cv.rgba[lens] = GREY[6]
        if "horns" in orn:
            hb = hf.taper((-3.6, -3.8), (-5.6, -7.6), 1.3, 0.8) | hf.taper((-5.6, -7.6), (-3.8, -10.0), 0.8, 0.3)
            hfm = hf.taper((-0.6, -4.8), (-2.0, -9.0), 1.5, 1.0) | hf.taper((-2.0, -9.0), (0.2, -11.6), 1.0, 0.3)
            cv.seg(hb, 4, base=3, top=0, ch=SECONDARY)
            cv.seg(hfm, 4, top=1, bottom=0, back=1, base=5, ch=SECONDARY)
        if "antlers" in orn:
            an = (hf.line((-2.0, -4.6), (-4.4, -9.6)) | hf.line((-3.4, -7.4), (-6.2, -8.2)) |
                  hf.line((1.2, -4.8), (1.8, -9.8)) | hf.line((1.6, -7.6), (3.8, -9.0)))
            an = R.dilate(an) & ~R.erode(R.dilate(an)) | an
            cv.seg(an, 4, base=4, top=1, bottom=1, back=1, ch=SECONDARY)
        if "antenna" in orn:
            for x0 in (0.0, 2.4):
                tip = (x0 + 3.0 - sw * 0.5, -11.0 - lift * 0.3)
                cv.put(hf.line((x0, -5.0), tip), GREY[2], 4, ch=TRIM)
                fe = hf.ell(tip[0] - 0.4, tip[1] + 0.8, 0.9, 1.8, 0.4)
                cv.seg(fe, 4, base=5, top=1, bottom=1, back=0, ch=SECONDARY, glow="antenna" in g)
        if "flowers" in orn:
            for k, (x, y) in enumerate(((-5.0, -2.4), (-2.4, -4.2), (0.6, -4.8), (3.4, -4.2))):
                fl = hf.ell(x, y - 0.6, 1.2, 1.1)
                cv.seg(fl, 4, base=5, top=1, bottom=1, back=0, ch=TRIM if k % 2 else SECONDARY)
                cv.put(_px(hf, x, y - 0.6), GREY[6], 4, ch=TRIM)
        if "leaves" in orn:
            m = R.empty(W, H)
            for k in range(6):
                t = k / 5
                x = -6.0 + 11.0 * t
                y = -3.4 - 1.0 * t - 1.2 * math.sin(math.pi * t)
                m |= hf.ell(x, y - 1.0, 0.9, 1.8, 0.3)
            cv.seg(m, 4, top=1, bottom=1, back=1, ch=SECONDARY)
        if "mushrooms" in orn:
            for (x, y) in ((-4.6, -5.2), (-1.6, -6.6)):
                cap_ = hf.ell(x, y, 1.6, 1.0)
                cv.seg(cap_, 4, base=5, top=1, bottom=0, back=0, ch=TRIM, glow="mushrooms" in g)
        if "pompom" in orn:
            cv.seg(hf.ell(-1.4, -7.4, 1.7, 1.6), 4, base=5, top=1, bottom=1, back=1, ch=SECONDARY)
        if "eyes" in orn:   # ember eyes glowing inside a deep hood
            cv.put(_px(hf, 3.4, -0.2) | _px(hf, 5.2, -0.2), GREY[6], 4, ch=TRIM, glow=True)
        if "buckle" in orn:
            cv.put(_px(hf, 1.4, -3.6) | _px(hf, 2.4, -3.6), GREY[6], 4, ch=TRIM)
        if "pin" in orn:
            cv.put(R.dilate(_px(hf, -2.6, -4.2)) & cv_has(cv), GREY[6], 4, ch=TRIM)
        if "patch" in orn:
            pm = hf.poly([(-3.0, -4.6), (-1.0, -4.8), (-1.0, -3.0), (-3.0, -2.8)]) & cv_has(cv)
            cv.rgba[pm] = GREY[5]
            cv.paint(pm, ch=SECONDARY)
        if "spikes" in orn:
            sp = hf.poly([(-1.0, -5.8), (-0.2, -9.4), (0.8, -5.8)]) | hf.poly([(-4.6, -4.0), (-5.6, -7.6), (-3.2, -4.8)])
            cv.seg(sp, 4, base=5, top=1, bottom=1, back=0, ch=TRIM)
        if "ears" in orn:
            e1 = hf.poly([(-4.4, -4.0), (-5.0, -8.8), (-2.0, -5.0)])
            e2 = hf.poly([(0.2, -5.0), (1.4, -9.4), (2.8, -4.8)])
            cv.seg(e1 | e2, 4, base=4, top=1, bottom=1, back=1, ch=PRIMARY,
                   details=[(hf.line((-4.2, -5.0), (-4.4, -7.4)) | hf.line((1.3, -5.4), (1.5, -8.0)), 6)])
            cv.paint(hf.line((-4.2, -5.0), (-4.4, -7.4)) | hf.line((1.3, -5.4), (1.5, -8.0)), ch=SECONDARY)

    return draw


def cv_has(cv):
    return cv.rgba[..., 3] > 0


HATS = [
    ("Beret", dict(crown="beret", orn=("pin",))),
    ("Straw Hat", dict(crown="dome", brim="wide", band=True)),
    ("Bandana", dict(crown="cap", orn=("tails",), base=4)),
    ("Bucket Hat", dict(crown="bucket", brim="mid", band=True)),
    ("Tall Hat", dict(crown="tall", brim="mid", orn=("feather",))),
    ("Knit Beanie", dict(crown="beanie", orn=("pompom",))),
    ("Flower Crown", dict(crown="band", orn=("flowers",))),
    ("Feathered Cap", dict(crown="cap", brim="peak", orn=("plume",), band=True)),
    # biome sets
    ("Mossbound Hood", dict(crown="hood", orn=("leaves", "mushrooms"), glow=("mushrooms",), ground=6.8)),
    ("Geode Circlet", dict(crown="band", orn=("crystals",), glow=("crystals",))),
    ("Cinderforged Helm", dict(crown="kettle", brim="short", orn=("goggles", "spikes"), glow=("goggles",), rim=True)),
    # boss sets
    ("Lantern-Cage Helm", dict(crown="cage", orn=("lamp",), glow=("lamp",), ground=0.2)),
    ("Wraith Hood", dict(crown="deephood", orn=("eyes",), ground=7.0)),
    # professions
    ("Delver's Lamp Helmet", dict(crown="kettle", brim="short", orn=("lamp",), glow=("lamp",), rim=True)),
    ("Forager's Wide Hat", dict(crown="dome", brim="wide", orn=("leaves",), band=True)),
    ("Angler's Rain Hat", dict(crown="bucket", brim="back", band=True)),
    ("Scrounger's Patch Cap", dict(crown="cap", brim="peak", orn=("patch", "pin"))),
    ("Cook's Toque", dict(crown="toque", band=True)),
    ("Smith's Cap", dict(crown="cap", brim="short", band=True, orn=("buckle",))),
    ("Stillworker's Cap", dict(crown="beret", orn=("goggles",), glow=())),
    # factions
    ("Lamplighter's Peaked Hat", dict(crown="flat", brim="peak", band=True, orn=("flame",), glow=("flame",))),
    ("Warden Kettle Helm", dict(crown="kettle", brim="mid", rim=True, orn=("plume",))),
    ("Moth-Feather Hat", dict(crown="beret", orn=("antenna",), glow=("antenna",))),
    ("Mender's Veil", dict(crown="cap", orn=("veil",), base=5)),
    ("Wayfinder's Folded Hat", dict(crown="flat", brim="wide", orn=("feather", "pin"), band=True)),
    ("Foundry Soot Cap", dict(crown="cap", brim="peak", orn=("goggles",))),
    # skills
    ("Emberlore Circlet", dict(crown="band", orn=("flame", "gem"), glow=("flame", "gem"))),
    ("Barkhide Antler Crown", dict(crown="band", orn=("antlers",))),
    ("Paper Party Crown", dict(crown="crown", rim=True)),
    ("Fox-Eared Hood", dict(crown="hood", orn=("ears",), ground=6.8)),
    # the Galewell (act 4): biome set, boss set, the Sounding
    ("Windwarden Hood", dict(crown="hood", orn=("feather", "pin"), ground=6.8)),
    ("Sough Cowl", dict(crown="deephood", orn=("antenna",), glow=("antenna",), ground=7.0)),
    ("Line-Walker's Lamp Hood", dict(crown="hood", orn=("lamp",), glow=("lamp",), ground=6.8)),
    # Lantern Trials (the trial shop, seals)
    ("Seal-Bearer's Circlet", dict(crown="band", orn=("gem", "pin"), glow=("gem",))),
    # the Slackwater (act 5): boss set, drop set, the ferrykeeper's own
    ("Beacon Crown", dict(crown="band", orn=("scallop", "beacon"), glow=("beacon",))),
    ("Saltworn Tricorn", dict(crown="tricorn", orn=("crust",))),
    ("Ferrykeeper's Souwester", dict(crown="oilskin", brim="souwester", orn=("lining",), ground=4.0)),
]


def register(V):
    V["headgear"] += [(n, hat(s)) for n, s in HATS]
