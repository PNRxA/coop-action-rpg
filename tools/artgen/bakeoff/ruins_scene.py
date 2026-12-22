"""Test scene of the bake-off: a 640x360 view of mossgate_walk drawn the way the client does it.

A port of the parts of the client that decide which atlas cell goes where (autotile masks,
weighted centre variants, automatic decorations, shade / inlay / back wall / foreground pass),
so that two tile sheets can be compared in the same place of the same map.
"""
from __future__ import annotations

import json
import os

import numpy as np
from PIL import Image

import kit

T = 16
M32 = 0xFFFFFFFF
MX, MY = 24, 14
DIRS = [("N", 0, -1), ("NE", 1, -1), ("E", 1, 0), ("SE", 1, 1), ("S", 0, 1), ("SW", -1, 1), ("W", -1, 0),
        ("NW", -1, -1)]
DIAG = {"NE": "NE", "SE": "SE", "SW": "SW", "NW": "NW"}


def cell_hash(seed, x, y):
    h = (seed ^ 0x9E3779B9) & M32
    for v in (x & M32, y & M32):
        h ^= (v * 0x85EBCA6B) & M32
        h = ((h << 13) | (h >> 19)) & M32
        h = (h * 0xC2B2AE35) & M32
    h ^= h >> 16
    h = (h * 0x7FEB352D) & M32
    return h ^ (h >> 15)


def _reduce(s):
    out = {d for d in s if len(d) == 1}
    return frozenset(out | {d for d in s if len(d) == 2 and d[0] in s and d[1] in s})


class Zone:
    """The grid of one .zone file with the client's cell queries."""

    def __init__(self, name="mossgate_walk"):
        path = os.path.join(kit.ROOT, "godot", "levels", f"{name}.zone")
        lines = open(path, encoding="utf-8").read().split("\n")
        a, b = lines.index("grid"), lines.index("end")
        self.rows = lines[a + 1:b]
        self.w, self.h = len(self.rows[0]), len(self.rows)
        self.seed = 17
        for ch in name.encode():
            self.seed = (self.seed * 31 & M32) ^ ch
        self.objects = {}
        for ln in lines[:a]:
            p = ln.split()
            if p and p[0] == "place":
                self.objects[(int(p[1]), int(p[2]))] = "node"
        for y, row in enumerate(self.rows):
            for x, c in enumerate(row):
                if c not in "#.=0123456789":
                    self.objects[(x, y)] = c

    def char(self, x, y):
        if 0 <= x < self.w and 0 <= y < self.h:
            return self.rows[y][x]
        c = self.rows[min(max(y, 0), self.h - 1)][min(max(x, 0), self.w - 1)]
        return "." if c.isdigit() else "#"

    def rock(self, x, y):
        return self.char(x, y) == "#"

    def air(self, x, y):
        return self.char(x, y) not in "#="

    def exit(self, x, y):
        return 0 <= x < self.w and 0 <= y < self.h and self.rows[y][x].isdigit()


def _decorations(z):
    out = []
    names = {"l": "lantern", "v": "vine", ",": "rocks", '"': "grass", "m": "mushrooms", "*": "crystal",
             "r": "roots", "k": "skull"}

    def place(name, x, y, h):
        opts = {"grass": 3, "rocks": 2, "debris": 2}
        if name in opts:
            out.append(((x, y), f"{name}_{h % opts[name] + 1}"))
        elif name == "vine":
            n = 0
            while n < 1 + h % 3 and z.air(x, y + n) and not z.exit(x, y + n):
                n += 1
            for i in range(n):
                out.append(((x, y + i), "vine_top" if i == 0 and n > 1 else "vine_end" if i == n - 1 else "vine_mid"))
        else:
            out.append(((x, y), name))

    for (x, y), c in z.objects.items():
        if c in names:
            place(names[c], x, y, cell_hash(z.seed, x, y))
    for y in range(z.h):
        for x in range(z.w):
            if not z.air(x, y) or z.exit(x, y) or (x, y) in z.objects:
                continue
            h = cell_hash(z.seed, x, y)
            roll = h % 100
            if z.rock(x, y + 1) and y + 1 < z.h:
                name = ("grass" if roll <= 17 else "rocks" if roll <= 21 else "mushrooms" if 24 <= roll <= 25
                        else "debris" if 26 <= roll <= 29 else None)
            elif z.rock(x, y - 1) and y > 0:
                name = "vine" if roll <= 9 else "roots" if roll <= 13 else None
            else:
                name = None
            if name:
                place(name, x, y, h >> 8)
    seen, uniq = set(), []
    for c, n in out:
        if c not in seen:
            seen.add(c)
            uniq.append((c, n))
    return uniq


def _islands(z, x0, y0, x1, y1):
    seen, out = set(), set()
    for y in range(y0, y1):
        for x in range(x0, x1):
            if (x, y) in seen or not z.rock(x, y):
                continue
            comp, edge, stack = [], False, [(x, y)]
            seen.add((x, y))
            while stack:
                cx, cy = stack.pop()
                comp.append((cx, cy))
                for n in ((cx + 1, cy), (cx - 1, cy), (cx, cy + 1), (cx, cy - 1)):
                    if not (x0 <= n[0] < x1 and y0 <= n[1] < y1):
                        edge = True
                    elif z.rock(*n) and n not in seen:
                        seen.add(n)
                        stack.append(n)
            if not edge and len(comp) <= 40:
                out.update(comp)
    return out


def layers(z, meta):
    """{layer name: [((x, y), atlas), ...]} for the whole zone with its margin."""
    x0, y0, x1, y1 = -MX, -MY, z.w + MX, z.h + MY
    by = {t["name"]: t for t in meta["tiles"]}
    terr = [(t["name"], _reduce(set(t["solid_neighbours"])), t.get("centre_weight", 1), t["atlas"])
            for t in meta["tiles"] if t["kind"] == "terrain"]
    out = {k: [] for k in ("terrain", "decor", "shade", "inlay", "backwall", "front")}

    def resolve(x, y):
        want = _reduce({d for d, dx, dy in DIRS if z.rock(x + dx, y + dy)})
        exact = [t for t in terr if t[1] == want]
        if exact:
            r = cell_hash(z.seed, x, y) % sum(t[2] for t in exact)
            for t in exact:
                if r < t[2]:
                    return t[3]
                r -= t[2]

        def cost(t):
            c = 0
            for d, _, _ in DIRS:
                w = 8 if len(d) == 1 else 2
                if d in t[1] and d not in want:
                    c += w + 1
                elif d in want and d not in t[1]:
                    c += w
            return (c, -t[2])
        return min(terr, key=cost)[3]

    for y in range(y0, y1):
        for x in range(x0, x1):
            c = z.char(x, y)
            if c == "#":
                out["terrain"].append(((x, y), resolve(x, y)))
            elif c == "=":
                k = {(0, 0): "single", (0, 1): "l", (1, 1): "m", (1, 0): "r"}[
                    (int(z.char(x - 1, y) == "="), int(z.char(x + 1, y) == "="))]
                out["terrain"].append(((x, y), by[f"oneway_{k}"]["atlas"]))
    deco = _decorations(z)
    out["decor"] = [(c, by[n]["atlas"]) for c, n in deco if n in by]

    # depth of rock (Chebyshev distance to air)
    rock = np.array([[z.rock(x, y) for x in range(x0, x1)] for y in range(y0, y1)])
    depth = np.where(rock, 6, 0)
    grown = ~rock
    for d in range(1, 6):
        p = np.pad(grown, 1)
        nxt = np.zeros_like(grown)
        for dy in range(3):
            for dx in range(3):
                nxt |= p[dy:dy + grown.shape[0], dx:dx + grown.shape[1]]
        depth[nxt & ~grown] = d
        grown = nxt

    def at(x, y):
        return int(depth[y - y0, x - x0]) if x0 <= x < x1 and y0 <= y < y1 else 6

    det = [t for t in meta["tiles"] if t["kind"] == "detail"]
    of = {}
    groups = {}
    for t in det:
        of.setdefault((t["role"], t["level"]), []).append(t["atlas"])
        if t["role"] == "inlay":
            groups.setdefault(t["group"], []).append(t)
    groups = [groups[k] for k in sorted(groups)]
    fronts = [t["atlas"] for t in det if t["role"] == "foreground"]
    isl = _islands(z, x0, y0, x1, y1)
    busy = {c for c, _ in deco} | set(z.objects)
    reserved = set()
    for y in range(y0, y1):
        for x in range(x0, x1):
            d, h = at(x, y), cell_hash(z.seed ^ 0x5BD1E995, x, y)
            if d >= 2:
                o = of[("shade", min(d - 2, 2) + 1)]
                out["shade"].append(((x, y), o[(h >> 3) % len(o)]))
                if 0 <= x < z.w and 0 <= y < z.h and h % 1000 < 28:
                    g = groups[(h >> 10) % len(groups)]
                    cells = [(x + p["part"][0], y + p["part"][1]) for p in g]
                    if all(at(*c) >= p["depth"] and c not in reserved for c, p in zip(cells, g)):
                        for (cx, cy), p in zip(cells, g):
                            out["inlay"].append(((cx, cy), p["atlas"]))
                            reserved |= {(cx + i, cy + j) for i in (-1, 0, 1) for j in (-1, 0, 1)}
            elif d == 0 and z.air(x, y) and not z.exit(x, y):
                for r in (1, 2):
                    if any(z.rock(x + i, y + j) and (x + i, y + j) not in isl
                           for i in range(-r, r + 1) for j in range(-r, r + 1) if max(abs(i), abs(j)) == r):
                        o = of[("backwall", r)]
                        out["backwall"].append(((x, y), o[(h >> 5) % len(o)]))
                        break
                if (0 <= x < z.w and 0 <= y < z.h - 1 and z.rock(x, y + 1) and (x, y) not in busy
                        and (x, y - 1) not in busy and (h >> 7) % 100 < 7):
                    out["front"].append(((x, y), fronts[(h >> 12) % len(fronts)]))
    return out


VIEW = (2, 4)          # top-left cell of the view
# Redrawn props that the map itself does not hold in this view, set on free floor cells.
EXTRA = [(30, 20, "S"), (32, 20, "W"), (39, 20, "x"), (40, 20, "x")]
PROP = {"C": ("chest", 0), "S": ("checkpoint_shrine", 1), "W": ("waypoint", 1), "o": ("breakables", 0),
        "x": ("breakables", 2), "a": ("signpost", 0), "b": ("signpost", 0), "L": ("lever", 0), "g": ("gate", 0),
        "^": ("spikes", 0)}
MOBS = {"E": "shellgrub", "K": "shellgrub", "B": "bloomspitter", "M": "gloam_moth"}


def scene(tiles_path_root, view=VIEW, size=(640, 360), background=True, light=None):
    """RGBA image of the map with tiles/ and props/ taken from `tiles_path_root` (files missing
    there come from the current assets). light: (r, g, b) factors of the biome's ambient."""
    def load(rel, own=True):
        p = os.path.join(tiles_path_root, rel)
        return Image.open(p if own and os.path.exists(p) else os.path.join(kit.CURRENT, rel)).convert("RGBA")

    meta = json.load(open(os.path.join(kit.CURRENT, "tiles", "ruins_tiles.json")))
    props = json.load(open(os.path.join(kit.CURRENT, "props", "props.json")))
    mobs = json.load(open(os.path.join(kit.CURRENT, "enemies", "enemies.json")))
    z = Zone()
    ls = layers(z, meta)
    sheet = load("tiles/ruins_tiles.png")
    vx, vy = view[0] * T, view[1] * T
    img = Image.new("RGBA", size, (0, 0, 0, 255))

    def blit(src, x, y):
        tmp = Image.new("RGBA", size)
        tmp.paste(src, (int(x), int(y)))
        img.alpha_composite(tmp)

    if background:
        cx = vx + size[0] // 2
        for name, k in (("far", 0.15), ("mid", 0.4)):
            bg = np.asarray(load(f"backgrounds/ruins_bg_{name}.png", own=False))
            img.alpha_composite(Image.fromarray(np.roll(bg, -int(cx * k) % bg.shape[1], axis=1)))

    def cells(name, dim=None):
        lay = Image.new("RGBA", size)
        for (x, y), (ac, ar) in ls[name]:
            px, py = x * T - vx, y * T - vy
            if -T < px < size[0] and -T < py < size[1]:
                lay.paste(sheet.crop((ac * T, ar * T, ac * T + T, ar * T + T)), (px, py))
        if dim:
            a = np.asarray(lay).astype(float)
            a[..., :3] *= dim
            lay = Image.fromarray(a.astype(np.uint8), "RGBA")
        img.alpha_composite(lay)

    cells("backwall")
    cells("decor")
    cells("terrain")
    cells("shade")
    cells("inlay", (0.82, 0.8, 0.84))
    objs = [(x, y, c) for (x, y), c in z.objects.items()] + EXTRA
    for x, y, c in objs:
        if c in PROP:
            key, row = PROP[c]
            m, sh = props[key], load(f"props/{key}.png")
        elif c in MOBS:
            m, sh, row = mobs[MOBS[c]], load(f"enemies/{MOBS[c]}.png", own=False), 0
        else:
            continue
        cw, ch = m["cell"]
        ax, ay = m["anchor"]
        fr = sh.crop((0, row * ch, cw, row * ch + ch))
        blit(fr, x * T + 8 - ax - vx, y * T + 16 - ay - vy)
    cells("front")
    if light:
        a = np.asarray(img).astype(float)
        a[..., :3] *= light
        img = Image.fromarray(a.astype(np.uint8), "RGBA")
    return img
