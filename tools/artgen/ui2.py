"""Round-2 UI: slot placeholders, rarity frames, XP/HP bars, tabs, tooltip, party frame, menu background."""
from __future__ import annotations

import numpy as np

import raster as R
from painter import Painter
from palette import *  # noqa: F401,F403


def slot_placeholder(kind):
    """16x16 dim silhouette shown in an empty equipment slot."""
    p = Painter(16, 16)
    col = (75, 58, 94, 255)
    shapes = {
        "headgear": lambda: (p.ell(8, 9, 5.5, 5) & p.rect(0, 0, 15, 10)) | p.rect(2, 10, 13, 11),
        "top": lambda: p.poly([(4, 3), (12, 3), (15, 7), (12.5, 8), (12, 14), (4, 14), (3.5, 8), (1, 7)]),
        "bottom": lambda: p.poly([(4, 2), (12, 2), (12.5, 14), (9, 14), (8, 6), (7, 14), (3.5, 14)]),
        "cape": lambda: p.poly([(5, 2), (11, 2), (14, 14), (2, 14)]),
        "weapon": lambda: p.taper((4, 12), (13, 3), 1.3, 0.6) | p.cap((2, 9), (7, 14), 0.8) | p.cap((2, 14), (4, 12), 0.8),
        "accessory": lambda: p.ell(8, 9, 4.5, 4.5) & ~p.ell(8, 9, 2.8, 2.8) | p.poly([(6, 3), (10, 3), (8, 6)]),
    }
    m = shapes[kind]()
    p.put(m, col)
    p.put(m & ~R.erode(m), (95, 76, 118, 255))
    return p.rgba


RARITY = {"common": (hx("6e6a7a"), hx("9a96a6")), "uncommon": (MOSS, LIME), "rare": (hx("2b4785"), hx("78a6da")),
          "epic": (hx("5a3a98"), hx("b88ae8")), "legendary": (RUST, AMBER)}


def slot_rarity(r):
    p = Painter(20, 20)
    b = p.rect(1, 1, 18, 18)
    p.put(R.dilate(b) & ~b, INK)
    p.put(b, NIGHT)
    d, l = RARITY[r]
    edge = b & ~R.erode(b)
    p.put(edge, d)
    p.put(edge & p.rect(0, 0, 19, 1), l)
    p.put(edge & p.rect(0, 0, 1, 19), l)
    p.put(p.rect(2, 2, 17, 2) | p.rect(2, 2, 2, 17), hx("1e1830"))
    corner = p.px(2, 2) | p.px(17, 2) | p.px(2, 17) | p.px(17, 17)
    p.put(corner, l)
    for (x, y) in ((0, 0), (19, 0), (0, 19), (19, 19)):
        p.rgba[y, x] = 0
    return p.rgba


def bar_frame():
    """24x8 9-slice frame (margins 3) for xp / hp bars."""
    p = Painter(24, 8)
    b = p.rect(1, 1, 22, 6)
    p.put(R.dilate(b) & ~b, INK)
    p.put(b, PLUM)
    p.put(p.rect(2, 2, 21, 5), NIGHT)
    p.put(p.px(1, 1) | p.px(22, 1) | p.px(1, 6) | p.px(22, 6), INK)
    p.put(p.rect(2, 1, 21, 1), MAUVE)
    return p.rgba


def bar_fill(kind):
    """8x4 tileable fill (repeat horizontally inside the frame's 4px interior)."""
    cols = {"xp": (GOLD_D, GOLD, GOLD_L, CREAM), "hp": (EMBER_D, RUST, RED, hx("ee8a6e")),
            "mana": (hx("1e2f5a"), hx("2b4785"), hx("3f6fb0"), hx("78a6da"))}[kind]
    p = Painter(8, 4)
    p.rgba[0] = cols[3]
    p.rgba[1] = cols[2]
    p.rgba[2] = cols[1]
    p.rgba[3] = cols[0]
    p.rgba[0, 3] = WHITE if kind == "xp" else cols[3]
    return p.rgba


def tab(active):
    """24x14 9-slice tab (margins 4); open at the bottom so it joins a panel."""
    p = Painter(24, 14)
    b = p.rect(1, 1 if active else 3, 22, 13)
    b[1 if active else 3, 1] = False
    b[1 if active else 3, 22] = False
    out = R.dilate(b) & ~b & p.rect(0, 0, 23, 12 if active else 13)
    p.put(out, INK)
    p.put(b, DUSK if active else NIGHT)
    top = b & ~R.shift(b, 0, 1)
    p.put(top, MAUVE if active else PLUM)
    if active:
        p.put(p.rect(2, 3, 21, 3), PLUM)
        p.put(p.px(4, 3) | p.px(19, 3), GOLD)
    return p.rgba


def tooltip():
    """16x16 9-slice tooltip panel (margins 4): near-black with a thin gold rule."""
    p = Painter(16, 16)
    b = p.rect(1, 1, 14, 14)
    p.put(R.dilate(b) & ~b, INK)
    p.put(b, hx("14101e"))
    edge = b & ~R.erode(b)
    p.put(edge, DUSK)
    p.put(p.rect(2, 2, 13, 2), GOLD_D)
    for (x, y) in ((0, 0), (15, 0), (0, 15), (15, 15)):
        p.rgba[y, x] = 0
    return p.rgba


def nameplate():
    """32x12 9-slice (margins 4) name tag shown above co-op players."""
    p = Painter(32, 12)
    b = p.rect(1, 1, 30, 10)
    for (x, y) in ((1, 1), (30, 1), (1, 10), (30, 10)):
        b[y, x] = False
    p.put(R.dilate(b) & ~b, INK)
    p.put(b, (36, 28, 53, 220))
    p.put(b & ~R.shift(b, 0, 1), MAUVE)
    return p.rgba


def party_frame():
    """80x24 party member frame: portrait box (left) + name strip + hp/mana slots."""
    p = Painter(80, 24)
    b = p.rect(1, 1, 78, 22)
    for (x, y) in ((1, 1), (78, 1), (1, 22), (78, 22)):
        b[y, x] = False
    p.put(R.dilate(b) & ~b, INK)
    p.put(b, DUSK)
    p.put(b & ~R.erode(b), PLUM)
    p.put(p.rect(2, 1, 77, 1), MAUVE)
    port = p.rect(3, 3, 20, 20)
    p.put(R.dilate(port) & ~port, INK)
    p.put(port, NIGHT)
    p.put(port & ~R.erode(port), GOLD_D)
    for y0 in (12, 17):
        bar = p.rect(24, y0, 75, y0 + 3)
        p.put(R.dilate(bar) & ~bar, INK)
        p.put(bar, NIGHT)
    p.put(p.rect(24, 4, 75, 9), hx("2a2140"))
    return p.rgba


def menu_background(root):
    """640x360 title/menu backdrop (no logo): ruins far+mid layers, a ledge with a lit shrine,
    heavy vignette leaving the centre-left clear for menu buttons."""
    import os
    from PIL import Image
    from redraw import ruins_props
    far = np.array(Image.open(os.path.join(root, "backgrounds", "ruins_bg_far.png")).convert("RGBA")).astype(np.float32)
    mid = np.array(Image.open(os.path.join(root, "backgrounds", "ruins_bg_mid.png")).convert("RGBA")).astype(np.float32)
    img = far.copy()
    a = mid[..., 3:4] / 255.0
    img[..., :3] = mid[..., :3] * a + img[..., :3] * (1 - a)
    H, W = 360, 640
    Y, X = np.mgrid[0:H, 0:W].astype(np.float32)
    # foreground ledge silhouette on the right, running out to the left
    ledge = Y > 270 + 20 * np.sin(X / 47.0) - np.clip((X - 360) * 0.25, 0, 60) + np.clip(430 - X, 0, None) ** 2 * 0.004
    ledge |= Y > 330 + 6 * np.sin(X / 23.0)
    img[ledge, :3] = np.array(hx("120e1c")[:3])
    # its edge catches the shrine's light: moss, thinning out with the distance
    rim = ledge & ~np.roll(ledge, 1, axis=0) & (Y > 0)
    for reach, thick, col in ((150, 2, "1a2c30"), (84, 2, "23463c"), (40, 1, "3a6e4c")):
        m = np.abs(X - 536) < reach
        for k in range(thick):
            img[np.roll(rim, k, axis=0) & m, :3] = np.array(hx(col)[:3])
    shrine = ruins_props.shrine(2).rgba.astype(np.float32)
    sx, sy = 520, int(270 + 20 * np.sin(520 / 47.0) - 40) - 46
    sh = shrine[..., 3:4] / 255.0
    img[sy:sy + 48, sx:sx + 32, :3] = shrine[..., :3] * sh + img[sy:sy + 48, sx:sx + 32, :3] * (1 - sh)
    # soft teal light pool from the shrine (dithered, banded)
    d = np.hypot(X - (sx + 16), (Y - (sy + 14)) * 1.3)
    for r, k in ((110, 0.06), (75, 0.10), (42, 0.16)):
        m = (d < r) & (((X.astype(int) + Y.astype(int)) % 2 == 0) | (d < r * 0.8)) & ~ledge
        img[m, :3] = img[m, :3] * (1 - k) + np.array(AQUA[:3]) * k
    # vignette in 4 dithered bands
    vx = (X - W * 0.55) / (W * 0.62)
    vy = (Y - H * 0.5) / (H * 0.62)
    v = np.hypot(vx, vy)
    bayer = np.array([[0, 2], [3, 1]], dtype=np.float32)[(Y.astype(int) % 2), (X.astype(int) % 2)] / 4.0
    for lvl, k in ((0.75, 0.25), (0.9, 0.45), (1.05, 0.65), (1.2, 0.8)):
        m = v + bayer * 0.08 > lvl
        img[m, :3] = img[m, :3] * (1 - k) + np.array(NIGHT[:3]) * k
    # left-side menu-safe zone darkening
    t = np.clip((300 - X) / 160.0, 0, 1)            # an even fade: a dither here cuts vertical stripes
    img[..., :3] *= 1 - 0.28 * np.floor(t * 16)[..., None] / 16
    img[..., 3] = 255
    return img.clip(0, 255).astype(np.uint8)
