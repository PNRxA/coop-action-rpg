"""Combat / movement VFX sheets."""
from __future__ import annotations

import json
import math
import os

import numpy as np
from PIL import Image

import raster as R
from painter import Painter
from palette import *  # noqa: F401,F403


def _a(c, a):
    return (c[0], c[1], c[2], a)


def _angle_field(w, h, cx, cy):
    X, Y = R.grid(w, h)
    return np.degrees(np.arctan2(Y - cy, X - cx)), np.hypot(X - cx, Y - cy)


def slash_frame(direction, f):
    """64x64 cell, anchor (32,32) = character chest. Arc sweeps in front."""
    S = 64
    p = Painter(S, S)
    rot = {"side": 0, "up": -90, "down": 90}[direction]
    ang, dist = _angle_field(S, S, 32, 32)
    a = (ang - rot + 540) % 360 - 180            # angle relative to arc facing
    if direction == "up":
        a = -a                                    # sweep front -> over the head -> back
    # arc parameters per frame: (start, end) sweep in degrees (from -110 above to +80 below)
    sweeps = [(-100, -40), (-95, 70), (-20, 80), (30, 85)]
    s0, s1 = sweeps[f]
    outer = 27.5 if f < 3 else 28.5
    thick = [5.0, 7.5, 5.0, 2.5][f]
    # crescent: thickness tapers toward both ends of the sweep
    t = np.clip((a - s0) / max(1e-3, (s1 - s0)), 0, 1)
    taper = np.sin(np.pi * t) ** 0.6
    inside = (a >= s0) & (a <= s1)
    r_in = outer - thick * taper
    band = inside & (dist <= outer) & (dist >= r_in)
    core = inside & (dist <= outer - 0.6) & (dist >= outer - thick * taper * 0.45) & (taper > 0.35)
    glow = inside & (dist <= outer + 2) & (dist >= r_in - 2) & ~band
    if f == 3:
        # dissipating: break the band
        X, Y = R.grid(S, S)
        n = np.vectorize(lambda x, y: R.hash01(int(x), int(y), 41))(X, Y)
        band &= n > 0.45
        core &= n > 0.7
    p.put(glow, _a(AQUA, 70 if f < 3 else 40))
    if f in (1, 2):
        # motion smear: a translucent fill swept inside the arc (reads as speed, glows under
        # the lighting because VFX are emissive)
        smear = inside & (dist < r_in) & (dist >= r_in - 9 * taper) & (taper > 0.15)
        far = smear & (dist < r_in - 4 * taper)
        p.put(smear, _a(CYAN, 90 if f == 1 else 60))
        p.put(far, _a(TEAL, 55 if f == 1 else 35))
    p.put(band, _a(CYAN, 255))
    p.put(band & (dist >= outer - thick * taper * 0.8), AQUA)
    p.put(core, WHITE)
    # trailing speed specks
    if f in (1, 2):
        for k in range(5):
            aa = math.radians((s0 + (s1 - s0) * R.hash01(f, k, 3)) * (-1 if direction == "up" else 1) + rot)
            rr = outer + 2 + R.hash01(f, k, 4) * 1.5
            x, y = 32 + rr * math.cos(aa), 32 + rr * math.sin(aa)
            p.put(p.px(x, y), AQUA)
    return p.rgba


def hit_spark(f):
    S = 32
    p = Painter(S, S)
    c = 16
    lens = [6, 12, 14, 9][f]
    widths = [1.6, 1.4, 0.9, 0.6][f]
    for k in range(8):
        ang = math.radians(k * 45 + 22.5 * (f % 2))
        ln = lens * (1.0 if k % 2 == 0 else 0.55)
        if f == 3:
            r0 = ln * 0.6
            a0 = (c + math.cos(ang) * r0, c + math.sin(ang) * r0)
        else:
            a0 = (c, c)
        b0 = (c + math.cos(ang) * ln, c + math.sin(ang) * ln)
        m = p.taper(a0, b0, widths + 0.5, 0.3)
        p.put(R.dilate(m) & ~m, _a(ORANGE, 160) if f < 3 else _a(ORANGE, 90))
        p.put(m, AMBER)
        p.put(p.taper(a0, b0, widths * 0.6, 0.2), CREAM)
    if f < 2:
        core = p.ell(c, c, [3.5, 4.5][f], [3.5, 4.5][f])
        p.put(R.dilate(core) & ~core, AMBER)
        p.put(core, WHITE)
    return p.rgba


def dust_puff(f, kind="dash"):
    """dash: 32x32 trail puff; land: 48x16 twin puffs."""
    if kind == "dash":
        p = Painter(32, 32)
        blobs = [(18, 22, 4), (13, 20, 3), (22, 19, 2.5)]
        grow = [1.0, 1.5, 1.9, 2.2][f]
        drift = [0, -1.5, -3, -4][f]
        fade = [0, 0.15, 0.45, 0.75][f]
        for i, (x, y, r) in enumerate(blobs):
            cx, cy = x + drift * (1 + i * 0.3), y - f * 0.8
            m = p.ell(cx, cy, r * grow, r * grow * 0.85)
            hi = p.ell(cx - 0.8, cy - 0.8, r * grow * 0.7, r * grow * 0.6)
            _puff(p, m, hi, fade, f, i)
        return p.rgba
    p = Painter(48, 16)
    grow = [1.0, 1.4, 1.7, 1.9][f]
    spread = [3, 7, 11, 14][f]
    fade = [0, 0.15, 0.4, 0.75][f]
    for i, s in enumerate((-1, 1)):
        for j, r in enumerate((3.2, 2.2)):
            cx = 24 + s * (spread + j * 4)
            cy = 12 - f * 0.6 - j * 0.5
            m = p.ell(cx, cy, r * grow, r * grow * 0.75) & p.rect(0, 0, 47, 15)
            hi = p.ell(cx - 0.6, cy - 0.8, r * grow * 0.7, r * grow * 0.5)
            _puff(p, m, hi, fade, f, i * 2 + j)
    return p.rgba


def _puff(p, m, hi, fade, f, seed):
    X, Y = R.grid(p.w, p.h)
    n = np.vectorize(lambda x, y: R.hash01(int(x), int(y), 90 + seed))(X, Y)
    keep = n > fade
    ring = R.dilate(m) & ~m & keep
    p.put(ring & ~(p.rgba[..., 3] > 0), _a(MAUVE, 255))
    p.put(m & keep, LILAC)
    p.put(hi & m & keep, MIST)


def sparkle(f):
    p = Painter(16, 16)
    c = 8
    ln = [2, 5, 6, 3][f]
    for dx, dy in ((1, 0), (-1, 0), (0, 1), (0, -1)):
        for k in range(1, ln + 1):
            col = WHITE if k <= ln // 2 else (AMBER if k < ln else _a(ORANGE, 200))
            p.put(p.px(c + dx * k, c + dy * k), col)
    if f in (1, 2):
        for dx, dy in ((1, 1), (-1, 1), (1, -1), (-1, -1)):
            for k in range(1, f + 1):
                p.put(p.px(c + dx * k, c + dy * k), CREAM)
    p.put(p.px(c, c), WHITE if f < 3 else CREAM)
    if f == 3:
        for (x, y) in ((3, 4), (12, 3), (13, 12), (4, 13)):
            p.put(p.px(x, y), AMBER)
    return p.rgba


def _sheet(frames, rows=1):
    h, w = frames[0].shape[:2]
    cols = len(frames) // rows
    out = np.zeros((h * rows, w * cols, 4), dtype=np.uint8)
    for i, fr in enumerate(frames):
        r, c = divmod(i, cols)
        out[r * h:(r + 1) * h, c * w:(c + 1) * w] = fr
    return out


def build_redrawn(d, meta):
    """Sheets of the redraw modules' VFX tables, and their vfx.json entries."""
    import redraw
    for name, e in redraw.tables()["VFX"].items():
        art = e["draw"]()
        rows = art if isinstance(art, dict) else {"": art}
        cw, ch = e["cell"]
        n = len(next(iter(rows.values())))
        sheet = np.zeros((ch * len(rows), cw * n, 4), dtype=np.uint8)
        for r, (row, frames) in enumerate(rows.items()):
            assert len(frames) == n, f"{name}/{row}: {len(frames)} frames, not {n}"
            for c, f in enumerate(frames):
                f = redraw.pixels(f)
                assert f.shape == (ch, cw, 4), f"{name}/{row}/{c}: {f.shape[1]}x{f.shape[0]}, cell {cw}x{ch}"
                sheet[r * ch:(r + 1) * ch, c * cw:(c + 1) * cw] = f
        Image.fromarray(sheet, "RGBA").save(os.path.join(d, name + ".png"))
        meta[name] = {"cell": [cw, ch], "anchor": list(e["anchor"]), "frames": n, "fps": e["fps"], "loop": e["loop"]}
        if isinstance(art, dict):
            meta[name]["rows"] = {row: r for r, row in enumerate(rows)}
        for k in ("glyphs", "advance", "note"):
            if k in e:
                meta[name][k] = e[k]


def build(out_root):
    d = os.path.join(out_root, "vfx")
    os.makedirs(d, exist_ok=True)
    meta = {}
    slash = [slash_frame(dr, f) for dr in ("side", "up", "down") for f in range(4)]
    Image.fromarray(_sheet(slash, 3), "RGBA").save(os.path.join(d, "slash_arc.png"))
    meta["slash_arc"] = {"cell": [64, 64], "anchor": [32, 32], "fps": 18, "loop": False,
                         "rows": {"side": 0, "up": 1, "down": 2}, "frames": 4,
                         "note": "anchor = attacker chest (~16px above feet anchor); facing right; outer radius 28px"}
    items = [("hit_spark", [hit_spark(f) for f in range(4)], [32, 32], [16, 16], 20),
             ("dash_puff", [dust_puff(f, "dash") for f in range(4)], [32, 32], [18, 24], 14),
             ("land_dust", [dust_puff(f, "land") for f in range(4)], [48, 16], [24, 15], 14),
             ("pickup_sparkle", [sparkle(f) for f in range(4)], [16, 16], [8, 8], 12)]
    for name, frames, cell, anchor, fps in items:
        Image.fromarray(_sheet(frames), "RGBA").save(os.path.join(d, name + ".png"))
        meta[name] = {"cell": cell, "anchor": anchor, "frames": 4, "fps": fps, "loop": name == "pickup_sparkle"}
    build_round2(d, meta)
    build_gale_abilities(d, meta)
    build_redrawn(d, meta)
    with open(os.path.join(d, "vfx.json"), "w") as f:
        json.dump(meta, f, indent=2)


# ---------------------------------------------------------------------------
# Round 2 VFX
# ---------------------------------------------------------------------------

def death_poof(f):
    """32x32, 6 frames: enemy dissolves into a puff of motes."""
    p = Painter(32, 32)
    r = [5, 7.5, 9, 9.5, 10, 10][f]
    fade = [0.0, 0.1, 0.3, 0.5, 0.7, 0.88][f]
    X, Y = R.grid(32, 32)
    n = np.vectorize(lambda x, y: R.hash01(int(x), int(y), 120 + f))(X, Y)
    for k, (dx, dy, s) in enumerate(((0, 0, 1.0), (-4, 2, 0.7), (4, 3, 0.75), (2, -4, 0.6), (-3, -3, 0.55))):
        cx, cy = 16 + dx * (0.5 + f * 0.18), 18 + dy * (0.5 + f * 0.18) - f * 0.4
        m = p.ell(cx, cy, r * s, r * s * 0.9) & (n > fade)
        hi = p.ell(cx - r * s * 0.3, cy - r * s * 0.3, r * s * 0.55, r * s * 0.5)
        p.put(m & ~(p.rgba[..., 3] > 0), MAUVE)
        p.put(m & hi, MIST)
    if f < 3:
        p.put(p.ell(16, 18, [3, 2, 1][f], [3, 2, 1][f]), WHITE)
    for k in range(6):
        a = k / 6 * 2 * math.pi + 0.4
        rr = min(6 + f * 2.2, 12.5)
        p.put(p.px(16 + rr * math.cos(a), 18 + rr * math.sin(a) - f * 0.5), AMBER if k % 2 else CREAM)
    return p.rgba


def heal_aura(f):
    """32x48, 6 frames looping: rising green motes + ground ring (anchor feet)."""
    p = Painter(32, 48)
    ring_a = [120, 160, 120, 90, 120, 160][f]
    ring = p.ell(16, 44, 12, 3.2) & ~p.ell(16, 44, 9.5, 2.0)
    p.put(ring, (140, 194, 90, ring_a))
    p.put(p.ell(16, 44, 12, 3.2) & ~p.ell(16, 44, 11, 2.6) & p.rect(0, 44, 31, 47), (198, 226, 122, 200))
    for k in range(7):
        x = 6 + (k * 37 % 21)
        y = 44 - ((f * 6 + k * 9) % 38)
        col = SPRING if k % 3 == 0 else LIME
        p.put(p.px(x, y), col)
        if k % 2 == 0:
            p.put(p.px(x, y + 1), (140, 194, 90, 140))
            p.put(p.px(x - 1, y) | p.px(x + 1, y), (198, 226, 122, 120))
    for k in range(3):
        x = 9 + k * 7
        y = 40 - ((f * 5 + k * 13) % 30)
        plus = p.px(x, y) | p.px(x - 1, y) | p.px(x + 1, y) | p.px(x, y - 1) | p.px(x, y + 1)
        p.put(plus, WHITE if k == 1 else SPRING)
    return p.rgba


def level_up(f):
    """64x64, 6 frames: golden ring burst + rising rays + stars."""
    p = Painter(64, 64)
    c = (32, 36)
    r = [4, 10, 15, 19, 22, 24][f]
    w = [4, 3, 2.5, 2, 1.5, 1][f]
    ring = p.ell(c[0], c[1], r, r * 0.9) & ~p.ell(c[0], c[1], max(0.5, r - w), max(0.5, (r - w) * 0.9))
    p.put(R.dilate(ring) & ~ring, (239, 141, 60, 140 - f * 20))
    p.put(ring, AMBER if f > 1 else CREAM)
    for k in range(8):
        a = math.radians(k * 45 + f * 8)
        ln = [6, 12, 16, 16, 12, 8][f]
        a0 = (c[0] + math.cos(a) * r * 0.3, c[1] + math.sin(a) * r * 0.3)
        b0 = (c[0] + math.cos(a) * (r * 0.3 + ln), c[1] + math.sin(a) * (r * 0.3 + ln))
        if k % 2 == 0 or f in (2, 3):
            p.put(p.line(a0, b0), CREAM if k % 2 == 0 else (245, 210, 122, 160))
    # rising column
    if 1 <= f <= 4:
        top = max(4, 34 - f * 9)
        p.put(p.rect(32, top, 32, 36), CREAM)
        p.put(p.rect(31, top + 3, 31, 36) | p.rect(33, top + 3, 33, 36), (245, 196, 90, 200))
    for k in range(5):
        sx = 10 + k * 11
        sy = 50 - ((f * 7 + k * 9) % 44)
        star = p.px(sx, sy) | p.px(sx - 1, sy) | p.px(sx + 1, sy) | p.px(sx, sy - 1) | p.px(sx, sy + 1)
        p.put(star, AMBER)
        p.put(p.px(sx, sy), WHITE)
    if f < 2:
        p.put(p.ell(c[0], c[1], 3 - f, 3 - f), WHITE)
    return p.rgba


RARITY_COLS = {"uncommon": (LEAF, LIME), "rare": (hx("3f6fb0"), hx("8fc0ff")),
               "epic": (hx("7a4ac8"), hx("d0a0ff")), "legendary": (ORANGE, CREAM)}


def loot_beam(rarity, f):
    """16x64, 4 frames: vertical light pillar marking a rare drop (anchor bottom centre)."""
    p = Painter(16, 64)
    base, hi = RARITY_COLS[rarity]
    for y in range(64):
        t = y / 63
        a = int(30 + 170 * t)
        w = 3 + (1 if (y + f * 3) % 8 < 4 else 0)
        for x in range(8 - w, 8 + w):
            edge = abs(x - 7.5) / w
            if edge < 0.4:
                p.rgba[y, x] = (hi[0], hi[1], hi[2], min(255, a + 40))
            else:
                p.rgba[y, x] = (base[0], base[1], base[2], int(a * (1 - edge) * 1.3))
    for k in range(3):
        y = 60 - ((f * 9 + k * 21) % 60)
        x = 5 + k * 3
        p.rgba[y, x] = (255, 255, 255, 255)
    ground = p.ell(8, 62, 7.5, 1.8)
    p.put(ground, (hi[0], hi[1], hi[2], 200))
    return p.rgba


def projectile_impact(f):
    """32x32, 4 frames: generic magic/projectile impact (white-teal)."""
    p = Painter(32, 32)
    r = [3, 7, 9.5, 11][f]
    ring = p.ell(16, 16, r, r) & ~p.ell(16, 16, max(0.4, r - [3, 2.5, 1.5, 1][f]), max(0.4, r - [3, 2.5, 1.5, 1][f]))
    p.put(R.dilate(ring) & ~ring, (63, 179, 184, 140 - f * 30))
    p.put(ring, [WHITE, AQUA, CYAN, TEAL][f])
    if f < 2:
        p.put(p.ell(16, 16, 3 - f, 3 - f), WHITE)
    for k in range(6):
        a = k / 6 * 2 * math.pi + f * 0.3
        d0 = min(r + 1 + f * 0.5, 14)
        p.put(p.px(16 + math.cos(a) * d0, 16 + math.sin(a) * d0), AQUA if f < 3 else TEAL)
    return p.rgba


DIGIT_CHARS = "0123456789+-!xMIS"
DIGIT_STYLES = [("damage", WHITE), ("crit", AMBER), ("heal", LIME), ("player_hurt", RED), ("mana", hx("8fc0ff"))]


def damage_digits():
    import font
    cw, ch = 9, 10
    sheet = np.zeros((len(DIGIT_STYLES) * ch, len(DIGIT_CHARS) * cw, 4), dtype=np.uint8)
    for r, (_, col) in enumerate(DIGIT_STYLES):
        for c, chh in enumerate(DIGIT_CHARS):
            sheet[r * ch:(r + 1) * ch, c * cw:(c + 1) * cw] = font.render_glyph(chh, "outline", col)
    return sheet


def build_round2(d, meta):
    items = [("death_poof", [death_poof(f) for f in range(6)], [32, 32], [16, 20], 14, False),
             ("heal_aura", [heal_aura(f) for f in range(6)], [32, 48], [16, 45], 10, True),
             ("level_up", [level_up(f) for f in range(6)], [64, 64], [32, 52], 12, False),
             ("projectile_impact", [projectile_impact(f) for f in range(4)], [32, 32], [16, 16], 16, False)]
    for name, frames, cell, anchor, fps, loop in items:
        Image.fromarray(_sheet(frames), "RGBA").save(os.path.join(d, name + ".png"))
        meta[name] = {"cell": cell, "anchor": anchor, "frames": len(frames), "fps": fps, "loop": loop}
    beams = [loot_beam(r, f) for r in RARITY_COLS for f in range(4)]
    Image.fromarray(_sheet(beams, len(RARITY_COLS)), "RGBA").save(os.path.join(d, "loot_beam.png"))
    meta["loot_beam"] = {"cell": [16, 64], "anchor": [8, 63], "frames": 4, "fps": 8, "loop": True,
                         "rows": {r: i for i, r in enumerate(RARITY_COLS)},
                         "note": "stand behind a dropped item of that rarity; common drops get none"}
    Image.fromarray(damage_digits(), "RGBA").save(os.path.join(d, "damage_digits.png"))
    meta["damage_digits"] = {"cell": [9, 10], "glyphs": DIGIT_CHARS, "frames": len(DIGIT_CHARS),
                             "rows": {n: i for i, (n, _) in enumerate(DIGIT_STYLES)}, "advance": 7,
                             "note": "one glyph per cell; draw glyphs 7px apart (outline overlaps). 'MISS' = M,I,S,S"}


# ---------------------------------------------------------------------------
# Galewell abilities: their own effect art (the kit draws these instead of the generic shapes)
# ---------------------------------------------------------------------------

_G_TEAL = (143, 240, 224, 255)
_G_PALE = (224, 248, 250, 255)
_G_ROSE = (232, 160, 174, 255)
_G_ROSE_D = (192, 100, 120, 255)


def gale_lance_fx(f):
    """32x16, facing right: a spear of compressed wind, a rose cloth tail snapping behind."""
    p = Painter(32, 16)
    head = p.poly([(31, 8), (22, 4.5), (24, 8), (22, 11.5)])
    p.put(head, _G_PALE)
    p.put(p.line((23, 8), (30, 8)), WHITE)
    shaft = p.line((6, 8), (23, 8)) | p.line((8, 7), (22, 7))
    p.put(shaft, _G_TEAL)
    for k in range(3):           # wind wrapping the shaft
        x = 8 + ((f * 3 + k * 5) % 14)
        p.put(p.px(x, 6) | p.px(x + 1, 9), WHITE)
    for i in range(7):           # cloth tail
        y = 8 + math.sin(i * 0.9 + f * 1.6) * (1 + i * 0.35)
        p.put(p.px(7 - i, y) | p.px(7 - i, y + 1), _G_ROSE if i % 2 else _G_ROSE_D)
    for k in range(2):           # trailing streaks
        y = 4 + k * 8
        p.put(p.line((2 + (f % 2) * 2, y), (8 + (f % 2) * 2, y)), (200, 240, 240, 200))
    return p.rgba


def sough_vortex_fx(f):
    """48x48, centred: a funnel of wind narrowing to the ground, a wind-ray riding its rim."""
    p = Painter(48, 48)
    for k in range(6):
        y = 8 + k * 6.5
        rx = 19 - k * 2.8
        ph = f * 0.9 + k * 0.7
        ring = p.ell(24 + math.sin(ph) * 1.5, y, rx, 2.6) & ~p.ell(24 + math.sin(ph) * 1.5, y - 0.8, rx - 2, 1.6)
        # only the front half of each ring is drawn bright
        front = p.rect(0, y, 48, 48)
        p.put(ring & front, _G_TEAL if k % 2 == 0 else _G_PALE)
        p.put(ring & ~front, (120, 200, 200, 170))
    a = f / 6 * 2 * math.pi
    rx, ry = 24 + math.cos(a) * 17, 9 + math.sin(a) * 2.5
    ray = p.poly([(rx - 4, ry), (rx, ry - 2.5), (rx + 4, ry), (rx, ry + 1.5)])
    p.put(ray, _G_ROSE)
    for k in range(5):           # motes drawn into the eye
        b = a * 1.7 + k * 1.25
        r = 14 - ((f + k) % 6) * 2
        p.put(p.px(24 + math.cos(b) * r, 26 + math.sin(b) * r * 0.5), WHITE)
    p.put(p.ell(24, 44, 5, 1.5), (120, 200, 200, 150))
    return p.rgba


def updraft_whirl_fx(f):
    """48x48, centred on the caster's chest: a spiral of wind climbing around them, feathers riding up."""
    p = Painter(48, 48)
    for i in range(40):
        t = i / 40
        a = t * 4 * math.pi + f * 1.05
        y = 44 - t * 40
        r = 10 + 8 * t
        x = 24 + math.cos(a) * r
        front = math.sin(a) > 0
        c = (_G_PALE if front else (130, 210, 210, 170)) if i % 3 else _G_TEAL
        p.put(p.px(x, y) | p.px(x + 1, y), c)
    for k in range(3):
        y = 40 - ((f * 6 + k * 14) % 38)
        x = 24 + math.cos(k * 2.1 + f) * 12
        p.put(p.line((x, y), (x + 2, y - 3)), _G_ROSE if k != 1 else WHITE)
    return p.rgba


def build_gale_abilities(d, meta):
    items = [("ability_gale_lance", [gale_lance_fx(f) for f in range(4)], [32, 16], [16, 8], 14, True,
              "projectile facing right (rotate to its flight); the shot's centre is the anchor"),
             ("ability_sough_vortex", [sough_vortex_fx(f) for f in range(6)], [48, 48], [24, 24], 10, True,
              "lingering cloud: scaled to the area's diameter"),
             ("ability_updraft_whirl", [updraft_whirl_fx(f) for f in range(6)], [48, 48], [24, 24], 14, True,
              "spin around the caster: scaled to the area's diameter")]
    for name, frames, cell, anchor, fps, loop, note in items:
        Image.fromarray(_sheet(frames), "RGBA").save(os.path.join(d, name + ".png"))
        meta[name] = {"cell": cell, "anchor": anchor, "frames": len(frames), "fps": fps, "loop": loop, "note": note}
