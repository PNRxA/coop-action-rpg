"""Looks at the weapon moves while drawing them, straight from the code.

    python3 tools/artgen/moves_preview.py sheet OUT.png hammer [LOOK ...] [--scale 3] [--cells a,b]
    python3 tools/artgen/moves_preview.py gif OUT.gif hammer [LOOK] [--scale 4]   old beside new, real speed

LOOK as in `doll_look.py`; its weapon defaults to the class's plain one. `sheet`: a line per row of the
class (striking frame marked), or every cell once with `--cells all`.
"""
from __future__ import annotations

import os
import sys

from PIL import Image, ImageDraw

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import doll_look as L  # noqa: E402
import moves as M  # noqa: E402
import parts as P  # noqa: E402
import rig  # noqa: E402

CLASSES = [c for c, _, _ in P.WEAPON_INFO]
COOLDOWN = dict(zip(CLASSES, (0.34, 0.42, 0.58, 0.44, 0.22, 0.46, 0.36, 0.50)))      # sim/src/weapon.rs
# steps of an ordinary combo, as `logic/moves.rs` picks them
STEPS = {"short_blade": ("side", "side_b", "finish"), "long_blade": ("side", "finish"), "hammer": ("side",),
         "spear": ("side", "finish"), "dagger": ("side", "side_b", "side", "finish"), "axe": ("side", "side_b", "finish"),
         "staff": ("side", "finish"), "scythe": ("side", "finish")}


def row_of(rows, name):
    for n in (name, name.replace("side_b", "side").replace("finish", "side"), name.removeprefix("air_"),
              name.removeprefix("air_").replace("side_b", "side").replace("finish", "side")):
        if n in rows:
            return n
    raise KeyError(name)


def look_of(cls, text):
    if "weapon=" not in text:
        text = f"weapon={CLASSES.index(cls) + 1}" + ("," + text if text else "")
    return L.parse(text)[0]


def picture(cls, name, look):
    cells = list(M.table()[cls][0])
    i = cells.index(name)
    return Image.fromarray(L.compose(look, cls, i, rig.build(M.table()[cls][0][name])), "RGBA")


def base(row, i, look):
    r, c, _, _, sk = next(f for f in L.FRAMES if f[2] == row and f[3] == i)
    return Image.fromarray(L.compose(look, r, c, sk), "RGBA")


def sheet(path, cls, looks, scale=3, cells=None):
    table, rows = M.table()[cls]
    lines = [(None, [(c, .0) for c in (table if cells == ["all"] else cells)])] if cells else [
        (n, fr) for n, (_, fr) in rows.items()]
    cw, pad = 48 * scale, 11
    w = max(len(fr) for _, fr in lines) * cw + 4
    img = Image.new("RGBA", (w * len(looks), len(lines) * (cw + pad)), L.BG)
    d = ImageDraw.Draw(img)
    for k, text in enumerate(looks):
        look = look_of(cls, text)[1]
        for j, (n, fr) in enumerate(lines):
            for i, (c, s) in enumerate(fr):
                x, y = k * w + i * cw, j * (cw + pad)
                img.alpha_composite(picture(cls, c, look).resize((cw, cw), Image.NEAREST), (x, y + pad))
                hit = n and rows[n][0] == i
                d.text((x + 2, y), f"{n + ' ' if n and not i else ''}{c}{' ' + str(round(s * 1000)) if s else ''}",
                       fill=(255, 140, 110, 255) if hit else (249, 217, 108, 255))
    img.convert("RGB").save(path)


def timeline(cls, look, new):
    """Pictures per 1/50 s of: the combo on the ground, up, down and in the air, with pauses."""
    rows = M.table()[cls][1]
    idle = base("idle", 0, look)
    fall = base("fall", 0, look)
    out = [idle] * 15
    old = {"side": "slash_side", "side_b": "slash_side", "finish": "slash_side", "up": "slash_up", "down": "slash_down"}
    plan = [(s, False) for s in STEPS[cls]] + [(None, False), ("up", False), (None, False), ("down", True), (None, True)]
    plan += [("air_" + s, True) for s in STEPS[cls]] + [(None, True), ("air_up", True), (None, True)]
    for step, air in plan:
        rest = fall if air else idle
        if step is None:
            out += [rest] * 18
            continue
        n = round(max(COOLDOWN[cls], 0.24) * 50)
        for i in range(n):
            t = i / 50 + 1e-6
            if new:
                fr = rows[row_of(rows, step)][1]
                at, pic = 0.0, rest
                for c, s in fr:
                    if at <= t < at + s:
                        pic = picture(cls, c, look) if t < M.SWING or not air else rest
                    at += s
            else:
                pic = base(old[step.removeprefix("air_")], min(3, int(t * 18)), look) if t < M.SWING else rest
            out.append(pic)
    return out


def gif(path, cls, text, scale=4):
    look = look_of(cls, text)[1]
    a, b = timeline(cls, look, False), timeline(cls, look, True)
    cw = 48 * scale
    out = []
    for p, q in zip(a, b):
        f = Image.new("RGBA", (cw * 2, cw), L.BG)
        f.alpha_composite(p.resize((cw, cw), Image.NEAREST), (0, 0))
        f.alpha_composite(q.resize((cw, cw), Image.NEAREST), (cw, 0))
        out.append(f.convert("RGB"))
    pics, times = [], []                                                  # runs of one picture are one frame
    for f in out:
        if pics and f.tobytes() == pics[-1].tobytes():
            times[-1] += 20
        else:
            pics.append(f)
            times.append(20)
    pal = Image.new("RGB", (cw * 2, cw * min(len(pics), 24)))
    for i, f in enumerate(pics[:24]):
        pal.paste(f, (0, i * cw))
    pal = pal.quantize(255, dither=0)
    pics = [f.quantize(palette=pal, dither=0) for f in pics]
    pics[0].save(path, save_all=True, append_images=pics[1:], duration=times, loop=0, optimize=False)


def main(args):
    opts = {}
    while any(a.startswith("--") for a in args):
        i = next(i for i, a in enumerate(args) if a.startswith("--"))
        opts[args[i][2:]] = args[i + 1]
        del args[i:i + 2]
    kind, path, cls, *looks = args
    import moves_poses
    moves_poses.MOVES.setdefault(cls, moves_poses.DRAWN[cls]())                 # also one not shipped yet
    if kind == "gif":
        gif(path, cls, looks[0] if looks else "cape=1", int(opts.get("scale", 4)))
    else:
        sheet(path, cls, looks or ["cape=1"], int(opts.get("scale", 3)), opts["cells"].split(",") if "cells" in opts else None)


if __name__ == "__main__":
    main(sys.argv[1:])
