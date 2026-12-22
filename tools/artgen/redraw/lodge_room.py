"""The room of a lodging: the house around it (shell), its woodwork (trim), wallpapers and floors.

Depth by value: the shell is the darkest and quietest, the walls are calm middle tones, the walking
edge of the floor is the clearest line. Positions of joists, stones and marks are listed by hand at
uneven distances, so nothing falls into step with the 16 px grid.
"""
from __future__ import annotations

import numpy as np

import artkit as kit
from artkit import BONE, CRIMSON, GOLD, INK, MOSS, STEEL, STONE, WOOD, Spr, hx
from redraw.hub_stations import WOOD_HI

R = kit.R
W, H = 768, 368
X0, X1, Y0, Y1 = 32, 735, 48, 303           # the inside, both ends included

TIMBER = kit.ramp("150e20", "20142a", "301d30", "432a36", "5b3b3c", "7b5446")       # the shell's wood
TRIM = kit.ramp("1c1226", "34202f", "4c3038", "684540", "8c634c", "ae835c")         # the woodwork inside
ROCK = kit.ramp("16111f", "1e182c", "28203a", "342b49", "443a59", "5a4f6c")         # masonry in the dark
SOIL = kit.ramp("140e1c", "1a1222", "221728", "2c1d2e", "38262f", "4a343a")
VOID = hx("100b19")


def box(s, x0, y0, x1, y1, col):
    """A flat rectangle, both ends included."""
    s.rgba[max(y0, 0):max(y1 + 1, 0), max(x0, 0):max(x1 + 1, 0)] = col


# --- the shell: masonry ----------------------------------------------------------------------
def stone(s, x0, y0, x1, y1, ramp, t, cut=1):
    """One rough block: flat face, a lit top edge that stops before the corner, a dark foot. `cut` = which
    corner is knocked off (0-3), so two neighbours never look the same."""
    box(s, x0, y0, x1, y1, ramp[t])
    box(s, x0, y1, x1, y1, ramp[t - 1])
    box(s, x0, y0 + 1, x0, y1, ramp[t - 1])
    gap = (3, 5, 2, 6)[cut]
    box(s, x0 + gap, y0, x1 - 1, y0, ramp[t + 1])
    bed = ramp[0]
    corners = ((x0, y0, 1, 1), (x1, y0, -1, 1), (x0, y1, 1, -1), (x1, y1, -1, -1))
    cx, cy, dx, dy = corners[cut]
    s.put(s.px(*((x, y) for x, y, _, _ in corners), (cx + dx, cy), (cx + 2 * dx, cy), (cx, cy + dy)), bed)


# Height of every course of the side walls and how far its first stone reaches from the post outwards.
COURSES = ((13, 14), (10, 8), (15, 17), (11, 10), (12, 15), (9, 6), (14, 12), (12, 18), (10, 9), (15, 14),
           (11, 7), (13, 16), (10, 11), (14, 8), (12, 15), (9, 11), (15, 17), (11, 8), (13, 13), (12, 9), (15, 16))


def side_wall(s, right):
    """Masonry behind a squared timber post: the stones darken towards the outside."""
    d = Spr(32, H)
    box(d, 0, 0, 31, H - 1, ROCK[0])
    y = Y0
    order = COURSES[7:] + COURSES[:7] if right else COURSES
    for k, (h, reach) in enumerate(order):
        y1 = min(y + h - 2, 302)
        if y1 - y > 4:
            stone(d, 20 - reach, y, 19, y1, ROCK, 2 if (k * 5) % 7 < 4 else 3, k * 3 % 4)
            stone(d, -4, y, 18 - reach, y1, ROCK, 1, 1)
        y += h
    # the post, its pegs and one long check in the wood
    box(d, 20, Y0, 31, 303, TIMBER[0])
    box(d, 21, Y0, 30, 303, TIMBER[2])
    box(d, 21, Y0, 22, 303, TIMBER[1])
    box(d, 28, Y0, 29, 303, TIMBER[3])
    box(d, 30, Y0, 30, 303, TIMBER[4])
    for x, y0, y1 in ((25, 84, 121), (26, 122, 137), (24, 196, 214), (25, 214, 251)) if not right else (
            (24, 71, 96), (25, 97, 128), (26, 171, 186), (25, 187, 203), (24, 262, 281)):
        box(d, x, y0, x, y1, TIMBER[1])
    # wall foot: two broad stones that carry post and floor
    box(d, 0, 304, 31, 319, ROCK[0])
    for x0, x1, t in ((-4, 9, 1), (11, 30, 3)):
        stone(d, x0, 305, x1, 318, ROCK, t, 0 if x0 < 0 else 2)
    s.rgba[Y0:320, W - 32 if right else 0:W if right else 32] = d.rgba[Y0:320, ::-1 if right else 1]


STRAP = ["KKKKKKKKKKKK", "KTSSSSSSSTSK", "KSnSSSSSSnSK", "KSSSSSSSSSSK", "KKKKKKKKKKKK"]
IRON_KEY = {"K": hx("120d1c"), "S": hx("2c2c44"), "T": hx("4a4e68"), "n": hx("151224")}


# --- the shell: ceiling ----------------------------------------------------------------------
JOISTS = ((41, 12), (83, 11), (141, 13), (188, 11), (249, 12), (291, 12), (354, 13), (398, 11), (457, 12), (517, 12),
          (560, 11), (622, 13), (667, 12), (715, 11))
PLANKS = (0, 57, 131, 176, 262, 341, 384, 473, 545, 588, 659, 731)      # butt joints of the attic floor
GRAIN = ((44, 40, 31), (69, 42, 44), (131, 39, 26), (188, 42, 19), (283, 40, 37), (342, 42, 28), (433, 39, 40), (455, 42, 35),
         (520, 40, 22), (612, 42, 46), (634, 39, 30), (690, 41, 27))   # x, y, length on the beam's face
KNOT = ["..aaaa..", "aab00baa", ".ab00ba.", "..aaaa.."]
HERBS = ["..c.c.c..", "...cKc...", "...KTK...", "..KbccK..", ".KabccbK.", ".KabbcbK.", ".KaabbbK.", "..KabbK..", "..KaKbK..",
         "...K.K..."]
HERB_KEY = {**IRON_KEY, "a": hx("33293a"), "b": hx("48403c"), "c": hx("635743")}
# Attic lumber: outlines that are just lighter than the dark (x, top, width, kind).
LUMBER = ((58, 9, 24, "trunk"), (87, 12, 15, "trunk"), (216, 6, 15, "crate"), (233, 11, 21, "trunk"), (428, 10, 26, "trunk"),
          (437, 4, 14, "crate"), (546, 8, 17, "crate"), (676, 9, 25, "trunk"))


def attic(s):
    """Dark space under the roof: king posts with braces, a few forgotten trunks. Three close tones."""
    a, b = hx("191223"), hx("20172b")
    box(s, 0, 0, W - 1, 21, VOID)
    for x, side in ((26, 1), (161, -1), (322, 1), (503, 1), (634, -1), (741, -1)):
        for k in range(20):                                     # brace
            box(s, x + side * k + 2, 19 - k, x + side * k + 6, 19 - k, a)
        box(s, x, 0, x + 8, 21, a)
        box(s, x + 7, 0, x + 8, 21, b)
    for x, y, w, kind in LUMBER:
        box(s, x, y, x + w - 1, 21, a)
        box(s, x + 1, y, x + w - 2, y, b)
        if kind == "trunk":
            box(s, x + 1, y + 4, x + w - 2, y + 4, VOID)
            box(s, x + w // 2 - 1, y + 3, x + w // 2 + 1, y + 6, b)
        else:
            box(s, x + 3, y + 3, x + w - 4, y + 3, VOID)
            box(s, x + w - 3, y + 1, x + w - 2, 21, b)


def ceiling(s):
    attic(s)
    # attic floor: long planks, seen from the edge
    box(s, 0, 20, W - 1, 20, TIMBER[3])
    box(s, 0, 21, W - 1, 24, TIMBER[2])
    box(s, 0, 25, W - 1, 25, TIMBER[0])
    for k, x in enumerate(PLANKS):
        box(s, x, 20, x, 24, TIMBER[0])
        if k % 3 == 1:
            box(s, x + 1, 21, PLANKS[k + 1] - 1, 24, TIMBER[1])
    # boarded underside between the joists, in the joists' shadow
    box(s, 0, 26, W - 1, 35, TIMBER[0])
    for x0, x1 in ((54, 80), (96, 122), (156, 170), (201, 236), (264, 288), (305, 351), (369, 395), (411, 440), (471, 514),
                   (531, 557), (573, 603), (637, 664), (681, 712)):
        box(s, x0, 29, x1, 32, TIMBER[1])
    for k, (x, w) in enumerate(JOISTS):                         # joist ends with their year rings
        box(s, x, 26, x + w - 1, 35, TIMBER[2])
        box(s, x, 26, x, 35, TIMBER[1])
        box(s, x + w - 1, 26, x + w - 1, 35, TIMBER[3])
        off = k % 3
        box(s, x + 3 + off, 30, x + 6 + off, 30, TIMBER[1])
        box(s, x + 2 + off, 31, x + 2 + off, 33, TIMBER[1])
        box(s, x + 7 + off, 31, x + 7 + off, 33, TIMBER[1])
    # the great beam: lit arris, broad face, groove and a round moulding above the lower edge
    for y0, y1, t in ((36, 36, 0), (37, 37, 4), (38, 42, 3), (43, 43, 1), (44, 44, 5), (45, 45, 4), (46, 46, 2), (47, 47, 0)):
        box(s, 0, y0, W - 1, y1, TIMBER[t])
    for x, y, n in GRAIN:
        box(s, x, y, x + n, y, TIMBER[2])
    for x in (112, 596):
        s.stamp(KNOT, x, 38, {"a": TIMBER[2], "b": TIMBER[1], "0": TIMBER[0]})
    box(s, 206, 38, 238, 42, TIMBER[4])                         # a new piece let into the face
    box(s, 206, 42, 238, 42, TIMBER[2])
    for x in (205, 239):
        box(s, x, 37, x, 42, TIMBER[1])
    for x in (209, 234):
        box(s, x, 39, x + 1, 40, TIMBER[1])
    for x, y0, y1 in ((407, 37, 39), (408, 40, 40), (409, 41, 42)):     # scarf joint under two iron straps
        box(s, x, y0, x, y1, TIMBER[0])
    for x in (392, 414, 37, 720):
        s.stamp(STRAP, x, 38, IRON_KEY)
    s.stamp(HERBS, 332, 34, HERB_KEY)
    s.stamp(HERBS, 342, 32, HERB_KEY)
    # the ends lie on the side walls
    for x0, x1 in ((0, 19), (W - 20, W - 1)):
        box(s, x0, 22, x1, 47, ROCK[0])
    stone(s, -4, 23, 17, 34, ROCK, 1, 1)
    stone(s, -4, 36, 18, 46, ROCK, 2, 3)
    stone(s, W - 19, 23, W - 1, 33, ROCK, 1, 0)
    stone(s, W - 18, 35, W - 1, 46, ROCK, 2, 0)


# --- the shell: foundation -------------------------------------------------------------------
FOOT = (0, 29, 61, 82, 121, 146, 189, 213, 247, 291, 312, 353, 381, 402, 446, 470, 512, 551, 573, 611, 639, 682, 704, 741, W)
FOOT2 = (0, 17, 52, 98, 129, 165, 201, 236, 269, 302, 337, 361, 393, 424, 459, 496, 531, 560, 596, 624, 660, 693, 721, W)
BURIED = ((37, 353, 21, 9), (131, 358, 13, 6), (214, 352, 26, 8), (341, 357, 17, 7), (426, 353, 12, 6), (537, 355, 24, 9),
          (668, 352, 15, 7), (721, 359, 20, 7))                         # x, top, width, height


def ground(s):
    """Under the floor: a shadow, two courses of rough footing, then packed earth."""
    box(s, 0, 320, W - 1, H - 1, SOIL[0])
    for y0, y1, xs, tones in ((323, 335, FOOT, (2, 2, 3, 2, 1)), (337, 347, FOOT2, (1, 2, 1, 1))):
        for k, (a, b) in enumerate(zip(xs, xs[1:])):
            lift = (0, 1, 0, 2, 1)[k % 5] if y0 > 330 else 0
            stone(s, a, y0, b - 2, y1 - lift, ROCK, tones[k % len(tones)], (k * 3 + k // 4) % 4)
    box(s, 0, 350, W - 1, H - 1, SOIL[1])
    for x0, x1, y in ((0, 92, 349), (128, 236, 349), (281, 318, 349), (366, 497, 349), (541, 640, 349), (690, 767, 349)):
        box(s, x0, y, x1, y, SOIL[1])
    for x, y, w, h in BURIED:
        m = s.poly([(x, y + h * .7), (x + w * .16, y + 1), (x + w * .6, y),
                    (x + w, y + h * .45), (x + w * .8, y + h), (x + w * .2, y + h)])
        s.put(m, ROCK[1])
        s.put(m & ~R.shift(m, 0, 1) & s.rect(x + w // 3, 0, W, H), ROCK[2])


def shell():
    s = Spr(W, H)
    ceiling(s)
    ground(s)
    side_wall(s, False)
    side_wall(s, True)
    s.rgba[Y0:320, X0:X1 + 1] = 0
    return s


# --- trim ------------------------------------------------------------------------------------
CORBEL = [                                  # carries the beam; hangs from the cornice
    "044444444440",
    "033333333340",
    "012222222330",
    ".0122222330.",
    ".0112223330.",
    "..01122330..",
    "..01112230..",
    "...000000...",
    "....0120....",
    ".....00.....",
]
BRACE = [(36, 74), (36, 66), (40, 59), (48, 54), (58, 54), (50, 58), (44, 64), (41, 74)]


def trim():
    s = Spr(W, H)
    wood = dict(zip("01234", TRIM))
    # shadow under the beam: two flat steps, the nearer one darker
    box(s, X0, 54, X1, 57, (*INK[:3], 90))
    box(s, X0, 58, X1, 62, (*INK[:3], 60))
    # beside the corner posts, so the walls meet in a corner
    for x0, x1 in ((36, 38), (729, 731)):
        box(s, x0, 63, x1, 295, (*INK[:3], 60))
    # stud before the way out
    box(s, 681, 54, 682, 295, (*INK[:3], 75))
    for x0, x1, t in ((674, 674, 0), (675, 675, 1), (676, 678, 2), (679, 679, 3), (680, 680, 0)):
        box(s, x0, 54, x1, 295, TRIM[t])
    for y0, y1 in ((131, 158), (212, 226)):
        box(s, 677, y0, 677, y1, TRIM[1])
    # corner posts
    for xs in ((32, 33, 34, 35), (735, 734, 733, 732)):
        for x, t in zip(xs, (1, 2, 3, 0) if xs[0] == 32 else (1, 2, 2, 0)):
            box(s, x, 54, x, 295, TRIM[t])
    # knee braces in the upper corners
    for right in (False, True):
        m = s.poly([(W - 1 - x if right else x, y) for x, y in BRACE])
        s.put(R.dilate(m) & s.rect(36, 54, 731, 80), TRIM[0])
        s.put(m, TRIM[2])
        s.put(m & ~R.shift(m, 0, 1), TRIM[1])
        s.put(m & ~R.shift(m, 0, -1), TRIM[3])
    # cornice
    for y, t in ((48, 1), (49, 3), (50, 4), (51, 2), (52, 1), (53, 0)):
        box(s, X0, y, X1, y, TRIM[t])
    for x in (207, 419, 588):
        s.stamp(CORBEL, x, 50, wood)
    # skirting board with a rounded cap
    for y, t in ((295, 0), (296, 4), (297, 3), (298, 1), (299, 2), (300, 2), (301, 2), (302, 1), (303, 0)):
        box(s, X0, y, X1, y, TRIM[t])
    for x in (103, 251, 372, 540, 655):     # butt joints
        box(s, x, 296, x, 302, TRIM[0])
    for x, n in ((61, 25), (142, 38), (287, 21), (321, 32), (433, 47), (566, 30), (692, 24)):
        box(s, x, 300, x + n, 300, TRIM[1])
    return s


# --- wallpapers ------------------------------------------------------------------------------
def wrap(mask, dx, dy):
    """The mask moved around the edges of its own tile."""
    return np.roll(np.roll(mask, dx, 1), dy, 0)


def plaster():
    """Nearly flat, warm: wide clouds of the trowel that run on diagonally from tile to tile."""
    s = Spr(32)
    lo, mid, hi = hx("553f43"), hx("584144"), hx("5b4446")
    s.put(s.rect(0, 0, 31, 31), mid)
    big = Spr(96)
    for tone, pts in ((lo, [(4, 20), (14, 16), (24, 17), (33, 11), (38, 13), (31, 20), (22, 24), (13, 25), (6, 26)]),
                      (hi, [(-2, 5), (8, 3), (15, 6), (24, 2), (28, 4), (20, 10), (10, 11), (2, 9)]),
                      (hi, [(17, 29), (25, 26), (34, 27), (41, 31), (33, 34), (23, 33)])):
        m = big.blob([(x + 32, y + 32) for x, y in pts])
        folded = np.zeros((32, 32), bool)
        for j in range(3):
            for i in range(3):
                folded |= m[j * 32:j * 32 + 32, i * 32:i * 32 + 32]
        s.put(folded, tone)
    return s


def panelling():
    """Tall oak fields between stiles that run from floor to ceiling; the rails sit at staggered heights."""
    s = Spr(32)
    dark, low, mid, stile, lit = hx("2f1b2a"), hx("422730"), hx("4a2c32"), hx("553235"), hx("63403a")
    for x, rail, grain in ((0, 3, ((7, 11, 22), (10, 17, 30))), (16, 19, ((22, 28, 40), (27, 23, 33)))):
        box(s, x, 0, x + 15, 31, mid)
        for gx, y0, y1 in grain:
            for y in range(y0, y1):
                s.rgba[y % 32, gx] = low
        for k, col in enumerate((stile, stile, stile, low, low)):
            box(s, x + 4, (rail + k) % 32, x + 15, (rail + k) % 32, col)
        for k, col in enumerate((stile, stile, stile, low, dark)):
            box(s, x + k, 0, x + k, 31, col)
        box(s, x + 15, 0, x + 15, 31, lit)
    return s


def stripes():
    """Broad quiet stripes, each edged with a dull brass thread."""
    a, b, c, d = hx("262f50"), hx("2f3b60"), hx("5f5a62"), hx("222846")
    row = [d] + [a] * 7 + [d, c, b, b, b, b, b, c]
    return np.tile(np.array(row, dtype=np.uint8)[None], (32, 2, 1))


def old_stone():
    """Two courses of big hewn blocks; joints and faces are close in value."""
    s = Spr(32)
    joint, low, face, face2, lit = hx("332a48"), hx("3b3251"), hx("443a59"), hx("483e5d"), hx("51476a")
    box(s, 0, 0, 31, 31, joint)
    for y0, y1, x, w0 in ((0, 13, 6, 20), (15, 30, 25, 17)):
        for x0, w, col in ((x, w0, face), (x + w0, 32 - w0, face2)):
            for k in range(w - 1):
                xx = (x0 + k) % 32
                s.rgba[y0:y1 + 1, xx] = low if k == 0 else col
                s.rgba[y1, xx] = low
                if 2 < k < w - 2:
                    s.rgba[y0, xx] = lit
            for k, y in ((0, y0), (0, y1), (w - 2, y1)):
                s.rgba[y, (x0 + k) % 32] = joint
    return s


DAMASK = [                                  # left half and the middle column of the flower
    ".......a",
    "......aa",
    "......ab",
    ".....aab",
    "..aa.abb",
    ".aaaa.ab",
    ".abbaa.a",
    "..abba.a",
    "a..abbaa",
    "aa..abba",
    "abaa.abb",
    ".abbaa.a",
    "..aabbaa",
    "....aabb",
    ".aa...ab",
    "aaba...a",
    ".aabaa.a",
    "...aabaa",
    ".....aab",
    "......aa",
    ".......a",
]


def damask():
    """A leafy flower in half-drop repeat, tone on tone."""
    s = Spr(32)
    box(s, 0, 0, 31, 31, hx("1f3b36"))
    key = {"a": hx("28493d"), "b": hx("335744")}
    flower = Spr(32)
    flower.stamp([row + row[-2::-1] for row in DAMASK], 1, 5, key)
    for dx, dy in ((0, 0), (16, 16)):
        art = wrap(flower.rgba, dx, dy)
        s.rgba[art[..., 3] > 0] = art[art[..., 3] > 0]
    return s


def velvet():
    """Quilted velvet: soft diamonds, a dull brass button where the seams cross."""
    s = Spr(32)
    seam, low, mid, hi = hx("291a3a"), hx("352146"), hx("3f2850"), hx("4a3059")
    for y in range(32):
        for x in range(32):
            u, v = (x + y) % 32, (x - y) % 32
            col = mid
            if u == 0 or v == 0:
                col = seam
            elif u <= 3 or v >= 29:         # below a seam the cloth swells into the light
                col = hi
            elif u >= 29 or v <= 3:
                col = low
            s.rgba[y, x] = col
    for x, y in ((0, 0), (16, 16)):
        for dx, dy, col in ((0, 0, GOLD[2]), (1, 0, GOLD[2]), (0, 1, GOLD[1]), (1, 1, GOLD[1]), (0, 2, seam), (1, 2, seam)):
            s.rgba[(y + dy) % 32, (x + dx) % 32] = col
    return s


def walls():
    return kit.pack([[plaster(), panelling(), stripes(), old_stone(), damask(), velvet()]], (32, 32), 6)


# --- floors ----------------------------------------------------------------------------------
def layers(s, rows):
    for y0, y1, col in rows:
        box(s, 0, y0, 31, y1, col)


def oak_boards():
    s = Spr(32, 16)
    layers(s, ((0, 0, WOOD_HI), (1, 1, WOOD[4]), (2, 2, WOOD[1]), (3, 6, WOOD[3]), (7, 7, WOOD[1]), (8, 8, WOOD[3]),
               (9, 13, WOOD[2]), (14, 14, WOOD[1]), (15, 15, WOOD[0])))
    for x, y0, y1 in ((21, 1, 6), (6, 8, 13)):
        box(s, x, y0, x, y1, WOOD[1])
    box(s, 3, 5, 14, 5, WOOD[2])
    box(s, 24, 4, 30, 4, WOOD[2])
    box(s, 12, 11, 26, 11, WOOD[1])
    return s


def pine_planks():
    """Plank ends side by side, each with one line of its grain."""
    s = Spr(32, 16)
    pine = kit.ramp("33202c", "6a4434", "95663f", "bd8b50", "dcb26c", "f3d694")
    layers(s, ((0, 0, pine[5]), (1, 1, pine[4]), (2, 2, pine[1]), (3, 10, pine[3]), (11, 11, pine[2]), (12, 12, pine[1]),
               (13, 14, WOOD[1]), (15, 15, WOOD[0])))
    for x, w in ((0, 9), (9, 12), (21, 11)):
        box(s, x, 1, x, 11, pine[1])
        box(s, x + 1, 3, x + w - 1, 3, pine[4])
    for x, y, n in ((3, 6, 4), (13, 8, 6), (24, 5, 5)):
        box(s, x, y, x + n - 1, y, pine[2])
    return s


def flagstones():
    s = Spr(32, 16)
    layers(s, ((0, 0, STONE[5]), (1, 1, STONE[4]), (2, 2, STONE[1]), (3, 9, STONE[3]), (10, 10, STONE[2]), (11, 11, STONE[0]),
               (12, 14, STONE[1]), (15, 15, STONE[0])))
    for x in (4, 23):
        box(s, x, 1, x, 10, STONE[1])
        box(s, x - 1, 3, x - 1, 9, STONE[4])
        box(s, x + 1, 3, x + 1, 9, STONE[2])
    box(s, 9, 6, 15, 6, STONE[2])
    box(s, 27, 8, 30, 8, STONE[2])
    for x in (13, 29):
        box(s, x, 12, x, 14, STONE[0])
    return s


def checker():
    """Glazed tiles: the pattern lies on the walking edge, a dark kerb below."""
    s = Spr(32, 16)
    plum = kit.ramp("251a3a", "3e2d56", "573f70", "a990ba")
    for x in range(0, 32, 16):
        for x0, top, face, low in ((x, BONE[4], BONE[2], hx("887078")), (x + 8, plum[3], plum[2], plum[1])):
            box(s, x0, 0, x0 + 7, 1, top)
            box(s, x0, 3, x0 + 7, 7, face)
            box(s, x0, 8, x0 + 7, 8, low)
            box(s, x0, 3, x0, 8, low)
    layers(s, ((2, 2, BONE[1]), (9, 9, plum[0]), (10, 14, plum[1]), (15, 15, plum[0])))
    return s


def carpet():
    """A thick red runner over the boards, its gold hem and fringe hanging down the front."""
    s = Spr(32, 16)
    layers(s, ((0, 0, CRIMSON[4]), (1, 1, CRIMSON[3]), (2, 5, CRIMSON[2]), (6, 6, GOLD[3]), (7, 7, GOLD[1]),
               (8, 14, WOOD[1]), (13, 14, WOOD[2]), (15, 15, WOOD[0])))
    for x in range(0, 32, 4):
        box(s, x, 8, x + 1, 10, GOLD[1])
    for x in (4, 20):                       # woven lozenges
        s.stamp([".aa.", "abba", ".aa."], x, 2, {"a": CRIMSON[3], "b": GOLD[2]})
    for x in (12, 28):
        box(s, x, 3, x + 1, 4, CRIMSON[1])
    return s


def matting():
    """Plaited moss and rush: a round lit edge, slanted strands, a corded hem."""
    s = Spr(32, 16)
    layers(s, ((0, 0, MOSS[4]), (1, 1, MOSS[3]), (2, 2, MOSS[1]), (3, 11, MOSS[2]), (12, 12, MOSS[1]), (13, 14, WOOD[1]),
               (15, 15, WOOD[0])))
    for x in range(0, 32, 8):
        for k, y in enumerate(range(3, 7)):
            for i in (0, 1, 2):
                s.rgba[y, (x + k + i) % 32] = MOSS[3] if i else MOSS[1]
        for k, y in enumerate(range(8, 12)):
            for i in (0, 1, 2):
                s.rgba[y, (x + 6 - k + i) % 32] = MOSS[3] if i else MOSS[1]
    box(s, 0, 7, 31, 7, MOSS[1])
    return s


def floors():
    return kit.pack([[oak_boards(), pine_planks(), flagstones(), checker(), carpet(), matting()]], (32, 16), 6)


FILES = {"lodgings/shell.png": shell, "lodgings/trim.png": trim, "lodgings/walls.png": walls, "lodgings/floors.png": floors}
