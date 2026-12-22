"""The reference images of docs/ART_STYLE.md, drawn from the shipped art: docs/art/*.png.

    python3 tools/artgen/style_refs.py
"""
from __future__ import annotations

import json
import os

import numpy as np
from PIL import Image, ImageDraw, ImageFont

import artkit as K
import raster as R

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.abspath(os.path.join(HERE, "..", ".."))
ASSETS = os.path.join(ROOT, "godot", "assets")
OUT = os.path.join(ROOT, "docs", "art")
BG, PAPER, TXT, DIM = (43, 34, 57, 255), (24, 20, 32, 255), (240, 226, 190, 255), (170, 160, 180, 255)


def font(n):
    return ImageFont.load_default(n)


def up(img, k):
    img = img if isinstance(img, Image.Image) else Image.fromarray(getattr(img, "rgba", img), "RGBA")
    return img.resize((img.width * k, img.height * k), Image.NEAREST)


def load(rel):
    return Image.open(os.path.join(ASSETS, rel)).convert("RGBA")


def cell(manifest, key, anim, frame=0):
    e = json.load(open(os.path.join(ASSETS, manifest)))[key]
    cw, ch = e["cell"]
    a = e["animations"][anim]
    im = load(e["sheet"].replace("res://assets/", ""))
    return im.crop((frame * cw, a["row"] * ch, frame * cw + cw, a["row"] * ch + ch))


def save(img, name):
    os.makedirs(OUT, exist_ok=True)
    img.convert("RGB").save(os.path.join(OUT, name + ".png"), optimize=True)


def ramps():
    names = ("STONE SLATE MOSS EARTH LEATHER HIDE FLESH BONE STEEL GOLD EMBER CRIMSON TEAL NAVY VIOLET GREY").split()
    im = Image.new("RGBA", (2 * 300, 8 * 28 + 12), PAPER)
    d = ImageDraw.Draw(im)
    for i, n in enumerate(names):
        x, y = 8 + (i // 8) * 300, 8 + (i % 8) * 28
        d.text((x, y + 4), n, font=font(13), fill=TXT)
        for k, c in enumerate(getattr(K, n)):
            d.rectangle((x + 80 + k * 34, y, x + 80 + k * 34 + 33, y + 23), fill=c)
    save(im, "ramps")


def sizes():
    """Everything on one floor line, 1x size relations at 3x."""
    items = [("player", doll()), ("Shellgrub", cell("enemies/enemies.json", "shellgrub", "idle")),
             ("Gloam Moth", cell("enemies/enemies.json", "gloam_moth", "hover")),
             ("Stonehorn", cell("enemies/enemies.json", "stonehorn", "idle")),
             ("Colossus", cell("enemies/enemies.json", "colossus", "idle")),
             ("shrine", cell("props/props.json", "checkpoint_shrine", "active", 2)),
             ("chest", cell("props/props.json", "chest", "closed"))]
    crops = [(n, im.crop(im.getbbox())) for n, im in items]
    w = sum(max(c.width * 3, 100) + 18 for _, c in crops) + 12
    h = max(c.height for _, c in crops) * 3
    im = Image.new("RGBA", (w, h * 2 + 60), BG)
    d = ImageDraw.Draw(im)
    x = 12
    for n, c in crops:
        big = up(c, 3)
        cw = max(big.width, 100)
        im.alpha_composite(big, (x + (cw - big.width) // 2, 10 + h - big.height))
        a = np.asarray(big).copy()
        a[..., :3] = (12, 9, 18)
        im.paste((92, 84, 112, 255), (x - 6, 34 + h, x + cw + 6, 40 + 2 * h))
        im.alpha_composite(Image.fromarray(a, "RGBA"), (x + (cw - big.width) // 2, 38 + 2 * h - big.height))
        d.text((x, 13 + h), f"{n} {c.height} px", font=font(12), fill=TXT)
        x += cw + 18
    save(im, "sizes")


def doll():
    out = None
    for layer, tint in (("cape/cape_02", (190, 70, 60)), ("body/body_01", (226, 172, 132)), ("bottom/bottom_01", (120, 84, 64)),
                        ("top/top_01", (90, 160, 200)), ("face/face_01", (255, 255, 255)), ("hair/hair_01", (110, 70, 50)),
                        ("weapon/weapon_01", (255, 255, 255))):
        a = np.asarray(load(f"characters/{layer}.png").crop((0, 0, 48, 48))).copy()
        a[..., :3] = a[..., :3].astype(int) * np.array(tint) // 255
        lay = Image.fromarray(a, "RGBA")
        out = lay if out is None else Image.alpha_composite(out, lay)
    return out


def do_dont():
    pts = [(5, 17), (9, 7), (19, 4), (28, 9), (30, 19), (24, 27), (11, 28)]
    good = []
    # 1 pillow shading / form shading
    a, b = K.Spr(36, 32), K.Spr(36, 32)
    m = a.blob(pts)
    a.put(m, K.STONE[1])
    e = m
    for t in (2, 3, 4):
        e = R.erode(R.erode(e))
        a.put(e, K.STONE[t])
    a.outline()
    b.solid(m, K.STONE)
    good.append(("bands along the outline", a, "light falls on a form", b))
    # 2 speckle / clusters
    a, b = K.Spr(36, 32), K.Spr(36, 32)
    a.put(m, K.EARTH[2])
    for y, x in zip(*np.nonzero(m)):
        h = R.hash01(x, y, 5)
        if h < 0.35:
            a.rgba[y, x] = K.EARTH[1 + int(h * 11) % 4]
    a.outline()
    b.solid(m, K.EARTH, tones=(1, 2, 3))
    b.put(b.line((12, 14), (16, 17), (15, 22)) & m, K.EARTH[1])
    b.put(b.blob([(20, 17), (25, 16), (26, 20), (21, 21)]) & m, K.EARTH[1])
    good.append(("speckle as texture", a, "one crack, one patch", b))
    # 3 ink inside / own dark tone inside
    a, b = K.Spr(36, 32), K.Spr(36, 32)
    parts = [[(4, 20), (6, 10), (15, 6), (18, 14), (16, 26), (7, 27)], [(16, 16), (20, 7), (29, 8), (32, 18), (28, 27), (18, 26)]]
    for k, q in enumerate(parts):
        a.solid(a.blob(q), K.HIDE, outline=K.INK)
        b.solid(b.blob(q), K.HIDE, outline=K.HIDE[0], bias=-0.22 * (k == 0))
    a.put(a.line((9, 12), (14, 24)) | a.line((22, 10), (27, 24)), K.INK)
    b.outline()
    good.append(("ink between and inside", a, "own dark tone, far part darker", b))
    # 4 grey ramp / hue shifted ramp
    a, b = K.Spr(36, 32), K.Spr(36, 32)
    grey = [tuple(int(c * k) for c in (120, 160, 70)) + (255,) for k in (0.2, 0.4, 0.65, 0.9, 1.15, 1.35)]
    a.solid(m, grey)
    b.solid(m, K.MOSS)
    good.append(("same hue, only darker", a, "shadow to blue, light to yellow", b))
    w, h, k = 36, 32, 5
    im = Image.new("RGBA", (4 * (w * k + 14) + 10, 2 * (h * k + 24) + 18), PAPER)
    d = ImageDraw.Draw(im)
    for i, (t0, s0, t1, s1) in enumerate(good):
        x = 10 + i * (w * k + 14)
        for j, (t, s, col) in enumerate(((t0, s0, (214, 96, 84, 255)), (t1, s1, (140, 200, 110, 255)))):
            y = 6 + j * (h * k + 30)
            d.text((x, y), ("don't: " if j == 0 else "do: ") + t, font=font(10), fill=col)
            im.paste(BG, (x, y + 16, x + w * k, y + 16 + h * k))
            im.alpha_composite(up(s, k), (x, y + 16))
    save(im, "do_dont")


def values():
    """Far, mid and play layer in colour and as plain values."""
    import scene
    im = scene.scene("mossgate_walk", props=True)
    im = im.crop((140, 60, 640, 330))
    g = im.convert("L").convert("RGBA")
    out = Image.new("RGBA", (1010, 270), PAPER)
    out.paste(im, (0, 0))
    out.paste(g, (510, 0))
    save(out, "values")


def motion():
    fr = [("wind-up", "windup", i) for i in range(3)] + [("strike", "charge", i) for i in range(2)] + \
         [("death", "death", i) for i in (0, 2, 4)]
    cells = [cell("enemies/enemies.json", "stonehorn", a, i) for _, a, i in fr]
    im = Image.new("RGBA", (len(cells) * 146 + 4, 164), BG)
    d = ImageDraw.Draw(im)
    for i, ((n, _, _), c) in enumerate(zip(fr, cells)):
        im.alpha_composite(up(c, 3), (4 + i * 146, 18))
        d.text((8 + i * 146, 3), n, font=font(12), fill=DIM)
    save(im, "motion")


if __name__ == "__main__":
    for fn in (ramps, sizes, do_dont, motion, values):
        fn()
        print("drew", fn.__name__)
