"""Side-by-side sheets and GIFs: current art (left) | redrawn art (right), same frames, same order.

    python3 tools/artgen/bakeoff/compare.py        # -> previews-tmp/bakeoff/sheets, gifs
"""
from __future__ import annotations

import json
import os

import numpy as np
from PIL import Image, ImageDraw, ImageFont

import kit as K

BASE = os.path.join(K.ROOT, "previews-tmp", "bakeoff")
BG = (43, 34, 57, 255)
BG2 = (58, 64, 80, 255)
PAPER = (24, 20, 32, 255)
TXT = (240, 226, 190, 255)


def font(size):
    return ImageFont.load_default(size)


def frames(img, cell, row, n):
    cw, ch = cell
    return [img.crop((c * cw, row * ch, (c + 1) * cw, (row + 1) * ch)) for c in range(n)]


def side_by_side(name, title, rows, scales=(1, 4), gap=2):
    """rows: [(label, [current frames], [redrawn frames])]; frames of one row share a size."""
    for s in scales:
        side = max(sum(f.width for f in r[1]) + gap * (len(r[1]) - 1) for r in rows) * s
        side = max(side, 150)
        lab, head, mid = 13 if s == 1 else 20, 34 if s == 1 else 52, 16 if s == 1 else 28
        h = head + sum(lab + max(f.height for f in r[1]) * s + 4 for r in rows) + 6
        out = Image.new("RGBA", (side * 2 + mid + 12, h), PAPER)
        d = ImageDraw.Draw(out)
        f1, f2 = font(11 if s == 1 else 18), font(10 if s == 1 else 15)
        d.text((6, 2), f"{title} ({s}x)", font=f1, fill=TXT)
        d.text((6, head / 2), "CURRENT", font=f1, fill=(170, 160, 180, 255))
        d.text((6 + side + mid, head / 2), "REDRAWN", font=f1, fill=(252, 198, 88, 255))
        y = head
        for label, cur, new in rows:
            rh = max(f.height for f in cur) * s
            d.text((6, y), label, font=f2, fill=(170, 160, 180, 255))
            y += lab
            for x0, fs in ((6, cur), (6 + side + mid, new)):
                out.paste(BG, (x0, y, x0 + side, y + rh))
                x = x0
                for f in fs:
                    out.alpha_composite(f.convert("RGBA").resize((f.width * s, f.height * s), Image.NEAREST), (x, y))
                    x += (f.width + gap) * s
            y += rh + 4
        path = os.path.join(BASE, "sheets", f"{name}_{s}x.png")
        os.makedirs(os.path.dirname(path), exist_ok=True)
        out.convert("RGB").save(path, optimize=True)


def gif(name, cur, new, fps, holds=None, scale=4, bg=BG):
    """One looping GIF, current left, redrawn right. holds: {frame index: extra beats}."""
    w, h = cur[0].size
    out, times = [], []
    for i, (a, b) in enumerate(zip(cur, new)):
        im = Image.new("RGBA", ((w * 2 + 6) * scale, h * scale + 20), PAPER)
        d = ImageDraw.Draw(im)
        d.text((4, 2), "current", font=font(13), fill=(170, 160, 180, 255))
        d.text(((w + 6) * scale + 4, 2), "redrawn", font=font(13), fill=(252, 198, 88, 255))
        for x, f in ((0, a), ((w + 6) * scale, b)):
            im.paste(bg, (x, 20, x + w * scale, 20 + h * scale))
            im.alpha_composite(f.resize((w * scale, h * scale), Image.NEAREST), (x, 20))
        out.append(im.convert("RGB"))
        times.append(int(round(100 / fps * (1 + (holds or {}).get(i, 0)))) * 10)
    # one palette for all frames, so flat colours do not flicker
    strip = Image.new("RGB", (out[0].width, out[0].height * len(out)))
    for i, f in enumerate(out):
        strip.paste(f, (0, i * f.height))
    pal = strip.quantize(255, method=Image.Quantize.MEDIANCUT, dither=Image.Dither.NONE)
    out = [f.quantize(palette=pal, dither=Image.Dither.NONE) for f in out]
    path = os.path.join(BASE, "gifs", f"{name}.gif")
    os.makedirs(os.path.dirname(path), exist_ok=True)
    out[0].save(path, save_all=True, append_images=out[1:], duration=times, loop=0, disposal=1, optimize=False)


def pair(rel):
    return K.current(rel), Image.open(os.path.join(K.OUT, rel)).convert("RGBA")


def anim_rows(rel, cell, anims, prefix=""):
    a, b = pair(rel)
    return [(f"{prefix}{n}", frames(a, cell, v["row"], v["frames"]), frames(b, cell, v["row"], v["frames"]))
            for n, v in anims.items()]


def meta(rel):
    with open(os.path.join(K.CURRENT, rel)) as f:
        return json.load(f)


def player():
    import player as P
    import rig
    a = Image.fromarray(np.asarray(P.look_current(), np.uint8), "RGBA")
    b = Image.fromarray(np.asarray(P.look(), np.uint8), "RGBA")
    C = (48, 48)
    rows = [(n, frames(a, C, r, k), frames(b, C, r, k)) for r, (n, k, _, _) in enumerate(rig.ANIMS)]
    side_by_side("1_player", "1. Player: body, hair, cap, tunic, trousers, cloak, longblade", rows)
    layers = []
    for rel in ("body/body_01", "face/face_01", "hair/hair_01", "headgear/headgear_01", "top/top_01",
                "bottom/bottom_01", "cape/cape_02", "weapon/weapon_01", "weapon/weapon_02"):
        x, y = pair(f"characters/{rel}.png")
        layers.append((f"{rel} (untinted): run", frames(x, C, 1, 6), frames(y, C, 1, 6)))
    side_by_side("1_player_layers", "1. Player layers", layers)
    row = {n: (r, k, f) for r, (n, k, f, _) in enumerate(rig.ANIMS)}
    for n, holds in (("idle", {}), ("run", {}), ("slash_side", {3: 5}), ("slash_up", {3: 5}), ("death", {3: 6})):
        r, k, fps = row[n]
        gif(f"player_{n}", frames(a, C, r, k), frames(b, C, r, k), fps, holds)


def foes():
    e = meta("enemies/enemies.json")
    for key, num in (("shellgrub", "2a"), ("stonehorn", "2b")):
        m = e[key]
        side_by_side(f"{num}_{key}", f"{num[0]}. {m['name']}", anim_rows(f"enemies/{key}.png", m["cell"], m["animations"]))
        a, b = pair(f"enemies/{key}.png")
        for n, v in m["animations"].items():
            if v["frames"] > 1:
                gif(f"{key}_{n}", frames(a, m["cell"], v["row"], v["frames"]),
                    frames(b, m["cell"], v["row"], v["frames"]), v["fps"], {} if v["loop"] else {v["frames"] - 1: 6})
    # The horned brute's whole attack: wind-up held, then the charge.
    m = e["stonehorn"]
    a, b = pair("enemies/stonehorn.png")
    w, c = m["animations"]["windup"], m["animations"]["charge"]
    seq = lambda im: frames(im, m["cell"], w["row"], w["frames"]) + frames(im, m["cell"], c["row"], c["frames"]) * 2
    gif("stonehorn_attack", seq(a), seq(b), 9, {2: 3})


def boss():
    m = meta("enemies/enemies.json")["colossus"]
    rows = anim_rows("enemies/colossus.png", m["cell"], m["animations"])
    side_by_side("3_colossus", "3. Lantern Colossus", rows)
    fx = []
    for k in ("colossus_orb", "colossus_slam_fx"):
        fx += anim_rows(f"enemies/{k}.png", m["fx"][k]["cell"], m["fx"][k]["animations"], k + ": ")
    side_by_side("3_colossus_fx", "3. Colossus projectile, telegraph and shockwave", fx)
    a, b = pair("enemies/colossus.png")
    for n, holds in (("idle", {}), ("slam", {1: 4, 3: 1, 5: 4}), ("volley", {5: 4}), ("death", {5: 8})):
        v = m["animations"][n]
        gif(f"colossus_{n}", frames(a, m["cell"], v["row"], v["frames"]),
            frames(b, m["cell"], v["row"], v["frames"]), v["fps"], holds)


def biome():
    a, b = pair("tiles/ruins_tiles.png")
    side_by_side("4a_tiles", "4. Mossy Ruins tileset", [("tiles/ruins_tiles.png", [a], [b])])
    rows, crops = [], []
    for n in ("far", "mid", "near"):
        a, b = pair(f"backgrounds/ruins_bg_{n}.png")
        rows.append((f"ruins_bg_{n}", [a], [b]))
        box = {"far": (160, 90, 480, 270), "mid": (160, 180, 480, 360), "near": (0, 270, 320, 360)}[n]
        crops.append((f"ruins_bg_{n}, crop {box}", [a.crop(box)], [b.crop(box)]))
    side_by_side("4b_parallax", "4. Parallax layers, whole", rows, scales=(1,))
    side_by_side("4b_parallax_crop", "4. Parallax layers, crops", crops, scales=(4,))
    props = meta("props/props.json")
    rows = []
    for k in ("chest", "checkpoint_shrine", "breakables", "signpost", "lever", "waypoint"):
        rows += anim_rows(f"props/{k}.png", props[k]["cell"], props[k]["animations"], k + ": ")
    side_by_side("4c_props", "4. Six props", rows)


def npc():
    rows = anim_rows("npcs/wick.png", (48, 48), {"idle": {"row": 0, "frames": 4}, "talk": {"row": 1, "frames": 4}})
    a, b = pair("npcs/portraits.png")
    diff = np.any(np.asarray(a) != np.asarray(b), axis=(1, 2)).nonzero()[0]
    r = int(diff[0]) // 48
    side_by_side("5_npc_wick", "5. Wick the lamplighter, sheet and portrait",
                 rows + [("portrait: neutral, talking", frames(a, (48, 48), r, 2), frames(b, (48, 48), r, 2))])
    a, b = pair("npcs/wick.png")
    gif("wick_idle", frames(a, (48, 48), 0, 4), frames(b, (48, 48), 0, 4), 5)
    gif("wick_talk", frames(a, (48, 48), 1, 4), frames(b, (48, 48), 1, 4), 8)


def icons_ui():
    import icons_ui as U
    at = {i["id"]: i["atlas"] for i in meta("ui/ui.json")["icons"]["items"]}
    a, b = pair("ui/icons.png")

    def cells(im, ids):
        return [im.crop((at[i][0] * 16, at[i][1] * 16, at[i][0] * 16 + 16, at[i][1] * 16 + 16)) for i in ids]
    rows = []
    for ids, n in ((U.ITEMS, 6), (U.SKILLS, 6)):
        for k in range(0, len(ids), n):
            rows.append((", ".join(ids[k:k + n]), cells(a, ids[k:k + n]), cells(b, ids[k:k + n])))
    side_by_side("6_icons", "6. Item and skill icons", rows)
    rows = []
    for n in ("panel", "button_normal", "button_hover", "button_pressed", "slot", "slot_selected", "tooltip",
              "tab_active", "tab_inactive", "bar_frame", "bar_fill_hp", "bar_fill_mana", "bar_fill_xp", "hud_plate",
              "hud_portrait", "hud_portrait_back", "level_badge", "health_pip_full", "health_pip_empty", "ability_slot"):
        if os.path.exists(os.path.join(K.OUT, "ui", n + ".png")):
            a, b = pair(f"ui/{n}.png")
            rows.append((n, [a], [b]))
    side_by_side("7_ui_pieces", "7. UI frame set and HUD bars", rows)
    m = [Image.fromarray(np.asarray(U.mock_hud(r), np.uint8), "RGBA") for r in (K.CURRENT, K.OUT)]
    side_by_side("7_ui_mock", "7. The pieces assembled (mock layout)", [("mock", [m[0]], [m[1]])])


GROUPS = (player, foes, boss, biome, npc, icons_ui)


def main(only=()):
    for g in GROUPS:
        if not only or g.__name__ in only:
            g()
            print("compared", g.__name__)


if __name__ == "__main__":
    import sys
    main(sys.argv[1:])
