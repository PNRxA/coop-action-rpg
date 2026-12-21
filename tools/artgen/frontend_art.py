"""Front-end and HUD art: input glyphs (key caps, gamepad buttons), the player frame, ability
slots + cooldown mask, HUD status icons, emote bubbles, chat bubble, save-slot cards and the
title emblem. Everything lands in ``godot/assets/ui/`` and is described in ``ui/frontend.json``
(read by ``crates/client/src/nodes/theme.rs``; every piece has a flat-colour fallback in code).

Original designs only; palette from ``palette.py``.
"""
from __future__ import annotations

import json
import math
import os

import numpy as np
from PIL import Image

import raster as R
from font import glyph
from painter import Painter, ramp
from palette import *  # noqa: F401,F403

GOLD_R = ramp(GOLD_D, GOLD, GOLD_L, CREAM, WHITE)
RED_R = ramp(EMBER_D, RUST, RED, hx("ee8a6e"), CREAM)
TEAL_R = ramp(TEAL_D, TEAL, CYAN, AQUA, WHITE)
LEAF_R = ramp(MOSS_D, MOSS, LEAF, LIME, SPRING)
STEEL_R = ramp(STEEL_D, STEEL, STEEL_L, WHITE, WHITE)
PLUM_R = ramp(NIGHT, DUSK, PLUM, MAUVE, LILAC)
BLUE_R = ramp(hx("1e2f5a"), hx("2b4785"), hx("3f6fb0"), hx("78a6da"), WHITE)


def text_mask(p, text, x, y, bold=False):
    """Stamps 5x7 glyphs into a mask at (x, y) (top-left)."""
    m = R.empty(p.w, p.h)
    cx = x
    for ch in text:
        g = glyph(ch, "bold" if bold else "regular")
        h, w = g.shape
        for gy in range(h):
            for gx in range(w):
                if g[gy, gx] and 0 <= cx + gx < p.w and 0 <= y + gy < p.h:
                    m[y + gy, cx + gx] = True
        cx += w + (0 if bold else 1)
    return m


def text_width(text, bold=False):
    return sum((6 if bold else 6) for _ in text) - (0 if bold else 1)


def rounded(p, x0, y0, x1, y1):
    b = p.rect(x0, y0, x1, y1)
    for (x, y) in ((x0, y0), (x1, y0), (x0, y1), (x1, y1)):
        b[y, x] = False
    return b


# ---------------------------------------------------------------------------
# Input glyphs
# ---------------------------------------------------------------------------

def keycap():
    """12x13 9-slice key cap (margins 4,4,4,5): light top face, darker front lip."""
    p = Painter(12, 13)
    body = rounded(p, 1, 1, 10, 11)
    p.put(R.dilate(body) & ~body, INK)
    p.put(body, STONE_L)
    face = rounded(p, 2, 1, 9, 9)
    p.put(face, STONE_LL)
    p.put(p.rect(3, 1, 8, 1), MIST)
    p.put(p.rect(2, 10, 9, 11), STONE)
    for (x, y) in ((0, 0), (11, 0), (0, 12), (11, 12)):
        p.rgba[y, x] = 0
    return p.rgba


PAD_GLYPHS = [
    # (key, label, kind, colour ramp)
    ("a", "A", "round", LEAF_R),
    ("b", "B", "round", RED_R),
    ("x", "X", "round", BLUE_R),
    ("y", "Y", "round", GOLD_R),
    ("back", "", "pill_back", PLUM_R),
    ("home", "", "round_home", PLUM_R),
    ("start", "", "pill_start", PLUM_R),
    ("l3", "L", "stick", STEEL_R),
    ("r3", "R", "stick", STEEL_R),
    ("lb", "LB", "bumper", STEEL_R),
    ("rb", "RB", "bumper", STEEL_R),
    ("dup", "u", "dpad", STEEL_R),
    ("ddown", "d", "dpad", STEEL_R),
    ("dleft", "l", "dpad", STEEL_R),
    ("dright", "r", "dpad", STEEL_R),
    ("lt", "LT", "trigger", STEEL_R),
    ("rt", "RT", "trigger", STEEL_R),
    ("ls", "L", "stick_dir", STEEL_R),
    ("rs", "R", "stick_dir", STEEL_R),
]
PAD_CELL = 14


def pad_glyph(label, kind, rm):
    p = Painter(PAD_CELL, PAD_CELL)
    if kind in ("round", "round_home", "stick", "stick_dir"):
        b = p.ell(7, 7, 6.2, 6.2)
        p.seg(b, rm, top=1, bottom=2, back=0)
        if kind in ("stick", "stick_dir"):
            p.put(p.ell(7, 7, 4.2, 4.2) & ~p.ell(7, 7, 3.2, 3.2), rm[3])
        if kind == "stick_dir":
            # tiny arrows on all sides
            for (x, y) in ((7, 1), (7, 12), (1, 7), (12, 7)):
                p.put(p.px(x, y), WHITE)
        if kind == "round_home":
            p.put(p.ell(7, 7, 2.5, 2.5), CREAM)
        elif label:
            m = text_mask(p, label, 5, 4)
            p.put(R.dilate(m) & ~m & b, rm[2])
            p.put(m, WHITE)
    elif kind in ("pill_back", "pill_start"):
        b = rounded(p, 1, 4, 12, 9)
        p.seg(b, rm, top=1, bottom=1, back=0)
        if kind == "pill_back":
            p.put(p.line((4, 6.5), (9, 6.5)) | p.px(5, 5) | p.px(5, 7), WHITE)
        else:
            for y in (5, 6, 7):
                p.put(p.rect(4, y, 9, y), WHITE if y != 6 else rm[5])
            p.put(p.rect(4, 6, 9, 6), WHITE)
    elif kind == "bumper":
        b = rounded(p, 0, 3, 13, 10)
        p.seg(b, rm, top=1, bottom=2, back=0)
        m = text_mask(p, label, 1, 3 + 0)
        m = R.shift(m, 1, 0)
        p.put(m & b, INK)
    elif kind == "trigger":
        b = p.poly([(1, 3), (13, 3), (13, 13), (1, 13)]) & ~p.rect(0, 2, 3, 4)
        b = rounded(p, 0, 2, 13, 12)
        p.seg(b, rm, top=2, bottom=1, back=0)
        m = R.shift(text_mask(p, label, 1, 4), 1, 0)
        p.put(m & b, INK)
    elif kind == "dpad":
        cross = p.rect(5, 1, 8, 12) | p.rect(1, 5, 12, 8)
        p.put(R.dilate(cross) & ~cross, INK)
        p.put(cross, STEEL_D)
        arm = {"u": p.rect(5, 1, 8, 4), "d": p.rect(5, 9, 8, 12),
               "l": p.rect(1, 5, 4, 8), "r": p.rect(9, 5, 12, 8)}[label]
        p.put(arm, WHITE)
        p.put(p.rect(6, 6, 7, 7), STEEL)
    return p.rgba


# ---------------------------------------------------------------------------
# HUD
# ---------------------------------------------------------------------------

def hud_portrait():
    """30x30 portrait frame; interior (4..25) left transparent for the live paper-doll head."""
    p = Painter(30, 30)
    outer = rounded(p, 1, 1, 28, 28)
    inner = p.rect(4, 4, 25, 25)
    ring = outer & ~inner
    p.put(R.dilate(outer) & ~outer, INK)
    p.put(ring, GOLD_D)
    p.put(ring & ~R.shift(ring, 0, 1), GOLD_L)          # top highlight
    p.put(ring & ~R.shift(ring, 1, 0), GOLD)            # left light
    p.put(R.dilate(inner) & ~inner, INK)                 # inner bevel
    for (x, y) in ((2, 2), (27, 2), (2, 27), (27, 27)):
        p.put(p.px(x, y), CREAM)
    for (x, y) in ((0, 0), (29, 0), (0, 29), (29, 29)):
        p.rgba[y, x] = 0
    return p.rgba


def hud_portrait_back():
    """22x22 backdrop drawn behind the portrait (night sky with a lantern glow)."""
    p = Painter(22, 22)
    p.put(p.rect(0, 0, 21, 21), NIGHT)
    p.put(p.ell(11, 14, 10, 8), DUSK)
    p.put(p.ell(11, 15, 6, 5), PLUM)
    p.put(p.rect(0, 19, 21, 21), STONE_D)
    return p.rgba


def level_badge():
    """16x10 9-slice level badge (margins 4)."""
    p = Painter(16, 10)
    b = rounded(p, 1, 1, 14, 8)
    p.put(R.dilate(b) & ~b, INK)
    p.put(b, EMBER_D)
    p.put(b & ~R.shift(b, 0, 1), RUST)
    p.put(p.rect(2, 8, 13, 8), hx("3a1820"))
    for (x, y) in ((0, 0), (15, 0), (0, 9), (15, 9)):
        p.rgba[y, x] = 0
    return p.rgba


def hud_plate():
    """24x24 9-slice backing plate for HUD clusters (margins 6): dark, gold-trimmed."""
    p = Painter(24, 24)
    b = rounded(p, 1, 1, 22, 22)
    p.put(R.dilate(b) & ~b, INK)
    p.put(b, hx("191325"))
    edge = b & ~R.erode(b)
    p.put(edge, DUSK)
    p.put(edge & ~R.shift(edge, 0, 1), PLUM)
    p.put(p.rect(3, 1, 20, 1), GOLD_D)
    for (x, y) in ((0, 0), (23, 0), (0, 23), (23, 23)):
        p.rgba[y, x] = 0
    return p.rgba


def ability_slot():
    """22x22 quick-slot frame; 16x16 icon area at (3,3)."""
    p = Painter(22, 22)
    outer = rounded(p, 1, 1, 20, 20)
    inner = p.rect(3, 3, 18, 18)
    p.put(R.dilate(outer) & ~outer, INK)
    p.put(outer & ~inner, STONE)
    p.put((outer & ~inner) & ~R.shift(outer, 0, 1), STONE_LL)
    p.put(inner, hx("120e1c"))
    p.put(p.rect(3, 3, 18, 3), NIGHT)
    for (x, y) in ((0, 0), (21, 0), (0, 21), (21, 21)):
        p.rgba[y, x] = 0
    return p.rgba


def cooldown_mask():
    """16x16 solid shade used as a radial TextureProgressBar over a slot icon (modulated)."""
    p = Painter(16, 16)
    p.put(p.rect(0, 0, 15, 15), WHITE)
    return p.rgba


def status_frame():
    """14x14 frame for buff/status icons."""
    p = Painter(14, 14)
    b = rounded(p, 0, 0, 13, 13)
    p.put(b, INK)
    p.put(p.rect(1, 1, 12, 12), DUSK)
    p.put(p.rect(1, 1, 12, 1), PLUM)
    return p.rgba


def _icon(fn):
    p = Painter(10, 10)
    fn(p)
    return p.rgba


def ic_coin(p):
    b = p.ell(5, 5, 4.3, 4.3)
    p.seg(b, GOLD_R, top=1, bottom=1, back=1)
    p.put(p.rect(4, 3, 5, 6), GOLD_D)
    p.put(p.px(4, 3), CREAM)


def ic_points(p):
    star = p.poly([(5, 0.2), (6.3, 3.6), (9.8, 3.8), (7.1, 6.0), (8.1, 9.6), (5, 7.6),
                   (1.9, 9.6), (2.9, 6.0), (0.2, 3.8), (3.7, 3.6)])
    p.seg(star, GOLD_R, top=1, bottom=1, back=0)
    p.put(p.px(5, 4) | p.px(4, 5) | p.px(5, 5) | p.px(6, 5) | p.px(5, 6), WHITE)


def ic_fury(p):
    flame = p.poly([(5, 0.3), (8.6, 5), (7.8, 8.6), (5, 9.8), (2.2, 8.6), (1.4, 5), (3.6, 3.5)])
    p.seg(flame, RED_R, top=1, bottom=0, back=0)
    p.put(p.ell(5, 7, 1.6, 2.2), AMBER)
    p.put(p.px(5, 8), CREAM)


def ic_solo(p):
    head = p.ell(5, 3, 2, 2)
    body = p.ell(5, 9.5, 3.6, 3.2) & p.rect(0, 0, 9, 9)
    p.seg(head | body, STEEL_R, top=1, bottom=0, back=0)


def ic_online(p):
    for cx, rm in ((3, BLUE_R), (7, LEAF_R)):
        head = p.ell(cx, 3, 1.7, 1.7)
        body = p.ell(cx, 9.5, 2.6, 3.2) & p.rect(0, 0, 9, 9)
        p.seg(head | body, rm, top=1, bottom=0, back=0)


def ic_connecting(p):
    for i, x in enumerate((1, 4, 7)):
        p.put(p.rect(x, 4, x + 1, 5), (AMBER, GOLD, GOLD_D)[i])
        p.put(R.dilate(p.rect(x, 4, x + 1, 5)) & ~p.rect(x, 4, x + 1, 5), INK)
        p.put(p.rect(x, 4, x + 1, 5), (AMBER, GOLD, GOLD_D)[i])


def ic_host(p):
    crown = p.poly([(0.5, 8.5), (0.5, 2.5), (3, 5), (5, 1), (7, 5), (9.5, 2.5), (9.5, 8.5)])
    p.seg(crown, GOLD_R, top=1, bottom=1, back=0)
    p.put(p.px(5, 6), RED)


def ic_zone(p):
    pin = p.ell(5, 3.8, 3.4, 3.4) | p.poly([(2, 5), (8, 5), (5, 9.8)])
    p.seg(pin, TEAL_R, top=1, bottom=0, back=0)
    p.put(p.ell(5, 3.8, 1.2, 1.2), NIGHT)


def ic_offline(p):
    ic_solo(p)
    p.put(p.line((0.5, 9.5), (9.5, 0.5)), RED)


def ic_chat(p):
    b = rounded(p, 0, 0, 9, 6)
    p.put(b, BONE)
    p.put(p.px(2, 7) | p.px(3, 7) | p.px(2, 8), BONE)
    for x in (2, 4, 6):
        p.put(p.px(x + 0.5, 3), DUSK)


def ic_potion(p):
    p.put(p.rect(4, 0, 5, 1), WOOD_L)
    b = p.ell(5, 6.2, 3.8, 3.5)
    p.seg(b, ramp(LILAC, MIST, BONE, WHITE), top=1, bottom=0, back=0)
    liquid = R.erode(b) & p.rect(0, 5, 9, 9)
    p.put(liquid, RED)
    p.put(liquid & p.rect(0, 8, 9, 9), RUST)
    p.put(p.px(3, 5), WHITE)


HUD_ICONS = [("coin", ic_coin), ("points", ic_points), ("fury", ic_fury), ("solo", ic_solo),
             ("online", ic_online), ("connecting", ic_connecting), ("host", ic_host),
             ("zone", ic_zone), ("offline", ic_offline), ("chat", ic_chat), ("potion", ic_potion)]


# ---------------------------------------------------------------------------
# Emotes, bubbles
# ---------------------------------------------------------------------------

EMOTE_CELL = 18


def _bubble(p):
    """Speech bubble body (0..17 x 0..14) with a tail; returns the inner mask."""
    b = rounded(p, 1, 1, 16, 13) | p.poly([(6, 12), (10, 12), (7, 16.5)])
    p.put(R.dilate(b) & ~b, INK)
    p.put(b, BONE)
    p.put(b & ~R.shift(b, 0, -1) & p.rect(0, 10, 17, 17), MIST)
    return rounded(p, 2, 2, 15, 12)


def em_wave(p):
    m = text_mask(p, "Hi", 3, 3, bold=True)
    p.put(R.dilate(m) & ~m & rounded(p, 2, 2, 15, 12), MIST)
    p.put(m, LEAF_R[4])
    p.put(p.px(15, 4) | p.px(15, 5) | p.px(15, 7), GOLD)


def em_heart(p):
    h = p.ell(6.5, 6, 2.6, 2.6) | p.ell(10.5, 6, 2.6, 2.6) | p.poly([(4, 6.8), (13, 6.8), (8.5, 11.5)])
    p.seg(h, RED_R, top=1, bottom=1, back=1)
    p.put(p.px(6, 5), WHITE)


def em_laugh(p):
    face = p.ell(8.5, 7, 4.8, 4.8)
    p.seg(face, GOLD_R, top=1, bottom=1, back=1)
    p.put(p.line((5.5, 5.5), (7.2, 6)) | p.line((11.5, 5.5), (9.8, 6)), INK)
    mouth = p.ell(8.5, 8.8, 2.6, 1.6) & p.rect(0, 8, 17, 17)
    p.put(mouth, EMBER_D)
    p.put(p.rect(7, 8, 10, 8), WHITE)


def em_cheer(p):
    star = p.poly([(8.5, 2), (10, 5.5), (13.8, 5.7), (10.9, 8.2), (11.9, 11.8), (8.5, 9.8),
                   (5.1, 11.8), (6.1, 8.2), (3.2, 5.7), (7, 5.5)])
    p.seg(star, GOLD_R, top=1, bottom=1, back=0)
    p.put(p.px(8, 6) | p.px(8, 7), WHITE)


def em_thumbs(p):
    fist = p.rect(6, 6, 11, 11)
    thumb = p.cap((7.5, 6.5), (8.5, 2.5), 1.2)
    cuff = p.rect(4, 6, 5, 11)
    p.seg(fist | thumb, ramp(GOLD_D, hx("e2a77f"), hx("f6d2b4"), CREAM), top=1, bottom=1, back=0)
    p.put(cuff, BLUE_R[4])
    for y in (8, 10):
        p.put(p.rect(8, y, 10, y), hx("b87452"))


def em_question(p):
    m = text_mask(p, "?", 6, 3, bold=True)
    p.put(R.dilate(m) & ~m & rounded(p, 2, 2, 15, 12), MIST)
    p.put(m, BLUE_R[4])


def em_alert(p):
    m = text_mask(p, "!", 6, 3, bold=True)
    p.put(R.dilate(m) & ~m & rounded(p, 2, 2, 15, 12), hx("f5d0b8"))
    p.put(m, RED)


def em_sad(p):
    face = p.ell(8.5, 7, 4.8, 4.8)
    p.seg(face, BLUE_R, top=1, bottom=1, back=1)
    p.put(p.px(6.5, 5.5) | p.px(10.5, 5.5), INK)
    p.put(p.line((6.5, 9.8), (10.5, 9.8)) | p.px(6, 10.5) | p.px(11, 10.5), INK)
    p.put(p.px(6.5, 7) | p.px(6.5, 8), AQUA)


def em_angry(p):
    face = p.ell(8.5, 7, 4.8, 4.8)
    p.seg(face, RED_R, top=1, bottom=1, back=1)
    p.put(p.line((5.5, 4.8), (7.5, 5.8)) | p.line((11.5, 4.8), (9.5, 5.8)), INK)
    p.put(p.px(7, 6.5) | p.px(10, 6.5), INK)
    p.put(p.line((6.5, 9.5), (10.5, 9.5)), INK)


def em_sleepy(p):
    inner = rounded(p, 2, 2, 15, 12)
    big = text_mask(p, "Z", 9, 2, bold=True)
    small = text_mask(p, "z", 3, 5)
    p.put(big & inner, PLUM)
    p.put(small & inner, MAUVE)


def em_sit(p):
    # a little stool
    p.seg(p.rect(5, 6, 12, 7), ramp(GOLD_D, hx("7a4c36"), hx("a8704a"), CREAM), top=1, bottom=1, back=0)
    p.put(p.line((6, 8), (5, 11)) | p.line((11, 8), (12, 11)), hx("4a2f2a"))


def em_lean(p):
    # a wall and a slanted figure
    p.put(p.rect(4, 3, 5, 11), MAUVE)
    body = p.cap((7, 4), (10, 11), 1.3)
    p.seg(body, BLUE_R, top=1, bottom=1, back=0)
    p.put(p.ell(7, 3.5, 1.5, 1.5), hx("e2a77f"))


def em_dance(p):
    for x, y, c in ((5, 9, PLUM), (11, 5, BLUE_R[4])):
        m = p.ell(x, y, 1.4, 1.2) | p.line((x + 1, y), (x + 1, y - 4)) | p.line((x + 1, y - 4), (x + 3, y - 3))
        p.put(m, c)


def em_photo(p):
    cam = p.rect(4, 5, 13, 11) | p.rect(6, 4, 8, 4)
    p.seg(cam, ramp(INK, hx("3d4456"), hx("7a8497"), hx("b9c2cf")), top=1, bottom=1, back=0)
    p.put(p.ell(8.5, 8, 2.0, 2.0), AQUA)
    p.put(p.px(12, 6), GOLD)


EMOTE_ART = [("wave", em_wave), ("heart", em_heart), ("laugh", em_laugh), ("cheer", em_cheer),
             ("thumbs", em_thumbs), ("question", em_question), ("alert", em_alert), ("sad", em_sad),
             ("angry", em_angry), ("sleepy", em_sleepy),
             # round 3: emotes that pose the body (sit, lean, dance) and the group photo
             ("sit", em_sit), ("lean", em_lean), ("dance", em_dance), ("photo", em_photo)]


def emote(fn):
    p = Painter(EMOTE_CELL, EMOTE_CELL)
    inner = _bubble(p)
    q = Painter(EMOTE_CELL, EMOTE_CELL)
    fn(q)
    keep = q.rgba[..., 3] > 0
    keep &= R.dilate(inner)
    p.rgba[keep] = q.rgba[keep]
    return p.rgba


def chat_bubble():
    """12x12 9-slice chat bubble body (margins 4)."""
    p = Painter(12, 12)
    b = rounded(p, 1, 1, 10, 10)
    p.put(R.dilate(b) & ~b, INK)
    p.put(b, BONE)
    p.put(p.rect(2, 10, 9, 10), MIST)
    for (x, y) in ((0, 0), (11, 0), (0, 11), (11, 11)):
        p.rgba[y, x] = 0
    return p.rgba


def chat_tail():
    """7x5 tail drawn under the bubble, centred."""
    p = Painter(7, 5)
    t = p.poly([(1, 0), (6, 0), (3.5, 4.6)])
    p.put(R.dilate(t) & ~t & p.rect(0, 1, 6, 4), INK)
    p.put(t, BONE)
    p.put(p.px(3, 3), MIST)
    return p.rgba


def wheel_slot(active):
    """24x24 emote-wheel socket."""
    p = Painter(24, 24)
    b = p.ell(12, 12, 11, 11)
    p.put(R.dilate(b) & ~b & p.rect(0, 0, 23, 23), INK)
    p.put(b, hx("191325") if not active else DUSK)
    ring = b & ~R.erode(b)
    p.put(ring, AMBER if active else PLUM)
    if active:
        p.put(ring & ~R.shift(ring, 0, 1), CREAM)
    return p.rgba


# ---------------------------------------------------------------------------
# Front-end
# ---------------------------------------------------------------------------

def card(selected):
    """24x24 9-slice save-slot card (margins 6)."""
    p = Painter(24, 24)
    b = rounded(p, 1, 1, 22, 22)
    p.put(R.dilate(b) & ~b, INK)
    p.put(b, hx("1d1729") if not selected else DUSK)
    edge = b & ~R.erode(b)
    p.put(edge, GOLD if selected else PLUM)
    p.put(edge & ~R.shift(edge, 0, 1), CREAM if selected else MAUVE)
    if selected:
        for (x, y) in ((3, 3), (20, 3), (3, 20), (20, 20)):
            p.put(p.px(x, y), AMBER)
    for (x, y) in ((0, 0), (23, 0), (0, 23), (23, 23)):
        p.rgba[y, x] = 0
    return p.rgba


def title_emblem():
    """48x40 emblem above the title: a hanging lantern between two moss-hung crystal shards."""
    p = Painter(48, 40)
    # shards
    for (x, lean) in ((9, -1), (39, 1)):
        s = p.poly([(x - 4, 38), (x + 4, 38), (x + 2 + lean * 2, 14), (x + lean * 3, 6),
                    (x - 2 + lean * 2, 14)])
        p.seg(s, TEAL_R, top=1, bottom=1, back=1, back_dir=-lean)
        p.put(p.line((x + lean, 12), (x + lean * 2, 30)) & s, AQUA)
        moss = p.ell(x, 37, 5, 2.5)
        p.seg(moss, LEAF_R, top=1, bottom=0, back=0)
    # chain + lantern
    p.put(p.rect(23, 0, 24, 7), STEEL_D)
    for y in (1, 4):
        p.put(p.px(23, y) | p.px(24, y + 1), STEEL_L)
    cap = p.poly([(17, 13), (31, 13), (27, 8), (21, 8)])
    p.seg(cap, GOLD_R, top=1, bottom=0, back=1)
    glass = p.rect(18, 14, 29, 28)
    p.put(R.dilate(glass) & ~glass, INK)
    p.put(glass, AMBER)
    p.put(p.ell(23.5, 22, 4.5, 6), CREAM)
    p.put(p.ell(23.5, 23, 2, 3), WHITE)
    for x in (18, 29):
        p.put(p.rect(x, 14, x, 28), GOLD_D)
    p.put(p.rect(23, 14, 24, 28) & ~p.ell(23.5, 22, 4.5, 6), GOLD)
    base = p.rect(16, 29, 31, 31)
    p.seg(base, GOLD_R, top=1, bottom=1, back=1)
    p.put(p.rect(21, 32, 26, 33), GOLD_D)
    return p.rgba


def divider():
    """64x5 ornamental rule under the title."""
    p = Painter(64, 5)
    line = p.rect(2, 2, 61, 2)
    p.put(line, GOLD_D)
    p.put(p.rect(10, 2, 53, 2), GOLD)
    d = p.poly([(32, 0), (34.5, 2.5), (32, 5), (29.5, 2.5)])
    p.put(R.dilate(d) & ~d & p.rect(0, 0, 63, 4), INK)
    p.put(d, AMBER)
    for x in (2, 61):
        p.put(p.px(x, 1) | p.px(x, 3), GOLD_D)
    return p.rgba


def build(out_root):
    d = os.path.join(out_root, "ui")
    os.makedirs(d, exist_ok=True)

    def save(name, rgba):
        Image.fromarray(rgba, "RGBA").save(os.path.join(d, name + ".png"))

    meta = {"note": "Front-end / HUD art (tools/artgen/frontend_art.py). Read by nodes/theme.rs."}
    save("keycap", keycap())
    meta["keycap"] = {"path": "res://assets/ui/keycap.png", "margins": [4, 4, 4, 5],
                      "note": "key label drawn by the engine with the 5x7 font, dark ink"}

    pad = np.zeros((PAD_CELL, PAD_CELL * len(PAD_GLYPHS), 4), dtype=np.uint8)
    for i, (key, label, kind, rm) in enumerate(PAD_GLYPHS):
        pad[:, i * PAD_CELL:(i + 1) * PAD_CELL] = pad_glyph(label, kind, rm)
    Image.fromarray(pad, "RGBA").save(os.path.join(d, "pad_glyphs.png"))
    meta["pad_glyphs"] = {"path": "res://assets/ui/pad_glyphs.png", "cell": [PAD_CELL, PAD_CELL],
                          "order": [k for k, *_ in PAD_GLYPHS]}

    singles = {
        "hud_portrait": hud_portrait(), "hud_portrait_back": hud_portrait_back(),
        "level_badge": level_badge(), "hud_plate": hud_plate(), "ability_slot": ability_slot(),
        "cooldown_mask": cooldown_mask(), "status_frame": status_frame(),
        "chat_bubble": chat_bubble(), "chat_tail": chat_tail(),
        "wheel_slot": wheel_slot(False), "wheel_slot_active": wheel_slot(True),
        "card": card(False), "card_selected": card(True),
        "title_emblem": title_emblem(), "title_divider": divider(),
    }
    for k, v in singles.items():
        save(k, v)
    meta["singles"] = {k: {"path": f"res://assets/ui/{k}.png", "size": [v.shape[1], v.shape[0]]}
                       for k, v in singles.items()}
    meta["nine_slice"] = {
        "level_badge": {"path": "res://assets/ui/level_badge.png", "margins": [4, 4, 4, 4]},
        "hud_plate": {"path": "res://assets/ui/hud_plate.png", "margins": [6, 6, 6, 6]},
        "chat_bubble": {"path": "res://assets/ui/chat_bubble.png", "margins": [4, 4, 4, 4]},
        "card": {"path": "res://assets/ui/card.png", "margins": [6, 6, 6, 6]},
        "card_selected": {"path": "res://assets/ui/card_selected.png", "margins": [6, 6, 6, 6]},
    }

    icons = np.zeros((10, 10 * len(HUD_ICONS), 4), dtype=np.uint8)
    for i, (_, fn) in enumerate(HUD_ICONS):
        icons[:, i * 10:(i + 1) * 10] = _icon(fn)
    Image.fromarray(icons, "RGBA").save(os.path.join(d, "hud_icons.png"))
    meta["hud_icons"] = {"path": "res://assets/ui/hud_icons.png", "cell": [10, 10],
                         "order": [k for k, _ in HUD_ICONS]}

    em = np.zeros((EMOTE_CELL, EMOTE_CELL * len(EMOTE_ART), 4), dtype=np.uint8)
    for i, (_, fn) in enumerate(EMOTE_ART):
        em[:, i * EMOTE_CELL:(i + 1) * EMOTE_CELL] = emote(fn)
    Image.fromarray(em, "RGBA").save(os.path.join(d, "emotes.png"))
    meta["emotes"] = {"path": "res://assets/ui/emotes.png", "cell": [EMOTE_CELL, EMOTE_CELL],
                      "anchor": [8, 17], "order": [k for k, _ in EMOTE_ART],
                      "note": "index = emote id (crates/client/src/logic/social.rs EMOTES)"}
    with open(os.path.join(d, "frontend.json"), "w") as f:
        json.dump(meta, f, indent=2)
