"""What Old Fathom leaves for a lodging (docs/OLD_FATHOM.md): a slab it leaned on, and a front door that it had
kept for whoever lost it. In the Plumbless' own materials (dusk_kit.py)."""
from __future__ import annotations

import raster as R
from artkit import INK, Spr
from redraw.dusk_kit import BLOOD, EDGE, NIGHT, PEWTER, STAR


def thumbprint():
    """A slab of dressed slate with a thumb pressed into it as if it were butter, ridges and all."""
    s = Spr(40, 40)
    slab = s.poly([(3, 38), (2, 9), (5, 4), (17, 2), (30, 3), (37, 6), (37, 22), (38, 38)])
    s.put(slab, NIGHT[3])
    s.put(slab & s.poly([(0, 0), (8, 0), (6, 40), (0, 40)]), NIGHT[2])
    s.put(slab & s.poly([(3, 12), (4, 5), (17, 3), (30, 4), (37, 7), (37, 10), (30, 7), (17, 6), (6, 9)]), EDGE[2])
    s.put(slab & s.line((4, 6), (17, 3), (30, 4), (36, 7)), EDGE[4])
    s.put(slab & s.rect(0, 33, 39, 33), NIGHT[1])                  # the courses it was laid in
    s.put(slab & (s.rect(13, 34, 13, 39) | s.rect(28, 34, 28, 39)), NIGHT[1])
    s.put(slab & s.rect(4, 34, 37, 34), NIGHT[4])
    cx, cy, rx, ry = 20.0, 20.0, 9.6, 12.4
    rim = s.ell(cx, cy, rx + 1.3, ry + 1.3, 8) & slab
    low = s.ell(cx + 0.7, cy + 1.6, rx + 0.9, ry + 0.6, 8) & slab
    s.put(rim, NIGHT[1])                                            # pressed in: dark above, a lit lip below
    s.put(rim & low & ~s.ell(cx - 0.4, cy - 0.7, rx + 0.6, ry + 0.8, 8), EDGE[3])
    dent = s.ell(cx, cy, rx, ry, 8)
    s.put(dent, NIGHT[2])
    # The ridges: loops that come up from below, turn round one point and go down again.
    inner = s.ell(cx, cy, rx - 1.2, ry - 1.4, 8)
    for k in range(5):
        a, b = 1.0 + 1.9 * k, 2.4 + 2.2 * k
        loop = s.ell(cx + 0.3, cy + 1.0, a, b, 8) | s.rect(int(cx - a + 0.8), int(cy + 2), int(cx + a), 40)
        s.put(loop & ~R.erode(loop) & inner, NIGHT[4])
    s.put(s.rect(12, 27, 28, 27) & inner, NIGHT[2])
    s.put(s.ell(cx, cy, rx, ry, 8) & ~s.ell(cx + 0.4, cy + 2.2, rx, ry, 8), NIGHT[1])
    s.put(slab & s.line((30, 31), (33, 27), (32, 24), (35, 20)), NIGHT[1])       # it did crack a little
    s.put(slab & s.line((31, 31), (34, 27), (33, 24)), NIGHT[4])
    s.outline()
    return s


def lost_door():
    """A front door with nothing behind it, leaning on the wall; there is a light in its window all the same."""
    s = Spr(24, 48)
    key = {"K": INK, "a": EDGE[1], "b": EDGE[2], "c": EDGE[3], "d": EDGE[4], "u": BLOOD[1], "v": BLOOD[2], "w": BLOOD[3], "x": BLOOD[4],
           "y": BLOOD[5], "f": STAR[2], "F": STAR[3], "G": STAR[4], "p": PEWTER[2], "q": PEWTER[4]}
    rows = [
        "......KKKKKKKK......",
        "....KKbccccddKKK....",
        "...KbbKKKKKKKKcdK...",
        "..KbbKwwwwxxxxKcdK..",
        ".KabKwKKKKKKKKxKddK.",
        ".KabKwKfFFKFGGKxKcdK",
        ".KabKwKFFFKGGGKxKcdK",
        ".KabKwKfFFKFGGKxKcdK",
        ".KabKwKKKKKKKKKxKcdK",
        ".KabKwKfFFKFGGKxKcdK",
        ".KabKwKffFKFFGKxKcdK",
        ".KabKwKKKKKKKKKyKcdK",
        ".KabKwwwwwwwxxxxKcdK",
        ".KabKwvvvvvvvvvxKcdK",
        ".KabKwvwwwwwwxuxKcdK",
        ".KabKwvwwwwwwxuxKcdK",
        ".KabKwvwwwwwwxuxKcdK",
        ".KabKwvwwwwwwxuxKcdK",
        ".KabKwuuuuuuuuuxKcdK",
        ".KabKwwwwwwwxxxxKcdK",
        ".KabKwKKKKKKwxqqKcdK",
        ".KabKwKqqqpKwxpqKcdK",
        ".KabKvKKKKKKwwxxKcdK",
        ".KabKvwwwwwwwwxxKcdK",
        ".KabKvvvvvvvvvvxKcdK",
        ".KabKvvwwwwwwxuxKcdK",
        ".KabKvvwwwwwwxuxKcdK",
        ".KabKvvwwwwwwxuxKcdK",
        ".KabKvvwwwwwwxuxKcdK",
        ".KabKvvwwwwwwxuxKcdK",
        ".KabKvvwwwwwwxuxKcdK",
        ".KabKvuuuuuuuuuxKcdK",
        ".KabKvvwwwwwwwxxKcdK",
        ".KabKuvvvvwwwwwxKcdK",
        ".KabKKKKKKKKKKKKKcdK",
    ]
    for j, row in enumerate(rows):                                  # it leans a little, from the middle rail up
        s.stamp([row], 3 if j > 19 else 2, 6 + j, key)
    step = [
        ".KKKKKKKKKKKKKKKKKKKKK..",
        "KbccccccccccddddddddddK.",
        "KabbbbbbbbKbbcccccccccK.",
        "KKKKKKKKKKKKKKKKKKKKKKK.",
    ]
    s.stamp(step, 0, 41, key)
    s.stamp(["KKKKKKKKKKKKKKKKKKKKKKKK", "KabbbbbKbbbbbbbbccKccccK", "KKKKKKKKKKKKKKKKKKKKKKKK"], 0, 44, key)
    return s


FURNISH = {"thumbprint": thumbprint, "lost_door": lost_door}
