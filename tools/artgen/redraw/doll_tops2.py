"""Tops 23-44: robes, work clothes, faction coats, skill and late-game pieces (rows: see doll_tops.py).

Skirts and coat tails are a `Gown`: cloth hung between the leading and the trailing leg, so it follows the
stride, spills over the knees when sitting and lies along the legs when the doll is down. Collars, cowls
and shoulder capes go through `over`: they lie on the near arm but stay clear of the face and forearm."""
from __future__ import annotations

import math

import raster as R
from redraw import doll_body
from redraw import doll_garment as G
from redraw import doll_kit as D
from redraw.doll_cloth import Cloth
from redraw.doll_kit import PRIMARY, SECONDARY, TRIM, edge, lerp

GROUND = 46


# --- skirts and coat tails -------------------------------------------------------------------
def _angle(a, b):
    """Pose angle of a -> b (0 down, 90 forward, -90 back)."""
    return round(math.degrees(math.atan2(b[0] - a[0], b[1] - a[1])), 6)


def _walk(p, *steps):
    """Points of a path from p by (angle, length); it runs out along the floor when it gets there."""
    out = [p]
    for ang, l in steps:
        d = D.direction(ang)
        x, y = p[0] + d[0] * l, p[1] + d[1] * l
        if y > GROUND:
            x += (y - GROUND) * (0.55 if ang > 0 else -0.55)
            y = GROUND
        p = (x, y)
        out.append(p)
    return out


def _sample(path, n):
    """n + 1 points at even distances along a path."""
    seg = [math.hypot(b[0] - a[0], b[1] - a[1]) for a, b in zip(path, path[1:])]
    out, i, done = [], 0, 0.0
    for k in range(n + 1):
        s = sum(seg) * k / n
        while i < len(seg) - 1 and s > done + seg[i]:
            done += seg[i]
            i += 1
        out.append(lerp(path[i], path[i + 1], (s - done) / (seg[i] or 1.0)))
    return out


class Gown:
    """hem: length from the hips (3 hip, 5 thigh, 7.5 knee, 9.5 ankle); flare: extra width there.
    split: the front edge falls straight from the belt, so the near leg steps out. cut: [(t, k)] along
    the hem, t from the back edge (0) to the front edge (1), k pixels longer or shorter."""
    n = 10

    def __init__(self, sk, hem=7.5, flare=1.0, split=False, cut=((0.3, 0.4), (0.7, 0.4)), swing=1.0, waist=3.5):
        p = sk.pose
        self.F = F = D.torso_frame(sk)
        legs = []
        for front in (True, False):
            hp, kn, an, _ = D.leg(sk, front)
            legs.append((_angle(hp, kn), _angle(kn, an), hp))
        legs.sort()
        back, lead = legs
        down = F.deg > 50
        free = (p.cape * 44 + max(0.0, p.cape_lift) * 34) * swing
        l1, l2 = min(hem, 5.2), max(0.0, hem - 5.2)
        fl = flare * 5.5
        a, b = F.p(waist, -1.4), F.p(-waist - 0.2, -1.4)
        if split:
            f = [(lead[0], l1 + 1), (lead[1], l2)] if down else [(3 - free * 0.35, l1 + 1), (-free * 0.6 - 4, l2)]
        elif down:
            f = [(lead[0] + fl, l1 + 1), (lead[1] + fl, l2)]
        else:
            f = [(max(lead[0], -free * 0.5) + fl, l1 + 1), (max(lead[1], -free * 0.4) + fl * 0.5, l2)]
        low = -120 if down else -50
        g = [(min(back[0], -free) - fl, l1 + 1), (max(low, min(back[1], -free * 1.2)) - fl * 0.6, l2 + 0.4 * free / 44)]
        self.front, self.back = _sample(_walk(a, *f), self.n), _sample(_walk(b, *g), self.n)
        e0, e1 = self.back[-1], self.front[-1]
        d = (e0[1] - e1[1], e1[0] - e0[0])                        # across the hem, away from the belt
        l = math.hypot(*d) or 1.0
        self.d = (d[0] / l, d[1] / l)
        hems = [lerp(e0, e1, t) for t, _ in cut]
        hems = [(q[0] + self.d[0] * k, q[1] + self.d[1] * k) for q, (_, k) in zip(hems, cut)]
        m = D.poly(self.back + hems + self.front[::-1]) | F.poly([(-3.4, -2), (3.3, -2), (2.6, 1.6), (-2.8, 1.6)])
        if not split:                                             # nothing of the thighs sticks out
            for front in (True, False):
                hp, kn, an, _ = D.leg(sk, front)
                m |= D.cap(hp, lerp(hp, kn, min(1.0, hem / 5.2 - 0.1)), 2.3)
        self.mask = R.clean(m)
        self.mask[GROUND:] = False

    def at(self, t, l):
        """The point t across (0 back, 1 front) and l along (0 belt, 1 hem)."""
        i = l * self.n
        k = min(self.n - 1, int(i))
        return lerp(lerp(self.back[k], self.back[k + 1], i - k), lerp(self.front[k], self.front[k + 1], i - k), t)

    def strip(self, t0, t1, l0=0.0, l1=1.0):
        """The area between t0 and t1 across, l0 and l1 along; l1 = 1 takes the whole hem."""
        ls = [l0 + (l1 - l0) * i / self.n for i in range(self.n + 1)]
        a, b = [self.at(t0, l) for l in ls], [self.at(t1, l) for l in ls]
        if l1 >= 1:
            for s in (a, b):
                s.append((s[-1][0] + self.d[0] * 4, s[-1][1] + self.d[1] * 4))
        return D.poly(a + b[::-1])

    def line(self, t, l0=0.0, l1=1.0, t1=None):
        """A one-pixel line down the cloth."""
        t1 = t if t1 is None else t1
        q = [self.at(t + (t1 - t) * i / 4, l0 + (l1 - l0) * i / 4) for i in range(5)]
        m = D.none()
        for a, b in zip(q, q[1:]):
            m |= D.line(a, b)
        return m

    def rim(self, rows=1, mask=None):
        """The last pixels along the hem, `rows` deep."""
        m = self.mask if mask is None else mask
        below = self.strip(-0.12, 1.12, 0.9) & ~m
        out = below
        for k in range(rows):
            out = R.dilate(out, diag=k == 0)
        return m & out

    def light(self):
        return [(self.strip(-0.6, 0.2), 3), (self.strip(0.78, 1.5, 0.12), 5), (self.line(0.5, 0.5), 3)]


def coat(sk, cv, g, grow=0.6, extra=(), top=7.0):
    """Chest and gown as one lit piece."""
    m = R.clean(D.torso_mask(sk, grow, hem=0.6, top=top) | g.mask)
    chest = ~g.strip(-1, 2)
    planes = [(pm & (chest | (t == 3)), t) for pm, t in G.light(g.F, 0)[:2]] + g.light()
    cv.part(m, 3, 4, planes + list(extra), inner=D.flesh(sk) | cv.fill)
    return m


def far_panel(sk, cv, g, hem, ch=SECONDARY, reach=18):
    """The other front half of an open coat: its lining, seen past the near leg."""
    if g.F.deg > 50:
        return
    free = sk.pose.cape * 30
    a = _walk(g.F.p(3.2, -1), (reach - free * 0.6, hem * 0.55), (reach * 0.6 - free, hem * 0.45))
    m = D.poly([g.F.p(-2, -1)] + a + [g.at(0.4, 0.95)])
    m[GROUND:] = False
    m &= ~D.leg_mask(sk, True, 2.5, 2.3, 2.0)
    with cv.channel(ch):
        cv.part(m, 0, 3, [(edge(m, 1, 0), 4)], inner=D.flesh(sk))


# --- sleeves, collars, shoulder pieces -------------------------------------------------------
def bell(sk, cv, front, drop=2.6, ch=None, base=None, lining=2, lining_ch=None, r=1.9):
    """A wide sleeve whose mouth hangs from the wrist. Raised arms let it slide to the elbow."""
    sh, el, hd = D.arm(sk, front)
    w = lerp(el, hd, 0.72)
    m = D.cap(sh, el, r) | D.taper(el, w, r, 2.1)
    k = max(0.0, min(1.0, (hd[1] - sh[1] + 1.0) / 4.0))
    dr = drop * k
    if dr > 0.5:
        sway = sk.pose.cape * 2.0
        m |= D.poly([el, w, (w[0] + 0.6 - sway, min(45.5, w[1] + dr + 1.4)), (w[0] - 2.0 - sway, min(45.5, w[1] + dr + 1.0)),
                     (el[0] - 0.8, el[1] + 1.4)])
    m &= ~D.disc(hd, 1.55)
    m = R.clean(m)
    base = (4 if front else 3) if base is None else base
    top = edge(m, 0, -1)
    lit = [(top | R.shift(top, 0, 1), base + 1)] if front else []
    ch = cv.ch if ch is None else ch
    with cv.channel(ch):
        cv.part(m, 5 if front else 1, base, lit + [(edge(m, 0, 1) | edge(m, -1, 0) & ~top, base - 1)],
                inner=D.flesh(sk) | cv.fill)
    mouth = m & D.disc((w[0] + 0.6, w[1] + dr * 0.5), 1.4, 1.2 + dr * 0.55) & (edge(m, 1, 0) | edge(m, 0, 1))
    cv.tone(mouth, lining, ch=ch if lining_ch is None else lining_ch)
    return m


def over(sk, m, forearm=True):
    """m without the head and (unless the arm hangs behind it) the near forearm."""
    if not hasattr(sk, "_head"):
        cv = D.Canvas()
        doll_body.draw_body(sk, cv)
        sk._head = cv.slot == 4
    m = m & ~sk._head
    if forearm:
        _, el, hd = D.arm(sk, True)
        m &= ~(D.cap(lerp(el, hd, 0.35), hd, 2.3))
    return R.clean(m)


def drape(sk, cv, pts, ch=SECONDARY, base=4, planes=(), blob=False, forearm=True, extra=None):
    """A cowl, collar or shoulder cape: outline points in the torso frame, on top of the near arm."""
    F = D.torso_frame(sk)
    m = F.blob(pts) if blob else F.poly(pts)
    if extra is not None:
        m |= extra
    m = over(sk, m, forearm)
    lit = edge(m, 0, -1)
    with cv.channel(ch):
        cv.part(m, 5, base, [(lit | R.shift(lit, 0, 1), min(6, base + 1)), (edge(m, 0, 1) | edge(m, -1, 0), base - 1)]
                + list(planes), inner=D.flesh(sk) | cv.fill)
    return m


def cowl(sk, cv, ch=SECONDARY, big=0.0, base=4):
    """A thick roll of cloth around the neck, deep at the back."""
    F = D.torso_frame(sk)
    b = big
    pts = [(-5.0 - b, -7.6 - b * 0.4), (-2, -9.4), (2.5, -9.0), (4.9 + b * 0.5, -7.4), (4.6 + b * 0.4, -5.6),
           (1.8, -4.5 + b * 0.5), (-1.6, -4.3 + b), (-4.8 - b, -4.8 + b * 0.6)]
    return drape(sk, cv, pts, ch, base, [(F.line((-4.4 - b, -5.9 + b * 0.3), (-1.0, -5.6 + b * 0.5), (3.4, -6.4)), base - 2)], blob=True)


def stand_collar(sk, cv, ch=TRIM, h=2.2, lean=1.2, base=5):
    """A collar that stands up at the nape and flares forward under the chin."""
    F = D.torso_frame(sk)
    return drape(sk, cv, [(-4.2 - lean * 0.5, -6.8 - h), (-2.6, -6.8 - h), (-1.0, -7.4), (2.0, -7.6), (3.2 + lean, -8.6),
                          (4.0 + lean * 0.7, -6.6), (2.6, -5.3), (-1.8, -5.3), (-4.2, -6.2)], ch, base,
                 [(F.line((-3.6, -5.8), (2.6, -5.8)), base - 1)])


def shoulder(sk, cv, rx=2.8, ry=2.1, ch=TRIM, base=4):
    """A round cap on the near shoulder."""
    sh = sk.sh_f
    m = D.disc((sh[0] - 0.1, sh[1] - 0.2), rx, ry)
    m = over(sk, m, False)
    with cv.channel(ch):
        cv.part(m, 5, base, [(edge(m, 0, -1) | R.shift(edge(m, 0, -1), 0, 1), base + 1), (edge(m, 0, 1), base - 1)],
                inner=D.flesh(sk) | cv.fill)
    return m


def sash(sk, cv, y=(-2.0, 0.2), ch=SECONDARY, tone=4):
    F = D.torso_frame(sk)
    m = F.band(*y) & (cv.slot == 3)
    cv.tone(m, tone, ch=ch)
    cv.tone(m & edge(m, 0, 1), tone - 1, ch=ch)


def tails(sk, cv, at=(-3.2, -0.8), length=6.0, width=1.1, ch=SECONDARY, slot=3, spread=0.5, base=4, gap=1.6, stiff=0.0, marks=None, ends=2):
    """Loose cloth ends that trail behind. marks: tone of a painted band near each end."""
    if D.torso_frame(sk).o[1] > 41:                                # near the floor they only just lie down
        length *= 0.6
    for k, (dy, cut) in enumerate(((0.0, 0.8), (gap, -0.8))[:ends]):
        c = Cloth(sk, length - 1.4 * k, width, spread, (at[0] + 0.5 * k, at[1] + dy), ((0, cut), (1, -cut)), n=6,
                  stiff=stiff + 0.4 * k)
        m = c.mask
        with cv.channel(ch):
            cv.part(m, slot, base - k, [(c.strip(-0.1, 0.4), base + 1 - k)], inner=cv.fill)
            if marks:
                cv.tone(c.strip(-0.3, 1.3, 0.62, 0.8) & m, marks, ch=TRIM)


def dots(cv, pts, t=6, ch=TRIM, glow=None, slot=3):
    """Single pixels (buttons, rivets) at world points, only on what is drawn in `slot`."""
    m = D.none()
    for x, y in pts:
        x, y = int(math.floor(x)), int(math.floor(y))
        if 0 <= x < D.W and 0 <= y < D.H:
            m[y, x] = True
    cv.tone(m & (cv.slot == slot), t, ch=ch, glow=glow)


RAGS = ((0.0, 1.6), (0.24, -1.8), (0.42, 1.4), (0.62, -2.0), (0.82, 1.2), (1.0, -1.0))


# --- the pieces ------------------------------------------------------------------------------
def wraith_robe(sk, cv):
    """A burnt robe: long rags whose edges still glow."""
    g = Gown(sk, 9.2, 1.6, cut=RAGS)
    bell(sk, cv, False, 3.4)
    m = coat(sk, cv, g)
    s = bell(sk, cv, True, 3.6)
    ember = g.rim(1, m)
    cv.tone(R.dilate(ember) & g.strip(-1, 2, 0.5) & (cv.slot == 3), 2)
    cv.tone(ember & (cv.slot == 3), 6, ch=TRIM, glow=True)
    _, el, hd = D.arm(sk, True)
    if hd[1] > sk.sh_f[1] + 3:
        cv.tone(edge(s, 0, 1) & ~D.cap(sk.sh_f, el, 2.0), 6, ch=TRIM, glow=True)
    cowl(sk, cv, big=0.7)


def delver_vest(sk, cv):
    """Three fat padded rolls and a broad strap over the shoulder."""
    F = D.torso_frame(sk)
    with cv.channel(SECONDARY):
        G.far_sleeve(sk, cv, 0.75, 2.0)
    rolls = (-5.0, -1.9, 1.2)
    m = D.torso_mask(sk, 0.0, hem=1.6)
    for y in rolls:
        m |= F.taper((-3.8, y), (3.2, y), 1.7, 1.6)
    planes = [(F.band(y - 1.8, y - 0.7), 5) for y in rolls] + [(F.band(y + 0.8, y + 1.7, -9, 9), 2) for y in rolls[:2]]
    cv.part(R.clean(m), 3, 4, planes + [(F.band(1.9, 4), 3)], inner=D.flesh(sk) | cv.fill)
    cv.tone(F.line((1.0, -7.6), (-5.0, 0.4)) & (cv.slot == 3), 4, ch=TRIM)
    with cv.channel(SECONDARY):
        G.near_sleeve(sk, cv, 0.8, 2.1)
    drape(sk, cv, [(-4.6, -8.0), (3.6, -8.4), (4.4, -6.6), (2.0, -5.6), (-2.0, -5.4), (-4.8, -6.0)], PRIMARY, 4)


LEAF = [(-0.7, -0.6), (0.7, -0.6), (1.5, 1.4), (1.0, 2.6), (0.0, 4.0), (-1.0, 2.6), (-1.5, 1.4)]


def leaves(sk, cv, spots, ch=SECONDARY, slot=5):
    """Big pointed leaves with a midrib: (x, y, turn, scale, tone) in the torso frame."""
    F = D.torso_frame(sk)
    for x, y, turn, s, t in spots:
        f = D.Frame(F.p(x, y), F.deg + turn)
        m = f.poly([(px * s, py * s) for px, py in LEAF])
        m = over(sk, m) if slot == 5 else R.clean(m)
        with cv.channel(ch):
            cv.part(m, slot, t, [(f.band(-9, 9, 0.3, 9), min(5, t + 1))],
                    inner=D.flesh(sk) | cv.fill)


def leaf_poncho(sk, cv):
    """A cape of large overlapping leaves over a straw tunic."""
    g = Gown(sk, 5.4, 1.2, cut=RAGS)
    G.far_sleeve(sk, cv, 1.0, 2.0)
    leaves(sk, cv, [(3.2, -6.6, -38, 1.25, 3)], slot=1)
    m = coat(sk, cv, g)
    for t in (0.2, 0.45, 0.7):
        cv.tone(g.line(t, 0.25) & m, 3)
    G.near_sleeve(sk, cv, 1.1, 2.0)
    leaves(sk, cv, [(-3.4, -6.6, 40, 1.7, 3), (2.4, -6.6, -34, 1.6, 4), (-0.6, -6.4, 6, 1.85, 4)])
    drape(sk, cv, [(-4.2, -8.0), (3.4, -8.4), (4.0, -6.6), (0, -5.6), (-4.2, -6.0)], SECONDARY, 4)
    F = D.torso_frame(sk)
    m = over(sk, F.ell(3.2, -5.9, 1.2, 1.2))
    cv.tone(m, 5, ch=TRIM)


def oilskin(sk, cv):
    """A stiff, shining rain coat with a storm cape and toggles."""
    F = D.torso_frame(sk)
    g = Gown(sk, 8.4, 2.2, swing=0.75)
    G.far_sleeve(sk, cv, 1.8, 2.2, 2.5)
    m = coat(sk, cv, g, 0.9)
    cv.tone(g.strip(0.3, 0.44, 0.25, 0.85) & m, 6)
    cv.tone(g.rim(1, m), 3)
    cv.tone(g.line(0.78, 0.0) & m, 2)
    dots(cv, [q for l in (0.4, 0.7) for q in (g.at(0.86, l), g.at(0.96, l))])
    G.near_sleeve(sk, cv, 1.75, 2.2, 2.5, cuff=3)
    cape = [(-5.8, -7.4), (-2, -8.8), (3.4, -8.4), (5.6, -5.4), (4.8, -3.2), (0.6, -2.0), (-3.6, -2.0), (-6.6, -3.0)]
    c = drape(sk, cv, cape, PRIMARY, 5)
    cv.tone(edge(c, 0, 1), 3)
    stand_collar(sk, cv, TRIM, 1.6, 1.4, 4)


def patchwork(sk, cv):
    """Sewn together from big mismatched squares."""
    F = D.torso_frame(sk)
    g = Gown(sk, 5.6, 1.1, cut=((0.0, 0.9), (0.24, 0.9), (0.25, -0.9), (0.5, -0.9), (0.51, 1.0), (0.76, 1.0), (0.77, -0.4), (1.0, -0.4)))
    G.far_sleeve(sk, cv, 1.75)
    m = coat(sk, cv, g)

    def patch(mask, t, ch):
        mask = mask & m
        cv.tone(mask, t, ch=ch)
        cv.tone(mask & (edge(mask, 0, -1)), min(6, t + 1), ch=ch)

    patch(g.strip(-0.6, 0.27, 0.35), 4, SECONDARY)
    patch(g.strip(0.27, 0.52, 0.35), 5, PRIMARY)
    patch(g.strip(0.52, 0.78, 0.35), 3, TRIM)
    patch(g.strip(0.78, 1.6, 0.35), 4, SECONDARY)
    patch(F.band(-7.5, -4.2, 1.4, 9), 4, SECONDARY)
    patch(F.band(-4.6, -1.6, -9, -1.4), 4, TRIM)
    for t in (0.27, 0.52, 0.78):
        cv.tone(g.line(t, 0.35) & m, 2)
    cv.tone(F.band(-1.7, -0.7) & m, 2, ch=TRIM)
    s = G.near_sleeve(sk, cv, 1.75, 2.0)
    sh, el, hd = D.arm(sk, True)
    sq = D.cap(lerp(sh, el, 0.55), lerp(el, hd, 0.05), 2.2) & s
    cv.tone(sq, 4, ch=SECONDARY)
    cv.tone(sq & edge(sq, 0, -1), 5, ch=SECONDARY)
    cv.tone(s & D.disc(lerp(el, hd, 0.75), 1.5), 4, ch=TRIM)
    drape(sk, cv, [(-4.4, -8.0), (3.4, -8.4), (4.2, -6.4), (2.6, -5.2), (-1.0, -5.8), (-4.6, -5.4)], PRIMARY, 5)


def cook_apron(sk, cv):
    """A bright bib apron over a white shirt, tied with a big bow at the back."""
    F = D.torso_frame(sk)
    g = Gown(sk, 4.2, 0.6)
    ap = Gown(sk, 6.6, 1.0, waist=3.9)
    G.far_sleeve(sk, cv, 1.0, 2.0)
    tails(sk, cv, (-3.6, 0.8), 6.0, 1.1, spread=0.2, ends=1)
    m = coat(sk, cv, g)
    bib = D.torso_mask(sk, 0.9) & F.poly([(0.0, -5.8), (9, -5.8), (9, 1), (-1.0, 1)]) | ap.mask & ap.strip(0.36, 1.6)
    with cv.channel(SECONDARY):
        cv.part(R.clean(bib), 3, 4, [(ap.strip(0.72, 1.6, 0.1), 5), (ap.line(0.55, 0.4), 3), (ap.rim(1), 3)], inner=cv.fill)
    cv.tone(F.band(-1.6, -0.6) & (cv.slot == 3), 3, ch=SECONDARY)
    cv.tone(F.line((0.2, -5.6), (-2.6, -7.6)) & m, 3, ch=TRIM)
    with cv.channel(SECONDARY):                                    # the bow
        for q, r in (((-6.2, -3.3), 1.6), ((-6.6, 0.9), 1.5)):
            b = F.taper((-3.6, -0.9), q, 0.8, r)
            cv.part(b, 3, 4, [(edge(b, 0, -1), 5), (edge(b, 0, 1), 3)], inner=D.none())
        kn = F.ell(-3.7, -0.9, 1.2, 1.2)
        cv.part(kn, 3, 5, inner=cv.fill)
    G.near_sleeve(sk, cv, 1.0, 2.1, 2.3, cuff=5)
    drape(sk, cv, [(-3.6, -8.0), (3.0, -8.4), (3.6, -6.8), (1.8, -5.4), (0.4, -6.2), (-3.6, -6.2)], PRIMARY, 5)


def still_coat(sk, cv):
    """An open white coat over a coloured waistcoat, long rubber gloves."""
    F = D.torso_frame(sk)
    g = Gown(sk, 7.6, 1.2, split=True)
    glove(sk, cv, False)
    far_panel(sk, cv, g, 6.6, PRIMARY)
    w = Gown(sk, 4.8, 0.6)
    with cv.channel(SECONDARY):
        cv.part(w.mask, 3, 4, w.light() + [(w.rim(1), 3)], inner=D.flesh(sk))
    m = coat(sk, cv, g)
    vest = F.poly([(1.0, -8), (9, -8), (9, 1.6), (2.0, 1.6), (1.6, -3)]) & m
    cv.tone(vest, 4, ch=SECONDARY)
    cv.tone(vest & edge(vest, -1, 0), 2, ch=SECONDARY)
    cv.tone(F.px((3.0, -4.6), (3.0, -2.6), (3.0, -0.6)) & m, 6, ch=TRIM)
    pk = g.strip(0.22, 0.68, 0.4, 0.54) & m
    cv.tone(pk, 4, ch=TRIM)
    G.near_sleeve(sk, cv, 1.4, 2.0)
    glove(sk, cv, True)
    drape(sk, cv, [(-4.6, -8.2), (3.0, -8.6), (4.2, -6.6), (2.4, -3.4), (0.4, -5.6), (-4.6, -5.6)], PRIMARY, 5)


def cuffed(sk, cv, tone=5, ch=TRIM, r=2.0):
    """The near sleeve with a narrow turned cuff."""
    s = G.near_sleeve(sk, cv, 1.8, r)
    _, el, hd = D.arm(sk, True)
    cv.tone(s & D.disc(lerp(el, hd, 0.85), 2.6) & ~D.disc(lerp(el, hd, 0.2), 2.3), tone, ch=ch)


def glove(sk, cv, front):
    """Sleeve and an elbow-long glove with a wide cuff; the hand stays free."""
    if not front:
        G.far_sleeve(sk, cv, 1.4)
    _, el, hd = D.arm(sk, front)
    m = D.taper(lerp(el, hd, 0.2), lerp(el, hd, 0.75), 2.2, 1.6) & ~D.cap(D.arm(sk, front)[0], el, 1.4) & ~D.disc(hd, 1.2)
    with cv.channel(TRIM):
        cv.part(R.clean(m), 5 if front else 1, 4 if front else 3, [(edge(m, 0, -1), 5 if front else 3)], inner=D.flesh(sk) | cv.fill)


def smith_apron(sk, cv):
    """A slab of hide from chest to shin, riveted and split, on crossed straps."""
    F = D.torso_frame(sk)
    g = Gown(sk, 3.6, 0.5)
    ap = Gown(sk, 8.6, 1.3, swing=0.4, waist=4.2, cut=((0.2, 0.0), (0.68, 0.0), (0.72, -2.4), (0.76, 0.0)))
    G.far_sleeve(sk, cv, 0.7, 2.1)
    m = coat(sk, cv, g, 0.8)
    slab = D.torso_mask(sk, 1.2) & F.poly([(-0.6, -5.9), (9, -5.9), (9, 1), (-1.0, 1)]) | ap.mask & ap.strip(0.2, 1.6)
    with cv.channel(SECONDARY):
        cv.part(R.clean(slab), 3, 4, [(ap.strip(0.78, 1.6, 0.1), 5), (ap.strip(0.0, 0.3), 3), (ap.line(0.72, 0.62), 2)], inner=cv.fill)
    for a, b in (((-5.0, -2.0), (0.4, -7.2)), ((-5.0, -3.0), (-0.6, -7.2)), ((-4.0, -7.2), (0.0, -2.2))):
        cv.tone(F.line(a, b) & m & ~slab, 4, ch=TRIM)
    cv.tone(F.band(-1.8, -0.6) & (cv.slot == 3), 3, ch=TRIM)
    cv.tone(F.px((3.4, -1.2), (2.4, -1.2)) & (cv.slot == 3), 6, ch=TRIM)
    dots(cv, [ap.at(0.32, 0.92), ap.at(0.92, 0.92), F.p(0.4, -4.8), F.p(3.4, -4.8)], 6)
    G.near_sleeve(sk, cv, 0.8, 2.2, cuff=5)


def longcoat(sk, cv):
    """Sweeping tails with a brass hem, two rows of brass buttons, a collar up to the ears."""
    F = D.torso_frame(sk)
    g = Gown(sk, 10.0, 1.2, split=True, swing=1.1)
    G.far_sleeve(sk, cv, 1.8)
    far_panel(sk, cv, g, 8.4)
    m = coat(sk, cv, g, extra=[(g.line(0.3, 0.2), 2)])
    cv.tone(g.rim(2, m), 5, ch=TRIM)
    cv.tone(g.rim(1, m), 4, ch=TRIM)
    G.belt(sk, cv, 2, buckle=0)
    dots(cv, [F.p(x, y) for x in (1.2, 3.4) for y in (-5.4, -3.4)] + [g.at(t, l) for t in (0.62, 0.92) for l in (0.16, 0.38, 0.6)])
    cuffed(sk, cv)
    drape(sk, cv, [(-5.4, -7.2), (3.2, -8.0), (4.4, -6.4), (2.8, -4.6), (-1.0, -4.0), (-5.0, -4.4)], PRIMARY, 4)
    stand_collar(sk, cv, TRIM, 1.8, 1.0)


def brigandine(sk, cv):
    """Rows of riveted plates, red sleeves and one great spiked shoulder."""
    F = D.torso_frame(sk)
    g = Gown(sk, 4.8, 1.0, swing=0.5, cut=((0.0, 0.8), (0.3, 0.8), (0.33, -0.8), (0.36, 0.8), (0.66, 0.8), (0.69, -0.8), (0.72, 0.8), (1, 0.8)))
    with cv.channel(SECONDARY):
        G.far_sleeve(sk, cv, 1.8, 2.0)
    m = coat(sk, cv, g, 0.9)
    for y in (-4.6, -2.6):
        cv.tone(F.band(y - 0.45, y + 0.45) & m, 2)
    for t in (0.34, 0.68):
        cv.tone(g.line(t, 0.25) & m, 2)
    dots(cv, [F.p(x, y) for y in (-5.8, -3.6) for x in (-2.8, 1.2, 3.2)] + [g.at(t, 0.66) for t in (0.14, 0.5, 0.86)], 6, PRIMARY)
    G.belt(sk, cv, 3)
    with cv.channel(SECONDARY):
        G.near_sleeve(sk, cv, 1.8, 2.0)
    _, el, hd = D.arm(sk, True)
    x, y = sk.sh_f
    up = D.Frame((x, y), F.deg)
    sp = over(sk, up.poly([(-1.5, -1.2), (-8.4, 0.9), (-1.5, 3.4)]), False)    # the spike sweeps back
    with cv.channel(TRIM):
        cv.part(sp, 5, 5, [(edge(sp, 0, 1), 3)], inner=cv.fill)
    pl = over(sk, up.ell(-0.2, 1.7, 3.0, 1.7) , False)
    with cv.channel(TRIM):
        cv.part(pl, 5, 4, [(edge(pl, 0, 1), 3)], inner=cv.fill)
    shoulder(sk, cv, 3.2, 2.3, TRIM, 4)
    dots(cv, [(x + 1.4, y + 0.3)], 6, TRIM, slot=5)


def layered_robe(sk, cv):
    """Three tiers of cloth like folded wings, a pale eye-spot on each side."""
    F = D.torso_frame(sk)
    tiers = [Gown(sk, h, f, cut=((0.0, 0.8), (0.5, 0.4), (1.0, 0.0))) for h, f in ((9.4, 2.0), (6.4, 1.7), (3.6, 1.2))]
    bell(sk, cv, False, 3.0, SECONDARY)
    coat(sk, cv, tiers[0])
    cv.tone(tiers[0].rim(1), 5, ch=TRIM)
    for g, ch in ((tiers[1], PRIMARY), (tiers[2], PRIMARY)):
        with cv.channel(ch):
            cv.part(g.mask, 3, 4, [(g.strip(-1, 0.2), 3), (g.strip(0.75, 2), 5)], inner=cv.fill)
        cv.tone(g.rim(1), 5, ch=SECONDARY)
    x, y = (int(math.floor(v)) for v in tiers[1].at(0.26, 0.74))
    dots(cv, [(x, y), (x + 1, y), (x, y + 1), (x + 1, y + 1)], 6)
    m = D.torso_mask(sk, 0.6)
    with cv.channel(SECONDARY):
        cv.part(m, 3, 4, G.light(F, 0)[:2], inner=D.flesh(sk) | cv.fill)
    bell(sk, cv, True, 3.2, SECONDARY)
    drape(sk, cv, [(-6.0, -7.2), (3.2, -8.4), (5.2, -5.2), (2.4, -2.8), (-2.0, -1.8), (-6.6, -2.6)], SECONDARY, 4,
          [(F.line((-5.6, -4.2), (-2.0, -3.4), (2.6, -4.4)), 3)])


def mender_robe(sk, cv):
    """White robe, long blue stole down the front with a glowing cross."""
    F = D.torso_frame(sk)
    g = Gown(sk, 10.0, 1.2)
    bell(sk, cv, False, 2.8)
    m = coat(sk, cv, g)
    st = g.strip(0.5, 1.6) & g.mask | D.torso_mask(sk, 0.7) & F.poly([(0.2, -9), (9, -9), (9, 1), (0.0, 1)])
    with cv.channel(SECONDARY):
        cv.part(R.clean(st), 3, 4, [(g.strip(0.82, 1.6), 5)], inner=cv.fill)
    cv.tone(edge(st, -1, 0) & st, 3, ch=SECONDARY)
    sash(sk, cv, (-1.6, -0.4), SECONDARY, 3)
    x, y = (int(math.floor(v)) for v in g.at(0.72, 0.76))
    dots(cv, [(x, y - 1), (x, y), (x, y + 1), (x - 1, y), (x + 1, y)], 6, TRIM, True)
    tails(sk, cv, (-3.4, -0.6), 5.4, 1.0, spread=0.3, ends=1)
    bell(sk, cv, True, 3.0, lining=4, lining_ch=SECONDARY)
    drape(sk, cv, [(-4.8, -7.8), (3.2, -8.6), (4.8, -6.4), (2.8, -4.4), (0.6, -5.2), (-4.8, -4.8)], PRIMARY, 5)


def map_coat(sk, cv):
    """Travel coat with a wide pale collar and a rolled chart in its great pocket."""
    F = D.torso_frame(sk)
    g = Gown(sk, 7.6, 1.2, split=True)
    G.far_sleeve(sk, cv, 1.8)
    far_panel(sk, cv, g, 6.8)
    m = coat(sk, cv, g)
    f = D.Frame(g.at(0.1, 0.34), F.deg * 0.5 - 52)                  # the chart sticks out behind the elbow
    roll = f.cap((0, 0), (0, -5.0), 1.5)
    with cv.channel(SECONDARY):
        cv.part(roll, 3, 5, [(f.band(-9, 9, -9, -0.4), 4), (f.band(-3.0, -2.0), 3)], inner=cv.fill)
    pk = g.strip(0.06, 0.62, 0.3, 0.74) & g.mask
    cv.part(R.clean(pk), 3, 4, [(edge(pk, 0, 1), 3)], inner=cv.fill)
    cv.tone(pk & edge(pk, 0, -1), 5, ch=TRIM)
    G.belt(sk, cv, 2)
    cuffed(sk, cv)
    drape(sk, cv, [(-6.2, -7.4), (-2, -8.8), (3.4, -8.6), (5.4, -6.4), (3.4, -3.4), (1.0, -5.0), (-2.0, -3.2), (-6.2, -3.4)], SECONDARY, 4,
          [(F.line((-5.0, -4.8), (-2.2, -4.6)), 3)])


def overalls(sk, cv):
    """Baggy blue work overalls: wide straps, a brass-red patch, rolled shirt sleeves."""
    F = D.torso_frame(sk)
    with cv.channel(SECONDARY):
        G.far_sleeve(sk, cv, 1.0, 2.2)
        m = D.torso_mask(sk, 0.6)
        cv.part(m, 3, 4, G.light(F, 0)[:2], inner=D.flesh(sk) | cv.fill)
    pants = F.poly([(-4.4, -2.6), (4.2, -2.6), (4.2, 1.6), (-4.4, 1.6)])
    for front in (False, True):
        hp, kn, _, _ = D.leg(sk, front)
        pants |= D.taper(hp, lerp(hp, kn, 0.75), 2.9, 2.8)
    bib = F.poly([(-0.4, -5.8), (4.6, -5.8), (4.6, -2), (-1.0, -2)]) & D.torso_mask(sk, 1.1)
    pants[GROUND:] = False
    p = R.clean(pants | bib)
    cv.part(p, 3, 4, [(F.poly([(-9, -4), (-2.0, -4), (-2.4, 9), (-9, 9)]), 3), (F.poly([(1.8, -6), (9, -6), (9, 4), (2.4, 4)]), 5),
                      (edge(p, 0, 1), 3)], inner=cv.fill)
    for a, b in (((0.0, -5.4), (-3.8, -7.6)), ((0.0, -4.6), (-4.2, -6.8)), ((-2.6, -2.2), (-2.0, -7.0)), ((-3.6, -2.2), (-3.0, -7.0))):
        cv.tone(F.line(a, b) & (cv.slot == 3) & ~bib, 4, ch=PRIMARY)
    cv.tone(F.band(-2.4, -1.5) & (cv.slot == 3), 2, ch=TRIM)
    cv.tone(F.px((0.4, -5.0), (3.4, -5.0)) & (cv.slot == 3), 6, ch=TRIM)
    c = lerp(sk.hip_f, sk.knee_f, 0.5)
    pt = D.disc(c, 1.7, 1.5) & p
    cv.tone(pt, 4, ch=SECONDARY)
    cv.tone(edge(pt, 0, -1) & pt, 5, ch=SECONDARY)
    with cv.channel(SECONDARY):
        G.near_sleeve(sk, cv, 1.0, 2.2, 2.4, cuff=5)
        drape(sk, cv, [(-3.8, -8.0), (3.0, -8.4), (3.8, -6.8), (1.8, -5.6), (-3.8, -5.9)], SECONDARY, 5)


def acrobat_wrap(sk, cv):
    """A short crossed wrap and a huge sash knot with two flying ends."""
    F = D.torso_frame(sk)
    G.far_sleeve(sk, cv, 0.45, 2.0)
    tails(sk, cv, (-3.8, -0.6), 11.0, 1.5, spread=0.9, gap=0.6, marks=5)
    m = D.torso_mask(sk, 0.4, hem=1.4)
    cv.part(m, 3, 4, G.light(F, 0)[:2], inner=D.flesh(sk) | cv.fill)
    cv.tone(F.line((3.6, -6.8), (-3.4, -2.6)) & m, 2)
    cv.tone(F.line((3.8, -5.8), (-3.0, -1.8)) & m, 5)
    sash(sk, cv, (-2.6, 1.0), SECONDARY, 4)
    cv.tone(F.band(-1.4, -0.6) & m, 3, ch=SECONDARY)
    kn = F.ell(-4.2, -0.8, 1.9, 1.8)
    with cv.channel(SECONDARY):
        cv.part(kn, 3, 5, [(edge(kn, 0, 1) | edge(kn, -1, 0), 3)], inner=cv.fill)
    s = G.near_sleeve(sk, cv, 0.5, 2.1)
    cv.tone(s & edge(s, 0, 1), 5, ch=TRIM)
    drape(sk, cv, [(-3.4, -7.9), (2.8, -8.2), (3.6, -6.9), (0.6, -5.6), (-3.4, -6.2)], TRIM, 4)


def bark_cuirass(sk, cv):
    """Split slabs of bark that end in points, with moss domes and a broken branch on the shoulders."""
    F = D.torso_frame(sk)
    G.far_sleeve(sk, cv, 0.65, 2.0)
    far = D.disc(sk.sh_b, 2.6, 2.1)
    with cv.channel(SECONDARY):
        cv.part(far, 1, 3, inner=D.flesh(sk))
    cv.part(D.torso_mask(sk, 0.8), 3, 3, inner=D.flesh(sk) | cv.fill)
    for pts, t in ((((-5.0, -7), (-1.6, -7.4), (-1.4, 2.0), (-4.2, 5.0), (-5.6, 1.6)), 3), (((2.2, -7.4), (4.8, -5.8), (4.6, 1.0), (4.4, 4.4), (1.8, 1.8)), 5),
                   (((-1.8, -7.5), (2.8, -7.5), (2.8, 1.6), (0.9, 5.2), (-1.8, 1.8)), 4)):
        s = F.poly(pts)
        cv.part(s, 3, t, [(edge(s, -1, 0), max(3, t - 1)), (edge(s, 0, 1), t - 1)], inner=cv.fill)
    cv.tone(F.line((-3.6, -4.6), (-3.4, -2.4)) & (cv.slot == 3), 2)
    G.belt(sk, cv, 3)
    G.near_sleeve(sk, cv, 0.7, 2.1)
    x, y = sk.sh_f
    tw = D.Frame((x - 1.4, y), F.deg)
    twig = over(sk, tw.taper((0, 0), (-6.2, 0.2), 1.2, 0.8) | tw.taper((-3.4, 0.2), (-5.0, 3.0), 0.8, 0.7), False)
    cv.part(twig, 5, 4, [(edge(twig, 0, 1), 3)], inner=cv.fill)
    moss = shoulder(sk, cv, 3.1, 2.4, SECONDARY, 4)
    cv.tone(moss & (D.disc((x - 1.2, y + 1.4), 0.9) | D.disc((x + 1.6, y + 0.8), 0.9)), 2, ch=SECONDARY)


def ember_mantle(sk, cv):
    """A flame-cut shoulder mantle over a dark robe with a band of burning runes."""
    F = D.torso_frame(sk)
    g = Gown(sk, 7.0, 1.6)
    bell(sk, cv, False, 2.8)
    m = coat(sk, cv, g)
    cv.tone(g.strip(-0.6, 1.6, 0.46) & m, 2)
    cv.tone(g.rim(1, m), 4, ch=TRIM)
    for t in (0.16, 0.5, 0.84):
        a = g.at(t, 0.56)
        rune = [a, (a[0], a[1] + 1), (a[0], a[1] + 2), (a[0] + 1, a[1] + 2 * (t == 0.5))]
        dots(cv, rune, 6, TRIM, True)
    bell(sk, cv, True, 3.0, lining=4, lining_ch=TRIM)
    c = drape(sk, cv, [(-6.4, -7.0), (-2, -8.8), (3.4, -8.4), (5.6, -6.0), (6.2, -2.6), (3.0, -4.4), (0.6, 0.0), (-1.8, -3.8), (-7.6, 0.2)], SECONDARY, 4)
    cv.tone(edge(c, 0, 1), 5, ch=SECONDARY)
    cv.tone(F.line((-6, -5.2), (-1, -4.6), (4.6, -5.8)) & c, 2, ch=SECONDARY)


def festival_shirt(sk, cv):
    """Balloon sleeves with ribbon bands, a ruffled collar and a hem of bunting."""
    F = D.torso_frame(sk)
    teeth = 4
    g = Gown(sk, 4.4, 1.2, cut=[((i + d) / teeth, k) for i in range(teeth) for d, k in ((0.08, -1.0), (0.5, 1.6), (0.92, -1.0))])
    puff(sk, cv, False)
    m = coat(sk, cv, g)
    for i in range(teeth):                                         # bunting along the hem
        flag = g.strip(i / teeth if i else -0.6, (i + 1) / teeth if i < teeth - 1 else 1.6, 0.62) & m
        cv.tone(flag, 5, ch=TRIM if i % 2 else SECONDARY)
    cv.tone(g.strip(-0.6, 1.6, 0.5, 0.62) & m, 2)
    dots(cv, [F.p(3.0, y) for y in (-5.0, -3.2)])
    puff(sk, cv, True)
    drape(sk, cv, [(-5.2, -7.0), (-2.4, -8.6), (3.2, -8.6), (5.2, -6.6), (3.6, -4.8), (2.4, -5.8), (0.8, -4.2), (-0.8, -5.6), (-2.6, -4.2), (-4.0, -5.4)],
          SECONDARY, 5, [(F.line((-3.6, -6.4), (3.4, -6.8)), 3)])


def puff(sk, cv, front):
    sh, el, hd = D.arm(sk, front)
    slot, base = (5, 4) if front else (1, 3)
    low = D.cap(lerp(sh, el, 0.6), lerp(el, hd, 0.2), 1.9)
    m = D.disc(lerp(sh, el, 0.5), 3.3, 3.0) | D.cap(sh, el, 1.9)
    bare = D.cap(lerp(el, hd, 0.45), hd, 1.6)
    if sk.pose.draw is not None:                                   # a drawing arm folds back over its own shoulder
        bare &= ~D.cap(sh, lerp(sh, el, 0.9), 1.6)
    m &= ~bare
    band = low & D.disc(lerp(el, hd, 0.1), 2.3) & ~D.disc(lerp(sh, el, 0.4), 2.2)
    with cv.channel(SECONDARY):
        cv.part(low, slot, base + 1, inner=D.flesh(sk) | cv.fill)
    top = edge(m, 0, -1)
    m2 = R.clean(m & ~band)
    cv.part(m2, slot, base, [(top | R.shift(top, 0, 1), base + 1), (edge(m2, 0, 1), base - 1)], inner=D.flesh(sk) | cv.fill)
    f = D.Frame(sh, -_angle(sh, el))
    for x in (-2.0, 1.2):                                          # ribbons down the balloon
        cv.tone(f.band(-9, 9, x - 0.5, x + 0.6) & m2, base + 1, ch=SECONDARY)


def wind_wrap(sk, cv):
    """Bands of cloth wound around the chest, a wound scarf, and strings of prayer cloth in the wind."""
    F = D.torso_frame(sk)
    g = Gown(sk, 5.8, 1.3, cut=((0.0, 2.0), (0.3, 0.6), (0.6, -0.8), (1.0, -2.2)), swing=1.25)
    streamers(sk, cv)
    with cv.channel(SECONDARY):
        G.far_sleeve(sk, cv, 1.8)
    m = coat(sk, cv, g)
    with cv.channel(SECONDARY):                                    # the second, shorter layer, cut the other way
        g2 = Gown(sk, 3.8, 1.2, cut=((0.0, 1.8), (0.5, 0.0), (1.0, -1.6)), swing=1.1)
        cv.part(g2.mask, 3, 4, g2.light(), inner=cv.fill)
    t = D.torso_mask(sk, 0.7)
    cv.part(t, 3, 4, G.light(F, 0)[:2], inner=D.flesh(sk) | cv.fill)
    for y in (-4.6, -1.8):
        cv.tone(F.line((-5, y + 1.6), (5, y - 1.8)) & t, 2)
    sash(sk, cv, (-1.6, 0.4), SECONDARY, 5)
    with cv.channel(SECONDARY):
        s = G.near_sleeve(sk, cv, 1.8, 2.0)
    sh, el, hd = D.arm(sk, True)
    cv.tone(s & D.disc(lerp(el, hd, 0.75), 2.3) & ~D.disc(lerp(el, hd, 0.05), 2.2), 5, ch=PRIMARY)   # wound wrists
    cowl(sk, cv, SECONDARY, 0.5)
    cv.tone(F.line((-5.6, -6.8), (-0.6, -6.6), (4.4, -7.4)) & (cv.slot == 5) & ~D.cap(sh, el, 0.5), 5, ch=TRIM)


def streamers(sk, cv):
    """Two cords of square prayer cloths from the nape, tossed by the wind."""
    F = D.torso_frame(sk)
    flow, lift = sk.pose.cape, sk.pose.cape_lift
    for k, (at, n, a0) in enumerate((((-3.6, -1.6), 3, 26), ((-3.2, -5.6), 4, 52))):
        q = [F.p(*at)]
        for i in range(n):
            a = -max(4, a0 + 34 * flow + 24 * lift - (1 - flow) * 11 * i + (14 if i % 2 else -4) * flow)
            x, y = _walk(q[-1], (a, 3.6))[-1]
            q.append((x, min(y, 44.6)))
        ends = [[(x - 1.4 * (1 - flow), y - 1.5 * flow), (x + 1.4 * (1 - flow), y + 1.5 * flow)] for x, y in q]
        cloths = [D.poly([ends[i][0], ends[i + 1][0], ends[i + 1][1], ends[i][1]]) for i in range(n)]
        m = D.none()
        for c in cloths:
            m |= c
        cv.part(R.clean(m), 3, 4, inner=cv.fill)
        for i, c in enumerate(cloths):
            ch = (TRIM, SECONDARY, PRIMARY)[(i + k) % 3]
            c = c & m
            cv.tone(c, 5 if ch != SECONDARY else 4, ch=ch)
            cv.tone(edge(c, 0, 1) & edge(m, 0, 1), 3, ch=ch)


def gill_mantle(sk, cv):
    """The hide of a deep ray: a hanging mantle with fins, rows of glowing gill slits, a deep cowl."""
    F = D.torso_frame(sk)
    g = Gown(sk, 8.2, 1.7, cut=((-0.15, 1.6), (0.25, -0.2), (0.75, -0.2), (1.1, 1.4)))
    bell(sk, cv, False, 3.4)
    m = coat(sk, cv, g)
    cv.tone(g.rim(1, m), 5, ch=TRIM)
    slits(cv, [(g.at(t, 0.34), g.at(t - 0.07, 0.76)) for t in (0.18, 0.42, 0.66, 0.9)], 3)
    bell(sk, cv, True, 3.6, lining=5, lining_ch=TRIM)
    drape(sk, cv, [(-6.8, -6.8), (-2, -8.8), (3.4, -8.4), (5.6, -5.0), (4.4, -2.6), (0.4, -1.4), (-3.6, -1.6), (-8.0, -0.6)], PRIMARY, 4)
    slits(cv, [(F.p(x, -5.0), F.p(x - 0.8, -2.2)) for x in (-5.0, -2.4, 0.2, 2.8)], 5)
    cowl(sk, cv, SECONDARY, 0.9)


def slits(cv, pairs, slot):
    """Glowing gill slits: a bright line with a dark lip behind it."""
    for a, b in pairs:
        s = D.line(a, b) & (cv.slot == slot) & cv.fill
        cv.tone(R.shift(s, -1, 0) & (cv.slot == slot), 2)
        cv.tone(s, 6, ch=TRIM, glow=True)


def sounded_coat(sk, cv):
    """A diver's greatcoat: pale cowl and lining, wide sleeves, sash, and the glowing sounding line
    that runs down the front edge past its fathom marks to the lead."""
    F = D.torso_frame(sk)
    g = Gown(sk, 10.0, 1.6, split=True, swing=1.05, cut=((0.0, 0.8), (0.5, 0.2), (1.0, 0.2)))
    bell(sk, cv, False, 3.6, lining=4, lining_ch=SECONDARY)
    far_panel(sk, cv, g, 8.6)
    tails(sk, cv, (-3.6, -0.6), 6.4, 1.0, spread=0.4)
    m = coat(sk, cv, g, 0.7)
    cv.tone(g.rim(1, m), 5, ch=SECONDARY)
    sash(sk, cv, (-2.0, 0.0), SECONDARY, 5)
    ln = (F.line((2.4, -7.0), (3.0, -1.4)) | g.line(0.62, 0.0, 0.84, 0.5)) & (cv.slot == 3)
    cv.tone(R.shift(ln, -1, 0) & m, 2)
    for l in (0.14, 0.42):
        x, y = g.at(0.6 - 0.14 * l, l)
        dots(cv, [(x - 1, y), (x - 2, y), (x + 1, y)], 5, TRIM, True)
    cv.tone(ln, 6, ch=TRIM, glow=True)
    cv.tone(D.disc(g.at(0.5, 0.82), 1.35) & m, 6, ch=TRIM, glow=True)
    bell(sk, cv, True, 2.3, lining=5, lining_ch=SECONDARY)
    cowl(sk, cv, SECONDARY, 0.8)


def gloamwalker(sk, cv):
    """A close dusk coat with a dagger-pointed hem, a tall collar and a glowing seal and seam."""
    F = D.torso_frame(sk)
    g = Gown(sk, 7.2, 1.3, cut=((0.0, 2.2), (0.24, -0.8), (0.5, 1.6), (0.76, -1.4), (1.0, 1.4)), swing=1.1)
    G.far_sleeve(sk, cv, 1.8)
    m = coat(sk, cv, g, 0.6, extra=[(g.line(0.24, 0.4), 2)])
    cv.tone(g.rim(1, m), 5, ch=SECONDARY)
    G.belt(sk, cv, 4, TRIM, buckle=0)
    ln = (F.line((2.6, -7.0), (3.0, -1.8)) | g.line(0.72, 0.05, 1.0)) & (cv.slot == 3)
    cv.tone(R.shift(ln, -1, 0) & m, 2)
    cv.tone(ln, 6, ch=TRIM, glow=True)
    cuffed(sk, cv)
    drape(sk, cv, [(-5.8, -7.0), (3.2, -8.0), (4.8, -5.4), (1.0, -4.2), (-3.0, -0.6), (-6.4, -3.2)], PRIMARY, 4)
    seal = over(sk, F.ell(-3.2, -4.4, 1.5, 1.5))
    cv.tone(seal, 6, ch=TRIM, glow=True)
    stand_collar(sk, cv, TRIM, 3.0, 1.8, 5)


TOP = [
    ("Ashen Wraith Robe", wraith_robe, 1.6),
    ("Delver's Padded Vest", delver_vest, 0.65),
    ("Forager's Leaf Poncho", leaf_poncho, 1.0),
    ("Angler's Oilskin", oilskin, 1.75),
    ("Scrounger's Patchwork", patchwork, 1.75),
    ("Cook's Apron", cook_apron, 1.0),
    ("Stillworker's Coat", still_coat, 1.75),
    ("Smith's Leather Apron", smith_apron, 0.65),
    ("Lamplighter Longcoat", longcoat, 1.75),
    ("Warden Brigandine", brigandine, 1.75),
    ("Wanderer's Layered Robe", layered_robe, 1.6),
    ("Mender's Robe", mender_robe, 1.6),
    ("Cartographer's Coat", map_coat, 1.75),
    ("Foundry Overalls", overalls, 1.0),
    ("Acrobat's Wrap", acrobat_wrap, 0.45),
    ("Barkhide Cuirass", bark_cuirass, 0.65),
    ("Emberlore Mantle", ember_mantle, 1.6),
    ("Festival Shirt", festival_shirt, 1.0),
    ("Windwarden Wrap", wind_wrap, 1.75),
    ("Gill-Light Mantle", gill_mantle, 1.6),
    ("Deep-Sounded Coat", sounded_coat, 1.6),
    ("Gloamwalker Coat", gloamwalker, 1.75),
]
