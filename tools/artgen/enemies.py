"""Two original enemies (full colour, 32x32 cells, facing right).

Shellgrub - a slow ground crawler: a soft lilac grub living under a mossy
           ruin-stone shell, with a glowing amber growth on its back.
Gloam Moth - a fuzzy cave moth with one big glowing eye and teal eyespot wings.
"""
from __future__ import annotations

import json
import math
import os

import numpy as np
from PIL import Image

import raster as R
from painter import Painter, ramp
from palette import *  # noqa: F401,F403

CELL = 32

STONE_R = ramp(STONE_D, STONE, STONE_L, STONE_LL, MIST)
MOSS_R = ramp(MOSS_D, MOSS, LEAF, LIME, SPRING)
FLESH_R = ramp(DUSK, PLUM, MAUVE, LILAC, MIST)
AMBER_R = ramp(RUST, ORANGE, AMBER, CREAM, WHITE)
FUR_R = ramp(NIGHT, DUSK, PLUM, MAUVE, LILAC)
WING_R = ramp(TEAL_D, TEAL, CYAN, AQUA, WHITE)
EYE_R = ramp(TEAL, CYAN, AQUA, WHITE, WHITE)


# ---------------------------------------------------------------------------
# Shellgrub
# ---------------------------------------------------------------------------

def shellgrub(bob=0, phase=0.0, sway=0.0, squash=0.0, eyes="open", crack=0, sink=0.0,
              tilt=0.0):
    p = Painter(CELL, CELL)
    by = bob + sink
    # legs (behind body)
    for i, lx in enumerate((10, 16, 22)):
        ph = phase + i * 0.33
        dx = 1.4 * math.cos(2 * math.pi * ph)
        lift = max(0.0, math.sin(2 * math.pi * ph)) * 1.4
        if crack >= 2:
            continue
        top = (lx, 26.5 + by)
        foot = (lx + dx, 29.4 - lift + min(sink, 1.0))
        p.seg(p.cap(top, foot, 1.0), FLESH_R, top=0, bottom=0, back=0,
              details=[(p.cap(top, foot, 1.0), 2)])
    # soft body + head
    if crack < 3:
        body = p.ell(15.5, 25.6 + by, 10.5 - squash, 3.4 + squash * 0.4)
        head = p.ell(25.0 - squash, 23.4 + by, 4.0, 3.6)
        p.seg(body | head, FLESH_R, top=1, bottom=1, back=1,
              details=[(p.line((8, 27 + by), (24, 27 + by)), 3)])
        # mouth + cheek
        p.put(p.px(27 - squash, 25 + by) | p.px(28 - squash, 25 + by), DUSK)
    # shell
    cy = 19.5 + by + squash * 0.6
    shell = p.ell(12.5, cy, 9.6 + squash * 0.6, 7.6 - squash) & ~p.rect(0, int(cy + 4.2), 31, 31)
    if crack >= 2:
        # broken: two halves pushed apart and dropped
        left = shell & p.poly([(0, 0), (14, 0), (12, 32), (0, 32)])
        right = shell & ~left
        shell = np.zeros_like(shell)
        shell |= R.shift(left, 0, 2 if crack == 2 else 3)
        shell |= R.shift(right, 2, 3 if crack == 2 else 4)
    moss = shell & p.ell(12.5, cy - 6.0, 9.0, 4.2)
    plates = (p.line((6, cy + 2), (9, cy - 5)) | p.line((13, cy + 3), (14, cy - 6)) |
              p.line((20, cy + 2), (19, cy - 4)))
    p.seg(shell, STONE_R, top=1, bottom=2, back=1, details=[(plates, 2)])
    p.seg(moss, MOSS_R, top=1, bottom=0, back=0, outline=False,
          details=[(p.px(10, int(cy - 7)) | p.px(15, int(cy - 8)), 6)])
    # dripping moss fringe
    for fx in (6, 9, 17, 20):
        if moss[:, fx].any():
            yb = np.where(moss[:, fx])[0].max()
            p.put(p.px(fx, yb + 1), MOSS)
    if crack >= 1:
        crk = p.line((11, cy - 5), (13, cy - 1)) | p.line((13, cy - 1), (11, cy + 2))
        p.put(crk & shell, INK)
    # amber growth + sprout
    if crack < 2:
        g = p.poly([(6.0, cy - 4.5), (8.5, cy - 10.5), (10.5, cy - 5.0)])
        g |= p.poly([(9.0, cy - 5.0), (11.6, cy - 8.8), (12.0, cy - 5.0)])
        p.seg(g, AMBER_R, top=1, bottom=0, back=1, front=1)
        sp = p.cap((16, cy - 7.5), (17.5, cy - 10.5), 0.6)
        leaf = p.ell(19.0, cy - 11.0, 1.6, 0.9, 0.4)
        p.seg(sp | leaf, MOSS_R, top=1, bottom=0, back=0)
    # eye stalks
    if crack < 2:
        for k, (ex, ln) in enumerate(((24.5, 6.5), (27.0, 5.5))):
            base = (ex - squash, 22.0 + by)
            tip = (ex + 0.6 + sway * (1 + 0.4 * k) - squash, 22.0 + by - ln + squash)
            p.seg(p.cap(base, tip, 0.7), FLESH_R, top=0, bottom=0, back=0,
                  details=[(p.cap(base, tip, 0.8), 4 if k else 3)])
            if eyes == "open":
                e = p.ell(tip[0], tip[1], 1.6, 1.6)
                p.seg(e, AMBER_R, top=1, bottom=1, back=0)
                p.put(p.px(tip[0] + 0.6, tip[1]), INK)
            elif eyes == "x":
                p.put(p.px(tip[0] - 1, tip[1] - 1) | p.px(tip[0] + 1, tip[1] + 1) |
                      p.px(tip[0] + 1, tip[1] - 1) | p.px(tip[0] - 1, tip[1] + 1) |
                      p.px(tip[0], tip[1]), INK)
            else:  # squeezed
                p.put(p.line((tip[0] - 1, tip[1]), (tip[0] + 1, tip[1])), INK)
    if crack == 3:
        # dust puff remains
        for (dx, dy) in ((3, 28), (8, 27), (22, 28), (27, 27), (15, 26)):
            p.put(p.px(dx, dy), MIST)
    return p


def shellgrub_frames():
    rows = []
    rows.append(("idle", [shellgrub(bob=b, sway=s) for b, s in
                          ((0, 0), (0, 0.4), (1, 0.8), (1, 0.4))], 5, True))
    rows.append(("walk", [shellgrub(bob=[0, 1, 1, 0, 1, 1][i], phase=i / 6,
                                    sway=0.6 * math.sin(i / 6 * 2 * math.pi)) for i in range(6)], 8, True))
    hurt = shellgrub(squash=1.2, eyes="squeeze", sway=-1.6)
    rows.append(("hurt", [hurt], 1, False))
    rows.append(("death", [shellgrub(squash=1.4, eyes="x", crack=1),
                           shellgrub(squash=1.8, eyes="x", crack=1, sink=1.0),
                           shellgrub(eyes="x", crack=2, sink=2.0),
                           shellgrub(eyes="x", crack=3, sink=3.0)], 8, False))
    return rows


# ---------------------------------------------------------------------------
# Gloam Moth
# ---------------------------------------------------------------------------

def gloam_moth(flap=0.0, bob=0.0, tilt=0.0, eye="open", wings_back=0.0, crumple=0.0,
               fade=0.0, streak=False):
    p = Painter(CELL, CELL)
    c = (18.0, 17.0 + bob)
    a = math.radians(tilt)
    cs, sn = math.cos(a), math.sin(a)

    def L(x, y):
        return (c[0] + x * cs - y * sn, c[1] + x * sn + y * cs)

    def lpoly(pts):
        return p.poly([L(*q) for q in pts])

    # wings: flap -1 (down) .. 1 (up); wings_back folds them along the body
    def rotw(pts, deg, root):
        r = math.radians(deg)
        cr, sr = math.cos(r), math.sin(r)
        return [(root[0] + x * cr - y * sr, root[1] + x * sr + y * cr) for x, y in pts]

    fore = [(0, 0), (-3, -4.5), (-9.5, -5.5), (-12.5, -2.5), (-10, 1.0), (-3, 1.5)]
    hind = [(0, 0), (-2.5, 4.5), (-7.5, 5.5), (-8.0, 2.0), (-4, 0.5)]
    up = flap * (1 - wings_back)
    fang = 45 * up - 20 * wings_back + 35 * crumple
    hang = 25 * up - 10 * wings_back + 50 * crumple
    sc = 1 - 0.35 * wings_back - 0.3 * crumple

    def wing(scale, root, fpts, ang):
        pts = [(x * scale * sc, y * scale) for x, y in fpts]
        return lpoly(rotw(pts, ang, root))

    wb = wing(0.9, (-0.5, -2.0), fore, fang - 12) | wing(0.9, (-0.5, -0.5), hind, hang - 8)
    p.seg(wb, WING_R, top=1, bottom=1, back=1, details=[(wb, 3)])
    if streak:
        for k, yy in enumerate((-3, 0, 3)):
            p.put(p.line(L(-14 + k, yy), L(-9 + k, yy)), AQUA if k == 1 else TEAL)
    # body fuzz
    body = p.ell(*L(1.0, 0.5), 5.0, 5.4, a)
    tail = lpoly([(-2.5, 3.0), (-6.5, 8.0), (0.5, 4.5)])
    fuzz = np.zeros_like(body)
    for k in range(10):
        ang = k / 10 * 2 * math.pi
        fx, fy = 0.5 + 5.0 * math.cos(ang), 0.5 + 5.6 * math.sin(ang)
        if R.hash01(k, 7) > 0.35:
            fuzz |= p.px(*L(fx, fy))
    p.seg(body | tail | (fuzz & ~R.dilate(R.dilate(body))) | fuzz, FUR_R, top=1, bottom=2, back=1)
    # antennae
    for k, (bx, tx, ty) in enumerate(((1.5, 6.5, -9.5), (2.8, 8.5, -7.0))):
        ln = p.line(L(bx, -4.0), L(tx, ty))
        p.put(ln, PLUM if k == 0 else MAUVE)
        p.put(p.px(*L(tx, ty)), AQUA)
    # eye
    ex, ey = L(2.6, -0.2)
    if eye == "open":
        e = p.ell(ex, ey, 2.3, 2.3)
        p.seg(e, EYE_R, top=1, bottom=1, back=1, outline=False)
        p.put(p.px(ex + 0.6, ey) | p.px(ex + 0.6, ey + 1), INK)
        p.put(p.px(ex - 0.8, ey - 1), WHITE)
    elif eye == "angry":
        e = p.ell(ex, ey + 0.5, 2.3, 1.6)
        p.seg(e, ramp(RUST, RED, ORANGE, AMBER, CREAM), top=1, bottom=1, back=1, outline=False)
        p.put(p.px(ex + 0.6, ey + 0.5), INK)
        p.put(p.line((ex - 2, ey - 2), (ex + 2, ey - 1)), INK)
    else:
        p.put(p.line((ex - 1.5, ey - 1), (ex + 1.5, ey + 1)) | p.line((ex - 1.5, ey + 1), (ex + 1.5, ey - 1)), INK)
    # front wing pair
    wfh = wing(1.15, (-1.0, 0.5), hind, hang)
    p.seg(wfh, WING_R, top=1, bottom=1, back=1, details=[(wfh, 3)])
    wf = wing(1.2, (-1.0, -1.5), fore, fang)
    sp_c = rotw([(-9.0 * sc, -2.4)], fang, (-1.0, -1.5))[0]
    spot = wf & R.ellipse(CELL, CELL, *L(*sp_c), 1.7, 1.7)
    vein = p.line(L(-1.0, -1.5), L(*rotw([(-13.0 * sc, -3.0)], fang, (-1.0, -1.5))[0]))
    p.seg(wf, WING_R, top=1, bottom=1, back=1,
          details=[(vein, 3), (R.dilate(spot) & ~spot, 2), (spot, 5)])
    if fade:
        alive = p.rgba[..., 3] > 0
        X, Y = R.grid(CELL, CELL)
        n = np.vectorize(lambda x, y: R.hash01(int(x), int(y), 3))(X, Y)
        p.rgba[alive & (n < fade)] = 0
        # sparkle remnants
        sp = alive & (n >= fade) & (n < fade + 0.08)
        p.rgba[sp] = AQUA
    return p


def gloam_frames():
    rows = []
    rows.append(("hover", [gloam_moth(flap=f, bob=b) for f, b in
                           ((1.0, 0), (0.2, 1), (-0.8, 2), (0.2, 1))], 10, True))
    rows.append(("dive", [gloam_moth(flap=1.0, bob=-2, tilt=-15, eye="angry"),
                          gloam_moth(flap=0.5, bob=-1, tilt=25, eye="angry", wings_back=0.7),
                          gloam_moth(flap=0.5, bob=1, tilt=35, eye="angry", wings_back=1.0, streak=True),
                          gloam_moth(flap=0.0, bob=0, tilt=10, eye="angry", wings_back=0.3)], 12, False))
    hurt = gloam_moth(flap=-0.9, bob=1, tilt=-22, eye="x", crumple=0.15)
    rows.append(("hurt", [hurt], 1, False))
    rows.append(("death", [gloam_moth(flap=-0.5, tilt=-20, eye="x", crumple=0.3),
                           gloam_moth(flap=-0.8, bob=3, tilt=-40, eye="x", crumple=0.7),
                           gloam_moth(flap=-0.8, bob=3.5, tilt=-60, eye="x", crumple=1.0, fade=0.45),
                           gloam_moth(flap=-0.8, bob=4.0, tilt=-70, eye="x", crumple=1.0, fade=0.85)],
                 10, False))
    return rows


ENEMIES = {
    "shellgrub": (shellgrub_frames, [16, 31], "Shellgrub", "ground crawler"),
    "gloam_moth": (gloam_frames, [18, 17], "Gloam Moth", "flyer (anchor = body centre)"),
}


def glow_overlay(sheet):
    """Emissive overlay for an enemy sheet, frame-for-frame: its hot (amber / orange / cream)
    and bright eye-cyan pixels. Drawn unshaded over the enemy in game, so eyes, cores and
    flames stay bright under the lighting model."""
    rgb = sheet[..., :3].astype(int)
    r, g, b = rgb[..., 0], rgb[..., 1], rgb[..., 2]
    hot = (r >= 220) & (g >= 120) & (b <= 170) & (r - b >= 90)
    cyan = (g >= 200) & (b >= 200) & (r <= 170)
    out = np.zeros_like(sheet)
    m = (hot | cyan) & (sheet[..., 3] > 0)
    out[m] = sheet[m]
    return out


def build(out_root):
    import enemies2
    import enemies3
    import enemies4
    import enemies5
    d = os.path.join(out_root, "enemies")
    os.makedirs(d, exist_ok=True)
    manifest = {}
    allen = dict(ENEMIES)
    allen.update(enemies2.ENEMIES)
    allen.update(enemies3.ENEMIES)
    allen.update(enemies4.ENEMIES)
    allen.update(enemies5.ENEMIES)
    meta_all = {**enemies2.META, **enemies3.META, **enemies4.META, **enemies5.META}
    fx_all = {**enemies2.FX, **enemies3.FX, **enemies4.FX, **enemies5.FX}
    packed_all = {**enemies4.PACKED, **enemies5.PACKED}
    for key, (fn, anchor, name, kind) in allen.items():
        rows = fn()
        cw, ch = rows[0][1][0].w, rows[0][1][0].h
        anims = {}
        if key in packed_all:
            # Packed: frames run row-major through `cols` columns, an animation may start
            # mid-row (`col`) and wrap (the game indexes frames as row * columns + col + f).
            cols = packed_all[key]
            total = sum(len(fr) for _, fr, _, _ in rows)
            nrows = (total + cols - 1) // cols
            sheet = np.zeros((nrows * ch, cols * cw, 4), dtype=np.uint8)
            i = 0
            for an, frames, fps, loop in rows:
                anims[an] = {"row": i // cols, "col": i % cols, "frames": len(frames), "fps": fps, "loop": loop}
                for pnt in frames:
                    r, c = divmod(i, cols)
                    sheet[r * ch:(r + 1) * ch, c * cw:(c + 1) * cw] = pnt.rgba
                    i += 1
        else:
            cols = max(len(fr) for _, fr, _, _ in rows)
            sheet = np.zeros((len(rows) * ch, cols * cw, 4), dtype=np.uint8)
            for r, (an, frames, fps, loop) in enumerate(rows):
                for c, pnt in enumerate(frames):
                    sheet[r * ch:(r + 1) * ch, c * cw:(c + 1) * cw] = pnt.rgba
                anims[an] = {"row": r, "frames": len(frames), "fps": fps, "loop": loop}
        Image.fromarray(sheet, "RGBA").save(os.path.join(d, f"{key}.png"))
        extra = meta_all.get(key, {})
        manifest[key] = {"name": name, "kind": kind, "sheet": f"res://assets/enemies/{key}.png",
                         "cell": [cw, ch], "columns": cols, "anchor": anchor,
                         "facing": "right", "animations": anims}
        manifest[key].update(extra)
        if key == "falselight":
            manifest[key]["meta"] = {"points": enemies5.points()}
        if f"{key}_glow" not in fx_all:
            g = (enemies5.glow_overlay if key in enemies5.ENEMIES else glow_overlay)(sheet)
            if g[..., 3].any():
                Image.fromarray(g, "RGBA").save(os.path.join(d, f"{key}_glow.png"))
                manifest[key].setdefault("fx", {})[f"{key}_glow"] = {
                    "sheet": f"res://assets/enemies/{key}_glow.png", "cell": [cw, ch], "anchor": anchor,
                    "columns": cols, "animations": anims, "note": "emissive overlay (eyes, cores, flames)"}
    for key, (fn, cell, anchor, anims_meta) in fx_all.items():
        rows = fn()
        cols = max(len(fr) for _, fr in rows)
        sheet = np.zeros((len(rows) * cell[1], cols * cell[0], 4), dtype=np.uint8)
        anims = {}
        for r, (an, frames) in enumerate(rows):
            for c, pnt in enumerate(frames):
                sheet[r * cell[1]:(r + 1) * cell[1], c * cell[0]:(c + 1) * cell[0]] = pnt
            anims[an] = dict(row=r, frames=len(frames), **anims_meta.get(an, {}))
        Image.fromarray(sheet, "RGBA").save(os.path.join(d, f"{key}.png"))
        owner = key.split("_fx")[0] if "_fx" in key else key.rsplit("_", 1)[0]
        entry = {"sheet": f"res://assets/enemies/{key}.png", "cell": list(cell), "anchor": anchor,
                 "columns": cols, "animations": anims}
        for k in manifest:
            if key.startswith(k):
                manifest[k].setdefault("fx", {})[key] = entry
    with open(os.path.join(d, "enemies.json"), "w") as f:
        json.dump(manifest, f, indent=2)
