"""Old Fathom's head: skull, eyes and lids, moustache, snags, the crown's street and the old line round it."""
from __future__ import annotations

import numpy as np

import artkit as K
import raster as R
from redraw.fathom_kit import BLOOD, INK, LINE, NIGHT, PEWTER, SKIN, STAR, Sculpt, rope, tidy, wax
from redraw.fathom_beard import brush

W, H = 272, 232
MX, MW, MH = 40, 352, 240
CX = 136
EYES = ((78, 124), (194, 124))       # middle of the left and right eye on the head
EYE_R = 23


def mirror(pts):
    return [(2 * CX - p[0], *p[1:]) for p in pts]


def both(pts):
    return pts, mirror(pts)


CHEEKS = {"calm": 0.0, "breath": 0.5, "full": 1.0, "blow": -0.6}       # how full of breath they are
LIDS = {                              # upper lid at the inner corner, middle, outer corner; lower lid at the middle (of EYE_R, down)
    "wide": (-0.96, -0.88, -0.62, 0.90),
    "open": (-0.62, -0.50, -0.10, 0.80),
    "half": (-0.36, -0.20, 0.12, 0.74),
    "shut": (0.44, 0.60, 0.56, 0.50),
    "worried": (-0.86, -0.56, 0.02, 0.84),
    "worried_half": (-0.50, -0.16, 0.30, 0.78),
    "dazzled": (0.30, 0.40, 0.40, 0.30),
}
SHUT = ("shut", "dazzled")


def _aperture(s, ex, ey, side, state):
    """The hole between the lids. side: -1 left eye, 1 right (its outer corner is on that side)."""
    a, b, c, d = LIDS[state]
    X, Y = R.grid(W, H)
    u = (X - ex) * side / EYE_R                                       # -1 inner .. 1 outer
    up = b + (a - b) * np.clip(-u, 0, 1) ** 1.6 + (c - b) * np.clip(u, 0, 1) ** 1.6
    lo = d - 0.10 * u * u
    v = (Y - ey) / EYE_R
    m = (u * u + v * v < 1.0) & (v > up) & (v < lo)
    return m, np.abs(u) < 1.18, v - up, v - lo


def face(state=("open", "open"), eyes=True, look=(0, 0), cheeks=0.0):
    """The whole head without crown, lines and beard. Lid frames are cut out of it (`lids`), so they always fit."""
    c = Sculpt(W, H)
    b = [c.ball(CX, 122, -30, 113, 106, 78)]
    for s in (-1, 1):
        x = lambda u: CX + s * u  # noqa: E731
        b += [c.ball(x(70), 158, -22, 47, 44, 54), c.ball(x(36), 180, -16, 58, 42, 58)]                        # cheek, jowl
        if cheeks > 0:
            b += [c.ball(x(80 + 8 * cheeks), 184, -14, 40 + 6 * cheeks, 34, 50 + 14 * cheeks)]
    c.part(b, melt=30, tag="skull")
    worry = [st.startswith("worried") for st in state]
    tight = [st == "dazzled" for st in state]
    for s in (-1, 1):
        x = lambda u: CX + s * u  # noqa: E731
        w, d = worry[s > 0], tight[s > 0]
        c.swell(x(57), 124, 30, 22, -20)                                                                       # socket
        c.swell(x(62), 162, 34, 15, 9, deg=s * 10)                                                             # cheek
        c.ridge([(x(4 + 11 * d), 92 - 6 * w + 5 * d), (x(24), 84 - 7 * w + 9 * d), (x(56), 89 + 2 * w + 7 * d), (x(86), 106 + 5 * w + 2 * d), (x(103), 130 + 2 * w)], 19, 14, power=2.6, ends=0.62)    # brow
    if cheeks < 0:
        for s in (-1, 1):                                             # hollow: all of it goes out
            c.swell(CX + s * 66, 182, 26, 18, 16 * cheeks)
    c.ridge([(CX, 80), (CX, 104), (CX, 128), (CX, 146)], 26, 21, power=2.4, ends=0.75)                         # nose
    c.swell(CX, 146, 32, 15, 20)
    for s in (-1, 1):
        x = lambda u: CX + s * u  # noqa: E731
        if worry[s > 0]:
            c.groove([(x(4), 78), (x(17), 70), (x(33), 72)], 5, 2.2)
        if tight[s > 0]:                                                                                        # crow's feet
            for k in (-1, 0, 1):
                c.groove([(x(84), 126 + k * 5), (x(97), 124 + k * 9)], 5, 1.8, smooth=False)
            c.ridge([(x(36), 146), (x(58), 142), (x(80), 145)], 9, 7)
        c.groove([(x(9), 70), (x(34), 63), (x(68), 68), (x(98), 90)], 6, 2.6)                                  # folds over the brow
        c.groove([(x(24), 53), (x(50), 50), (x(78), 58)], 3.6, 2.2)
        c.groove([(x(32), 154), (x(56), 163), (x(80), 158), (x(96), 144)], 5, 2.4)                             # under the eye
        c.groove([(x(48), 171), (x(66), 175), (x(84), 169)], 3.2, 2.0)
        c.groove([(x(7), 88), (x(10), 99), (x(7), 108)], 4, 2.0)                                               # between the brows
        c.groove([(x(100), 152), (x(97), 168), (x(86), 184)], 3.4, 2.4)
    holes = R.empty(W, H)
    for (ex, ey), side, st in zip(EYES, (-1, 1), state):
        hole, near, up, lo = _aperture(c, ex, ey, side, st)
        z0 = float(c.parts[0]["z"][ey, ex]) - 1
        ball = c.ball(ex, ey, z0, EYE_R + 6, EYE_R + 3, 20)
        m = (ball > -1e5) & ~hole
        c.part([ball], mask=m, clip=m, tag="lid", seam=True, bias=0.10)
        if st not in SHUT:                                              # the thick edge of the upper lid
            c.parts[-1]["z"] += np.where(m & (up < 0), 3.0 * np.exp(-((up * EYE_R + 3) / 3.0) ** 2), 0)
            k = 6 if "half" in st else 0
            c.groove([(ex - side * 23, ey - 11), (ex - side * 8, ey - 20 + k), (ex + side * 11, ey - 18 + k), (ex + side * 26, ey - 4)], 3.4, 1.8, ("lid",))
        else:
            c.groove([(ex - side * 24, ey + 8), (ex - side * 8, ey + 14), (ex + side * 10, ey + 14), (ex + side * 25, ey + 9)], 9, 1.6, ("lid",), fade=False)
            c.groove([(ex - side * 20, ey - 7), (ex, ey - 12), (ex + side * 21, ey - 5)], 2.4, 1.8, ("lid",))
        holes |= hole
    if any(tight):                                                # the lamp's light full in its face, from below and in front
        for p in c.parts:
            p["bias"] += 0.10
            p["extra"] = 0.20 * np.clip((c.Y - 60) / 110, 0, 1) * np.clip(1 - ((c.X - CX) / 125) ** 2, 0, 1)
    s = c.render()
    s = tidy(s)
    s.rgba[holes] = 0
    if holes.any():
        s.put(R.dilate(holes) & ~holes, SKIN[0])
    for (ex, ey), side, st in zip(EYES, (-1, 1), state):             # a wet light on the lower lid
        hole, near, up, lo = _aperture(c, ex, ey, side, st)
        rim = R.shift(hole, 0, 2) & ~R.dilate(hole) & (lo > 0)
        if st not in SHUT:
            s.put(rim, SKIN[5])
    if eyes:
        for (ex, ey) in EYES:
            e = eyeball()
            o = K.Spr(W, H)
            o.over(e, ex - 25, ey - 25)
            lk = look[0 if ex < CX else 1] if isinstance(look[0], tuple) else look      # one look, or one for each eye
            pupil(o, ex + lk[0], ey + lk[1])
            m = holes & o.alpha
            s.rgba[m] = o.rgba[m]
    return s, c


def eyeball():
    """Pale starlight, 50x50, middle (25, 25): brightest low down, where the landing's lamps are."""
    s = K.Spr(50, 50)
    s.put(s.ell(25, 25, 24, 24), STAR[2])
    s.put(s.ell(25, 27, 21.5, 20), STAR[3])
    s.put(s.ell(25, 29, 16.5, 14.5), STAR[4])
    return s


def pupil(s, x, y, w=1.0):
    """A lying bar with round ends, a ring of dusk round it, evening in its lower half and one spark."""
    m = s.limb([(x - 7 * w, y + 1), (x + 7 * w, y + 1)], 6.2)
    s.put(s.limb([(x - 7.4 * w, y + 1), (x + 7.4 * w, y + 1)], 8.4), STAR[2])
    s.put(m, NIGHT[0])
    s.put(m & s.limb([(x - 5 * w, y + 4), (x + 5 * w, y + 4)], 1.5), NIGHT[2])
    s.put(s.rect(x + 4, y - 3, x + 7, y - 1) | s.rect(x + 5, y - 4, x + 6, y), STAR[5])


MOUST = {"rest": (0.0, 0), "sway": (0.10, 1), "drawn": (-0.35, 0), "lifted": (0.55, 0), "blown_0": (1.0, 1), "blown_1": (0.86, 2), "hum_0": (0.22, 3), "hum_1": (0.30, 4)}


def moustache(state="rest"):
    """What hides its mouth: two swags of heavy rope from under the nose, over the cheeks and down. MW x MH on the head's
    canvas moved by (MX, 0). The more it blows, the further the ends fly out."""
    out, beat = MOUST[state]
    s = K.Spr(MW, MH)
    cx = CX + MX
    dark = R.grid(MW, MH)[0] < cx - 34
    n = 8
    for i in range(n):                                           # from the back (outside, long) to the front (middle, short)
        k = n - 1 - i
        for side in (-1, 1):
            u = k + (0.4 if side > 0 else 0)
            x0, x1 = cx + side * (3 + u * 1.2), cx + side * (13 + u * 13.0)
            top = 158 - u * 1.3
            low = 214 + 8 * K.sin(u * 2.1 + side) - u * 1.5
            fl = 2.2 * K.sin(u * 1.7 + beat * 1.9) * (1 if beat else 0)
            fly = max(out, 0.0) * (9 + u * 2.6) + min(out, 0.0) * (4 + u * 1.4) + fl
            up = max(out, 0.0) * (12 + u * 2.0)
            pts = [(x0, 161 + k * 0.6), (cx + side * (8 + u * 6.5), top + 2 + u * 0.4 - 3 * max(out, 0)), (x1 - side * 2 + side * fly * 0.35, top + 16 + u * 1.5 - up * 0.35),
                   (x1 + side * 2 + side * fly * 0.9, 192 - u - up * 0.7), (x1 - side + side * fly * 1.7, low - up)]
            w = 7 if k > 1 else 6
            tones = (0, 2, 3) if k > 5 else (1, 2, 3) if i % 2 else (1, 3, 4)
            rope(s, pts, w, LINE, tones, INK, 7, i * 3, dark=dark)
            e = pts[-1]
            s.put(s.rect(e[0] - w / 2 - 1, e[1] - 5, e[0] + w / 2 + 1, e[1] - 1) & s.alpha, INK)
            s.put(s.rect(e[0] - w / 2, e[1] - 4, e[0] + w / 2, e[1] - 2), LINE[1] if k % 3 else BLOOD[3])
            brush(s, e[0], e[1] - 1, w, LINE[tones[1]], LINE[tones[0]])
    return tidy(s, (BLOOD[3], BLOOD[2]))


SNAG_W, SNAG_H = 60, 78


def snag(side=1, state="whole", level=3, jolt=0):
    """level: how much of the tangle holds (3 all, 1 hardly). A knot of lines caught round a mooring hook at the temple: the high weak spot. Anchor: the seal, (27, 37) / (33, 37)."""
    s = K.Spr(SNAG_W, SNAG_H)
    f = (lambda p: p) if side > 0 else (lambda p: [(SNAG_W - x, y) for x, y in p])
    loose = state != "whole"
    for i, (p, q) in enumerate((((8, 3), (20, 73)), ((16, 1), (29, 77)), ((25, 2), (37, 72)))):       # the hair that runs through
        mid = (26 + (i - 1) * (9 if loose else (9, 8, 6, 4)[level]) + jolt, 36)
        rope(s, f([p, ((p[0] + mid[0]) / 2 + 1, 20), mid, ((q[0] + mid[0]) / 2 + 2, 56), q]), 5, LINE, (1, 2, 3), INK, 6, i * 2)
    # the hook: its shank against the head, the bend below, the point with its barb outside, clear of everything
    shank = f([(15, 8), (17, 26), (20, 42), (28, 53), (40, 54), (49, 45), (52, 32)])
    m = s.limb(K.spline(shank, closed=False, steps=6), 4.4, 2.6)
    m |= s.poly(f([(53.5, 17), (49, 33), (55.5, 33)])) | s.poly(f([(50, 26), (43, 35), (51, 36)]))
    s.solid(m, PEWTER, tones=(2, 3, 4), outline=INK, radius=4)
    s.put(m & ~R.shift(m, 0, 1), PEWTER[5])
    if not loose:                                                # the tangle: turns drawn tight over each other, a slack bight, torn ends
        ends = ((36, 30), (46, 22), (50, 12)) if side > 0 else ((34, 28), (40, 16), (36, 6))
        rope(s, f(ends), 4, LINE, (1, 2, 3), INK, 6)
        rope(s, f([(22, 44), (10, 52), (11, 62), (22, 60), (26, 46)] if side > 0 else [(30, 44), (42, 50), (40, 64), (30, 62), (26, 46)]), 4, LINE, (1, 2, 3), INK, 6)
        c = f([(26, 36)])[0]
        blob = s.ell(c[0], c[1] + 3 - level, *((8, 7), (9, 8), (12, 10), (15, 13))[level])
        s.put(R.dilate(blob) & ~blob, INK)
        s.put(blob, LINE[1])
        for i, (p, q, h) in enumerate((((12, 31), (38, 45), -4), ((14, 43), (39, 32), -5), ((13, 37), (40, 38), -7), ((18, 26), (34, 47), 3), ((33, 25), (17, 46), 2), ((12, 34), (37, 28), -4))[(0, 3, 1, 0)[level]:]):
            h += (0, 7, 3, 0)[level] * (1 if i % 2 else -1) + jolt
            rope(s, f([p, ((p[0] + q[0]) / 2, (p[1] + q[1]) / 2 + h), q]), 5, LINE, (1, 2, 3) if i < 2 else (1, 3, 4), INK, 6, i)
        wax(s, *f([(27, 38)])[0], 8.5, crack=level == 1, hair=level == 2)
    return tidy(s, (BLOOD[4], BLOOD[5]))


# --- how the pieces sit on the head's canvas (W x H, middle CX) -----------------------------------
CROWN_AT = (CX - 112, 16 - 74)        # where the street's and the old line's canvas begin
SNAG_AT = ((24, 116), (248, 116))    # where the snags' seals lie
KEEPING_AT = (CX, 236)               # where the net's neck hangs, under the chin
BROW_BOX = ((20, 62, CX, 170), (CX, 62, 252, 170))       # x0, y0, x1, y1 of a brow-and-lids frame on the head's canvas
LOOK_MAX = (5, 4)                                       # how far a pupil goes from the middle of its eye


def brows(state):
    """[left, right] frame: brow, lids and the hole the eyeball shows through, cut out of the head."""
    s, _ = face((state, state), eyes=False)
    out = []
    for x0, y0, x1, y1 in BROW_BOX:
        o = K.Spr(x1 - x0, y1 - y0)
        o.rgba = s.rgba[y0:y1, x0:x1].copy()
        out.append(o)
    return out


if __name__ == "__main__":
    import sys
    from PIL import Image
    from redraw import fathom_crown as C
    bg = Image.new("RGBA", (352 * 4, 330 * 2), (74, 40, 80, 255))
    for i, (st, ch, mo, ln) in enumerate((("open", "calm", "rest", "whole"), ("worried", "breath", "drawn", "slack"), ("half", "full", "lifted", "loose"), ("open", "blow", "blown_0", "whole"),
                                      ("dazzled", "calm", "sway", "whole"), ("worried_half", "calm", "hum_0", "whole"), ("wide", "calm", "rest", "whole"), ("shut", "calm", "rest", "whole"))):
        x, y = i % 4 * 352, i // 4 * 330 + 70
        bg.alpha_composite(face((st, st), cheeks=CHEEKS[ch])[0].image(), (x + 40, y))
        bg.alpha_composite(C.old_line(ln).image(), (x + 40 + CROWN_AT[0], y + CROWN_AT[1]))
        bg.alpha_composite(C.street(i % 2 == 0).image(), (x + 40 + CROWN_AT[0], y + CROWN_AT[1]))
        bg.alpha_composite(moustache(mo).image(), (x, y))
    bg.save(sys.argv[1])
