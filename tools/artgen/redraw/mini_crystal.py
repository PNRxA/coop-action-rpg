"""The mini-bosses of the Crystal Caverns: Sevenfold (seven blades of glass on one hinge)."""
from __future__ import annotations

import math

import artkit as K

from .mini_crystal_kit import (BLUE, C, FAR, FROST, INK, QUARTZ, ROSE, E_D, BEAT, G_C, G_D, G_M, G_W, ik, glow_overlay, local, pol, rows)

# --- Sevenfold (64x64, anchor 28, box 18x44) ----------------------------------------------------


def _face(p, x, y, deg, hot, eye):
    """A narrow face seen in three facets: one eye, three times."""
    q = local((x, y), deg)
    m = p.poly(q((-4.2, -5.0), (0.8, -7.2), (5.2, -4.6), (4.8, 0.5), (2.0, 9.4), (-2.2, 2.6)))
    p.ring(m, INK)
    p.put(m, QUARTZ[5])
    p.put(p.poly(q((-6, -9), (-1.2, -9), (-0.6, 3), (1.4, 9), (-6, 9))) & m, QUARTZ[3])
    p.put(p.poly(q((3.0, -9), (9, -9), (9, 9), (1.4, 9), (3.4, 1))) & m, QUARTZ[6])
    p.put(p.line(*q((2.0, 3.4), (3.6, 3.0))) & m, QUARTZ[3])
    for u in (-2.6, 0.5, 3.6):
        e = q((u, -1.4))[0]
        ex, ey = math.floor(e[0]), math.floor(e[1])
        if eye == "x":
            p.put(p.rect(ex, ey, ex, ey + 1), INK)
        else:
            p.put(p.rect(ex, ey - 1, ex, ey + 2) & m, QUARTZ[1])
            p.eye(ex, ey, 0.6 if hot >= 1 else hot, shut=eye == "shut")
            if hot >= 1:
                p.put(p.rect(ex, ey, ex, ey + 1), (255, 244, 184, 255))


def _arm(p, sh, el, ang, ln, far=False, bow=1.0):
    """A thin rod and the long straight blade folded on its end."""
    p.limb(sh, el, 1.5, 1.2, FAR if far else BLUE)
    tip = pol(el, ang, ln)
    p.shard(pol(el, ang + 180, 3), tip, (1.0, 3.1, 2.6, 1.9, 0.2), FAR if far else FROST, bow=bow, lean=0.25, cut=None if far else (0.52, 0.12))
    p.ball(el[0], el[1], 1.7, 1.7, FAR if far else ROSE)


LEG = (1.4, 3.6, 2.6, 1.8, 0.9, 0.2)


def sevenfold(x=28.0, hip=(0.0, -24.0), lean=3.0, th=15.0, feet=((-7.0, 0.0), (6.0, 0.0)), bows=(1.0, -1.0), tail=(226, 19), crest=(140, 18),
              near=((10, -4), -80, 25), far=((13, -7), -68, 23), abow=(1.0, 1.0), head=(2.5, -4.0, 0.0), hot=0.0, eye="open", fan=0.0, tag="sevenfold", extra=None):
    """near / far arm: (elbow from the shoulder, direction of the blade, its length); tail, crest: (direction, length);
    fan: how far the back blades are spread behind it."""
    p = C(64, 64)
    fl = 63.0
    hp = (x + hip[0], fl + hip[1])
    nk = (hp[0] + lean, hp[1] - th)
    sh = (nk[0] - 0.5, nk[1] + 4.0)
    hd = (nk[0] + head[0], nk[1] + head[1])
    _arm(p, (sh[0] + 1.5, sh[1]), (sh[0] + far[0][0], sh[1] + far[0][1]), far[1], far[2], True, abow[1])
    ft = (x + feet[1][0], fl + feet[1][1])
    p.shard((hp[0] + 1.5, hp[1] - 2), ft, tuple(w * 0.9 for w in LEG), FAR, bow=bows[1])
    p.shard((hp[0], hp[1] - 1), pol(hp, *tail), (1.2, 3.2, 2.6, 1.6, 0.2), BLUE, bow=-1, cut=(0.45, 0.14))
    if fan:
        for k, a in enumerate((178, 156)):
            p.shard(pol(sh, a, 1), pol(sh, a - 4, fan * (1 - 0.06 * k)), (0.8, 2.6, 1.8, 0.2), BLUE if k else FAR)
    c0 = (hd[0] - 0.5, hd[1] - 2.5)
    p.shard(c0, pol(c0, *crest), (1.6, 2.5, 1.7, 0.2), BLUE, bow=0.8)
    ft = (x + feet[0][0], fl + feet[0][1])
    p.shard((hp[0] - 0.5, hp[1] - 2), ft, LEG, FROST, bow=bows[0], cut=(0.42, 0.10))
    # the body: a long kite, widest at the shoulders, its waist no wider than the pin
    p.shard((nk[0] + 0.8, nk[1] - 1), (hp[0] + 0.2, hp[1] + 5), (1.6, 6.8, 5.6, 4.0, 2.6, 0.4), BLUE, lean=0.15, glint=0.0, cut=(0.30, 0.16))
    p.ball(hp[0], hp[1] - 0.5, 2.3, 2.3, ROSE)
    _face(p, hd[0], hd[1], head[2], hot, eye)
    _arm(p, sh, (sh[0] + near[0][0], sh[1] + near[0][1]), near[1], near[2], False, abow[0])
    if extra:
        extra(p)
    return p.done(True, tag)


# how the seven blades fall: (foot, direction of the point, length, half-width, ramp) -> (foot, direction)
_FALL = (((38, 40), -40, 23, 3.0, FAR, (53, 60), 168), ((29, 44), -70, 23, 3.3, FAR, (33, 60), 10), ((24, 44), 216, 19, 3.0, BLUE, (21, 61), 172),
         ((28, 45), 78, 20, 5.6, BLUE, (24, 59), 20), ((30, 26), 120, 17, 2.4, BLUE, (45, 61), 62), ((26, 44), -108, 23, 3.5, FROST, (17, 61), 118),
         ((37, 36), -56, 25, 3.0, FROST, (31, 60), 4))


def _broken(k, face):
    """Frame k of the seven blades coming off their pin; `face`: where the face is (x, y, turn)."""
    t = (0.22, 0.55, 0.86, 1.0)[k]
    p = C(64, 64)
    for (ax, ay), a0, ln, w, r, (bx, by), a1 in _FALL:
        g = t ** 1.6
        o = (ax + (bx - ax) * t, ay + (by - ay) * g - 7 * K.sin(math.pi * t))
        a = a0 + ((a1 - a0 + 180) % 360 - 180) * t
        p.shard(pol(o, a + 180, 2), pol(o, a, ln - 3 * t), (w * 0.4, w, w * 0.8, w * 0.5, 0.2), r, cut=(0.4, 0.12))
    pin = (28 + 2 * t, 40 + 20.5 * t ** 1.6)
    p.ball(pin[0], pin[1], 2.2, 2.2, ROSE)
    _face(p, *face, 0, "x")
    if k == 0:
        p.chips(30, 40, 7, 20, 22, FROST, 3)
    return p


def splinter(x=28.0, w=1.0, h=46.0, glint=0.0, peep=False, open_=0.0, tag="sevenfold.splinter"):
    """Folded shut: seven blades on top of each other, one splinter of rock glass."""
    p = C(64, 64)
    fl = 63.0
    for k, (dx, top, ww, r) in enumerate(((-6.0, 0.66, 3.4, FAR), (5.6, 0.60, 3.2, FAR), (-3.0, 0.86, 3.8, BLUE), (3.4, 0.82, 3.6, BLUE), (0.0, 1.0, 4.4, FROST),
                                          (-4.0, 0.44, 2.8, FROST), (4.4, 0.36, 2.6, FROST))):
        s = 1 if dx > 0 else -1 if dx < 0 else 0
        p.shard((x + dx * w * 0.75, fl), (x + dx * w + s * open_ * (9 if k < 4 else 5), fl - h * top + abs(s) * open_ * 4), tuple(q * max(w, 0.35) for q in (ww * 0.8, ww, ww * 0.9, ww * 0.6, 0.3)), r,
                cut=(0.55, 0.10) if r is FROST and w > 0.6 else None)
    if peep:
        p.put(p.rect(x, fl - h * 0.62, x, fl - h * 0.62 + 1), E_D if peep == "shut" else (242, 140, 53, 255))
    if glint:
        c = (math.floor(x + 1), math.floor(fl - h * glint))
        for k in range(1, 4):
            p.put(p.px(c[0] - k, c[1]) | p.px(c[0] + k, c[1]) | p.px(c[0], c[1] - k) | p.px(c[0], c[1] + k), (162, 244, 230, 255))
        p.put(p.px(*c), (237, 255, 244, 255))
    return p.done(True, tag)


def sevenfold_frames():
    B = sevenfold
    s4 = BEAT
    rest = [splinter(peep="shut"), splinter(peep="shut"), splinter(peep="shut", h=46.8), splinter(peep="shut", h=46.8)]
    idle = [B(hip=(0, -24 + s4[f] * 0.5), near=((10, -4 + s4[f] * 0.4), -80 - s4[f] * 2, 25), far=((13, -7 + s4[f] * 0.3), -68 + s4[f] * 2, 23),
              crest=(140 + s4[f] * 2, 18), tail=(226 + s4[f] * 2, 19), head=(2.5, -4 + (0, 0, 0.6, 0.6)[f], 0)) for f in range(4)]
    walk = []
    for f in range(6):
        a = 2 * math.pi * f / 6
        ft = [(K.cos(a + d) * 9, -max(0.0, K.sin(a + d)) * 5) for d in (0, math.pi)]
        walk.append(B(hip=(0, -24 + abs(K.cos(a)) * 1.4), lean=5, feet=ft, near=((10, -4 + K.cos(a)), -74 + 6 * K.cos(a), 25), far=((13, -7 - K.cos(a)), -62 - 6 * K.cos(a), 23),
                      crest=(146 + 3 * K.sin(a), 18), tail=(218 + 5 * K.sin(a), 19)))
    aw = [B(x=28, hip=(-1, -23), lean=0, near=((7, -7), 40, 21), far=((10, -8), 10, 21), hot=0.4),
          B(x=28, hip=(-2, -20), lean=-2, feet=((-9, 0), (9, 0)), near=((-3, -9), 104, 23), far=((8, -8), 60, 19), crest=(158, 16), head=(3.5, -3, -6), hot=0.6),
          B(x=29, hip=(-2, -18), lean=-3, feet=((-11, 0), (12, 0)), near=((-7, -7), 142, 26), far=((5, -10), 116, 19), crest=(176, 15), tail=(204, 19), head=(4.5, -2.5, -8), hot=1.0)]
    at = [B(x=15, hip=(6, -16), lean=10, th=12, feet=((-12, 0), (20, 0)), bows=(1, -2), near=((8, 1), -10, 25), far=((9, -5), 12, 24), abow=(-2, 2), crest=(164, 16), tail=(194, 14), head=(3, -2.5, 6), hot=1.0),
          B(x=15, hip=(7, -15), lean=11, th=11, feet=((-12, 0), (21, 0)), bows=(1, -2), near=((8, 4), -32, 27), far=((10, 0), -14, 23), abow=(-2, 2), crest=(168, 16), tail=(190, 15), head=(3, -2, 10), hot=0.6),
          B(x=20, hip=(3, -18), lean=8, th=14, feet=((-10, 0), (14, 0)), near=((10, 3), -66, 24), far=((13, -1), -50, 22), crest=(154, 17), tail=(208, 18), head=(3, -2.5, 6), hot=0.3)]
    bw = [B(hip=(0, -23), lean=1, near=((8, -2), 112, 18), far=((10, -2), 76, 18), fan=12, hot=0.4),
          B(x=30, hip=(0, -21), lean=0, feet=((-8, 0), (7, 0)), near=((8, 2), 128, 22), far=((8, 0), 50, 20), fan=20, crest=(118, 17), tail=(212, 22), hot=0.6),
          B(x=32, hip=(0, -19), lean=0, feet=((-10, 0), (9, 0)), near=((8, 4), 138, 25), far=((8, 1), 40, 22), fan=27, crest=(108, 19), tail=(204, 26), hot=1.0)]
    bt = [B(x=22, hip=(1, -20), lean=8, feet=((-10, 0), (13, 0)), near=((10, -1), 6, 22), far=((10, -4), 30, 22), abow=(-1, 1), fan=15, crest=(152, 16), head=(3, -3, 4), hot=1.0),
          B(x=22, hip=(1, -20), lean=8, feet=((-10, 0), (13, 0)), near=((10, 1), -12, 22), far=((10, -2), 8, 22), abow=(-1, 1), fan=9, crest=(150, 16), head=(3, -3, 4), hot=0.6),
          B(x=25, hip=(0, -22), lean=5, feet=((-8, 0), (9, 0)), near=((10, -1), -48, 23), far=((12, -4), -34, 22), crest=(146, 17), hot=0.3)]
    cw = [B(hip=(0, -25), lean=1, feet=((-4, 0), (4, 0)), near=((7, 1), -90, 23), far=((8, -2), -86, 22), crest=(118, 16), tail=(246, 19), hot=0.4),
          B(hip=(0, -24), lean=0, feet=((-2.5, 0), (2.5, 0)), near=((5, 2), 97, 23), far=((6, 1), 82, 23), crest=(100, 16), tail=(262, 21), head=(1, -2, 0), hot=0.8),
          splinter(w=1.0, h=54, open_=0.8, glint=0.62)]
    ct = [splinter(w=0.5, h=58, glint=0.5), splinter(w=0.14, h=56), splinter(w=0.5, h=56, glint=0.7), splinter(w=1.0, h=50, open_=0.5, peep=True)]
    # on its knees between its own arms, their points stuck in the floor
    tired = [B(x=22, hip=(-1, -13 + s4[f] * 0.4), lean=8, th=14, feet=((-13, 0), (8, 0)), bows=(3, -7), near=((8, 2), -82, 18), far=((15, 0), -78, 19), crest=(196 + s4[f] * 3, 15), tail=(190, 17),
               head=(4.5, 2 + s4[f] * 0.5, 28), eye="shut") for f in range(4)]
    hurt = [B(x=27, hip=(-1, -23), lean=-6, feet=((-6, 0), (9, -3)), near=((7, -5), 34, 21), far=((9, -8), 14, 20), crest=(104, 16), tail=(240, 18), head=(-1, -4, -22), eye="x"),
            B(x=27, hip=(-1, -23), lean=-3, feet=((-6, 0), (7, 0)), near=((9, -3), -18, 21), far=((10, -6), -34, 20), crest=(120, 16), head=(0, -4, -12), eye="x")]
    d0 = B(x=27, hip=(-1, -23), lean=-8, feet=((-5, 0), (11, -5)), near=((6, -7), 62, 20), far=((9, -8), 24, 19), crest=(96, 15), tail=(236, 18), head=(-2, -4, -30), hot=1.0,
           extra=lambda p: p.crackle((21, 26), (25, 31), (23, 36), (28, 42)))
    d1 = B(x=26, hip=(0, -17), lean=4, th=15, feet=((-11, 0), (10, 0)), bows=(3, -4), near=((9, 2), -56, 24), far=((12, -2), -36, 22), crest=(160, 16), tail=(212, 18), head=(3, -1, 16), eye="x",
           extra=lambda p: p.crackle((27, 32), (31, 36), (28, 41), (32, 46)))
    death = [d0, d1]
    for k, (fc, mt) in enumerate((((36, 24, 40), (36, 14)), ((40, 37, 90), (37, 9)), ((41, 52, 140), None), ((41, 54, 150), None))):
        q = _broken(k, fc).done(True, "sevenfold.death")
        if mt:
            q.mote(*mt)
        death.append(q)
    return [("rest", rest), ("idle", idle), ("walk", walk), ("a_windup", aw), ("a", at), ("b_windup", bw), ("b", bt), ("c_windup", cw), ("c", ct),
            ("tired", tired), ("hurt", hurt), ("death", death)]


# --- The Twice-Heard (80x80, anchor 34, box 20x54) ----------------------------------------------
def _fork(p, x, y, deg, ln=23.0, ring=0.0, gap=3.4):
    """A tuning fork for a beak, its stem at (x, y), pointing along deg (0 = ahead, 90 = down)."""
    q = local((x, y), deg)
    m = p.poly(q((-2, -1.4), (4.4, -1.3), (4.4, 1.3), (-2, 1.4))) | p.poly(q((3.4, -gap - 0.2), (5, -gap - 1.2), (6.8, -gap - 1.2), (6.8, gap + 1.2), (5, gap + 1.2), (3.4, gap + 0.2)))
    top = p.poly(q((5, -gap - 1.2), (ln, -gap - 1.1), (ln, -gap + 1.0), (5, -gap + 0.9)))
    low = p.poly(q((5, gap - 0.9), (ln, gap - 1.0), (ln, gap + 1.1), (5, gap + 1.2)))
    p.ring(m | top | low, INK)
    p.put(m, QUARTZ[4])
    p.put(top, QUARTZ[5])
    p.put(low, QUARTZ[4])
    U, V = p.xf(x, y, deg)
    p.put(m & (U < 2.4) & (U > 0.4), QUARTZ[2])
    tips = (top | low) & (U > ln - 4.5)
    p.put(tips, QUARTZ[6])
    if ring > 0:
        p.put((top | low) & (U > ln - 4 - 9 * ring), G_C)
        p.put(tips, G_W)
        c = q((ln, 0))[0]
        for k in range(1 + int(ring > 0.6) + int(ring > 0.9)):
            for a0 in (-38, 142):
                p.sound(c[0], c[1], 7 + 5 * k, a0 - deg, a0 - deg + 76, (G_C, G_M, G_D)[k], 1.4)
    return q((ln, 0))[0]


def _plume(p, o, ang, spread, ln, n=3, far=False, bow=1.5):
    """A wing: a few long feathers of quartz fanned from the shoulder."""
    for k in range(n - 1, -1, -1):
        a = ang + spread * k
        l = ln * (1.0, 0.86, 0.72, 0.6)[k]
        r = FAR if far else (QUARTZ, BLUE, QUARTZ, BLUE)[k]
        p.shard(pol(o, a + 180, 1), pol(o, a, l), (1.6, 2.9, 2.9, 2.3, 0.3), r, bow=bow, cut=None if far else (0.66, 0.1))


def echoheron(x=34.0, body=(0.0, -36.0), tilt=0.0, neck=((8, -7), (-7, -17), (5, -29)), head=8.0, feet=((-3.0, 0.0), (4.0, 0.0)), wing=(208, -9, 25), fwing=None,
              ring=0.0, eye="open", hot=0.0, puff=1.0, under=False, crest=0.0, nw=(3.0, 1.9), tag="echoheron", extra=None):
    """neck: two guides and the head, all from the foot of the neck; head: where the fork points (90 = down);
    wing: (direction, spread, length); under: the head lies beneath the wing."""
    p = C(80, 80)
    fl = 79.0
    bx, by = x + body[0], fl + body[1]
    q = local((bx, by), tilt, puff, puff)
    if fwing:
        _plume(p, q((3, -3))[0], *fwing, far=True)
    hips = q((-1.5, 5), (1.5, 5))
    for i in (1, 0):                                      # two stilts, the knee bent backwards as birds have it
        r = FAR if i else BLUE
        ft = (x + feet[i][0], fl + feet[i][1])
        kn = ik(hips[i], (ft[0], ft[1] - 1), 16.5, 16.5, 1)
        p.limb(hips[i], kn, 2.0, 1.2, r)
        p.limb(kn, (ft[0], ft[1] - 1.4), 1.2, 1.0, r)
        p.ball(kn[0], kn[1], 1.8, 1.8, r if i else QUARTZ)
        up = feet[i][1] < -2
        t = p.poly([(ft[0] - 3, ft[1]), (ft[0] - 0.5, ft[1] - 2.6), (ft[0] + 1.5, ft[1] - 2.4), (ft[0] + 5.6, ft[1])]) if not up else \
            p.poly([(ft[0] - 1.6, ft[1] - 2), (ft[0] + 1.4, ft[1] - 2.4), (ft[0] + 3.4, ft[1] + 2.6), (ft[0] - 0.4, ft[1] + 1.4)])
        p.form(t, r, 0.05)
    # tail, body
    for a, l in ((190, 17), (202, 15)):
        p.shard(q((-6, 0))[0], pol(q((-6, 0))[0], a - tilt, l * puff), (2.4, 2.6, 2.0, 0.3), QUARTZ if l > 16 else BLUE)
    a = q((8, -7))[0]
    c = [(a[0] + u, a[1] + v) for u, v in neck]
    pts = K.spline([a, *c], closed=False, steps=6)
    hd = pts[-1]

    def neck_head():
        n = len(pts) - 1
        al = p.path(pts, *nw, BLUE)
        for k in (0.34, 0.62, 0.86):                            # cut rings of pale quartz on the neck
            g = pts[round(n * k)]
            p.put(p.ell(g[0], g[1], 1.7, 1.7) & al, QUARTZ[5])
        for k, l in ((0, 13), (1, 10)):
            p.shard(hd, pol(hd, 172 + 22 * k - head * 0.6 + crest, l), (0.9, 1.6, 1.2, 0.3), QUARTZ if k == 0 else BLUE, bow=1.0)
        h = local(hd, head)
        m = p.poly(h((-4.4, -1.6), (-1.4, -3.8), (3.0, -2.8), (5.2, 0), (3.4, 2.6), (-2.4, 3.2)))
        p.ring(m, BLUE[1])
        p.put(m, BLUE[4])
        p.put(m & p.poly(h((-6, -6), (6, -6), (6, -1.0), (-2, -0.6), (-6, 0))), BLUE[5])
        _fork(p, *h((5.0, 0.2))[0], head, ring=ring)
        e = h((1.0, -0.4))[0]
        if eye == "x":
            p.put(p.rect(e[0] - 1, e[1], e[0] + 1, e[1]), INK)
        else:
            p.put(p.rect(e[0] - 1, e[1] - 1, e[0] + 1, e[1] + 1) & m, BLUE[1])
            p.eye(e[0], e[1], hot, 1 if hot < 1 else 2, 1, shut=eye == "shut")

    if under:
        neck_head()
    m = p.poly(q((-13, 1), (-8, -6), (0, -9), (8, -9.5), (12, -5), (11, 2), (4, 8), (-5, 7)))
    p.ring(m, BLUE[1])
    p.put(m, BLUE[3])
    p.put(m & p.poly(q((-14, 0), (-8, -7), (0, -10), (4, -11), (2, -1), (-6, 0))), BLUE[4])
    p.put(m & p.poly(q((3, -11), (13, -11), (14, 0), (7, -1))), BLUE[5])
    p.put(m & p.poly(q((7, -1), (14, -2), (12, 3), (4, 9), (3, 3))), BLUE[4])
    p.put(m & p.poly(q((-14, 1), (-5, 3), (4, 9), (-6, 9))), BLUE[2])
    p.put(m & p.line(*q((2, -1), (6, -1))), BLUE[6])
    if not under:
        neck_head()
    _plume(p, q((1, -4))[0], *wing)
    if extra:
        extra(p)
    return p.done(True, tag)


def echoheron_frames():
    B = echoheron
    s4 = BEAT
    asleep = dict(under=True, head=150, eye="shut", feet=((1, 0), (3, -18)), wing=(196, -10, 22), nw=(3.2, 2.4), crest=60)
    rest = [B(body=(0, -35 + s4[f] * 0.5), puff=1.12, neck=((6, -8), (0, -14 + s4[f] * 0.5), (-7, -8 + s4[f] * 0.4)), **asleep) for f in range(4)]
    idle = [B(body=(0, -36 + s4[f] * 0.5), neck=((8, -7), (-6 - s4[f] * 0.5, -17), (4, -28 + (0, 0, 0.7, 0.7)[f])), head=10 + s4[f], wing=(208 + s4[f] * 2, -9, 25), crest=s4[f] * 4) for f in range(4)]
    walk = []
    for f in range(6):
        a = 2 * math.pi * f / 6
        ft = [(K.cos(a + d) * 10, -max(0.0, K.sin(a + d)) * 11) for d in (0, math.pi)]
        n = K.cos(2 * a) * 2
        walk.append(B(body=(0, -36 + abs(K.cos(a)) * 1.6), feet=ft, neck=((8 + n * 0.4, -7), (-5 + n, -17), (5 + n, -28)), head=8, wing=(204 + 3 * K.sin(a), -9, 25), crest=6 * K.sin(a)))
    # the neck draws back into a coil over the back, the fork held level like a spear
    aw = [B(body=(-1, -36), neck=((4, -9), (-10, -15), (-2, -22)), head=4, hot=0.4, feet=((-4, 0), (6, -3))),
          B(body=(-3, -34), tilt=-8, neck=((1, -9), (-16, -11), (-9, -16)), head=2, hot=0.6, feet=((-5, 0), (8, -8)), wing=(190, -12, 25), crest=-20),
          B(body=(-4, -33), tilt=-14, neck=((-1, -10), (-21, -9), (-13, -11)), head=2, hot=1.0, feet=((-6, 0), (9, -11)), wing=(176, -14, 26), crest=-30)]
    at = [B(x=33, body=(3, -29), tilt=26, neck=((4, 2), (5, 11), (7, 15)), head=2, hot=1.0, feet=((-10, 0), (13, 0)), wing=(158, 12, 26), fwing=(140, 12, 23), crest=6),
          B(x=33, body=(3, -28), tilt=28, neck=((4, 2), (5, 11), (7, 15)), head=0, hot=0.6, feet=((-10, 0), (13, 0)), wing=(168, 10, 25), fwing=(154, 10, 22), ring=0.7, crest=-4),
          B(x=33, body=(1, -32), tilt=16, neck=((6, -2), (6, 2), (8, 6)), head=10, hot=0.3, feet=((-8, 0), (11, 0)), wing=(194, -6, 25))]
    # tall on one leg, wings thrown up, the other foot lifted to stamp
    bw = [B(body=(0, -37), neck=((6, -9), (-4, -18), (2, -26)), head=24, hot=0.4, feet=((-2, 0), (8, -10)), wing=(150, 14, 24), fwing=(60, 14, 20)),
          B(body=(-1, -38), tilt=-6, neck=((5, -8), (-4, -15), (3, -19)), head=44, hot=0.6, feet=((-2, 0), (10, -18)), wing=(128, 18, 28), fwing=(62, 14, 26)),
          B(body=(-2, -38), tilt=-10, neck=((6, -7), (0, -13), (6, -14)), head=62, hot=1.0, feet=((-2, 0), (12, -23)), wing=(112, 20, 31), fwing=(66, 12, 30))]
    splash = lambda k: lambda p: p.chips(46, 78, 7, 24, 14 - 5 * k, FROST, k, 1.5)   # noqa: E731
    bt = [B(body=(1, -30), tilt=8, neck=((6, -4), (3, -12), (9, -14)), head=34, hot=1.0, feet=((-9, 0), (13, 0)), wing=(222, 14, 28), fwing=(-26, -14, 24), extra=splash(0)),
          B(body=(1, -29), tilt=8, neck=((6, -4), (3, -12), (9, -13)), head=36, hot=0.6, feet=((-9, 0), (13, 0)), wing=(232, 12, 27), fwing=(-38, -12, 22), extra=splash(1)),
          B(body=(0, -33), neck=((7, -6), (-2, -15), (6, -21)), head=20, hot=0.3, feet=((-6, 0), (9, 0)), wing=(216, -6, 25))]
    # the fork goes straight up and rings
    up = lambda k, **w: B(body=(-1, -36 + k), tilt=-10, neck=((4, -7), (1, -14), (0, -17)), head=-88, feet=((-7, 0), (7, 0)), crest=-12, **w)   # noqa: E731
    cw = [B(body=(0, -36), neck=((6, -8), (-3, -17), (2, -24)), head=-30, hot=0.4, feet=((-5, 0), (5, 0)), wing=(196, 8, 24)),
          up(0, hot=0.6, wing=(180, 14, 25), fwing=(6, -12, 22), ring=0.2),
          up(1, hot=1.0, wing=(168, 18, 27), fwing=(14, -16, 26), ring=0.5)]
    ct = [up(2, hot=1.0, wing=(190, 16, 27), fwing=(-8, -14, 26), ring=1.0), up(1, hot=1.0, wing=(180, 17, 27), fwing=(2, -15, 26), ring=0.7),
          up(2, hot=1.0, wing=(190, 16, 27), fwing=(-8, -14, 26), ring=1.0), up(1, hot=0.6, wing=(200, 10, 26), fwing=(-16, -10, 24), ring=0.3)]
    tired = [B(x=33, body=(-1, -27 + s4[f] * 0.5), tilt=10, neck=((8, -5), (15, 0), (15, 9 + s4[f] * 0.6)), head=52, eye="shut", feet=((-10, 0), (9, 0)), wing=(240 + s4[f] * 2, 14, 26), fwing=(-60, -14, 20), crest=20) for f in range(4)]
    hurt = [B(body=(-2, -36), tilt=-16, neck=((2, -9), (-4, -18), (-10, -22)), head=-34, eye="x", feet=((-4, 0), (9, -5)), wing=(160, 14, 24), fwing=(30, 14, 20), crest=30),
            B(body=(-1, -36), tilt=-8, neck=((5, -8), (-6, -17), (-3, -25)), head=-12, eye="x", feet=((-4, 0), (6, 0)), wing=(184, 8, 24), crest=14)]
    d0 = B(body=(-2, -37), tilt=-18, neck=((1, -9), (-6, -16), (-12, -19)), head=-46, hot=1.0, feet=((-3, 0), (10, -10)), wing=(150, 18, 26), fwing=(40, 14, 22), ring=0.7, crest=30)
    d1 = B(x=33, body=(0, -22), tilt=14, neck=((8, -5), (14, -2), (16, 5)), head=40, eye="x", feet=((-13, 0), (12, 0)), wing=(214, 14, 26), fwing=(-30, -12, 20), crest=20,
           extra=lambda p: p.crackle((28, 50), (32, 54), (30, 58), (35, 62)))
    death = [d0, d1, *[_heron_broken(k) for k in range(4)]]
    return [("rest", rest), ("idle", idle), ("walk", walk), ("a_windup", aw), ("a", at), ("b_windup", bw), ("b", bt), ("c_windup", cw), ("c", ct),
            ("tired", tired), ("hurt", hurt), ("death", death)]


def _toss(a, b, t, up):
    """Where a piece is that flies from a to b."""
    return (a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t ** 1.6 - up * K.sin(math.pi * t))


def _heron_broken(k):
    """The bird in pieces: legs, three lumps of body, neck, feathers; last the fork comes down and stands in the heap."""
    t = (0.25, 0.58, 0.86, 1.0)[k]
    p = C(80, 80)
    turn = lambda a, b: a + (b - a) * t   # noqa: E731
    for a, b, a0, a1, ln in (((24, 66), (17, 77), 60, 172, 17), ((41, 66), (50, 77), 120, 8, 17), ((22, 60), (30, 77), 250, 358, 14)):
        o = _toss(a, b, t, 3)
        e = pol(o, turn(a0, a1), ln)
        p.limb(o, e, 1.4, 1.0, FAR)
        p.ball(o[0], o[1], 1.8, 1.8, QUARTZ)
    for a, b, a0, a1, ln, r in (((20, 56), (14, 75), 200, 170, 24, QUARTZ), ((22, 62), (25, 74), 230, 192, 21, BLUE), ((18, 50), (57, 75), 150, 22, 20, QUARTZ)):
        o = _toss(a, b, t, 6)
        p.shard(o, pol(o, turn(a0, a1), ln * 0.9), (1.6, 2.9, 2.6, 0.3), r)
    for (ax, ay), b, s, tn, seed in (((26, 56), (25, 72), 7.0, -50, 0), ((40, 54), (43, 71), 7.6, 40, 1), ((33, 60), (34, 69), 6.0, 90, 2)):
        o = _toss((ax, ay), b, t, 5)
        q = local(o, tn * t)
        m = p.poly(q((-s, 1), (-s * 0.5, -s * 0.7), (s * 0.5, -s * 0.8), (s, -s * 0.1), (s * 0.4, s * 0.75), (-s * 0.6, s * 0.7)))
        p.ring(m, INK)
        p.put(m, BLUE[3])
        U, V = p.xf(o[0], o[1], 0)
        p.put(m & (V > s * 0.15 - U * 0.2), BLUE[4])
        p.put(m & (V > 0) & (U > s * 0.25), BLUE[5])
        p.put(m & (V < -s * 0.4), BLUE[2])
    o = _toss((52, 56), (60, 76), t, 8)
    p.path([pol(o, turn(120, 172), 13), pol(o, turn(130, 160), 7), o], 2.4, 1.8, BLUE)
    c = _toss((52, 48), (40, 50), t, 16)
    _fork(p, c[0], c[1], turn(30, 96), ln=22, ring=(0.7, 0.5, 0.3, 0)[k])
    if k == 0:
        p.chips(34, 58, 8, 28, 26, BLUE, 5)
    return p.done(True, f"echoheron.death.{k}")


ENEMIES = {
    "sevenfold": rows(sevenfold_frames),
    "echoheron": rows(echoheron_frames),
}
ENEMY_FX = {}
ENEMY_GLOW = dict.fromkeys(ENEMIES, glow_overlay)
