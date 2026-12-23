"""The companions on one sheet, straight from the drawings:

    python3 tools/artgen/companions_preview.py OUT.png [id ...]
    python3 tools/artgen/companions_preview.py OUT.png --found [id ...]    # the found accessories on everyone

Each one 4x: the four rows of its first colour, the other three colours, and its three accessories on
one frame of every row; a strip at 1x shows how much of it is left in the game.
"""
from __future__ import annotations

import os
import sys

from PIL import Image, ImageDraw, ImageFont

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
from companions_data import ACCESSORIES, COMPANIONS, FOUND, ROWS  # noqa: E402
from redraw import companions_sheets as sheets, companions_wear as wear  # noqa: E402

CELL, SCALE, PAD = 16, 4, 8                   # PAD: room around a cell for what is worn
BG, TEXT, DIM = "#2b2239", "#f4e9d2", "#a69db0"
NUMS = {aid: k for k, (aid, *_) in enumerate(ACCESSORIES)}
AT = {aid: at for aid, _, _, at in ACCESSORIES}


def dressed(sheet, anchors, frame, aid=None, colour=0, swing=None):
    """Frame 0..15 of a companion wearing `aid`, in a cell with PAD pixels around it."""
    r, c = divmod(frame, 4)
    out = Image.new("RGBA", (CELL + 2 * PAD, CELL + 2 * PAD))
    y = (colour * 4 + r) * CELL
    out.alpha_composite(sheet.crop((c * CELL, y, (c + 1) * CELL, y + CELL)), (PAD, PAD))
    if aid:
        (x, y), (px, py), n = anchors[AT[aid]][frame], wear.PIVOT[AT[aid]], wear.CELL
        k, row = c if swing is None else swing, NUMS[aid]
        thing = Image.fromarray(wear.sheet()).crop((k * n, row * n, (k + 1) * n, (row + 1) * n))
        out.alpha_composite(thing, (PAD + x - px, PAD + y - py))
    return out


def panel(row, anchors):
    """One companion: rows of frames, then colours, then accessories."""
    cid, num, name, colours, wears = row[0], row[1], row[2], row[8], row[9]
    sheet = Image.fromarray(sheets.sheet(cid))
    step = (CELL + 4) * SCALE
    big = (CELL + 2 * PAD) * SCALE
    out = Image.new("RGBA", (4 * step + 3 * step + 4 * (big - 24) + 40, 4 * step + 34), BG)
    d, f = ImageDraw.Draw(out), ImageFont.load_default(15)
    small = ImageFont.load_default(11)
    d.text((8, 6), f"{num} {name}", font=f, fill=TEXT)
    zoom = lambda im: im.resize((im.width * SCALE, im.height * SCALE), Image.NEAREST)
    for k in range(16):
        r, c = divmod(k, 4)
        out.alpha_composite(zoom(sheet.crop((c * CELL, r * CELL, (c + 1) * CELL, (r + 1) * CELL))), (8 + c * step, 30 + r * step))
    x = 4 * step + 14
    for k in (1, 2, 3):
        for r in (0, 2, 3):
            y = (k * 4 + r) * CELL
            out.alpha_composite(zoom(sheet.crop((0, y, CELL, y + CELL))), (x + (k - 1) * step, 44 + (r - (r > 0)) * step))
        d.text((x + (k - 1) * step, 30), colours[k][0], font=small, fill=DIM)
        out.alpha_composite(sheet.crop((0, k * 64, CELL, k * 64 + CELL)), (x + (k - 1) * step + 24, 44 + 3 * step))
    x += 3 * step + 4
    for j, aid in enumerate(wears):
        d.text((x + 6, 30 + j * (step + 24)), aid, font=small, fill=DIM)
        for r in range(4):
            im = zoom(dressed(sheet, anchors, r * 4 + (1 if r else 0), aid))
            out.alpha_composite(im.crop((8, 12, big - 8, big - 8)), (x + r * (big - 24), 34 + j * (step + 24)))
    return out


def contact(ids=()):
    anchors = sheets.anchors()
    rows = [r for r in COMPANIONS if not ids or r[0] in ids]
    panels = [panel(r, anchors[r[0]]) for r in rows]
    cols = min(2, len(panels))
    w, h = panels[0].width + 8, panels[0].height + 8
    out = Image.new("RGBA", (cols * w, (len(panels) + cols - 1) // cols * h), "#1b1626")
    for k, p in enumerate(panels):
        out.paste(p, (k % cols * w + 4, k // cols * h + 4))
    return out


def found(ids=()):
    """The accessories that are found, not brought by bonding: a row each, on a frame of every companion."""
    anchors = sheets.anchors()
    who = [r[0] for r in COMPANIONS if not ids or r[0] in ids]
    big, step = 26 * SCALE, 22 * SCALE
    out = Image.new("RGBA", (8 + len(who) * step + 24, len(FOUND) * (big + 14) + 4), BG)
    d, small = ImageDraw.Draw(out), ImageFont.load_default(11)
    drawn = {cid: Image.fromarray(sheets.sheet(cid)) for cid in who}
    for j, aid in enumerate(FOUND):
        d.text((8, 2 + j * (big + 14)), aid, font=small, fill=DIM)
        for k, cid in enumerate(who):
            im = dressed(drawn[cid], anchors[cid], (0, 4, 9, 12)[k % 4], aid, swing=k % 4).crop((3, 3, 29, 29))
            out.alpha_composite(im.resize((big, big), Image.NEAREST), (8 + k * step, 14 + j * (big + 14)))
            out.alpha_composite(im, (8 + k * step, 14 + j * (big + 14)))
    return out


if __name__ == "__main__":
    assert len(sys.argv) > 1, __doc__
    if "--found" in sys.argv:
        sys.argv.remove("--found")
        contact = found
    unknown = set(sys.argv[2:]) - set(sheets.IDS)
    assert not unknown, f"no such companion: {sorted(unknown)}"
    contact(sys.argv[2:]).convert("RGB").save(sys.argv[1])
    print("wrote", sys.argv[1], f"({', '.join(r[0] for r in ROWS)}; colours; accessories)")
