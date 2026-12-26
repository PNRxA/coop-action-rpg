"""The landing's own thing: the Low Lamp, a brazier with a lantern's cage, as high as a rigger's belt. 32x48, anchor (16, 47)."""
from __future__ import annotations

import numpy as np

import artkit as K
import raster as R
from redraw.fathom_kit import BLOOD, EDGE, INK, LINE, NIGHT, PEWTER, PLUM, STAR, rope, tidy, wax

LAMP_AT = (16, 23)                # middle of the flame


def low_lamp(f=0, level=2):
    """level: 0 out, 1 low, 2 burning, 3 the flare."""
    s = K.Spr(32, 48)
    for d in (-1, 1):                                            # three feet
        m = s.limb([(16 + d * 3, 36), (16 + d * 8, 42), (16 + d * 10, 46)], 1.7, 1.5)
        s.solid(m, PEWTER, tones=(1, 2, 3), outline=INK, radius=2)
    m = s.rect(14, 34, 17, 46)
    s.put(R.dilate(m) & ~m, INK)
    s.put(m, PEWTER[2])
    s.put(s.rect(17, 34, 17, 46), PEWTER[4])
    glass = s.poly([(8, 14), (24, 14), (25.5, 30), (6.5, 30)])
    s.put(R.dilate(glass) & ~glass, INK)
    s.put(glass, STAR[1] if level else NIGHT[1])
    if level:
        h = (0, 7, 12, 14)[level] + (0, 1, 0, -1)[f % 4]
        w = (0, 4, 6, 7.4)[level]
        fl = s.blob([(16 - w, 28), (16 - w * 0.8, 28 - h * 0.45), (16 - 1 + (f % 2), 28 - h), (16 + w * 0.7, 28 - h * 0.5), (16 + w, 28), (16, 30)])
        s.put(glass & s.ell(16, 24, 8.4, 9), STAR[2])
        s.put(fl & glass, STAR[3])
        s.put(s.ell(16, 25.5, w * 0.68, h * 0.40) & glass, STAR[4])
        s.put(s.ell(16, 27, w * 0.38, h * 0.22) & glass, STAR[5])
    for x0, x1 in ((8, 6), (13, 12), (19, 20), (24, 25)):          # the cage
        s.put(s.line((x0, 14), (x1, 30)), PEWTER[1 if x0 in (13,) else 2 if x0 < 20 else 4])
    bowl = s.poly([(4, 30), (28, 30), (25, 35), (20, 37), (12, 37), (7, 35)])
    s.solid(bowl, PEWTER, tones=(1, 2, 3, 4), outline=INK, radius=4)
    s.put(s.rect(4, 30, 27, 30), EDGE[4])
    s.put(s.rect(4, 31, 27, 31), PEWTER[2])
    roof = s.poly([(13, 6), (19, 6), (27, 13), (27, 15), (5, 15), (5, 13)])
    s.solid(roof, PEWTER, tones=(1, 2, 3, 4), outline=INK, radius=4)
    s.put(s.rect(5, 14, 26, 14), PEWTER[4])
    r = s.ell(16, 4.5, 2.9, 2.9) & ~s.ell(16, 4.5, 1.4, 1.4)
    s.put(R.dilate(r) & ~s.alpha, INK)
    s.put(r, PEWTER[4])
    s.put(s.rect(13, 32, 18, 34), BLOOD[3])                      # the wardens' mark
    s.put(s.rect(13, 32, 18, 32), BLOOD[4])
    return tidy(s, (BLOOD[4],))


def chest():
    """Shoulders and breast in the same sailcloth, for behind the beard under the landing; the mist takes the lower half. 660x160, middle x 330."""
    from redraw.fathom_arms import CUT
    from redraw.fathom_kit import Sculpt
    c = Sculpt(660, 160)
    b = [c.ball(330, 186, -30, 270, 184, 60)] + [c.ball(330 + d * 214, 130, -14, 106, 124, 62) for d in (-1, 1)]
    c.part(b, PLUM, melt=30, tones=(0, 1, 1, 2, 2), cuts=CUT, bias=0.0)
    for d in (-1, 1):
        x = lambda u: 330 + d * u  # noqa: E731
        c.groove([(x(120), 20), (x(104), 70), (x(116), 130), (x(92), 190)], 5, 7)
        c.groove([(x(170), 30), (x(150), 80), (x(164), 150)], 4, 6)
        c.groove([(x(214), 22), (x(232), 80), (x(212), 150)], 5, 6)
        c.groove([(x(256), 46), (x(248), 94), (x(262), 160)], 4, 5)
    return tidy(c.render(least=24, outline=False, rim=False))


def shoulder(side=1):
    """Where an arm goes into the dusk: a hill of the same quiet cloth. 236x150, its middle (118, 70) on the shoulder joint."""
    from redraw.fathom_arms import CUT
    from redraw.fathom_kit import Sculpt
    c = Sculpt(236, 150)
    c.part([c.ball(118, 112, 0, 112, 104, 62), c.ball(118 - side * 34, 124, 0, 88, 76, 56)], PLUM, melt=30, tones=(0, 1, 1, 2, 3), cuts=CUT, bias=0.0)
    for x0, x1, x2 in ((52, 70, 58), (92, 100, 88), (140, 134, 146), (180, 166, 176)):
        c.groove([(x0, 34 + abs(x0 - 118) * 0.5), (x1, 78), (x2, 140)], 6, 6)
    return tidy(c.render(least=20, rim=False))


FAR_W, FAR_H = 190, 170


def far_figure(f=0):
    """Old Fathom deep below, going home: a hill of a head with its three lit houses, eyes shut and content, one arm up. Its
    own small drawing (nothing is scaled at run time). f: 0..3, the hand sways. Anchor (76, 160), where the evening takes it."""
    from redraw.fathom_kit import SKIN, Sculpt
    s = Sculpt(FAR_W, FAR_H)
    w = (0, 3, 0, -3)[f % 4]
    s.part([s.ball(70, 166, -20, 66, 46, 30), s.ball(112, 158, -20, 34, 40, 26)], PLUM, melt=14, tones=(0, 1, 1, 2, 3), cuts=(0.12, 0.38, 0.74, 0.975), bias=-0.05)
    s.part([s.tube([(122, 160, 0, 18), (138, 128, 4, 15), (140, 96, 6, 12)])], PLUM, tones=(0, 1, 2, 3, 4), cuts=(0.12, 0.38, 0.74, 0.975))
    for y in (146, 130, 116, 104):
        s.groove([(124, y + 6), (138, y), (154, y + 3)], 4, 1.8)
    s.part([s.tube([(140, 94, 2, 8), (141 + w * 0.3, 82, 2, 8)])], SKIN)
    hx, hy = 141 + w, 66
    s.part([s.ball(hx, hy, 6, 15, 14, 11)] + [s.tube([(hx + a, hy - 8, 6, 5), (hx + a * 1.55 + w * 0.6, hy - 8 - n, 9, 4.2)]) for a, n in ((-10, 15), (-3.6, 22), (3.8, 22), (10.6, 16))]
           + [s.tube([(hx - 10, hy + 4, 8, 5.6), (hx - 22 + w * 0.6, hy - 8, 10, 4.4)])], SKIN, melt=3)
    s.part([s.ball(70, 118, 0, 47, 43, 34), s.ball(70, 134, 2, 50, 26, 32)], SKIN, melt=10)
    for d in (-1, 1):
        x = lambda u: 70 + d * u  # noqa: E731
        s.ridge([(x(4), 104), (x(20), 101), (x(40), 112)], 7, 5.5, tags=None)
        s.groove([(x(14), 118), (x(24), 122), (x(35), 117)], 6, 1.5)                                                    # eyes, shut
        s.groove([(x(18), 127), (x(26), 129), (x(35), 126)], 2.4, 1.3)
    s.ridge([(70, 108), (70, 118), (70, 126)], 8, 7)
    o = s.render(least=5)
    for k in range(3):                                           # what is left of the line on its brow
        rope(o, [(24 + k, 104 + k * 2), (45, 90 + k * 3), (70, 85 + k * 3), (95, 90 + k * 3), (116 - k, 104 + k * 2)], 2, LINE, (1, 2, 3), None, 4, k)
    for k in range(1, 9, 1):                                     # moustache and beard
        for d in (-1, 1):
            u = 8 - k
            x1 = 70 + d * (3 + u * 6.2)
            rope(o, [(70 + d * 2, 130), (70 + d * (3 + u * 3), 129 - u * 0.2), (x1, 138), (x1 + d, 158 + (k * 5) % 9)], 5, LINE, (1, 1, 2) if u > 3 else (2, 2, 3), NIGHT[1], 9, k * 4)
    for x, y in ((34, 158), (58, 163), (84, 160), (104, 156)):
        o.stamp([".KK.", "KabK", "KbbK", "KabK", ".KK."], x, y, {"K": INK, "a": STAR[3], "b": STAR[4]})
    for x, y, hw, h, rh, rmp in ((44, 88, 5, 9, 9, PEWTER), (66, 82, 8, 8, 7, PLUM), (92, 88, 4, 7, 10, PLUM)):
        q = lambda *p: K.xform(p, (x, y), (x - 68) * 0.28)  # noqa: E731,B023
        m = o.poly(q((-hw, 2), (hw, 2), (hw, -h), (-hw, -h)))
        r = o.poly(q((-hw - 2, -h + 1), (hw + 2, -h + 1), (1 if hw < 7 else hw - 3, -h - rh), (-1 if hw < 7 else -hw + 3, -h - rh)))
        o.put(R.dilate(m | r) & ~(m | r), INK)
        o.put(m, LINE[2])
        o.put(m & (R.grid(o.w, o.h)[0] < x - hw * 0.3), LINE[1])
        o.put(r, rmp[3])
        o.put(r & (R.grid(o.w, o.h)[0] < x - 1), rmp[2])
        for wx in ((-3, 2) if hw > 6 else (-1,)):
            o.put(o.rect(x + wx, y - 6, x + wx + 1, y - 4), STAR[4])
    return tidy(o)


# --- the landing's props ---------------------------------------------------------------------------
def landing_winch(state="idle", f=0):
    """The mooring winch: taller cheeks than a rigger's, a double crank, a pawl; its line goes straight up. idle: slack and still.
    turn: the crank goes round, the line runs. home: the drum full, the pawl in, a lit lantern hung on the cheek."""
    s = K.Spr(48, 48)
    home = state == "home"
    for x in (6, 36):                                            # feet and cheeks
        m = s.poly([(x - 3, 46), (x + 1, 15), (x + 5, 15), (x + 9, 46), (x + 5, 46), (x + 3, 30), (x + 1, 46)]) | s.rect(x + 1, 15, x + 5, 34)
        s.put(R.dilate(m) & ~m, INK)
        s.put(m, NIGHT[3 if x > 20 else 2])
        s.put(m & ~R.shift(m, -1, 0), NIGHT[4])
        s.put(m & ~R.shift(m, 0, 1), EDGE[3])
    top = {"idle": 21, "turn": 19, "home": 17}[state]
    drum = s.rect(13, top, 35, 37 if home else 35)
    s.put(R.dilate(drum) & ~drum, INK)
    s.put(drum, LINE[2])
    run = {"idle": 0, "turn": f, "home": 0}[state]
    for x in range(13, 36, 3):
        for y in range(top, 38):
            k = (x + (y + run * 2) // 6) % 3
            s.put(s.rect(x + k, y, x + k, y) & drum, LINE[1])
    X, Y = R.grid(48, 48)
    s.put(drum & (Y < top + 2), LINE[4])
    s.put(drum & (Y >= top + 2) & (Y < top + 5) & np.all(s.rgba == np.array(LINE[2], np.uint8), axis=-1), LINE[3])
    s.put(drum & (Y > 33), LINE[0])
    x = 24 + (0 if state != "turn" else (0, 2, 4, 2)[f % 4])     # the line up to its ring
    wob = (0, 1, 0, -1)[f % 4] if state == "idle" else 0
    ln = s.line((x, top), (x + wob, top // 2), (24, 0))
    s.put((R.shift(ln, 1, 0) | R.shift(ln, -1, 0)) & ~s.alpha, INK)
    s.put(ln, LINE[5 if home else 4])
    if home:                                                     # tied off: a wax cake on the line
        wax(s, 24, 25, 6.5, star=False, drips=False)
    beam = s.rect(2, 44, 45, 46)
    s.put(R.dilate(beam) & ~beam, INK)
    s.put(beam, NIGHT[2])
    s.put(s.rect(2, 44, 45, 44), EDGE[3])
    c = (9, 23)                                                  # hub and double crank
    a = {"idle": 20, "home": 90, "turn": 20 + f * 45}[state]
    for d in (0, 180):
        p = K.polar(*c, 9.4, a + d)
        m = s.limb([c, p], 1.3)
        s.put(R.dilate(m) & ~m, INK)
        s.put(m, PEWTER[3])
        h = s.ell(*p, 2.3, 2.3)
        s.put(R.dilate(h) & ~h, INK)
        s.put(h, BLOOD[3])
        s.put(h & ~R.shift(h, 0, 1), BLOOD[4])
    h = s.ell(*c, 3.6, 3.6)
    s.solid(h, PEWTER, tones=(2, 3, 4), outline=INK, radius=3)
    pawl = s.poly([(40, 40), (45, 33), (46, 34), (43, 42)] if not home else [(33, 40), (43, 31), (45, 33), (37, 42)])
    s.solid(pawl, PEWTER, tones=(2, 4), outline=INK, radius=1)
    if home:
        from redraw.fathom_beard import lantern
        s.over(lantern(0), 36, 17)
    return _inside(s, True, top=True)


def _inside(s, floor=False, top=False):
    a = s.rgba
    a[:, 0] = a[:, -1] = 0
    if not top:
        a[0] = 0
    if not floor:
        a[-1] = 0
    return tidy(s, (*STAR[3:], BLOOD[4], LINE[5]))


def landing_bell(f=None):
    """Whoever is here rings it: a ship's bell of pewter in a gallows of slate, with a red pull. f: frame of ringing."""
    s = K.Spr(32, 48)
    for x in (4, 25):
        m = s.rect(x, 8, x + 3, 46)
        s.put(R.dilate(m) & ~m, INK)
        s.put(m, NIGHT[3])
        s.put(s.rect(x + 3, 8, x + 3, 46), NIGHT[4])
        s.put(s.rect(x, 8, x, 46), NIGHT[2])
        b = s.rect(x - 2, 43, x + 5, 46)
        s.put(R.dilate(b) & ~b, INK)
        s.put(b, NIGHT[2])
        s.put(s.rect(x - 2, 43, x + 5, 43), EDGE[3])
    m = s.poly([(2, 9), (5, 4), (27, 4), (30, 9)])
    s.put(R.dilate(m) & ~m, INK)
    s.put(m, PEWTER[2])
    s.put(m & ~R.shift(m, 0, 1), EDGE[4])
    s.put(s.rect(2, 8, 29, 8), PEWTER[1])
    sw = 0 if f is None else (0, 17, 9, -13, -17, -6)[f % 6]
    o = (16, 9)
    q = lambda *p: K.xform(p, o, sw)  # noqa: E731
    cl = q((0 if f is None else -sw * 0.22, 22))[0]                # the clapper lags
    rope(s, [cl, (cl[0] + sw * 0.1, cl[1] + 6), (cl[0] - sw * 0.1, min(cl[1] + 13, 44))], 2, BLOOD, (2, 3, 4), INK, 4)
    k = s.ell(*cl, 2.4, 2.4)
    s.put(R.dilate(k) & ~k, INK)
    s.put(k, PEWTER[2])
    b = s.poly(K.spline(q((-2, 1), (2, 1), (5, 5), (6, 12), (9, 18), (-9, 18), (-6, 12), (-5, 5)), True, 5))
    s.solid(b, PEWTER, tones=(1, 2, 3, 4, 5), outline=INK, radius=7)
    s.put(s.line(*q((-7, 15), (7, 15))) & b, PEWTER[1])
    s.put(s.line(*q((-5, 6), (5, 6))) & b, PEWTER[2])
    if f is not None and f % 3 == 1:                             # what one hears of it
        for d in (-1, 1):
            arc = s.ell(16, 20, 14.5, 12) & ~s.ell(16, 20, 13.4, 11) & (abs(R.grid(32, 48)[1] - 20) < 6) & ((R.grid(32, 48)[0] - 16) * d > 0) & ~s.alpha
            s.put(arc, STAR[3])
    return _inside(s, True)


def low_line(f=0):
    """The way down to the landing: an open cage on the wardens' line over a hatch, a lamp in its roof. 48x64, one steps in at the floor."""
    s = K.Spr(48, 64)
    hatch = s.rect(3, 59, 44, 62)
    s.put(R.dilate(hatch) & ~hatch, INK)
    s.put(hatch, NIGHT[2])
    s.put(s.rect(3, 59, 44, 59), EDGE[4])
    s.put(s.rect(9, 60, 38, 62), PLUM[0])
    for x in (12, 20, 28, 35):
        s.put(s.rect(x, 61, x + 1, 62), PLUM[2])
    back = s.rect(10, 17, 37, 56)
    s.put(back, NIGHT[0])
    s.put(s.rect(12, 20, 35, 54), NIGHT[1])
    glow = s.ell(24, 25, 11, 13) & s.rect(12, 20, 35, 54)
    s.put(glow, STAR[0])
    s.put(s.ell(24, 24, 6.4, 8 + (f % 2)) & s.rect(12, 20, 35, 54), STAR[1])
    for x in range(14, 36, 5):                                   # bars at the back
        s.put(s.rect(x, 32, x, 54), NIGHT[2])
    s.put(s.rect(11, 38, 36, 38), PEWTER[2])
    for x in (8, 37):                                            # posts
        m = s.rect(x, 15, x + 2, 56)
        s.put(R.dilate(m) & ~m, INK)
        s.put(m, PEWTER[2])
        s.put(s.rect(x + 2, 15, x + 2, 56), PEWTER[4])
    floor = s.rect(6, 54, 41, 57)
    s.put(R.dilate(floor) & ~floor, INK)
    s.put(floor, PEWTER[2])
    s.put(s.rect(6, 54, 41, 54), EDGE[5])
    s.put(s.rect(6, 55, 41, 55), EDGE[3])
    roof = s.poly([(18, 9), (30, 9), (43, 16), (43, 19), (5, 19), (5, 16)])
    s.solid(roof, PLUM, tones=(1, 2, 3, 4), outline=INK, radius=5)
    s.put(s.rect(5, 18, 42, 18), PLUM[1])
    rope(s, [(24, 0), (24, 10)], 5, LINE, (1, 3, 4), INK, 6, f)
    wax(s, 24, 12, 4.6, star=False, drips=False)
    from redraw.fathom_beard import lantern
    s.over(lantern(0), 19, 19)
    # the red pull by the way in
    rope(s, [(34, 21), (33, 30), (34, 36)], 2, BLOOD, (2, 3, 4), INK, 4)
    return _inside(s, True, top=True)


def lost_lantern(state="lit", f=0):
    """What fell out of the beard and is carried to the Low Lamp. lit: it stands on the floor. held: by its ring, swinging a little."""
    s = K.Spr(16, 24)
    held = state == "held"
    y = 2 if held else 6
    x = (0, 1, 0, -1)[f % 4] if held else 0
    r = s.ell(8 + x * 0.3, y + 2.5, 2.8, 2.8) & ~s.ell(8 + x * 0.3, y + 2.5, 1.3, 1.3)
    s.put(R.dilate(r) & ~r, INK)
    s.put(r, PEWTER[4])
    roof = s.poly([(6 + x, y + 5), (10 + x, y + 5), (13 + x, y + 8), (3 + x, y + 8)])
    s.put(R.dilate(roof) & ~roof, INK)
    s.put(roof, PEWTER[3])
    s.put(roof & ~R.shift(roof, 0, 1), PEWTER[5])
    g = s.rect(4 + x, y + 9, 11 + x, y + 14)
    s.put(R.dilate(g) & ~g & ~roof, INK)
    s.put(g, STAR[3])
    s.put(s.rect(6 + x, y + 10, 9 + x, y + 14), STAR[4])
    s.put(s.rect(7 + x, y + (11, 10, 11, 12)[f % 4], 8 + x, y + 13), STAR[5])
    b = s.rect(3 + x, y + 15, 12 + x, y + 16)
    s.put(R.dilate(b) & ~b & ~g, INK)
    s.put(b, PEWTER[2])
    s.put(s.rect(3 + x, y + 15, 12 + x, y + 15), PEWTER[4])
    e = ~s.alpha                                                 # two flat rings of light, so that nobody overlooks it on the floor
    c = (8 + x, y + 12)
    s.put(s.ell(*c, 7.4, 8.4 + (f % 2) * 0.6) & e, (*STAR[3][:3], 34))
    s.put(s.ell(*c, 6.0, 6.4) & e, (*STAR[3][:3], 60))
    if not held:
        s.put(s.rect(1, 23, 14, 23) & e, (*STAR[4][:3], 90))
    s.rgba[:, 0] = s.rgba[:, -1] = 0
    s.rgba[0] = 0
    if held:
        s.rgba[-1] = 0
    return s


PROPS = {
    "low_lamp": lambda: {n: [low_lamp(f, k) for f in range(4)] for k, n in enumerate(("out", "low", "burning", "flare"))},
    "landing_winch": lambda: {"idle": [landing_winch("idle", f) for f in range(4)], "turn": [landing_winch("turn", f) for f in range(4)], "home": [landing_winch("home", 0)]},
    "landing_bell": lambda: {"idle": [landing_bell()], "ring": [landing_bell(f) for f in range(6)]},
    "low_line": lambda: {"idle": [low_line(f) for f in range(2)]},
    "lost_lantern": lambda: {n: [lost_lantern(n, f) for f in range(4)] for n in ("lit", "held")},
}
EDGE_OK = {"landing_winch": ("top", "bottom"), "low_line": ("top", "bottom")}


HAND_ICON = ["................", "....KK..KK......", "...KebKKebKKK...", "...KebKKebKebK..", "...KebKKebKebKK.", ".KKKebdKebdebKeK", "KebKebdKebdebKeK", "KebKebddebddbbbK",
             ".KebbbbbbbbbbbdK", ".KebbbbbbbbbddK.", "..KdbbbbbbbbddK.", "...KKddddddKKK..", "...KwWKRRKwWwK..", "...KWwKRrKWwWK..", "...KKKKKKKKKKK..", "................"]
LAMP_ICON = ["................", "......KKKK......", ".....KpKKqK.....", ".....KpKKqK.....", "....KKppqqKK....", "...KppppqqqqK...", "..KKKKKKKKKKKK..", "...KoaaaaaaqK...",
             "...KoabbbbaqK...", "...KoabccbaqK...", "...KoabccbaqK...", "...KoabbbbaqK...", "...KoaaaaaaqK...", "..KKKKKKKKKKKK..", "..KoppppqqqqqK..", "..KKKKKKKKKKKK.."]


def marks():
    """16x16 signs for maps and markers: its hand with the knot, a lost lantern."""
    from redraw.fathom_kit import SKIN
    s = K.Spr(32, 16)
    key = {"K": INK, "e": SKIN[6], "b": SKIN[5], "d": SKIN[3], "w": LINE[4], "W": LINE[3], "R": BLOOD[4], "r": BLOOD[3], "o": PEWTER[1], "p": PEWTER[2], "q": PEWTER[4],
           "a": STAR[3], "c": STAR[5]}
    s.stamp(HAND_ICON, 0, 0, key)
    s.stamp(LAMP_ICON, 16, 0, {**key, "b": STAR[4]})
    return s


FILES = {"ui/giant_marks.png": marks}
