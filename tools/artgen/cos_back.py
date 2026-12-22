"""Round-3 back items (the `cape` layer: cloaks, packs, quivers, wings, a lantern on a pole),
hip / held accessories (new `hip` layer) and face accessories (new `face_acc` layer: glasses,
masks, scarves, face paint).

Back items sit in depth slot -1 (behind everything); hip items on the torso (slot 3, so the front
arm passes over them); face accessories on the head (slot 4).
"""
from __future__ import annotations

import math

import numpy as np

import raster as R
import parts as P
from parts import PRIMARY, SECONDARY, TRIM
from palette import GREY

W = H = P.W
tf_of = P.torso_frame


def _px(f, x, y):
    return P._px(f, x, y)


def _pxs(f, pts):
    m = R.empty(W, H)
    for x, y in pts:
        m |= _px(f, x, y)
    return m


def has(cv):
    return cv.rgba[..., 3] > 0


# ---------------------------------------------------------------------------
# Back
# ---------------------------------------------------------------------------

def _straps(sk, cv):
    F = tf_of(sk)
    st = F.line((1.6, -7.2), (2.4, -2.6))
    cv.put(st, GREY[2], 3, ch=TRIM)


def cloak(spec):
    def draw(sk, cv, v):
        m, F = P._cape_poly(sk, spec.get("length", 14.0), spec.get("width", 4.0), spec.get("tatter", False))
        m |= F.ell(-1.0, -7.0, 3.8, 2.0)
        if spec.get("hood"):
            sw, lift = sk.pose.hair
            m |= F.ell(-3.4 - sw * 0.3, -8.6, 3.0, 2.2)
        m = R.clean(m)
        det = []
        if spec.get("hood"):
            det.append((F.line((-4.8, -9.6), (-2.2, -7.6)), 3))
        with cv.channel(PRIMARY):
            cv.seg(m, -1, top=1, bottom=1, back=2, base=spec.get("base", 4), details=det)
        hem = m & ~R.shift(m, 0, -1)
        hem2 = hem | (R.shift(hem, 0, -1) & m)
        if spec.get("lining"):
            cv.paint(m & ~R.erode(m), ch=SECONDARY)
        if spec.get("hem_trim"):
            cv.paint(hem2, ch=TRIM)
        if spec.get("glow_hem"):
            cv.rgba[hem] = GREY[6]
            cv.paint(hem, ch=TRIM, glow=True)
        if spec.get("fronds"):
            fr = R.empty(W, H)
            for (yy, xx) in np.argwhere(m):
                if (xx + 2 * yy) % 5 == 0:
                    fr[yy, xx] = True
            cv.paint(fr & m & ~hem, ch=SECONDARY)
            cv.rgba[fr & m & ~hem] = GREY[3]
        if spec.get("clasp"):
            cl = R.dilate(_px(F, 1.0, -7.2))
            cv.put(cl, GREY[6], -1, ch=TRIM)
        if spec.get("net"):
            # a fishing net worn as a cape: the mesh stays, the rest is open; glass floats at the hem
            rim = m & ~R.erode(m)
            ox, oy = int(math.floor(sk.hip[0])), int(math.floor(sk.hip[1]))
            yy, xx = np.mgrid[0:H, 0:W]
            mesh = ((xx - ox + yy - oy) % 4 == 0) | ((xx - ox - yy + oy) % 4 == 0)
            cv.erase(m & ~rim & ~mesh)
            cv.rgba[m & mesh & ~rim] = GREY[5]
            cv.paint(rim, ch=SECONDARY)
            cv.rgba[rim & hem2] = GREY[6]
            hy, hxs = np.nonzero(hem)
            for t in (0.1, 0.5, 0.9):
                if len(hxs):
                    x = int(round(hxs.min() + (hxs.max() - hxs.min()) * t))
                    j = int(np.argmin(np.abs(hxs - x)))
                    fl = R.ellipse(W, H, hxs[j] + 0.5, min(hy[j] + 0.9, H - 2.6), 1.6, 1.6)
                    cv.seg(fl, -1, base=5, top=1, bottom=1, back=0, ch=TRIM)
            cv.seg(F.ell(-1.6, -7.4, 3.8, 1.6), -1, base=5, top=1, bottom=1, back=1, ch=SECONDARY)
        if spec.get("half"):
            # one-shoulder cape: cut the front half away
            cv.erase(F.poly([(0.0, -12), (12, -12), (12, 14), (-1.2, 14)]) & has(cv))
    return draw


def pack(kind, glow=False):
    def draw(sk, cv, v):
        F = tf_of(sk)
        sw = sk.pose.cape
        if kind == "pack":
            body = F.poly([(-2.6, -7.4), (-8.0, -7.0), (-8.6, -0.2), (-2.6, -0.4)])
            flap = F.poly([(-2.6, -7.6), (-8.2, -7.2), (-8.4, -4.4), (-2.6, -4.6)])
            cv.seg(R.clean(body), -1, top=1, bottom=1, back=2, base=4)
            cv.seg(flap, -1, base=3, top=1, bottom=1, back=1, ch=SECONDARY)
            cv.put(R.dilate(_px(F, -5.6, -4.6)), GREY[6], -1, ch=TRIM)
        elif kind == "bedroll":
            body = F.poly([(-2.6, -6.4), (-7.4, -6.0), (-7.6, -0.8), (-2.6, -0.6)])
            roll = F.ell(-5.2, -8.2, 4.0, 1.9)
            cv.seg(body, -1, top=1, bottom=1, back=2, base=4)
            cv.seg(roll, -1, base=4, top=1, bottom=1, back=1, ch=SECONDARY,
                   details=[(F.line((-5.4, -9.0), (-5.4, -7.0)) | F.line((-3.0, -9.0), (-3.0, -7.0)), 2)])
        elif kind == "quiver":
            q = F.taper((-3.8, -0.4), (-6.6, -10.0), 2.0, 2.2)
            cv.seg(q, -1, top=1, bottom=1, back=1, base=4, details=[(F.line((-4.6, -2.0), (-6.0, -8.0)), 3)])
            for k in range(3):
                a = (-7.2 + 0.9 * k, -10.0)
                b = (-8.0 + 1.5 * k, -13.4)
                cv.put(F.line(a, b), GREY[2], -1, ch=TRIM)
                cv.put(R.dilate(_px(F, *b)) & ~has(cv), GREY[5], -1, ch=SECONDARY)
        elif kind == "wings":
            flap = 0.6 * math.sin(sk.hip[0] + sk.hip[1] * 2.3) + sw
            up = -8.0 - 2.0 * flap
            w1 = F.poly([(-2.6, -6.6), (-8.0 - 2.0 * flap, up - 6.0), (-13.0, up - 2.0), (-11.0, up + 3.4),
                         (-3.0, -3.2)])
            w2 = F.poly([(-2.6, -4.0), (-11.0, -1.4 - flap), (-9.4, 3.0), (-3.0, -1.2)])
            for k, m in enumerate((w1, w2)):
                m = R.clean(m)
                cv.seg(m, -1, top=1, bottom=1, back=1, base=5 - k)
                eye = R.ellipse(W, H, *F.p(-8.6 if k == 0 else -7.6, up - 1.0 if k == 0 else 0.2), 1.5, 1.5)
                cv.put(eye & m, GREY[6], -1, ch=TRIM, glow=glow)
                cv.paint(m & ~R.erode(m), ch=SECONDARY)
        elif kind == "gloamwings":
            # Ragged dusk wings: one tall swept upper wing with a torn edge and two eye-spots,
            # and a long trailing hind wing ending in a tail streamer.
            flap = 0.6 * math.sin(sk.hip[0] + sk.hip[1] * 2.3) + sw
            up = -9.0 - 2.4 * flap
            w1 = F.poly([(-2.4, -7.0), (-6.0 - 1.6 * flap, up - 8.0), (-10.4, up - 7.0), (-14.6, up - 1.0),
                         (-12.4, up + 1.2), (-13.8, up + 3.8), (-10.0, up + 4.2), (-3.0, -3.2)])
            w2 = F.poly([(-2.6, -4.0), (-10.0, -2.6 - flap), (-12.6, 1.6), (-15.0, 6.4 + flap),
                         (-11.6, 4.4), (-8.0, 3.4), (-3.0, -1.0)])
            for k, m in enumerate((w1, w2)):
                m = R.clean(m)
                cv.seg(m, -1, top=1, bottom=1, back=1, base=3 - k)
                veins = R.line(W, H, F.p(-2.8, -5.0 if k == 0 else -2.4),
                               F.p(-11.0 if k == 0 else -12.4, up + 1.0 if k == 0 else 2.6))
                cv.put(veins & R.erode(m), GREY[2], -1, ch=SECONDARY)
                for (ex, ey) in (((-7.8, up - 2.0), (-11.6, up + 1.6)) if k == 0 else ((-9.6, 1.0),)):
                    eye = R.ellipse(W, H, *F.p(ex, ey), 1.2, 1.2)
                    cv.put(eye & m, GREY[6], -1, ch=TRIM, glow=glow)
                cv.paint(m & ~R.erode(m), ch=SECONDARY)
        elif kind == "pole":
            # lantern on a pole over the shoulder: pole from the hip up past the head
            a = F.p(-3.0, 1.0)
            b = F.p(-6.0, -16.0)
            cv.put(R.line(W, H, a, b), GREY[3], -1, ch=SECONDARY)
            cv.put(R.shift(R.line(W, H, a, b), 1, 0), GREY[2], -1, ch=SECONDARY)
            hook = (b[0] - 2.4, b[1] + 0.4)
            cv.put(R.line(W, H, b, hook), GREY[2], -1, ch=TRIM)
            sway = 0.8 * sw
            lc = (hook[0] - sway, hook[1] + 3.4)
            cv.put(R.line(W, H, hook, (lc[0], lc[1] - 2.0)), GREY[2], -1, ch=TRIM)
            body = R.polygon(W, H, [(lc[0] - 1.6, lc[1] - 1.6), (lc[0] + 1.6, lc[1] - 1.6),
                                    (lc[0] + 1.8, lc[1] + 2.0), (lc[0] - 1.8, lc[1] + 2.0)])
            cv.seg(body, -1, base=4, top=1, bottom=1, back=0, ch=TRIM)
            cv.put(R.ellipse(W, H, lc[0], lc[1] + 0.4, 0.9, 1.2), GREY[6], -1, ch=SECONDARY, glow=glow)
        elif kind == "shards":
            m = R.empty(W, H)
            for (x0, y0, x1, y1) in ((-3.0, -6.0, -7.4, -10.6), (-3.0, -3.6, -8.6, -5.6), (-3.0, -1.0, -7.0, 0.6)):
                m |= F.poly([(x0, y0 - 1.0), (x1, y1), (x0, y0 + 1.2)])
            cv.seg(R.clean(m), -1, base=5, top=1, bottom=1, back=1, glow=glow,
                   details=[(F.line((-3.4, -6.0), (-6.4, -9.4)), 6)])
        elif kind == "chimney":
            body = F.poly([(-2.6, -6.8), (-7.6, -6.6), (-7.8, -0.6), (-2.6, -0.6)])
            stack = F.poly([(-6.6, -6.6), (-4.6, -6.6), (-4.6, -12.0), (-6.8, -12.0)])
            cv.seg(body, -1, top=1, bottom=1, back=2, base=4, ch=PRIMARY,
                   details=[(F.line((-7.4, -3.6), (-2.8, -3.6)), 2)])
            cv.seg(stack, -1, top=1, bottom=1, back=1, base=4, ch=TRIM)
            cv.put(_pxs(F, [(-5.6, -12.8), (-6.2, -13.8)]), GREY[6], -1, ch=SECONDARY, glow=glow)
            cv.put(R.dilate(_px(F, -4.4, -2.0)), GREY[6], -1, ch=SECONDARY, glow=glow)
        elif kind == "orepack":
            body = F.poly([(-2.6, -6.4), (-8.2, -5.8), (-8.4, -0.2), (-2.6, -0.4)])
            cv.seg(body, -1, top=1, bottom=1, back=2, base=4)
            ore = R.ellipse(W, H, *F.p(-5.6, -7.2), 2.6, 1.8) | R.ellipse(W, H, *F.p(-3.8, -8.0), 1.4, 1.4)
            cv.seg(ore, -1, base=4, top=1, bottom=1, back=1, ch=SECONDARY)
            cv.put(_pxs(F, [(-6.2, -7.6), (-3.8, -8.4)]) & has(cv), GREY[6], -1, ch=TRIM, glow=glow)
        elif kind == "junk":
            body = F.poly([(-2.6, -6.6), (-8.0, -6.2), (-8.6, -0.2), (-2.6, -0.4)])
            cv.seg(body, -1, top=1, bottom=1, back=2, base=4)
            cv.seg(R.ellipse(W, H, *F.p(-8.4, -6.8), 2.2, 2.2), -1, base=5, ch=TRIM)   # a pot lid
            cv.put(F.line((-5.0, -6.2), (-3.2, -12.0)), GREY[2], -1, ch=SECONDARY)    # a stick
            cv.seg(F.ell(-7.0, -2.8, 1.6, 1.4), -1, base=4, ch=SECONDARY)
        elif kind == "scroll":
            t = F.taper((-3.6, 0.6), (-7.0, -10.4), 1.6, 1.6)
            cv.seg(t, -1, top=1, bottom=1, back=1, base=4,
                   details=[(R.ellipse(W, H, *F.p(-6.9, -10.0), 1.7, 1.2), 2)])
            cv.paint(R.ellipse(W, H, *F.p(-5.2, -4.6), 1.8, 1.0) & has(cv), ch=TRIM)
        elif kind == "banner":
            pole = F.line((-3.8, 1.0), (-6.0, -15.0))
            cv.put(pole, GREY[2], -1, ch=TRIM)
            fl = F.poly([(-5.8, -14.6), (-12.6 - sw * 2.0, -13.6), (-10.8 - sw * 2.0, -10.6),
                         (-12.6 - sw * 2.0, -7.4), (-5.2, -8.6)])
            cv.seg(R.clean(fl), -1, top=1, bottom=1, back=1, base=4,
                   details=[(R.dilate(_px(F, -8.4 - sw, -11.0)), 6)])
            cv.paint(R.dilate(_px(F, -8.4 - sw, -11.0)) & has(cv), ch=SECONDARY)
        elif kind == "lighthouse":
            # a knee-high lighthouse on its own rock, strapped on and lit
            rock = F.poly([(-12.4, 0.8), (-12.0, -1.8), (-10.0, -2.6), (-4.0, -4.4), (-2.6, 0.8)])
            tower = F.poly([(-11.6, -1.4), (-6.6, -1.4), (-7.2, -11.4), (-11.2, -11.4)])
            bands = F.poly([(-14, -9.6), (-2, -9.6), (-2, -8.0), (-14, -8.0)]) | \
                F.poly([(-14, -4.8), (-2, -4.8), (-2, -3.2), (-14, -3.2)])
            cv.seg(R.clean(rock), -1, base=3, top=1, bottom=1, back=1, ch=SECONDARY)
            cv.seg(tower, -1, base=5, top=0, bottom=0, back=1)
            cv.paint(bands & tower, ch=SECONDARY)
            for (x, y) in ((-14.0, -14.2), (-15.6, -15.0), (-15.6, -13.4)):   # the beam, in sparks
                cv.put(_px(F, x, y), GREY[5], -1, ch=TRIM, glow=glow)
            room = F.poly([(-10.9, -12.2), (-7.5, -12.2), (-7.5, -15.2), (-10.9, -15.2)])
            cv.seg(room, -1, base=6, top=0, bottom=0, back=0, ch=TRIM, glow=glow)
            cv.put(F.line((-12.0, -11.8), (-6.6, -11.8)), GREY[2], -1, ch=SECONDARY)
            cv.seg(F.poly([(-12.2, -15.2), (-6.2, -15.2), (-9.2, -18.4)]), -1, base=4, top=1, bottom=0, back=1,
                   ch=SECONDARY)
            cv.put(_px(F, -9.0, -6.4), GREY[1], -1)
        elif kind == "shell":
            sh = F.ell(-6.0, -3.8, 4.2, 4.8)
            spiral = R.empty(W, H)
            for k in range(14):
                a = k * 0.55
                rr = 0.3 + k * 0.22
                spiral |= _px(F, -6.0 + rr * math.cos(a), -3.8 + rr * math.sin(a))
            cv.seg(sh, -1, top=1, bottom=1, back=2, base=4, details=[(spiral, 2)])
            cv.paint(spiral & has(cv), ch=SECONDARY)
    return draw


BACKS = [
    ("Hooded Cloak", cloak(dict(length=14.0, hood=True, lining=True, clasp=True))),
    ("Half Cape", cloak(dict(length=11.0, width=3.0, half=True, hem_trim=True, clasp=True))),
    ("Travel Pack", pack("pack")),
    ("Quiver", pack("quiver")),
    ("Moth Wings", pack("wings", glow=True)),
    ("Lantern on a Pole", pack("pole", glow=True)),
    ("Bedroll Pack", pack("bedroll")),
    ("Geode Shards", pack("shards", glow=True)),
    ("Chimney Pack", pack("chimney", glow=True)),
    ("Ember-Hem Cloak", cloak(dict(length=16.0, width=5.0, tatter=True, glow_hem=True, base=3))),
    ("Fern Cloak", cloak(dict(length=13.0, tatter=True, fronds=True))),
    ("Ore Pack", pack("orepack", glow=True)),
    ("Junk Pack", pack("junk")),
    ("Map Tube", pack("scroll")),
    ("Warden Banner", pack("banner")),
    ("Gloam Wings", pack("gloamwings", glow=True)),
    ("Snail-Shell Pack", pack("shell")),
    # the Galewell (act 4)
    ("Prayer-Cloth Streamer", cloak(dict(length=15.0, width=4.0, tatter=True, hem_trim=True, clasp=True))),
    ("Ray-Wing Cloak", cloak(dict(length=17.0, width=6.0, base=3, glow_hem=True))),
    ("Fathom Cloak", cloak(dict(length=14.0, hood=True, lining=True, clasp=True, glow_hem=True))),
    # Lantern Trials (the trial shop, seals)
    ("Twinlock Mantle", cloak(dict(length=12.0, width=5.0, lining=True, clasp=True, hem_trim=True))),
    # the Slackwater (act 5)
    ("Lighthouse Pack", pack("lighthouse", glow=True)),
    ("Tide-Net Cape", cloak(dict(length=15.0, width=10.0, net=True))),
]


# ---------------------------------------------------------------------------
# Hip / held accessories (new `hip` layer)
# ---------------------------------------------------------------------------

def hip(kind, glow=False):
    def draw(sk, cv, v):
        F = tf_of(sk)
        sw = sk.pose.cape
        belt = F.poly([(-3.8, -2.0), (3.6, -2.0), (3.6, -1.0), (-3.8, -1.0)])
        cv.seg(belt, 3, top=0, bottom=0, back=0, base=3, outline=False, ch=TRIM)
        dang = (sw * -1.2, 0.0)

        def at(x, y):
            return (x + dang[0] * (y + 1.0) * 0.3, y)

        if kind == "pouch":
            cv.seg(F.ell(*at(2.6, 0.6), 1.5, 1.5), 3, base=4, top=1, bottom=1, back=1,
                   details=[(F.line(at(1.4, 0.0), at(3.8, 0.0)), 3)])
        elif kind == "lantern":
            c = at(3.0, 2.6)
            cv.put(F.line((3.0, -1.0), (c[0], c[1] - 1.8)), GREY[2], 3, ch=TRIM)
            body = F.poly([(c[0] - 1.4, c[1] - 1.6), (c[0] + 1.4, c[1] - 1.6), (c[0] + 1.6, c[1] + 1.8),
                           (c[0] - 1.6, c[1] + 1.8)])
            cv.seg(body, 3, base=4, top=1, bottom=1, back=0, ch=TRIM)
            cv.put(F.ell(c[0], c[1] + 0.2, 0.7, 1.0), GREY[6], 3, ch=SECONDARY, glow=glow)
        elif kind == "book":
            c = at(2.6, 1.6)
            b = F.poly([(c[0] - 1.6, c[1] - 1.8), (c[0] + 1.6, c[1] - 1.8), (c[0] + 1.6, c[1] + 1.8),
                        (c[0] - 1.6, c[1] + 1.8)])
            cv.put(F.line((1.0, -1.0), (c[0] - 1.0, c[1] - 1.8)), GREY[2], 3, ch=TRIM)
            cv.seg(b, 3, base=4, top=1, bottom=1, back=1, details=[(F.line((c[0] + 1.2, c[1] - 1.4), (c[0] + 1.2, c[1] + 1.4)), 6)])
            cv.paint(R.dilate(_px(F, c[0] - 0.4, c[1])) & has(cv), ch=TRIM)
        elif kind == "flask":
            c = at(2.8, 1.2)
            cv.seg(F.ell(c[0], c[1] + 0.6, 1.4, 1.6), 3, base=5, top=1, bottom=1, back=1, ch=SECONDARY)
            cv.seg(F.poly([(c[0] - 0.5, c[1] - 1.8), (c[0] + 0.5, c[1] - 1.8), (c[0] + 0.5, c[1] - 0.8),
                           (c[0] - 0.5, c[1] - 0.8)]), 3, base=3, ch=TRIM)
        elif kind == "keys":
            c = at(2.4, 1.0)
            cv.put(F.ell(c[0], c[1], 1.0, 1.0) & ~F.ell(c[0], c[1], 0.4, 0.4), GREY[5], 3, ch=TRIM)
            cv.put(F.line((c[0], c[1] + 1.0), (c[0] + 0.6, c[1] + 3.0)) | F.line((c[0] - 0.4, c[1] + 1.0), (c[0] - 1.2, c[1] + 2.6)),
                   GREY[4], 3, ch=TRIM)
        elif kind == "creel":
            c = at(-3.0, 1.0)
            b = F.poly([(c[0] - 1.8, c[1] - 1.6), (c[0] + 1.6, c[1] - 1.6), (c[0] + 1.4, c[1] + 2.2),
                        (c[0] - 1.6, c[1] + 2.2)])
            det = R.empty(W, H)
            for yy in (-0.6, 0.8):
                det |= F.line((c[0] - 1.6, c[1] + yy), (c[0] + 1.4, c[1] + yy))
            cv.seg(b, 3, base=4, top=1, bottom=1, back=1, details=[(det, 3)])
            cv.put(_px(F, c[0] + 0.4, c[1] - 2.2), GREY[5], 3, ch=SECONDARY)   # a fish tail
        elif kind == "satchel":
            c = at(-2.6, 1.2)
            cv.put(F.line((2.0, -6.6), (-1.6, -1.4)), GREY[2], 3, ch=TRIM)
            cv.seg(F.ell(c[0], c[1], 2.0, 1.6), 3, base=4, top=1, bottom=1, back=1)
            cv.seg(F.ell(c[0] - 0.4, c[1] - 2.0, 1.0, 1.2, 0.5), 3, base=5, ch=SECONDARY)   # leaves
        elif kind == "hammer":
            c = at(2.8, 1.0)
            cv.put(F.line((c[0], c[1] - 1.6), (c[0] + 0.4, c[1] + 3.2)), GREY[3], 3, ch=SECONDARY)
            cv.seg(F.poly([(c[0] - 1.4, c[1] - 2.6), (c[0] + 1.6, c[1] - 2.6), (c[0] + 1.6, c[1] - 1.2),
                           (c[0] - 1.4, c[1] - 1.2)]), 3, base=4, ch=TRIM)
        elif kind == "vials":
            for k, x in enumerate((-2.2, -0.6, 1.0, 2.6)):
                vm = F.poly([(x - 0.5, -2.8), (x + 0.5, -2.8), (x + 0.6, -0.4), (x - 0.6, -0.4)])
                cv.put(vm, GREY[6], 3, ch=TRIM if k % 2 else SECONDARY, glow=glow)
        elif kind == "ladle":
            c = at(2.6, 0.8)
            cv.put(F.line((c[0], c[1] - 1.6), (c[0] + 0.4, c[1] + 2.6)), GREY[4], 3, ch=TRIM)
            cv.seg(F.ell(c[0] + 0.5, c[1] + 3.2, 1.1, 0.8), 3, base=5, ch=TRIM)
            cv.put(F.line((c[0] + 1.4, c[1] - 1.2), (c[0] + 1.8, c[1] + 1.6)), GREY[5], 3, ch=SECONDARY)
        elif kind == "mapcase":
            c = at(-2.4, 0.6)
            cv.seg(F.taper((c[0] - 1.4, c[1] - 1.0), (c[0] + 0.8, c[1] + 3.4), 1.0, 1.0), 3, base=4,
                   top=1, bottom=1, back=1, details=[(F.ell(c[0] + 0.8, c[1] + 3.4, 1.0, 0.6), 2)])
        elif kind == "bell":
            c = at(2.8, 1.4)
            cv.put(F.line((2.6, -1.0), (c[0], c[1] - 1.0)), GREY[2], 3, ch=SECONDARY)
            cv.seg(F.poly([(c[0] - 0.8, c[1] - 1.0), (c[0] + 0.8, c[1] - 1.0), (c[0] + 1.4, c[1] + 1.4),
                           (c[0] - 1.4, c[1] + 1.4)]), 3, base=5, ch=TRIM)
        elif kind == "purse":
            c = at(2.4, 1.2)
            cv.seg(F.ell(c[0], c[1] + 0.4, 1.4, 1.4), 3, base=4, top=1, bottom=1, back=1)
            cv.put(_pxs(F, [(c[0] - 0.6, c[1] - 1.0), (c[0] + 0.6, c[1] - 1.0)]), GREY[2], 3, ch=SECONDARY)
            cv.put(_px(F, c[0] + 0.4, c[1] + 0.4), GREY[6], 3, ch=TRIM)
        elif kind == "sprig":
            c = at(2.6, 1.0)
            cv.put(F.line((c[0], c[1] - 1.6), (c[0] + 0.2, c[1] + 2.4)), GREY[3], 3, ch=SECONDARY)
            for (x, y) in ((-0.8, 0.2), (0.9, 0.8), (-0.6, 1.8)):
                cv.put(R.dilate(_px(F, c[0] + x, c[1] + y)) & ~has(cv), GREY[5], 3, ch=SECONDARY)
            cv.put(_pxs(F, [(c[0] + 0.2, c[1] + 2.8), (c[0] - 0.8, c[1] - 1.2)]), GREY[6], 3, ch=TRIM, glow=glow)
        elif kind == "float":   # a glass net float in its rope
            c = at(3.0, 2.8)
            ball = F.ell(c[0], c[1], 2.5, 2.5)
            cv.put(F.line((2.8, -1.0), (c[0], c[1] - 2.4)), GREY[4], 3, ch=SECONDARY)
            cv.seg(ball, 3, base=5, top=0, bottom=1, back=1, ch=TRIM)
            net = F.line((c[0] - 2.4, c[1] + 0.2), (c[0] + 2.4, c[1] + 0.2)) | F.line((c[0], c[1] - 2.4), (c[0], c[1] + 2.4))
            cv.put(net & ball, GREY[4], 3, ch=SECONDARY)
            cv.put(_px(F, c[0] + 1.0, c[1] - 1.2), GREY[6], 3, ch=TRIM, glow=glow)
            cv.put(_px(F, c[0] - 1.0, c[1] - 1.2), GREY[6], 3, ch=TRIM, glow=glow)
        elif kind == "pearls":   # a double string of pearls slung from the belt, one of them lit
            string = [at(x, y) for x, y in ((-3.4, -0.4), (-2.4, 1.6), (-0.8, 3.0), (1.2, 3.2), (2.8, 1.8), (3.8, -0.4))]
            ln = R.empty(W, H)
            for a, b in zip(string, string[1:]):
                ln |= F.line(a, b)
            cv.put(R.dilate(ln), GREY[1], 3, ch=PRIMARY)
            cv.put(ln, GREY[4], 3, ch=PRIMARY)
            for q in string[1:-1]:
                cv.put(_px(F, *q), GREY[6], 3, ch=PRIMARY)
            q = at(0.4, 5.2)
            cv.seg(F.ell(q[0], q[1], 1.6, 1.6), 3, base=6, top=0, bottom=0, back=0, ch=SECONDARY, glow=glow)
    return draw


HIPS = [
    ("Belt Pouch", hip("pouch")), ("Belt Lantern", hip("lantern", glow=True)), ("Chained Tome", hip("book")),
    ("Hip Flask", hip("flask")), ("Key Ring", hip("keys")), ("Fishing Creel", hip("creel")),
    ("Herb Satchel", hip("satchel")), ("Hammer Loop", hip("hammer")), ("Bottle Bandolier", hip("vials", glow=True)),
    ("Ladle and Spoon", hip("ladle")), ("Map Case", hip("mapcase")), ("Bell Charm", hip("bell")),
    ("Coin Purse", hip("purse")), ("Glowmoss Sprig", hip("sprig", glow=True)),
    # the Slackwater (act 5)
    ("Glass Float", hip("float", glow=True)), ("Pearl String", hip("pearls", glow=True)),
]


# ---------------------------------------------------------------------------
# Face accessories (new `face_acc` layer)
# ---------------------------------------------------------------------------

EX = (2.1, 4.4)


def face_acc(kind, glow=False):
    def draw(sk, cv, v):
        hf = P.head_frame(sk)
        F = tf_of(sk)
        sw, lift = sk.pose.hair
        if kind == "glasses":
            for x in EX:
                ring = hf.ell(x, 0.6, 1.3, 1.2) & ~hf.ell(x, 0.6, 0.55, 0.5)
                cv.put(ring, GREY[2], 4, ch=TRIM)
            cv.put(_px(hf, 3.2, 0.2), GREY[2], 4, ch=TRIM)
            cv.put(hf.line((0.8, 0.2), (-1.6, -0.6)), GREY[2], 4, ch=TRIM)
        elif kind == "halfmoon":
            for x in EX:
                cv.put(hf.line((x - 0.9, 1.4), (x + 0.9, 1.4)), GREY[2], 4, ch=TRIM)
            cv.put(hf.line((0.8, 1.2), (-1.6, -0.4)), GREY[3], 4, ch=TRIM)
        elif kind == "monocle":
            x = EX[1]
            cv.put(hf.ell(x, 0.6, 1.5, 1.4) & ~hf.ell(x, 0.6, 0.6, 0.5), GREY[5], 4, ch=TRIM)
            cv.put(hf.line((x - 0.6, 2.0), (x - 1.6, 5.4)), GREY[4], 4, ch=TRIM)
        elif kind == "goggles":
            cv.put(hf.line((-5.6, 0.0), (1.0, 0.0)) | hf.line((-5.6, 1.0), (1.0, 1.0)), GREY[2], 4, ch=SECONDARY)
            for x in EX:
                rim = hf.ell(x + 0.4, 0.6, 1.6, 1.6)
                lens = hf.ell(x + 0.4, 0.6, 0.9, 0.9)
                cv.seg(rim, 4, base=5, top=1, bottom=1, back=0, ch=TRIM, details=[(lens, 3)])
                cv.paint(lens, ch=SECONDARY, glow=glow)
        elif kind == "shades":
            band = hf.poly([(0.6, -0.4), (6.0, -0.6), (6.0, 1.4), (0.8, 1.4)])
            cv.seg(band, 4, base=2, top=1, bottom=0, back=0, ch=SECONDARY,
                   details=[(hf.line((2.0, -0.2), (5.4, -0.2)), 5)])
            cv.put(hf.line((0.6, 0.2), (-3.6, -0.6)), GREY[2], 4, ch=TRIM)
        elif kind == "scarf":       # around the neck, tail blowing back
            wrap = F.ell(-0.4, -7.6, 3.8, 1.9)
            tail = F.taper((-3.0, -7.4), (-6.4 - sw * 3.0, -4.0 - sw * 2.4 + lift * 1.2), 1.1, 0.7)
            cv.seg(tail, 3, base=3, top=0, bottom=1, back=0)
            cv.seg(wrap, 3, base=4, top=1, bottom=1, back=1, details=[(F.line((-2.0, -8.0), (1.6, -7.2)), 5)])
            cv.paint(F.line((-6.0 - sw * 3.0, -4.2), (-5.0 - sw * 2.0, -5.4)) & has(cv), ch=TRIM)
        elif kind == "facescarf":   # lower face covered
            m = hf.poly([(-1.0, 1.8), (6.0, 1.6), (6.0, 4.6), (2.0, 6.2), (-1.4, 5.6)])
            m &= hf.ell(0.0, 0.4, 6.4, 6.0) | hf.poly([(-1.4, 1.8), (6.2, 1.8), (6.2, 6.4), (-1.4, 6.4)])
            cv.seg(R.clean(m), 4, base=4, top=1, bottom=1, back=1,
                   details=[(hf.line((0.0, 3.4), (5.4, 3.0)), 3)])
        elif kind == "domino":
            m = hf.poly([(0.8, -0.6), (6.0, -0.8), (6.2, 1.8), (0.8, 1.8)]) & ~(_px(hf, EX[0], 0.6) | _px(hf, EX[1], 0.6))
            cv.seg(m, 4, base=3, top=1, bottom=0, back=0, outline=False)
            cv.put(hf.line((0.6, 0.4), (-3.8, -0.4)), GREY[2], 4, ch=TRIM)
        elif kind == "kilnmask":
            m = hf.poly([(0.4, -3.6), (6.4, -3.4), (6.8, 2.8), (4.4, 5.4), (0.6, 5.0)])
            cv.seg(R.clean(m), 4, base=4, top=1, bottom=1, back=1,
                   details=[(hf.line((1.0, 3.8), (5.6, 3.4)), 2)])
            cv.put(_px(hf, EX[0], 0.6) | _px(hf, EX[1], 0.6) | _px(hf, EX[1] + 0.9, 0.6), GREY[6], 4,
                   ch=TRIM, glow=True)
        elif kind == "veil":
            m = hf.poly([(0.6, 2.0), (6.2, 1.8), (6.4, 7.0), (0.4, 7.4)])
            fringe = R.empty(W, H)
            for k in range(4):
                fringe |= _px(hf, 1.0 + k * 1.6, 7.6)
            cv.seg(R.clean(m), 4, base=5, top=0, bottom=1, back=0, details=[(hf.line((1.0, 4.4), (6.0, 4.2)), 4)])
            cv.put(fringe, GREY[6], 4, ch=TRIM)
        elif kind == "warpaint":
            for x in EX:
                cv.put(_px(hf, x, 2.2) | _px(hf, x + 0.8, 2.2), GREY[5], 4)
            cv.put(_px(hf, 3.2, -2.0) | _px(hf, 3.2, -1.0), GREY[5], 4, ch=SECONDARY)
        elif kind == "bandage":
            cv.put(hf.line((-1.6, -2.6), (5.6, -1.0)), GREY[6], 4)
            cv.put(hf.line((-1.6, -1.6), (5.6, 0.0)) & ~(_px(hf, EX[0], 0.0) | _px(hf, EX[1], 0.0)), GREY[5], 4)
            cv.put(_px(hf, 4.8, -0.8), GREY[3], 4, ch=TRIM)
        elif kind == "leafmask":
            m = R.empty(W, H)
            for (x, y, r) in ((1.6, 0.4, 0.4), (3.4, -0.2, -0.2), (5.2, 0.4, 0.3)):
                m |= hf.ell(x, y, 1.4, 0.9, r)
            m &= ~(_px(hf, EX[0], 0.6) | _px(hf, EX[1], 0.6))
            cv.seg(R.clean(m), 4, base=4, top=1, bottom=1, back=0, details=[(hf.line((1.0, 0.4), (5.8, 0.2)), 3)])
            cv.put(_px(hf, 0.2, -0.8), GREY[6], 4, ch=TRIM, glow=glow)
        elif kind == "gems":
            cv.put(_px(hf, 3.2, -2.2), GREY[6], 4, ch=TRIM, glow=glow)
            for x in EX:
                cv.put(_px(hf, x + 0.4, 2.2), GREY[5], 4, ch=TRIM, glow=glow)
        elif kind == "soot":
            cv.put(_pxs(hf, [(1.4, 2.4), (2.4, 2.8), (5.0, 1.8), (4.0, -1.6)]), GREY[2], 4)
        elif kind == "filter":
            m = hf.poly([(1.4, 1.6), (6.4, 1.4), (6.6, 4.6), (1.6, 4.8)])
            can = hf.ell(6.4, 4.0, 1.5, 1.5)
            cv.seg(m, 4, base=4, top=1, bottom=1, back=0, details=[(hf.line((2.4, 3.0), (5.8, 2.8)), 3)])
            cv.seg(can, 4, base=4, top=1, bottom=1, back=0, ch=SECONDARY,
                   details=[(hf.line((5.4, 4.0), (7.4, 4.0)), 2)])
            cv.put(hf.line((1.4, 2.0), (-3.6, -0.2)), GREY[2], 4, ch=TRIM)
        elif kind == "barnacle":   # shell grown over the near half of the face; the far eye is free
            m = hf.poly([(-1.6, -3.4), (1.6, -4.2), (3.8, -2.8), (3.6, 1.8), (3.0, 4.8), (0.0, 5.0), (-1.8, 1.6)])
            cv.seg(R.clean(m), 4, base=5, top=1, bottom=1, back=1, ch=SECONDARY)
            for (x, y) in ((1.2, -2.6), (-0.6, -0.6), (0.0, 2.2), (2.2, 3.2)):   # barnacles: a lit rim, a shaded mouth
                cv.put(_px(hf, x, y) | _px(hf, x - 1.0, y), GREY[6], 4, ch=SECONDARY)
                cv.put(_px(hf, x, y + 1.0) & m, GREY[2], 4, ch=SECONDARY)
            cv.put(hf.ell(EX[0], 0.6, 1.1, 1.0) & m, GREY[2], 4, ch=PRIMARY)   # a dark socket, a spark in it
            cv.put(_px(hf, EX[0], 0.6), GREY[6], 4, ch=TRIM, glow=glow)
    return draw


FACE_ACCS = [
    ("Round Glasses", face_acc("glasses")), ("Monocle", face_acc("monocle")),
    ("Lowered Goggles", face_acc("goggles")), ("Neck Scarf", face_acc("scarf")),
    ("Face Scarf", face_acc("facescarf")), ("Domino Mask", face_acc("domino")),
    ("Kiln Mask", face_acc("kilnmask")), ("Mender's Face Veil", face_acc("veil")),
    ("War Paint", face_acc("warpaint")), ("Head Bandage", face_acc("bandage")),
    ("Half-Moon Spectacles", face_acc("halfmoon")), ("Shade Visor", face_acc("shades")),
    ("Leaf Mask", face_acc("leafmask", glow=True)), ("Geode Face-Gems", face_acc("gems", glow=True)),
    ("Soot Smudges", face_acc("soot")), ("Filter Mask", face_acc("filter")),
    ("Glowing Goggles", face_acc("goggles", glow=True)),
    ("Barnacle Half-Mask", face_acc("barnacle", glow=True)),
]


def _w(fn):
    return lambda sk, cv, v: fn(sk, cv, v)


def register(V):
    V["cape"] += [(n, _w(f)) for n, f in BACKS]
    V["hip"] = [(n, _w(f)) for n, f in HIPS]
    V["face_acc"] = [(n, _w(f)) for n, f in FACE_ACCS]
