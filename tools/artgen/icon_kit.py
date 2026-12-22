"""The icon kit: every 16x16 cell of `ui/icons.png` is drawn through this (docs/ART_STYLE.md,
section 13). Families live in `redraw/icons_*.py`.

An icon is a *stamp*: 16 rows of 16 characters, one character per pixel, '.' is clear, '#' is ink.
`key()` maps the other characters to ramp tones: the letter you give is the darkest tone, the next
five letters are the lighter ones (`key(a=STEEL)`: a b c d e f = STEEL[0..5]; `key(n0=GOLD)`:
0 1 2 3 4 5 = GOLD[0..5]). Starting ramps at a, g, m, s, A, G, M, S and 0 never clashes.

- `item(key, art)`            things you own: body inside the middle 14x14, one ink ring around it
- `badge(tint, key, art)`     abilities: a round lamp-lit medallion
- `plaque(family, key, art)`  skills: a square plate with the ember notch
- `node(tint, key, art)`      skill-tree nodes: a small round stud

The subject of the three backed kinds gets its own ink ring and is clipped to the inside of the
backing (the rim is what says "ability", "skill" or "node"). The room on a medallion is a disc of
12 px (x and y 2-13), on a plate 2-13, on a stud a disc of 10 px (3-12).
Light comes from the upper right on every icon; tools point up and to the right.
"""
from __future__ import annotations

import artkit as K
import raster as R
from artkit import (BONE, CRIMSON, EARTH, EMBER, FLESH, GOLD, HIDE, INK, LEATHER, MOSS,  # noqa: F401
                    NAVY, SLATE, STEEL, STONE, TEAL, VIOLET, WOOD, ramp)

# Materials only icons need (the resource nodes in the world use the same tones).
COPPER = ramp("3a1a30", "74322f", "b5533a", "e4894a", "fbc07a", "ffecc0")
RUST = ramp("2c1a30", "5c2c34", "8c4636", "b8683f", "dc9458", "f4c88c")
SOOT = ramp("17101f", "38262f", "5a3f42", "7b5a54", "a58272", "d0b094")
QUARTZ = ramp("33305c", "6668a0", "a0aad4", "d4def0", "f6f6f2", "ffffff")
STAR = ramp("1c1d44", "3a4684", "6c86c8", "a9c6ee", "e2f2fc", "ffffff")
GALE = ramp("1a3a4c", "2f7076", "58b0a0", "9fe0c4", "def8dc", "ffffff")
SKY = ramp("22405a", "3a6e86", "68a6b0", "a2d6cc", "d8f4e2", "ffffff")
SAND = ramp("33293f", "5c4c58", "8a7672", "b7a48e", "dccdac", "f4ead0")
ROSE = ramp("361c46", "713a70", "b4628e", "e596a8", "f9cbc4", "fff0e4")
ASH = ramp("221c30", "433b4c", "6b6270", "978d94", "c2b9b4", "e6dfd0")
MUD = ramp("20182a", "38293a", "574239", "7a6144", "a48858", "cdb67c")
BOG = ramp("1b1c2c", "2e3634", "4a5238", "6c7040", "9c9a50", "d8d080")
ICE = ramp("1b2a56", "2c5490", "4a90c8", "86c8e8", "cdeef8", "ffffff")
VENOM = ramp("16302e", "2c5a34", "549036", "8cc83c", "c8ec62", "f6fcc0")
PAPER = ramp("5a4652", "8f7a74", "c9b18f", "ecdcb2", "fbf3d6", "fffbea")
GLASS = ramp("26304e", "4c6484", "86a8bc", "bcd8de", "e8f6f2", "ffffff")
CLOTH = ramp("1c1b48", "2c3474", "3c5aa4", "5c8acc", "96bee6", "d4ecf4")     # dyed blue cloth
RED = ramp("3a1236", "74203c", "b43440", "e05a48", "f6946a", "ffd8a4")       # dyed red cloth, health

def key(**ramps):
    out = {"#": INK}
    for start, tones in ramps.items():
        first = start[-1]
        for i, c in enumerate(tones):
            ch = chr(ord(first) + i)
            assert ch not in out, f"two ramps use {ch!r}"
            out[ch] = c
    return out


def rows(art):
    lines = art.strip("\n").split("\n")
    assert len(lines) == 16, f"{len(lines)} rows, not 16:\n{art}"
    for i, r in enumerate(lines):
        assert len(r) == 16, f"row {i} has {len(r)} characters, not 16: {r!r}"
    return lines


def item(colours, art):
    """A thing you own. Rows and columns 0 and 15 stay clear for the ink ring."""
    s = K.Spr(16)
    s.stamp(rows(art), 0, 0, colours)
    a = s.alpha
    assert not (a[0].any() or a[-1].any() or a[:, 0].any() or a[:, -1].any()), "body touches the cell edge"
    s.outline()
    return s


def icon_ink(rgba):
    return (rgba[..., :3] == INK[:3]).all(axis=-1)


def _subject(s, colours, art, room):
    subject = K.Spr(16)
    subject.stamp(rows(art), 0, 0, colours)
    subject.rgba[~room] = 0
    ring = R.dilate(subject.alpha) & ~subject.alpha & room
    s.put(ring, INK)
    s.over(subject)
    s.subject = subject.alpha & s.alpha & ~icon_ink(s.rgba)       # icon_check.py measures this part
    return s


DISC = K.Spr(16).ell(8, 8, 7, 7)
STUD = K.Spr(16).ell(8, 8, 6, 6)


def badge_back(tint):
    """Medallion: ink ring, a rim lit from the upper right, a dark disc."""
    s = K.Spr(16)
    s.put(DISC, tint[2])
    s.put(DISC & ~R.shift(DISC, -1, 1), tint[3])
    s.put(R.erode(DISC), tint[1])
    s.outline()
    return s


# Skill plates per family of skills.
PLAQUE = {"weapon": VIOLET, "move": TEAL, "body": LEATHER, "kindle": CRIMSON, "craft": GOLD, "world": MOSS}


def plaque_back(family):
    tint = PLAQUE[family]
    s = K.Spr(16)
    s.put(s.rect(0, 1, 15, 14) | s.rect(1, 0, 14, 15), INK)
    s.put(s.rect(1, 1, 14, 14), tint[2])
    s.put(s.rect(2, 1, 14, 1) | s.rect(14, 1, 14, 13), tint[3])
    s.put(s.rect(2, 2, 13, 13), tint[1])
    s.put(s.rect(2, 2, 13, 2) | s.rect(13, 2, 13, 13), tint[0])
    s.put(s.px((13, 1), (14, 2), (14, 1)), EMBER[4])
    return s


def node_back(tint):
    s = K.Spr(16)
    s.put(STUD, tint[2])
    s.put(R.erode(STUD), tint[1])
    s.outline()
    return s


def badge(tint, colours, art):
    back = badge_back(tint)
    return _subject(back, colours, art, R.erode(DISC))


def plaque(family, colours, art):
    back = plaque_back(family)
    return _subject(back, colours, art, back.rect(2, 2, 13, 13))


def node(tint, colours, art):
    back = node_back(tint)
    return _subject(back, colours, art, R.erode(STUD))


def table(draw, art):
    """{icon id: fn} for `ICONS`. art: {id: arguments of draw}, for example `table(item, {"coin": (key, art)})`."""
    def one(name, args):
        try:
            return draw(*args)
        except AssertionError as e:
            raise AssertionError(f"{name}: {e}") from None
    return {name: (lambda n=name, a=args: one(n, a)) for name, args in art.items()}
