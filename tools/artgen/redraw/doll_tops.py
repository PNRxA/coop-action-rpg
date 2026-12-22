"""Tops 1-22: (name, draw, how far the sleeves cover: 0 none, 1 to the elbow, 2 to the wrist)."""
from __future__ import annotations

import contextlib
import math

from redraw import doll_garment as G
from redraw import doll_kit as D
from redraw import doll_tops2
from redraw.doll_body import HEAD
from redraw.doll_kit import KEY, PRIMARY, SECONDARY, TRIM, Art, Frame, edge, lerp

FLOOR = 45.9


# --- long skirts -----------------------------------------------------------------------------
def _angle(a, b):
    return math.degrees(math.atan2(b[0] - a[0], b[1] - a[1]))


def _chain(p, steps, side):
    """Points of a hanging edge: steps = [(angle, length)]. On the floor it runs on towards `side`,
    bunched up."""
    out = [p]
    for ang, length in steps:
        d, n = D.direction(ang), max(1, int(math.ceil(length / 1.2)))
        for _ in range(n):
            x, y = p[0] + d[0] * length / n, p[1] + d[1] * length / n
            if y > FLOOR:
                x, y = x + side * (y - FLOOR) * 0.5, FLOOR
            p = (x, y)
            out.append(p)
    return out


class Skirt:
    """The part of a coat or robe below the belt, `length` pixels long (5 knee, 9 ankle). The front
    edge is pushed by the leading leg and drops from its knee, the back edge trails with the air
    and never lies in front of the trailing leg; both settle on the floor."""

    def __init__(self, sk, length=9.0, flare=1.0, wide=3.8, hem=((0.35, 0.5), (0.7, 0.5))):
        self.F = F = D.torso_frame(sk)
        p = sk.pose
        legs = sorted([(_angle(sk.hip_f, sk.knee_f), sk.hip_f, sk.knee_f, sk.ank_f),
                       (_angle(sk.hip_b, sk.knee_b), sk.hip_b, sk.knee_b, sk.ank_b)], key=lambda q: q[0])
        lying = F.deg > 60
        up = min(length, 5.2)
        a, hp, kn, an = legs[1]                                   # leading leg: front edge
        d = D.direction(a)
        k = (hp[0] + d[0] * up + d[1] * (1.9 + flare * 0.5), hp[1] + d[1] * up - d[0] * (1.9 + flare * 0.5))
        top = F.p(wide - 0.2, -1.4)
        fall = _angle(kn, an) if lying else max(2.0, min(14.0, _angle(kn, an))) + 3 * flare
        front = _chain(top, [(_angle(top, k), math.hypot(k[0] - top[0], k[1] - top[1])),
                             (fall, max(0.0, length - up))], -1 if lying else 1)
        a, hp, kn, an = legs[0]                                   # trailing leg: back edge
        d = D.direction(a)
        k = (hp[0] + d[0] * up - d[1] * 2.0, hp[1] + d[1] * up + d[0] * 2.0)
        top = F.p(-wide, -1.4)
        flow = -(5 * flare + 34 * p.cape + 26 * max(0.0, p.cape_lift))
        back = _chain(top, [(max(-88.0, min(flow, _angle(top, k) if a < 45 else flow)), up + 1.4),
                            (max(-88.0, flow * 1.15), max(0.0, length - up))], -1)
        n = self.n = 12

        def even(q):
            return [lerp(q[int(i)], q[min(len(q) - 1, int(i) + 1)], i - int(i)) for i in
                    ((len(q) - 1) * j / n for j in range(n + 1))]
        self.front, self.back = even(front), even(back)
        e0, e1 = self.back[-1], self.front[-1]
        f0, f1 = self.back[-3], self.front[-3]
        self.d = ((e0[0] + e1[0] - f0[0] - f1[0]) / 2, (e0[1] + e1[1] - f0[1] - f1[1]) / 2)
        l = math.hypot(*self.d) or 1.0
        self.d = (self.d[0] / l, self.d[1] / l)
        cut = [self._down(lerp(e0, e1, t), q) for t, q in hem]
        self.edge = [e0] + cut + [e1]
        self.mask = D.R.clean(D.poly(self.back + cut + self.front[::-1]) | F.band(-1.6, 0.6, -wide, wide - 0.4))
        self.mask[46:] = False

    def _down(self, p, k):
        return (p[0] + self.d[0] * k, min(46.4, p[1] + self.d[1] * k))

    def strip(self, t0, t1, l0=0.0, l1=1.0):
        """Between t0 and t1 across (0 = back edge, 1 = front edge), l0 to l1 down."""
        i0, i1 = int(round(l0 * self.n)), int(round(l1 * self.n))
        a = [lerp(self.back[i], self.front[i], t0) for i in range(i0, i1 + 1)]
        b = [lerp(self.back[i], self.front[i], t1) for i in range(i0, i1 + 1)]
        if i1 == self.n:
            a.append(self._down(a[-1], 2.0))
            b.append(self._down(b[-1], 2.0))
        return D.poly(a + b[::-1])

    def hem(self, r=0.9):
        """A band along the hem."""
        m = D.none()
        for a, b in zip(self.edge, self.edge[1:]):
            m |= D.cap(a, b, r)
        return m & self.mask

    def folds(self):
        return [(self.strip(-0.3, 0.3), 3), (self.strip(0.78, 1.3), 5), (self.strip(0.5, 0.62, 0.45), 3),
                (self.strip(0.14, 0.26, 0.55), 2)]


# --- helpers ---------------------------------------------------------------------------------
def deco(cv, F, art, slot=3):
    """Paints an `Art` onto what is already drawn in `slot`."""
    for ch, m in sorted(art.place(F).items()):
        t, chan, glow = KEY[ch]
        cv.tone(m & (cv.slot == slot), t, ch=chan, glow=glow)


def shoulder(sk, front, follow=0.25):
    """Frame of a shoulder piece: turns with the torso and a little with the arm."""
    a = max(-60.0, min(120.0, (sk.pose.arm_f if front else sk.pose.arm_b)[0] - 15.0))
    return Frame(sk.sh_f if front else sk.sh_b, D.torso_frame(sk).deg - follow * a)


@contextlib.contextmanager
def below_face(sk, cv, keep=None):
    """What is drawn inside never covers the face: collars and shoulder pieces end at the chin.
    keep: a sleeve that may cross it."""
    F = D.head_frame(sk)
    face = D.none()
    for m in HEAD.place(F).values():
        face |= m
    face = D.R.dilate(face) & (F.local()[0] > -0.6)
    if keep is not None:
        face &= ~keep
    layers = (cv.rgba, cv.slot, cv.dye, cv.pat, cv.ink)
    old = [a[face] for a in layers]
    yield
    for a, b in zip(layers, old):
        a[face] = b


# The far shoulder piece: a tone darker, its trim in the main colour.
_DARK = {"3": "2", "4": "3", "5": "4", "6": "4", "c": "b", "d": "c", "e": "d", "B": "2", "C": "2", "D": "3", "E": "3"}


def pad(sk, cv, art, front, follow=0.25):
    """A shoulder piece; the far one a tone darker."""
    if not front:
        art = art.moved(lambda c: {k: _DARK.get(v, v) for k, v in c.items()})
    with below_face(sk, cv):
        D.draw(cv, art, shoulder(sk, front, follow), 5 if front else 1, inner=cv.fill, soft=1)


def across(sk, front, t, w=0.55):
    """A band across the arm at t (0 shoulder, 1 elbow, 2 hand)."""
    sh, el, hd = D.arm(sk, front)
    a, b = (sh, el) if t <= 1 else (el, hd)
    c = lerp(a, b, t if t <= 1 else t - 1)
    d = D.direction(_angle(a, b))
    X, Y = D.R.grid(D.W, D.H)
    X, Y = X - c[0], Y - c[1]
    return (abs(X * d[0] + Y * d[1]) <= w) & (abs(X * d[1] - Y * d[0]) <= 3.6)


def bands(sk, cv, front, ts, tone, ch=None, w=0.55, glow=None):
    for t in ts:
        cv.tone(across(sk, front, t, w) & (cv.slot == (5 if front else 1)), tone, ch=ch, glow=glow)


def strap(sk, cv, tone=4, ch=None, r=2.0):
    """The shoulder of a sleeveless piece, over the bare arm."""
    F = D.torso_frame(sk)
    m = D.disc(sk.sh_f, r) & F.band(-9, -5.4)
    cv.part(m, 5, tone, [(edge(m, 0, -1), tone + 1)], inner=D.flesh(sk) | cv.fill)


def ribbon(sk, cv, start, length, w0=1.2, w1=0.9, slot=3, tone=4, droop=0.0):
    """A loose cloth end from the torso point `start`, blown by the air."""
    p = sk.pose
    a = -(14 + 62 * p.cape + 40 * max(0.0, p.cape_lift)) + droop
    q = _chain(D.torso_frame(sk).p(*start), [(a, length * 0.55), (a * 0.7, length * 0.45)], -1)
    m = D.none()
    for i, (u, v) in enumerate(zip(q, q[1:])):
        k = i / max(1, len(q) - 2)
        m |= D.cap(u, v, w0 + (w1 - w0) * k)
    m[46:] = False
    cv.part(m, slot, tone, [(edge(m, 0, 1), tone - 1)], inner=cv.fill)
    return m


def torso(sk, cv, grow=0.6, planes=None, skirt=None, hem=None, extra=None, low=0.6):
    """Chest plus a `Skirt` (or a short `hem`), with the standard light."""
    F = D.torso_frame(sk)
    m = D.torso_mask(sk, grow=grow, hem=low)
    ps = G.light(F, low)[:2]
    if skirt is not None:
        m |= skirt.mask
        below = ~F.band(-20, -1.2)
        ps += [(q & below, t) for q, t in skirt.folds()]
    if extra is not None:
        m |= extra
    m = D.R.clean(m)
    m[46:] = False
    cv.part(m, 3, 4, ps + list(planes or ()), inner=D.flesh(sk) | cv.fill)
    return m


def split(s, front=0.62):
    """Cuts the front of a Skirt away below the thigh, so the near leg steps out of the coat."""
    s.mask = s.mask & ~s.strip(front, 1.6, 0.34) & ~s.strip(front - 0.1, 1.6, 0.8)
    return s


# --- 1-10 ------------------------------------------------------------------------------------
def tunic(sk, cv):
    G.far_sleeve(sk, cv, 1.0)
    G.body(sk, cv, hem=2.0, flare=0.8)
    G.belt(sk, cv)
    G.collar(sk, cv)
    G.near_sleeve(sk, cv, 1.1, cuff=5)


JACKET_COLLAR = Art("""
.dd....
cdeee..
cddeeee
.ccdddd
""", 3, 9)
POCKET = Art("""
45555
44444
22E22
34444
34444
""", 3, 0)


def field_jacket(sk, cv):
    """Popped collar, drawn-in waist and a big flap pocket on the hip."""
    F = D.torso_frame(sk)
    G.far_sleeve(sk, cv, 1.75, 2.0)
    G.body(sk, cv, grow=0.7, hem=4.4, flare=0.9, split=True)
    cv.tone(F.band(-1.9, -1.0) & (cv.slot == 3), 3, ch=SECONDARY)
    D.draw(cv, POCKET, F, 3, inner=cv.fill)
    D.draw(cv, JACKET_COLLAR, F, 3, inner=cv.fill)
    G.near_sleeve(sk, cv, 1.8, 2.1, cuff=4, cuff_ch=SECONDARY)
    bands(sk, cv, True, (0.25,), 5, TRIM)


PAULDRON = Art("""
..5555..
.555555.
44555665
44455665
34444444
33344443
CDDDDDDC
""", 5, 3)


def metal(F, m):
    """Light of a bent plate: one lit plane in front, a narrow dark one behind."""
    X, _ = F.local()
    return [(X < -3, 3), (X > 0.6, 5)]


def lames(sk, cv, rows):
    """Two overlapping skirt plates, rows = [(y, half width)], the lower one first."""
    F = D.torso_frame(sk)
    for y, w in rows:
        m = F.poly([(-w + 0.6, y - 3.0), (w - 0.6, y - 3.0), (w, y + 1.8), (-w, y + 1.8)])
        m[46:] = False
        cv.part(m, 3, 4, [(F.poly([(2.0, -20), (20, -20), (20, 20), (2.0, 20)]), 5)], inner=D.flesh(sk) | cv.fill)


def breastplate(sk, cv, w=0.0):
    """One bulging plate with a big lit plane and a glint; w widens it."""
    F = D.torso_frame(sk)
    m = F.poly([(-3.6 - w, -7.6), (3.0 + w, -7.6), (4.8 + w, -5.4), (5.0 + w, -3.4), (3.6 + w, -2.4), (-3.6 - w, -2.4),
                (-4.4 - w, -4.4)])
    cv.part(m, 3, 4, metal(F, m) + [(F.poly([(3.0, -5.8), (4.4, -5.8), (4.4, -3.6), (3.0, -3.6)]), 6)],
            inner=D.flesh(sk) | cv.fill)


def plate_cuirass(sk, cv):
    """Smooth steel: a great domed pauldron, a pigeon-breasted plate, two broad lames."""
    G.far_sleeve(sk, cv, 1.0, 2.0)
    pad(sk, cv, PAULDRON, False)
    lames(sk, cv, ((2.6, 4.8), (-0.6, 4.3)))
    breastplate(sk, cv)
    G.near_sleeve(sk, cv, 1.0, 2.0)
    pad(sk, cv, PAULDRON, True)


def bell(sk, cv, front, r=1.95, drop=3.4, ch=None, cuff_ch=TRIM, end=0.8):
    """A wide sleeve: tight to the elbow, its mouth hangs from the wrist."""
    sh, el, hd = D.arm(sk, front)
    w = lerp(el, hd, end)
    if w[1] < sh[1]:
        drop *= 0.35
    a, b = lerp(el, hd, 0.05), (w[0], w[1] + drop)
    m = D.cap(sh, el, r) | D.taper(el, w, r, 2.3) | D.R.dilate(
        D.poly([a, w, (b[0] + 0.4, b[1]), (b[0] - 1.8, b[1] + 0.4), (a[0] - 0.8, a[1] + drop * 0.35)]))
    m = D.R.clean(m)
    m[46:] = False
    slot, base = (5, 4) if front else (1, 3)
    top = edge(m, 0, -1)
    with cv.channel(ch):
        cv.part(m, slot, base, [(top | D.R.shift(top, 0, 1), base + 1 if front else base),
                                (edge(m, 0, 1) | edge(m, -1, 0) & ~top, base - 1)],
                inner=D.flesh(sk) | cv.fill)
    if cuff_ch is not None:
        rim = D.cap((w[0] + 0.6, w[1] - 1.2), (b[0] + 0.2, b[1] + 0.4), 1.1) & m
        cv.tone(rim & (cv.slot == slot), base, ch=cuff_ch)
    return m


MOON = Art("""
.EE.
EE..
ED..
EDD.
.DDD
""", 1, 2)


def mystic_robe(sk, cv):
    """Floor-length robe with hanging bell sleeves and a crescent moon on the skirt."""
    F = D.torso_frame(sk)
    bell(sk, cv, False)
    s = Skirt(sk, 9.6, 1.2)
    torso(sk, cv, 0.5, skirt=s)
    cv.tone(s.hem(1.1), 4, ch=TRIM)
    c = lerp(s.back[7], s.front[7], 0.36)
    deco(cv, Frame(c, F.deg * 0.5), MOON)
    cv.tone(F.band(-1.6, 0.2) & (cv.slot == 3), 3, ch=SECONDARY)
    cv.tone(F.band(-1.6, -0.8) & (cv.slot == 3), 4, ch=SECONDARY)
    G.collar(sk, cv)
    bell(sk, cv, True)


def vest(sk, cv):
    """A short waistcoat: pale shirt in the open front and below the points, buckled at the back."""
    F = D.torso_frame(sk)
    m = D.torso_mask(sk, 0.4, 1.7)
    with cv.channel(SECONDARY):
        cv.part(m, 3, 5, [(F.poly([(-9, -9), (-1, -9), (-1, 9), (-9, 9)]), 4), (edge(m, 0, 1), 4)], inner=D.flesh(sk))
    v = F.poly([(-4.4, -8), (-0.4, -8), (1.2, -4.4), (1.8, -1.6), (2.2, 0.4), (1.4, 1.6), (0.0, 0.2), (-4.4, 0.4)])
    cv.part(v & D.torso_mask(sk, 0.8, 1.7), 3, 4, G.light(F)[:2] + [(F.line((-0.2, -7.4), (1.2, -3.4)), 5)], inner=D.flesh(sk) | cv.fill)
    deco(cv, F, Art("22DE", 4, 3))
    deco(cv, F, Art("E\nE", -2, 2))
    strap(sk, cv)


def fringe(m, F, y, step=3):
    """Teeth below a hem: pixels of the shifted hem in every other pair of columns."""
    X, _ = F.local()
    low = D.R.shift(m, 0, 1) & ~m
    return (low | D.R.shift(low, 0, 1)) & (D.np.floor(X) % step < step - 1) & F.band(y, 20)


def drape(sk, cv, m, planes, ch=None, bare=0.45):
    """Cloth over the shoulders and upper arm (slot 5); the near forearm comes out in front."""
    sh, el, hd = D.arm(sk, True)
    arm = D.cap(lerp(el, hd, bare), hd, 1.3) | D.hand(hd)
    if hd[1] > sh[1] - 1:
        arm |= D.cap(lerp(el, hd, bare), hd, 1.9)
    m = D.R.clean(m) & ~(D.R.dilate(arm) & ~D.cap(sh, lerp(sh, el, 0.75), 1.6))
    m[46:] = False
    with below_face(sk, cv, D.R.dilate(D.cap(sh, el, 2.0) | D.cap(el, lerp(el, hd, bare), 2.0))), cv.channel(ch):
        cv.part(m, 5, 4, planes, inner=D.flesh(sk) | cv.fill)
    return m


def poncho(sk, cv):
    """A wide striped triangle down to the elbows with a heavy fringe."""
    F = D.torso_frame(sk)
    p = sk.pose
    sw = p.cape * 2.2 + max(0.0, p.cape_lift) * 1.4 if F.deg < 60 else -2.4    # lying: it sinks flat
    G.far_sleeve(sk, cv, 1.0, 2.2)
    G.body(sk, cv, grow=0.4, hem=1.4, flare=0.0)
    m = F.poly([(-2.6, -7.9), (2.6, -7.9), (4.6, -4.6), (6.0, -0.6), (3.0, 1.0), (0.0, 1.8), (-3.6, 1.4),
                (-7.0 - sw, 0.4 - sw * 0.5), (-5.0 - sw * 0.4, -4.4)])
    m |= D.taper(sk.sh_f, sk.el_f, 2.0, 2.4)
    m |= fringe(m, F, -1.5)
    cut = [(F.poly([(-14, -10), (-2.8, -10), (-3.2, 4), (-14, 4)]), 3),
           (F.poly([(1.8, -9), (9, -9), (9, 4), (3.4, 4)]), 5)]
    m = drape(sk, cv, m, cut)
    five = cv.slot == 5
    cv.tone(F.band(-3.6, -2.0) & five & m, 4, ch=SECONDARY)
    cv.tone(F.band(-0.8, 0.0) & five & m, 3, ch=TRIM)
    cv.tone(F.band(-8.4, -6.8) & five & m, 5, ch=SECONDARY)


def scales(cv, F, m, slot):
    """Big overlapping scales: a bright lip, the shadow of the row above under it."""
    X, Y = F.local()
    row, v = D.np.floor((Y + 30) / 3), D.np.floor(Y + 30) % 3
    gap = D.np.floor(X + 2 * (row % 2) + 40) % 4 == 0
    here = m & (cv.slot == slot) & cv.fill
    back = (X < -2.6) & (slot == 3)
    cv.tone(here, 4)
    cv.tone(here & (v == 2) & ~gap, 5)
    cv.tone(here & ((v == 0) | (gap & (v == 2))), 3)
    cv.tone(here & back & (v != 2), 3)
    cv.tone(here & back & (v == 2) & ~gap, 4)


SCALE_COP = Art("""
..5555..
.555555.
45555665
33333333
45554555
.333.33.
""", 4, 2)


def scale_mail(sk, cv):
    """Rows of big scales to the elbow and a toothed hem, belted."""
    F = D.torso_frame(sk)
    G.far_sleeve(sk, cv, 0.95, 2.1)
    s = [(-4.6, 2.0), (-3.2, 3.8), (-1.8, 2.2), (-0.2, 4.0), (1.4, 2.2), (3.0, 3.8), (4.6, 2.0)]
    m = G.body(sk, cv, grow=0.8, hem=1.4, flare=0.9, extra=F.poly([(-4.4, 0), (4.4, 0)] + s[::-1]))
    scales(cv, F, m, 3)
    G.belt(sk, cv)
    n = G.near_sleeve(sk, cv, 0.95, 2.2)
    fr = shoulder(sk, True, 1.0)
    scales(cv, fr, n, 5)
    pad(sk, cv, SCALE_COP, True)


def wrap_tunic(sk, cv):
    """Crossed over the chest, a broad sash with two long flying ends, bound forearms."""
    F = D.torso_frame(sk)
    G.far_sleeve(sk, cv, 1.4, 1.95)
    with cv.channel(SECONDARY):
        ribbon(sk, cv, (-3.0, -0.6), 8.5, 1.3, 1.0, tone=3, droop=16)
        ribbon(sk, cv, (-3.2, -1.2), 9.5, 1.3, 1.1)
    G.body(sk, cv, grow=0.5, hem=2.2, flare=0.8)
    cv.tone(F.line((-2.0, -7.4), (3.6, -2.6)) | F.line((-2.0, -6.4), (3.2, -1.8)), 5, ch=SECONDARY)
    cv.tone(F.line((-2.0, -5.4), (2.2, -1.8)), 2)
    cv.tone(F.band(-2.4, 0.4) & (cv.slot == 3), 4, ch=SECONDARY)
    cv.tone(F.band(-0.4, 0.4) & (cv.slot == 3), 3, ch=SECONDARY)
    with cv.channel(SECONDARY):
        cv.part(F.ell(-3.4, -0.9, 1.6, 1.5), 3, 5, inner=cv.fill)
    G.near_sleeve(sk, cv, 1.45, 2.0)
    bands(sk, cv, True, (1.35,), 4, TRIM, w=0.9)


FUR = Art("""
..eee......
.eefeedee..
deeeedeeeed
ddeeddeeedd
cdddcdddddc
.cc.ccc.cc.
""", 6, 9)


def fur_coat(sk, cv):
    """A thigh-long coat under a huge chunky fur collar, fur at the cuffs and the hem."""
    F = D.torso_frame(sk)
    G.far_sleeve(sk, cv, 1.75, 2.1)
    s = split(Skirt(sk, 6.0, 1.0), 0.72)
    torso(sk, cv, 0.8, skirt=s)
    cv.tone(F.band(-1.5, -0.6) & (cv.slot == 3), 2)
    e = s.edge
    m = D.none()
    for t, r in ((0.0, 1.4), (0.3, 1.9), (0.62, 1.5)):
        c = lerp(e[0], e[-1], t)
        m |= D.disc((c[0], c[1] - 0.4), r)
    m[46:] = False
    with cv.channel(SECONDARY):
        cv.part(m, 3, 4, [(edge(m, 0, 1), 3), (edge(m, 0, -1), 5)], inner=D.flesh(sk) | cv.fill)
    G.near_sleeve(sk, cv, 1.75, 2.15)
    m = D.disc(lerp(sk.el_f, sk.hand_f, 0.6), 2.3)
    with cv.channel(SECONDARY):
        cv.part(m, 5, 4, [(edge(m, 0, -1) | edge(m, 1, 0), 5), (edge(m, 0, 1), 3)], inner=cv.fill)
    with below_face(sk, cv):
        D.draw(cv, FUR, F, 5, inner=cv.fill)


def ragged_shirt(sk, cv):
    """Torn off at the elbows and the hem, one big patch, a rope for a belt."""
    F = D.torso_frame(sk)
    G.far_sleeve(sk, cv, 0.6, 1.9)
    cut = F.poly([(-3.6, -1), (3.6, -1), (4.2, 1.2), (3.0, 3.0), (1.8, 0.8), (0.8, 3.6), (-0.8, 1.0), (-2.2, 4.0),
                  (-3.2, 1.6), (-4.8 - sk.pose.cape, 2.8)])
    m = D.R.clean(D.torso_mask(sk, 0.4, 0.6) | cut)
    cv.part(m, 3, 4, G.light(F, 3)[:3], inner=D.flesh(sk))
    deco(cv, F, Art("cddd\ncded\nbcdd", 4, 5))
    cv.tone(F.band(-1.4, -0.6) & (cv.slot == 3), 4, ch=TRIM)
    cv.tone(F.cap((-1.2, 0.2), (-1.6 - sk.pose.cape, 2.0), 0.4), 3, ch=TRIM)
    sh, el, _ = D.arm(sk, True)
    m = G.near_sleeve(sk, cv, 0.6, 2.0, 2.2)
    d, e = D.direction(_angle(sh, el)), lerp(sh, el, 0.75)
    teeth = D.poly([(e[0] - 2.4, e[1] - 1), (e[0] + 0.4, e[1] - 1), (e[0] - 1.6 + d[0] * 2, e[1] + d[1] * 2.8)])
    cv.part(teeth & ~m, 5, 3, inner=cv.fill | D.flesh(sk))


# --- 11-18 -----------------------------------------------------------------------------------
def linen_shirt(sk, cv):
    """Loose and light: rolled short sleeves, an open laced neck, long untucked shirt tails."""
    F = D.torso_frame(sk)
    G.far_sleeve(sk, cv, 0.85, 2.1, 2.3)
    sw = sk.pose.cape * 1.6
    tails = F.poly([(-4.2, -2.4), (4.2, -2.4), (4.6, 1.0), (3.4, 2.6), (1.8, 2.6), (0.6, 0.2), (-0.6, 3.2), (-2.6, 4.4), (-4.6 - sw, 4.0), (-5.2 - sw, 1.6)])
    m = D.R.clean(D.torso_mask(sk, 0.6, 0.6) | tails)
    cv.part(m, 3, 4, G.light(F, 3)[:2] + [(F.line((-2.6, -1.4), (-3.0, 1.6)), 2),
                                          (F.poly([(2, -1), (6, -1), (6, 3), (2, 3)]), 5)], inner=D.flesh(sk))
    G.collar(sk, cv, tone=6, ch=PRIMARY)
    cv.tone(F.px((3.0, -5.6), (3.0, -3.6), (3.0, -1.6)) | F.px((3.0, -5.0)), 5, ch=TRIM)
    D.draw(cv, Art("55\n555\n.55\n..E\n..E", -1, 7), F, 3, inner=cv.fill)
    G.near_sleeve(sk, cv, 0.85, 2.15, 2.35)
    bands(sk, cv, True, (0.95,), 6, w=0.8)
    bands(sk, cv, True, (0.68,), 3, w=0.5)


def gambeson(sk, cv):
    """Thick quilted rolls all the way down body and sleeves, a stiff collar."""
    F = D.torso_frame(sk)
    G.far_sleeve(sk, cv, 1.8, 2.15)
    bands(sk, cv, False, (0.5, 1.2), 2)
    rolls = ((-6.0, 4.5), (-3.0, 4.6), (0.0, 4.7), (3.0, 5.2))
    m = D.torso_mask(sk, 0.5, 1.0)
    sway = sk.pose.cape * 0.5
    for i, (y, w) in enumerate(rolls):
        k = max(0, i - 1) * sway
        m |= F.ell(-0.1 - k * 0.6, y, w + k * 0.6, 1.9)
    m[46:] = False
    X, Y = F.local()
    seams = D.none()
    for y in (-4.5, -1.5, 1.5):
        seams |= abs(Y - y) <= 0.5
    cv.part(m, 3, 4, [(X < -2.0, 3), (X > 1.6, 5), (seams, 3), (seams & (X < -1.6), 2)], inner=D.flesh(sk))
    with cv.channel(TRIM):
        cv.part(F.poly([(-3.2, -8.6), (2.4, -8.6), (3.2, -6.6), (-3.4, -6.2)]), 3, 4, [(F.band(-10, -7.8), 5)], inner=cv.fill)
    G.near_sleeve(sk, cv, 1.8, 2.25)
    bands(sk, cv, True, (0.55, 1.2), 3, w=0.5)


EMBLEM = Art("""
.E.
EFE
.E.
.D.
""", 1, 1)


def tabard(sk, cv):
    """A long forked panel in the second dye over a short skirt, with an emblem; sleeves match it."""
    F = D.torso_frame(sk)
    with cv.channel(SECONDARY):
        G.far_sleeve(sk, cv, 1.8, 1.95)
    torso(sk, cv, 0.6, skirt=Skirt(sk, 4.4, 0.8))
    s = Skirt(sk, 7.4, 0.5)
    ps = [(s.strip(0.86, 1.3), 5), (s.strip(0.36, 0.5), 3)]
    panel = s.mask & s.strip(0.42, 1.2) & ~D.poly([lerp(s.back[-2], s.front[-2], 0.72), s._down(lerp(s.back[-1], s.front[-1], 0.52), 3),
                                                   s._down(lerp(s.back[-1], s.front[-1], 0.92), 3)])
    with cv.channel(SECONDARY):
        cv.part(D.R.clean(panel), 3, 4, ps, inner=D.flesh(sk) | cv.fill)
        chest = F.poly([(-0.8, -7.6), (3.8, -7.6), (4.4, -1), (-0.4, -1)]) & (cv.slot == 3)
        cv.tone(chest, 4)
        cv.tone(chest & F.poly([(2, -9), (6, -9), (6, 0), (2.6, 0)]), 5)
    cv.tone(F.line((-1.2, -7.6), (-0.8, -1)) & (cv.slot == 3), 2)
    G.belt(sk, cv)
    deco(cv, Frame(lerp(s.back[6], s.front[6], 0.7), F.deg), EMBLEM)
    with cv.channel(SECONDARY):
        G.near_sleeve(sk, cv, 1.8, 2.0)
    bands(sk, cv, True, (1.6,), 4, TRIM)


SAILOR = Art("""
...dddeee..
.dddeeeee..
cddddeeee..
cDDddddDD..
cddDDDDd...
.ccdddd....
""", 7, 9)
KNOT = Art("""
EE
DEE
DD.
D.D
""", -2, 6)


def sailor(sk, cv):
    """A broad square collar with a stripe over back and shoulder, a neckerchief knot."""
    F = D.torso_frame(sk)
    G.far_sleeve(sk, cv, 1.0, 2.1, 2.3)
    G.body(sk, cv, grow=0.7, hem=1.8, flare=0.6)
    cv.tone(F.band(0.8, 1.6) & (cv.slot == 3), 4, ch=SECONDARY)
    cv.tone(F.band(-1.0, -0.2, -3.2, 1) & (cv.slot == 3), 3)
    D.draw(cv, KNOT, F, 3, inner=cv.fill)
    G.near_sleeve(sk, cv, 1.0, 2.1, 2.35)
    bands(sk, cv, True, (0.95,), 5, SECONDARY, w=0.9)
    with below_face(sk, cv):
        D.draw(cv, SAILOR, F, 5, inner=cv.fill)


def shawl(sk, cv):
    """A knitted shawl round the shoulders: a long fringed point at the back, a brooch in front."""
    F = D.torso_frame(sk)
    p = sk.pose
    sw, up = (p.cape * 3.0, max(0.0, p.cape_lift) * 3) if F.deg < 60 else (-1.6, 0.0)
    G.far_sleeve(sk, cv, 1.8, 1.95)
    G.body(sk, cv, grow=0.5, hem=2.4, flare=0.7)
    G.near_sleeve(sk, cv, 1.8, 2.0, cuff=5)
    m = F.poly([(-3.4, -8.2), (2.4, -8.0), (4.4, -6.0), (4.2, -4.4), (1.2, -3.0), (-1.6, -1.6),
                (-4.6 - sw, 2.6 - sw * 0.5 - up), (-6.0 - sw, 0.8 - sw * 0.5 - up), (-5.2, -4.4)])
    m |= fringe(m, F, -4.0)
    with below_face(sk, cv), cv.channel(SECONDARY):
        m = D.R.clean(m)
        cv.part(m, 5, 4, [(F.poly([(-14, -10), (-3.0, -10), (-3.0, 5), (-14, 5)]), 3), (edge(m, 0, 1), 3),
                          (F.poly([(-1.4, -9), (5, -9), (4, -5.6), (-0.6, -5.6)]), 5),
                          (F.line((-4.8, -5.0), (3.4, -4.6)), 3)], inner=D.flesh(sk) | cv.fill)
    cv.tone(F.px((3.0, -5.6), (3.0, -6.4)) & (cv.slot == 5), 6, ch=TRIM)


def jerkin(sk, cv):
    """Stiff sleeveless leather: winged shoulders, laced up the side, cut into tabs at the hem."""
    F = D.torso_frame(sk)
    m = D.torso_mask(sk, 0.6, 0.6)
    cv.part(m, 3, 4, G.light(F)[:2], inner=D.flesh(sk))
    for x, tone in ((-3.0, 3), (3.0, 5), (0.0, 4)):
        k = -sk.pose.cape * 0.8 if x < 0 else 0
        t = F.poly([(x - 1.5, -0.8), (x + 1.5, -0.8), (x + 1.7 + k, 2.6), (x + k, 3.6), (x - 1.7 + k, 2.6)])
        cv.part(t, 3, tone, inner=D.flesh(sk) | cv.fill)
        cv.tone(t & F.band(2.2, 9), tone, ch=TRIM)
    cv.tone(F.band(-1.3, -0.4) & (cv.slot == 3), 2)
    deco(cv, F, Art("EE22\n22EE\nEE22\n22EE\nEE22", 4, 6))
    cv.tone(F.line((3.0, -6), (3.0, -2)), 5, ch=TRIM)
    wing = Art("""
..45555.
44445555
3333333.
""", 5, 2)
    pad(sk, cv, wing, True, 0.1)


def doublet(sk, cv):
    """Great slashed puff sleeves, a ruff, a buttoned front and a stiff little skirt."""
    F = D.torso_frame(sk)

    def puff(front):
        sh, el, hd = D.arm(sk, front)
        slot = 5 if front else 1
        with cv.channel(SECONDARY):
            (G.near_sleeve if front else G.far_sleeve)(sk, cv, 1.85, 1.7)
            c = lerp(sh, el, 0.42)
            m = D.disc(c, 3.1)
            t = 4 if front else 3
            cv.part(m, slot, t, [(edge(m, 0, 1) | edge(m, -1, 0), t - 1), (edge(m, 0, -1), min(5, t + 1))], inner=cv.fill)
        fr = Frame(c, -_angle(sh, el))
        slash = fr.line((-0.8, -2.4), (-1.6, 0), (-0.8, 2.4)) | fr.line((1.2, -2.4), (1.8, 0), (1.2, 2.4))
        cv.tone(slash & m & (cv.slot == slot), t - 1, ch=PRIMARY)
    puff(False)
    G.body(sk, cv, grow=0.5, hem=1.8, flare=1.4)
    G.belt(sk, cv)
    cv.tone(F.px((3.0, -5.4), (3.0, -3.6), (3.0, 0.6)), 6, ch=TRIM)
    with cv.channel(SECONDARY):
        r = F.ell(-0.4, -7.3, 4.2, 1.2)
        cv.part(r, 3, 5, [(edge(r, 0, 1), 4)], inner=cv.fill)
    puff(True)


def sweater(sk, cv):
    """Bulky knit: a fat rolled neck, two stripes, ribbed cuffs and hem."""
    F = D.torso_frame(sk)
    X, Y = F.local()
    G.far_sleeve(sk, cv, 1.75, 2.2, 2.1)
    m = G.body(sk, cv, grow=1.0, hem=2.4, flare=0.2)
    rib = F.band(0.6, 4) & (cv.slot == 3)
    cv.tone(rib, 3)
    cv.tone(rib & (D.np.floor(X) % 3 == 0), 2)
    cv.tone(F.line((-4, 0.2), (4, 0.2)), 5)
    G.near_sleeve(sk, cv, 1.75, 2.3, 2.2)
    for y in (-4.4, -2.4):
        cv.tone(F.band(y, y + 0.95) & (cv.slot == 3), 4, ch=SECONDARY)
    bands(sk, cv, True, (0.75,), 5, SECONDARY)
    bands(sk, cv, True, (1.62,), 3, w=1.0)
    bands(sk, cv, True, (1.38,), 5, w=0.5)
    c = F.cap((-2.4, -7.0), (1.8, -6.6), 1.4)
    with below_face(sk, cv):
        cv.part(c, 5, 4, [(edge(c, 0, -1), 5), (edge(c, 0, 1), 3)], inner=cv.fill)


# --- 19-22: set pieces -----------------------------------------------------------------------
LEAVES = Art("""
...ddee....
.cddeeeee..
cddddeeeee.
bbcdddddeee
eebbccddddd
.deebb.ccd.
..dd.......
""", 7, 3)
SPORE = Art("*+\n+*", 0, 0)


def mossbound(sk, cv):
    """Overgrown: big leaves on the shoulders, a hem of leaf tips, moss sash, glowing spores."""
    F = D.torso_frame(sk)
    G.far_sleeve(sk, cv, 1.0, 2.0)
    pad(sk, cv, LEAVES, False)
    s = Skirt(sk, 4.8, 1.0, hem=((0.12, 1.2), (0.25, -1.4), (0.42, 1.6), (0.55, -1.2), (0.72, 1.4), (0.86, -1.0)))
    torso(sk, cv, 0.5, skirt=s)
    with cv.channel(SECONDARY):
        ribbon(sk, cv, (-3.4, -0.4), 6.4, 1.0, 0.6, tone=3)
    cv.tone(F.band(-1.8, 0.2) & (cv.slot == 3), 4, ch=SECONDARY)
    cv.tone(F.band(-0.6, 0.2) & (cv.slot == 3), 3, ch=SECONDARY)
    for q in (F.p(-2.8, -4.2), lerp(s.back[8], s.front[8], 0.3), lerp(s.back[7], s.front[7], 0.75)):
        deco(cv, Frame(q, 0), SPORE)
    G.near_sleeve(sk, cv, 1.0, 2.0, cuff=4, cuff_ch=SECONDARY)
    pad(sk, cv, LEAVES, True)
    fr = shoulder(sk, True)
    deco(cv, fr, Art("*+", 1, 0), 5)
    deco(cv, fr, Art("+", 4, -1), 5)


CRYSTALS = Art("""
...***......
...**+D.....
....**+D....
.....*++D...
***+..*+DD..
+***+DD+DDD.
.C++*+DDEDD.
...CCCCCCC..
""", 8, 5)


def geode(sk, cv):
    """A cracked stone shell: crystals burst from the shoulder, a glowing hollow in the side."""
    F = D.torso_frame(sk)
    with cv.channel(SECONDARY):
        G.far_sleeve(sk, cv, 0.75, 2.0)
    m = F.poly([(-3.8, -7.6), (3.0, -7.6), (4.6, -5.4), (4.2, -3.0), (3.4, -1.4), (4.6, 1.0), (3.2, 2.8), (1.4, 1.8),
                (-0.4, 3.2), (-2.4, 2.0), (-4.2, 2.8), (-4.8, 0.4), (-3.8, -2.0), (-4.8, -4.6)])
    cv.part(m, 3, 4, [(F.poly([(-9, -9), (-2.6, -9), (-3.4, -4), (-1.8, -1), (-3, 4), (-9, 4)]), 3),
                      (F.poly([(0.6, -9), (6, -9), (6, -3), (3, -3)]), 5),
                      (F.poly([(1.6, -1.0), (6, -1.0), (6, 3), (2.6, 3)]), 5)], inner=D.flesh(sk))
    cv.tone(edge(m, 0, 1) & F.band(0.4, 9), 4, ch=TRIM)
    deco(cv, F, Art(".BBB.\nB+*+B\nB***B\nB+**B\n.BBB.", 4, 3))
    with cv.channel(SECONDARY):
        G.near_sleeve(sk, cv, 0.75, 2.0)
    pad(sk, cv, CRYSTALS, True)


FORGE_PAD = Art("""
..CCDDD..
.CCDDDEE.
CCCCDDDDE
B+*****+C
BCCCDDDDC
.BBCCCCC.
..BBBCC..
""", 5, 3)


def cinder_coat(sk, cv):
    """A smith-black coat with furnace-slot shoulders; embers burn in its seam and eat the hem."""
    F = D.torso_frame(sk)
    G.far_sleeve(sk, cv, 1.8, 2.0)
    pad(sk, cv, FORGE_PAD, False)
    s = split(Skirt(sk, 7.6, 1.2, hem=((0.12, 0.9), (0.24, -0.8), (0.4, 1.1), (0.52, -0.6))), 0.66)
    torso(sk, cv, 0.7, skirt=s)
    here = (cv.slot == 3) & ~F.band(-20, -0.4)
    cv.tone(s.strip(0.5, 0.62, 0.3) & s.mask & here, 5, ch=TRIM, glow=True)
    for t, l in ((0.14, 9), (0.4, 10)):                                 # tongues of fire from the hem
        a, b = lerp(s.back[l], s.front[l], t), lerp(s.back[12], s.front[12], t - 0.03)
        cv.tone((D.line(a, b) | D.disc(b, 1.1)) & here, 5, ch=TRIM, glow=True)
        cv.tone(D.disc(b, 0.6) & here, 6, ch=TRIM, glow=True)
    cv.tone(F.line((3.0, -6.6), (3.4, -1.6)), 6, ch=TRIM, glow=True)
    G.belt(sk, cv)
    with cv.channel(TRIM):
        cv.part(F.poly([(-3.8, -9.0), (-1.6, -8.8), (2.6, -8.0), (3.2, -6.4), (-3.4, -6.0)]), 3, 4, [(F.band(-12, -7.8), 5)], inner=cv.fill)
    G.near_sleeve(sk, cv, 1.8, 2.05)
    bands(sk, cv, True, (1.5,), 4, TRIM, w=1.2)
    bands(sk, cv, True, (1.5,), 6, TRIM, w=0.45, glow=True)
    pad(sk, cv, FORGE_PAD, True)


BOULDER = Art("""
.5555555555.
455555555555
445555556665
444455555665
344444444443
334444444433
CDDDDDDDDDDC
""", 7, 3)


def colossus(sk, cv):
    """Slabs of armour: shoulders like square boulders, the furnace core burning below them."""
    F = D.torso_frame(sk)
    G.far_sleeve(sk, cv, 1.0, 2.2)
    pad(sk, cv, BOULDER, False)
    lames(sk, cv, ((3.0, 5.4), (-0.2, 4.8)))
    m = cv.fill & (cv.slot == 3)
    cv.tone(m & edge(m, 0, 1) & F.band(2.6, 9), 4, ch=TRIM)
    breastplate(sk, cv, 0.6)
    deco(cv, F, Art(".BBBB.\nB+**+B\nB****B\nB+**+B\n.BBBB.", 5, 3))
    G.near_sleeve(sk, cv, 1.0, 2.2)
    pad(sk, cv, BOULDER, True, 0.15)


TOP = [("Tunic", tunic, 1.0), ("Field Jacket", field_jacket, 1.7), ("Plate Cuirass", plate_cuirass, 1.0),
       ("Mystic Robe", mystic_robe, 1.7), ("Vest", vest, 0), ("Poncho", poncho, 0.9), ("Scale Mail", scale_mail, 0.95),
       ("Wrap Tunic", wrap_tunic, 1.4), ("Fur-Collar Coat", fur_coat, 1.7), ("Ragged Shirt", ragged_shirt, 0.6),
       ("Linen Shirt", linen_shirt, 0.85), ("Quilted Gambeson", gambeson, 1.75), ("Layered Tabard", tabard, 1.75),
       ("Sailor Blouse", sailor, 1.0), ("Shawl Wrap", shawl, 1.75), ("Laced Jerkin", jerkin, 0),
       ("Puff-Sleeve Doublet", doublet, 1.8), ("Knit Sweater", sweater, 1.7), ("Mossbound Tunic", mossbound, 1.0),
       ("Geode Vest", geode, 0.75), ("Cinderforged Coat", cinder_coat, 1.75), ("Colossus Plate", colossus, 1.0),
       ] + doll_tops2.TOP
