"""Faces split into eyes (`face`), `mouth` and `brows`, plus body variants (ears, horns,
antennae, tails). Round 3.

At 48x48 a face is a handful of pixels on the head frame (eyes at local x 2.1 / 4.4, y 0..1;
mouth around (3.3, 3.3); brows at y -0.8), so variants differ by a pixel or two - which is
exactly what reads at 1x. Every eye style answers the pose's expression (`normal`, `hurt`,
`dead`, `happy`, `calm`).

Dye channels: eyes are untinted, their iris pixels are SECONDARY (eye colour); mouths are
untinted, facial hair is SECONDARY (defaults to the hair colour in game); brows are hair-tinted.
Body: skin is primary (skin tone), horns / antennae / spots are SECONDARY.

The first 8 eyes and mouths reproduce the old combined faces 1-8 (old saves map face N to eyes N
+ mouth N, and face 2 also gets brows 1).
"""
from __future__ import annotations

import math

import numpy as np

import raster as R
import parts as P
from palette import GREY, INK, WHITE, hx

W = H = P.W
EYE = P.EYE
EYE_HI = WHITE
BLUSH = P.BLUSH
MOUTH = P.MOUTH
IRIS = (170, 170, 170, 255)      # greyscale iris, tinted by the secondary dye
IRIS_D = (120, 120, 120, 255)
HAIRG = (150, 150, 150, 255)     # facial hair base value (secondary channel)
EX = (2.1, 4.4)


def _px(hf, x, y):
    return P._px(hf, x, y)


def _pxs(hf, pts):
    m = R.empty(W, H)
    for x, y in pts:
        m |= _px(hf, x, y)
    return m


# ---------------------------------------------------------------------------
# Eyes (layer `face`)
# ---------------------------------------------------------------------------

def _expr_eyes(cv, hf, expr):
    """Shared eyes for the non-neutral expressions. Returns True if drawn."""
    if expr == "hurt":
        for x in EX:
            cv.put(_px(hf, x - 0.5, 0.2) | _px(hf, x + 0.5, 0.9) | _px(hf, x - 0.5, 1.6), EYE, 4)
        return True
    if expr == "dead":
        for x in EX:
            cv.put(_px(hf, x - 0.5, 0.0) | _px(hf, x + 0.5, 1.0) | _px(hf, x + 0.5, 0.0)
                   | _px(hf, x - 0.5, 1.0), EYE, 4)
        return True
    if expr == "happy":
        for x in EX:
            cv.put(_px(hf, x - 0.9, 1.0) | _px(hf, x, 0.1) | _px(hf, x + 0.9, 1.0), EYE, 4)
        return True
    if expr == "calm":
        for x in EX:
            cv.put(_px(hf, x - 0.4, 1.0) | _px(hf, x + 0.6, 1.0), EYE, 4)
        return True
    return False


def eyes(v):
    def draw(sk, cv, _v):
        hf = P.head_frame(sk)
        expr = sk.pose.face
        if v == 7 and expr != "normal":
            # the eyepatch stays on whatever the expression
            _expr_eyes(cv, hf, expr)
            _patch(cv, hf)
            return
        if expr != "normal" and _expr_eyes(cv, hf, expr):
            if v == 8:
                _freckles(cv, hf)
            return
        _EYES[v](cv, hf)
    return draw


def _patch(cv, hf):
    patch = _pxs(hf, [(3.6, -0.2), (4.4, -0.2), (5.0, -0.2), (3.6, 0.8), (4.4, 0.8), (5.0, 0.8),
                      (4.4, 1.8)])
    cv.put(hf.line((3.4, -0.8), (-2.0, -3.6)), hx("5a3a2a"), 4)
    cv.put(patch, hx("1e1626"), 4)


def _freckles(cv, hf):
    cv.put(_pxs(hf, [(3.0, 2.3), (4.9, 2.4), (3.9, 2.9)]), hx("b0645a"), 4)


def _e_round(cv, hf):
    for x in EX:
        cv.put(_px(hf, x, 0.1) | _px(hf, x, 1.1), EYE, 4)
    cv.put(_px(hf, EX[1], 0.1), EYE_HI, 4)


def _e_narrow(cv, hf):
    for x in EX:
        cv.put(_px(hf, x, 1.0) | _px(hf, x + 0.9, 1.0), EYE, 4)


def _e_gem(cv, hf):
    for x in EX:
        cv.put(_px(hf, x, -0.4), EYE_HI, 4)
        cv.put(_px(hf, x, 0.6) | _px(hf, x, 1.6), IRIS, 4, ch=P.SECONDARY)


def _e_sleepy(cv, hf):
    for x in EX:
        cv.put(_px(hf, x - 0.4, 1.0) | _px(hf, x + 0.6, 1.0), EYE, 4)


def _e_plain(cv, hf):
    for x in EX:
        cv.put(_px(hf, x, 0.1) | _px(hf, x, 1.1), EYE, 4)


def _e_cheery(cv, hf):
    for x in EX:
        cv.put(_px(hf, x - 0.9, 1.0) | _px(hf, x, 0.1) | _px(hf, x + 0.9, 1.0), EYE, 4)


def _e_patch(cv, hf):
    cv.put(_px(hf, EX[0], 0.1) | _px(hf, EX[0], 1.1), EYE, 4)
    _patch(cv, hf)


def _e_wide(cv, hf):
    for x in EX:
        cv.put(_px(hf, x, -0.4) | _px(hf, x, 0.6) | _px(hf, x, 1.6), EYE, 4)
        cv.put(_px(hf, x, -0.4), WHITE, 4)
    _freckles(cv, hf)


# -- round 3 --

def _e_lidded(cv, hf):
    for x in EX:
        cv.put(_px(hf, x - 0.5, -0.1) | _px(hf, x + 0.5, -0.1), EYE, 4)
        cv.put(_px(hf, x, 0.9), IRIS, 4, ch=P.SECONDARY)


def _e_starry(cv, hf):
    for x in EX:
        cv.put(_px(hf, x, 0.1), EYE, 4)
        cv.put(_px(hf, x, 1.1), IRIS, 4, ch=P.SECONDARY)
    cv.put(_px(hf, EX[1] + 0.9, -0.6), EYE_HI, 4)


def _e_slit(cv, hf):
    for x in EX:
        cv.put(_px(hf, x - 0.5, 0.1) | _px(hf, x - 0.5, 1.1), IRIS, 4, ch=P.SECONDARY)
        cv.put(_px(hf, x + 0.5, 0.1) | _px(hf, x + 0.5, 1.1), EYE, 4)


def _e_big(cv, hf):
    for x in EX:
        cv.put(_px(hf, x - 0.5, 0.1) | _px(hf, x + 0.5, 0.1), EYE, 4)
        cv.put(_px(hf, x - 0.5, 1.1), IRIS, 4, ch=P.SECONDARY)
        cv.put(_px(hf, x + 0.5, 1.1), IRIS_D, 4, ch=P.SECONDARY)
    cv.put(_px(hf, EX[1] - 0.5, 0.1), EYE_HI, 4)


def _e_glow(cv, hf):
    # eyes that stay lit in the dark (the iris glows in its own dye)
    for x in EX:
        cv.put(_px(hf, x, 0.1) | _px(hf, x, 1.1), (235, 235, 235, 255), 4, ch=P.SECONDARY,
               glow=True)


def _e_lashes(cv, hf):
    _e_round(cv, hf)
    cv.put(_px(hf, EX[1] + 1.0, -0.6) | _px(hf, EX[0] + 1.0, -0.6), EYE, 4)


def _e_tired(cv, hf):
    for x in EX:
        cv.put(_px(hf, x, 0.6), EYE, 4)
        cv.put(_px(hf, x, 1.6), (140, 110, 130, 255), 4)


def _e_button(cv, hf):
    for x in EX:
        cv.put(_px(hf, x, 0.6), EYE, 4)


def _e_hetero(cv, hf):
    cv.put(_px(hf, EX[0], 0.1), EYE, 4)
    cv.put(_px(hf, EX[0], 1.1), IRIS, 4, ch=P.SECONDARY)
    cv.put(_px(hf, EX[1], 0.1), EYE, 4)
    cv.put(_px(hf, EX[1], 1.1), IRIS, 4, ch=P.TRIM)


def _e_scar(cv, hf):
    _e_plain(cv, hf)
    cv.put(_px(hf, EX[1] - 0.8, -1.0) | _px(hf, EX[1] + 0.9, 2.4), hx("b06a6a"), 4)


def _e_moth(cv, hf):
    # large dark compound eyes (non-human)
    for x in EX:
        m = _pxs(hf, [(x - 0.5, -0.4), (x + 0.5, -0.4), (x - 0.5, 0.6), (x + 0.5, 0.6),
                      (x - 0.5, 1.6), (x + 0.5, 1.6)])
        cv.put(m, IRIS_D, 4, ch=P.SECONDARY)
        cv.put(_px(hf, x + 0.5, -0.4), EYE_HI, 4)


def _e_squint(cv, hf):
    for x in EX:
        cv.put(_px(hf, x - 0.5, 0.6) | _px(hf, x + 0.5, 1.0), EYE, 4)


def _e_sparkle(cv, hf):
    for x in EX:
        cv.put(_px(hf, x, 0.1) | _px(hf, x, 1.1), EYE, 4)
        cv.put(_px(hf, x, 0.1), EYE_HI, 4)
    cv.put(_px(hf, EX[0] - 1.0, 2.0) | _px(hf, EX[1] + 1.2, 2.0), BLUSH, 4)


_EYES = {
    1: _e_round, 2: _e_narrow, 3: _e_gem, 4: _e_sleepy, 5: _e_plain, 6: _e_cheery, 7: _e_patch,
    8: _e_wide, 9: _e_lidded, 10: _e_starry, 11: _e_slit, 12: _e_big, 13: _e_glow,
    14: _e_lashes, 15: _e_tired, 16: _e_button, 17: _e_hetero, 18: _e_scar, 19: _e_moth,
    20: _e_squint, 21: _e_sparkle,
}
EYE_NAMES = ["Bright", "Determined", "Gem-eyed", "Sleepy", "Plain", "Cheery", "Eyepatch",
             "Freckled", "Lidded", "Starry", "Slit-eyed", "Big-eyed", "Glow-eyed", "Lashes",
             "Tired", "Button", "Odd-eyed", "Scarred", "Moth-eyed", "Squinting", "Sparkly"]


# ---------------------------------------------------------------------------
# Mouths (layer `mouth`; facial hair = SECONDARY channel)
# ---------------------------------------------------------------------------

def mouth(v):
    def draw(sk, cv, _v):
        hf = P.head_frame(sk)
        expr = sk.pose.face
        _BEARDS.get(v, lambda cv, hf: None)(cv, hf)
        if expr == "hurt":
            cv.put(_px(hf, 3.0, 3.2) | _px(hf, 3.9, 3.2), MOUTH, 4)
            return
        if expr == "dead":
            return
        if expr == "happy":
            cv.put(_px(hf, 3.1, 3.0) | _px(hf, 4.0, 3.0), MOUTH, 4)
            cv.put(_px(hf, 3.6, 3.7), hx("c85a6a"), 4)
            if v == 12:
                cv.put(_px(hf, 4.6, 3.4), WHITE, 4)
            return
        _MOUTHS.get(v, _m_dot)(cv, hf)
    return draw


def _m_dot(cv, hf):
    cv.put(_px(hf, 3.3, 3.3), MOUTH, 4)


def _m1(cv, hf):
    _m_dot(cv, hf)
    cv.put(_px(hf, 4.5, 2.3), BLUSH, 4)


def _m2(cv, hf):
    cv.put(_px(hf, 3.2, 3.3) | _px(hf, 4.1, 3.3), MOUTH, 4)


def _m3(cv, hf):
    cv.put(_px(hf, 3.5, 3.4), MOUTH, 4)


def _m4(cv, hf):
    cv.put(_px(hf, 3.4, 3.3), MOUTH, 4)


def _m_soft(cv, hf):
    # Soft: a wider, lighter pair of lips (it read the same as Small as one dark pixel).
    cv.put(_px(hf, 3.0, 3.4) | _px(hf, 3.9, 3.4), hx("b8606c"), 4)
    cv.put(_px(hf, 3.5, 3.9), hx("d88a90"), 4)


def _m5(cv, hf):
    cv.put(_px(hf, 2.9, 3.2) | _px(hf, 3.9, 3.2) | _px(hf, 4.8, 2.8), MOUTH, 4)
    cv.put(_px(hf, 3.9, 4.0), WHITE, 4)


def _m6(cv, hf):
    cv.put(_px(hf, 3.1, 3.2) | _px(hf, 4.0, 3.2), MOUTH, 4)
    cv.put(_px(hf, 3.6, 3.9), hx("c85a6a"), 4)
    cv.put(_px(hf, 5.0, 2.2), BLUSH, 4)


def _m7(cv, hf):
    # Wry: a crooked line, down at the corner (it read the same as Firm).
    cv.put(_px(hf, 2.8, 3.1) | _px(hf, 3.7, 3.4) | _px(hf, 4.6, 3.9), MOUTH, 4)


def _m8(cv, hf):
    cv.put(_px(hf, 3.4, 3.6), MOUTH, 4)


def _m_smirk(cv, hf):
    cv.put(_px(hf, 3.0, 3.4) | _px(hf, 3.9, 3.4) | _px(hf, 4.7, 2.8), MOUTH, 4)


def _m_grin(cv, hf):
    cv.put(_px(hf, 2.9, 3.0) | _px(hf, 4.7, 3.0), MOUTH, 4)
    cv.put(_px(hf, 3.8, 3.4), WHITE, 4)


def _m_o(cv, hf):
    cv.put(_px(hf, 3.6, 3.2) | _px(hf, 3.6, 4.0), MOUTH, 4)


def _m_tusks(cv, hf):
    cv.put(_px(hf, 3.3, 3.4) | _px(hf, 4.2, 3.4), MOUTH, 4)
    cv.put(_px(hf, 4.6, 2.6), WHITE, 4)


def _m_pout(cv, hf):
    cv.put(_px(hf, 3.6, 3.6), hx("a0485a"), 4)


_MOUTHS = {1: _m1, 2: _m2, 3: _m3, 4: _m_soft, 5: _m5, 6: _m6, 7: _m7, 8: _m8, 9: _m_smirk,
           10: _m_grin, 11: _m_o, 12: _m_tusks, 13: _m_pout, 14: _m4, 15: _m_dot, 16: _m4,
           17: _m_dot, 18: _m_dot, 19: _m4}


def _beard(cv, hf, poly, det=()):
    m = R.clean(hf.poly(poly))
    with cv.channel(P.SECONDARY, pattern=False):
        cv.seg(m, 4, top=0, bottom=1, back=1, base=4, details=list(det))
    return m


def _b_stubble(cv, hf):
    m = _pxs(hf, [(1.2, 3.6), (2.2, 4.2), (4.2, 4.4), (1.8, 2.6), (5.0, 3.8), (3.2, 4.6)])
    cv.put(m, (110, 110, 110, 255), 4, ch=P.SECONDARY)


def _b_short(cv, hf):
    _beard(cv, hf, [(0.4, 1.6), (2.0, 2.6), (5.4, 2.8), (5.6, 4.4), (3.6, 5.8), (1.0, 5.2), (-0.4, 3.0)])


def _b_long(cv, hf):
    _beard(cv, hf, [(0.4, 1.6), (2.0, 2.6), (5.4, 2.8), (5.4, 5.0), (3.6, 9.0), (1.6, 8.2),
                    (0.0, 5.0), (-0.6, 3.0)],
           det=[(hf.line((2.4, 5.0), (3.0, 8.0)), 3)])


def _b_moustache(cv, hf):
    m = hf.poly([(2.2, 2.4), (5.4, 2.4), (6.0, 3.4), (4.4, 3.0), (2.4, 3.2)])
    with cv.channel(P.SECONDARY, pattern=False):
        cv.seg(R.clean(m), 4, top=0, bottom=0, back=0, base=4, outline=False)
        cv.put(_px(hf, 2.2, 2.4) | _px(hf, 5.8, 3.4), GREY[2], 4)


def _b_braided(cv, hf):
    _beard(cv, hf, [(0.6, 1.8), (2.0, 2.6), (5.4, 2.8), (5.2, 4.6), (3.6, 5.6), (1.2, 4.8)])
    braid = hf.taper((3.4, 5.0), (3.0, 9.0), 1.0, 0.6)
    with cv.channel(P.SECONDARY, pattern=False):
        cv.seg(braid, 4, top=0, bottom=1, back=0, base=4)
    cv.put(_px(hf, 3.0, 8.2), GREY[5], 4, ch=P.TRIM)


def _b_goatee(cv, hf):
    m = hf.poly([(3.0, 3.8), (4.6, 3.8), (4.4, 5.8), (3.4, 5.8)])
    with cv.channel(P.SECONDARY, pattern=False):
        cv.seg(R.clean(m), 4, top=0, bottom=1, back=0, base=4)


def _b_mutton(cv, hf):
    m = hf.poly([(-0.2, 0.6), (1.4, 0.8), (2.0, 3.6), (3.0, 4.4), (1.2, 4.8), (-0.6, 2.6)])
    with cv.channel(P.SECONDARY, pattern=False):
        cv.seg(R.clean(m), 4, top=0, bottom=1, back=1, base=4)


_BEARDS = {14: _b_stubble, 15: _b_short, 16: _b_long, 17: _b_moustache, 18: _b_braided,
           19: _b_goatee, 20: _b_mutton}
_MOUTHS[20] = _m4

MOUTH_NAMES = ["Smile", "Firm", "Small", "Soft", "Fanged Grin", "Cheery", "Wry", "Tiny",
               "Smirk", "Broad Grin", "Surprised", "Tusked", "Pout", "Stubble", "Short Beard",
               "Long Beard", "Moustache", "Braided Beard", "Goatee", "Side-whiskers"]


# ---------------------------------------------------------------------------
# Brows (layer `brows`, hair-tinted)
# ---------------------------------------------------------------------------

def brows(v):
    def draw(sk, cv, _v):
        hf = P.head_frame(sk)
        expr = sk.pose.face
        col = (90, 90, 90, 255)
        if expr == "dead":
            return
        lift = -0.5 if expr in ("happy", "hurt") else 0.0
        pts = _BROWS[v](lift)
        cv.put(_pxs(hf, pts), col, 4)
    return draw


def _brow_pair(dx0, dy0, dx1, dy1):
    def f(lift):
        out = []
        for x in EX:
            out += [(x + dx0, dy0 + lift), (x + dx1, dy1 + lift)]
        return out
    return f


_BROWS = {
    1: _brow_pair(-0.4, -0.6, 0.6, -0.1),          # stern (old face 2)
    2: _brow_pair(-0.5, -0.8, 0.5, -1.1),          # soft arch
    3: lambda l: [(x + d, -1.0 + l) for x in EX for d in (-0.5, 0.5, 1.3)],   # thick
    4: lambda l: [(x, -1.1 + l) for x in EX],      # thin
    5: _brow_pair(-0.5, -1.4, 0.5, -1.6),          # raised
    6: _brow_pair(-0.5, -1.2, 0.5, -0.5),          # furrowed
    7: lambda l: [(x + d, -1.0 + l + (0.5 if d > 0 else 0)) for x in EX for d in (-0.6, 0.4, 1.2)],
    8: _brow_pair(-0.5, -0.4, 0.6, -1.2),          # slanted up
    9: lambda l: [(EX[0] - 0.4, -0.9 + l), (EX[0] + 0.6, -0.9 + l), (EX[1] + 0.6, -1.0 + l)],  # split
    10: lambda l: [(x + 0.7, -1.9 + l) for x in EX],   # dots: set high and wide (thin is level)
}
BROW_NAMES = ["Stern", "Soft Arch", "Thick", "Thin", "Raised", "Furrowed", "Bushy", "Slanted",
              "Split Brow", "Dot Brows"]


# ---------------------------------------------------------------------------
# Body variants (skin primary; horns / antennae / spots SECONDARY)
# ---------------------------------------------------------------------------

def _hf(sk):
    return P.head_frame(sk)


def body_ears(sk, cv, v):
    P.draw_body(sk, cv, 1)
    hf = _hf(sk)
    ear = hf.poly([(-1.4, -0.2), (-0.6, -0.4), (-2.8, -4.4)])
    cv.seg(R.clean(ear | hf.ell(-0.9, 0.4, 0.9, 1.1)), 4, top=1, bottom=1, back=1, base=4)


def body_longears(sk, cv, v):
    P.draw_body(sk, cv, 1)
    hf = _hf(sk)
    sw, lift = sk.pose.hair
    ear = hf.taper((-1.0, 0.2), (-4.8 - sw * 0.6, 3.6 - lift * 0.6), 1.1, 0.7)
    cv.seg(ear, 4, top=1, bottom=1, back=1, base=4)


def body_horns(sk, cv, v):
    P.draw_body(sk, cv, 1)
    hf = _hf(sk)
    h1 = hf.taper((-0.2, -4.2), (-2.4, -7.6), 1.1, 0.4)
    h2 = hf.taper((2.6, -4.0), (1.6, -7.2), 1.0, 0.4)
    with cv.channel(P.SECONDARY, pattern=False):
        cv.seg(h1, 4, top=1, bottom=1, back=1, base=3)
        cv.seg(h2, 4, top=1, bottom=1, back=1, base=5)


def body_curlhorns(sk, cv, v):
    P.draw_body(sk, cv, 1)
    hf = _hf(sk)
    h = hf.taper((-1.0, -3.8), (-4.4, -5.6), 1.4, 1.0) | hf.taper((-4.4, -5.6), (-5.4, -2.6), 1.0, 0.4)
    with cv.channel(P.SECONDARY, pattern=False):
        cv.seg(R.clean(h), 4, top=1, bottom=1, back=1, base=4,
               details=[(hf.line((-2.6, -5.6), (-2.2, -4.2)), 3)])


def body_antennae(sk, cv, v):
    P.draw_body(sk, cv, 1)
    hf = _hf(sk)
    sw, lift = sk.pose.hair
    with cv.channel(P.SECONDARY, pattern=False):
        for x0, k in ((0.6, 1.0), (2.8, 0.8)):
            tip = (x0 + 2.2 - sw * 0.5 * k, -9.2 - lift * 0.3)
            stalk = hf.line((x0, -4.6), tip)
            cv.put(stalk, GREY[2], 4)
            cv.seg(hf.ell(tip[0] + 0.4, tip[1] - 0.3, 1.2, 0.9), 4, top=1, bottom=1, back=0,
                   base=5, glow=(v == 9))


def body_spots(sk, cv, v):
    P.draw_body(sk, cv, 1)
    hf = _hf(sk)
    F = P.torso_frame(sk)
    spots = _pxs(hf, [(-2.4, 1.0), (-3.4, -1.4), (0.2, 2.6)]) | (
        R.dilate(P._px(F, -1.0, -3.0)) & (cv.slot == 3)) | (
        R.dilate(P._px(F, 1.4, -5.6)) & (cv.slot == 3)) | (
        P._px(F, 0.4, -1.2) & (cv.slot == 3))
    # Darker in the greyscale too, so the dapples read whatever the secondary dye.
    m = spots & (cv.slot >= 3) & (cv.rgba[..., 3] > 0)
    cv.rgba[m, :3] = (cv.rgba[m, :3].astype(int) * 3 // 4).astype(cv.rgba.dtype)
    cv.paint(spots & (cv.slot >= 3), ch=P.SECONDARY)


def body_stone(sk, cv, v):
    P.draw_body(sk, cv, 1)
    hf = _hf(sk)
    F = P.torso_frame(sk)
    cracks = (hf.line((-3.6, -2.0), (-1.6, 0.4)) | F.line((-1.6, -6.0), (0.4, -3.4)) |
              F.line((0.4, -3.4), (-0.6, -1.4)))
    m = cracks & (cv.slot >= 3) & (cv.rgba[..., 3] > 0)
    cv.rgba[m] = GREY[3]
    cv.paint(m, ch=P.SECONDARY)


def body_tail(sk, cv, v):
    # a lizard-like tail behind the hips (slot -1 so every layer covers its base)
    P.draw_body(sk, cv, 1)
    F = P.torso_frame(sk)
    flow = sk.pose.cape
    end = (-9.0 - 3.0 * flow, 4.0 - 4.0 * flow - sk.pose.cape_lift * 3.0)
    mid = (-6.0 - 1.5 * flow, 2.5 - 1.5 * flow)
    t = F.taper((-2.4, -1.4), mid, 1.6, 1.2) | F.taper(mid, end, 1.2, 0.4)
    t &= cv.rgba[..., 3] == 0
    cv.seg(R.clean(t), -1, top=1, bottom=1, back=1, base=4,
           details=[(F.line((-4.0, 0.2), (end[0] + 1.0, end[1] - 0.6)), 5)])


BODY_VARIANTS = [
    ("Pointed Ears", body_ears), ("Long Ears", body_longears), ("Small Horns", body_horns),
    ("Ram Horns", body_curlhorns), ("Moth Antennae", body_antennae), ("Dappled", body_spots),
    ("Stoneborn", body_stone), ("Glowing Antennae", body_antennae), ("Tailed", body_tail),
]


def register(V):
    V["face"] = [(n, eyes(i + 1)) for i, n in enumerate(EYE_NAMES)]
    V["mouth"] = [(n, mouth(i + 1)) for i, n in enumerate(MOUTH_NAMES)]
    V["brows"] = [(n, brows(i + 1)) for i, n in enumerate(BROW_NAMES)]
    V["body"] += [(n, (lambda f, k: lambda sk, cv, v: f(sk, cv, k))(f, i + 2))
                  for i, (n, f) in enumerate(BODY_VARIANTS)]
