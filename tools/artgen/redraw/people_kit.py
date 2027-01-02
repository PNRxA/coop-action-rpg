"""What all the people share: skins, the portrait panel and its light, face parts, and the hands,
boots, sleeves and breathing of the world sprites. One module per person draws the rest; the
portrait sheet is put together in portraits.py. Design rules: docs/ART_STYLE.md, "People".

Portrait: a native 48x48 bust in three-quarter view facing right. The head fills x 13-36, y 8-36,
eyes at y 21-24 (near one at x 19-25, far one at x 31-34), shoulders cut by the frame. The key
light comes from the upper right, the back of head, neck and shoulder fall into the shadow tones.

Sprite: 48x48 cells, feet on row 45 (outline 46), facing right, head 11 px wide like the player's.
"""
from __future__ import annotations

import numpy as np

import artkit as kit
from artkit import INK, Spr

R = kit.R
# Rows of npcs/portraits.png (npc_art.py writes the manifest from this). Append, never insert.
PORTRAIT_ROWS = ("bran", "corra", "fen", "hask", "jory", "mott", "nell", "odile", "pell", "tamsin", "wick",
                 "marl", "dregs", "edda", "farthing", "nan", "whisk", "hob")

# --- colours ---------------------------------------------------------------------------------
# Skins: shadows go to plum, lights to lantern yellow. Never GOLD / EMBER tops: only flames glow.
FAIR = kit.ramp("4b2342", "8a4a52", "c57a66", "e9ae86", "f9d5a8", "fff0cc")
TAN = kit.ramp("4b2342", "823f49", "b9684e", "dd9763", "f5c78c", "ffe9b8")
BROWN = kit.ramp("2e1734", "552b3c", "844a3f", "ad6c4a", "d29560", "efc188")
DARK = kit.ramp("26142e", "432338", "67383c", "8c5444", "b57a54", "dba878")
WHITE_HAIR = kit.ramp("342c56", "625c88", "9a94b0", "cfc6c4", "f3e8cf", "fffbe6")
SCLERA = kit.hx("f3e8cf")
GLINT = kit.hx("fffbe6")
MOUTH = kit.hx("3a1230")
TONGUE = kit.hx("b84a4c")
PANEL_INK = kit.hx("1a1426")          # the frame of the panel, as before the redraw
FRAME_LIT, FRAME_DARK = kit.hx("f0c95c"), kit.hx("8a5a2b")


# --- painting --------------------------------------------------------------------------------
def fill(s, mask, col, line=INK):
    """Flat shape with an outline ring (line=None: no ring)."""
    if line is not None:
        s.put(R.dilate(mask) & ~mask, line)
    s.put(mask, col)


def shape(s, mask, base, planes=(), line=INK):
    """A flat shape, then its light and shadow planes [(mask, colour), ...], clipped to it."""
    fill(s, mask, base, line)
    for m, col in planes:
        s.put(mask & m, col)


# Round goggle cups: unit outline, scaled by the wearer.
OCT = ((-1, 0), (-.7, -.76), (0, -1), (.7, -.76), (1, 0), (.7, .76), (0, 1), (-.7, .76))


# --- portraits -------------------------------------------------------------------------------
class Bust:
    """One portrait cell. Head points go through a small tilt (the talking head lifts), so both
    cells share one drawing: `h(points)` = blob on the head, `b(points)` = blob on the body."""

    def __init__(self, talk, back, tilt=-3.0):
        self.talk = bool(talk)
        self.tilt = tilt if talk else 0.0
        self.s = Spr(48)
        s = self.s
        # panel: one hue in three flat steps, brightest behind the lit side of the face
        b = np.array(back[:3], dtype=float)
        tone = lambda k: tuple(int(v) for v in np.clip(np.round(b * k), 0, 255)) + (255,)
        s.put(s.rect(0, 0, 47, 47), tone(0.62))
        s.put(s.blob([(50, -4), (22, -3), (9, 8), (12, 30), (26, 46), (50, 50)]), tone(0.84))
        s.put(s.blob([(50, 0), (33, 2), (26, 13), (31, 30), (50, 40)]), tone(1.08))

    def pts(self, pts):
        return kit.xform(pts, (22, 34), self.tilt, pivot=(22, 34))

    def at(self, x, y):
        x, y = self.pts([(x, y)])[0]
        return int(np.floor(x + 0.5)), int(np.floor(y + 0.5))

    def h(self, *pts):
        return self.s.blob(self.pts(pts))

    def b(self, *pts):
        return self.s.blob(pts)

    def poly(self, *pts):
        return self.s.poly(self.pts(pts))

    def stamp(self, art, x, y, key):
        """Pixels whose top-left corner sits at head point (x, y)."""
        x, y = self.at(x, y)
        self.s.stamp(art, x, y, key)

    def shape(self, mask, base, planes=(), line=INK):
        shape(self.s, mask, base, planes, line)

    def done(self):
        """The brass frame of the panel, always last."""
        s = self.s
        s.put(s.rect(0, 0, 47, 0) | s.rect(0, 47, 47, 47) | s.rect(0, 0, 0, 47) | s.rect(47, 0, 47, 47), PANEL_INK)
        s.put(s.rect(1, 1, 46, 1) | s.rect(1, 1, 1, 46), FRAME_LIT)
        s.put(s.rect(1, 46, 46, 46) | s.rect(46, 1, 46, 46), FRAME_DARK)
        return s


JAWS = {     # outline of the face from the temple round the chin and up the lit cheek
    "round": [(14.6, 12), (14, 20), (15, 28), (18.6, 33.4), (25, 35.6), (31, 33.2), (34.2, 28), (34.6, 21), (34, 12)],
    "slim": [(15, 12), (14.6, 20), (16, 27.4), (20.4, 33.2), (26.6, 36.4), (30.8, 34), (33.8, 28), (34.4, 21), (33.8, 12)],
    "broad": [(13.6, 12), (13.4, 20), (14.4, 29), (18, 34.8), (25, 36.4), (32, 34.8), (35.4, 29), (35.4, 21), (34.8, 12)],
    "old": [(14.6, 12), (14, 20), (15, 28), (18, 33.4), (22.4, 38), (28.6, 39.4), (32.4, 37), (33.6, 32), (34.6, 27), (34.6, 21), (34, 12)],
    "child": [(14, 12), (13, 21), (14.4, 28.6), (19, 33.4), (25.6, 34.6), (32, 32.2), (34.8, 27.4), (34.8, 21), (34.4, 12)],
}


def face(d, skin, jaw="round", brow_shade=17.5, blush=None):
    """The bare face: base, shadow side, shade under hair or hat, lit cheek. Returns its mask."""
    dy = 1.2 if d.talk else 0
    pts = [(x, y + (dy if y > 32 else 0)) for x, y in JAWS[jaw]]
    m = d.h(*pts)
    d.shape(m, skin[3], [
        (d.h((11, 10), (11, 30), (17, 38), (24, 38), (19.6, 32), (17.8, 26), (18.4, 20), (20, 10)), skin[2]),
        (d.h((19, 34 + dy), (26, 33.6 + dy), (32, 32 + dy), (34, 40), (18, 40)), skin[2]),
        (d.h((11, 8), (11, brow_shade), (24, brow_shade - 0.4), (37, brow_shade - 1.6), (37, 8)), skin[2]),
        (d.h((20.6, 27.4), (23, 25.6), (26.6, 26), (27.6, 28.4), (25, 30.6), (21.6, 30)), skin[4]),
        (d.h((33, 25), (37, 23), (37, 30), (33.4, 29.6)), skin[4])])
    if blush is not None:
        s = d.s
        s.put(m & d.h((20.4, 27), (23.6, 26.2), (25.4, 28), (23, 29.8), (20.6, 29)), blush)
    return m


def hairline(d, face_mask, planes):
    """Hair in front of the face, [(mask, colour), ...]: covers the face's outline too, so no ink
    line cuts the hair in two. Call it right after `face`."""
    m = R.dilate(face_mask)
    for shape_, col in planes:
        d.s.put(m & shape_, col)


def neck(d, skin, w=0.0):
    """Neck in the shadow of the chin; draw it before the coat and the face."""
    d.shape(d.b((15 - w, 28), (14.6 - w, 42), (20, 47), (28 + w, 43), (28 + w, 30)), skin[2],
            [(d.b((10, 26), (10, 48), (18, 46), (18.6, 28)), skin[1]),
             (d.b((14, 32), (30, 32), (29, 37.6), (21, 38.8), (15, 37)), skin[1])])


def ear(d, skin, x=13.6, y=20):
    m = d.h((x - 0.6, y + 0.6), (x + 1.8, y - 0.6), (x + 3.6, y + 2), (x + 3, y + 6), (x + 1, y + 7.4), (x - 0.6, y + 5))
    d.shape(m, skin[3], [(d.h((x + 1, y + 1.6), (x + 2.6, y + 2.4), (x + 2, y + 5.4), (x + 0.6, y + 4.6)), skin[1])], skin[0])


# Eyes: k lash line, K softer lash, w white, g glint, i iris, d iris in shade, p pupil, m lid shade
EYES = {
    "open": (["..kkkk.", ".kwppgk", "kKwppiw", "..wiiw.", "..mmm.."], ["kkk.", "wpgk", "wpiw", "wiw.", ".mm."]),
    "wide": (["..kkkk.", ".kwppgk", "kwwppiw", ".kwiiww", "..mmmm."], ["kkk.", "wpgk", "wpik", "wiwk", ".mm."]),
    "soft": ([".......", "..kkkk.", "kkwpgwk", "..wiiw.", "..mmm.."], ["....", "kkk.", "wpgk", "wiw.", ".mm."]),
    "stern": ([".......", "kkkkkk.", ".kwpgkk", "..wiiw.", "..mmm.."], ["....", "kkkk", "wpgk", "wiw.", ".mm."]),
    "lash": (["..kkkk.", "kkwppgk", ".Kwppiw", "..wiiw.", "..mmm.."], ["kkkk", "wpgk", "wpiw", "wiw.", ".mm."]),
    "shut": ([".......", ".......", "k....k.", ".kkkk..", "..mm..."], ["....", "....", "k..k", ".kk.", "...."]),
    "smile": ([".......", "..kkk..", ".k...k.", "k.....k", "......."], ["....", ".kk.", "k..k", "....", "...."]),
}


def eyes(d, skin, iris, kind="open", x=18.6, y=20.6, far=31.4, white=SCLERA):
    """Both eyes. iris: (mid, dark)."""
    key = {"k": skin[0], "K": skin[1], "w": white, "g": GLINT, "i": iris[0], "d": iris[1], "p": INK, "m": skin[2]}
    near, away = EYES[kind]
    d.stamp(near, x, y, key)
    d.stamp(away, far, y, key)


def brows(d, cols, near, far, lift=None, y=0.0):
    """Two brow shapes from head points; they rise while talking. cols: (dark, mid) hair tones."""
    up = -(1.4 if lift is None else lift) if d.talk else 0.0
    for pts in (near, far):
        m = d.h(*[(px, py + up + y) for px, py in pts])
        d.s.put(m, cols[1])
        d.s.put(m & ~R.shift(m, 0, -1), cols[0])


BROW_THIN = ([(18.6, 19.6), (21, 17.6), (25.4, 17.2), (27.4, 18.6), (25, 18.8), (21, 19.2)],
             [(31.4, 18.4), (33.4, 17.2), (35.4, 18.4), (33.4, 18.8)])
BROW_THICK = ([(17.6, 20.2), (19.6, 17.4), (24.6, 16.2), (28.4, 18), (27.6, 19.8), (23.4, 19), (19.6, 20.4)],
              [(31.2, 18.6), (33.6, 16.8), (36, 18.4), (35.6, 19.8), (33, 19.6)])
BROW_STERN = ([(17.8, 18.2), (20, 16.4), (25, 17.4), (28.8, 19.8), (27.6, 21), (23, 19.4), (19, 19.4)],
              [(31, 20.2), (34, 17.6), (36, 17.2), (35.8, 19), (32.4, 21)])


def nose(d, skin, kind="small"):
    """The nose between the eyes, breaking the far cheek line a little when it is big."""
    s = d.s
    if kind == "button":
        d.stamp(["lll.", "llhl", "dlld", ".dd."], 28, 24, {"l": skin[4], "h": skin[5], "d": skin[2]})
        return
    pts = {"small": [(30, 21), (31.2, 21), (31.6, 23), (33, 26), (31.6, 28), (28.6, 27.6), (28.6, 25)],
           "long": [(29.8, 19.6), (31.2, 19.6), (32, 22.6), (34.4, 27.6), (32.4, 29.6), (28.4, 28.8), (28.6, 24)],
           "hook": [(29.8, 19), (31.8, 19), (34, 22.4), (35.4, 27), (33, 29.8), (28.8, 28.6), (28.8, 23)],
           "broad": [(29.4, 20.6), (31.4, 20.6), (32.4, 23), (35, 26.4), (33.4, 29), (28.2, 28.8), (26.8, 26.6), (28.4, 23)],
           "bulb": [(29.8, 20), (31.4, 20), (32.6, 22.6), (36.6, 24), (37.8, 27), (35.6, 30), (31, 30.4), (28.2, 28), (29.4, 23)]}[kind]
    m = d.h(*pts)
    inside = s.alpha & ~np.all(s.rgba[..., :3] == np.array(INK[:3]), axis=-1)
    skin_px = R.empty(48, 48)
    for c in skin:
        skin_px |= np.all(s.rgba[..., :3] == np.array(c[:3]), axis=-1)
    s.put(R.dilate(m) & ~m & ~skin_px & d.h((33, 14), (42, 14), (42, 34), (33, 34)), INK)
    s.put(R.shift(m, -1, 0) & ~m & skin_px, skin[2])
    s.put(R.shift(m, 0, 1) & ~m & inside, skin[1])
    s.put(m, skin[3])
    s.put(m & R.shift(m, 1, 0) & ~R.shift(m, 0, -1), skin[2])
    s.put(m & ~R.shift(m, 0, -2) & R.shift(m, 0, -1) & R.shift(m, 1, 0), skin[3])
    lit = m & R.shift(m, 1, 0) & R.shift(m, 0, -2)
    s.put(lit, skin[4])
    tip = {"small": (31, 25), "long": (31.6, 26), "hook": (33, 24.6), "broad": (32, 25), "bulb": (33.6, 25)}[kind]
    x, y = d.at(*tip)
    s.put(s.px((x, y), (x + 1, y), (x + 1, y + 1)) & m, skin[5])


MOUTHS = {   # k line, d corner / crease, m lip, l lit lower lip, o open, t tongue, w teeth
    "smile": ["d......", ".kk...d", "...kkk.", "...mm.."],
    "flat": [".......", "dkkkkk.", "..mmm.."],
    "grim": ["..kkkk.", "dk....d", "..mmm.."],
    "grin": ["d.....d", "kwwwwwk", ".kkkkk.", "..mmm.."],
    "smirk": ["......d", "....kk.", "dkkk...", "..mm..."],
}
MOUTHS_OPEN = {
    "talk": [".kkkkk.", "koooook", "kotttok", ".ktttk.", "..kkk.."],
    "small": ["..kkk..", ".kooook", ".kottk.", "..kkk.."],
    "grin": ["kkkkkkk", "kwwwwwk", "kooootk", ".kottk.", "..kkk.."],
    "round": ["..kkk..", ".koook.", ".kootk.", ".kotok.", "..kkk.."],
}


def mouth(d, skin, shut="smile", open_="talk", x=25, y=30, lip=None):
    key = {"k": skin[0], "d": skin[1], "m": lip or skin[2], "l": skin[4], "o": MOUTH, "t": TONGUE, "w": SCLERA}
    d.stamp(MOUTHS_OPEN[open_] if d.talk else MOUTHS[shut], x, y, key)


# --- world sprites ---------------------------------------------------------------------------
def beat(kind, f):
    """The shared clock of the two rows. (body dx, dy), (head dx, dy) one beat later, cloth lag."""
    if kind == "idle":
        return {"body": ((0, 0), (0, 0), (0, 1), (0, 1))[f], "head": ((0, 0), (0, 0), (0, 0), (0, 1))[f],
                "lag": (1, 0, 0, 1)[f], "sway": (0, 1, 1, 0)[f], "mouth": 0, "blink": f == 3, "brow": 0}
    return {"body": ((0, 0), (0, 0), (1, 0), (0, 0))[f], "head": ((0, 0), (1, -1), (1, 0), (1, 0))[f],
            "lag": (0, 0, 1, 1)[f], "sway": (0, 1, 1, 0)[f], "mouth": (0, 2, 1, 2)[f], "blink": False, "brow": (0, 1, 1, 0)[f]}


def layer(s, draw, *args, **kw):
    """Draws a part on its own canvas, outlines it and puts it on `s`: parts overlap cleanly."""
    p = Spr(s.w, s.h)
    draw(p, *args, **kw)
    p.outline()
    s.over(p)
    return p


def hair(s, art, x, y, key):
    """Hair on a drawn head: ink only on the outside, so no line cuts it off from the face."""
    p = Spr(s.w, s.h)
    p.stamp(art, x, y, key)
    s.put(R.dilate(p.alpha) & ~s.alpha, INK)
    s.over(p)


def boots(s, ramp_, xs=(18, 25), top=39, y=45, trousers=None):
    """Far boot in shadow, near boot lit; big toes to the right. trousers: ramp of the leg above."""
    for i, x in enumerate(xs):
        c = [ramp_[0], ramp_[1], ramp_[1]] if i == 0 else [ramp_[1], ramp_[2], ramp_[3]]
        leg = s.rect(x, top, x + 3, y)
        foot = s.rect(x, y - 2, x + 5, y) | s.rect(x + 6, y - 1, x + 6, y)
        s.put(R.dilate(leg | foot) & ~(leg | foot), INK)
        s.put(leg | foot, c[1])
        s.put(s.rect(x, top, x, y) | s.rect(x, y, x + 6, y), c[0])
        s.put(s.rect(x + 3, y - 2, x + 5, y - 2), c[2])
        if trousers:
            t = [trousers[0], trousers[1]] if i == 0 else [trousers[1], trousers[2]]
            s.put(s.rect(x, top, x + 3, y - 4), t[1])
            s.put(s.rect(x, top, x, y - 4), t[0])


def sleeve(s, pts, ramp_, far=False, r0=2.5, r1=1.8, tones=(2, 3, 4)):
    """An arm: tube through pts with a shaded underside. Far arms take the tones one step down."""
    a, b, c = (max(t - 1, 0) for t in tones) if far else tones
    arm = s.limb(pts, r0, r1)
    s.put(R.dilate(arm) & ~arm, INK if far else ramp_[0])
    s.put(arm, ramp_[b])
    s.put(arm & ~R.shift(arm, 0, -1), ramp_[a])
    if not far:
        s.put(arm & ~R.shift(arm, 0, 1) & R.shift(arm, -1, 0), ramp_[c])


HANDS = {    # art, offset of its top-left corner from the wrist
    "rest": (["kkkk", "kslk", "kmsk", ".kk."], (-1, -1)),
    "fist": ([".kkk.", "kslsk", "kmssk", ".kkk."], (-2, -1)),
    "palm": ([".....k.", "kkkkksk", "klllssk", "kmmssk.", ".kkkk.."], (-2, -2)),
    "up": ([".k.k.k.", "kskskSk", "klslsk.", "kmsssk.", ".kkkk.."], (-2, -3)),
    "wide": (["..kkkkk", "kksllsk", "klsskk.", "kmssllk", ".kkkkk."], (-2, -2)),
    "point": ([".kkkkkk", "ksllssk", "kmsskk.", ".kkk..."], (-2, -2)),
    "grip": ([".kkkk.", "klsssk", "kmmmsk", "klsssk", ".kkkk."], (-3, -2)),       # round an upright shaft
}


def hand(s, x, y, kind, skin):
    art, (ox, oy) = HANDS[kind]
    s.stamp(art, x + ox, y + oy, {"k": INK, "s": skin[3], "S": skin[3], "l": skin[4], "m": skin[2]})


HEAD = [     # 11x10, the player's head: ear at x 3, eyes at x 7 and 9, y 4-5
    "..mmmmmmm..",
    ".mmmssssss.",
    "mmmsssslllm",
    "mmmsssllllm",
    "mmsssslllll",
    "mmmssslllll",
    "dmmssslllll",
    ".dmmssllll.",
    "..dmmssss..",
    "....mmm....",
]


def head(s, x, y, skin, mouth_=0, blink=False, eye=INK, art=HEAD, lip=None, brow=None, lift=0):
    """Head with its top-left corner at (x, y), its outline, two dark eyes like the player's, a
    mouth (0 shut, 1 half, 2 open) and brows (a colour)."""
    p = Spr(s.w, s.h)
    p.stamp(art, x, y, {"d": skin[1], "m": skin[2], "s": skin[3], "l": skin[4]})
    p.outline()
    if blink:
        p.put(p.px((x + 7, y + 5), (x + 9, y + 5)), skin[1])
    else:
        p.put(p.px((x + 7, y + 4), (x + 7, y + 5), (x + 9, y + 4), (x + 9, y + 5)), eye)
    if brow:
        p.put(p.px((x + 6, y + 2 - lift), (x + 7, y + 2 - lift), (x + 9, y + 2 - lift), (x + 10, y + 2 - lift)), brow)
    m = {0: [(8, 7), (9, 7)], 1: [(8, 7), (9, 7)], 2: [(8, 7), (9, 7), (8, 8), (9, 8)]}[mouth_]
    p.put(p.px(*[(x + a, y + b) for a, b in m]), (lip or skin[1]) if mouth_ == 0 else MOUTH)
    s.over(p)


def sheet(frame, cell=(48, 48)):
    """4 idle and 4 talk frames -> the sheet. frame(kind, f) -> Spr."""
    return kit.pack([[frame(k, f) for f in range(4)] for k in ("idle", "talk")], cell, 4)
