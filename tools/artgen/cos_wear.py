"""Round-3 clothing: parametric tops and bottoms (`top(spec)`, `bottom(spec)`).

A spec is a small dict of design choices (sleeves, hem, collar, belt, armour bits, glow
accents). Every garment has three dye channels: the main cloth (PRIMARY), a second cloth such as
sleeves, an apron or a lining (SECONDARY) and trim (belts, edges, buttons, studs: TRIM). Glow
accents (`glow` in the spec) stay lit in the dark.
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


def _px(F, x, y):
    return P._px(F, x, y)


def _pxs(F, pts):
    m = R.empty(W, H)
    for x, y in pts:
        m |= _px(F, x, y)
    return m


def _local(F):
    """Every pixel's (x, y) in the frame F (so salt, nets and the like turn with the body)."""
    X, Y = R.grid(W, H)
    dx, dy = X - F.o[0], Y - F.o[1]
    return dx * F.c + dy * F.s, dy * F.c - dx * F.s


def _barnacles(F, cv, pts, on, slot, ch=SECONDARY):
    """Little cream rings with a dark mouth, on the pixels of `on`."""
    for x, y in pts:
        cv.put(R.dilate(_px(F, x, y)) & on, GREY[6], slot, ch=ch)
    for x, y in pts:
        cv.put(_px(F, x, y) & on, GREY[2], slot, ch=ch)


SLEEVE_FRAC = {"cap": 0.45, "short": 0.65, "elbow": 1.0, "long": 1.85, "bell": None, "puff": None}


def _arm(sk, cv, front, spec):
    kind = spec.get("sleeve", "long")
    if kind is None:
        return None
    ch = spec.get("sleeve_ch", PRIMARY)
    slot = 5 if front else 1
    base = None if front else 3
    r = spec.get("sleeve_r", 1.6)
    if kind == "bell":
        sh, el, hd = ((sk.sh_f, sk.el_f, sk.hand_f) if front else (sk.sh_b, sk.el_b, sk.hand_b))
        end = (el[0] + (hd[0] - el[0]) * 0.75, el[1] + (hd[1] - el[1]) * 0.75)
        m = R.capsule(W, H, sh, el, r) | R.tapered(W, H, el, end, r, r + 0.9)
    elif kind == "puff":
        sh, el = (sk.sh_f, sk.el_f) if front else (sk.sh_b, sk.el_b)
        mid = ((sh[0] + el[0]) / 2, (sh[1] + el[1]) / 2)
        m = R.ellipse(W, H, mid[0], mid[1], 2.3, 2.3) | P._sleeve(sk, front, 1.85, r=1.35)
    else:
        m = P._sleeve(sk, front, SLEEVE_FRAC[kind], r=r)
    det = []
    if kind == "long" and spec.get("cuff", True):
        hd = sk.hand_f if front else sk.hand_b
        cuff = m & R.ellipse(W, H, hd[0], hd[1], 2.6, 2.6)
        det.append((cuff, 3))
    with cv.channel(ch):
        cv.seg(m, slot, base=base, details=det)
        if kind == "long" and spec.get("cuff_trim"):
            hd = sk.hand_f if front else sk.hand_b
            cv.paint(m & R.ellipse(W, H, hd[0], hd[1], 2.4, 2.4), ch=TRIM)
    if spec.get("pauldron"):
        _pauldron(sk, cv, front, spec)
    return m


def _pauldron(sk, cv, front, spec):
    kind = spec["pauldron"]
    sh = sk.sh_f if front else sk.sh_b
    slot = 5 if front else 1
    base = 4 if front else 3
    x, y = sh[0] + (0.3 if front else -0.2), sh[1] + 0.3
    glow = "crystal" in spec.get("glow", ()) and kind == "crystal"
    with cv.channel(TRIM if kind in ("plate", "spike", "crystal") else SECONDARY, glow=False):
        if kind == "round":
            cv.seg(R.ellipse(W, H, x, y, 2.5, 2.2), slot, base=base,
                   details=[(R.line(W, H, (x - 1.6, y + 1.0), (x + 1.6, y + 1.0)), 3)])
        elif kind == "plate":
            m = R.ellipse(W, H, x, y, 2.8, 2.0) | R.ellipse(W, H, x, y + 1.6, 2.4, 1.4)
            cv.seg(m, slot, base=base, details=[(R.line(W, H, (x - 2, y + 0.8), (x + 2, y + 0.8)), 2)])
        elif kind == "spike":
            cv.seg(R.ellipse(W, H, x, y, 2.4, 2.0), slot, base=base)
            cv.seg(R.polygon(W, H, [(x - 1.2, y - 1.0), (x - 0.2, y - 4.2), (x + 0.8, y - 1.0)]), slot,
                   base=base + 1)
        elif kind == "crystal":
            m = R.polygon(W, H, [(x - 2.4, y + 0.6), (x - 1.6, y - 3.6), (x - 0.4, y - 0.8),
                                 (x + 0.4, y - 4.8), (x + 1.4, y - 0.4), (x + 2.4, y - 2.4),
                                 (x + 2.6, y + 1.4)])
            cv.seg(m, slot, base=base + 1, glow=glow)
        elif kind == "leaf":
            m = R.ellipse(W, H, x - 0.6, y - 0.6, 2.6, 1.6, -0.5) | R.ellipse(W, H, x + 0.8, y, 2.2, 1.4, 0.4)
            with cv.channel(SECONDARY):
                cv.seg(m, slot, base=base, details=[(R.line(W, H, (x - 2.4, y), (x + 2.2, y)), 3)])
        elif kind == "shell":   # a ribbed scallop with a pale lip
            m = R.polygon(W, H, [(x - 0.8, y - 2.8), (x + 0.8, y - 2.8), (x + 3.2, y - 0.4), (x + 2.8, y + 1.8),
                                 (x, y + 2.6), (x - 2.8, y + 1.8), (x - 3.2, y - 0.4)])
            ribs = R.empty(W, H)
            for k in (-2.4, 0.0, 2.4):
                ribs |= R.line(W, H, (x, y - 2.4), (x + k, y + 1.6))
            cv.seg(m, slot, base=base, top=1, bottom=0, back=0, details=[(ribs, base + 1)])
            cv.put(m & ~R.shift(m, 0, -1), GREY[6], slot, ch=PRIMARY)
        elif kind == "fur":
            m = R.ellipse(W, H, x, y, 2.8, 2.2)
            with cv.channel(SECONDARY):
                cv.seg(m, slot, base=base + 1, details=[(R.dilate(_px(tf_of(sk), 0, 0)) & m, 3)])


HEMS = {"waist": None, "hip": 2.8, "thigh": 5.0, "knee": 7.6, "ankle": 9.4}


def top(spec):
    """Returns a draw function for a top described by `spec`."""

    def draw(sk, cv, v):
        F = tf_of(sk)
        flow = sk.pose.cape
        _arm(sk, cv, False, spec)
        grow = spec.get("grow", 0.5)
        body = P.torso_mask(sk, grow=grow, hem=-2.4, top=7.0)
        hem_y = HEMS[spec.get("hem", "hip")]
        skirt = R.empty(W, H)
        if hem_y is not None:
            fl = spec.get("flare", 0.4 + 0.15 * hem_y)
            back = -3.6 - fl - flow * (0.25 * hem_y)
            pts = [(-3.4 - grow * 0.4, -1.0), (3.4 + grow * 0.4, -1.0), (3.6 + fl, hem_y),
                   (1.0, hem_y + 0.4), (-1.6, hem_y + 0.4), (back, hem_y - 0.2)]
            if spec.get("tatter"):
                pts = pts[:3] + [(2.4, hem_y - 1.4), (1.2, hem_y + 0.4), (-0.2, hem_y - 1.2),
                                 (-1.6, hem_y + 0.6), (-2.8, hem_y - 1.0), (back, hem_y + 0.2)]
            if spec.get("split"):  # coat tails split at the front
                pts = [(-3.4, -1.0), (3.4, -1.0), (3.6 + fl * 0.5, hem_y * 0.45), (1.6, hem_y * 0.4),
                       (0.6, hem_y), (-1.6, hem_y + 0.4), (back, hem_y - 0.2)]
            skirt = R.clean(F.poly(pts))
        det = []
        if spec.get("quilt"):
            q = R.empty(W, H)
            for yy in range(-6, int(hem_y or 0) + 1, 2):
                q |= F.line((-4, yy), (4, yy))
            det.append((q, 3))
        if spec.get("ribbed"):
            q = R.empty(W, H)
            for xx in range(-3, 4, 2):
                q |= F.line((xx, -6.4), (xx, (hem_y or -2.4) - 0.4))
            det.append((q, 3))
        if spec.get("scales"):
            sc = R.empty(W, H)
            for row in range(-6, int(hem_y or 0) + 1, 2):
                off = 0 if (row // 2) % 2 else 1
                for col in range(-4 + off, 5, 2):
                    sc |= _px(F, col, row)
            det.append((sc, 3))
        with cv.channel(spec.get("body_ch", PRIMARY)):
            cv.seg(body | skirt, 3, top=1, bottom=1, back=1, details=det)
        whole = body | skirt
        # second cloth / trims, painted onto what was just drawn
        if spec.get("apron"):
            ap = F.poly([(0.0, -5.6), (3.8, -5.6), (4.0, (hem_y or 2.0) + 0.2), (0.4, (hem_y or 2.0) + 0.2)])
            with cv.channel(SECONDARY):
                cv.seg(ap & whole, 3, top=0, bottom=1, back=1, base=5)
            cv.put(F.line((0.2, -5.6), (-2.6, -7.4)) & ~whole, GREY[2], 3, ch=TRIM)
        if spec.get("tabard"):
            tb = F.poly([(-1.0, -7.2), (3.4, -7.2), (3.6, (hem_y or 2.0) + 0.6), (-0.4, (hem_y or 2.0) + 0.6)])
            with cv.channel(SECONDARY):
                cv.seg(tb, 3, top=1, bottom=1, back=1, base=4,
                       details=[(F.line((0.6, -6.2), (1.6, (hem_y or 2.0)), ), 5)])
            if spec.get("emblem"):
                cv.put(R.dilate(_px(F, 1.4, -4.2)), GREY[6], 3, ch=TRIM,
                       glow="emblem" in spec.get("glow", ()))
        if spec.get("open_front"):
            inner = F.poly([(1.2, -7.0), (3.8, -7.0), (3.8, -1.0), (2.0, -1.0)]) & whole
            cv.paint(inner, ch=SECONDARY)
            cv.rgba[inner] = GREY[5]
        if spec.get("lining"):
            cv.paint(whole & ~R.erode(whole) & ~R.shift(whole, 0, -1), ch=SECONDARY)
        if spec.get("hem_trim") and hem_y is not None:
            band = whole & ~R.shift(whole, 0, -1)
            band |= R.shift(band, 0, -1) & whole
            cv.paint(band, ch=TRIM)
        if spec.get("placket"):
            pl = F.line((1.8, -6.6), (2.2, hem_y if hem_y is not None else -2.0)) & whole
            cv.rgba[pl] = GREY[3]
            cv.paint(pl, ch=TRIM, glow="seam" in spec.get("glow", ()))
            if "seam" in spec.get("glow", ()):
                cv.rgba[pl] = GREY[6]
        if spec.get("buttons"):
            bt = _pxs(F, [(2.4, -5.4), (2.4, -3.4), (2.4, -1.4)]) & whole
            cv.rgba[bt] = GREY[6]
            cv.paint(bt, ch=TRIM)
        if spec.get("belt"):
            belt = F.poly([(-4.4, -0.6), (4.4, -0.6), (4.4, 0.6), (-4.4, 0.6)]) & whole
            kind = spec["belt"]
            cv.rgba[belt] = GREY[2] if kind == "belt" else GREY[4]
            cv.paint(belt, ch=TRIM if kind == "belt" else SECONDARY)
            if kind == "belt":
                bk = R.dilate(_px(F, 2.0, 0.0)) & belt
                cv.rgba[bk] = GREY[6]
            elif kind == "rope":   # two turns of rope, a hanging end
                lx, _ = _local(F)
                cv.rgba[belt & (np.floor(lx).astype(int) % 2 == 0)] = GREY[6]
                end = F.line((2.6, 0.6), (3.0 - flow * 1.4, 4.4))
                cv.put(end, GREY[5], 3, ch=SECONDARY)
                cv.put(R.dilate(_px(F, 3.0 - flow * 1.4, 4.6)) & cv_has(cv), GREY[5], 3, ch=SECONDARY)
            elif kind == "sash":
                tail = F.taper((-3.0, 0.2), (-5.4 - flow * 3.0, 3.6 - flow * 2.0), 0.9, 0.6)
                with cv.channel(SECONDARY):
                    cv.seg(tail & ~whole, 3, base=4, top=0, bottom=1, back=0)
        if spec.get("patches"):
            for (x, y) in ((-2.2, -4.4), (1.0, 1.6) if hem_y else (0.8, -2.0)):
                pm = F.poly([(x - 0.9, y - 0.9), (x + 0.9, y - 0.9), (x + 0.9, y + 0.9), (x - 0.9, y + 0.9)]) & whole
                cv.rgba[pm] = GREY[5]
                cv.paint(pm, ch=SECONDARY)
                cv.put(R.dilate(pm) & ~pm & whole, GREY[3], 3)
        if spec.get("laces"):
            for yy in (-5.6, -4.0, -2.4):
                cv.put(_px(F, 1.6, yy) | _px(F, 2.6, yy + 0.8), GREY[6], 3, ch=TRIM)
        if spec.get("pocket"):
            cv.put(F.line((-2.6, -3.6), (-0.4, -3.6)) & whole, GREY[3], 3, ch=TRIM)
        g = spec.get("glow", ())
        if "spots" in g:
            sp = _pxs(F, [(-2.2, -4.6), (-0.6, -2.0), (1.2, -5.8), (-2.8, 1.2), (0.6, 2.4)]) & whole
            cv.rgba[sp] = GREY[6]
            cv.paint(sp, ch=TRIM, glow=True)
        if "core" in g:
            c = F.ell(0.6, -4.4, 1.4, 1.4) & whole
            cv.rgba[c] = GREY[6]
            cv.paint(c, ch=TRIM, glow=True)
            ring = R.dilate(c) & ~c & whole
            cv.rgba[ring] = GREY[2]
            cv.paint(ring, ch=TRIM)
        if "runes" in g:
            rn = (_pxs(F, [(-2.0, -5.4), (-2.0, -4.4), (-1.0, -4.4), (0.8, -2.6), (1.4, -1.6)])
                  | F.line((-2.6, 2.0), (-0.6, 2.0))) & whole
            cv.rgba[rn] = GREY[6]
            cv.paint(rn, ch=TRIM, glow=True)
        if "hem" in g and hem_y is not None:
            band = whole & ~R.shift(whole, 0, -1)
            cv.rgba[band] = GREY[6]
            cv.paint(band, ch=TRIM, glow=True)
        collar = spec.get("collar")
        if collar == "v":
            vc = F.line((1.2, -7.0), (2.4, -5.0)) | F.line((2.4, -5.0), (3.0, -7.0))
            cv.put(vc & whole, GREY[2], 3, ch=TRIM)
        elif collar == "high":
            hc = F.poly([(-1.4, -8.4), (2.6, -8.4), (2.8, -6.4), (-1.6, -6.2)])
            with cv.channel(spec.get("collar_ch", TRIM)):
                cv.seg(hc, 3, top=1, bottom=0, back=0, base=5)
        elif collar == "big":
            bc = F.poly([(-3.8, -7.6), (2.8, -7.6), (3.2, -5.2), (0.4, -4.4), (-3.8, -5.0)])
            with cv.channel(SECONDARY):
                cv.seg(bc, 3, top=1, bottom=1, back=1, base=5,
                       details=[(F.line((-3.4, -5.6), (0.4, -5.0)), 3)])
        elif collar == "fur":
            fc = F.ell(-0.4, -7.6, 4.0, 2.0)
            fur = R.empty(W, H)
            for k in range(-4, 4):
                fur |= _px(F, k + 0.3, -6.0 + (0.5 if k % 2 else 0))
            with cv.channel(SECONDARY):
                cv.seg(R.clean(fc | fur), 3, base=5, top=1, bottom=1, back=1)
        elif collar == "cowl":
            cw = F.ell(-1.2, -7.4, 4.2, 2.4) | F.poly([(-5.0, -8.0), (-1.0, -8.4), (-2.0, -4.0), (-5.4, -4.6)])
            with cv.channel(spec.get("collar_ch", SECONDARY)):
                cv.seg(R.clean(cw), 3, base=4, top=1, bottom=1, back=1,
                       details=[(F.line((-3.6, -7.4), (-3.2, -5.0)), 3)])
        elif collar == "shawl":
            sw = F.poly([(-4.4, -7.8), (3.4, -7.8), (4.2, -3.6), (1.2, -2.2), (-4.6, -3.4)])
            with cv.channel(SECONDARY):
                cv.seg(R.clean(sw), 3, base=4, top=1, bottom=1, back=1,
                       details=[(F.line((-4.2, -4.0), (3.6, -3.8)), 3)])
                fr = R.empty(W, H)
                for k in range(-4, 4, 2):
                    fr |= _px(F, k + 0.5, -2.6 + 0.15 * abs(k))
                cv.put(fr & ~cv_has(cv), GREY[3], 3)
        elif collar == "capelet":   # a mariner's shoulder cape, its edge gone white
            cw = R.clean(F.poly([(-3.6, -8.6), (2.8, -8.6), (4.8, -4.6), (3.0, -3.0), (-0.6, -2.6),
                                 (-5.6 - flow, -3.0)]))
            with cv.channel(PRIMARY):
                cv.seg(cw, 3, base=4, top=1, bottom=1, back=1, details=[(F.line((-2.6, -7.6), (-3.4, -4.0)), 3)])
            lip = cw & ~F.poly([(-14, -20), (14, -20), (14, -4.2), (-14, -4.2)]) & ~R.shift(cw, 0, -1)
            cv.put(lip, GREY[6], 3, ch=SECONDARY)
            cv.put(F.line((-1.2, -8.2), (2.6, -8.2)), GREY[5], 3, ch=SECONDARY)
            cv.put(R.dilate(_px(F, 2.2, -7.0)) & cw, GREY[5], 3, ch=TRIM)
        elif collar == "storm":   # turned up to the ears, pale inside
            hc = F.poly([(-3.6, -10.0), (-1.0, -9.0), (2.2, -9.2), (3.4, -6.4), (-3.4, -6.0)])
            cv.seg(R.clean(hc), 3, top=1, bottom=1, back=1, base=4, ch=PRIMARY)
            cv.put(F.line((0.8, -8.6), (2.4, -6.4)), GREY[5], 3, ch=SECONDARY)
        if spec.get("crust") and hem_y is not None:
            # salt climbing from the hem in uneven tongues, barnacles above it
            lx, ly = _local(F)
            col = np.floor(lx).astype(int)
            tongue = np.array([[0.0, 1.0, 0.0, 2.0, 1.0][int(c) % 5] for c in col.ravel()]).reshape(col.shape)
            salt = skirt & (ly > hem_y - 0.8 - tongue)
            cv.rgba[salt] = GREY[6]
            cv.paint(salt, ch=SECONDARY)
            _barnacles(F, cv, ((-2.6, hem_y - 4.2), (1.6, hem_y - 3.2)), whole, 3)
        if spec.get("double_buttons"):
            bt = _pxs(F, [(x, y) for x in (0.4, 3.0) for y in (-5.4, -3.2, 2.4)]) & whole
            cv.rgba[bt] = GREY[6]
            cv.paint(bt, ch=TRIM)
        if spec.get("chest_strap"):
            st = F.line((-3.0, -7.0), (3.2, -0.6))
            cv.put(st & whole, GREY[2], 3, ch=TRIM)
        _arm(sk, cv, True, spec)

    return draw


def cv_has(cv):
    return cv.rgba[..., 3] > 0


# ---------------------------------------------------------------------------
# Bottoms
# ---------------------------------------------------------------------------

def _leg_pts(sk, front):
    return ((sk.hip_f, sk.knee_f, sk.ank_f, sk.toe_f) if front else
            (sk.hip_b, sk.knee_b, sk.ank_b, sk.toe_b))


def _lerp(a, b, t):
    return (a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t)


def bottom(spec):
    legs = spec.get("legs", "trousers")
    boots = spec.get("boots", "boots")

    def draw(sk, cv, v):
        F = tf_of(sk)
        flow = sk.pose.cape
        for front, slot in ((False, 0), (True, 2)):
            hp, kn, an, to = _leg_pts(sk, front)
            b = 3 if not front else 4
            # footwear (secondary)
            shoe = R.capsule(W, H, an, to, 1.25)
            boot = R.empty(W, H)
            if boots == "boots":
                boot = R.tapered(W, H, _lerp(kn, an, 0.5), an, 1.75, 1.4)
            elif boots == "tall":
                boot = R.tapered(W, H, _lerp(kn, an, 0.05), an, 1.9, 1.45)
            elif boots == "wader":
                boot = R.capsule(W, H, hp, kn, 2.1) | R.tapered(W, H, kn, an, 2.0, 1.6)
            foot = shoe | boot
            if boots == "sandal":
                foot = R.capsule(W, H, an, to, 1.0)
            if boots != "none":
                with cv.channel(spec.get("boot_ch", SECONDARY)):
                    det = []
                    if boots in ("tall", "boots"):
                        det.append((R.line(W, H, an, to), b - 1))
                    if spec.get("boot_cuff") and boots in ("tall", "boots"):
                        top_pt = _lerp(kn, an, 0.05 if boots == "tall" else 0.5)
                        det.append((R.ellipse(W, H, top_pt[0], top_pt[1], 1.9, 1.0) & foot, 5))
                    cv.seg(foot, slot, base=b - 1, top=1, details=det)
                    if boots == "sandal":
                        cv.put(R.line(W, H, _lerp(kn, an, 0.7), an), GREY[2], slot, ch=TRIM)
                if spec.get("buckles") and boots == "tall":
                    # two buckled straps across the boot shaft (trim)
                    for t in (0.35, 0.7):
                        c = _lerp(kn, an, t)
                        cv.put(R.ellipse(W, H, c[0], c[1], 2.0, 0.5) & foot, GREY[6], slot, ch=TRIM)
            # legs
            if legs in ("trousers", "cargo", "breeches", "riding", "baggy", "tights", "plated",
                        "roots", "crystal"):
                r_th = {"baggy": 2.3, "cargo": 2.0, "breeches": 2.3, "tights": 1.7,
                        "plated": 2.0, "riding": 2.1}.get(legs, 1.9)
                r_sh = {"baggy": 1.9, "tights": 1.4, "breeches": 1.3}.get(legs, 1.5)
                stop = an if boots in ("none", "sandal", "shoe") else _lerp(kn, an, 0.55)
                if legs == "breeches":
                    stop = _lerp(kn, an, 0.25)
                leg = R.capsule(W, H, hp, kn, r_th) | R.tapered(W, H, kn, stop, r_sh + 0.1, r_sh)
                if boots == "wader":
                    leg &= ~foot
                det = []
                if legs == "cargo":
                    pk = R.ellipse(W, H, *_lerp(hp, kn, 0.6), 1.2, 1.0)
                    det.append((pk, b - 1))
                if legs == "riding":
                    det.append((R.line(W, H, hp, kn), b + 1))
                with cv.channel(PRIMARY):
                    cv.seg(leg & ~foot, slot, base=b, details=det)
                if legs == "breeches" and boots not in ("tall", "wader"):
                    sock = R.tapered(W, H, stop, an, 1.4, 1.3) & ~foot
                    with cv.channel(TRIM):
                        cv.seg(sock, slot, base=b + 1, top=0, details=[
                            (R.ellipse(W, H, *_lerp(stop, an, 0.5), 1.4, 0.6), b)])
                if legs == "plated" or spec.get("kneepad"):
                    with cv.channel(TRIM):
                        cv.seg(R.ellipse(W, H, kn[0] + 0.4, kn[1], 1.9, 1.7), slot, base=b + 1, top=1, bottom=1)
                if legs == "roots":
                    rl = R.line(W, H, _lerp(hp, kn, 0.2), _lerp(kn, an, 0.4)) | R.line(
                        W, H, _lerp(kn, an, 0.1), _lerp(hp, kn, 0.7))
                    cv.put(rl & leg, GREY[2], slot, ch=SECONDARY)
                    if "spots" in spec.get("glow", ()):
                        cv.put(R.dilate(R.line(W, H, kn, kn)) & leg & ~foot, GREY[6], slot, ch=TRIM, glow=True)
                if legs == "crystal":
                    sh = R.polygon(W, H, [_lerp(kn, an, 0.1), (kn[0] + 2.6, kn[1] + 1.2), _lerp(kn, an, 0.6)])
                    with cv.channel(TRIM, glow="crystal" in spec.get("glow", ())):
                        cv.seg(sh, slot, base=b + 1, top=1)
                if spec.get("stripe"):
                    st = R.line(W, H, _lerp(hp, kn, 0.0), stop)
                    cv.put(R.shift(st, -1, 0) & leg & ~foot, GREY[5], slot, ch=TRIM)
                if spec.get("patches") and front:
                    pm = R.ellipse(W, H, *_lerp(hp, kn, 0.7), 1.1, 1.1) & leg
                    cv.rgba[pm] = GREY[5]
                    cv.paint(pm, ch=SECONDARY)
                if spec.get("barnacles"):
                    c = _lerp(hp, kn, 0.75)
                    shell = R.ellipse(W, H, c[0] + 0.4, c[1], 1.4, 1.3) & leg & ~foot
                    cv.put(shell, GREY[6], slot, ch=SECONDARY)
                    cv.put(R.ellipse(W, H, c[0] + 0.4, c[1], 0.6, 0.6) & shell, GREY[2], slot, ch=SECONDARY)
                if spec.get("tassets"):
                    # a heavy angular plate hanging over the thigh from the belt (trim)
                    ta = R.polygon(W, H, [(hp[0] - 2.4, hp[1] - 0.6), (hp[0] + 2.6, hp[1] - 0.6),
                                          (kn[0] + 2.8, kn[1] - 1.6), (kn[0] - 1.8, kn[1] - 0.8)])
                    with cv.channel(TRIM):
                        cv.seg(ta & ~foot, slot, base=b + 1, top=1, bottom=1,
                               details=[(R.line(W, H, (hp[0] - 1.6, hp[1] + 1.4), (hp[0] + 2.0, hp[1] + 1.2)), b - 1)])
                if "kneeglow" in spec.get("glow", ()):
                    cv.put(R.ellipse(W, H, kn[0] + 1.2, kn[1], 0.7, 0.7) & leg, GREY[6], slot, ch=TRIM, glow=True)
                if "wings" in spec.get("glow", ()) and boots != "none":
                    wg = R.polygon(W, H, [(an[0] - 1.6, an[1] - 1.0), (an[0] - 3.6, an[1] - 3.2), (an[0] - 0.8, an[1] - 2.0)])
                    cv.put(wg, GREY[6], slot, ch=TRIM, glow=True)
        # hips / skirts
        sk_len = {"skirt": 4.2, "kilt": 4.6, "longskirt": 8.6, "tatters": 8.8, "wrap": 5.0,
                  "pleated": 4.6}.get(legs)
        hips = P._hips(sk, 0.5)
        if sk_len:
            back = -4.6 - flow * (1.0 + sk_len * 0.3)
            pts = [(-3.1, -2.4), (2.9, -2.4), (3.8 + sk_len * 0.15, sk_len), (1.4, sk_len + 0.4),
                   (-1.0, sk_len + 0.5), (back, sk_len - 0.4)]
            if legs == "tatters":
                pts = pts[:3] + [(2.2, sk_len - 1.6), (0.8, sk_len + 0.4), (-0.6, sk_len - 1.2),
                                 (-2.0, sk_len + 0.6), (-3.2, sk_len - 1.4), (back, sk_len)]
            if legs == "wrap":
                pts = [(-3.1, -2.4), (2.9, -2.4), (4.4, sk_len - 1.6), (2.4, sk_len - 2.6),
                       (-1.0, sk_len + 0.4), (back, sk_len - 0.4)]
            skm = R.clean(F.poly(pts))
            det = [(F.line((-3.3, -1.6), (3.0, -1.6)), 2)]
            if legs == "pleated":
                for xx in (-2.2, -0.6, 1.0, 2.6):
                    det.append((F.line((xx, -0.6), (xx + 0.4 * xx / 2, sk_len)), 3))
            else:
                det.append((F.line((0.5, 0.0), (1.2, sk_len - 0.6)), 3))
            with cv.channel(PRIMARY):
                cv.seg(skm | hips, 3, top=1, bottom=1, back=1, details=det)
            if spec.get("hem_trim") or legs == "kilt":
                band = skm & ~R.shift(skm, 0, -1)
                band |= R.shift(band, 0, -1) & skm
                cv.paint(band, ch=TRIM)
            if "hem" in spec.get("glow", ()):
                band = skm & ~R.shift(skm, 0, -1)
                cv.rgba[band] = GREY[6]
                cv.paint(band, ch=TRIM, glow=True)
        else:
            with cv.channel(PRIMARY):
                cv.seg(hips, 3, details=[(F.line((-3.3, -1.8), (3.2, -1.8)), 2)])
        if spec.get("belt"):
            belt = F.poly([(-4.0, -2.6), (3.8, -2.6), (3.8, -1.4), (-4.0, -1.4)]) & cv_has(cv)
            cv.rgba[belt] = GREY[2]
            cv.paint(belt, ch=TRIM)
            cv.rgba[R.dilate(_px(F, 2.2, -2.0)) & belt] = GREY[6]
        if spec.get("pouch"):
            pm = F.ell(-2.8, 0.4, 1.4, 1.4)
            with cv.channel(SECONDARY):
                cv.seg(pm, 3, base=4, top=1, bottom=1, back=1)

    return draw


# ---------------------------------------------------------------------------
# Catalogue of round-3 tops and bottoms: (name, spec)
# ---------------------------------------------------------------------------

TOPS = [
    ("Linen Shirt", dict(sleeve="short", hem="hip", collar="v", placket=True, buttons=True, grow=0.4)),
    ("Quilted Gambeson", dict(sleeve="long", hem="thigh", quilt=True, collar="high", grow=0.7)),
    ("Layered Tabard", dict(sleeve="long", sleeve_ch=SECONDARY, hem="thigh", tabard=True, belt="belt", emblem=True)),
    ("Sailor Blouse", dict(sleeve="elbow", hem="hip", collar="big", grow=0.4)),
    ("Shawl Wrap", dict(sleeve="long", hem="hip", collar="shawl", grow=0.5)),
    ("Laced Jerkin", dict(sleeve=None, hem="hip", laces=True, hem_trim=True, grow=0.6)),
    ("Puff-Sleeve Doublet", dict(sleeve="puff", sleeve_ch=SECONDARY, hem="hip", buttons=True, belt="belt")),
    ("Knit Sweater", dict(sleeve="long", hem="hip", ribbed=True, collar="high", collar_ch=PRIMARY, grow=0.7)),
    # biome sets
    ("Mossbound Tunic", dict(sleeve="elbow", hem="thigh", tatter=True, pauldron="leaf", belt="sash",
                             glow=("spots",))),
    ("Geode Vest", dict(sleeve="short", sleeve_ch=SECONDARY, hem="hip", pauldron="crystal", collar="v",
                        glow=("crystal", "core"), hem_trim=True)),
    ("Cinderforged Coat", dict(sleeve="long", hem="knee", split=True, collar="high", placket=True,
                               pauldron="plate", glow=("seam",), belt="belt")),
    # boss sets
    ("Colossus Plate", dict(sleeve="elbow", hem="thigh", pauldron="plate", scales=True, grow=0.9,
                            glow=("core",), hem_trim=True)),
    ("Ashen Wraith Robe", dict(sleeve="bell", hem="ankle", tatter=True, collar="cowl", glow=("hem",),
                               flare=1.6)),
    # profession sets
    ("Delver's Padded Vest", dict(sleeve="short", sleeve_ch=SECONDARY, hem="hip", quilt=True, chest_strap=True,
                                  pocket=True, grow=0.8)),
    ("Forager's Leaf Poncho", dict(sleeve="elbow", hem="thigh", collar="shawl", pauldron="leaf", tatter=True)),
    ("Angler's Oilskin", dict(sleeve="long", hem="knee", collar="high", buttons=True, pocket=True, grow=0.7)),
    ("Scrounger's Patchwork", dict(sleeve="long", hem="thigh", patches=True, tatter=True, belt="belt")),
    ("Cook's Apron", dict(sleeve="elbow", hem="thigh", apron=True, collar="v")),
    ("Stillworker's Coat", dict(sleeve="long", hem="knee", split=True, open_front=True, pocket=True,
                                buttons=True, cuff_trim=True)),
    ("Smith's Leather Apron", dict(sleeve="short", hem="knee", apron=True, belt="belt", chest_strap=True)),
    # NPC-faction sets
    ("Lamplighter Longcoat", dict(sleeve="long", hem="ankle", split=True, collar="high", buttons=True,
                                  belt="belt", hem_trim=True, flare=1.0)),
    ("Warden Brigandine", dict(sleeve="long", sleeve_ch=SECONDARY, hem="thigh", scales=True, pauldron="spike",
                               belt="belt", grow=0.8)),
    ("Wanderer's Layered Robe", dict(sleeve="bell", sleeve_ch=SECONDARY, hem="knee", collar="shawl", belt="sash",
                                     lining=True)),
    ("Mender's Robe", dict(sleeve="bell", hem="ankle", tabard=True, emblem=True, belt="sash", flare=1.2,
                           glow=("emblem",))),
    ("Cartographer's Coat", dict(sleeve="long", hem="knee", split=True, collar="big", pocket=True, cuff_trim=True)),
    ("Foundry Overalls", dict(sleeve="short", sleeve_ch=SECONDARY, hem="hip", apron=True, chest_strap=True,
                              patches=True)),
    # skill sets
    ("Acrobat's Wrap", dict(sleeve="cap", hem="waist", belt="sash", grow=0.3, collar="v")),
    ("Barkhide Cuirass", dict(sleeve="short", hem="hip", scales=True, pauldron="round", belt="belt", grow=0.9)),
    ("Emberlore Mantle", dict(sleeve="bell", hem="thigh", collar="cowl", glow=("runes",), hem_trim=True)),
    ("Festival Shirt", dict(sleeve="puff", hem="hip", collar="big", buttons=True)),
    # the Galewell (act 4)
    ("Windwarden Wrap", dict(sleeve="long", sleeve_ch=SECONDARY, hem="thigh", collar="shawl", belt="sash",
                             tatter=True, lining=True)),
    ("Gill-Light Mantle", dict(sleeve="bell", hem="knee", collar="cowl", glow=("runes",), flare=1.4,
                               hem_trim=True)),
    ("Deep-Sounded Coat", dict(sleeve="bell", hem="ankle", split=True, collar="cowl", lining=True,
                               glow=("seam",), belt="sash", flare=1.4, cuff_trim=True)),
    # Lantern Trials (the trial shop, seals)
    ("Gloamwalker Coat", dict(sleeve="long", hem="knee", collar="high", belt="belt", cuff_trim=True,
                              glow=("seam",), lining=True)),
    # the Slackwater (act 5): boss set, drop set, the ferrykeeper's own
    ("Lampkeeper's Shell Coat", dict(sleeve="long", hem="knee", split=True, collar="high", collar_ch=SECONDARY,
                                     pauldron="shell", scales=True, placket=True, glow=("seam", "hem"),
                                     flare=1.4, grow=0.6)),
    ("Saltworn Oilcoat", dict(sleeve="long", hem="knee", collar="capelet", crust=True, belt="belt",
                              cuff_trim=True, flare=1.4, grow=0.7)),
    ("Ferrykeeper's Coat", dict(sleeve="long", hem="ankle", split=True, collar="storm", double_buttons=True,
                                belt="rope", pocket=True, lining=True, flare=1.2, grow=0.7)),
]

BOTTOMS = [
    ("Cargo Trousers", dict(legs="cargo", boots="boots", belt=True)),
    ("Wrap Skirt", dict(legs="wrap", boots="sandal", hem_trim=True)),
    ("Puffed Breeches", dict(legs="breeches", boots="shoe")),
    ("Pleated Skirt", dict(legs="pleated", boots="boots", hem_trim=True)),
    ("Riding Trousers", dict(legs="riding", boots="tall", boot_cuff=True)),
    ("Sandalled Leggings", dict(legs="tights", boots="sandal")),
    # biome sets
    ("Mossbound Leggings", dict(legs="roots", boots="sandal", glow=("spots",))),
    ("Geode Greaves", dict(legs="crystal", boots="tall", glow=("crystal",))),
    ("Cinderforged Trousers", dict(legs="plated", boots="boots", belt=True, glow=("kneeglow",))),
    # boss sets
    ("Colossus Greaves", dict(legs="plated", boots="tall", boot_cuff=True, belt=True, tassets=True)),
    ("Wraith Tatters", dict(legs="tatters", boots="none", glow=("hem",))),
    # professions
    ("Delver's Knee-pads", dict(legs="trousers", boots="boots", kneepad=True, pouch=True)),
    ("Angler's Waders", dict(legs="trousers", boots="wader", belt=True)),
    ("Scrounger's Patched Trousers", dict(legs="baggy", boots="boots", patches=True, pouch=True)),
    ("Checked Kitchen Trousers", dict(legs="trousers", boots="shoe", stripe=True)),
    # factions
    ("Warden Legplates", dict(legs="plated", boots="tall", belt=True, stripe=True)),
    ("Mender's Long Skirt", dict(legs="longskirt", boots="shoe", hem_trim=True)),
    ("Lamplighter Boots", dict(legs="riding", boots="tall", boot_cuff=True, stripe=True, buckles=True)),
    # skills
    ("Stride Runners", dict(legs="tights", boots="shoe", stripe=True, glow=("wings",))),
    ("Acrobat's Tights", dict(legs="tights", boots="none", belt=True)),
    # the Galewell (act 4)
    ("Windwarden Leggings", dict(legs="wrap", boots="tall", hem_trim=True)),
    ("Undertow Tatters", dict(legs="tatters", boots="sandal", glow=("hem",))),
    # the Slackwater (act 5)
    ("Saltworn Breeches", dict(legs="breeches", boots="tall", boot_cuff=True, belt=True, barnacles=True)),
]


def register(V):
    V["top"] += [(n, top(s)) for n, s in TOPS]
    V["bottom"] += [(n, bottom(s)) for n, s in BOTTOMS]
