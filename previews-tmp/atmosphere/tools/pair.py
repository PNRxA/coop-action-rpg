#!/usr/bin/env python3
"""Now beside the mix (D), with a close-up of each: pair.py TITLE OUT.png DIR SCENE X,Y"""
import sys
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont

title, out, src, scene, at = sys.argv[1:6]
x0, y0 = (int(v) for v in at.split(","))
W, CW, CH = 1920, 954, 537
D = "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf"


def font(n):
    try:
        return ImageFont.truetype(D, n)
    except OSError:
        return ImageFont.load_default(n)


sheet = Image.new("RGB", (W, 1040), (20, 16, 28))
d = ImageDraw.Draw(sheet)
d.text((10, 10), title, font=font(30), fill=(240, 234, 222))
for i, (key, name, ink) in enumerate((("now", "NOW", (240, 234, 222)), ("d", "D  The mix", (250, 200, 96)))):
    im = Image.open(Path(src) / f"{scene}_{key}.png").convert("RGB")
    x = 4 + i * (CW + 4)
    d.text((x + 6, 54), name, font=font(26), fill=ink)
    sheet.paste(im.resize((CW, CH), Image.LANCZOS), (x, 90))
    # Close up: 477x201 of the still's pixels, twice as large.
    sheet.paste(im.crop((x0, y0, x0 + 477, y0 + 201)).resize((CW, 402), Image.NEAREST), (x, 90 + CH + 6))
sheet.save(out)
