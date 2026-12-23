"""Wisplamps, spindles and censers (own colours): weapon variants 57-80, in threes, plain to Starhung,
then Mossbound and Geode.

Small things with a light in them, so most of each is hand-placed: a lamp's cage and a censer's pot are
grids (`Stamp`) that keep the same pixels in every frame, the cage always upright, the pot turned by
quarter turns with its chain. Spindles turn with the aim and are painted from data like the other
weapons (`doll_weapons.paint`, points a = along the aim, b = across).

- **Wisplamp** (`lamp`): held out ahead of the hand by a short handle along the pose's direction.
- **Spindle** (`spindle`): the hand is on the shaft behind the whorl, the wound thread is a bright cone
  ahead of it; a loose end floats off the tip and glows.
- **Censer** (`censer`): hangs on its chain from the near hand and is swung in the slash rows. In the
  aim rows it hangs from the far hand and swings along the aim when it is let go.

In the aim rows the light follows the cast (`light`): brighter at the full frame, flaring at the loose
one, low right after. Where the lights are, pixels glow (stay lit in the dark).
"""
from __future__ import annotations

import math

import numpy as np

import artkit as K
import raster as R
from redraw import doll_kit as D
from redraw.doll_kit import CRIMSON, GOLD, LEATHER, MOSS, NAVY, STEEL, STONE, TEAL
from redraw.doll_ranged import CORAL, GLASS, IVORY, LAMP, LEAD, MOON, PEARL, ROSE, SLATE, STARLIGHT, THREAD, Aimed, star, thread
from redraw.doll_weapons import BARK, EMBER, SHARD, SOOT, cut, ember, leaf, paint, part, shard, trace

HONEY = D.own(K.ramp("2c2420", "7c5a24", "c8942c", "f4c848", "ffec8c", "fffbe0"))      # Mossbound light: a ripe seed pod
COPPER = D.own(K.ramp("2a1428", "5c2a30", "96452f", "c0683c", "e0935a", "fad09a"))
SMOKE = D.own(K.ramp("241d38", "4c4660", "746c84", "9c94a4", "c4bcc2", "e6e0dc"))
REST, FULL, LOOSE, SPENT = range(4)


def light(sk):
    """What the light does in this frame."""
    p = sk.pose
    if p.draw is None:
        return {None: REST, 0: FULL, 1: LOOSE}.get(p.throw, REST)
    if p.draw > 0:
        return FULL if p.draw > 0.9 else REST
    return LOOSE if sk.hand_f[1] - sk.sh_f[1] < 4 else SPENT


# --- hand-placed pieces ----------------------------------------------------------------------
class Stamp:
    """Rows of characters around a middle pixel. 1-6, a-f, A-F, g-l are the tones 1-6 of up to four
    ramps, u-z those of the light, which glows; '.' is empty. The outline comes on top."""

    def __init__(self, rows, light, *ramps, mid=None):
        self.rows = rows.strip("\n").split("\n")
        assert len({len(r) for r in self.rows}) == 1, self.rows
        self.w, self.h = len(self.rows[0]), len(self.rows)
        self.mid = mid or (self.w // 2, self.h // 2)
        self.key = {chr(ord(c) + t): (r, t + 1, False) for c, r in zip("1aAg", ramps) for t in range(6)}
        self.key.update({chr(ord("u") + t): (light, t + 1, True) for t in range(6)})
        self.edge = ramps[0][1]

    def cells(self, turn=0):
        """{(x, y): character} from the middle, turned by quarter turns (clockwise)."""
        out = {(x - self.mid[0], y - self.mid[1]): ch for y, r in enumerate(self.rows) for x, ch in enumerate(r) if ch != "."}
        for _ in range(turn % 4):
            out = {(-y, x): ch for (x, y), ch in out.items()}
        return out

    def draw(self, cv, x, y, state=REST, turn=0):
        x, y = math.floor(x), math.floor(y)
        cells = {(x + i, y + j): ch for (i, j), ch in self.cells(turn).items() if 0 <= x + i < D.W and 0 <= y + j < D.H}
        m = D.none()
        for i, j in cells:
            m[j, i] = True
        ring = R.dilate(m) & ~m
        cv.put(ring, self.edge, 6, ch=D.PRIMARY, glow=False)
        cv.ink |= ring
        for (i, j), ch in cells.items():
            ramp, tone, glow = self.key[ch]
            if glow:
                tone = max((3, 4, 5, 2)[state], tone + (-1, 0, 0, -2)[state])
            one = D.none()
            one[j, i] = True
            cv.put(one, ramp[tone], 6, ch=D.TRIM if glow else D.PRIMARY, glow=glow)
        cv.thread &= ~(m | ring)


def sparks(cv, x, y, ramp, dots):
    """Loose glowing pixels: (dx, dy, tone) from the pixel of (x, y). Never over the weapon itself."""
    x, y = math.floor(x), math.floor(y)
    for dx, dy, tone in dots:
        if 2 <= x + dx <= 45 and 2 <= y + dy <= 45 and not cv.drawn[y + dy, x + dx]:
            m = D.none()
            m[y + dy, x + dx] = True
            cv.put(m, ramp[tone], 6, ch=D.TRIM, glow=True)


def beat(sk, n):
    """A number 0..n-1 that changes from frame to frame."""
    return int(sk.hand_f[0] * 2 + sk.hand_f[1] * 3 + sk.hip[1]) % n


# --- the wisplamp ----------------------------------------------------------------------------
def lamp(cage, glow, handle=(LEATHER, (5, 4, 3)), out=6.0):
    """cage: a `Stamp`; glow: the ramp of its light; out: from the hand to the cage's middle."""
    up, down = cage.mid[1], cage.h - 1 - cage.mid[1]
    half = max(cage.mid[0], cage.w - 1 - cage.mid[0])

    def draw(sk, cv):
        p = sk.pose
        state = light(sk) if p.draw is not None else REST
        if p.tool == "sheathed":                            # hung on the back of the belt
            x, y = sk.sh_b[0] - 7.5, min(44.5 - down, sk.sh_b[1] + 7.0)
            thread(cv, [(sk.sh_b[0] - 1.0, sk.sh_b[1] + 1.0), (x, y - up)], handle[0], handle[1][0])
            cage.draw(cv, x, y, state)
            return
        h = sk.hand_b if p.draw is not None else sk.hand_f
        if p.draw is not None:
            cv.fingers.append((h, 1))
        g = Aimed(h, D.direction(sk.weapon_dir))
        x, y = g.at(out)
        x = min(45.5 - half, max(2.5 + half, x))
        y = min(45.5 - down, max(2.5 + up, y))
        paint(cv, g, [part(handle[0], handle[1], (-3.4, -1.05), (-3.4, 0.75), (out, 0.75), (out, -1.05))])
        cage.draw(cv, x, y, state)
        if state in (FULL, LOOSE):
            r, u, d = half + 2, up + 2, down + 1
            ring = [(0, -u - 1, 5), (r, -2, 4), (-r, -3, 4), (r - 1, d, 3)]
            if state == LOOSE:
                ring = [(0, -u - 1, 6), (0, -u - 2, 4), (r, -u + 1, 5), (-r, -u + 1, 5), (r, d - 1, 5), (-r, d - 1, 5), (0, d + 2, 4)]
            sparks(cv, x, y, glow, ring)
    return draw


# --- the spindle -----------------------------------------------------------------------------
def spindle(layers, yarn, tip=8.6):
    """layers: along the shaft, the tip at a = `tip`; yarn: (ramp, tone) of the loose glowing end."""
    pts = [q for l in layers if l[0] == "part" for q in l[3]]
    ramp, tone = yarn

    def draw(sk, cv):
        p = sk.pose
        state = light(sk) if p.draw is not None else REST
        if p.tool == "sheathed":
            g = Aimed((sk.sh_b[0] - 7.5, sk.sh_b[1] + 7.0), D.direction(180))      # upright behind the shoulder
            paint(cv, g, layers)
            return
        h = sk.hand_b if p.draw is not None else sk.hand_f
        d = D.direction(sk.weapon_dir)
        g = Aimed(h, d).fit(pts, d)
        if p.draw is not None:
            cv.fingers.append((h, 1))
        paint(cv, g, layers)
        x, y = g.at(tip)
        # the loose end: hanging and trailing at rest, drawn up as the light gathers, flung out when it goes
        back = -1 if d[0] >= 0 else 1
        path = {REST: ((0, 0), (1, 2), (1, 4), (0, 6)), FULL: ((0, 0), (1, -3), (-1, -5), (-3, -6)),
                LOOSE: ((0, 0), (1, 3), (-1, 5), (-4, 6)), SPENT: ((0, 0), (0, 3), (-1, 5))}[state]
        if p.draw is None and beat(sk, 2):
            path = ((0, 0), (1, 2), (0, 4), (-1, 6))
        if state == FULL and abs(d[0]) < 0.2:               # straight up or down: off to the front
            path = ((0, 0), (3, 1), (5, 0), (6, -2))
        if d[1] > 0.6 and y > 37:                           # no room below: it lifts off the ground ahead
            path = ((0, 0), (3, -1), (5, -3), (5 - (state == LOOSE), -6))
        line = [(min(45.5, max(2.5, x - back * i)), min(45.0, max(2.5, y + j))) for i, j in path]
        m = thread(cv, line, ramp, min(6, tone + (state in (FULL, LOOSE))), glow=True)
        end = D.none()
        end[int(line[-1][1]), int(line[-1][0])] = True
        cv.put(end & (m | cv.drawn), ramp[6], 6, ch=D.TRIM, glow=True)
        if state in (FULL, LOOSE):
            sparks(cv, x, y, ramp, ((2, -2, 5), (2, 2, 4), (-3, -5, 4)) if state == FULL else
                   ((2, -2, 6), (1, -4, 4), (-2, -5, 5), (3, 2, 5), (-4, 5, 4)))
    return draw


def cop(ramp, half=2.4, a0=3.4, a1=8.2):
    """The wound thread: a cone from the whorl to the tip, two turns of it darker."""
    return [part(ramp, (6, 5, 4), (a0, -half), (a0, half), (a0 + 1.4, half), (a1, 0.6), (a1, -0.6), (a0 + 1.4, -half), glow=True),
            trace(ramp, 3, (a0 + 1.6, -half), (a0 + 1.6, half))]


def shaft(ramp, a0=-6.0, a1=4.0, tones=(5, 4, 4)):
    return part(ramp, tones, (a0, -0.75), (a0, 0.75), (a1, 0.6), (a1, -0.6))


def disc(ramp, a, half, tones=(5, 4, 3), thick=1.0):
    """A whorl seen from its edge."""
    return part(ramp, tones, (a - thick, -half + 0.5), (a - thick, half - 0.5), (a, half), (a + thick, half - 0.5), (a + thick, -half + 0.5),
                (a, -half))


def d_front(sk):
    return D.direction(sk.weapon_dir)[0] >= 0


# --- the censer ------------------------------------------------------------------------------
def censer(pot, glow, chain=(STEEL, 6, 3), length=6.0):
    """pot: a `Stamp`, its middle column under the chain; chain: ramp and the tones of its links."""
    up, down = pot.mid[1], pot.h - 1 - pot.mid[1]
    half = max(pot.mid[0], pot.w - 1 - pot.mid[0])
    deep = max(half, up, down)

    def links(cv, p, q):
        m = thread(cv, [p, q], chain[0], chain[1])
        Y, X = np.nonzero(m)
        for x, y in zip(X, Y):
            if (x + y if abs(p[0] - q[0]) < 1.5 or abs(p[1] - q[1]) < 1.5 else x) % 2:
                cv.rgba[y, x] = chain[0][chain[2]]

    def smoke(cv, sk, x, y, back=0):
        k = beat(sk, 3)
        sparks(cv, x, y, SMOKE, [(2 - back, -up - 1, 4), (3 - back * 2, -up - 2, 4), ((2, 3, 4)[k] - back * 2, -up - 4, 3),
                                 ((3, 2, 3)[k] - back * 3, -up - 5, 3)])

    def draw(sk, cv):
        p = sk.pose
        state = light(sk)
        if p.tool == "sheathed":
            x, y = sk.sh_b[0] - 7.5, min(44.5 - down, sk.sh_b[1] + 9.0)
            links(cv, (sk.sh_b[0] - 3.0, sk.sh_b[1]), (x, y - up))
            pot.draw(cv, x, y, REST)
            return
        h = sk.hand_f
        if p.draw is not None:
            h = sk.hand_b
            cv.fingers.append((h, 1))
        h = (math.floor(h[0]) + 0.5, math.floor(h[1]) + 0.5)
        if p.throw is None and not (p.draw is not None and state == LOOSE):      # hanging, or trailing behind a run
            sway = min(1.0, max(0.0, p.cape - 0.2) + 0.35 * max(0.0, p.cape_lift))
            back = sway * 5.0
            x, y = h[0] - round(back), h[1] + math.sqrt(max(1.0, (length + up) ** 2 - back * back))
            y = min(45.5 - down, y)
            if y - up < h[1] + 1:                           # the hand is near the ground: it stands beside it
                x = h[0] + (half + 3 if h[0] < 36 else -half - 3)
            x = min(45.5 - half, max(2.5 + half, x))
            links(cv, h, (x, y - up))
            pot.draw(cv, x, y, state)
            smoke(cv, sk, x, y, 1 if back > 1 else 0)
            return
        # swung: the chain taut, the pot's foot outwards; ahead of the arm where the cell has more room
        best = None
        for off in (0, 15, 30, 45):
            d = D.direction(sk.weapon_dir + (off if d_front(sk) else -off))
            n = length + up
            r = deep + 0.6
            while n > up + 2 and not (2 + r <= h[0] + d[0] * n <= 46 - r and 2 + r <= h[1] + d[1] * n <= 46 - r):
                n -= 0.5
            if best is None or n - off * 0.035 > best[0]:
                best = (n - off * 0.035, n, d)
        _, n, d = best
        turn = (0 if d[1] > 0.75 else 2 if d[1] < -0.75 else 3 if d[0] > 0 else 1)
        x, y = h[0] + d[0] * n, h[1] + d[1] * n
        x, y = min(45.5 - half, max(2.5 + half, x)), min(45.5 - down, max(2.5 + half, y))
        top = {0: (0, -up), 1: (up, 0), 2: (0, up), 3: (-up, 0)}[turn]
        links(cv, h, (x + top[0], y + top[1]))
        pot.draw(cv, x, y, state, turn)
        e = (d[1], -d[0]) if d[1] >= 0 or p.throw == 0 else (-d[1], d[0])       # sparks fly off where it came from
        r = deep + 2
        fly = {FULL: ((0.4, 1.0, 4), (-0.5, 1.2, 3)), LOOSE: ((0.6, 1.0, 5), (0.1, 1.3, 4), (-0.5, 1.1, 5), (-0.8, 1.6, 3), (1.0, 0.6, 4))}
        sparks(cv, x, y, glow, [(round(r * (d[0] * a + e[0] * b)), round(r * (d[1] * a + e[1] * b)), t)
                                for a, b, t in fly.get(state, ((0.2, 1.1, 3),))])
    return draw


# --- tier I: reed, brass and flax ------------------------------------------------------------
PLAIN = [
    ("Fenlight Lamp", lamp(Stamp("""
...5...
..345..
.33455.
bxybxyd
byzbyzd
byzbzyd
bxybyxd
.33445.
..334..""", TEAL, GOLD, LEATHER), TEAL)),
    ("Carder's Spindle", spindle([shaft(LEATHER), *cop(CRIMSON), disc(IVORY, 2.8, 3.6)], (CRIMSON, 5))),
    ("Chandler's Censer", censer(Stamp("""
...5...
..345..
.34455.
2333444
3x4y4x5
34x5x45
.33445.
..2.3..""", EMBER, COPPER, mid=(3, 4)), EMBER)),
]

# --- tier II, Tempered: blued steel and brass ------------------------------------------------
TEMPERED = [
    ("Tempered Wisplamp", lamp(Stamp("""
....E....
...cde...
..bccde..
bbbcccdde
..4xyx5..
..4yzy5..
..4xyx5..
..CDDDE..
...344...""", EMBER, STEEL, NAVY, GOLD), EMBER, (STEEL, (6, 4, 3)))),
    ("Tempered Spindle", spindle([shaft(STEEL, tones=(6, 5, 4)), *cop(TEAL), disc(NAVY, 2.8, 4.4),
                                  cut(GOLD, 5, (0, -6), (0, -3), (5, -3), (5, -6)), cut(GOLD, 5, (0, 6), (0, 3), (5, 3), (5, 6))],
                                 (TEAL, 5))),
    ("Tempered Censer", censer(Stamp("""
...E...
..bcd..
.bccde.
BCDDDEE
4x4x5x5
.4x4x5.
..345..
...D...""", EMBER, STEEL, NAVY, GOLD, mid=(3, 4)), EMBER)),
]

# --- tier III, Cinderforged: sooty slabs, still hot inside -----------------------------------
CINDER = [
    ("Cinderforged Wisplamp", lamp(Stamp("""
4.....5
44...55
3444455
3xyzyx5
333y445
3xyzyx5
3444455
33...45""", EMBER, SOOT), EMBER, (SOOT, (5, 4, 3)))),
    ("Cinderforged Spindle", spindle([shaft(SOOT), *cop(EMBER, 2.0),            # a slab bent round the thread
                                      part(SOOT, (5, 4, 3), (1.4, -4.4), (1.4, 4.4), (5.4, 4.4), (5.4, 3.0), (3.6, 3.0), (3.6, -3.0),
                                           (5.4, -3.0), (5.4, -4.4))], (EMBER, 5))),
    ("Cinderforged Censer", censer(Stamp("""
...4...
...4...
3444455
.4xy45.
34y4445
3xy4yx5
344xy45
.34445.
3.....4""", EMBER, SOOT, mid=(3, 4)), EMBER, (SOOT, 6, 4))),
]

# --- tier IV, Galeborn: blown glass, gold and rose ribbons -----------------------------------
GALE = [
    ("Galeborn Wisplamp", lamp(Stamp("""
6...e...6
56.cde.65
455wyw556
.45yzy56.
..5yzy6..
...wyw...
...cde...
....C....
...B.....""", GLASS, GLASS, GOLD, ROSE), GLASS, (GOLD, (5, 4, 3)))),
    ("Galeborn Spindle", spindle([shaft(GOLD), *cop(ROSE),                      # a pair of wings, swept back
                                  part(GLASS, (6, 5, 4), (3.8, -1.0), (3.8, 1.0), (2.6, 3.6), (-0.4, 5.6), (0.4, 3.2), (1.6, 1.0), (1.6, -1.0),
                                       (0.4, -3.2), (-0.4, -5.6), (2.6, -3.6))], (ROSE, 5))),
    ("Galeborn Censer", censer(Stamp("""
...d...
..cde..
...5...
..456..
.45x56.
45x5x56
4x5x5x6
.ccdde.
..B.C..
.B...C.""", ROSE, GLASS, GOLD, ROSE, mid=(3, 5)), ROSE, (GOLD, 5, 3))),
]

# --- tier V, Tidewrought: pearl steel, coral and the drowned light ---------------------------
TIDE = [
    ("Tidewrought Wisplamp", lamp(Stamp("""
...45...
..4..5..
...45...
.4wxxw5.
4wxyyxw5
4xyzzyx5
4wxyyxw5
.c4ww4e.
c.c44d.e""", LAMP, PEARL, CORAL), LAMP, (CORAL, (5, 4, 3)))),
    ("Tidewrought Spindle", spindle([shaft(PEARL, tones=(6, 5, 4)), *cop(LAMP),  # a scallop
                                     part(CORAL, (5, 4, 3), (1.4, -1.6), (1.4, 1.6), (2.6, 4.4), (4.6, 4.4), (3.8, 2.4), (3.8, -2.4),
                                          (4.6, -4.4), (2.6, -4.4)), trace(PEARL, 5, (2.6, -2.4), (2.6, -2.4)),
                                     trace(PEARL, 5, (2.6, 2.4), (2.6, 2.4))], (LAMP, 5))),
    ("Tidewrought Censer", censer(Stamp("""
...d...
..455..
.45455.
4545456
4x4x5x6
cddddee
.4x5x5.
..c.d..""", LAMP, PEARL, CORAL, mid=(3, 4)), LAMP, (PEARL, 5, 3))),
]

# --- tier VI, Starhung: a moon round a star, a bob on red thread ------------------------------
STARHUNG = [
    ("Starhung Wisplamp", lamp(Stamp("""
...455...
.4455.55.
.45......
45...z...
45..yzy..
45.zzzzz.
45..yzy..
.45..z..5
.4455.55.
...455...""", STARLIGHT, MOON, mid=(4, 5)), STARLIGHT, (THREAD, (5, 4, 3)))),
    ("Starhung Spindle", spindle([shaft(SLATE, tones=(6, 5, 4)), *cop(THREAD, 2.0),      # a new moon behind red thread, a star on its tip
                                  part(MOON, (6, 5, 4), (1.2, -1.6), (1.2, 1.6), (2.6, 3.8), (6.0, 5.2), (4.4, 3.4), (3.6, 1.4), (3.6, -1.4),
                                       (4.4, -3.4), (6.0, -5.2), (2.6, -3.8)), star(8.6, 0, 1.8, 0.7)], (STARLIGHT, 5), 9.6)),
    ("Starhung Censer", censer(Stamp("""
...d...
..455..
4455566
34y5y56
.4xzx5.
.34y55.
..345..
..345..
...4...""", STARLIGHT, LEAD, THREAD, mid=(3, 4)), STARLIGHT, (THREAD, 5, 4))),
]

# --- Mossbound: grown, not forged ------------------------------------------------------------
MOSSY = [
    ("Mossbound Wisplamp", lamp(Stamp("""
....4....
.dd4..ee.
..cd4de..
.bcdydee.
.bcyzyde.
.bdyzyde.
.bcyzyde.
..bcyde..
...cd....
....d....""", HONEY, BARK, MOSS, mid=(4, 5)), HONEY, (BARK, (5, 4, 3)))),
    ("Mossbound Spindle", spindle([shaft(BARK), leaf((2.8, 0.8), (0.4, 5.6), 1.5), leaf((2.8, -0.8), (0.4, -5.6), 1.5), *cop(HONEY),
                                   part(BARK, (5, 4, 3), (1.6, -2.0), (1.6, 2.0), (3.6, 2.0), (3.6, -2.0))], (HONEY, 5))),
    ("Mossbound Censer", censer(Stamp("""
...4..de
..345de.
.344455.
3454545
cccdddee
.bxcxd..
.bcyde..
..bcd...
...c....""".replace("3454545\n", "3454545.\n"), HONEY, BARK, MOSS, mid=(3, 4)), HONEY, (BARK, 6, 5))),
]

# --- Geode: crystal shards break out of violet stone -----------------------------------------
GEO = [
    ("Geode Wisplamp", lamp(Stamp("""
...z.....
.x.yz..z.
.xyyz.yz.
..xyzyz..
34xyyz456
344xy4455
.3444455.
..33445..""", SHARD, STONE, mid=(4, 4)), SHARD, (STONE, (5, 4, 3)))),
    ("Geode Spindle", spindle([shaft(STONE), shard((2.4, 0.6), (4.6, 5.8), 1.4), shard((2.4, -0.6), (4.6, -5.8), 1.4), *cop(SHARD, 1.9),
                               part(STONE, (5, 4, 3), (1.2, -2.2), (1.2, 2.2), (3.6, 1.8), (3.6, -1.8))], (SHARD, 5))),
    ("Geode Censer", censer(Stamp("""
...4...
..345..
.34455.
34xy455
4xyzy45
3xyzyx5
.4xyx5.
.z445y.
zy...yx""", SHARD, STONE, mid=(3, 4)), SHARD, (STONE, 6, 4))),
]

WEAPON = PLAIN + TEMPERED + CINDER + GALE + TIDE + STARHUNG + MOSSY + GEO
CLASSES = ("wisplamp", "spindle", "censer")
FIRST = 57                  # number of the first one in the weapon layer
