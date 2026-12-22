"""Pairs the captures of both runs: native 640x360 files, and a 2x side-by-side per scene."""
import glob
import os
import sys

from PIL import Image, ImageDraw, ImageFont

ROOT = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "..", ".."))
OUT = os.path.join(ROOT, "previews-tmp", "bakeoff", "ingame")
# Shots worth keeping: scene -> shot names in the input script.
PICK = {"walk": ("m0", "m1", "m3"), "brute": ("s00", "s04", "s06"), "hub": ("h0", "h1"),
        "boss": ("b01", "b15", "b17")}


def main(shots):
    os.makedirs(OUT, exist_ok=True)
    f = ImageFont.load_default(20)
    for scene, names in PICK.items():
        rows = []
        for n in names:
            pair = []
            for t in ("current", "redrawn"):
                p = glob.glob(os.path.join(shots, scene, t, f"*_{n}.png"))
                if p:
                    im = Image.open(p[0]).convert("RGB")
                    im.save(os.path.join(OUT, f"{scene}_{n}_{t}.png"), optimize=True)
                    pair.append(im)
            if len(pair) == 2:
                rows.append(pair)
        if not rows:
            continue
        w, h = rows[0][0].size
        sheet = Image.new("RGB", (w * 4 + 12, (h * 2 + 6) * len(rows) + 28), (24, 20, 32))
        d = ImageDraw.Draw(sheet)
        d.text((8, 2), f"CURRENT  ({scene}, in-game capture, 2x)", font=f, fill=(170, 160, 180))
        d.text((w * 2 + 20, 2), "REDRAWN", font=f, fill=(252, 198, 88))
        for r, pair in enumerate(rows):
            for c, im in enumerate(pair):
                sheet.paste(im.resize((w * 2, h * 2), Image.NEAREST), (c * (w * 2 + 12), 28 + r * (h * 2 + 6)))
        sheet.save(os.path.join(OUT, f"compare_{scene}_2x.png"), optimize=True)


if __name__ == "__main__":
    main(sys.argv[1])
