"""Looks at icons the way a player does: old and new in their slot frames.

    python3 tools/artgen/icon_sheet.py out.png potion_ tonic_ bomb_      # families by id prefix
    python3 tools/artgen/icon_sheet.py out.png relic_ --zoom 6 --ref origin/main

One line per icon: the old one (from the git ref) and the new one enlarged; the new silhouette;
the new one at 1x on the five rarity slots, the plain slot, a brass frame and light stone, in
grey, as seen with red-green colour blindness, and at the 12x12 of the HUD's status row and the 8x8 over heads.
"""
from __future__ import annotations

import argparse
import io
import json
import os
import subprocess

import numpy as np
from PIL import Image, ImageDraw

import icon_check
import redraw

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.abspath(os.path.join(HERE, "..", ".."))
UI = os.path.join(ROOT, "godot", "assets", "ui")
NIGHT = (36, 28, 53, 255)


def atlas_cells(sheet, items):
    return {i["id"]: sheet.crop((i["atlas"][0] * 16, i["atlas"][1] * 16, i["atlas"][0] * 16 + 16, i["atlas"][1] * 16 + 16))
            for i in items}


def old_cells(ref):
    show = lambda p: subprocess.run(["git", "-C", ROOT, "show", f"{ref}:godot/assets/ui/{p}"], capture_output=True, check=True).stdout  # noqa: E731
    return atlas_cells(Image.open(io.BytesIO(show("icons.png"))).convert("RGBA"), json.loads(show("ui.json"))["icons"]["items"])


def new_cells():
    """What the modules draw right now, without a generate."""
    with open(os.path.join(UI, "ui.json")) as f:
        items = json.load(f)["icons"]["items"]
    out = atlas_cells(Image.open(os.path.join(UI, "icons.png")).convert("RGBA"), items)
    for name, fn in redraw.tables()["ICONS"].items():
        out[name] = Image.fromarray(redraw.pixels(fn()), "RGBA")
    return out


def on(back, icon):
    b = back.copy()
    b.alpha_composite(icon, ((b.width - icon.width) // 2, (b.height - icon.height) // 2))
    return b


def backs():
    out = [Image.open(os.path.join(UI, f"slot{s}.png")).convert("RGBA")
           for s in ("_common", "_uncommon", "_rare", "_epic", "_legendary", "")]
    brass = Image.new("RGBA", (20, 20), (179, 113, 44, 255))
    brass.paste((38, 26, 40, 255), (2, 2, 18, 18))
    return out + [brass, Image.new("RGBA", (20, 20), (122, 112, 136, 255))]


def recolour(icon, fn):
    a = np.array(icon)
    a[..., :3] = np.round(np.clip(fn(a[..., :3] / 255.0), 0, 1) * 255)
    return Image.fromarray(a, "RGBA")


def grey(rgb):
    return np.repeat((rgb @ np.array([0.2126, 0.7152, 0.0722]))[..., None], 3, axis=-1)


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("out")
    ap.add_argument("prefix", nargs="+")
    ap.add_argument("--ref", default="origin/main")
    ap.add_argument("--zoom", type=int, default=6)
    ap.add_argument("--columns", type=int, default=2)
    a = ap.parse_args()
    old, new = old_cells(a.ref), new_cells()
    ids = [i for p in a.prefix for i in new if i.startswith(p)]
    z, slots = a.zoom, backs()
    big = 20 * z
    w, h = 2 * big + 80 + 8 * 22 + 30, big + 12
    cols = min(a.columns, len(ids))
    sheet = Image.new("RGBA", (cols * w, -(-len(ids) // cols) * h), (43, 34, 57, 255))
    d = ImageDraw.Draw(sheet)
    for n, name in enumerate(ids):
        x, y = n % cols * w, n // cols * h
        d.text((x + 2, y), name, fill=(240, 226, 190, 255))
        y += 11
        for k, icon in enumerate((old.get(name), new[name])):
            if icon:
                sheet.paste(on(slots[0], icon).resize((big - 4, big - 4), 0), (x + k * big, y))
        x += 2 * big
        shape = Image.new("RGBA", (16, 16), (0, 0, 0, 0))
        shape.paste((236, 226, 200, 255), (0, 0), new[name].getchannel("A"))
        sheet.alpha_composite(shape.resize((64, 64), 0), (x + 4, y + 4))
        x += 76
        for k, b in enumerate(slots):
            sheet.paste(on(b, new[name]), (x + k * 22, y + 4))
        for k, im in enumerate((recolour(new[name], grey), recolour(new[name], icon_check.simulate("deutan")),
                                recolour(new[name], icon_check.simulate("protan")), new[name].resize((12, 12), 0), new[name].resize((8, 8), 0))):
            sheet.paste(on(Image.new("RGBA", (20, 20), NIGHT), im), (x + k * 22, y + 30))
    sheet.save(a.out)
    print(f"{a.out}: {len(ids)} icons, {sheet.width}x{sheet.height}")


if __name__ == "__main__":
    main()
