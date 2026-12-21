"""Round-2 paper-doll variants (hair 5-10, faces 4-8, headgear 4-10, tops 4-10,
bottoms 4-8, capes 3-5, weapons 4-8). Registered into parts.VARIANTS by
parts.py on import; part metadata lives in META at the bottom."""
from __future__ import annotations

import math

import numpy as np

import raster as R
import parts as P
from palette import (GREY, STEEL_RAMP, GOLD_RAMP, WOOD_RAMP, LEATHER_RAMP, CRYSTAL_RAMP,
                     INK, WHITE, hx, RED, RUST, EMBER_D, AMBER, CREAM, ORANGE)

W = H = P.W
Fr = P.Frame
hf_of = P.head_frame
tf_of = P.torso_frame


def hat_frame(sk, bottom=0.0):
    return P.hat_frame(sk, bottom)


# ---------------------------------------------------------------------------
# Hair
# ---------------------------------------------------------------------------

def hair_mohawk(sk, cv):
    hf = hf_of(sk)
    sw, lift = sk.pose.hair
    stub = P._hair_cap(hf, 1.4, grow=-0.3)
    crest = hf.poly([(-5.4, -2.6), (-8.4 - sw, -6.2 - lift * .3), (-4.2, -6.0), (-4.6 - sw * .5, -10.2),
                     (-1.4, -7.4), (-0.4, -10.6 - lift * .2), (1.6, -6.6), (3.2, -7.6), (2.6, -4.4), (-2, -4.6)])
    crest = R.clean(crest)
    cv.seg(stub & ~crest, 4, base=3, top=0, bottom=0, back=0,
           details=[(P._strands(hf, [((-4, -2), (-1, -3.5))]), 2)])
    cv.seg(crest, 4, top=1, bottom=1, back=1,
           details=[(P._strands(hf, [((-3, -5), (-4.5, -8.5)), ((0, -5.5), (-0.4, -9))]), 3)])


def hair_buns(sk, cv):
    hf = hf_of(sk)
    m = P._hair_cap(hf, 2.0, grow=0.0)
    m |= hf.poly([(0.0, -5.0), (3.6, -4.8), (5.8, -2.4), (4.6, -1.4), (3.0, -2.6), (1.6, -1.2), (0.6, -2.4)])
    m = R.clean(m)
    cv.seg(hf.ell(-4.6, -5.4, 2.4, 2.3), 4, top=1, bottom=1, back=1, base=3)
    cv.seg(m, 4, top=1, bottom=1, back=1,
           details=[(P._strands(hf, [((-1, -4.6), (-3.6, -2.0))]), 3), (hf.line((-4.4, -3.4), (-2.0, -4.6)), 6)])
    cv.seg(hf.ell(1.4, -6.2, 2.4, 2.2), 4, top=1, bottom=1, back=1,
           details=[(hf.line((0.4, -6.8), (1.6, -7.4)), 6), (hf.line((0.0, -5.0), (2.6, -5.0)), 2)])


def hair_braid(sk, cv):
    hf = hf_of(sk)
    m = P._hair_cap(hf, 2.4, grow=0.1)
    m |= hf.poly([(-1.0, -5.3), (3.4, -5.0), (6.0, -2.4), (5.2, -1.2), (2.4, -2.6), (0.4, -1.0)])
    m = R.clean(m)
    cv.seg(m, 4, top=1, bottom=1, back=1,
           details=[(P._strands(hf, [((0.0, -4.6), (2.8, -2.6))]), 3), (hf.line((-4.4, -2.8), (-1.8, -4.4)), 6)])


def hair_back_braid(sk, cv):
    hf = hf_of(sk)
    sw, lift = sk.pose.hair
    pts = []
    n = 6
    for i in range(n):
        t = i / (n - 1)
        x = -5.0 - sw * 1.4 * t - 0.6 * t
        y = 0.0 + 11.0 * t - lift * 1.6 * t
        pts.append((x, y))
    m = np.zeros((H, W), dtype=bool)
    det = np.zeros((H, W), dtype=bool)
    for i, (x, y) in enumerate(pts[:-1]):
        r = 1.9 - 0.15 * i
        e = hf.ell(x + (0.5 if i % 2 else -0.5), y, r, r * 0.95)
        m |= e
        det |= hf.line((x - r * .6, y + r * .4), (x + r * .6, y - r * .1)) & e
    tx, ty = pts[-1]
    tail = hf.taper((tx, ty - 1.0), (tx - 0.5, ty + 2.5), 1.2, 0.4)
    tie = hf.ell(tx, ty - 1.2, 1.2, 0.8)
    cv.seg(m | tail, -1, top=1, bottom=1, back=1, details=[(det, 3), (tie, 2)])


def hair_afro(sk, cv):
    hf = hf_of(sk)
    m = hf.ell(-1.0, -1.8, 7.0, 6.2)
    for k in range(11):
        a = math.pi * (0.95 + 1.15 * k / 10)
        m |= hf.ell(-1.0 + 6.8 * math.cos(a), -1.8 + 6.0 * math.sin(a), 1.7, 1.7)
    cut = hf.poly([(0.8, -1.4), (3.0, -2.2), (9, -2.3), (9, 9), (0.0, 9), (0.0, 2.0)])
    m &= ~cut
    m = R.clean(m)
    curls = np.zeros((H, W), dtype=bool)
    for (x, y) in ((-5, -4), (-2.5, -6), (0.5, -5.5), (-4, -0.5), (-6, 1.5), (-1.5, -2.5), (2.5, -3.5)):
        curls |= P._px(hf, x, y) | P._px(hf, x + 1, y + 0.6)
    cv.seg(m, 4, top=1, bottom=2, back=1, details=[(curls, 3), (hf.line((-5.0, -5.6), (-2.5, -7.0)), 6)])


def hair_swept(sk, cv):
    hf = hf_of(sk)
    sw, lift = sk.pose.hair
    side = P._hair_cap(hf, 1.0, grow=-0.3)
    top = hf.poly([(-5.6, -2.6), (-4.6, -5.4), (-1.0, -6.6), (3.6, -6.0), (7.6 + sw * .2, -3.8 - lift * .2),
                   (6.8, -2.0), (5.2, -2.6), (4.6, -1.0), (2.6, -2.6), (-1.0, -3.6), (-4.6, -2.0)])
    top = R.clean(top)
    cv.seg(side & ~top, 4, base=3, top=0, bottom=0, back=0)
    cv.seg(top, 4, top=1, bottom=1, back=1,
           details=[(P._strands(hf, [((-3.0, -4.6), (3.0, -4.2)), ((0.0, -5.6), (6.0, -3.0))]), 3)])


def hair_mane(sk, cv):
    hf = hf_of(sk)
    sw, lift = sk.pose.hair
    m = P._hair_cap(hf, 2.6, grow=0.3)
    for poly in ([(-2.0, -5.6), (-1.2, -9.4), (1.2, -5.8)], [(0.6, -5.4), (3.4, -8.0), (3.6, -4.0)],
                 [(0.6, -2.4), (2.0, 0.6), (3.0, -2.4)], [(2.6, -2.6), (4.6, 0.2), (5.6, -2.0)]):
        m |= hf.poly(poly)
    m = R.clean(m)
    cv.seg(m, 4, top=1, bottom=1, back=1,
           details=[(P._strands(hf, [((-3.0, -4.5), (-1.0, -2.0))]), 3), (hf.line((-4.0, -3.6), (-1.6, -4.8)), 6)])


def hair_back_mane(sk, cv):
    hf = hf_of(sk)
    sw, lift = sk.pose.hair
    pts = [(-2.0, -6.0)]
    spikes = [(-7.0, -6.5), (-6.2, -3.6), (-10.0, -2.5), (-7.2, 0.2), (-10.4, 3.0), (-6.8, 3.6),
              (-8.8, 8.0), (-4.8, 5.6), (-4.6, 9.4), (-2.2, 5.4)]
    for i, (x, y) in enumerate(spikes):
        k = 1.0 if i % 2 == 0 else 0.5
        pts.append((x - sw * k, y - lift * k * (0.3 + 0.1 * i)))
    pts.append((0.0, 2.0))
    m = R.clean(hf.poly(pts))
    cv.seg(m, -1, top=1, bottom=1, back=1, base=3,
           details=[(P._strands(hf, [((-3, -2), (-7 - sw, 2)), ((-3, 2), (-6 - sw, 6))]), 2)])


# ---------------------------------------------------------------------------
# Faces (own colours)
# ---------------------------------------------------------------------------

EYE = P.EYE
MOUTH = P.MOUTH
BLUSH = P.BLUSH


def draw_face_x(sk, cv, v):
    hf = hf_of(sk)
    expr = sk.pose.face
    ex = [2.1, 4.4]
    px = lambda x, y: P._px(hf, x, y)
    if expr in ("hurt", "dead"):
        P.draw_face(sk, cv, 1)
        if v == 7:
            cv.put(px(4.4, 0.1) | px(4.4, 1.1) | px(5.0, 0.1) | px(5.0, 1.1), hx("2a2033"), 4)
        return
    if v == 4:      # sleepy
        for x in ex:
            cv.put(px(x - 0.4, 1.0) | px(x + 0.6, 1.0), EYE, 4)
        cv.put(px(3.4, 3.3), MOUTH, 4)
    elif v == 5:    # fanged grin
        for x in ex:
            cv.put(px(x, 0.1) | px(x, 1.1), EYE, 4)
        cv.put(px(2.9, 3.2) | px(3.9, 3.2) | px(4.8, 2.8), MOUTH, 4)
        cv.put(px(3.9, 4.0), WHITE, 4)
    elif v == 6:    # cheery ^ ^
        for x in ex:
            cv.put(px(x - 0.9, 1.0) | px(x, 0.1) | px(x + 0.9, 1.0), EYE, 4)
        cv.put(px(3.1, 3.2) | px(4.0, 3.2), MOUTH, 4)
        cv.put(px(3.6, 3.9), hx("c85a6a"), 4)
        cv.put(px(5.0, 2.2), BLUSH, 4)
    elif v == 7:    # eyepatch
        cv.put(px(ex[0], 0.1) | px(ex[0], 1.1), EYE, 4)
        patch = (px(3.6, -0.2) | px(4.4, -0.2) | px(5.0, -0.2) | px(3.6, 0.8) | px(4.4, 0.8) |
                 px(5.0, 0.8) | px(4.4, 1.8))
        strap = hf.line((3.4, -0.8), (-2.0, -3.6))
        cv.put(strap, hx("5a3a2a"), 4)
        cv.put(patch, hx("1e1626"), 4)
        cv.put(px(3.3, 3.3) | px(4.1, 3.4), MOUTH, 4)
    else:           # 8 freckled, wide eyes
        for x in ex:
            cv.put(px(x, -0.4) | px(x, 0.6) | px(x, 1.6), EYE, 4)
            cv.put(px(x, -0.4), WHITE, 4)
        cv.put(px(3.4, 3.6), MOUTH, 4)
        cv.put(px(3.0, 2.3) | px(4.9, 2.4) | px(3.9, 2.9), hx("b0645a"), 4)


# ---------------------------------------------------------------------------
# Headgear
# ---------------------------------------------------------------------------

def hat_hood(sk, cv):
    hf = hat_frame(sk, 6.8)
    sw, lift = sk.pose.hair
    m = hf.ell(-0.7, -0.9, 6.7, 6.1)
    m |= hf.poly([(-5.0, -3.6), (-9.6 - sw, -1.0 - lift * .3), (-6.2, 1.0)])
    m |= hf.poly([(-6.6, 0.0), (0.0, 1.5), (1.6, 6.6), (-6.4, 7.0)])
    opening = hf.poly([(0.4, -2.4), (3.0, -3.2), (9, -3.4), (9, 9), (1.4, 9), (1.0, 3.0)])
    m &= ~opening
    m = R.clean(m)
    rim = hf.poly([(0.0, -3.0), (3.0, -3.8), (3.0, -2.6), (0.6, -1.8), (0.4, 3.5), (-0.6, 3.5)]) & m
    cv.seg(m, 4, top=1, bottom=1, back=1, base=4,
           details=[(rim, 5), (hf.line((-3.0, -4.0), (-4.5, 2.0)), 3), (hf.line((-1.0, 2.5), (-3.0, 6.0)), 3)])


def hat_headband(sk, cv):
    hf = hat_frame(sk, -1.2)
    sw, lift = sk.pose.hair
    band = hf.poly([(-6.6, -2.8), (6.4, -3.6), (6.4, -2.0), (-6.6, -1.2)]) & hf.ell(-0.4, -1.0, 6.7, 6.0)
    t1 = hf.taper((-6.0, -2.2), (-9.4 - sw * 1.2, -1.6 + lift * -.3), 1.0, 0.6)
    t2 = hf.taper((-6.0, -1.6), (-8.8 - sw * 0.9, 1.6 - lift * .4), 0.9, 0.5)
    cv.seg(t2, 4, base=3, top=0, bottom=0, back=0)
    cv.seg(t1, 4, base=4, top=0, bottom=1, back=0)
    cv.seg(band, 4, top=1, bottom=1, back=0, details=[(P._px(hf, 3.6, -2.6), 6)])


def hat_circlet(sk, cv):
    hf = hat_frame(sk, -2.3)
    band = hf.poly([(-6.2, -3.2), (6.2, -3.9), (6.2, -3.0), (-6.2, -2.3)]) & hf.ell(-0.4, -1.0, 6.4, 5.8)
    gem = hf.ell(4.4, -4.4, 1.3, 1.5)
    tips = hf.poly([(1.0, -3.4), (1.6, -5.4), (2.2, -3.5)]) | hf.poly([(-2.6, -3.0), (-2.2, -4.8), (-1.6, -3.1)])
    cv.seg(band | tips, 4, base=5, top=1, bottom=1, back=0)
    cv.seg(gem, 4, base=4, top=1, bottom=1, back=1, details=[(P._px(hf, 4.0, -5.0), 6)])


def hat_mushroom(sk, cv):
    hf = hat_frame(sk, -1.8)
    cap = hf.ell(-0.6, -4.6, 8.4, 4.4) & ~hf.poly([(-12, -2.6), (12, -2.6), (12, 12), (-12, 12)])
    gills = hf.poly([(-8.4, -2.6), (7.6, -2.6), (6.6, -1.8), (-7.4, -1.8)])
    spots = hf.ell(-3.4, -6.2, 1.4, 1.1) | hf.ell(1.6, -7.0, 1.1, 0.9) | hf.ell(4.4, -4.6, 1.1, 1.1) | hf.ell(-6.4, -3.8, 0.9, 0.9)
    cv.seg(gills, 4, base=3, top=0, bottom=1, back=0,
           details=[(hf.line((-6, -2.2), (6, -2.2)), 2)])
    cv.seg(cap, 4, top=1, bottom=1, back=1, details=[(spots & cap, 6)])


def hat_goggles(sk, cv):
    hf = hat_frame(sk, -2.0)
    strap = hf.poly([(-6.4, -3.4), (5.0, -4.6), (5.0, -3.2), (-6.4, -2.0)]) & hf.ell(-0.4, -1.0, 6.5, 5.9)
    cv.seg(strap, 4, base=3, top=0, bottom=1, back=0)
    for (x, y, r) in ((0.6, -4.4, 1.5), (3.6, -4.6, 1.7)):
        rim = hf.ell(x, y, r, r)
        lens = hf.ell(x, y, r - 0.7, r - 0.7)
        cv.seg(rim, 4, base=5, top=1, bottom=1, back=0, details=[(lens, 2), (P._px(hf, x - 0.4, y - 0.4) & lens, 6)])


def hat_greathelm(sk, cv):
    hf = hat_frame(sk, 5.4)
    sw, lift = sk.pose.hair
    plume = hf.taper((-1.0, -6.2), (-6.0 - sw, -8.0 - lift * .2), 1.6, 0.9) | \
        hf.taper((-6.0 - sw, -8.0 - lift * .2), (-9.8 - sw * 1.5, -4.0 - lift * .3), 0.9, 0.4)
    cv.seg(plume, 4, base=3, top=1, bottom=0, back=0)
    helm = hf.ell(-0.3, -0.8, 6.5, 6.0) | hf.poly([(-6.0, 0), (6.3, 0), (6.0, 5.6), (-5.6, 5.4)])
    slit = hf.poly([(1.4, -0.4), (6.6, -0.6), (6.6, 0.6), (1.4, 0.7)])
    holes = P._px(hf, 4.0, 2.8) | P._px(hf, 5.2, 2.8) | P._px(hf, 4.6, 3.9)
    ridge = hf.line((-1.0, -6.4), (6.2, -1.4))
    cv.seg(helm, 4, top=1, bottom=1, back=2, base=4,
           details=[(slit, 1), (holes, 2), (ridge, 5), (hf.line((-5.6, 3.6), (6.0, 3.6)), 3)])


def hat_leafcrown(sk, cv):
    hf = hat_frame(sk, -1.6)
    m = np.zeros((H, W), dtype=bool)
    det = np.zeros((H, W), dtype=bool)
    for k in range(7):
        t = k / 6
        x = -6.0 + 11.6 * t
        y = -2.4 - 1.2 * t - 1.4 * math.sin(math.pi * t)
        leaf = hf.ell(x, y - 1.2, 1.0, 1.9)
        m |= leaf
        det |= P._px(hf, x, y - 1.6)
    m |= hf.poly([(-6.4, -2.6), (6.0, -4.2), (6.0, -3.2), (-6.4, -1.6)]) & hf.ell(-0.4, -1.0, 6.6, 6.0)
    berry = hf.ell(-3.6, -3.8, 0.9, 0.9)
    cv.seg(m, 4, top=1, bottom=1, back=1, details=[(det, 5)])
    cv.seg(berry, 4, base=6, top=0, bottom=0, back=0)


# ---------------------------------------------------------------------------
# Tops
# ---------------------------------------------------------------------------

def _bell_sleeve(sk, front, r0=1.6, r1=2.4):
    sh, el, hd = ((sk.sh_f, sk.el_f, sk.hand_f) if front else (sk.sh_b, sk.el_b, sk.hand_b))
    end = (el[0] + (hd[0] - el[0]) * 0.75, el[1] + (hd[1] - el[1]) * 0.75)
    return R.capsule(W, H, sh, el, r0) | R.tapered(W, H, el, end, r0, r1)


def top_robe(sk, cv):
    F = tf_of(sk)
    cv.seg(_bell_sleeve(sk, False), 1, base=3)
    body = P.torso_mask(sk, grow=0.5, hem=-2.0, top=7.0)
    sk_l = F.poly([(-3.4, -1.0), (3.2, -1.0), (5.0, 8.6), (1.6, 9.2), (-1.6, 9.2), (-5.4 - sk.pose.cape * 2.4, 8.4)])
    sash = F.poly([(-3.6, -0.8), (3.6, -0.8), (3.6, 0.6), (-3.6, 0.6)])
    trim = F.line((1.2, -7.2), (2.6, 8.8))
    cv.seg(body | sk_l, 3, top=1, bottom=1, back=1,
           details=[(sash, 2), (trim, 5), (F.line((-1.2, 1.5), (-2.4, 8.6)), 3)])
    cv.seg(_bell_sleeve(sk, True), 5, details=[])


def top_vest(sk, cv):
    F = tf_of(sk)
    body = P.torso_mask(sk, grow=0.4, hem=-2.2, top=6.6)
    opening = F.poly([(1.4, -7.4), (3.8, -7.4), (3.8, 2.2), (2.2, 2.2)])
    shirt = F.poly([(1.2, -7.2), (3.6, -7.2), (3.6, 1.8), (2.0, 1.8)]) & body
    pocket = F.line((-2.2, -3.4), (0.0, -3.4))
    cv.seg(body, 3, top=1, bottom=1, back=1, details=[(pocket, 3), (shirt, 6), (opening & ~shirt & body, 2)])
    cv.put(P._px(F, -1.2, -5.0) | P._px(F, -1.2, -1.6), GREY[5], 3)


def top_poncho(sk, cv):
    F = tf_of(sk)
    sw = sk.pose.cape
    m = F.poly([(-1.8, -8.4), (1.6, -8.4), (4.6, -2.6), (5.6, 0.4), (3.4, 1.4), (0.0, 2.0), (-3.6, 1.6),
                (-6.0 - sw * 1.5, 0.6), (-4.6, -3.4)])
    fringe = np.zeros((H, W), dtype=bool)
    for k in range(-5, 6, 2):
        fringe |= P._px(F, k, 1.4 + 0.2 * abs(k))
    stripe = F.poly([(-5.0, -2.4), (5.0, -2.4), (5.4, -1.2), (-5.4, -1.2)])
    cv.seg(R.clean(m), 3, top=1, bottom=1, back=1, details=[(stripe, 2), (fringe, 3)])


def top_scale(sk, cv):
    F = tf_of(sk)
    cv.seg(P._sleeve(sk, False, 0.7, r=1.7), 1, base=3)
    body = P.torso_mask(sk, grow=0.6, hem=-3.0, top=7.0)
    body |= F.poly([(-3.4, -1.0), (3.4, -1.0), (3.8, 3.2), (-3.8, 3.2)])
    sc = np.zeros((H, W), dtype=bool)
    for row in range(-6, 4, 2):
        off = 0 if (row // 2) % 2 else 1
        for col in range(-4 + off, 5, 2):
            sc |= P._px(F, col, row)
    cv.seg(body, 3, top=1, bottom=1, back=1, details=[(sc, 3), (F.line((-3.6, -0.2), (3.8, -0.2)), 2)])
    sl = P._sleeve(sk, True, 0.7, r=1.7)
    cv.seg(sl, 5, details=[])


def top_wrap(sk, cv):
    F = tf_of(sk)
    sw = sk.pose.cape
    cv.seg(P._sleeve(sk, False, 1.4, r=1.6), 1, base=3)
    tails = F.taper((-2.8, 0.2), (-6.0 - sw * 3.5, 4.2 - sw * 2.5), 1.1, 0.7)
    cv.seg(tails, 3, base=3, top=0, bottom=1, back=0)
    body = P.torso_mask(sk, grow=0.4, hem=-2.4, top=7.0)
    wrap = F.line((-1.0, -7.2), (3.2, -1.4))
    sash = F.poly([(-3.6, -1.2), (3.6, -1.2), (3.6, 0.6), (-3.6, 0.6)])
    cv.seg(body, 3, top=1, bottom=1, back=1, details=[(wrap, 2), (sash, 5), (F.line((-3.6, 0.6), (3.6, 0.6)), 2)])
    cv.seg(P._sleeve(sk, True, 1.4, r=1.6), 5)


def top_furcoat(sk, cv):
    F = tf_of(sk)
    cv.seg(P._sleeve(sk, False, 1.85, r=1.7), 1, base=3)
    body = P.torso_mask(sk, grow=0.7, hem=-2.0, top=7.0)
    tail = F.poly([(-3.8, -1.0), (2.6, -1.0), (1.4, 5.6), (-5.0 - sk.pose.cape * 2, 5.0)])
    front = F.poly([(1.0, -1.0), (3.8, -1.0), (4.0, 4.4), (1.6, 4.0)])
    cv.seg(body | tail | front, 3, top=1, bottom=1, back=1,
           details=[(F.line((1.8, -6.0), (2.0, 4.0)), 2), (F.line((-4.0, 3.6), (1.6, 3.8)), 3)])
    collar = F.ell(-0.4, -7.6, 4.0, 2.0)
    fur = np.zeros((H, W), dtype=bool)
    for k in range(-4, 4):
        fur |= P._px(F, k + 0.3, -6.0 + (0.5 if k % 2 else 0))
    cv.seg(R.clean(collar | fur), 3, base=5, top=1, bottom=1, back=1,
           details=[(P._px(F, -2, -7.6) | P._px(F, 1, -8.0), 3)])
    sl = P._sleeve(sk, True, 1.85, r=1.7)
    hd = sk.hand_f
    cuff = sl & R.ellipse(W, H, hd[0], hd[1], 2.8, 2.8)
    cv.seg(sl, 5, details=[(cuff, 6)])


def top_ragged(sk, cv):
    F = tf_of(sk)
    cv.seg(P._sleeve(sk, False, 0.45, r=1.5), 1, base=3)
    body = P.torso_mask(sk, grow=0.3, hem=-1.6, top=6.9)
    hem = F.poly([(-3.4, -1.0), (3.2, -1.0), (3.2, 1.8), (2.0, 1.0), (1.0, 2.4), (-0.4, 1.0), (-1.6, 2.6),
                  (-2.8, 1.2), (-3.6, 2.0)])
    patch = F.poly([(-2.4, -5.0), (-0.6, -5.0), (-0.6, -3.4), (-2.4, -3.4)])
    tear = F.line((1.0, -3.0), (1.8, -2.0))
    cv.seg(body | hem, 3, top=1, bottom=1, back=1, details=[(patch, 5), (tear, 2),
                                                            (R.dilate(patch) & ~patch & body, 3)])
    cv.seg(P._sleeve(sk, True, 0.45, r=1.5), 5)


# ---------------------------------------------------------------------------
# Bottoms
# ---------------------------------------------------------------------------

def _shin_band(sk, front, t, r):
    kn, an = (sk.knee_f, sk.ank_f) if front else (sk.knee_b, sk.ank_b)
    p = (kn[0] + (an[0] - kn[0]) * t, kn[1] + (an[1] - kn[1]) * t)
    return R.ellipse(W, H, p[0], p[1], r, r)


def bottom_baggy(sk, cv):
    for front, slot in ((False, 0), (True, 2)):
        hp, kn, an, to = ((sk.hip_f, sk.knee_f, sk.ank_f, sk.toe_f) if front else
                          (sk.hip_b, sk.knee_b, sk.ank_b, sk.toe_b))
        stop = (kn[0] + (an[0] - kn[0]) * 0.6, kn[1] + (an[1] - kn[1]) * 0.6)
        leg = R.capsule(W, H, hp, kn, 2.2) | R.tapered(W, H, kn, stop, 2.1, 1.7)
        wrap = R.tapered(W, H, stop, an, 1.6, 1.35)
        sandal = R.capsule(W, H, an, to, 1.0)
        b = 3 if not front else 4
        cv.seg(sandal, slot, base=b - 2, top=0, bottom=0, back=0)
        cv.seg(wrap, slot, base=b - 1, top=0, bottom=0, back=0,
               details=[(_shin_band(sk, front, 0.75, 0.6), b - 2), (_shin_band(sk, front, 0.9, 0.6), b - 2)])
        cv.seg(leg, slot, base=b, details=[(R.line(W, H, hp, kn), b - 1)])
    cv.seg(P._hips(sk, 0.6), 3, details=[(P.torso_frame(sk).line((-3.5, -1.6), (3.4, -1.6)), 2)])


def bottom_greaves(sk, cv):
    for front, slot in ((False, 0), (True, 2)):
        kn = sk.knee_f if front else sk.knee_b
        leg = P.leg_mask(sk, front, r_th=1.9, r_sh=1.45, foot=False)
        b, _ = P._boot(sk, front, 0.15, r=1.85)
        base = 3 if not front else 4
        cv.seg(leg, slot, base=base - 1)
        cv.seg(b, slot, base=base, top=1, details=[(_shin_band(sk, front, 0.15, 0.7), 6)])
        cv.seg(R.ellipse(W, H, kn[0] + 0.4, kn[1], 1.9, 1.7), slot, base=base + 1, top=1, bottom=1)
    cv.seg(P._hips(sk, 0.5), 3, details=[(P.torso_frame(sk).line((-3.4, 0.4), (3.3, 0.4)), 2)])


def bottom_longskirt(sk, cv):
    F = tf_of(sk)
    for front, slot in ((False, 0), (True, 2)):
        kn, an, to = (sk.knee_f, sk.ank_f, sk.toe_f) if front else (sk.knee_b, sk.ank_b, sk.toe_b)
        shoe = R.capsule(W, H, an, to, 1.2) | R.capsule(W, H, an, (an[0] + (kn[0] - an[0]) * .2, an[1] + (kn[1] - an[1]) * .2), 1.3)
        cv.seg(shoe, slot, base=2 if not front else 3)
    sw = sk.pose.cape
    lx = (sk.ank_f[0] + sk.ank_b[0]) * 0.5
    sk_m = F.poly([(-3.1, -2.4), (2.9, -2.4), (4.6, 7.6), (2.6, 8.4), (-0.5, 8.6), (-3.6, 8.4), (-5.6 - sw * 3.0, 7.4)])
    folds = F.line((0.5, 0.0), (1.6, 8.0)) | F.line((-2.0, 0.0), (-3.0, 8.0))
    cv.seg(sk_m, 3, top=1, bottom=1, back=1,
           details=[(folds, 3), (F.line((-3.3, -1.6), (3.0, -1.6)), 2), (F.line((-5.0, 7.4), (4.2, 7.4)), 5)])


def bottom_leggings(sk, cv):
    for front, slot in ((False, 0), (True, 2)):
        leg = P.leg_mask(sk, front, r_th=1.75, r_sh=1.45, foot=False)
        an, to = (sk.ank_f, sk.toe_f) if front else (sk.ank_b, sk.toe_b)
        shoe = R.capsule(W, H, an, to, 1.25)
        cv.seg(leg, slot, base=2 if not front else 3)
        cv.seg(shoe, slot, base=3 if not front else 4, top=1, details=[(R.line(W, H, an, to), 5 if front else 4)])
    cv.seg(P._hips(sk, 0.3), 3, base=3, details=[(P.torso_frame(sk).line((-3.3, -1.8), (3.2, -1.8)), 5)])


def bottom_harem(sk, cv):
    F = tf_of(sk)
    for front, slot in ((False, 0), (True, 2)):
        hp, kn, an, to = ((sk.hip_f, sk.knee_f, sk.ank_f, sk.toe_f) if front else
                          (sk.hip_b, sk.knee_b, sk.ank_b, sk.toe_b))
        mid = (kn[0] + (an[0] - kn[0]) * 0.45, kn[1] + (an[1] - kn[1]) * 0.45)
        leg = R.capsule(W, H, hp, kn, 2.1) | R.tapered(W, H, kn, mid, 2.3, 2.4) | R.tapered(W, H, mid, an, 2.4, 1.25)
        shoe = R.capsule(W, H, an, to, 1.15)
        b = 3 if not front else 4
        cv.seg(shoe, slot, base=b - 2)
        cv.seg(leg, slot, base=b, details=[(R.line(W, H, kn, an), b - 1), (_shin_band(sk, front, 0.98, 1.2), b - 2)])
    sw = sk.pose.cape
    sash = F.poly([(-3.4, -2.2), (3.2, -2.2), (3.2, 0.0), (-3.4, 0.0)])
    tail = F.taper((-3.0, -0.6), (-5.6 - sw * 3, 3.6 - sw * 2), 1.0, 0.6)
    cv.seg(tail, 3, base=5, top=0, bottom=1, back=0)
    cv.seg(P._hips(sk, 0.5) | sash, 3, details=[(sash, 5)])


# ---------------------------------------------------------------------------
# Capes
# ---------------------------------------------------------------------------

def cape_scarf(sk, cv):
    F = tf_of(sk)
    p = sk.pose
    flow, lift = p.cape, p.cape_lift
    root = F.p(-1.6, -7.6)
    m = np.zeros((H, W), dtype=bool)
    for k, (ln, r0) in enumerate(((12.0, 1.3), (9.0, 1.1))):
        ang = -10 - 78 * flow + k * 8
        prev = root
        segs = 5
        for i in range(1, segs + 1):
            t = i / segs
            a = ang + 25 * math.sin(t * 3.0 + k) * (0.3 + flow * 0.7) - 12 * lift * t
            d = R.angdir(a)
            nxt = (prev[0] + d[0] * ln / segs, prev[1] + d[1] * ln / segs - lift * 1.2 * t)
            m |= R.tapered(W, H, prev, nxt, r0 * (1 - 0.2 * (t - 1 / segs)), r0 * (1 - 0.2 * t))
            prev = nxt
    wrap = F.ell(-0.6, -7.6, 3.4, 1.6)
    stripes = np.zeros((H, W), dtype=bool)
    for k in range(4):
        stripes |= R.ellipse(W, H, *F.p(-3.5 - k * 2.4 * (0.4 + flow), -6.4 + k * 1.6 * (1 - flow)), 0.8, 0.8)
    cv.seg(R.clean(m | wrap), -1, top=1, bottom=1, back=1, details=[(stripes & m, 3)])


def cape_feather(sk, cv):
    m, F = P._cape_poly(sk, 12.5, 3.5, True)
    m |= F.ell(-1.0, -7.0, 3.8, 2.0)
    m = R.clean(m)
    det = np.zeros((H, W), dtype=bool)
    X, Y = R.grid(W, H)
    # feather rows: dark chevrons every 3 px down the cape
    ys = np.argwhere(m)
    if len(ys):
        y0 = ys[:, 0].min()
        for (yy, xx) in ys:
            if (yy - y0) % 3 == 2 and (xx + (yy - y0) // 3) % 2 == 0:
                det[yy, xx] = True
    cv.seg(m, -1, top=1, bottom=1, back=2, base=4, details=[(det, 3)])


def cape_royal(sk, cv):
    m, F = P._cape_poly(sk, 16.0, 6.0, False)
    m |= F.ell(-1.0, -7.0, 4.4, 2.4)
    m = R.clean(m)
    hem = m & ~R.shift(m, 0, -2) & ~R.shift(m, 0, -1) | (m & ~R.shift(m, 0, -2))
    hem = m & ~R.erode(R.erode(m))
    collar = F.ell(-1.0, -7.2, 4.4, 2.2) & m
    spots = np.zeros((H, W), dtype=bool)
    for (yy, xx) in np.argwhere(hem | collar):
        if (xx * 3 + yy * 5) % 7 == 0:
            spots[yy, xx] = True
    cv.seg(m, -1, top=1, bottom=1, back=2, base=3, details=[((hem | collar), 6), (spots, 2)])


# ---------------------------------------------------------------------------
# Weapons (own colours)
# ---------------------------------------------------------------------------

def _P(sk):
    d, n = P._wframe(sk)
    h = sk.hand_f
    return lambda a, b=0.0: (h[0] + d[0] * a + n[0] * b, h[1] + d[1] * a + n[1] * b)


CLOTH_RED = {1: INK, 2: EMBER_D, 3: RUST, 4: RED, 5: ORANGE, 6: CREAM}


def weapon_spear(sk, cv):
    Pp = _P(sk)
    shaft = R.capsule(W, H, Pp(-8.0), Pp(9.0), 0.7)
    cv.seg(shaft, 6, ramp=WOOD_RAMP, top=0, bottom=0, back=0)
    tip = R.polygon(W, H, [Pp(8.6, -1.4), Pp(10.6, -1.5), Pp(13.8, 0), Pp(10.6, 1.5), Pp(8.6, 1.4)])
    cv.seg(tip, 6, ramp=STEEL_RAMP, top=1, bottom=1, back=0, details=[(R.line(W, H, Pp(9.2), Pp(12.8)), 6)])
    tas = R.tapered(W, H, Pp(8.2, 0.6), Pp(6.6, 2.6), 0.9, 0.5)
    cv.seg(tas, 6, ramp=CLOTH_RED, top=0, bottom=0, back=0)


def weapon_dagger(sk, cv):
    P._blade(sk, cv, 6.0, 0.95, 1.4, pommel=False)


def weapon_axe(sk, cv):
    Pp = _P(sk)
    cv.seg(R.capsule(W, H, Pp(-3.0), Pp(10.6), 0.8), 6, ramp=WOOD_RAMP, top=0, bottom=0, back=0)
    head = R.polygon(W, H, [Pp(7.8, 0.4), Pp(5.4, 4.2), Pp(6.0, 6.4), Pp(8.0, 5.0), Pp(10.6, 6.6), Pp(12.6, 5.8),
                            Pp(11.4, 2.8), Pp(10.6, 0.4)])
    spike = R.polygon(W, H, [Pp(8.0, -0.4), Pp(8.8, -3.0), Pp(9.6, -0.4)])
    cv.seg(head | spike, 6, ramp=STEEL_RAMP, top=1, bottom=1, back=1,
           details=[(R.line(W, H, Pp(6.0, 5.6), Pp(7.6, 4.6)), 6), (R.line(W, H, Pp(10.8, 5.8), Pp(12.0, 5.4)), 6)])
    cv.seg(R.capsule(W, H, Pp(7.4), Pp(10.2), 0.9), 6, ramp=LEATHER_RAMP, top=0, bottom=0, back=0)


def weapon_staff(sk, cv):
    _Pp = _P(sk)
    Pp = lambda a, b=0.0: _Pp(a - 1.5, b)
    cv.seg(R.capsule(W, H, Pp(-5.5), Pp(11.0), 0.75), 6, ramp=WOOD_RAMP, top=0, bottom=0, back=0,
           details=[(R.line(W, H, Pp(1.5, -0.4), Pp(2.5, 0.4)), 2)])
    prongs = R.capsule(W, H, Pp(10.5, -1.8), Pp(13.8, -1.6), 0.5) | R.capsule(W, H, Pp(10.5, 1.8), Pp(13.8, 1.6), 0.5)
    cv.seg(prongs, 6, ramp=GOLD_RAMP, top=0, bottom=0, back=0, outline=True)
    orb = R.ellipse(W, H, *Pp(13.0), 1.8, 1.8)
    cv.seg(orb, 6, ramp=CRYSTAL_RAMP, top=1, bottom=1, back=1)
    cv.put(R.ellipse(W, H, *Pp(13.4, -0.6), 0.6, 0.6), WHITE, 6)


def weapon_scythe(sk, cv):
    Pp = _P(sk)
    cv.seg(R.capsule(W, H, Pp(-5.0), Pp(11.6), 0.7), 6, ramp=WOOD_RAMP, top=0, bottom=0, back=0)
    blade = R.polygon(W, H, [Pp(10.4, 0.6), Pp(12.4, -0.6), Pp(12.6, -3.6), Pp(11.4, -7.0), Pp(9.0, -9.6),
                             Pp(10.0, -6.4), Pp(10.4, -3.0), Pp(9.6, -0.6)])
    cv.seg(blade, 6, ramp=STEEL_RAMP, top=1, bottom=1, back=1,
           details=[(R.line(W, H, Pp(11.8, -1.0), Pp(10.6, -7.2)), 6)])
    cv.seg(R.ellipse(W, H, *Pp(11.0), 1.0, 1.0), 6, ramp=GOLD_RAMP, top=0, bottom=0, back=0)


# ---------------------------------------------------------------------------
# Registration + metadata
# ---------------------------------------------------------------------------

def _w(fn):
    return lambda sk, cv, v: fn(sk, cv)


def register(V):
    V["hair"] += [("Mohawk", _w(hair_mohawk)), ("Twin Buns", _w(hair_buns)), ("Braid", _w(hair_braid)),
                  ("Curls", _w(hair_afro)), ("Swept", _w(hair_swept)), ("Wild Mane", _w(hair_mane))]
    V["hair_back"] += [("Braid (back)", _w(hair_back_braid), 7), ("Wild Mane (back)", _w(hair_back_mane), 10)]
    V["face"] += [(n, (lambda k: lambda sk, cv, v: draw_face_x(sk, cv, k))(k)) for n, k in
                  (("Sleepy", 4), ("Fanged", 5), ("Cheery", 6), ("Eyepatch", 7), ("Freckled", 8))]
    V["headgear"] += [("Traveller's Hood", _w(hat_hood)), ("Headband", _w(hat_headband)),
                      ("Silver Circlet", _w(hat_circlet)), ("Toadstool Cap", _w(hat_mushroom)),
                      ("Delver Goggles", _w(hat_goggles)), ("Great Helm", _w(hat_greathelm)),
                      ("Leaf Crown", _w(hat_leafcrown))]
    V["top"] += [("Mystic Robe", _w(top_robe)), ("Vest", _w(top_vest)), ("Poncho", _w(top_poncho)),
                 ("Scale Mail", _w(top_scale)), ("Wrap Tunic", _w(top_wrap)), ("Fur-Collar Coat", _w(top_furcoat)),
                 ("Ragged Shirt", _w(top_ragged))]
    V["bottom"] += [("Wrapped Trousers", _w(bottom_baggy)), ("Greaves", _w(bottom_greaves)),
                    ("Long Skirt", _w(bottom_longskirt)), ("Leggings", _w(bottom_leggings)),
                    ("Sash Pants", _w(bottom_harem))]
    V["cape"] += [("Long Scarf", _w(cape_scarf)), ("Feather Cape", _w(cape_feather)),
                  ("Royal Mantle", _w(cape_royal))]
    V["weapon"] += [("Spear", _w(weapon_spear)), ("Dagger", _w(weapon_dagger)), ("Hatchet", _w(weapon_axe)),
                    ("Crystal Staff", _w(weapon_staff)), ("Scythe", _w(weapon_scythe))]


RARITY = {
    "headgear": ["common", "uncommon", "rare", "common", "common", "rare", "uncommon", "uncommon", "epic", "rare"],
    "top": ["common", "uncommon", "rare", "rare", "common", "common", "uncommon", "uncommon", "epic", "common"],
    "bottom": ["common", "common", "uncommon", "common", "rare", "uncommon", "common", "uncommon"],
    "cape": ["common", "uncommon", "uncommon", "rare", "epic"],
    "weapon": ["common", "rare", "uncommon", "uncommon", "common", "uncommon", "rare", "epic"],
}
WEAPON_INFO = [  # class, suggested reach px (from body centre), feel
    ("short_blade", 26, "fast"), ("long_blade", 32, "balanced"), ("hammer", 30, "slow, heavy"),
    ("spear", 38, "long poke"), ("dagger", 20, "very fast"), ("axe", 28, "heavy"),
    ("staff", 30, "magic focus"), ("scythe", 34, "wide arc"),
]
