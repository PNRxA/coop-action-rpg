"""A still of any zone without starting the game, to judge tiles, props and enemies together.

    python3 tools/artgen/scene.py mossgate_walk /tmp/walk.png --view 0,4 --scale 2 [--ambient]

A port of the parts of the client that decide which atlas cell goes where (autotile masks,
weighted centre variants, automatic decorations, shade / inlay / back wall / foreground pass). Lights,
fog and the near layer are missing: the last look is always a capture of the real game.
"""
from __future__ import annotations

import argparse
import json
import os

import numpy as np
from PIL import Image

ROOT = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", ".."))
T = 16
M32 = 0xFFFFFFFF
MX, MY = 24, 14
DIRS = [("N", 0, -1), ("NE", 1, -1), ("E", 1, 0), ("SE", 1, 1), ("S", 0, 1), ("SW", -1, 1), ("W", -1, 0),
        ("NW", -1, -1)]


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
        path = os.path.join(ROOT, "godot", "levels", f"{name}.zone")
        if not os.path.exists(path):            # the Lantern Trials' rooms
            path = os.path.join(ROOT, "godot", "levels", "trials", f"{name}.zone")
        self.id = name
        lines = open(path, encoding="utf-8").read().split("\n")
        a, b = lines.index("grid"), lines.index("end")
        self.rows = lines[a + 1:b]
        self.w, self.h = len(self.rows[0]), len(self.rows)
        self.seed = 17
        for ch in name.encode():
            self.seed = (self.seed * 31 & M32) ^ ch
        self.objects = {}
        self.biome, self.legend = "ruins", dict(BUILTIN)
        for ln in lines[:a]:
            p = ln.split()
            if p and p[0] == "biome":
                self.biome = p[1]
            elif p and p[0] == "legend":
                self.legend[p[1]] = " ".join(p[2:])
            elif p and p[0] == "place":
                self.objects[(int(p[1]), int(p[2]))] = " ".join(p[3:])
        for y, row in enumerate(self.rows):
            for x, c in enumerate(row):
                if c not in "#.=0123456789":
                    self.objects[(x, y)] = c

    def spec(self, c):
        """The legend spec of an object: a grid char or a `place` line's own text."""
        return self.legend.get(c, "") if len(c) == 1 else c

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


# Objects of a .zone file -> (manifest, sheet, animation).
BUILTIN = {"S": "shrine", "C": "chest", "G": "gate", "L": "lever", "o": "pot", "x": "crate", "^": "spikes",
           "$": "merchant", "W": "waypoint", "V": "vent", "~": "crumble", "&": "forge", "%": "stash", "!": "board",
           "E": "enemy shellgrub"}
SHEET = {"shrine": ("checkpoint_shrine", "active"), "chest": ("chest", "closed"), "gate": ("gate", "closed"),
         "lever": ("lever", "off"), "pot": ("breakables", "pot"), "crate": ("breakables", "crate"),
         "spikes": ("spikes", "static"), "merchant": ("merchant", "idle"), "waypoint": ("waypoint", "lit"),
         "vent": ("steam_vent", "idle"), "crumble": ("crumble_ledge", "solid"), "forge": ("forge", "idle"),
         "stash": ("stash_chest", "closed"), "board": ("notice_board", "idle"), "sign": ("signpost", "idle"),
         "platform": ("moving_platform", "idle"), "trials": ("trial_gate", "idle"), "lodgings": ("lodge_door", "idle"),
         "furnisher": ("lodge_cart", "idle"), "market": ("market_stall", "idle"),
         "friends_chest": ("friends_chest", "closed"),
         "mirror": ("dressing_mirror", "idle"), "conveyor": ("conveyor", "run"),
         "trial_bell": ("trial_bell", "idle"), "trial_lantern": ("trial_lantern", "lit"),
         "trial_altar": ("trial_altar", "idle"), "plate": ("trial_plate", "off")}


# The wall behind a door: a row of door_surround.png (gates: the biome's), like nodes/props.rs.
SURROUND = {"trials": "trial", "lodgings": "lodge"}


def _json(rel):
    with open(os.path.join(ROOT, "godot", rel), encoding="utf-8") as f:
        return json.load(f)


def _sprite(spec, man, biome="ruins"):
    """The first frame's manifest entry and animation of a legend spec, or None."""
    head, *rest = spec.split()
    if head in ("gate", "sign", "waypoint"):
        sheet, anim = SHEET[head]
        return man["props"].get(f"{sheet}_{biome}", man["props"][sheet]), anim
    if head == "enemy":
        e = man["enemies"][rest[0]]
        return e, next(iter(e["animations"]))
    if head == "npc":
        e = man["npcs"].get(rest[0])
        return (e, "idle") if e else None
    if head == "prop":
        return man["props"][rest[0]], next(iter(man["props"][rest[0]]["animations"]))
    if head in ("node", "station"):
        d = next(n for n in man["prof"][head + "s"] if n["id"] == rest[0])["sprite"]
        sheet, anim = d if isinstance(d, list) else (d, "idle")
        return man["props"][sheet], anim
    if head in SHEET:
        return man["props"][SHEET[head][0]], SHEET[head][1]
    return None


def scene(zone="mossgate_walk", view=(0, 4), size=(640, 360), props=True, ambient=None, extra=()):
    """RGBA picture of a zone from cell `view`, drawn from godot/assets the way the client does it,
    without lights. ambient: (r, g, b) factors (see lighting.rs). extra: [(x, y, legend spec)]."""
    z = Zone(zone)
    assets = os.path.join(ROOT, "godot", "assets")

    def load(rel):
        return Image.open(os.path.join(assets, rel.replace("res://assets/", ""))).convert("RGBA")

    meta = _json(f"assets/tiles/{z.biome}_tiles.json")
    man = {"props": _json("assets/props/props.json"), "enemies": _json("assets/enemies/enemies.json"),
           "npcs": _json("assets/npcs/npcs.json"), "prof": _json("data/professions.json")}
    ls = layers(z, meta)
    sheet = load(meta["texture"])
    vx, vy = view[0] * T, view[1] * T
    img = Image.new("RGBA", size, (0, 0, 0, 255))
    for name, k in (("far", 0.15), ("mid", 0.4)):
        own = f"backgrounds/{z.biome}_bg_{name}_{z.id}.png"
        bg = np.asarray(load(own if os.path.exists(os.path.join(assets, own)) else f"backgrounds/{z.biome}_bg_{name}.png"))
        bg = np.roll(bg, -int((vx + size[0] // 2) * k) % bg.shape[1], axis=1)
        img.alpha_composite(Image.fromarray(bg[:size[1], :size[0]].copy(), "RGBA"))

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

    placed = [(x, y, z.spec(c)) for (x, y), c in z.objects.items()] + list(extra)

    def sprite(e, anim, x, y):
        (cw, ch), (ax, ay), a = e["cell"], e["anchor"], e["animations"][anim]
        c = a.get("col", 0)
        tmp = Image.new("RGBA", size)
        tmp.paste(load(e["sheet"]).crop((c * cw, a["row"] * ch, c * cw + cw, a["row"] * ch + ch)),
                  (x - ax - vx, y - ay - vy))
        img.alpha_composite(tmp)

    cells("backwall")
    walls = man["props"].get("door_surround")
    for x, y, spec in placed if props and walls else ():
        head = spec.split()[0] if spec else ""
        row = z.biome if head == "gate" else SURROUND.get(head)
        if row in walls["animations"]:
            sprite(walls, row, x * T + 8, y * T + 16)
    cells("decor")
    cells("terrain")
    cells("shade")
    cells("inlay", (0.82, 0.8, 0.84))
    if props:
        for x, y, spec in placed:
            found = _sprite(spec, man, z.biome) if spec else None
            if found:
                sprite(*found, x * T + 8, y * T + 16 * (spec.split()[0] != "crumble"))
    cells("front")
    if ambient:
        a = np.asarray(img).astype(float)
        a[..., :3] *= ambient
        img = Image.fromarray(a.astype(np.uint8), "RGBA")
    return img


if __name__ == "__main__":
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("zone")
    ap.add_argument("out", help="PNG to write")
    ap.add_argument("--view", default="0,4", help="top-left cell x,y")
    ap.add_argument("--scale", type=int, default=2)
    ap.add_argument("--ambient", action="store_true", help="darken like the ruins at rest")
    a = ap.parse_args()
    im = scene(a.zone, tuple(int(v) for v in a.view.split(",")), ambient=(0.5, 0.47, 0.6) if a.ambient else None)
    im.resize((im.width * a.scale, im.height * a.scale), Image.NEAREST).convert("RGB").save(a.out)
