"""Cairnwarden (64x56): a stooped keeper stacked from weathered sandstones behind a big carved ward.

Every stone is a hand-cut outline in the coordinates of the idle pose. A pose moves and tilts the
stones one by one (`shift`), after an overall lean about the feet; walk, shove and collapse are the
same stones in other places. The ward is a thick round slab: `rx` says how far it is turned to the
viewer. Second sheet: the wall of wind it shoves along the floor.

How it moves: it is balanced, not built. Every move starts in the lowest stone and runs up the pile, and the one on top
is never sure of its place. What it does with the ward it does with all of its weight, and then it has none left.

Poses are written in the pixels of a 48x48 cell with the floor under row 47; the sheet's has 8 px more on either side
and above.
"""
from __future__ import annotations

import math

import numpy as np

import artkit as K
import raster as R
from redraw.afterlit_kit import canvas
from redraw.foe_kit import mirrored, mix, streaks
from redraw.gale_kit import ROSE, SAGE, SAND, WISP, add

SPR = canvas(64, 56, 8, 8)
C = K.hx("8cf4e4")              # bright enough for enemies.glow_overlay
WHITE = K.hx("e6fff4")          # glows only beside enough C
HOT = K.hx("aafff6")            # the palest tone that glows by itself
COLD = K.ramp("1c1e33", "28344a", "3c5160", "5d7476", "85988c", "aeb9a2")      # stone in the ward's shade

STONES = {
    "far_foot": ((23, 40.4), (32, 40), (34, 42.4), (35, 47), (23, 47)),
    "near_foot": ((13, 41), (14.2, 39.6), (22, 40.2), (24, 43), (24, 47), (11.4, 47), (11.6, 43.4)),
    "hip": ((11, 37.4), (13.2, 34.8), (30, 34.2), (34, 36), (34, 39), (30, 41.4), (13, 41.6), (11.4, 40)),
    "belly": ((14, 30), (28, 29), (31, 31), (30.4, 35), (15, 36), (13.6, 34)),
    "chest": ((10, 27), (11.2, 23), (15, 19.8), (22, 18.4), (28, 19.4), (31.4, 23.4), (30.6, 28), (26.4, 30.8),
              (13, 31.6), (10.4, 30)),
    "jaw": ((23, 18.4), (33, 18), (34, 20.4), (31.6, 23.6), (25, 23.8), (22.4, 21.4)),
    "brow": ((18.4, 13.6), (20.6, 11.4), (31, 11), (35.4, 12.4), (36, 15), (33.4, 16.6), (21, 17), (18.4, 15.8)),
    "crown": ((22.4, 8.4), (24.4, 6.2), (28.6, 6), (31, 8), (30.6, 11), (23, 11.4)),
    "arm": ((13.4, 27.4), (16.4, 26.4), (19.4, 28), (19.4, 32), (16, 33), (13, 31)),
    "fore": ((15.4, 32.4), (17.4, 31), (24, 31.6), (25, 36), (22.6, 37.2), (17, 37), (15.4, 35.4)),
}
BASE = {"far_foot": 3, "near_foot": 3, "hip": 2, "belly": 2, "chest": 2, "jaw": 2, "brow": 3, "crown": 3, "arm": 3,
        "fore": 3}
# sediment lines and cracks: they say sandstone, not skin
STRATA = {"near_foot": ((10, 44), (17, 44)), "hip": ((12, 38.6), (24, 38)), "arm": ((15, 30), (20, 30)),
          "chest": ((20, 28), (22, 25.6), (21, 24), (23, 21.6))}
HEAD = ("jaw", "brow", "crown")
STOOP = 5               # how far the head hangs below where its stones are written down
CENTRE = {k: (sum(x for x, _ in v) / len(v), sum(y for _, y in v) / len(v)) for k, v in STONES.items()}


def stone(s, pts, base=3, ramp=SAND, bevel=2.0):
    """One boulder: a flat face, a lit top plane, a shaded underside; each edge plane takes its tone
    from the way it faces."""
    m = s.poly(pts)
    if not m.any():
        return m
    add(s, m, ramp[0])
    X, Y = R.grid(s.w, s.h)
    X, Y = X - s.at[0], Y - s.at[1]
    turn = 1 if sum(a[0] * b[1] - b[0] * a[1] for a, b in zip(pts, pts[1:] + pts[:1])) > 0 else -1
    best = np.full(m.shape, 1e9)
    idx = np.full(m.shape, base)
    for (ax, ay), (bx, by) in zip(pts, pts[1:] + pts[:1]):
        ll = math.hypot(bx - ax, by - ay)
        if ll < 0.5:
            continue
        nx, ny = (by - ay) / ll * turn, -(bx - ax) / ll * turn
        sky = round(-0.88 * ny + 0.34 * nx, 6)
        wide, tone = ((bevel, base + 1) if sky > 0.5 else (0, base) if sky > -0.1 else
                      (bevel * 0.7, base - 1) if sky > -0.6 else (bevel, base - 1))
        t = np.clip(((X - ax) * (bx - ax) + (Y - ay) * (by - ay)) / (ll * ll), 0, 1)
        d = np.round(np.hypot(X - ax - t * (bx - ax), Y - ay - t * (by - ay)), 6)
        near = m & (d < best)
        best[near] = d[near]
        idx[near] = base
        idx[near & (d < wide)] = tone
    idx = K.merge_specks(np.clip(idx, 1, 5), m, 3)
    for t in range(1, 6):
        s.put(m & (idx == t), ramp[t])
    return m


class Pose:
    """lean: degrees about the ground point, dy: the stack above the feet sinks by it. Any stone may
    get its own (dx, dy, degrees); `head` moves the three stones of the head together."""

    def __init__(self, lean=0.0, dy=0.0, dx=0.0, head=(0, 0, 0), pivot=(21, 44), stoop=STOOP, **shift):
        self.lean, self.dx, self.dy, self.pivot, self.shift = lean, dx, dy, pivot, shift
        self.head = (head[0], head[1] + stoop, head[2])

    def at(self, name, pts):
        """Points given beside stone `name` in the idle pose -> where they are now."""
        dx, dy, deg = self.shift.get(name, (0, 0, 0))
        pts = K.xform(pts, (CENTRE[name][0] + dx, CENTRE[name][1] + dy), deg, pivot=CENTRE[name])
        if name.endswith("foot"):
            return pts
        if name in HEAD:
            dx, dy, deg = self.head
            pts = K.xform(pts, (25 + dx, 20 + dy), deg, pivot=(25, 20))
        return K.xform(pts, (self.pivot[0] + self.dx, self.pivot[1] + self.dy), self.lean, pivot=self.pivot)

    def stone(self, s, name, ramp=SAND):
        m = stone(s, self.at(name, STONES[name]), BASE[name], ramp)
        if name in STRATA:
            s.put(s.line(*self.at(name, STRATA[name])) & m, ramp[BASE[name] - 1])
        return m


def lichen(s, m, under):
    """Frosted sage on the crown stone and the back of the brow. m: both stones; under: a mask."""
    c = m & under
    s.put(R.shift(c, 0, 1) & m & ~c, SAND[2])
    s.put(c, SAGE[2])
    s.put(c & ~R.shift(c, 0, 2), SAGE[3])
    top = c & ~R.shift(c, 0, 1)
    s.put(top & (R.shift(top, 1, 0) | R.shift(top, -1, 0)), SAGE[4])


def head(s, p, look):
    """Three balanced stones; the eyes burn in the gap between the lower two."""
    gap = s.poly(p.at("jaw", ((22.4, 15), (33.6, 15), (33.8, 19), (23, 19.6))))
    add(s, gap, K.INK)
    s.put(gap, SAND[0])
    p.stone(s, "jaw")
    m = p.stone(s, "brow")
    m |= p.stone(s, "crown")
    lichen(s, m, s.poly(p.at("brow", ((16, 18), (16, 10), (22.6, 10), (22.6, 13), (21, 14.4), (21, 18))))
           | s.poly(p.at("crown", ((20, 4), (33, 4), (32, 8.6), (29, 8), (27, 9.4), (25, 9.4), (24, 12), (20, 12)))))
    x, y = p.at("jaw", [(29.6, 17.6)])[0]
    x, y = int(math.floor(x)), int(math.floor(y))
    s.put(s.rect(x - 4, y - 1, x + 4, y + 1) & s.alpha, SAND[0])
    lids, eye = {"on": (C, C), "hot": (HOT, HOT), "dim": (WISP[3], WISP[2]), "out": (SAND[2], SAND[0])}[look]
    for k in (x - 3, x + 1):
        s.put(s.rect(k, y, k + 2, y), lids)
        s.put(s.rect(k + 1, y + 1, k + 2, y + 1), eye)


def sash(s, p, sway=0.0, lift=0.0):
    """The scrap of prayer cloth knotted round the chest: a tail behind the back."""
    a, b, c, d = p.at("chest", [(14, 22.6), (11.4, 27), (11.6, 24.4), (15, 27.4)])
    tail = s.blob((a, (a[0] - 3, a[1] + 1), (b[0] - 2.4 - sway * 0.6, b[1] + 1 - lift * 0.5),
                   (b[0] - 3 - sway, b[1] + 9 - lift), (b[0] - 1.4 - sway, b[1] + 7.6 - lift),
                   (b[0] + 0.6 - sway * 0.8, b[1] + 10 - lift), (b[0] + 1.6, b[1] + 3), d))
    add(s, tail)
    s.put(tail, ROSE[2])
    s.put(tail & R.shift(tail, 2, 0) & ~R.shift(tail, 4, 0), ROSE[3])


def band(s, p, m):
    q = s.poly(p.at("chest", ((8, 23.4), (14, 24.2), (22, 21.4), (28, 17), (31, 19.4), (24, 24.6), (15, 27.8),
                              (8, 27.2)))) & m
    s.put(R.dilate(q) & m, SAND[1])
    s.put(q, ROSE[2])
    s.put(q & ~R.shift(q, 0, 1) | q & R.shift(q, 0, 1) & ~R.shift(q, 0, 2), ROSE[3])


def spiral(cx, cy, rx, ry, turns, start):
    n = 40
    pts = []
    for i in range(n + 1):
        t = i / n
        x, y = K.polar(0, 0, 0.08 + 0.92 * t, start + turns * 360 * t)
        pts.append((cx + x * rx, cy + y * ry))
    return pts


def ward(s, at, rx, ry, deg=0.0, heat=1, start=0.0, clip=None, thick=2.0):
    """The carved wind ward. heat 0 (dead) .. 3 (white-hot)."""
    cx, cy = at
    face = s.ell(cx, cy, rx, ry, deg)
    ox, oy = K.polar(0, 0, thick, 180 + deg) if ry >= rx else (0, thick)
    slab = face.copy()
    for k in (0.5, 1.0):
        slab |= s.ell(cx + ox * k, cy + oy * k, rx, ry, deg)
    if clip is not None:
        slab, face = slab & clip, face & clip
    add(s, slab, K.INK)
    s.put(slab, SAND[1])
    s.put(face, SAND[3])
    X, Y = R.grid(s.w, s.h)
    X, Y = X - s.at[0], Y - s.at[1]
    up = face & (Y - cy < -0.25 * ry + (cx - X) * 0.3)
    s.put(up, SAND[4])
    s.put(face & (Y - cy > 0.5 * ry), SAND[2])
    inner = s.ell(cx, cy, rx - 1.9, ry - 1.9, deg) & face
    s.put(inner, WISP[(0, 0, 1, 2)[heat]])
    line = R.empty(s.w, s.h)
    c = K.xform(spiral(0, 0, rx - 2.9, ry - 2.9, 1.75 if rx > 7 else 1.3, start), (cx - 0.5, cy - 0.5), deg)
    for a, b in zip(c, c[1:]):
        line |= s.line(a, b)
    line &= inner
    if heat == 3:
        s.put((R.shift(line, 0, 1) | R.shift(line, 1, 0) | R.shift(line, 0, -1)) & inner, C)
    s.put(line, (WISP[2], WISP[4], C, WHITE)[heat])
    if heat == 1:
        s.put(line & s.ell(cx, cy, rx * 0.5, ry * 0.5, deg), C)
    return slab


def fist(s, x, y, deg=0.0):
    p = lambda *q: K.xform(q, (x, y), deg)
    m = stone(s, p((-3, -2), (-1.4, -3), (2.6, -2.6), (3.2, 2), (2, 3), (-2.4, 3), (-3.2, 1.4)), 3)
    s.put(s.line(*p((0.6, 0), (3.4, 0))) & m, SAND[2])


def warden(p, disc, look="on", hand=None, sway=0.0, lift=0.0):
    """disc: arguments of `ward` (dict); hand: where the near fist holds it."""
    s = SPR()
    p.stone(s, "far_foot", COLD)
    sash(s, p, sway, lift)
    p.stone(s, "near_foot")
    p.stone(s, "hip")
    p.stone(s, "belly")
    band(s, p, p.stone(s, "chest"))
    head(s, p, look)
    p.stone(s, "arm")
    p.stone(s, "fore")
    ward(s, **disc)
    if hand:
        fist(s, *hand)
    return s


def pose(a, b=None, t=0.0, **more):
    """A Pose from a dict of its stones, or `t` of the way from one to another."""
    a, b = dict(a), dict(b or a)
    out = {}
    for k in sorted(set(a) | set(b)):
        zero = 0.0 if k in ("lean", "dy", "dx") else (0, 0, 0)
        out[k] = mix(a.get(k, zero), b.get(k, zero), t)
    out.update(more)
    return Pose(**out)


def idle(i):
    """A breath, from the bottom of the pile to the top."""
    up = [0.5 - 0.5 * K.cos(2 * math.pi * (i / 6 - d)) for d in (0.0, 0.12, 0.26)]
    b, late, top = (round(v) for v in up)
    p = Pose(chest=(0, b, 0), arm=(0, b, 0), fore=(0, late, 0), head=(0, late, 0), crown=(0, top - late, 0))
    return warden(p, dict(at=(31.6, 34.6 + late * 0.8), rx=7.2, ry=9.8, start=20), hand=(24.8, 35 + late), sway=0.6 + 0.6 * K.wave(i, 6, 0.3))


def walk(i):
    """One foot, and everything above it has to find its balance again."""
    u = i / 8 * 2 * math.pi
    lift = max(0.0, K.sin(u)) * 2.4, max(0.0, -K.sin(u)) * 2.4
    b = 1 if i % 4 == 0 else 0
    rock, late = K.sin(u), K.sin(u - 0.9)
    p = Pose(near_foot=(-2.4 * K.cos(u), -lift[0], 0), far_foot=(2.4 * K.cos(u), -lift[1], 0), hip=(0, 0, rock), belly=(round(rock), b, 0), chest=(round(-rock), b, -rock),
             head=(round(late), b, late * 2), crown=(round(-late), 0, late * 5), arm=(round(-rock), b, 0), fore=(0, b, 0))
    return warden(p, dict(at=(31.6, 34.6 + b * 0.8), rx=7.2, ry=9.8, start=20), hand=(24.8, 35 + b), sway=1.0 + K.wave(i, 8, 0.3))


def grit(s, *at):
    """Crumbs and dust from where stone meets stone."""
    for x, y, q in at:
        if q < 1:
            s.put(s.rect(x, y, x + 1, y) & ~s.alpha, SAND[3])
            continue
        m = s.blob([(x - q, y + q * 0.7), (x - q * 0.8, y - q * 0.3), (x, y - q), (x + q * 0.8, y - q * 0.4), (x + q, y + q * 0.7)]) & ~s.alpha
        s.put(m, SAND[2])
        s.put(m & ~R.shift(m, 0, 1), SAND[3])
    return s


def frames():
    REST = {}
    disc = lambda x=31.6, y=34.6, rx=7.2, ry=9.8, **k: dict(dict(at=(x, y), rx=rx, ry=ry, start=20), **k)  # noqa: E731
    # Its top stone slides. It feels for it, finds it, and sets it right, without ever taking its eyes off the door.
    idle_look = [warden(pose({}, crown=(1, 0, 6)), disc(), hand=(24.8, 35), sway=0.6), warden(pose({}, crown=(4, 0.6, 16), head=(0, 0, 2)), disc(), hand=(24.8, 35), sway=0.8),
                 warden(pose({}, crown=(7, 2.4, 34), head=(1, 0, 4)), disc(), "on", (24.8, 35), 1.0), warden(pose({}, crown=(8, 3, 38), head=(1, 1, 2), arm=(1, -4, -40), fore=(1, -8, -60)), disc(y=35.4), "on", (29, 24), 1.0),
                 warden(pose({}, crown=(7, 1, 26), arm=(2, -7, -60), fore=(3, -14, -80)), disc(y=35.4), "on", (36, 15), 0.6), warden(pose({}, crown=(1, -1, 4), arm=(2, -7, -60), fore=(2, -14, -80)), disc(y=35.4), "on", (32.4, 13.6), 0.4),
                 warden(pose({}, crown=(0, 0, 0), head=(0, 1, 0), arm=(2, -7, -60), fore=(2, -14, -80)), disc(y=35.4), "on", (30, 14), 0.4), warden(pose({}, arm=(1, -3, -20), fore=(1, -5, -40)), disc(), "on", (27, 28), 0.6),
                 warden(pose({}, chest=(0, 1, 0), head=(0, 1, 0)), disc(y=35.2), "on", (24.8, 36), 0.8)]
    grit(idle_look[2], (33, 12, 0), (20, 15, 0))
    grit(idle_look[6], (21, 16, 0), (35, 17, 0))
    # Somebody is behind it. From the feet up it begins to come round, the ward last.
    BR = dict(lean=-2, dy=1, hip=(-1, 0, -2), belly=(-1, 0, -3), chest=(-2, 1, -5), head=(-4, 0, -8), arm=(-1, 1, 0), near_foot=(-2, 0, 0))
    brace = [warden(pose(REST, BR, t, crown=(-1.5 * t, 0, -8 * t)), disc(31.6 - 2.6 * t, 34.6 - 3.4 * t, 7.2 + 0.8 * t, start=20 + 60 * t), "on", (24.8 - 2.0 * t, 35 - 2.4 * t), 0.6 + 1.6 * t)
             for t in (0.15, 0.4, 0.65, 0.85, 1.1)]
    turn = [mirrored(warden(pose(BR, hip=(2, 0, 0), belly=(2, 0, 2), chest=(3, 1, 0), head=(-1, 1, -4), arm=(4, 1, 0), fore=(0, 0, 0), near_foot=(3, 0, 0), far_foot=(-3, 0, 0)), disc(27, 32, 9.0, start=100), "on", None, 2.6), 32),
            warden(pose(BR, hip=(2, 0, 0), belly=(1, 0, -2), chest=(2, 1, 2), head=(-2, 1, 0), arm=(3, 1, 0), near_foot=(3, -1, 0), far_foot=(-3, 0, 0), crown=(-3, 0, -14)), disc(27.6, 32.4, 8.6, start=140), "on", (22, 34), -2.0),
            warden(pose({}, chest=(1, 1, 2), head=(1, 1, 3), crown=(-3, 0, -12), belly=(1, 1, 0)), disc(32.4, 35.4), "on", (25.6, 36), -1.0),
            warden(pose({}, head=(0, 0, -1), crown=(1, 0, 5)), disc(), "on", (24.8, 35), 1.4)]
    grit(turn[1], (10, 45, 1.8), (36, 45.4, 1.5))
    notice = [warden(pose({}, chest=(0, 1, 0), head=(0, 2, 2), crown=(0, -1, 0)), disc(y=35.4), "dim", (24.8, 36), 0.4),
              warden(pose({}, dy=-1, belly=(0, -1, 0), chest=(0, -2, -2), head=(0, -4, -6), crown=(-1, -3, -8), arm=(0, -2, 0), fore=(0, -1, 0)), disc(y=32.4, heat=2, start=60), "hot", (24.8, 33), 1.6, 3),
              warden(pose({}, chest=(0, -1, -1), head=(0, -2, -3), crown=(0, 0, 4), arm=(0, -1, 0)), disc(y=33.4, heat=2, start=90), "hot", (24.8, 34), 1.0, 2),
              warden(pose({}, chest=(0, 1, 0), head=(0, 1, 1), fore=(0, 1, 0)), disc(y=35.4, start=40), "on", (24.8, 36), 0.4)]
    grit(notice[1], (12, 30, 0), (34, 24, 0))
    W1 = dict(lean=-4, dy=1, head=(-1, 0, 0), fore=(2, -4, -20), arm=(1, -1, -10))
    W2 = dict(lean=-9, dy=2, head=(-2, 0, 6), fore=(2, -8, -50), arm=(1, -3, -20))
    W3 = dict(lean=-12, dy=3, belly=(0, 1, 0), chest=(0, 2, 0), head=(-1, 3, 10), fore=(1, -11, -70), arm=(-1, -4, -20))
    # Up goes the ward, a whole millstone of it, and the wind in it turns faster and faster.
    wind = [warden(pose({}, dy=1, chest=(0, 1, 0), head=(0, 1, 2)), disc(31.8, 36, start=40), "on", (25, 37), 0.2), warden(Pose(**W1), dict(at=(31, 29), rx=8.2, ry=10, heat=1, start=80), "on", (24.6, 29.4), 0),
            warden(pose(W1, W2, 0.55), dict(at=(30.6, 24.6), rx=8.6, ry=9.8, heat=2, start=130), "on", (23.6, 26), 0), warden(Pose(**W2), dict(at=(30, 20.5), rx=9, ry=9.6, heat=2, start=190), "hot", (22.8, 23), 0),
            warden(Pose(**W3), dict(at=(28, 16), rx=9.6, ry=9.6, heat=2, start=260), "hot", (20, 21), -1.6, 3),
            warden(pose(W3, W3, 0, lean=-14, crown=(-1, 0, -6)), dict(at=(27, 14.6), rx=10, ry=10, heat=3, start=340), "hot", (19, 20), -2.2, 4),
            warden(pose(W3, W3, 0, lean=-17, dy=4, crown=(-2, 0, -10)), dict(at=(25.4, 13.6), rx=10.6, ry=10.6, heat=3, start=430), "hot", (17.4, 20), -3, 5)]
    grit(wind[4], (8, 45.4, 1.5))
    S1 = dict(lean=20, dx=2, head=(-3, 0, -14), near_foot=(-4, 0, 0), far_foot=(2, 0, 0), fore=(5, -2, 0), arm=(3, 0, 0))
    S2 = dict(lean=12, dx=1, head=(-2, 0, -8), near_foot=(-3, 0, 0), far_foot=(2, 0, 0), fore=(5, -1, 0), arm=(3, 0, 0))
    gusts = ((14, 8, 30, 15, WISP[4]), (12, 13, 30, 20, WISP[3]), (20, 5, 33, 12, WISP[3]))
    shove = [warden(pose(S1, S1, 0, lean=25, dx=4, near_foot=(-6, 0, 0), crown=(-5, 0, -20)), dict(at=(42, 30), rx=5.4, ry=12.6, deg=14, heat=3, start=100), "hot", (34.6, 31.4), 4, 9),
             warden(pose(S1, crown=(-3, 0, -12)), dict(at=(39.4, 32), rx=6.0, ry=11.8, deg=8, heat=3, start=160), "hot", (32.4, 33), 5, 8),
             warden(pose(S1, S2, 0.5, crown=(0, 0, 0)), dict(at=(37.4, 32.6), rx=6.2, ry=11.2, deg=5, heat=2, start=200), "on", (31, 33.6), 5, 6),
             warden(pose(S2, crown=(2, 0, 8)), dict(at=(36, 33), rx=6.4, ry=11, deg=3, heat=2, start=220), "on", (30.4, 34), 4, 4),
             warden(pose(S2, dict(lean=8, dy=1, head=(1, 0, 10), fore=(2, 3, 30), arm=(0, 2, 0)), 0.5), dict(at=(36, 36.4), rx=7.6, ry=8.0, deg=20, heat=1, start=230), "dim", (29, 36.6), 2, 1)]
    streaks(shove[0], *gusts)
    grit(shove[0], (4, 45, 2.4), (-1, 45.6, 1.5))
    grit(shove[1], (2, 44.6, 1.8))
    low = dict(rx=9.0, ry=3.6, heat=0)
    R1 = dict(lean=8, dy=1, head=(1, 0, 10), fore=(2, 3, 30), arm=(0, 2, 0))
    R2 = dict(lean=8, dy=2, chest=(0, 1, 0), head=(1, 1, 14), fore=(2, 3, 30), arm=(0, 3, 0))
    rec = [warden(pose(R1, R2, 0.4, crown=(2, 0, 12)), dict(low, at=(36, 42.4)), "dim", (27, 40), 1.6, 1), warden(pose(R1, crown=(-1, 0, -4)), dict(low, at=(36, 41.6)), "dim", (27, 38.6), 1),
           warden(pose(R1, R2, 0.6), dict(low, at=(36, 42)), "dim", (27, 39.4), 0.4), warden(pose(R2), dict(low, at=(36, 42)), "dim", (27, 40), 0), warden(pose(R1, R2, 0.4), dict(low, at=(36, 42)), "dim", (27, 39.4), 0.4),
           warden(pose(R1), dict(low, at=(36, 42)), "dim", (27, 38.8), 0.8),
           warden(pose(R1, {}, 0.5, head=(1, 1, 5)), dict(at=(34.6, 38), rx=8.0, ry=7.0, heat=1, deg=10, start=0), "on", (26.4, 37), 1.0)]
    grit(rec[0], (46, 45.4, 2.0), (25, 45.6, 1.4))
    rec_hit = [warden(pose(R1, R1, 0, lean=2, chest=(-2, 0, -6), head=(-2, -2, -4), crown=(-4, -2, -22), belly=(1, 0, 3)), dict(low, at=(36, 41.8)), "out", (27, 38.6), 2.6, 2),
               warden(pose(R1, R1, 0, lean=6, chest=(-1, 0, -2), crown=(2, 0, 10)), dict(low, at=(36, 42)), "dim", (27, 39), 1.6, 1)]
    grit(rec_hit[0], (10, 24, 0), (14, 17, 0), (34, 31, 0))
    # A blow on stone: it is the pile that gives, each piece after the one below.
    flinch = [warden(pose({}, lean=-5, belly=(1, 0, 2), chest=(-1, 0, -4), head=(-2, -1, -8), crown=(-3, -1, -14)), disc(32.4, 34.8, 7.0, deg=8), "dim", (25.4, 35), 2, 1),
              warden(pose({}, lean=-2, belly=(-1, 0, -1), chest=(1, 0, 2), head=(0, 0, 3), crown=(-1, 0, -6)), disc(32.0, 34.8, 7.0, deg=-3), "on", (25, 35), 1.4),
              warden(pose({}, head=(0, 1, -1), crown=(2, 0, 8)), disc(y=35), "on", (24.8, 35.4), 0.4)]
    grit(flinch[0], (12, 32, 0), (16, 20, 0))
    return {"idle": [idle(i) for i in range(6)], "idle_look": idle_look, "walk": [walk(i) for i in range(8)], "brace": brace, "turn": turn, "notice": notice, "windup": wind, "shove": shove,
            "recover": rec, "recover_hit": rec_hit, "flinch": flinch, "death": deaths()}


def half(s, at, deg, side, rx=7.6, ry=9.6, clip=None):
    """One half of the broken ward; `side` +1 keeps what lies right of the crack at deg 0."""
    p = lambda *q: K.xform(q, at, deg)
    cut = s.poly(p((0.5, -20), (-1.2, -6), (1.8, -2), (-1.2, 2.6), (0.6, 20), (20 * side, 20), (20 * side, -20)))
    ward(s, at, rx, ry, deg, heat=0, start=20, clip=cut if clip is None else cut & clip, thick=1.4)


def heap(place, shard, lie):
    """Loose stones: place = {stone: (centre x, centre y, degrees)}, drawn in that order. shard, lie:
    the two halves of the ward, leaning in front and lying flat."""
    s = SPR()
    ground = s.rect(-7, -7, 54, 46)
    for name, (x, y, deg) in place.items():
        p = Pose(stoop=0, **{name: (x - CENTRE[name][0], y - CENTRE[name][1], deg)})
        m = p.stone(s, name, COLD if name == "far_foot" else SAND)
        if name == "chest":
            band(s, p, m)
        elif name == "brow":
            lichen(s, m, s.poly(p.at(name, ((16, 18), (16, 10), (22.6, 10), (22.6, 13), (21, 14.4), (21, 18)))))
        elif name == "crown":
            lichen(s, m, s.poly(p.at(name, ((20, 4), (33, 4), (32, 8.6), (27, 9.4), (24, 12), (20, 12)))))
    half(s, *lie, clip=ground)
    half(s, *shard, clip=ground)
    return s


def deaths():
    """The cairn comes down stone by stone and the ward breaks on the floor. The top stone is the last: it lands on the
    others, rocks, and stays. So there is a cairn again, a smaller one."""
    out = [warden(Pose(lean=-6, dy=1, hip=(1, 0, 0), belly=(4, 0, 8), chest=(-3, 0, -10), head=(-1, -3, -20), crown=(-2, -2, -20), arm=(-1, 1, 0), fore=(1, 2, 20)),
                  dict(at=(34, 35.4), rx=7.0, ry=9.8, deg=16, heat=0), "out", None, 0, 3),
           warden(Pose(lean=-4, dy=1, hip=(1, 1, 2), belly=(5, 1, 14), chest=(-4, 2, -16), head=(1, 0, 8), crown=(-4, -7, -50), arm=(-3, 4, -20), fore=(2, 5, 40)),
                  dict(at=(36, 36.4), rx=7.2, ry=9.4, deg=30, heat=0), "out", None, 1, 2)]
    s = SPR()             # the stack slides apart, the ward cracks on its rim
    p = Pose(near_foot=(-2, 0, 0), far_foot=(2, 0, 0), hip=(1, 1, 4), belly=(3, 3, 14), chest=(-2, 6, -20), head=(3, 2, 26), crown=(-3, -14, 40), arm=(-3, 8, -40))
    for name in ("far_foot", "near_foot", "hip", "belly"):
        p.stone(s, name, COLD if name == "far_foot" else SAND)
    band(s, p, p.stone(s, "chest"))
    head(s, p, "out")
    p.stone(s, "arm")
    half(s, (35, 37), 20, -1)
    half(s, (39, 36.6), 38, 1)
    out.append(grit(s, (4, 45, 2.0)))
    out.append(grit(heap({"far_foot": (32, 43, 0), "hip": (22, 43, 3), "belly": (28, 38, 20), "jaw": (36, 36, 60), "near_foot": (11, 43.4, -4), "chest": (16, 34, -28), "brow": (29, 29, 30),
                          "crown": (29, 6, 120)}, ((38, 43), 70, -1), ((11, 43), 100, 1, 7, 8)), (1, 45, 2.6), (47, 45, 2.0)))
    places = (((27, 12, 170), 0, 1.0), ((26.4, 24.0, 176), 1, 0.4), ((26.6, 27.6, 168), 1, 0.0), ((26.2, 26.6, 186), 1, 0.0), ((26.4, 27.6, 176), 1, 0.0), ((26.4, 27.6, 180), 1, 0.0))
    for k, (top, low, d) in enumerate(places):
        f = heap({"far_foot": (32, 43, 0), "jaw": (25, 33 + low, -24), "belly": (26, 41, 10), "chest": (16, 37 + low, -10), "near_foot": (29, 42.6, 6), "brow": (29.4, 32 + low, 6), "crown": top},
                 ((36, 46 + low), 84, -1, 6.6, 7), ((8, 46 + low), 100, 1, 6.4, 6))
        if k == 0:
            grit(f, (-1, 45.2, 2.2), (48, 45.4, 1.8))
        elif k == 1:
            grit(f, (20, 27, 0), (35, 27, 0), (47, 45.6, 1.2))
        elif k == 2:
            grit(f, (17, 30, 0), (37, 31, 0))
        out.append(f)
    return out


def gust():
    """A rolling wheel of wind as tall as the shove hurts (22x26 on the floor): three spiral arms that
    turn a third of the way round in four frames, a bright leading edge and dust at the foot."""
    out = []
    for f in range(4):
        s = K.Spr(32)
        cx, cy = 16, 17.6
        s.put(s.ell(cx, cy, 11.6, 13.2), WISP[3][:3] + (70,))
        for arm in range(3):
            a0 = arm * 120 + f * 30
            outer, inner = [], []
            for i in range(17):
                t = i / 16
                r, w = 1 - 0.78 * t, 0.24 * (1 - (2 * t - 0.8) ** 2 * 0.6)
                for side, rr in ((outer, r), (inner, r - w)):
                    x, y = K.polar(0, 0, max(rr, 0.02), a0 - 230 * t)
                    side.append((cx + x * 11.8, cy + y * 13.4))
            m = s.poly(outer + inner[::-1])
            s.put(m, WISP[3][:3] + (210,))
            s.put(m & s.poly(outer + [(cx + (x - cx) * 0.86, cy + (y - cy) * 0.86) for x, y in outer][::-1]), WISP[4])
            s.put(m & s.poly(outer[:9] + [(cx + (x - cx) * 0.92, cy + (y - cy) * 0.92) for x, y in outer[:9]][::-1]), C)
        for x, r in ((23 - f, 3.4), (14 - f, 2.6), (7 - f, 1.8)):         # dust torn off the floor
            d = (s.ell(x, 31, r + 1, 1.6) | s.ell(x - r * 0.5, 30.4, r * 0.6, 1.8 + (f % 2) * 0.4)) & s.rect(1, 0, 30,
                                                                                                             31)
            s.put(d, SAND[3])
            s.put(d & ~R.shift(d, 0, 1), SAND[4])
        out.append(s)
    return {"roll": out}


ENEMIES = {"cairnwarden": frames}
ENEMY_FX = {"cairnwarden_gust": gust}
