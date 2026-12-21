"""World round 2: Cinderworks props (waypoint beacon, steam vent + column, crumbling ledge,
conveyor belt, furnace, anvil stack, crucible, chain hoist, valve pipe) and the Cinderworks
parallax backgrounds (far / mid / near, 640-periodic).

Appended to `props.PROPS` (new keys only, existing sheets untouched) and to the backgrounds'
layer list by `backgrounds.build`.
"""
from __future__ import annotations

import math

import numpy as np

import raster as R
from painter import Painter, ramp
from palette import *  # noqa: F401,F403

IRON_R = ramp(hx("241c24"), STEEL_D, hx("59607a"), STEEL, STEEL_L)
BRASS_R = ramp(GOLD_D, GOLD_D, GOLD, GOLD_L, CREAM)
STONE_R = ramp(STONE_D, STONE, STONE_L, STONE_LL, MIST)
SOOT_R = ramp(hx("170f13"), hx("2e2224"), hx("4a3634"), hx("6a5048"), hx("8c6c5c"))
FLAME_R = ramp(RUST, ORANGE, AMBER, CREAM, WHITE)
TEALF_R = ramp(TEAL_D, TEAL, CYAN, AQUA, WHITE)
STEAM = (220, 226, 236)


# ---------------------------------------------------------------------------
# Props
# ---------------------------------------------------------------------------

def waypoint(lit=False, f=0):
    """Brass beacon on a stone plinth; lit = a tall teal-and-amber flame in its cage."""
    p = Painter(32, 48)
    p.seg(p.poly([(6, 47), (7, 42), (25, 42), (26, 47)]), STONE_R, top=1, bottom=1, back=1)
    p.seg(p.rect(12, 26, 19, 42), STONE_R, top=1, bottom=0, back=1,
          details=[(p.line((12, 34), (19, 34)), 2)])
    # cage (two arcs) + bowl
    bowl = p.poly([(8, 22), (24, 22), (21, 27), (11, 27)])
    p.seg(bowl, BRASS_R, top=1, bottom=1, back=1)
    for x0, x1 in ((9, 12), (23, 20)):
        arc = p.line((x0, 22), (x1, 8)) | p.line((x1, 8), (16, 5))
        p.put(arc, BRASS_R[4])
        p.put(R.dilate(arc) & ~arc & (p.rgba[..., 3] == 0) & p.rect(0, 4, 31, 22), INK)
    p.put(p.ell(16, 4.5, 1.6, 1.6), BRASS_R[5])
    # rune on the plinth
    rune = p.line((15, 29), (15, 32)) | p.line((14, 30), (16, 30)) | p.line((15, 36), (16, 38))
    p.put(rune, AQUA if lit else STONE_D)
    if lit:
        fl = [0.0, 0.8, -0.4, 0.5, -0.8, 0.2][f % 6]
        outer = p.poly([(11, 22), (16 + fl, 9 - (f % 2)), (21, 22)])
        p.seg(outer, TEALF_R, top=0, bottom=0, back=0, outline=False, details=[(outer, 4)])
        p.put(p.poly([(13.5, 22), (16 - fl * 0.5, 13), (18.5, 22)]), AMBER)
        p.put(p.ell(16, 20, 1.5, 1.2), WHITE)
        glow = p.ell(16, 15, 11, 12) & (p.rgba[..., 3] == 0)
        p.put(glow & ~p.ell(16, 15, 8.5, 9.5), (143, 240, 224, 36))
        p.put(glow & p.ell(16, 15, 8.5, 9.5), (245, 196, 90, 60))
        for k in range(2):
            p.put(p.px(12 + k * 8 + (f % 2), 4 + ((f + k * 3) % 5)), AQUA)
    else:
        p.put(p.ell(16, 21.5, 4.5, 1.0), SOOT_R[3])
    return p.rgba


def steam_vent(stage=0, f=0):
    """Floor grate (16x16, feet at the bottom); warn = puffs, blast = base of the column."""
    p = Painter(16, 16)
    grate = p.rect(2, 11, 13, 15)
    p.seg(grate, IRON_R, top=1, bottom=1, back=1)
    for x in (4, 7, 10):
        p.put(p.line((x, 12), (x, 14)), hx("0d080b"))
    p.put(p.rect(3, 11, 12, 11), BRASS_R[4])
    if stage == 1:      # warning: hissing puffs and a hot glow in the slots
        for x in (4, 7, 10):
            p.put(p.px(x, 13), ORANGE if (x + f) % 2 else AMBER)
        for k in range(2):
            y = 9 - ((f + k * 2) % 4)
            p.rgba[p.ell(6 + k * 4, y, 1.6, 1.2) & (p.rgba[..., 3] == 0)] = (*STEAM, 200)
    elif stage == 2:
        for x in (4, 7, 10):
            p.put(p.px(x, 13), CREAM)
        p.rgba[p.rect(3, 0, 12, 10) & (p.rgba[..., 3] == 0)] = (*STEAM, 220)
    return p.rgba


def steam_column(f=0):
    """16x64 scalding steam column, bottom at the vent's top."""
    p = Painter(16, 64)
    for y in range(64):
        w = 4.5 + 1.8 * math.sin(y * 0.35 + f * 1.3) + (64 - y) * 0.02
        cx = 8 + 1.2 * math.sin(y * 0.2 - f)
        for x in range(16):
            d = abs(x + 0.5 - cx)
            if d < w:
                a = 230 if d < w * 0.55 else 150
                if (x + y + f) % 7 == 0:
                    a = 255
                p.rgba[y, x] = (*STEAM, a) if d < w * 0.8 else (190, 200, 214, a // 2)
    # puffy top
    p.rgba[:2] = 0
    p.rgba[:, 0] = p.rgba[:, -1] = 0
    return p.rgba


def crumble_ledge(stage="solid", f=0):
    """Brittle slag ledge (16x16, the walk surface on top: anchor at the top centre)."""
    p = Painter(16, 16)
    if stage == "gone":     # a few embers where it was
        p.put(p.px(5, 1) | p.px(11, 2), RUST)
        return p.rgba
    dy = 0
    if stage == "fall":
        dy = 2 + f * 3
    slab = p.poly([(0, 0 + dy), (15, 0 + dy), (13, 5 + dy), (2, 5 + dy)]) & p.rect(0, 0, 15, 15)
    p.seg(slab, SOOT_R, top=1, bottom=1, back=1)
    p.put(p.rect(1, dy, 14, dy) & p.rect(0, 0, 15, 15), ORANGE if stage != "fall" else RUST)
    cracks = p.line((4, 1 + dy), (6, 4 + dy)) | p.line((10, 1 + dy), (9, 4 + dy))
    p.put(cracks & slab, AMBER if stage == "shake" else hx("170f13"))
    for k in range(3):       # pebbles under it
        y = 6 + dy + ((k * 3 + f) % 4) * (2 if stage in ("shake", "fall") else 1)
        p.put(p.px(4 + k * 4, y) & p.rect(0, 0, 15, 15), SOOT_R[4])
    if stage == "reform":
        p.rgba[..., 3] = np.where(p.rgba[..., 3] > 0, 140 + 40 * f, 0).astype(np.uint8)
    return p.rgba


def conveyor(f=0):
    """Belt segment (16x16; the belt is the bottom 8 px, rollers turning to the right)."""
    p = Painter(16, 16)
    frame = p.rect(0, 8, 15, 15)
    p.seg(frame, IRON_R, top=1, bottom=1, back=0, outline=False)
    p.put(p.rect(0, 8, 15, 8), hx("0d080b"))
    for x in range(16):        # moving cleats on the belt
        if (x + f * 2) % 6 == 0:
            p.put(p.px(x, 9), BRASS_R[5])
            p.put(p.px(x, 10), BRASS_R[3])
    for cx in (4, 11):         # rollers
        r = p.ell(cx + 0.5, 12.5, 2.4, 2.4)
        p.seg(r, IRON_R, top=1, bottom=1, back=1, outline_color=hx("0d080b"))
        a = f * math.pi / 4
        p.put(p.px(cx + 0.5 + 1.4 * math.cos(a), 12.5 + 1.4 * math.sin(a)), ORANGE)
    p.put(p.rect(0, 15, 15, 15), hx("0d080b"))
    return p.rgba


def furnace(f=0):
    p = Painter(48, 48)
    body = p.poly([(6, 47), (8, 14), (40, 14), (42, 47)])
    p.seg(body, ramp(EMBER_D, hx("5a3a32"), hx("7a4a3a"), hx("9a6248"), hx("c08a62")), top=1, bottom=1, back=1,
          details=[(p.line((8, 26), (40, 26)) | p.line((7, 38), (41, 38)), 2)])
    p.seg(p.rect(17, 2, 25, 14), IRON_R, top=1, bottom=0, back=1)     # chimney
    mouth = p.poly([(14, 46), (14, 34), (24, 28), (34, 34), (34, 46)])
    p.put(mouth, hx("170f13"))
    fl = [0, 1, 2, 1][f % 4]
    inner = p.poly([(16, 46), (18, 38 - fl), (24, 33 - fl), (30, 38 - fl), (32, 46)])
    p.put(inner, RED)
    p.put(p.poly([(19, 46), (24, 37 - fl), (29, 46)]), ORANGE)
    p.put(p.poly([(22, 46), (24, 41 - fl), (26, 46)]), AMBER)
    glow = p.ell(24, 44, 16, 6) & (p.rgba[..., 3] == 0) & p.rect(0, 40, 47, 47)
    p.put(glow, (239, 141, 60, 60))
    for k in range(2):
        y = 1 + ((f + k * 2) % 4)
        p.put(p.px(20 + k * 3, y), MIST)
    return p.rgba


def anvil_stack():
    p = Painter(32, 32)
    p.seg(p.rect(9, 22, 22, 31), SOOT_R, top=1, bottom=1, back=1)          # block
    top = p.poly([(3, 15), (27, 15), (29, 17), (22, 20), (10, 20), (6, 18)])
    p.seg(top, IRON_R, top=1, bottom=1, back=1)
    p.seg(p.rect(12, 20, 19, 22), IRON_R)
    p.put(p.line((4, 15), (26, 15)), STEEL_L)
    p.seg(p.cap((20, 13), (27, 9), 1.1), ramp(WOOD_D, WOOD_D, WOOD, WOOD_L))  # hammer
    p.seg(p.rect(25, 6, 29, 9), IRON_R)
    p.put(p.px(8, 28) | p.px(23, 30), ORANGE)
    return p.rgba


def crucible(f=0):
    p = Painter(32, 32)
    pot = p.poly([(7, 12), (25, 12), (23, 27), (9, 27)])
    p.seg(pot, SOOT_R, top=1, bottom=1, back=1)
    p.put(p.rect(8, 12, 24, 13), hx("170f13"))
    melt = p.rect(9, 13, 23, 15)
    p.put(melt, ORANGE)
    p.put(p.px(11 + f % 3 * 4, 13) | p.px(19 - f % 2 * 3, 14), CREAM)
    p.seg(p.rect(4, 27, 28, 31), IRON_R)                                     # stand
    for x in (6, 26):
        p.seg(p.rect(x - 1, 8, x, 27), IRON_R, outline=False)
    glow = p.ell(16, 9, 9, 4) & (p.rgba[..., 3] == 0)
    p.put(glow, (239, 141, 60, 50 + 20 * (f % 2)))
    return p.rgba


def chain_hoist(f=0):
    p = Painter(32, 48)
    sway = [0, 1, 0, -1][f % 4]
    for y in range(0, 34, 3):
        x = 16 + sway * y / 34
        p.put(p.rect(x - 1, y, x + 1, y + 1) & ~p.px(x, y), IRON_R[4] if y % 6 else IRON_R[3])
        p.put(p.px(x, y + 2), IRON_R[2])
    hx_ = 16 + sway
    hook = p.cap((hx_, 34), (hx_, 39), 1.2) | (p.ell(hx_ - 2, 41, 3, 3) & ~p.ell(hx_ - 2, 40.5, 1.6, 1.6) & p.rect(0, 40, 31, 47))
    p.seg(hook, IRON_R, top=1, bottom=1, back=1)
    p.put(p.px(hx_ - 4, 40), AMBER)
    return p.rgba


def pipe_valve(f=0):
    p = Painter(32, 32)
    p.seg(p.rect(2, 22, 29, 27), IRON_R, top=1, bottom=1, back=0)             # pipe
    p.seg(p.rect(13, 8, 18, 22), IRON_R, top=0, bottom=0, back=1, front=1)    # riser
    wheel = p.ell(15.5, 8, 5.5, 2.2) & ~p.ell(15.5, 8, 3.5, 1.2)
    p.seg(wheel, ramp(EMBER_D, RUST, RED, ORANGE, AMBER), outline_color=hx("170f13"))
    for x in (4, 27):
        p.seg(p.rect(x - 1, 21, x + 1, 28), BRASS_R)
    p.put(p.px(15, 26) | p.px(25, 24), hx("0d080b"))
    if f % 4 in (1, 2):         # a hiss of steam from a leaky joint
        p.rgba[p.ell(26 + f, 18 - f, 2.2, 1.6) & (p.rgba[..., 3] == 0)] = (*STEAM, 190)
    p.put(p.rect(0, 31, 31, 31) & p.rect(2, 31, 29, 31), SOOT_R[2])
    return p.rgba


PROPS = {
    "waypoint": dict(cell=(32, 48), anchor=[16, 47], collision=None, rows=lambda: [
        ("dormant", [waypoint(False)], 1, False),
        ("lit", [waypoint(True, f) for f in range(6)], 10, True)],
        note="fast-travel beacon: touch to light (per character), Up = rest / travel menu"),
    "steam_vent": dict(cell=(16, 16), anchor=[8, 15], collision=None, rows=lambda: [
        ("idle", [steam_vent(0)], 1, False),
        ("warn", [steam_vent(1, f) for f in range(4)], 12, True),
        ("blast", [steam_vent(2, f) for f in range(2)], 12, True)],
        note="floor vent; warn 0.8 s before each blast (wall-clock cycle, shared by every player)"),
    "steam_column": dict(cell=(16, 64), anchor=[8, 63], collision=None, rows=lambda: [
        ("blast", [steam_column(f) for f in range(4)], 12, True)],
        note="scalding steam column (4 tiles), scaled to the vent's height"),
    "crumble_ledge": dict(cell=(16, 16), anchor=[8, 0], collision=[0, 0, 16, 6], rows=lambda: [
        ("solid", [crumble_ledge("solid")], 1, False),
        ("shake", [crumble_ledge("shake", f) for f in range(2)], 16, True),
        ("fall", [crumble_ledge("fall", f) for f in range(3)], 12, False),
        ("gone", [crumble_ledge("gone")], 1, False),
        ("reform", [crumble_ledge("reform", f) for f in range(3)], 8, False)],
        note="one-way ledge (top 6 px); anchor = walk surface centre"),
    "conveyor": dict(cell=(16, 16), anchor=[8, 15], collision=[0, 8, 16, 8], rows=lambda: [
        ("run", [conveyor(f) for f in range(4)], 12, True)],
        note="solid belt (bottom half of the cell); flipped for left-running belts"),
    "furnace": dict(cell=(48, 48), anchor=[24, 47], collision=None, rows=lambda: [
        ("idle", [furnace(f) for f in range(4)], 6, True)]),
    "anvil_stack": dict(cell=(32, 32), anchor=[16, 31], collision=None, rows=lambda: [
        ("idle", [anvil_stack()], 1, False)]),
    "crucible": dict(cell=(32, 32), anchor=[16, 31], collision=None, rows=lambda: [
        ("idle", [crucible(f) for f in range(4)], 5, True)]),
    "chain_hoist": dict(cell=(32, 48), anchor=[16, -16], collision=None, rows=lambda: [
        ("idle", [chain_hoist(f) for f in range(4)], 3, True)],
        note="hangs from the ceiling: place it in the air cell under the ceiling (anchor 16 px above the cell top = the ceiling)"),
    "pipe_valve": dict(cell=(32, 32), anchor=[16, 31], collision=None, rows=lambda: [
        ("idle", [pipe_valve(f) for f in range(4)], 4, True)]),
}

EDGE_OK = {"waypoint": ("bottom",), "steam_vent": ("bottom", "top"), "steam_column": ("top", "bottom"),
           "crumble_ledge": ("top", "left", "right"), "conveyor": ("left", "right", "bottom"),
           "furnace": ("bottom",), "anvil_stack": ("bottom",), "crucible": ("bottom",),
           "chain_hoist": ("top",), "pipe_valve": ("bottom",)}


# ---------------------------------------------------------------------------
# Backgrounds (640x360, tileable horizontally)
# ---------------------------------------------------------------------------

BW, BH = 640, 360


def _periodic(x, seed, terms=((1, 1.0), (2, 0.5), (3, 0.35), (5, 0.2), (8, 0.12), (13, 0.06))):
    v = 0.0
    for k, a in terms:
        ph = R.hash01(seed, k) * 2 * math.pi
        v += a * math.sin(2 * math.pi * k * x / BW + ph)
    return v


def _wrap_poly(img, pts, col):
    for ox in (-BW, 0, BW):
        m = R.polygon(BW, BH, [(x + ox, y) for x, y in pts])
        img[m] = col


def _wrap_rect(img, x0, y0, x1, y1, col):
    for ox in (-BW, 0, BW):
        a, b = max(0, int(x0 + ox)), min(BW, int(x1 + ox))
        if a < b:
            img[max(0, int(y0)):min(BH, int(y1)), a:b] = col


def _vgrad(stops):
    """Vertical gradient image (BH x BW) from (t, colour) stops, 2x2-dithered between bands."""
    img = np.zeros((BH, BW, 4), dtype=np.uint8)
    for y in range(BH):
        t = y / (BH - 1)
        for i in range(len(stops) - 1):
            if stops[i][0] <= t <= stops[i + 1][0]:
                a, b = stops[i], stops[i + 1]
                f = (t - a[0]) / max(b[0] - a[0], 1e-6)
                break
        for x in range(BW):
            thr = ((x % 2) * 2 + (y % 2)) / 4.0 + 0.125
            img[y, x] = b[1] if f > thr * 0.9 + 0.05 else a[1]
    return img


# Cinderworks backdrop palette: cool slate darks so the hot accents (and the playfield's brass
# and embers) pop; value steps far (lightest haze) > mid (darker silhouettes) > near (black).
FW_SKY = (hx("0b0c18"), hx("121428"), hx("1b1d34"), hx("272540"))
FW_GLOW = (hx("3c2238"), hx("5a2a30"), hx("8a3a2a"))
FW_FAR_SIL, FW_FAR_RIM = hx("17182c"), hx("23243c")
FW_MID_SIL, FW_MID_RIM, FW_MID_EDGE = hx("101120"), hx("24263c"), hx("1a1b2e")
FW_HOT = (hx("7a2a22"), hx("c4502a"), hx("f08a3a"), hx("ffd27a"))


def foundry_far():
    img = _vgrad([(0.0, FW_SKY[0]), (0.3, FW_SKY[1]), (0.55, FW_SKY[2]), (0.7, FW_SKY[3]),
                  (0.8, FW_GLOW[0]), (0.9, FW_GLOW[1]), (1.0, FW_GLOW[1])])
    # Rolling smoke clouds high up (cool, low contrast).
    for i in range(9):
        cx = (i + R.hash01(i, 551)) * BW / 9
        cy = 40 + R.hash01(i, 552) * 70
        for k in range(4):
            for ox in (-BW, 0, BW):
                m = R.ellipse(BW, BH, cx + ox + k * 14 - 20, cy + (k % 2) * 5, 22 + 6 * (k % 3), 7 + 2 * (k % 2))
                dm = m & (((np.indices((BH, BW))[0] + np.indices((BH, BW))[1]) % 2) == 0)
                img[dm] = FW_SKY[2]
    # Distant foundry halls: sawtooth roofs, tall stacks, a few hot windows.
    base = 268
    for x in range(BW):
        img[int(base + 6 * _periodic(x, 561)):, x] = FW_FAR_SIL
    halls = ((30, 90, 196), (150, 70, 214), (250, 110, 184), (395, 80, 204), (505, 105, 190))
    for hxp, w, top in halls:
        _wrap_rect(img, hxp, top, hxp + w, base + 10, FW_FAR_SIL)
        for k in range(int(w // 14)):          # sawtooth roof
            x0 = hxp + k * 14
            _wrap_poly(img, [(x0, top), (x0 + 10, top - 9), (x0 + 11, top - 9), (x0 + 11, top), (x0 + 14, top)],
                       FW_FAR_SIL)
            _wrap_rect(img, x0 + 10, top - 9, x0 + 11, top, FW_FAR_RIM)
        for wy in range(top + 10, base - 6, 14):  # window rows, sparsely lit
            for k in range(int(w // 9)):
                wx = hxp + 4 + k * 9
                hv = R.hash01(hxp, wy, k, 563)
                if hv < 0.18:
                    _wrap_rect(img, wx, wy, wx + 3, wy + 5, FW_HOT[2] if hv < 0.06 else FW_HOT[1])
                elif hv < 0.5:
                    _wrap_rect(img, wx, wy, wx + 3, wy + 5, FW_FAR_RIM)
    stacks = ((70, 70, 10), (180, 40, 8), (300, 56, 12), (440, 30, 9), (560, 64, 11), (615, 96, 7))
    for i, (sx, top, w) in enumerate(stacks):
        _wrap_rect(img, sx - w / 2, top, sx + w / 2, base, FW_FAR_SIL)
        _wrap_rect(img, sx - w / 2 - 2, top, sx + w / 2 + 2, top + 3, FW_FAR_RIM)
        _wrap_rect(img, sx - w / 2, top + 3, sx + w / 2, top + 4, FW_HOT[1])   # ember-lit mouth
        for k in range(4):                     # smoke plume drifting right
            cy = top - 10 - k * 13
            for ox in (-BW, 0, BW):
                m = R.ellipse(BW, BH, sx + ox + k * 7, cy, 6 + k * 3, 4 + k * 1.5)
                img[m] = FW_SKY[2] if k < 2 else FW_SKY[1]
    # Low ground haze over the hall bases: the warm glow band bleeding up.
    for y in range(base - 16, base + 4):
        for x in range(BW):
            if (x + y) % 2 == 0 and R.hash01(x, y, 571) < 0.5 * (y - base + 16) / 20:
                img[y, x] = FW_GLOW[0]
    img[..., 3] = 255
    return img


def foundry_mid():
    img = np.zeros((BH, BW, 4), dtype=np.uint8)
    sil, rim, edge = FW_MID_SIL, FW_MID_RIM, FW_MID_EDGE
    # floor of machinery
    for x in range(BW):
        img[int(306 + 8 * _periodic(x, 511)):, x] = sil
    # truss towers with lattice
    for gx in (60, 220, 380, 540):
        _wrap_rect(img, gx - 6, 120, gx + 6, 312, sil)
        _wrap_rect(img, gx - 6, 120, gx - 5, 312, rim)
        for y in range(130, 300, 20):
            for k in range(12):
                for ox in (-BW, 0, BW):
                    xx, yy = gx - 6 + k + ox, y + k
                    if 0 <= xx < BW and 0 <= yy < BH:
                        img[yy, xx] = edge
    _wrap_rect(img, 0, 136, BW, 146, sil)                       # gantry beam
    _wrap_rect(img, 0, 136, BW, 137, rim)
    for x in range(0, BW, 16):                                   # beam rivets
        _wrap_rect(img, x + 5, 141, x + 6, 142, rim)
    for py, r in ((206, 8), (236, 5)):                           # horizontal pipes
        _wrap_rect(img, 0, py - r, BW, py + r, sil)
        _wrap_rect(img, 0, py - r, BW, py - r + 1, rim)
        for x in range(0, BW, 80):                               # flanges
            _wrap_rect(img, x + (py % 40), py - r - 2, x + (py % 40) + 5, py + r + 2, edge)
            _wrap_rect(img, x + (py % 40), py - r - 2, x + (py % 40) + 5, py - r - 1, rim)
    # a big idle cog behind the beam
    for ox in (-BW, 0, BW):
        cog = R.ellipse(BW, BH, 300 + ox, 120, 26, 26)
        for a in range(0, 360, 30):
            c, s_ = math.cos(math.radians(a)), math.sin(math.radians(a))
            cog |= R.capsule(BW, BH, (300 + ox + 24 * c, 120 + 24 * s_), (300 + ox + 31 * c, 120 + 31 * s_), 3)
        hole = R.ellipse(BW, BH, 300 + ox, 120, 8, 8)
        img[cog & ~hole & (img[..., 3] == 0)] = edge
    # hanging ladles of molten metal: the hot accents
    for i, bx in enumerate((140, 300, 460, 610)):
        y0 = 160 + (i % 2) * 22
        _wrap_rect(img, bx, 146, bx + 1, y0, rim)
        _wrap_poly(img, [(bx - 10, y0), (bx + 11, y0), (bx + 8, y0 + 14), (bx - 7, y0 + 14)], sil)
        _wrap_rect(img, bx - 8, y0 + 1, bx + 9, y0 + 3, FW_HOT[2])
        _wrap_rect(img, bx - 6, y0 + 1, bx + 7, y0 + 2, FW_HOT[3])
        for k in range(3):                                        # dripping glow
            _wrap_rect(img, bx - 3 + k * 3, y0 + 14 + k * 2, bx - 2 + k * 3, y0 + 16 + k * 2, FW_HOT[1])
    # furnace mouths in the machinery floor
    for i, fx in enumerate((100, 330, 500)):
        _wrap_rect(img, fx - 12, 296, fx + 12, 312, sil)
        _wrap_rect(img, fx - 12, 296, fx + 12, 297, rim)
        _wrap_rect(img, fx - 8, 301, fx + 8, 310, FW_HOT[0])
        _wrap_rect(img, fx - 6, 303, fx + 6, 310, FW_HOT[1])
        _wrap_rect(img, fx - 3, 306, fx + 3, 310, FW_HOT[2])
    img[..., 3] = np.where(img[..., :3].sum(-1) > 0, 255, 0)
    return img


def foundry_near():
    img = np.zeros((BH, BW, 4), dtype=np.uint8)
    dark, edge = hx("0d080b"), hx("2a1a1e")
    for x in range(BW):
        h = 10 + 8 * _periodic(x, 521)
        img[:max(0, int(h)), x] = dark
    for i in range(8):        # hanging chains
        sx = (i + R.hash01(i, 523)) * BW / 8
        ln = 30 + R.hash01(i, 524) * 50
        for y in range(0, int(ln), 4):
            _wrap_rect(img, sx - 1, y, sx + 2, y + 3, dark)
            _wrap_rect(img, sx, y + 1, sx + 1, y + 2, (0, 0, 0, 0) if False else dark)
        _wrap_rect(img, sx - 3, ln, sx + 4, ln + 4, dark)
    for x in range(BW):
        h = 344 + 8 * _periodic(x, 531)
        img[int(h):, x] = dark
    for i in range(10):       # scrap heaps / pipe stubs at the bottom edge
        cx = (i + R.hash01(i, 541)) * BW / 10
        w = 10 + R.hash01(i, 542) * 14
        hgt = 14 + R.hash01(i, 543) * 22
        _wrap_poly(img, [(cx - w, BH), (cx - w * 0.4, BH - hgt), (cx + w * 0.5, BH - hgt * 0.7), (cx + w, BH)], dark)
        _wrap_poly(img, [(cx - w * 0.4, BH - hgt), (cx - w * 0.2, BH - hgt), (cx - w * 0.3, BH - hgt + 3)], edge)
    img[..., 3] = np.where(img[..., :3].sum(-1) > 0, 255, 0)
    return img


BACKGROUNDS = ("foundry", [("foundry_bg_far", foundry_far, 0.15), ("foundry_bg_mid", foundry_mid, 0.4),
                           ("foundry_bg_near", foundry_near, 1.25)])
