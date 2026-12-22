"""Round-3 previews: composes characters exactly like the game (`logic/compose.rs`: dye
channels, patterns, glow) and writes contact sheets of the cosmetic catalogue and every
animation row. Not shipped; output goes wherever `main(out_dir)` is pointed.

    python tools/artgen/cos_preview.py /tmp/cosmetics_preview
"""
from __future__ import annotations

import json
import os
import sys

import numpy as np
from PIL import Image, ImageDraw

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
ROOT = os.path.join(HERE, "..", "..", "godot", "assets")

import parts as P  # noqa: E402
import rig  # noqa: E402

CELL = rig.CELL
_cache = {}


def load(layer, num):
    key = (layer, num)
    if key not in _cache:
        base = os.path.join(ROOT, "characters", layer, f"{layer}_{num:02d}")
        if not os.path.exists(base + ".png"):
            _cache[key] = None
        else:
            sheet = np.array(Image.open(base + ".png").convert("RGBA"))
            mask = None
            if os.path.exists(base + "_dye.png"):
                mask = np.array(Image.open(base + "_dye.png").convert("RGBA"))
            _cache[key] = (sheet, mask)
    return _cache[key]


def pattern_on(kind, code):
    """Mirror of `compose::pattern_on` (u, v = pixel relative to the part's anchor, mod 8)."""
    u = code & 7
    v = (code >> 3) & 7
    if kind == 1:   # stripes
        return (v % 4) < 2
    if kind == 2:   # checks
        return ((u // 2) + (v // 2)) % 2 == 0
    if kind == 3:   # pinstripes
        return u % 4 == 0
    if kind == 4:   # dots
        return u % 4 == 1 and v % 4 == 1
    if kind == 5:   # diamonds
        return (abs((u % 4) - 2) + abs((v % 4) - 2)) == 2
    if kind == 6:   # hem band (lower rows of the anchor frame)
        return v in (5, 6)
    return False


def tint_layer(sheet, mask, p, s=None, t=None, pattern=0):
    """sheet, mask: HxWx4 uint8. p/s/t: rgb tuples. Returns (rgba, glow rgba)."""
    s = p if s is None else s
    t = s if t is None else t
    p = np.array(p[:3], dtype=np.float32)
    s = np.array(s[:3], dtype=np.float32)
    t = np.array(t[:3], dtype=np.float32)
    h, w = sheet.shape[:2]
    col = np.broadcast_to(p, (h, w, 3)).copy()
    glow = np.zeros((h, w), dtype=bool)
    if mask is not None:
        if pattern:
            codes = mask[..., 3].astype(np.int32)
            on = np.zeros((h, w), dtype=bool)
            has = codes >= 128
            cc = codes - 128
            for k in range(64):
                if pattern_on(pattern, k):
                    on |= has & (cc == k)
            col[on] = s * 0.85 if not np.allclose(s, p) else p * 0.6
        wr = mask[..., 0:1].astype(np.float32) / 255.0
        wg = mask[..., 1:2].astype(np.float32) / 255.0
        col = col * (1 - wr) + s * wr
        col = col * (1 - wg) + t * wg
        glow = mask[..., 2] > 0
    out = sheet.astype(np.float32).copy()
    out[..., :3] = out[..., :3] * col / 255.0
    out = out.clip(0, 255).astype(np.uint8)
    g = np.zeros_like(out)
    g[glow] = out[glow]
    if glow.any():
        g[..., :3] = np.minimum(255, g[..., :3].astype(np.int32) * 6 // 5 + 30).astype(np.uint8)
        g[~glow] = 0
    return out, g


def over(dst, src):
    a = src[..., 3:4].astype(np.float32) / 255.0
    out = dst.astype(np.float32)
    out[..., :3] = src[..., :3] * a + out[..., :3] * (1 - a)
    out[..., 3:4] = np.maximum(out[..., 3:4], src[..., 3:4])
    return out.astype(np.uint8)


def compose(look, frame=None):
    """One frame (row, col), or every frame of the sheets. look: dict layer -> (num, p, s, t, pattern) (missing / None = not worn). hair also draws
    hair_back with the same number when it exists. Returns (sheet, glow)."""
    look = dict(look)
    cut_out = (lambda a: a) if frame is None else (lambda a: cell(a, *frame))
    if "hair" in look and look["hair"] and load("hair_back", look["hair"][0]):
        look["hair_back"] = look["hair"]
    out = None
    glow = None
    # The hat's hair mask hides hair and hair_back under / poking through it (compose.rs).
    cut = None
    hg = look.get("headgear")
    if hg:
        cp = os.path.join(ROOT, "characters", "headgear", f"headgear_{hg[0]:02d}_hair.png")
        if os.path.exists(cp):
            cut = cut_out(np.array(Image.open(cp).convert("RGBA")))[..., 3] > 0
    for layer in P.LAYERS:
        e = look.get(layer)
        if not e:
            continue
        num, p, s, t, pat = (list(e) + [None, None, None, 0])[:5]
        d = load(layer, num)
        if d is None:
            continue
        sheet, mask = cut_out(d[0]), None if d[1] is None else cut_out(d[1])
        rgba, g = tint_layer(sheet, mask, p, s, t, pat or 0)
        if cut is not None and layer in ("hair", "hair_back"):
            rgba = rgba.copy()
            g = g.copy()
            rgba[cut] = 0
            g[cut] = 0
        if out is None:
            out = np.zeros_like(rgba)
            glow = np.zeros_like(rgba)
        out = over(out, rgba)
        # a later opaque pixel hides earlier glow
        cover = rgba[..., 3] > 0
        glow[cover] = 0
        glow = over(glow, g)
    return out, glow


def cell(sheet, row, col):
    return sheet[row * CELL:(row + 1) * CELL, col * CELL:(col + 1) * CELL]


def on_bg(img, bg):
    base = np.zeros_like(img)
    base[...] = bg
    return over(base, img)


def dark(img, glow, ambient):
    """Fake the lighting: darken by the ambient colour (with the shader's readability lift)
    and add the unshaded glow on top."""
    lit = img.astype(np.float32)
    amb = np.array(ambient, dtype=np.float32) / 255.0
    lift = 0.45
    k = amb + (1 - amb) * lift * amb
    lit[..., :3] *= k
    lit = lit.astype(np.uint8)
    return over(lit, glow)


def up(arr, k):
    return Image.fromarray(arr, "RGBA").resize((arr.shape[1] * k, arr.shape[0] * k), Image.NEAREST)


SKIN = (224, 172, 130)
HAIR = (70, 45, 30)
BLUE = (60, 110, 170)
GREYC = (60, 60, 70)


def mannequin(extra=None):
    look = {"body": (1, SKIN), "face": (1, (255, 255, 255), (60, 140, 170)), "mouth": (1, (255, 255, 255), HAIR),
            "hair": (1, HAIR), "top": (1, BLUE), "bottom": (1, GREYC), "weapon": (1, (255, 255, 255))}
    if extra:
        look.update(extra)
    return look


def catalogue_sheet(path, layer, frames=((0, 0), (1, 2), (13, 0)), scale=3, per_row=12, base=None,
                    tints=None):
    """Every variant of `layer` on the mannequin: a few frames each."""
    n = len(P.VARIANTS[layer])
    w = CELL * len(frames)
    rows = (n + per_row - 1) // per_row
    img = Image.new("RGBA", (per_row * (w + 6) * scale, rows * (CELL + 12) * scale), (58, 52, 74, 255))
    d = ImageDraw.Draw(img)
    for i in range(n):
        num = i + 1
        t = (tints or {}).get(num, ((150, 90, 60), (230, 200, 110), (200, 60, 50)))
        lk = mannequin(base)
        if layer == "hair_back":
            continue
        lk[layer] = (num,) + tuple(t) + (0,)
        if layer in ("top",):
            lk["cape"] = None
        sheet, glow = compose(lk)
        for k, (r, c) in enumerate(frames):
            fr = on_bg(cell(sheet, r, c), (58, 52, 74, 255))
            x = (i % per_row) * (w + 6) + k * CELL
            y = (i // per_row) * (CELL + 12)
            img.paste(up(fr, scale), (x * scale, y * scale))
        d.text(((i % per_row) * (w + 6) * scale + 2, ((i // per_row) * (CELL + 12) + CELL) * scale),
               f"{num} {P.VARIANTS[layer][i][0]}"[:22], fill=(230, 230, 230, 255))
    img.save(path)


def rows_sheet(path, look, scale=3):
    """Every animation row of one look (and the same in the three biome darknesses)."""
    sheet, glow = compose(look)
    nrows = len(rig.ANIMS)
    img = Image.new("RGBA", (rig.COLS * CELL * scale + 120, nrows * CELL * scale), (58, 52, 74, 255))
    d = ImageDraw.Draw(img)
    for r, (name, nf, _, _) in enumerate(rig.ANIMS):
        for c in range(nf):
            fr = on_bg(cell(sheet, r, c), (58, 52, 74, 255))
            img.paste(up(fr, scale), (c * CELL * scale, r * CELL * scale))
        d.text((rig.COLS * CELL * scale + 4, r * CELL * scale + 8), name, fill=(240, 240, 240, 255))
    img.save(path)


AMBIENT = {"ruins": (110, 120, 150), "crystal": (90, 120, 160), "foundry": (150, 105, 90)}
BG = {"ruins": (36, 40, 44, 255), "crystal": (28, 40, 60, 255), "foundry": (44, 30, 30, 255)}


def biome_sheet(path, looks, scale=4):
    """Each look idle in the three biome darknesses (lit vs glow)."""
    img = Image.new("RGBA", (len(looks) * CELL * scale, 3 * CELL * scale), (0, 0, 0, 255))
    for i, lk in enumerate(looks):
        sheet, glow = compose(lk)
        for j, b in enumerate(("ruins", "crystal", "foundry")):
            fr = cell(sheet, 0, 0)
            gl = cell(glow, 0, 0)
            base = on_bg(dark(fr, gl, AMBIENT[b]), BG[b])
            img.paste(up(base, scale), (i * CELL * scale, j * CELL * scale))
    img.save(path)


def main(out):
    os.makedirs(out, exist_ok=True)
    for layer in P.LAYERS:
        if layer == "hair_back" or not P.VARIANTS[layer]:
            continue
        catalogue_sheet(os.path.join(out, f"catalogue_{layer}.png"), layer)
    rows_sheet(os.path.join(out, "rows_default.png"), mannequin({"cape": (1, (200, 60, 50))}))
    print("previews ->", out)


if __name__ == "__main__":
    main(sys.argv[1] if len(sys.argv) > 1 else os.path.join(HERE, "..", "..", "preview", "cosmetics"))
