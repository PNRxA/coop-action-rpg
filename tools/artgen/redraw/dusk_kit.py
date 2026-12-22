"""The Plumbless' own materials and the few shapes that everything down there shares (tiles, backdrop, props,
people, foes, gear). No finished art in here. Design: docs/PLUMBLESS.md.

The biome in one line: night-blue dressed stone with a thin silver-lilac edge, hung from taut lines over an
orchid dusk that has no floor. Straight courses, long verticals, lead weights. What matters in play is pale
(silver, starlight) or outlined in ink, so it stands off the plum air. Never green, teal, cyan, brass or orange.

Which ramp for what:
- NIGHT  stone, dark cloth, a foe's mass (tones 1-3; 4-5 only as a lit plane)
- EDGE   the mason's edge: one even line on top of stone, polished slate, silver hair
- PEWTER lead, iron, bobs, weights, buckles: greyer and warmer than NIGHT and EDGE
- ORCHID the air; backdrops, and what a hole in the dusk shows. PLUM is its cloth: coats, sails, paper
- STAR   starlight. Tones 3-4 are picked up by `enemies.glow_overlay` (3 is "hot", 4 and 5 beside it follow), so
         keep them for eyes, cores and lamps; unlit gilding and pale paper stop at 2
- BLOOD  oxblood thread and wax: small, always the accent
- LINE   the plumb line and other cord, undyed and a little lilac
"""
from __future__ import annotations

import artkit as K
from redraw.gale_kit import add, part  # noqa: F401  (outline ring with seams; shaded part)

NIGHT = K.ramp("0d0b20", "181a38", "262c50", "3a456e", "60709a", "9aa8c4")
EDGE = K.ramp("2a2546", "4b466e", "7b769e", "aca7c8", "d6d2e4", "f6f3f4")
PEWTER = K.ramp("1b1629", "34303f", "575462", "827f88", "b2afae", "e2dfd2")
ORCHID = K.ramp("140a1e", "24112f", "3a1c46", "57305f", "7d4a7c", "a9709a")
PLUM = K.ramp("1c0f2c", "35193f", "562a56", "7e446e", "ab6c86", "d6a4a4")
STAR = K.ramp("352c48", "6e6070", "b3a284", "f2dc94", "fbf2c4", "fffdf0")
BLOOD = K.ramp("1e0a1e", "3e1026", "6a1a32", "9a2e3c", "c25250", "e29080")
LINE = K.ramp("241d38", "4c4460", "80768a", "b4a9ac", "dcd2c4", "f6f0e0")


def cord(s, x, y0, y1, dark=True, slack=0.0):
    """A plumb line from (x, y0) down to y1, 1 px wide with a dark side; slack bows it to the right."""
    n = max(y1 - y0, 1)
    pts = [(int(round(x + slack * K.sin(3.14159265 * (y - y0) / n))), y) for y in range(y0, y1 + 1)]
    if dark:
        s.put(s.px(*[(a - 1, b) for a, b in pts]), LINE[1])
    s.put(s.px(*pts), LINE[3])


def bob_mask(s, cx, top, w, h):
    """The plumb bob, sign of the place: shoulders just under the neck, then one long taper to a point."""
    r = w / 2
    return s.poly([(cx - r * 0.45, top), (cx + r * 0.45, top), (cx + r, top + h * 0.24), (cx + r * 0.92, top + h * 0.42),
                   (cx + 0.5, top + h), (cx - 0.5, top + h), (cx - r * 0.92, top + h * 0.42), (cx - r, top + h * 0.24)])


def bob(s, cx, top, w, h, ramp=PEWTER, tones=(1, 2, 3, 4), outline=K.INK, band=None):
    """A shaded bob hanging from (cx, top); `band` is a colour for the ring round its shoulders."""
    m = bob_mask(s, cx, top, w, h)
    s.solid(m, ramp, tones=tones, outline=outline, radius=max(w * 0.4, 1.5))
    if band is not None:
        y = int(top + h * 0.32)
        s.put(m & s.rect(0, y, s.w, y), band)
    return m


def chain(s, x, y0, y1, ramp=PEWTER):
    """Upright chain 3 px wide: a link seen flat, then one seen on edge, 6 px a pair. x is its middle."""
    for y in range(y0, y1 + 1):
        k = (y - y0) % 6
        if k in (0, 3):
            s.put(s.px((x, y)), ramp[3])
        elif k in (1, 2):
            s.put(s.px((x - 1, y)), ramp[2])
            s.put(s.px((x + 1, y)), ramp[4])
        else:
            s.put(s.px((x, y)), ramp[2])


def seal(s, cx, cy, r=2.4):
    """A blob of oxblood wax with a pressed middle."""
    m = s.blob([(cx - r, cy), (cx - r * 0.5, cy - r), (cx + r * 0.8, cy - r * 0.8), (cx + r, cy + r * 0.3),
                (cx + r * 0.3, cy + r), (cx - r * 0.8, cy + r * 0.8)])
    s.solid(m, BLOOD, tones=(2, 3, 4), outline=BLOOD[0], radius=2)
    return m


GLINT = ("..a..", "..b..", "abcba", "..b..", "..a..")


def glint(s, cx, cy, big=True):
    """A four-point star (the biome's light). Small: a plus of 3 px."""
    if big:
        s.stamp(GLINT, cx - 2, cy - 2, {"a": STAR[2], "b": STAR[4], "c": STAR[5]})
    else:
        s.stamp((".b.", "bcb", ".b."), cx - 1, cy - 1, {"b": STAR[3], "c": STAR[5]})
