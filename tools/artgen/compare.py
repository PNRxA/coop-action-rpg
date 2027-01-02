"""Before / after sheets and GIFs of any art group: the art at a git ref (left) | the working
tree (right), same frames in the same order.

    python3 tools/artgen/compare.py enemies:stonehorn props:chest,lever
    python3 tools/artgen/compare.py tiles:ruins backgrounds:ruins --ref origin/main
    python3 tools/artgen/compare.py --changed            # every group with changed files
    python3 tools/artgen/compare.py --list               # groups and their members

    --ref REF    what "current" is (default: where this branch left origin/main)
    --out DIR    default previews-tmp/compare (don't commit it outside a previews commit)
    --no-gifs    sheets only

Groups: enemies, props, tiles, backgrounds, npcs, icons, ui, vfx, companions, lodgings, lights,
fonts, characters. `group:a,b` picks members (an enemy brings its effect sheets). Writes
DIR/sheets/<group>_<member>_{1x,4x}.png and DIR/gifs/<group>_<member>_<animation>.gif.
"""
from __future__ import annotations

import argparse
import functools
import io
import json
import os
import subprocess
from concurrent.futures import ProcessPoolExecutor

from PIL import Image, ImageChops, ImageDraw, ImageFont

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.abspath(os.path.join(HERE, "..", ".."))
ASSETS = os.path.join(ROOT, "godot", "assets")
BG, PAPER = (43, 34, 57, 255), (24, 20, 32, 255)
TITLE, OLD, NEW = (240, 226, 190, 255), (170, 160, 180, 255), (252, 198, 88, 255)
MAX_WIDTH = 1200        # px of frames per side and row at 1x; longer rows wrap


# --- reading both versions -------------------------------------------------------------------
class Source:
    """The working tree and one git ref."""

    def __init__(self, ref):
        self.ref = ref

    def git(self, *args):
        return subprocess.run(["git", "-C", ROOT, *args], capture_output=True, check=False)

    def new(self, rel):
        path = os.path.join(ASSETS, rel)
        return Image.open(path).convert("RGBA") if os.path.exists(path) else None

    @functools.lru_cache(maxsize=8)
    def old(self, rel):
        r = self.git("show", f"{self.ref}:godot/assets/{rel}")
        return Image.open(io.BytesIO(r.stdout)).convert("RGBA") if r.returncode == 0 else None

    def changed(self, rel):
        a, b = self.old(rel), self.new(rel)
        return a is None or b is None or a.size != b.size or ImageChops.difference(a, b).getbbox(alpha_only=False) is not None


def manifest(rel):
    with open(os.path.join(ASSETS, rel)) as f:
        return json.load(f)


def path_of(entry):
    return entry["sheet"].replace("res://assets/", "")


# --- groups: {member: [Row]} -----------------------------------------------------------------
class Row:
    """One labelled strip: boxes cut from the same file in both versions. fps makes it a GIF."""

    def __init__(self, label, rel, boxes, fps=None, loop=True, zoom=(1, 4)):
        self.label, self.rel, self.boxes, self.fps, self.loop, self.zoom = label, rel, boxes, fps, loop, zoom


def anim_rows(entry, prefix=""):
    rel, (cw, ch), cols = path_of(entry), entry["cell"], entry.get("columns")
    out = []
    for name, a in entry["animations"].items():
        cells = [(a["row"], a.get("col", 0) + i) for i in range(a["frames"])]
        if "col" in a:
            cells = [divmod(r * cols + c, cols) for r, c in cells]
        boxes = [(c * cw, r * ch, c * cw + cw, r * ch + ch) for r, c in cells]
        out.append(Row(prefix + name, rel, boxes, a.get("fps") if len(boxes) > 1 else None, a.get("loop", True)))
    return out


def whole(rel, label=None, zoom=(1, 4)):
    path = os.path.join(ASSETS, rel)
    with Image.open(path) as im:
        return [Row(label or os.path.basename(rel), rel, [(0, 0, *im.size)], zoom=zoom)]


def enemies():
    out = {}
    for key, e in manifest("enemies/enemies.json").items():
        out[key] = anim_rows(e)
        for fk, fe in e.get("fx", {}).items():
            out[key] += whole(path_of(fe), fk) if "cut" in fe else anim_rows(fe, f"{fk}: ")
    return out


def sheets(rel):
    return lambda: {k: anim_rows(e) for k, e in manifest(rel).items()}


def tiles():
    return {f[:-10]: whole(f"tiles/{f}") for f in sorted(os.listdir(os.path.join(ASSETS, "tiles")))
            if f.endswith("_tiles.png")}


def backgrounds():
    out = {}
    for layer in manifest("backgrounds/backgrounds.json")["layers"]:
        rel = f"backgrounds/{layer['name']}.png"
        rows = out.setdefault(layer["biome"], [])
        rows += whole(rel, zoom=(1,))
        rows.append(Row(f"{layer['name']}, middle", rel, [(160, 135, 480, 315)], zoom=(4,)))
    return out


def icons():
    ids = manifest("ui/ui.json")["icons"]["items"]
    out = {}
    for it in ids:
        (c, r), kind = it["atlas"], it["id"].split("_")[0]
        out.setdefault(kind, []).append((c * 16, r * 16, c * 16 + 16, r * 16 + 16))
    return {k: [Row(k, "ui/icons.png", v)] for k, v in out.items()}


def vfx():
    out = {}
    for key, v in manifest("vfx/vfx.json").items():
        rel, (cw, ch) = v.get("path", f"vfx/{key}.png").replace("res://assets/", ""), v["cell"]
        n = v.get("frames") or len(v.get("glyphs", " "))
        out[key] = [Row(name, rel, [(c * cw, r * ch, c * cw + cw, r * ch + ch) for c in range(n)],
                        v.get("fps") if "glyphs" not in v else None, v.get("loop", False))
                    for name, r in v.get("rows", {"frames": 0}).items()]
    return out


def files(folder, deep=False):
    def members():
        out = {}
        for base, _, names in sorted(os.walk(os.path.join(ASSETS, folder))):
            for f in sorted(names):
                if f.endswith(".png") and (deep or base == os.path.join(ASSETS, folder)):
                    rel = os.path.relpath(os.path.join(base, f), ASSETS)
                    with Image.open(os.path.join(ASSETS, rel)) as im:
                        zoom = (1,) if im.width > 500 else (1, 4)
                    out[f[:-4]] = whole(rel, zoom=zoom)
        return out
    return members


def companions():
    """Each companion: the rows of its first colour, then those of the others, then the glow; the accessories whole."""
    a = manifest("companions/companions.json")
    names = sorted(f[:-4] for f in os.listdir(os.path.join(ASSETS, "companions")) if f.endswith(".png"))
    n = len(a["animations"])
    out = {k: whole(f"companions/{k}.png") + whole(f"companions/{k}_glow.png") for k in ("accessories",) if k in names}
    for k in names:
        if k.endswith("_glow") or k in out:
            continue
        out[k] = []
        for colour in range(a.get("colours", 1)):
            rows = {name: {**v, "row": v["row"] + colour * n} for name, v in a["animations"].items()}
            entry = {"sheet": f"companions/{k}.png", "cell": a["cell"], "animations": rows}
            out[k] += anim_rows(entry, f"colour {colour}: " if colour else "")
        out[k] += anim_rows({**entry, "sheet": f"companions/{k}_glow.png", "animations": a["animations"]}, "glow: ")
    return out


def characters():
    a = manifest("characters/anim.json")
    out = {}
    for layer in a["layer_order"]:
        for v in manifest("characters/parts.json")["layers"][layer]["variants"]:
            out[v["id"]] = anim_rows({"sheet": v["path"], **a})
    return out


GROUPS = {"enemies": enemies, "props": sheets("props/props.json"), "tiles": tiles, "backgrounds": backgrounds,
          "npcs": sheets("npcs/npcs.json"), "icons": icons, "ui": files("ui", deep=True), "vfx": vfx,
          "companions": companions,
          "lodgings": files("lodgings"), "lights": files("lights"), "fonts": files("fonts"),
          "characters": characters}


# --- drawing ---------------------------------------------------------------------------------
def crops(img, boxes):
    if img is None:
        return [Image.new("RGBA", (b[2] - b[0], b[3] - b[1])) for b in boxes]
    return [img.crop(b) for b in boxes]


def sheet(src, title, rows, scale, path, gap=2):
    f1, f2 = ImageFont.load_default(11 if scale == 1 else 18), ImageFont.load_default(10 if scale == 1 else 15)
    lab, head, mid = (13, 34, 16) if scale == 1 else (20, 52, 28)
    lines = []                                  # (label or "", row, boxes)
    for r in rows:
        w = r.boxes[0][2] - r.boxes[0][0] + gap
        per = max(1, MAX_WIDTH // w)
        lines += [(r.label if i == 0 else "", r, r.boxes[i:i + per]) for i in range(0, len(r.boxes), per)]
    size = lambda bs: (sum(b[2] - b[0] + gap for b in bs) - gap, max(b[3] - b[1] for b in bs))
    side = max(max(size(b)[0] for _, _, b in lines) * scale, 150)
    height = head + sum((lab if t else 0) + size(b)[1] * scale + 4 for t, _, b in lines) + 6
    out = Image.new("RGBA", (side * 2 + mid + 12, height), PAPER)
    d = ImageDraw.Draw(out)
    d.text((6, 2), f"{title} ({scale}x)", font=f1, fill=TITLE)
    d.text((6, head / 2), f"CURRENT ({src.ref[:12]})", font=f1, fill=OLD)
    d.text((6 + side + mid, head / 2), "REDRAWN", font=f1, fill=NEW)
    y = head
    for label, r, boxes in lines:
        if label:
            d.text((6, y), label, font=f2, fill=OLD)
            y += lab
        h = size(boxes)[1] * scale
        for x0, img in ((6, src.old(r.rel)), (6 + side + mid, src.new(r.rel))):
            out.paste(BG, (x0, y, x0 + side, y + h))
            x = x0
            for f in crops(img, boxes):
                out.alpha_composite(f.resize((f.width * scale, f.height * scale), Image.NEAREST), (x, y))
                x += (f.width + gap) * scale
        y += h + 4
    os.makedirs(os.path.dirname(path), exist_ok=True)
    out.convert("RGB").save(path, optimize=True)


def gif(src, row, path, scale=4, hold=6):
    """One loop, current left, redrawn right. A one-shot animation holds its last frame."""
    out, times = [], []
    pairs = list(zip(crops(src.old(row.rel), row.boxes), crops(src.new(row.rel), row.boxes)))
    w, h = pairs[0][0].size
    f = ImageFont.load_default(13)
    for i, pair in enumerate(pairs):
        im = Image.new("RGBA", ((w * 2 + 6) * scale, h * scale + 20), PAPER)
        d = ImageDraw.Draw(im)
        for k, (name, col) in enumerate((("current", OLD), ("redrawn", NEW))):
            x = k * (w + 6) * scale
            d.text((x + 4, 2), name, font=f, fill=col)
            im.paste(BG, (x, 20, x + w * scale, 20 + h * scale))
            im.alpha_composite(pair[k].resize((w * scale, h * scale), Image.NEAREST), (x, 20))
        out.append(im.convert("RGB"))
        last = not row.loop and i == len(pairs) - 1
        times.append(round(100 / row.fps * (1 + hold * last)) * 10)
    strip = Image.new("RGB", (out[0].width, out[0].height * len(out)))
    for i, fr in enumerate(out):
        strip.paste(fr, (0, i * fr.height))
    pal = strip.quantize(255, method=Image.Quantize.MEDIANCUT, dither=Image.Dither.NONE)
    out = [fr.quantize(palette=pal, dither=Image.Dither.NONE) for fr in out]
    os.makedirs(os.path.dirname(path), exist_ok=True)
    out[0].save(path, save_all=True, append_images=out[1:], duration=times, loop=0, disposal=1, optimize=False)


def compare(src, group, name, rows, out, gifs=True):
    for scale in (1, 4):
        rs = [r for r in rows if scale in r.zoom]
        if rs:
            sheet(src, f"{group}: {name}", rs, scale, os.path.join(out, "sheets", f"{group}_{name}_{scale}x.png"))
    if gifs:
        for r in rows:
            if r.fps:
                gif(src, r, os.path.join(out, "gifs", f"{group}_{name}_{r.label.replace(': ', '_')}.gif"))
    return f"compared {group} {name}"


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("groups", nargs="*", help="group or group:member,member")
    ap.add_argument("--ref")
    ap.add_argument("--out", default=os.path.join(ROOT, "previews-tmp", "compare"))
    ap.add_argument("--changed", action="store_true")
    ap.add_argument("--no-gifs", action="store_true")
    ap.add_argument("--list", action="store_true")
    a = ap.parse_args()
    if a.list:
        for g, fn in GROUPS.items():
            print(f"{g}: {', '.join(fn())}")
        return
    src = Source(a.ref or "")
    if not a.ref:
        base = src.git("merge-base", "HEAD", "origin/main").stdout.decode().strip()
        src.ref = base or "HEAD"
    elif src.git("rev-parse", "--verify", a.ref + "^{commit}").returncode:
        ap.error(f"no such ref: {a.ref}")
    if not a.groups and not a.changed:
        ap.error("name a group, or use --changed (--list shows them)")
    jobs = []
    for spec in a.groups or GROUPS:
        group, _, pick = spec.partition(":")
        if group not in GROUPS:
            ap.error(f"no such group: {group} ({', '.join(GROUPS)})")
        members = GROUPS[group]()
        if pick:
            missing = [m for m in pick.split(",") if m not in members]
            if missing:
                ap.error(f"{group} has no {', '.join(missing)} (it has {', '.join(members)})")
            members = {m: members[m] for m in pick.split(",")}
        if a.changed:
            seen = {rel: src.changed(rel) for rel in {r.rel for rows in members.values() for r in rows}}
            members = {m: rows for m, rows in members.items() if any(seen[r.rel] for r in rows)}
        jobs += [(src, group, name, rows, a.out, not a.no_gifs) for name, rows in members.items()]
    with ProcessPoolExecutor() as pool:
        for f in [pool.submit(compare, *j) for j in jobs]:
            print(f.result())


if __name__ == "__main__":
    main()
