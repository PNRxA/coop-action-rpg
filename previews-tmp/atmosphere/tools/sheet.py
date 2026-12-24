#!/usr/bin/env python3
"""One labelled comparison sheet of a scene: sheet.py TITLE OUT.png DIR SCENE [X,Y]

The five looks and, in the sixth field, a detail at full pixels from X,Y: today beside the mix.
"""
import sys
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont

title, out, src, scene = sys.argv[1:5]
W, H, CW, CH, LAB = 1920, 920, 632, 356, 44
BG, INK, DIM, GOLD = (20, 16, 28), (240, 234, 222), (170, 160, 178), (250, 200, 96)
LOOKS = [
    ("now", "NOW", "the game today"),
    ("a", "A  Lantern light", "dark world, warm pools of light"),
    ("b", "B  Mist and depth", "fog, pale distance, light shafts"),
    ("c", "C  A living place", "region colours, life, moving plants"),
    ("d", "D  My mix", "a bit of each"),
]


def font(size, bold=False):
    for n in ("DejaVuSans-Bold.ttf" if bold else "DejaVuSans.ttf",):
        for d in ("/usr/share/fonts/truetype/dejavu/", ""):
            try:
                return ImageFont.truetype(d + n, size)
            except OSError:
                pass
    return ImageFont.load_default(size)


sheet = Image.new("RGB", (W, H), BG)
d = ImageDraw.Draw(sheet)
d.text((12, 14), title, font=font(34, True), fill=INK)
d.text((W - 12, 24), "same place, same moment, same camera", font=font(20), fill=DIM, anchor="ra")
x0, y0, gap = 6, 76, 6
cells = [(x0 + i * (CW + gap), y0 + j * (CH + LAB + 14)) for j in range(2) for i in range(3)]
for (key, name, note), (x, y) in zip(LOOKS, cells):
    im = Image.open(Path(src) / f"{scene}_{key}.png").convert("RGB").resize((CW, CH), Image.LANCZOS)
    sheet.paste(im, (x, y + LAB))
    d.text((x + 4, y + 6), name, font=font(25, True), fill=GOLD if key == "d" else INK)
    w = d.textlength(name, font=font(25, True))
    d.text((x + 18 + w, y + 13), note, font=font(17), fill=DIM)
# The sixth field: the mix beside today, at full pixels, a detail of the middle.
x, y = cells[5]
d.text((x + 4, y + 6), "Close up", font=font(25, True), fill=INK)
d.text((x + 150, y + 13), "left: now, right: D", font=font(17), fill=DIM)
box = [int(v) for v in sys.argv[5].split(",")] if len(sys.argv) > 5 else [640 - 157, 330]
for i, key in enumerate(("now", "d")):
    im = Image.open(Path(src) / f"{scene}_{key}.png").convert("RGB")
    sheet.paste(im.crop((box[0], box[1], box[0] + 313, box[1] + CH)), (x + i * 319, y + LAB))
sheet.save(out)
