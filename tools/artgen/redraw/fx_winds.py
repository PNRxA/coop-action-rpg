"""The wind abilities of the Galewell: gale lance, sough vortex, updraft whirl. Pale teal breath with one
fleck of rose cloth in every sheet. The two whirls come in pairs: a small core and a rim on the true edge.
"""
from __future__ import annotations

import artkit as kit
from artkit import sin
from redraw import fx_kit as fx
from redraw.fx_ability_kit import (R, SMEAR, VEIL, blade, carousel, curve, entry, lit, orbit, stroke, sweep)

WIND, ROSE = fx.WIND, fx.ROSE
KEY = {**{str(i): c for i, c in enumerate(WIND)}, "r": ROSE[2], "s": ROSE[3], "t": ROSE[4], "u": ROSE[5]}


# --- gale lance ------------------------------------------------------------------------------
LANCE = [                           # 22 x 7: shaft and leaf-shaped head
    "..........3333........",
    ".........34444444.....",
    "3333333333444555554...",
    "4444455555555555555554",
    "2222233333444555554...",
    ".........23333333.....",
    "..........2222........",
]


def gale_lance(s, f):
    turn = f * .25
    for side in (-1, 1):                                         # the air it parts
        y = 8 + side * (6.4 - (f % 2) * .6)
        wake = curve((28, 8 + side * 2.6), (22, y - side * .4), (15, y), (7 + (f * 2 + side) % 4, y - side), steps=10)
        s.put(stroke(s, wake, 2.4, .35) & s.rect(1, 1, 30, 14), fx.a(WIND[3], SMEAR))
    cloth = [(9 - i * .5, 8 + sin(6.2832 * (i / 13 - turn)) * (.5 + i * .19)) for i in range(16)]
    m = stroke(s, cloth, 4.4, .25, .5) & s.rect(1, 1, 30, 14)
    s.put(m, ROSE[3])
    s.put(m & ~R.shift(m, 0, -1), ROSE[2])
    s.put(m & ~R.shift(m, 0, 1), ROSE[4])
    s.stamp(LANCE, 9, 5, KEY)
    x = 10 + f * 3                                               # a band of wind winds along the shaft
    s.put(s.px((x, 5), (x + 1, 5), (x + 1, 6), (x + 2, 7), (x + 2, 8), (x + 3, 9), (x + 3, 10), (x + 4, 10)), WIND[2])


# --- sough vortex ----------------------------------------------------------------------------
# The funnel from top to foot: centre x, y, half width, half height, turn offset
BANDS = ((24.5, 9.5, 19, 5.0, 0), (23, 17, 16, 4.4, 70), (25, 25, 12, 3.8, 150),
         (23.5, 32, 8.5, 3.0, 220), (24.5, 39, 5, 2.2, 300))
LEAF = [".ts", "tss", "ssr", "r.."]


def half_ring(s, x, y, rx, ry, a0, a1, width, front, lead=.7):
    """The part of a level ring that lies in front (lower half) or behind."""
    path = orbit(x, y, rx, rx, a0, a1, squash=ry / rx)
    m = stroke(s, path, width, lead) & s.rect(1, 1, s.w - 2, s.h - 2)
    half = s.rect(0, y, s.w, s.h)
    return m & (half if front else ~half)


def sough_vortex(s, f):
    bands = [(x + kit.wave(f, 6, k * .17, 1.2), y, rx, ry, a + f * 60) for k, (x, y, rx, ry, a) in enumerate(BANDS)]
    for x, y, rx, ry, a in bands:
        s.put(half_ring(s, x, y, rx, ry, a, a + 360, 2.2, False, .5), fx.a(WIND[2], SMEAR))
    for x, y, rx, ry, a in bands:
        width = 2.4 + rx * .13
        for start, span in ((a, 215), (a + 240, 95)):
            m = half_ring(s, x, y, rx, ry, start, start + span, width, True)
            s.put(m, WIND[3])
            s.put(lit(m, 0, 1), WIND[4])
            s.put(half_ring(s, x, y, rx, ry, start + span * .45, start + span * .92, 1, True), WIND[5])
    a = f * 60 + 20
    x, y = 25 + 17 * kit.cos(a * 3.14159265 / 180), 11 + 5 * sin(a * 3.14159265 / 180)
    s.stamp(LEAF if f % 2 else [r[::-1] for r in LEAF], x - 1, y - 2, KEY)


# Uneven marks on the edge: angle, length, width, radius
STREAKS = ((-60, 40, 3.8, 45), (20, 68, 5.2, 46), (62, 28, 3.0, 44),
           (150, 76, 5.4, 46), (196, 32, 3.2, 44.5), (250, 44, 4.2, 46))


def sough_rim(s, f):
    for a, ln, w, r in carousel(STREAKS, f, 6, 2):
        blade(s, 56, 56, r, a - ln, a, w, WIND, tones=(2, 3, 4), lead=.74, back=(w * 1.9, VEIL))
        s.put(sweep(s, 56, 56, r - 8, a - ln * .9, a - ln * .3, 1.6, .7), fx.a(WIND[3], SMEAR))


# --- updraft whirl ---------------------------------------------------------------------------
FEATHER = ["...u", "..tu", "..tt", ".tts", ".ts.", "ss..", "r..."]
PLUME = ["...5", "..45", "..44", ".443", ".43.", "33..", "2..."]


def updraft_whirl(s, f):
    phase = f * 30                                               # two strands: half a turn closes the loop
    for front in (False, True):
        for strand in (0, 180):
            for turn in range(-1, 3):
                # the strand as pieces of half a turn, seen from the side
                a0 = turn * 360 + (0 if front else 180)
                pts = []
                for i in range(25):
                    a = a0 + i * 7.5
                    t = (a - phase - strand + 360) / 560             # height along the helix
                    if 0 <= t <= 1:
                        r = 10 + 8 * t
                        pts.append((23.5 + r * kit.cos(a * 3.14159265 / 180), 42 - 36 * t + 4 * sin(a * 3.14159265 / 180)))
                if len(pts) < 7:
                    continue
                pts = [p for q, nxt in zip(pts, pts[1:]) for p in (q, ((q[0] + nxt[0]) / 2, (q[1] + nxt[1]) / 2))]
                if front:
                    m = stroke(s, pts, 4, .55) & s.rect(1, 1, 46, 46)
                    s.put(m, WIND[3])
                    s.put(lit(m, 0, 1), WIND[4])
                    s.put(stroke(s, pts[len(pts) // 3:-len(pts) // 5], 1), WIND[5])
                else:
                    s.put(stroke(s, pts, 2.6, .5), fx.a(WIND[3], VEIL))
    for k, (x, art) in enumerate(((6, FEATHER), (37, PLUME), (33, FEATHER))):
        y = (38 - k * 13 - f * 6.5) % 39 + 1
        s.stamp(art, x + kit.wave(f, 6, k * .4, 2), min(y, 39), KEY)


def updraft_rim(s, f):
    """Streaks climb both sides of the circle from the ground and meet over the caster."""
    for side in (-1, 1):
        for k, (r, w, ln) in enumerate(((44, 5.2, 58), (43, 3.6, 40), (44, 4.6, 50))):
            t = (f / 6 + k + (side > 0) * .5) / 3 % 1            # 0 at the foot, 1 at the top
            grow = sin(3.14159265 * t) ** .7 if t > 0 else 0
            head = 96 - 176 * t
            tail = min(head + ln * (.35 + .65 * grow), 104)
            if grow < .15 or tail - head < 8:
                continue
            a0, a1 = (tail, head) if side > 0 else (180 - tail, 180 - head)
            blade(s, 52, 52, r, a0, a1, max(w * grow, 1.6), WIND, tones=(2, 3, 4), lead=.72, back=(w * 1.8 * grow, VEIL))
            s.put(sweep(s, 52, 52, r - 7, a0 + (a1 - a0) * .2, a0 + (a1 - a0) * .7, 1.6, .6), fx.a(WIND[3], SMEAR))
    for k, side in enumerate((-1, 1)):
        t = (f / 6 + k * .5) % 1
        x, y = kit.polar(52, 52, 37, 70 - 125 * t)
        art = (FEATHER, PLUME)[k]
        if .08 < t < .95:
            s.stamp(art if side > 0 else [r[::-1] for r in art], x - 2 if side > 0 else 102 - x, y - 3, KEY)


VFX = {
    "ability_gale_lance": entry((32, 16), (16, 8), 4, 14, True, "shot, turned along its flight; hit radius 7", gale_lance),
    "ability_sough_vortex": entry((48, 48), (24, 24), 6, 10, True, "core of the whirlwind, never scaled", sough_vortex),
    "ability_sough_rim": entry((112, 112), (56, 56), 6, 10, True, "edge of the whirlwind, radius 46", sough_rim),
    "ability_updraft_whirl": entry((48, 48), (24, 24), 6, 14, True, "core of the updraft, never scaled", updraft_whirl),
    "ability_updraft_rim": entry((104, 104), (52, 52), 6, 14, True, "edge of the updraft, radius 44", updraft_rim),
}
