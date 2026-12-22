"""Shared building blocks of tops and coats, so every garment is lit and cut the same way.

Usual order: `far_sleeve`, `body`, trims painted on it with `cv.tone(mask, tone, ch=...)`, extra
pieces with `cv.part(..., 3, ...)`, then `near_sleeve` last (it lies over everything)."""
from __future__ import annotations

from redraw import doll_kit as D
from redraw.doll_kit import SECONDARY, TRIM, edge, lerp


def far_sleeve(sk, cv, reach=1.0, r=1.95, r_end=None, base=3):
    m = D.sleeve(sk, False, reach, r, r_end)
    cv.part(m, 1, base, [(edge(m, 0, 1), max(2, base - 1))], inner=D.flesh(sk))
    return m


def near_sleeve(sk, cv, reach=1.0, r=1.95, r_end=None, base=4, cuff=None, cuff_ch=None):
    """base 4 = lit from above to tone 5. cuff: tone of a turned cuff at the sleeve's end."""
    m = D.sleeve(sk, True, reach, r, r_end)
    top = edge(m, 0, -1) | (edge(m, 1, 0) & ~edge(m, 0, 1))
    cv.part(m, 5, base, [(top | D.R.shift(top, 0, 1), min(6, base + 1)), (edge(m, 0, 1) | edge(m, -1, 0) & ~top, base - 1)],
            inner=D.flesh(sk) | cv.fill)
    if cuff:
        sh, el, hd = D.arm(sk, True)
        end = lerp(sh, el, reach) if reach <= 1 else lerp(el, hd, reach - 1)
        back = lerp(sh, el, reach - 0.45) if reach <= 1 else lerp(el, hd, reach - 1.35) if reach >= 1.35 else el
        far = D.R.capsule(D.W, D.H, end, end, 2.0 + (r_end or r) - 1.4)
        cv.tone(m & far & ~D.disc(back, 0.9), cuff, ch=cuff_ch)
    return m


def skirt(sk, hem=2.0, flare=1.0, front=None, tatter=False, split=False, stiff=1.0):
    """The part of a top below the belt, down to local y `hem` (2 hip, 4.5 thigh, 7 knee, 9
    ankle). flare: extra half width at the hem. The back trails the pose's cloth motion. split: the
    front panel is cut away, so the near leg steps out of the coat. tatter: torn hem."""
    F = D.torso_frame(sk)
    sway = sk.pose.cape * (0.4 + 0.22 * hem) * stiff
    f, b = 3.6 + flare, -3.7 - flare - sway
    pts = [(-3.8, -1.4), (3.7, -1.4)]
    if split:
        pts += [(3.7 + flare * 0.5, hem * 0.35), (1.8, hem * 0.45), (0.8, hem - 0.2), (-1.6, hem + 0.3), (b, hem - 0.2)]
    elif tatter:
        pts += [(f, hem), (2.6, hem - 1.3), (1.4, hem + 0.5), (0.0, hem - 1.1), (-1.4, hem + 0.7), (-2.8, hem - 1.0), (b, hem + 0.1)]
    else:
        pts += [(f, hem - 0.1), (1.4, hem + 0.4), (-1.2, hem + 0.3), (b, hem)]
    return F.poly(pts)


def light(F, hem=2.0):
    """The standard tone planes of a torso piece: shaded back, lit chest, lit front of the skirt,
    one fold."""
    return [(F.poly([(-14, -10), (-2.2, -10), (-1.8, -1.0), (-2.6, hem + 3), (-14, hem + 3)]), 3),
            (F.poly([(1.6, -7.8), (6.0, -7.8), (5.0, -2.0), (2.8, -2.0)]), 5),
            (F.poly([(2.0, 0.0), (9, 0.0), (9, hem + 2), (2.8, hem + 2)]), 5),
            (F.line((-0.6, 0.2), (-1.0, hem + 1)), 3)]


def body(sk, cv, grow=0.5, hem=2.0, extra=None, planes=None, **kw):
    """Chest and skirt in one piece with the standard light. hem=None: ends at the waist."""
    F = D.torso_frame(sk)
    m = D.torso_mask(sk, grow=grow, hem=1.4 if hem is None else 0.5)
    if hem is not None:
        m |= skirt(sk, hem, **kw)
    if extra is not None:
        m |= extra
    m = D.R.clean(m)
    cv.part(m, 3, 4, light(F, hem or 1.4) if planes is None else planes, inner=D.flesh(sk) | cv.fill)
    return m


def belt(sk, cv, tone=2, ch=TRIM, buckle=6, y=(-1.5, -0.4)):
    F = D.torso_frame(sk)
    cv.tone(F.band(*y) & (cv.slot == 3), tone, ch=ch)
    if buckle:
        yy = (y[0] + y[1]) / 2
        cv.tone(F.px((1.6, yy), (2.6, yy)) & (cv.slot == 3), buckle, ch=TRIM)


def collar(sk, cv, tone=5, ch=SECONDARY):
    """A plain neckline band."""
    F = D.torso_frame(sk)
    cv.tone(F.poly([(-3.4, -9.0), (3.4, -9.0), (3.4, -6.7), (-3.2, -6.3)]) & (cv.slot == 3), tone, ch=ch)
