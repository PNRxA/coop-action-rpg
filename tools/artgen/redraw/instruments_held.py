"""The playable instruments in a player's hands: `instruments/held*.png` and `instruments/hands.png`.

The paper doll gets no new rows. A player who plays shows an existing row and frame of the doll
(`POSES`) and these 48x48 cells are laid over it on the same anchor, one row per instrument, one
column per held frame (0 = rest, 1.. = one per note):

    held_back   behind the doll
    held        over the doll
    hands       over the instrument: greyscale fingers, multiplied by the skin colour like the body
    held_glow   over everything, unlit: what shines by itself

Every cell is drawn from the skeleton of the pose it is shown on, so the instrument meets the hands.
Where the near arm passes in front of an instrument the cell is simply left open (`through`): the
doll's own sleeve and hand show there, whatever it wears.
"""
from __future__ import annotations

import math

import artkit as kit
import poses
import rig
from artkit import BONE, CRIMSON, EMBER, GOLD, HIDE, INK, LEATHER, STEEL, TEAL, WOOD, Spr
from redraw import doll_kit as D

R = kit.R
CELL, COLUMNS = 48, 4
VARNISH = kit.ramp("2c1230", "5c2034", "973a30", "c9602f", "ea9440", "fbcf74")     # the fiddle's red-gold
PALE = kit.ramp("3a2440", "7a4c48", "b07c50", "d8ab68", "f0d391", "fdf0c4")        # boxwood, spruce
CLOTH = kit.ramp("171433", "232453", "2c4a72", "3f7690", "78b0a8", "c8e0c0")       # the bellows' folds
ROSE = kit.ramp("361c46", "713a70", "b4628e", "e596a8", "f9cbc4", "fff0e4")

# instrument: [(anim, frame) of column 0 (rest), 1, 2, ...]
POSES = {
    "lute": [("aim_side", 3), ("aim_side", 1), ("aim_side", 3)],
    "whistle": [("aim_side", 0), ("aim_side", 0), ("aim_side", 0), ("aim_up", 0)],
    "fiddle": [("aim_side", 3), ("aim_side", 1), ("aim_side", 3)],
    "bars": [("idle_c", 0), ("craft", 3), ("craft", 2), ("fish", 0)],
    "bellows": [("aim_side", 0), ("aim_side", 1), ("aim_side", 3), ("aim_side", 0)],
    "drum": [("aim_side", 3), ("aim_up", 0), ("aim_side", 0)],
}
# The cell pixel the notes float up from.
NOTE_AT = {"lute": (38, 24), "whistle": (41, 27), "fiddle": (37, 23), "bars": (39, 30), "bellows": (38, 21), "drum": (39, 14)}


def skeleton(anim, frame):
    return rig.build(poses.table()[anim][frame])


class Cell:
    """One held frame: a canvas for each of the four sheets, and the skeleton under it."""

    def __init__(self, name, i):
        self.anim = POSES[name][i]
        self.sk = skeleton(*self.anim)
        self.back, self.front, self.hands, self.glow = (Spr(CELL) for _ in range(4))
        self.near, self.far = self.sk.hand_f, self.sk.hand_b

    def shape(self, m, ramp, base=3, planes=(), on=None):
        """A flat shape in an ink ring; planes = (mask, tone) in order, clipped to it."""
        s = on or self.front
        s.put(R.dilate(m) & ~m, INK)
        s.put(m, ramp[base])
        for pm, t in planes:
            s.put(pm & m, ramp[t])
        return m

    def through(self):
        """Opens the instrument where the near arm lies in front of it."""
        self.front.rgba[R.dilate(D.arm_mask(self.sk, True))] = 0

    def fingers(self, art, x, y):
        """Skin over the instrument, in the tones of the doll's body: 1 ink, 3 shade, 4, 5 light."""
        self.hands.stamp(art, x, y, {str(t): D.T[t] for t in range(1, 7)})

    def palm(self, x, y):
        """The near hand, where the instrument or the doll's own drawing order hides it."""
        self.fingers([".11.", "1551", "1541", "1331", ".11."], x - 1, y - 1)


def lit(m, dx=0, dy=-1):
    return D.edge(m, dx, dy)


# --- Wicklute ------------------------------------------------------------------------------------
LANTERN = ["..1..", ".111.", "12321", "12331", "12321", ".111."]       # the sound hole


def lute(c, i):
    """A small pear body across the belly, its neck held up by the far hand, the peg box bent back."""
    s = c.front
    hx, hy = c.far
    F = D.Frame((hx, hy), -24)                              # x along the neck, towards the pegs
    head = F.poly([(4.0, -1.6), (6.0, -5.6), (8.2, -4.8), (6.8, 1.0), (4, 1.2)])
    c.shape(head, WOOD, 2, [(lit(head, 1, 0), 3)])
    pegs = sorted(zip(*D.np.nonzero(lit(head, 1, 0))))
    for y, x in (pegs[1], pegs[-3]):
        c.shape(s.px((x + 1, y)) & ~head, GOLD, 4)
        s.put(s.px((x, y)), WOOD[3])
    neck = F.poly([(-6, -1.1), (5.0, -1.1), (5.0, 1.1), (-6, 1.1)])
    c.shape(neck, WOOD, 2, [(lit(neck, 0, 1), 1)])
    body = F.blob([(-4.6, 0), (-7, -2.6), (-11, -5.2), (-16, -5.4), (-19, -2.6), (-19.4, 1.4), (-17, 4.8), (-12, 5.4), (-7.4, 3)])
    under = lit(body, 0, 1) | lit(body, -1, 0)
    c.shape(body, PALE, 3, [(under, 1), (R.shift(lit(body, 0, 1), 0, -1), 2), (lit(body) & ~under, 4)])
    s.put(F.line((-15.4, 0), (4, 0)) & (neck | body), BONE[4])                     # the strings
    s.put(F.line((-15.8, -1.8), (-15.8, 1.8)) & body, WOOD[1])                      # the bridge
    x, y = (int(math.floor(v)) for v in F.p(-10.4, 0.2))
    s.stamp(LANTERN, x - 2, y - 3, {"1": WOOD[1], "2": EMBER[3], "3": EMBER[4]})
    c.glow.stamp([r.replace("1", ".") for r in LANTERN], x - 2, y - 3, {"2": EMBER[3], "3": EMBER[4]})
    c.through()
    if i == 1:
        c.palm(int(c.near[0]) - 1, int(c.near[1]))
    c.fingers(["5.5", "545", "4.4"], int(hx) - 1, int(hy) - 1)


# --- Reed Whistle ----------------------------------------------------------------------------------
def whistle(c, i):
    """A straight pipe of pale reed with a dark mouthpiece and three bindings; one hand above the other."""
    sk, s = c.sk, c.front
    mx, my = math.floor(sk.head[0]) + 5.5, math.floor(sk.head[1]) + 4.5
    a, b = [((28.5, 30.5), (42.5, 32.5)), ((mx, my), (mx + 12.6, my + 8.4)), ((mx, my), (mx + 12.6, my + 8.4)),
            ((mx, my), (mx + 11, my - 9))][i]
    pipe = D.taper(a, b, 0.95, 1.2)
    c.shape(pipe, PALE, 3, [(lit(pipe), 4), (lit(pipe, 0, 1), 2)])
    s.put(pipe & D.disc(a, 2.4), WOOD[3])
    s.put(pipe & D.disc(D.lerp(a, b, 0.94), 0.9), CRIMSON[3])
    for t in (0.50, 0.82):                                  # finger holes
        s.put(s.px(D.lerp(a, b, t)) & pipe, WOOD[1])
    if i == 0:
        c.fingers(["5.5", "545"], int(c.near[0]) - 1, int(c.near[1]) - 1)
        c.fingers(["5.5", "545"], int(c.far[0]) - 1, int(c.far[1]) - 1)
        return
    for h, t, up in ((c.near, 0.30, i == 2), (c.far, 0.68, i == 1)):
        x, y = (int(math.floor(v)) for v in D.lerp(a, b, t))
        c.fingers([".5.", "545", "444"] if up else ["555", "454"], x - 1, y - 1 - up)


# --- Moth Fiddle -----------------------------------------------------------------------------------
def fiddle(c, i):
    """Four scalloped wings under the chin, an eye spot on each big one; the bow crosses them."""
    s = c.front
    hx, hy = c.far
    chin = (c.sk.neck[0] + 4.4, c.sk.neck[1] + 0.4)
    F = D.Frame((hx, hy), math.degrees(math.atan2(hy - chin[1], hx - chin[0])))
    neck = F.poly([(-4, -.9), (4.4, -.9), (4.4, .9), (-4, .9)])
    c.shape(neck, WOOD, 1)
    scroll = D.disc(F.p(5.2, -0.8), 1.6)
    c.shape(scroll, VARNISH, 3, [(lit(scroll), 4)])
    body = F.blob([(-1.8, 0), (-2.4, -4.0), (-5, -4.4), (-6.6, -1.8), (-8.4, -4.8), (-12, -4.2), (-12.6, 0),
                   (-12, 4.2), (-8.4, 4.8), (-6.6, 1.8), (-5, 4.4), (-2.4, 4.0)])
    c.shape(body, VARNISH, 3, [(lit(body, 0, 1) | lit(body, -1, 0), 2), (lit(body), 4)])
    s.put(F.line((-11, 0), (4, 0)) & (neck | body), BONE[4])
    s.put(F.px((-9.8, 2.6), (-9.8, 1.8), (-4.2, 2.4)) & body, VARNISH[1])
    s.put(F.px((-9.8, -2.6), (-4.2, -2.4)) & body, VARNISH[1])
    n = c.near                                               # the bow, along the line the hand travels
    d = D.direction(145 if i else 42)
    q = (-d[1], d[0]) if d[1] < 0 else (d[1], -d[0])
    k = 16 if i else 11
    heel, tip = (n[0] - d[0] * 2, n[1] - d[1] * 2), (n[0] + d[0] * k, n[1] + d[1] * k)
    stick = D.line(heel, tip)
    hair = D.line((n[0] - q[0] * 1.4, n[1] - q[1] * 1.4), (tip[0] - q[0] * 0.7, tip[1] - q[1] * 0.7))
    c.through()
    s.put(R.dilate(stick | hair) & ~D.R.erode(body), INK)
    s.put(hair, BONE[4])
    s.put(stick, WOOD[3])
    c.palm(int(n[0]) - 1, int(n[1]) - 1)
    c.fingers(["5.5", "545"], int(hx) - 1, int(hy) - 1)


# --- Glowbars --------------------------------------------------------------------------------------
BARS = [TEAL, TEAL, kit.MOSS, GOLD, ROSE]                      # long and low to short and high
STRUCK = (None, 2, 4, 1)


def bars(c, i):
    """Five shining bars hung on two rails over a folding stand; the mallet lies on the one that sounds."""
    s = c.front
    for a, b in (((34, 38), (43, 45.4)), ((43, 38), (34, 45.4))):
        leg = s.limb([a, b], .9)
        c.shape(leg, WOOD, 2, [(lit(leg), 3)])
    for y0, y1 in ((35, 35), (39, 38)):
        rail = s.line((31, y0), (44, y1))
        c.shape(rail, GOLD, 2)
    for k, ramp in enumerate(BARS):
        x = 31 + 3 * k
        m = s.rect(x, 33 + (k + 1) // 2, x + 1, 41 - (k + 1) // 2)
        hit = k == STRUCK[i]
        c.shape(m, ramp, 4 if hit else 3, [(lit(m), 5 if hit else 4)])
        c.glow.put(m, ramp[4 if hit else 3])
        c.glow.put(lit(m), ramp[5 if hit else 4])
    n = c.near
    if i == 0:
        tip = (n[0] + 4, n[1] - 7)
    else:
        tip = (31 + 3 * STRUCK[i] + 1, 33 + (STRUCK[i] + 1) // 2 - 0.5)
    stick = D.line(n, tip)
    s.put(R.dilate(stick), INK)
    c.glow.rgba[R.dilate(stick)] = 0
    s.put(stick, PALE[3])
    ball = D.disc(tip, 1.6)
    c.shape(ball, CRIMSON, 3, [(lit(ball), 4)])
    c.glow.rgba[R.dilate(ball)] = 0
    c.palm(int(n[0]) - 1, int(n[1]) - 1)


# --- Bellowbox -------------------------------------------------------------------------------------
def bellows(c, i):
    """Two wooden ends with brass corners, cloth folds between them; out, wide out, and in."""
    s = c.front
    n, f = c.near, c.far
    a, b = (n[0] - (0.5 if i in (1, 2) else 1.5), n[1] + 1.5), (f[0] + 1.5, f[1] + 1.5)
    if i == 2:                                              # hung open: the low end leans out
        a = (a[0] + 0.5, a[1] + 0.5)
    tilt = 14 if i == 2 else 0
    A, B = D.Frame(a, tilt), D.Frame(b, -tilt)
    folds = max(2, int(round((b[0] - a[0]) / 2.6)))
    tops, lows = [], []
    for k in range(2 * folds + 1):
        t, h = k / (2 * folds), 4.2 if k % 2 else 3.0
        p, q = D.lerp(A.p(0, -1), B.p(0, -1), t), D.lerp(A.p(0, 1), B.p(0, 1), t)
        sag = (1.6 if i == 2 else 0) * (1 - (2 * t - 1) ** 2)
        tops.append((p[0], p[1] - h + 1 + sag))
        lows.append((q[0], q[1] + h - 1 + sag))
    cloth = s.poly(tops + lows[::-1])
    c.shape(cloth, CLOTH, 3)
    for k in range(0, 2 * folds + 1, 2):                    # the valleys
        s.put(s.line(tops[k], lows[k]) & cloth, CLOTH[1])
    s.put(lit(cloth), CLOTH[4])
    for F, w, h in ((B, 1.3, 4.6), (A, 1.8, 5.2 if i != 2 else 4.4)):
        m = F.poly([(-w, -h), (w, -h), (w, h), (-w, h)])
        c.shape(m, WOOD, 3, [(lit(m, -1, 0), 2), (lit(m) | lit(m, 0, 1), 5)])
        s.put(m & (lit(m) | lit(m, 0, 1)), GOLD[3])
    if i == 1:
        c.through()
    c.palm(int(n[0]) - 1, int(n[1]) - 1)
    c.fingers(["55", "54", "44"], int(f[0]) + 1, int(f[1]) - 1)


# --- Hearth Drum -----------------------------------------------------------------------------------
def drum(c, i):
    """A round frame drum on the far hand, a hearth flame painted on the skin, brass jingles in the rim."""
    s = c.front
    o = (math.floor(c.far[0]) + (0.5 if i == 1 else 0) + 1, math.floor(c.far[1]) - (2 if i != 1 else 1))
    rim = D.disc(o, 7.5)
    c.shape(rim, WOOD, 3, [(lit(rim), 4), (lit(rim, 0, 1), 2)])
    skin = D.disc(o, 5.7)
    s.put(R.dilate(skin) & rim, WOOD[1])
    s.put(skin, BONE[3])
    s.put(skin & ~R.shift(skin, 1, -1), BONE[4])
    s.put(skin & ~R.shift(skin, -1, 1) & ~lit(skin), BONE[2])
    x, y = int(o[0]), int(o[1])
    s.stamp(["..a..", ".aa..", ".aba.", "abbba", "abcba", ".aaa."], x - 2, y - 3, {"a": CRIMSON[3], "b": EMBER[3], "c": EMBER[4]})
    shake = (0, 1, -1)[i]
    for deg in (-90, -18, 54, 126, 198):
        jx, jy = kit.polar(o[0], o[1], 6.9, deg + 14 * shake)
        m = D.disc((jx, jy), 1.2) & rim
        s.put(R.dilate(m) & rim & ~skin, WOOD[1])
        s.put(m, GOLD[3])
        s.put(lit(m), GOLD[4])
    if i:
        c.through()
        c.palm(int(c.near[0]) - 1, int(c.near[1]) - 1)


DRAW = {"lute": lute, "whistle": whistle, "fiddle": fiddle, "bars": bars, "bellows": bellows, "drum": drum}


def cells(name):
    out = []
    for i in range(len(POSES[name])):
        c = Cell(name, i)
        DRAW[name](c, i)
        out.append(c)
    return out


def sheet(layer):
    return kit.pack([[getattr(c, layer) for c in cells(n)] for n in DRAW], (CELL, CELL), COLUMNS)


FILES = {"instruments/held.png": lambda: sheet("front"), "instruments/held_back.png": lambda: sheet("back"),
         "instruments/hands.png": lambda: sheet("hands"), "instruments/held_glow.png": lambda: sheet("glow")}
