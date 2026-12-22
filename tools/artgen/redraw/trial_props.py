"""Lantern Trials room props: the bell, the vault's pressure plate, the crossing's lantern and its altar.

One family with the Trial Gate (hub_furniture.py): violet dressed stone, brass, and a teal seal that is
dark while nothing happens and lit while the mechanic works. The rooms are ruins, foundry and crystal
rock, so nothing here carries moss, ash or frost.
"""
from __future__ import annotations

import math

import numpy as np

import artkit as kit
from artkit import EMBER, GOLD, INK, STONE, TEAL, WOOD, Spr

from .hub_furniture import WALL
from .hub_stations import KEY, beam, fire, post, slab

R = kit.R
BRONZE = kit.ramp("2e1830", "5c3030", "94562e", "c98a3a", "eec25e", "fff0b0")


def ringed(s, m, col):
    s.put(R.dilate(m) & ~m, INK)
    s.put(m, col)


# --- bell --------------------------------------------------------------------------------------
# Half width of the bell at v pixels below the headstock.
PROFILE = [(0, 2.5), (1, 4.2), (3, 5.2), (9, 5.8), (12, 6.8), (14, 8.2), (16, 9.2), (17.4, 9.2)]
GY, GX = np.mgrid[0:48, 0:32]
SWING = (5, 15, -5, -15)                    # degrees; the clapper follows a frame later


def bell_shape(s, px, py, deg):
    """(mask, u, v): the bell hanging from (px, py) turned by deg, with every pixel's own coordinates."""
    ys, xs = np.mgrid[0:s.h, 0:s.w] + 0.5
    c, n = kit.cos(math.radians(deg)), kit.sin(math.radians(deg))
    u = np.round((xs - px) * c + (ys - py) * n, 6)
    v = np.round(-(xs - px) * n + (ys - py) * c, 6)
    half = np.interp(v, *zip(*PROFILE))
    return (np.abs(u) <= half) & (v >= 0) & (v <= 17.4), u / half, v


def bell(f=None):
    s = Spr(32, 48)
    ring = f is not None
    lean = 0 if not ring else (0, 1, 0, -1)[f]          # the headstock gives under the weight
    deg, after = (SWING[f], SWING[f - 1]) if ring else (0, 0)
    # foot: a step and a plinth with the seal
    s.put(s.rect(2, 42, 29, 47) | s.rect(4, 37, 27, 42), INK)
    for x0, x1 in ((3, 12), (13, 28)):
        slab(s, x0, 43, x1, 46)
    slab(s, 5, 38, 26, 41, hi=4)
    s.put(s.rect(5, 38, 5, 41), STONE[1])
    # posts, brass shoes, and the braces that hold the headstock
    for x in (5, 24):
        s.put(s.rect(x - 1, 9, x + 3, 37), INK)
        post(s, x, 9, x + 2, 37)
        s.stamp(["KKKKKKK", "KghhhiK", "KfggggK", "KKKKKKK"], x - 2, 34, KEY)
    # headstock: an oak beam between two stone caps
    s.put(s.rect(2, 4, 29, 10), INK)
    beam(s, 5, 5, 26, 9)
    for x0 in (3, 24):
        slab(s, x0, 5, x0 + 4, 9, hi=4)
        s.put(s.rect(x0 + (5 if x0 < 9 else -1), 5, x0 + (5 if x0 < 9 else -1), 9), INK)
    s.stamp([".KKKKKKKK.", "KghhhiihgK", "KfgggggggK", ".KKKKKKKK."], 11 + lean, 8, KEY)
    # clapper behind the lip, then the bell
    cx, cy = kit.polar(16 + lean, 11, 20.5, 90 - after * 0.9)
    ringed(s, s.ell(cx, cy, 1.9, 1.9), STONE[2])
    s.put(s.ell(cx + .5, cy - .5, 1, 1), STONE[4])
    m, u, v = bell_shape(s, 16 + lean, 11.5, deg)
    s.put(R.dilate(m) & ~m, INK)
    s.put(m, BRONZE[3])
    s.put(m & (u < -.18), BRONZE[2])
    s.put(m & (u < -.66), BRONZE[1])
    s.put(m & (u > .34) & (u < .72) & (v > 2.5) & (v < 14), BRONZE[4])
    for v0, v1, d in ((4, 5, 1), (11, 12, 1)):         # two raised bands: a shade under a light
        s.put(m & (v >= v1) & (v < v1 + 1) & (u > -.66), BRONZE[3 - d])
    s.put(m & (v >= 15.4), BRONZE[2])
    s.put(m & (v >= 14) & (v < 15.4) & (u > -.5), BRONZE[4])
    s.put(m & (v >= 15.4) & (u < -.5), BRONZE[1])
    # the seal on the plinth: a dark sign, or light
    a = {"a": TEAL[1], "b": TEAL[2]} if not ring else {"a": TEAL[3], "b": TEAL[5 if f % 2 else 4]}
    s.stamp([".KKKKKKKK.", "KaabbbbaaK", ".KKKKKKKK."] if not ring else ["KKKKKKKKKK", "KabbbbbbaK", "KKKKKKKKKK"],
            11, 39, {"K": INK, **a})
    if ring:                                # waves leave the bell and thin out
        air = ~R.dilate(m, diag=True) & s.rect(1, 12, 30, 32) & (np.abs(GX - 15.5) > np.abs(GY - 22) * 1.3)
        for k in range(2):
            r = 8.5 + k * 5 + f * 1.25
            wave = s.ell(16, 22.5, r, r) & ~s.ell(16, 22.5, r - 1.7, r - 1.7)
            s.put(wave & air, TEAL[4] if r < 13 else TEAL[3])
    return s


# --- pressure plate ----------------------------------------------------------------------------
def plate(state, f=0):
    """Three silhouettes: a raised block (off), a hollow (held), a stone risen between two halves (open)."""
    s = Spr(16)
    key = {**KEY, "v": TEAL[0]}
    if state == "off":
        s.stamp([
            ".KKKKKKKKKKKKKK.",
            "KhhiiiiiiiiiiiiK",
            "KghhhhhhhhhhhhiK",
            "KfgKvGGGGGGvKghK",
            "KKKKKKKKKKKKKKKK",
            "2222222222223333",
            "1111111111111112"], 0, 9, key)
    elif state == "held":
        s.stamp([
            "KKKK........KKKK",
            "333KKKKKKKKKK444",
            "22KgghhhhhhiiK33",
            "2KKKKKKKKKKKKKK3",
            "2KIJJWWWWWWJJIK3",
            "1KKKKKKKKKKKKKK2"], 0, 10, key)
        # a light runs along the seal, out from the middle to both ends
        s.put(s.rect(2, 14, 13, 14), TEAL[3])
        for a in ((6, 8), (4, 10), (2, 12), ())[f]:
            s.put(s.rect(a, 14, a + 1, 14), TEAL[5])
        for a in ((), (6, 8), (4, 10), (2, 6, 8, 12))[f]:
            s.put(s.rect(a, 14, a + 1, 14), TEAL[4])
    else:
        s.stamp([
            ".......KK.......",
            "......KJWK......",
            ".....KJJWWK.....",
            "....KIJJJWWK....",
            "KKKKKKIJJJKKKKKK",
            "KhhiiKKIJKKhiiiK",
            "KfgggKKIIKKggghK",
            "1111111111111112"], 0, 8, key)
    return s


# --- lantern -----------------------------------------------------------------------------------
# The body, 14 wide: cap with a seal stone, bulging glass (left to fire), brass dish.
CAP = [
    "......KK......",
    "....KKiiKK....",
    "...KgghiiiK...",
    "..KgghhhiiiK..",
    ".KggKKKKKKhhK.",
    "KKKKKKKKKKKKKK"]
DISH = [
    "KKKKKKKKKKKKKK",
    "KgghhhhhhiiiiK",
    ".KffgggggghhK.",
    "..KKKKKKKKKK.."]
HANDLE = ["..KKKK..", ".KhhiiK.", ".KgKKiK.", ".KgKKiK.", ".KgKKiK."]
GLASS_H = 9


def body(s, x, y, f):
    """The lantern without a foot; (x, y) is its top left, 14 x 18, the ring three rows higher."""
    s.stamp(HANDLE, x + 3, y - 3, KEY)
    top = y + len(CAP)
    glass = s.poly([(x + 2.4, top - 1), (x + 1.2, top + 3), (x + 1.4, top + 6), (x + 2.6, top + GLASS_H),
                    (x + 11.4, top + GLASS_H), (x + 12.6, top + 6), (x + 12.8, top + 3), (x + 11.6, top - 1)])
    glass &= s.rect(x, top, x + 13, top + GLASS_H - 2)
    s.put(R.dilate(glass) & s.rect(x, top - 1, x + 13, top + GLASS_H), INK)
    s.put(glass, EMBER[1])
    s.put(glass & s.ell(x + 7, top + 5.2, 5, 4.6), EMBER[2])
    fire(s, x + 7, top + GLASS_H - 2, 4.6, 8, f, 6, tones=(EMBER[3], EMBER[4], EMBER[5]), clip=glass)
    for bx, t in ((x + 2, 2), (x + 11, 3)):             # cage bars in front of the glass
        s.put(s.rect(bx, top, bx, top + GLASS_H - 2), GOLD[t])
    s.stamp(CAP, x, y, KEY)
    s.stamp(["IIJJ"], x + 5, y + 4, KEY)
    s.stamp(DISH, x, top + GLASS_H - 2, KEY)


def trial_lantern(held, f):
    s = Spr(16, 24)
    body(s, 1, 4, f)
    if held:                                # a drop of brass under the dish
        s.stamp(["KghhK", ".KKK."], 6, 21, KEY)
    else:                                   # a spreading foot
        s.stamp([".KffffggggK.", "KfffgggggghK", "KKKKKKKKKKKK"], 2, 21, KEY)
    return s


# --- altar -------------------------------------------------------------------------------------
def altar(f=None):
    """Two brass hands that hold the outline of the lantern; the ring in the stone waits for it."""
    s = Spr(32)
    lit = f is not None
    s.put(s.rect(1, 27, 30, 31) | s.rect(4, 19, 27, 28), INK)
    for x0, x1 in ((2, 10), (11, 22), (23, 29)):
        slab(s, x0, 28, x1, 30, WALL)
    slab(s, 5, 23, 26, 27, WALL)
    slab(s, 5, 20, 26, 22, WALL, mid=3, hi=4)
    s.put(s.rect(5, 23, 26, 23), WALL[1])
    # hands
    hand = ["..KKKK", ".KhiK.", "KghK..", "KgghK.", "KfghK.", ".KfghK", ".KfggK", "KKffgK", "KfgghK", "KKKKKK"]
    s.stamp(hand, 3, 10, KEY)
    s.stamp([r[::-1].replace("g", "h") if i < 6 else r[::-1] for i, r in enumerate(hand)], 23, 10, KEY)
    if lit:
        body(s, 9, 4, f)
    else:
        s.stamp(["KKKKKKKKKKKKKK", "KffffffffffffK", "KgghhhhhhhiiiK"], 9, 17, KEY)
    # the seal runs round the stone as a band; its sign is a hollow lozenge until the lantern is home
    s.put(s.rect(5, 24, 26, 26), INK)
    s.put(s.rect(5, 25, 26, 25), TEAL[3 if lit else 2])
    if lit:
        for k in (0, 1):                    # two lights circle: one leaves as the other comes in
            x = 1 + (f + k * 3) * 22 // 6 + 2
            band = s.rect(5, 25, 26, 25)
            s.put(s.rect(x, 25, x + 4, 25) & band, TEAL[4])
            s.put(s.rect(x + 2, 25, x + 4, 25) & band, TEAL[5])
    s.stamp(["...KK...", "..KIIK..", ".KIJJIK.", "KIJWWJIK", "KIJWWJIK", ".KIJJIK.", "..KIIK..", "...KK..."] if lit else
            ["...KK...", "..KHHK..", ".KHHHHK.", "KHHKKHHK", "KHHKKHHK", ".KHHHHK.", "..KHHK..", "...KK..."], 12, 21, KEY)
    return s


PROPS = {
    "trial_bell": lambda: {"idle": [bell()], "ring": [bell(f) for f in range(4)]},
    "trial_plate": lambda: {"off": [plate("off")], "held": [plate("held", f) for f in range(4)], "open": [plate("open")]},
    "trial_lantern": lambda: {"lit": [trial_lantern(False, f) for f in range(6)],
                              "held": [trial_lantern(True, f) for f in range(6)]},
    "trial_altar": lambda: {"idle": [altar()], "lit": [altar(f) for f in range(6)]},
}
