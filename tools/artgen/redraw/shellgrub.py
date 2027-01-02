"""Shellgrub (48x40): a soft lilac grub under a mossy dome of ruin stone, with amber eyes on stalks.

Calm on purpose: it is the first enemy of the game. One big shape (the shell: three slabs under one
moss cap), one medium one (the grub) and one accent (the eyes; the amber growth is only an echo).

The shell and the head are hand-placed pixels. They tilt by shifting whole columns, so their tone
clusters stay clean. The body is a tube drawn column by column between a gripping tail and a
gripping head foot; the inchworm walk lifts its middle, and only there it shows its segments.

How it moves: it is a soft thing under a heavy one. The body goes first, the stone comes late and knocks
against the head when it arrives; the eyes come last of all. What frightens it makes it smaller.

Poses are written in the pixels of a 32x32 cell with its feet on row 30; the sheet's cell has 8 px more
behind, before and above it, for the coil and the lunge.
"""
from __future__ import annotations

import math

import numpy as np

import artkit as K
import raster as R
from redraw.afterlit_kit import canvas

SPR = canvas(48, 40, 8, 8)
OX, OY = SPR.at
FLOOR = 29              # last row of the body; the outline lies on row 30, the anchor on 31
F, S, M = K.FLESH, K.STONE, K.MOSS
E = K.EMBER[:5] + [K.hx("fff09e")]     # lightest tone kept yellow enough for the emissive overlay

KEY = {"1": S[1], "2": S[2], "3": S[3], "4": S[4], "g": M[2], "G": M[3], "L": M[4]}
SHELL = ("......GGLLLL......",
         "....GGGGLLLLLL....",
         "...gGGGGGLLLLGG...",
         "..ggGGGGGGGGGGG...",
         ".gggGGGGGGGGGGG33.",
         ".ggggGGg33GGGGg44.",
         "2ggg2ggg333gGg1444",
         "22gg21333333g31344",
         "222221333333313334",
         "222221333333313333",
         "122221133333213332",
         ".11111122222212221")
CRACK = (9, 9, 10, 9, 8, 8, 9, 10, 10, 9, 8, 9)       # column of the break, per shell row
GROWTH = (".yy..", ".yoa.", ".yoa.", "oyoao", "ooaao")
GROWTH_KEY = {"y": E[4], "o": E[3], "a": E[2]}

HEAD = ("..3444...",
        ".3444444.",
        "334444444",
        "333444444",
        "333344444",
        "333333334",
        "233333333",
        "223333332",
        ".2222222.")
HEAD_KEY = {"2": F[2], "3": F[3], "4": F[4]}
EYE = (".yyw.", "yykww", "oykky", "oykky", ".ooy.")
EYE_FAR = (".y.", "yky", "oko", ".o.")
LID = (".333.", "33333", "kkkkk", "22222", ".222.")
# narrowed at what it is about to hit; the same a blink before it goes, white-hot; wide with surprise
ANGRY = ("332..", "y3322", "oyykk", "oyykk", ".ooy.")
HOT = ("332..", "w3322", "wwwkk", "ywwkk", ".yyw.")
WIDE = (".yyyw.", "yyyyww", "yykkww", "oykkyy", "oyyyyy", ".oooy.")
ANGRY_FAR = ("33.", "yyk", "oyk", ".o.")
HOT_FAR = ("33.", "wwk", "wwk", ".y.")
LID_FAR = ("33.", "333", "kkk", ".2.")
WIDE_FAR = (".yy.", "ykky", "okky", ".oo.")
BACK = (".wyy.", "wwkyy", "ykkyo", "ykkyo", ".yoo.")
EYES = {"open": (EYE, EYE_FAR), "back": (BACK, EYE_FAR), "angry": (ANGRY, ANGRY_FAR), "hot": (HOT, HOT_FAR), "shut": (LID, LID_FAR),
        "wide": (WIDE, WIDE_FAR)}
EYE_KEY = {"o": E[3], "y": E[4], "w": E[5], "a": E[2], "k": K.INK, "3": F[4], "2": F[3]}


def paste(s, art, key, x, y, tilt=0.0, side=0, ring=K.INK):
    """Pixels with an outline ring. tilt = rows the right end sinks below the left one.
    side: -1 / 1 = only the part left / right of the crack, with a dark broken face."""
    w = len(art[0])
    cells = []
    for i in range(w):
        dy = int(math.floor((i / (w - 1) - 0.5) * tilt + 0.5))
        for j, row in enumerate(art):
            c = CRACK[j + len(CRACK) - len(art)] if side else 0
            if row[i] != "." and (i - c + (side > 0)) * side >= 0 + (side > 0):
                cells.append((x + i, y + j + dy, "1" if side and i in ((c, c - 1) if side < 0 else (c,)) else row[i]))
    m = s.px(*[(cx, cy) for cx, cy, _ in cells])
    s.put(R.dilate(m) & ~m, ring)
    for cx, cy, ch in cells:
        if 0 <= cx + OX < s.w and 0 <= cy + OY < s.h:
            s.rgba[cy + OY, cx + OX] = key[ch]
    return m


def shell(s, x, y, tilt=0.0, grow=0, art=SHELL):
    """(x, y) = left end and bottom row of the dome. The growth sits in the moss on its back."""
    gx, gy = x + 3, y - len(art) - 2 + (-1 if tilt > 2 else 1 if tilt < -2 else 0) + grow
    paste(s, GROWTH, GROWTH_KEY, gx, gy)
    return paste(s, art, KEY, x, y - len(art) + 1, tilt)


def body(s, xr, xf, arch, fat=6):
    """The tube between the tail tip `xr` and the front foot `xf`, `fat` high, its middle lifted by `arch`."""
    n = xf - xr
    m = R.empty(s.w, s.h)
    lit, low, crease, notch = m.copy(), m.copy(), m.copy(), m.copy()
    folds = [xr + int(round(t * n)) for t in ((0.27, 0.5, 0.73) if arch >= 2 else (0.27, 0.54))]
    for x in range(xr, xf + 1):
        t = (x - xr) / n
        u = min(1.0, max(0.0, (min(t, 1 - t) - 0.14) / 0.30))
        up = int(math.floor(arch * K.ease(u) + 0.5))
        bot = FLOOR - up + OY
        top = bot - fat + {0: 4, 1: 3, 2: 2, 3: 1, 4: 1}.get(x - xr, 0)
        x += OX
        m[top:bot + 1, x] = True
        lit[top:bot - (3 if arch >= 2 else 4), x] = True
        low[bot - 1:bot + 1, x] = True
        if x - OX in folds:
            crease[top if arch >= 2 else bot - 3:bot, x] = True
            notch[bot, x] = arch < 1
    m &= ~notch
    m[FLOOR + OY, xr + OX] = False
    s.put(R.dilate(m) & ~m, K.INK)
    s.put(m, F[3])
    s.put(m & lit, F[4] if arch >= 2 else F[2])        # flat on the floor its back lies in the shade of the shell
    s.put(m & low, F[2])
    s.put(m & crease, F[1] if arch >= 2 else F[2])


def stalk(s, foot, tip, near, eye):
    pts = s.line(foot, tip)
    if near:
        pts |= R.shift(pts, 1, 0)
    s.put(R.dilate(pts) & ~pts, K.INK)
    s.put(pts, F[3] if near else F[2])
    art = EYES[eye][0 if near else 1]
    paste(s, art, EYE_KEY, tip[0] - (2 if near else 1), tip[1] - len(art) + 1)


def head(s, x, y, near=(0, 0), far=None, eye="open"):
    """(x, y) = left column and bottom row of the head. `near` and `far` move the tips of the stalks;
    far=None: that one is pulled in."""
    if far is not None:
        stalk(s, (x + 2, y - 7), (x + 1 + far[0], y - 14 + far[1]), False, eye)
    skin = np.all(s.rgba[..., :3] == F[3][:3], axis=-1) | np.all(s.rgba[..., :3] == F[2][:3], axis=-1)
    skin |= np.all(s.rgba[..., :3] == F[4][:3], axis=-1)
    m = paste(s, HEAD, HEAD_KEY, x, y - 8)
    s.put(R.dilate(m) & ~m & skin, F[1])                       # a fold, not a line, towards the body
    s.put(s.px((x + 5, y - 2), (x + 6, y - 2), (x + 7, y - 3)), F[1])          # mouth
    stalk(s, (x + 5, y - 8), (x + 6 + near[0], y - 12 + near[1]), True, eye)


def streaks(s, *runs):
    """What the eye keeps of something fast: (x0, x1, y, colour), no outline, tapered by hand."""
    for x0, x1, y, col in runs:
        m = s.rect(x0, y, x1, y)
        s.put(m & ~s.alpha, col)


def grub(xr=2, xf=25, arch=1.0, sh=(2, 23, 0.0), hd=(20, 29), near=(0, 0), far=(0, 0), eye="open", fat=6, grow=0, tucked=False):
    """tucked: the head is under the shell, which hides what it covers."""
    s = SPR()
    body(s, xr, xf, arch, fat)
    if tucked:
        head(s, *hd, near=near, far=far, eye=eye)
        shell(s, *sh, grow=grow)
    else:
        shell(s, *sh, grow=grow)
        head(s, *hd, near=near, far=far, eye=eye)
    return s


def mirrored(s):
    """The other way round, about the feet."""
    o = SPR()
    o.rgba[:, 1:] = s.rgba[:, :0:-1]
    return o


def shut(y=29, x=5, tilt=0.0, grow=0, peek=None):
    """Nothing but a stone: everything soft is under it. peek: how far the near eye looks out in front."""
    s = SPR()
    if peek is not None:
        px, py, eye = peek
        stalk(s, (x + 15, 27), (x + 15 + px, 27 + py), True, eye)
    shell(s, x, y, tilt, grow)
    return s


def flat(s, x0, x1, h):
    """The body gone limp."""
    m = s.blob([(x0, FLOOR + 1), (x0 + 1, FLOOR + 1 - h * 0.7), (x0 + 5, FLOOR + 1 - h), (x1 - 5, FLOOR + 1 - h),
                (x1 - 1, FLOOR + 1 - h * 0.7), (x1, FLOOR + 1)]) & s.rect(1, 0, 30, FLOOR)
    s.put(R.dilate(m) & ~m, K.INK)
    s.put(m, F[3])
    s.put(m & ~R.shift(m, 0, -1), F[2])


def cracked(s, m, x, y, to):
    """The break runs down the dome as far as row `to` of it."""
    for j, c in enumerate(CRACK[:to]):
        s.put(s.px((x + c, y + j), (x + 1 + c, y + j)) & R.erode(m), K.INK)


def halves(left, right, growth, dull=False):
    """(x, y, tilt, rows cut off the top) of each half, (x, y, art) of the growth."""
    s = SPR()
    key = {"y": E[3], "o": E[2], "a": E[1]} if dull else GROWTH_KEY
    for (x, y, tilt, cut), side in ((left, -1), (right, 1)):
        paste(s, SHELL[cut:], KEY, x, y, tilt, side)
    if growth:
        paste(s, growth[2], key, growth[0], growth[1])
    return s


def deaths():
    """It does what it has always done when something was too much: goes in and shuts the door. This time the
    stone breaks open like an egg, nobody is inside, and the growth it carried goes out."""
    LYING = (".yyo.", "yooaa")
    a = grub(4, 22, 3.0, (2, 22, -4.0), (18, 29), (-2, 3), None, "shut")
    b = shut(28, 4, 3.0, 0, (1, -2, "shut"))
    c = SPR()                                           # it slams down
    cracked(c, shell(c, 5, 29, 0.0, -2), 5, 18, 4)
    d = SPR()                                           # and jumps from what goes through it
    cracked(d, shell(d, 5, 27, -2.0, 0), 5, 16, 12)
    e = halves((3, 16, -3, 0), (8, 15, 3, 0), (12, 8, GROWTH))
    f = halves((1, 18, -5, 0), (11, 17, 5, 0), (13, 18, GROWTH))
    g = halves((0, 20, -6, 2), (12, 20, 6, 2), (13, 28, LYING))
    h = halves((0, 21, -5, 3), (12, 21, 5, 3), (13, 28, LYING), True)
    for x in (a, b, c, d, e, f, g, h):
        x.rgba[FLOOR + 1 + OY:] = 0
        row = x.rgba[FLOOR + OY]
        x.rgba[FLOOR + 1 + OY][(row[:, 3] > 0) & (row[:, :3] != K.INK[:3]).any(1)] = K.INK
    return [a, b, c, d, e, f, g, h]


def frames():
    idle = [grub(),
            grub(near=(0, 1)),
            grub(sh=(2, 24, 0), near=(0, 1), far=(0, 1)),
            grub(sh=(2, 24, 0), far=(0, 1), grow=1),
            grub(sh=(2, 24, 0), near=(0, 0)),
            grub(near=(0, -1))]
    # The head foot grips, the tail is hauled in and the back humps up; then the tail grips, the head shoots
    # forward, and the stone, which was on its way up, comes down after it.
    def round_of(eyes=None):
        steps = [(2, 25, 0.0, (2, 24, 0.0), (20, 29), (0, 1), (0, 1), 0),
                 (3, 25, 1.4, (2, 23, 1.4), (20, 29), (1, 1), (1, 1), 0),
                 (5, 25, 3.2, (2, 21, 1.6), (20, 29), (1, 0), (1, 0), 0),
                 (7, 24, 5.0, (3, 19, 0.0), (19, 29), (0, -1), (0, -1), -1),
                 (7, 24, 4.6, (3, 19, -2.4), (20, 28), (-1, -1), (-1, 0), 0),
                 (5, 25, 3.0, (3, 20, -3.0), (22, 28), (-2, 0), (-2, 0), 0),
                 (3, 26, 1.0, (3, 22, -2.0), (22, 29), (-2, 1), (-2, 1), 0),
                 (2, 26, 0.0, (3, 24, 1.2), (21, 29), (0, 2), (0, 1), 1)]
        return [grub(*a[:5], near=n or a[5], far=f or a[6], eye=e, grow=a[7])
                for a, (n, f, e) in zip(steps, eyes or [(None, None, "open")] * 8)]

    walk = round_of()
    # On its way it stretches one eye up and back over its own stone: is somebody following?
    walk_look = round_of([(None, None, "open"), ((0, -1), None, "open"), ((-1, -3), None, "open"), ((-3, -4), None, "back"),
                          ((-4, -5), None, "back"), ((-4, -4), None, "back"), ((-2, -1), None, "shut"), (None, None, "open")])
    # In, and nobody at home; one eye; the other; all clear.
    idle_look = [grub(3, 23, 0.6, (2, 23, 0.0), (18, 29), (0, 1), (0, 1)),
            grub(4, 20, 0.0, (3, 25, 1.4), (13, 29), (2, 4), None, "shut", tucked=True),
            shut(29, 5, 0.0, 1),
            shut(),
            shut(28, 5, -2.0, 0, (4, 0, "open")),
            shut(27, 5, -3.4, 0, (6, -4, "open")),
            shut(27, 5, -3.4, 0, (4, -5, "open")),
            grub(4, 23, 0.0, (4, 25, -2.0), (16, 29), (2, 0), (3, 1)),
            grub(3, 25, 0.6, (3, 23, -1.4), (20, 29), (1, -1), (1, -2)),
            grub(near=(0, 1), far=(0, 1), sh=(2, 24, 0.0))]
    # It goes round under its stone, and the stone is dragged after.
    turn = [mirrored(grub(5, 22, 1.0, (4, 23, 0.0), (16, 29), (-3, 1), (-2, 1))),
            mirrored(grub(6, 21, 0.0, (6, 24, 0.0), (11, 29), (-3, 1), (-3, 2), tucked=True)),
            grub(6, 22, 0.0, (5, 24, 2.0), (14, 29), (0, 0), (2, 0)),
            grub(4, 25, 1.0, (4, 23, -2.0), (21, 29), (1, 1), (1, 1))]
    # Eyes up, a small jump of the stone, then it leans at what it saw.
    notice = [grub(2, 24, 0.0, (2, 25, 0.0), (19, 29), (0, 3), (0, 3)),
              grub(3, 24, 2.0, (2, 20, -2.0), (20, 28), (0, -5), (-1, -3), "wide", grow=-1),
              grub(3, 24, 1.6, (2, 21, 0.0), (20, 28), (0, -4), (0, -3), "wide"),
              grub(2, 25, 1.0, (2, 24, 1.4), (21, 29), (1, 0), (1, 0), grow=1)]
    # A spring: tail and head drawn together, the back up, the stone cocked, the eyes laid flat.
    windup = [grub(4, 24, 2.0, (2, 23, 1.4), (19, 29), (0, 1), (0, 1)),
              grub(6, 23, 4.0, (2, 21, -2.0), (17, 29), (-1, 0), (-2, 2), "angry"),
              grub(7, 22, 6.0, (2, 19, -4.0), (16, 29), (-2, 0), None, "angry", 8),
              grub(8, 22, 8.0, (1, 17, -5.0), (16, 29), (-3, 1), None, "angry", 9),
              grub(8, 22, 8.0, (0, 17, -6.0), (16, 29), (-3, 2), None, "hot", 9)]
    # Head first; the stone is still where it was. Then it arrives.
    lunge = [grub(0, 33, 0.0, (-2, 22, -4.0), (28, 28), (-4, 2), None, "hot", 5),
             grub(1, 34, 0.0, (4, 22, -3.0), (29, 29), (-3, 1), None, "hot", 5),
             grub(4, 32, 0.0, (11, 23, 2.0), (27, 29), (-1, 1), (-2, 3), "angry", 5),
             grub(7, 28, 1.0, (11, 23, 6.0), (23, 29), (3, 4), (4, 5), "shut")]
    streaks(lunge[0], (-6, -4, 16, S[3]), (-7, -4, 20, S[2]), (-5, -2, 24, F[2]), (17, 24, 17, E[3]))
    streaks(lunge[1], (-6, 1, 15, M[2]), (-4, 2, 19, S[2]), (-6, -1, 25, F[2]), (22, 26, 18, E[3]))
    streaks(lunge[2], (-1, 8, 15, M[2]), (2, 9, 20, S[2]), (-2, 2, 27, F[2]))
    # It slides to a stop under a stone that rocks; the eyes swing until there is nothing left to swing.
    settle = [grub(6, 26, 1.0, (8, 22, 4.0), (21, 29), (2, 4), (3, 5), "shut"),
              grub(4, 25, 1.4, (3, 22, -3.0), (20, 29), (-3, 0), (-3, 1)),
              grub(3, 25, 0.6, (2, 23, 1.4), (20, 29), (2, 1), (2, 1), grow=1),
              grub(2, 25, 0.0, (2, 24, 0.0), (20, 29), (-1, 1), (-1, 1))]
    # Struck from the front: the stone is knocked back off its neck, the eyes go in.
    hurt = [grub(5, 21, 2.0, (-2, 21, -6.0), (16, 29), (-3, 5), None, "shut"),
            grub(5, 23, 2.4, (0, 22, -3.0), (18, 29), (0, 4), None, "shut"),
            grub(3, 24, 1.0, (2, 24, 1.4), (19, 29), (0, 2), None, "angry", grow=1)]
    # From behind: the stone comes over its head.
    hurt_back = [grub(6, 28, 2.0, (9, 22, 6.0), (22, 29), (3, 5), None, "shut"),
                 grub(5, 27, 1.4, (6, 23, 4.0), (21, 29), (2, 4), None, "shut"),
                 grub(3, 25, 1.0, (3, 23, -1.4), (20, 29), (-1, 2), None, "angry")]
    return {"idle": idle, "walk": walk, "idle_look": idle_look, "walk_look": walk_look, "turn": turn, "notice": notice, "windup": windup, "lunge": lunge,
            "settle": settle, "hurt": hurt, "hurt_back": hurt_back, "death": deaths()}


ENEMIES = {"shellgrub": frames}
