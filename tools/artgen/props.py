"""World props: chest, checkpoint shrine, gate, breakables, spikes, moving platform,
world drops (coin/potions), merchant NPC, signpost. Writes props/*.png + props.json."""
from __future__ import annotations

import json
import math
import os

import numpy as np
from PIL import Image

import artkit
import layout
import raster as R
import redraw
from painter import Painter, ramp
from palette import *  # noqa: F401,F403

WOOD_R = ramp(WOOD_D, WOOD_D, WOOD, WOOD_L, hx("c99064"))
GOLD_R = ramp(GOLD_D, GOLD_D, GOLD, GOLD_L, CREAM)
STONE_R = ramp(STONE_D, STONE, STONE_L, STONE_LL, MIST)
STEEL_R = ramp(STEEL_D, STEEL_D, STEEL, STEEL_L, WHITE)
MOSS_R = ramp(MOSS_D, MOSS, LEAF, LIME, SPRING)
FLAME_R = ramp(RUST, ORANGE, AMBER, CREAM, WHITE)
TEALF_R = ramp(TEAL_D, TEAL, CYAN, AQUA, WHITE)
CLAY_R = ramp(EMBER_D, hx("7a3a32"), hx("a8583e"), hx("d08a5a"), CREAM)
CLOTH_R = ramp(NIGHT, DUSK, PLUM, MAUVE, LILAC)


def chest(open_t=0.0, glow=0.0):
    p = Painter(32, 32)
    x0, x1 = 8, 24
    base = p.rect(x0, 20, x1, 30)
    p.seg(base, WOOD_R, top=0, bottom=1, back=1,
          details=[(p.line((x0, 25), (x1, 25)), 2), (p.rect(x0, 20, x0 + 1, 30) | p.rect(x1 - 1, 20, x1, 30), 4)])
    p.seg(p.rect(x0, 20, x1, 21), GOLD_R, top=0, bottom=0, back=0)
    for x in (x0 + 3, x1 - 3):
        p.seg(p.rect(x - 1, 20, x, 30), GOLD_R, top=0, bottom=0, back=0, outline=False)
    if glow:
        for k, x in enumerate((x0 + 3, x0 + 7, x0 + 10, x0 + 13)):
            top = 20 - (7 + 5 * R.hash01(k, 61)) * glow
            for y in range(int(top), 20):
                a = int(200 * glow * (y - top) / (20 - top))
                if p.rgba[y, x, 3] == 0:
                    p.rgba[y, x] = (245, 210, 122, max(40, a))
        p.put(p.rect(x0 + 2, 19, x1 - 2, 20), CREAM)
        for k in range(3):
            sx, sy = x0 + 3 + 5 * k + int(glow * 2), int(15 - 7 * glow + k * 2)
            p.put(p.px(sx, sy), WHITE)
    # lid: rotates up/back about the rear hinge
    ang = -open_t * 60
    hinge = (float(x0), 20.0)

    def rp(x, y):
        a = math.radians(ang)
        dx, dy = x - hinge[0], y - hinge[1]
        return (hinge[0] + dx * math.cos(a) - dy * math.sin(a), hinge[1] + dx * math.sin(a) + dy * math.cos(a))
    lid = p.poly([rp(x0, 20), rp(x0, 16), rp(x0 + 3, 14), rp(x1 - 3, 14), rp(x1, 16), rp(x1, 20)])
    band = p.poly([rp(x0, 18.5), rp(x1, 18.5), rp(x1, 20), rp(x0, 20)]) & lid
    p.seg(lid, WOOD_R, top=1, bottom=0, back=1, details=[(band, 3)])
    lock = p.ell(*rp((x0 + x1) / 2, 19.5), 1.8, 2.0)
    if open_t < 0.5:
        p.seg(lock, GOLD_R, top=1, bottom=1, back=0)
        p.put(p.px(*rp((x0 + x1) / 2, 20)), INK)
    return p.rgba


def shrine(active=False, f=0):
    p = Painter(32, 48)
    base = p.poly([(5, 47), (6, 43), (26, 43), (27, 47)])
    p.seg(base, STONE_R, top=1, bottom=1, back=1)
    pillar = p.rect(11, 22, 20, 43)
    p.seg(pillar, STONE_R, top=1, bottom=0, back=1,
          details=[(p.line((11, 30), (20, 30)) | p.line((11, 37), (20, 37)), 2)])
    rune = p.line((15, 25), (15, 28)) | p.line((14, 26), (16, 26)) | p.line((15, 32), (16, 34)) | p.line((14, 39), (17, 39))
    p.put(rune, AQUA if active else STONE_D)
    if active:
        p.put(R.dilate(rune) & ~rune & pillar, TEAL)
    bowl = p.poly([(7, 18), (25, 18), (22, 23), (10, 23)])
    p.seg(bowl, GOLD_R, top=1, bottom=1, back=1, details=[(p.line((8, 19), (24, 19)), 5)])
    moss = (p.ell(9, 43, 3, 1.2) | p.ell(22, 22, 2, 1)) & (p.rgba[..., 3] > 0)
    p.put(moss, LEAF)
    if active:
        fl = [0.0, 0.6, 1.0, 0.4, -0.3, 0.2][f % 6]
        h = 9 + fl
        outer = p.poly([(10, 18), (16 + fl, 18 - h), (22, 18)]) | p.ell(16, 16, 5, 3)
        inner = p.poly([(13, 18), (16 - fl * 0.5, 18 - h * 0.6), (19, 18)]) | p.ell(16, 16.5, 3, 2)
        glow = p.ell(16, 13, 11, 10) & (p.rgba[..., 3] == 0) & ~outer
        p.put(glow & ~p.ell(16, 13, 8.5, 7.5), (143, 240, 224, 40))
        p.put(glow & p.ell(16, 13, 8.5, 7.5), (143, 240, 224, 70))
        p.seg(outer, TEALF_R, top=0, bottom=0, back=0, outline=False, details=[(outer, 4)])
        p.put(inner, AQUA)
        p.put(p.ell(16, 16.5, 1.5, 1.2), WHITE)
        for k in range(2):
            sy = 6 - ((f + k * 3) % 6) * 1.2
            p.put(p.px(13 + k * 6 + (f % 2), sy + 4), AQUA)
    else:
        p.put(p.ell(16, 17.5, 4.5, 1.2), STONE_D)
        p.put(p.px(15, 17) | p.px(17, 17), hx("4a4258"))
    return p.rgba


def gate(open_t=0.0):
    p = Painter(32, 48)
    arch = p.rect(0, 2, 31, 47) & ~p.poly([(5, 47), (5, 12), (8, 7), (16, 5), (24, 7), (27, 12), (27, 47)])
    stones = np.zeros((48, 32), bool)
    for y in range(4, 48, 6):
        stones |= p.line((0, y), (5, y)) | p.line((27, y), (31, y))
    p.seg(arch, STONE_R, top=1, bottom=0, back=1, details=[(stones, 2)])
    keystone = p.poly([(13, 2), (19, 2), (18, 7), (14, 7)])
    p.seg(keystone, STONE_R, top=1, bottom=1, back=1, details=[(p.px(16, 4), 6)])
    # portcullis: rises by open_t
    off = int(round(open_t * 36))
    bars = np.zeros((48, 32), bool)
    for x in range(7, 26, 4):
        bars |= p.rect(x, 7 - off, x + 1, 46 - off)
    for y in (14, 24, 34):
        bars |= p.rect(6, y - off, 26, y + 1 - off)
    opening = p.poly([(5, 47), (5, 12), (8, 7), (16, 5), (24, 7), (27, 12), (27, 47)])
    bars &= opening
    tips = np.zeros((48, 32), bool)
    for x in range(7, 26, 4):
        tips |= p.poly([(x - 0.5, 46.5 - off), (x + 2.5, 46.5 - off), (x + 1, 48.5 - off)])
    tips &= opening
    dark = opening & ~R.dilate(bars | tips)
    p.put(opening, NIGHT)
    p.seg(bars | tips, STEEL_R, top=0, bottom=0, back=1, details=[])
    return p.rgba


def pot(broken=0):
    p = Painter(32, 32)
    if broken == 0:
        body = p.ell(16, 25, 6, 5.5) | p.rect(13, 17, 18, 20)
        rim = p.rect(12, 16, 19, 17)
        p.seg(body, CLAY_R, top=1, bottom=2, back=1, details=[(p.line((10, 24), (22, 24)), 3)])
        p.seg(rim, CLAY_R, top=1, bottom=1, back=0)
        p.put(p.px(13, 22) | p.px(13, 23), CREAM)
        return p.rgba
    return _debris(p, broken, CLAY_R, 31)


def crate(broken=0):
    p = Painter(32, 32)
    if broken == 0:
        box = p.rect(8, 16, 23, 30)
        p.seg(box, WOOD_R, top=1, bottom=1, back=1,
              details=[(p.line((8, 16), (23, 30)) | p.line((8, 30), (23, 16)), 3),
                       (p.rect(8, 16, 23, 17) | p.rect(8, 29, 23, 30) | p.rect(8, 16, 9, 30) | p.rect(22, 16, 23, 30), 5)])
        p.put(p.px(10, 18) | p.px(21, 18) | p.px(10, 28) | p.px(21, 28), STEEL_L)
        return p.rgba
    return _debris(p, broken, WOOD_R, 47)


def _debris(p, f, rp_, seed):
    """f = 1..5 burst frames"""
    t = f / 5
    for k in range(7):
        a = math.pi * (1.05 + 0.9 * R.hash01(k, seed))
        sp = 6 + 10 * R.hash01(k, seed + 1)
        x = min(27.0, max(4.0, 16 + math.cos(a) * sp * t * 1.4))
        y = 24 + math.sin(a) * sp * t * 1.6 + 30 * t * t
        y = min(y, 30)
        r = 1.2 + R.hash01(k, seed + 2) * 1.4
        rot = t * 3 + k
        shard = p.poly([(x - r, y), (x + r * math.cos(rot), y - r * math.sin(rot)), (x + r, y + r * 0.6)])
        if f < 5 or k % 2 == 0:
            p.seg(shard, rp_, top=1, bottom=0, back=0)
    if f <= 2:
        dust = p.ell(16, 26, 6 + f * 3, 3 + f)
        p.put(dust & (p.rgba[..., 3] == 0), (200, 188, 207, 150 - f * 40))
    return p.rgba


def spikes(t=1.0, f=0):
    """t: 1 = fully out, 0 = retracted. Floor spikes, 16x16."""
    p = Painter(16, 16)
    base = p.rect(0, 13, 15, 15)
    p.seg(base, STONE_R, top=1, bottom=0, back=0, outline=True)
    h = 10 * t
    if h > 0.5:
        m = np.zeros((16, 16), bool)
        for x in (2, 6, 10, 14):
            m |= p.poly([(x - 2, 13.5), (x, 13.5 - h), (x + 2, 13.5)])
        p.seg(m, STEEL_R, top=0, bottom=0, back=1, front=1, details=[])
        tips = np.zeros((16, 16), bool)
        for x in (2, 6, 10, 14):
            tips |= p.px(x, 13.5 - h + 0.5)
        p.put(tips & m, RED if t > 0.9 else STEEL_L)
    return p.rgba


def moving_platform(f=0):
    p = Painter(48, 16)
    slab = p.rect(1, 3, 46, 9)
    p.seg(slab, STONE_R, top=1, bottom=1, back=1,
          details=[(p.line((16, 3), (16, 9)) | p.line((32, 3), (32, 9)), 2)])
    p.put(p.rect(2, 3, 45, 3) & ~(p.line((16, 3), (16, 9)) | p.line((32, 3), (32, 9))), LEAF)
    for x in (8, 24, 40):
        p.put(p.px(x, 6) | p.px(x + 1, 6), AQUA if (x // 8 + f) % 2 else TEAL)
    gem = p.poly([(22, 10), (26, 10), (24, 14)])
    p.seg(gem, TEALF_R, top=1, bottom=0, back=0)
    if f % 2:
        p.put(p.px(24, 11), WHITE)
    return p.rgba


def coin_spin(f):
    p = Painter(16, 16)
    w = [5.0, 3.8, 1.6, 0.8, 1.6, 3.8][f]
    m = p.ell(8, 8, w, 5.5)
    p.seg(m, GOLD_R, top=1, bottom=1, back=1, front=1 if w > 2 else 0,
          details=[(p.ell(8, 8, max(0.1, w - 2.2), 3.4) & ~p.ell(8, 8, max(0.1, w - 3.2), 2.4), 3)])
    if f == 0:
        p.put(p.px(6, 5) | p.px(6, 6), CREAM)
    return p.rgba


def potion_drop(kind, f):
    cols = {"health": (RUST, RED, hx("ee8a6e")), "mana": (hx("1e2f5a"), hx("3f6fb0"), hx("78a6da")),
            "swift": (MOSS, LEAF, LIME)}[kind]
    p = Painter(16, 16)
    dy = [0, -1, -1, 0][f]
    p.seg(p.rect(7, 3 + dy, 9, 4 + dy), WOOD_R)
    b = p.ell(8, 10.5 + dy, 4.3, 3.6)
    p.seg(b, ramp(LILAC, MIST, hx("dfe9f0"), WHITE))
    liquid = b & p.rect(0, 9 + dy, 15, 15) & R.erode(b)
    p.put(liquid, cols[1])
    p.put(liquid & p.rect(0, 12 + dy, 15, 15), cols[0])
    p.put(p.rect(6, 5 + dy, 9, 6 + dy), MIST)
    if f in (1, 2):
        p.put(p.px(6, 8 + dy), WHITE)
    if f == 2:
        p.put(p.px(12, 4 + dy) | p.px(13, 3 + dy) | p.px(12, 2 + dy) | p.px(11, 3 + dy), CREAM)
    return p.rgba


def merchant(f):
    """48x48 NPC: a hooded moth-folk merchant with an enormous backpack + lantern."""
    p = Painter(48, 48)
    bob = [0, 0, 1, 1][f]
    sway = [0, 1, 1, 0][f]
    # backpack (behind)
    pack = p.rect(8, 14 + bob, 21, 36 + bob)
    p.seg(pack, WOOD_R, top=1, bottom=1, back=1,
          details=[(p.line((8, 22 + bob), (21, 22 + bob)) | p.line((8, 30 + bob), (21, 30 + bob)), 2)])
    roll = p.ell(14.5, 12.5 + bob, 7.5, 2.6)
    p.seg(roll, CLOTH_R, top=1, bottom=1, back=1, details=[(p.line((10, 12 + bob), (19, 12 + bob)), 3)])
    pans = p.ell(7, 27 + bob, 2.4, 2.4)
    p.seg(pans, STEEL_R, top=1, bottom=1, back=1)
    p.seg(p.rect(18, 17 + bob, 21, 19 + bob), GOLD_R)
    # legs
    for x, ramp_ in ((22, CLOTH_R), (27, CLOTH_R)):
        p.seg(p.rect(x, 38, x + 3, 45), ramp_, top=0, bottom=1, back=1)
        p.seg(p.ell(x + 2.5, 45.5, 2.6, 1.2) & p.rect(0, 0, 47, 46), WOOD_R)
    # robe
    robe = p.poly([(19, 20 + bob), (31, 20 + bob), (34, 40), (18, 40)])
    p.seg(robe, ramp(hx("1e2f5a"), hx("2b4785"), hx("3f6fb0"), hx("78a6da"), hx("c4dcf5")), top=1, bottom=1, back=1,
          details=[(p.line((26, 22 + bob), (27, 40)), 2), (p.rect(19, 30, 34, 31), 5)])
    p.put(p.px(26, 30) | p.px(27, 30), GOLD_L)
    # head: hood + moth face (fuzzy, big eyes)
    hood = p.ell(26.5, 14 + bob, 7, 6.6)
    face = p.ell(29, 15.5 + bob, 4.2, 3.6)
    p.seg(hood, ramp(hx("1e2f5a"), hx("2b4785"), hx("3f6fb0"), hx("78a6da"), hx("c4dcf5")), top=1, bottom=1, back=1)
    p.seg(face, ramp(MAUVE, LILAC, MIST, BONE, WHITE), top=1, bottom=1, back=1, outline=False)
    blink = f == 3
    for ex in (28, 31):
        if blink:
            p.put(p.line((ex - 0.6, 15 + bob), (ex + 0.6, 15 + bob)), INK)
        else:
            p.put(p.rect(ex - 0.6, 14 + bob, ex + 0.4, 15 + bob), INK)
            p.put(p.px(ex, 14 + bob), WHITE)
    # antennae poking out of the hood
    for k, (bx, tx) in enumerate(((25, 30 + sway), (27, 34 + sway))):
        p.put(p.line((bx, 8 + bob), (tx, 3 + bob)), LILAC if k else MAUVE)
        p.put(p.px(tx, 3 + bob) | p.px(tx + 1, 3 + bob), MIST)
    # arm holding a lantern on a staff
    staff = p.line((36, 22 + bob), (36, 45))
    p.put(staff, WOOD)
    p.put(p.line((37, 22 + bob), (37, 45)), WOOD_D)
    hand = p.ell(34.5, 28 + bob, 1.8, 1.8)
    p.seg(hand, ramp(MAUVE, LILAC, MIST, BONE, WHITE))
    lx, ly = 40 + sway, 23 + bob
    p.put(p.line((37, 20 + bob), (lx, 19 + bob)), WOOD_D)
    glow = p.ell(lx, ly, 6, 6) & (p.rgba[..., 3] == 0)
    p.put(glow, (245, 196, 90, 50))
    cage = p.rect(lx - 2, ly - 2, lx + 2, ly + 3)
    p.seg(cage, GOLD_R, top=0, bottom=0, back=0, details=[(p.rect(lx - 1, ly - 1, lx + 1, ly + 2), 6)])
    p.put(p.px(lx, ly) | p.px(lx, ly + 1), AMBER if f % 2 else CREAM)
    return p.rgba


def signpost():
    p = Painter(32, 32)
    post = p.rect(14, 10, 17, 31)
    p.seg(post, WOOD_R, top=0, bottom=0, back=1)
    board = p.poly([(5, 8), (24, 8), (28, 12.5), (24, 17), (5, 17)])
    p.seg(board, WOOD_R, top=1, bottom=1, back=1,
          details=[(p.line((8, 11), (21, 11)) | p.line((8, 14), (18, 14)), 2)])
    p.put(p.px(7, 10) | p.px(7, 15), STEEL_L)
    p.put(p.ell(14, 30, 4, 1.4) & p.rect(0, 28, 31, 31) & (p.rgba[..., 3] == 0), LEAF)
    p.put(p.px(12, 29) | p.px(18, 28) | p.px(19, 29), LIME)
    return p.rgba


def lever(t=0.0):
    """Floor lever / switch, 16x16. t: 0 = off (handle tilted left), 1 = on (tilted right)."""
    p = Painter(16, 16)
    ang = math.radians(-45 + 90 * t)
    bx, by = 8, 11
    tx, ty = bx + 6 * math.sin(ang), by - 6 * math.cos(ang)
    handle = p.cap((bx, by), (tx, ty), 0.8)
    p.seg(handle, STEEL_R, top=0, bottom=0, back=1, details=[])
    knob = p.ell(tx, ty, 1.5, 1.5)
    p.seg(knob, TEALF_R if t > 0.5 else CLAY_R, top=1, bottom=0, back=0)
    base = p.rect(3, 11, 12, 13)
    p.seg(base, STONE_R, top=1, bottom=0, back=0, details=[(p.px(5, 12) | p.px(10, 12), 2)])
    return p.rgba


def _sheet(rows, cw, ch):
    cols = max(len(r) for _, r in rows)
    out = np.zeros((len(rows) * ch, cols * cw, 4), dtype=np.uint8)
    for ri, (_, frames) in enumerate(rows):
        for ci, fr in enumerate(frames):
            out[ri * ch:(ri + 1) * ch, ci * cw:(ci + 1) * cw] = fr
    return out, cols


PROPS = {
    "chest": dict(cell=(32, 32), anchor=[16, 31], collision=[6, 12, 20, 19], rows=lambda: [
        ("closed", [chest(0)], 1, False),
        ("opening", [chest(0.25, 0.2), chest(0.55, 0.6), chest(0.85, 1.0), chest(1.0, 0.7)], 12, False),
        ("open", [chest(1.0, 0.0)], 1, False)]),
    "checkpoint_shrine": dict(cell=(32, 48), anchor=[16, 47], collision=None, rows=lambda: [
        ("inactive", [shrine(False)], 1, False),
        ("active", [shrine(True, f) for f in range(6)], 10, True)]),
    "gate": dict(cell=(32, 48), anchor=[16, 47], collision=[5, 5, 22, 42], rows=lambda: [
        ("closed", [gate(0.0)], 1, False),
        ("opening", [gate(t) for t in (0.1, 0.3, 0.55, 0.8, 1.0)], 10, False),
        ("open", [gate(1.0)], 1, False)]),
    "breakables": dict(cell=(32, 32), anchor=[16, 31], collision={"pot": [10, 16, 12, 15], "crate": [8, 16, 16, 15]},
                       rows=lambda: [
        ("pot", [pot(0)], 1, False), ("pot_break", [pot(f) for f in range(1, 6)], 14, False),
        ("crate", [crate(0)], 1, False), ("crate_break", [crate(f) for f in range(1, 6)], 14, False)]),
    "spikes": dict(cell=(16, 16), anchor=[8, 15], collision=[0, 6, 16, 10], rows=lambda: [
        ("static", [spikes(1.0)], 1, False),
        ("retract_cycle", [spikes(t) for t in (1.0, 0.6, 0.2, 0.0, 0.0, 0.5)], 8, True)],
        note="floor spikes; rotate the node for wall/ceiling. Damage only while t>=0.6 (frames 0-1 of cycle)."),
    "moving_platform": dict(cell=(48, 16), anchor=[24, 3], collision=[1, 3, 46, 6], rows=lambda: [
        ("idle", [moving_platform(f) for f in range(2)], 4, True)],
        note="solid or one-way; anchor = top surface centre"),
    "coin_drop": dict(cell=(16, 16), anchor=[8, 13], collision=[3, 3, 10, 11], rows=lambda: [
        ("spin", [coin_spin(f) for f in range(6)], 12, True)]),
    "potion_drop": dict(cell=(16, 16), anchor=[8, 14], collision=[4, 4, 9, 11], rows=lambda: [
        (k, [potion_drop(k, f) for f in range(4)], 6, True) for k in ("health", "mana", "swift")]),
    "merchant": dict(cell=(48, 48), anchor=[24, 46], collision=None, rows=lambda: [
        ("idle", [merchant(f) for f in range(4)], 4, True)],
        note="NPC 'Pell the Wandering Moth' - talk/shop trigger"),
    "signpost": dict(cell=(32, 32), anchor=[16, 31], collision=None, rows=lambda: [
        ("idle", [signpost()], 1, False)]),
    "lever": dict(cell=(16, 16), anchor=[8, 14], collision=None, rows=lambda: [
        ("off", [lever(0.0)], 1, False),
        ("pull", [lever(t) for t in (0.3, 0.65, 1.0)], 12, False),
        ("on", [lever(1.0)], 1, False)],
        note="floor switch that opens gates; interact (up) or strike it"),
}

import econ_art as _econ  # noqa: E402
PROPS.update(_econ.PROPS)
import world2_art as _w2  # noqa: E402
PROPS.update(_w2.PROPS)
import prof_art as _prof  # noqa: E402
PROPS.update(_prof.PROPS)
import coop_art as _coop  # noqa: E402
PROPS.update(_coop.PROPS)
import gale_art as _gale  # noqa: E402
PROPS.update(_gale.PROPS)
import trials_art as _trials  # noqa: E402
PROPS.update(_trials.PROPS)
import lodgings_art as _lodgings  # noqa: E402
PROPS.update(_lodgings.PROPS)


def _legacy(key, spec):
    rows = spec["rows"]()
    entry = {"sheet": f"res://assets/props/{key}.png", "cell": list(spec["cell"]),
             "columns": max(len(fr) for _, fr, _, _ in rows), "anchor": spec["anchor"],
             "collision": spec["collision"],
             "animations": {n: {"row": i, "frames": len(fr), "fps": fps, "loop": loop}
                            for i, (n, fr, fps, loop) in enumerate(rows)}}
    if "note" in spec:
        entry["note"] = spec["note"]
    return artkit.sheet_for(entry, {n: fr for n, fr, _, _ in rows}), entry


def build(out_root):
    d = os.path.join(out_root, "props")
    os.makedirs(d, exist_ok=True)
    new, frozen = redraw.tables()["PROPS"], layout.load()["props"]
    meta = {}
    for key in dict.fromkeys([*frozen, *PROPS]):
        if key in new:
            entry = dict(frozen[key])
            sheet = artkit.sheet_for(entry, new[key]())
        elif key in PROPS:
            sheet, entry = _legacy(key, PROPS[key])
        else:
            continue            # drawn elsewhere (dressing_mirror: cos_catalog.py)
        Image.fromarray(sheet, "RGBA").save(os.path.join(d, f"{key}.png"))
        meta[key] = entry
    with open(os.path.join(d, "props.json"), "w") as f:
        json.dump(meta, f, indent=2)
