"""Builds every preview image into preview/ (contact sheets, GIFs, mock scene)."""
from __future__ import annotations

import json
import os

import numpy as np
from PIL import Image

import compose as C
import preview as PV
import rig
import tiles

BG = (58, 52, 74, 255)


def load(p):
    return np.array(Image.open(p).convert("RGBA"))


def on(img, bg=BG):
    base = np.zeros_like(img)
    base[...] = bg
    return C.over(base, img)


def up(a, k):
    return Image.fromarray(a, "RGBA").resize((a.shape[1] * k, a.shape[0] * k), Image.NEAREST)


def blit(dst, src, x, y):
    h, w = src.shape[:2]
    x0, y0 = max(0, x), max(0, y)
    x1, y1 = min(dst.shape[1], x + w), min(dst.shape[0], y + h)
    if x1 <= x0 or y1 <= y0:
        return
    dst[y0:y1, x0:x1] = C.over(dst[y0:y1, x0:x1], src[y0 - y:y1 - y, x0 - x:x1 - x])


def flip(a):
    return a[:, ::-1].copy()


def scene(root, out, sheets):
    S = np.zeros((360, 640, 4), dtype=np.uint8)
    far = load(os.path.join(root, "backgrounds/ruins_bg_far.png"))
    mid = load(os.path.join(root, "backgrounds/ruins_bg_mid.png"))
    near = load(os.path.join(root, "backgrounds/ruins_bg_near.png"))
    S[...] = np.roll(far, -60, axis=1)
    blit(S, np.roll(mid, -150, axis=1), 0, 0)
    m = [
        "########################################",
        "####.....######.........################",
        "##.........##...............####...#####",
        "#...........................#.......####",
        "#...................................####",
        "#....................................###",
        "#.....................................##",
        "#.......................===...........##",
        "#...........###.........................",
        "#...........###.........................",
        "#.......................................",
        "#................................==.....",
        "#.......................................",
        "#.......===.............................",
        "#...................#####...............",
        "#.................#########.............",
        "#######.........#############......#####",
        "#########......################...######",
        "###########################################"[:40],
        "########################################",
        "########################################",
        "########################################",
        "########################################",
    ]
    # open the top so the cave ceiling is just a band
    m = [r if i < 2 or i > 14 else r for i, r in enumerate(m)]
    tm = tiles.autotile(m)
    blit(S, tm[:360], 0, 0)
    tsheet = load(os.path.join(root, "tiles/ruins_tiles.png"))
    meta = json.load(open(os.path.join(root, "tiles/ruins_tiles.json")))
    tl = {t["name"]: t["atlas"] for t in meta["tiles"]}

    def tile(name, x, y):
        c, r = tl[name]
        blit(S, tsheet[r * 16:(r + 1) * 16, c * 16:(c + 1) * 16], x * 16, y * 16)
    for x, n in ((2, "grass_1"), (4, "grass_2"), (19, "grass_3"), (22, "mushrooms"), (25, "rocks_1"),
                 (36, "crystal"), (38, "grass_2"), (17, "skull")):
        yy = 15 if x in (19, 22, 25) else (14 if x in (17,) else 15)
        # find surface row
        for y in range(1, 22):
            if m[y][x] == "#" and m[y - 1][x] == ".":
                tile(n, x, y - 1)
                break
    tile("vine_top", 6, 2), tile("vine_mid", 6, 3), tile("vine_end", 6, 4)
    tile("vine_top", 31, 4), tile("vine_end", 31, 5)
    tile("lantern", 13, 1 + 1), tile("lantern", 27, 2)
    tile("roots", 3, 1 + 1), tile("roots", 21, 1 + 1)
    rows = {n: i for i, (n, *_r) in enumerate(rig.ANIMS)}

    def char(oi, anim, f, x_feet, y_feet, mirror=False):
        c = C.cell(sheets[oi], rows[anim], f)
        if mirror:
            c = flip(c)
        blit(S, c, x_feet - 24, y_feet - 46)

    def surf(xp, row0=3):
        c = xp // 16
        for y in range(row0, len(m)):
            if m[y][c] in "#=" and m[y - 1][c] == ".":
                return y * 16 - 1
        return 300

    vfx = load(os.path.join(root, "vfx/slash_arc.png"))
    spark = load(os.path.join(root, "vfx/hit_spark.png"))
    grub = load(os.path.join(root, "enemies/shellgrub.png"))
    moth = load(os.path.join(root, "enemies/gloam_moth.png"))
    puff = load(os.path.join(root, "vfx/dash_puff.png"))
    land = load(os.path.join(root, "vfx/land_dust.png"))
    spk = load(os.path.join(root, "vfx/pickup_sparkle.png"))
    icons = load(os.path.join(root, "ui/icons.png"))
    # player 1 slashing a shellgrub on the hill
    gy = surf(300, 10)
    char(0, "slash_side", 1, 292, gy)
    blit(S, vfx[0:64, 64:128], 292 - 32, gy - 16 - 32)
    blit(S, flip(grub[0:32, 0:32]), 316, gy - 31)
    blit(S, spark[:, 32:64], 312, gy - 28)
    # player 2 running on the left floor, player 5 dashing
    g2 = surf(120, 10)
    char(1, "run", 2, 120, g2)
    char(4, "dash", 1, 70, g2)
    blit(S, puff[:, 32:64], 70 - 32, g2 - 24)
    # player 3 jumping up toward the platform, player 4 idle on the right ledge
    char(2, "jump", 1, 410, 170)
    g4 = surf(560, 10)
    char(3, "idle", 0, 560, g4)
    blit(S, land[:, 48:96], 560 - 24, g4 - 15)
    # moths
    blit(S, moth[0:32, 32:64], 470, 120)
    blit(S, moth[32:64, 64:96], 210, 120)
    # dropped loot
    gl = surf(200, 10)
    blit(S, icons[16:32, 112:128], 196, gl - 15)
    blit(S, spk[:, 16:32], 200, gl - 24)
    blit(S, icons[16:32, 96:112], 176, gl - 15)
    blit(S, np.roll(near, -200, axis=1), 0, 0)
    # HUD
    full = load(os.path.join(root, "ui/health_pip_full.png"))
    empty = load(os.path.join(root, "ui/health_pip_empty.png"))
    for i in range(5):
        blit(S, full if i < 4 else empty, 8 + i * 13, 8)
    panel = load(os.path.join(root, "ui/panel.png"))
    slot = load(os.path.join(root, "ui/slot.png"))
    slot_sel = load(os.path.join(root, "ui/slot_selected.png"))
    sel = load(os.path.join(root, "ui/selector_0.png"))
    pw, ph = 6 * 22 + 10, 32
    px, py = 640 - pw - 8, 8
    P = nine(panel, pw, ph, 6)
    blit(S, P, px, py)
    ic = [(0, 0), (2, 0), (5, 1), (6, 1), (7, 1), (0, 2)]
    for i, (c, r) in enumerate(ic):
        sx, sy = px + 6 + i * 22, py + 6
        blit(S, slot_sel if i == 1 else slot, sx, sy)
        blit(S, icons[r * 16:(r + 1) * 16, c * 16:(c + 1) * 16], sx + 2, sy + 2)
    blit(S, sel, px + 6 + 22 - 2, py + 4)
    coin = icons[16:32, 96:112]
    blit(S, coin, 8, 24)
    up(S, 2).save(os.path.join(out, "mock_scene.png"))
    Image.fromarray(S, "RGBA").save(os.path.join(out, "mock_scene_1x.png"))


def nine(src, w, h, mg):
    out = np.zeros((h, w, 4), dtype=np.uint8)
    sh, sw = src.shape[:2]
    xs = [(0, mg, 0, mg), (mg, w - mg, mg, sw - mg), (w - mg, w, sw - mg, sw)]
    ys = [(0, mg, 0, mg), (mg, h - mg, mg, sh - mg), (h - mg, h, sh - mg, sh)]
    for dy0, dy1, sy0, sy1 in ys:
        for dx0, dx1, sx0, sx1 in xs:
            piece = Image.fromarray(src[sy0:sy1, sx0:sx1]).resize((dx1 - dx0, dy1 - dy0), Image.NEAREST)
            out[dy0:dy1, dx0:dx1] = np.array(piece)
    return out


def sheets_preview(root, out):
    def sheet(path, k, bg=BG):
        a = load(os.path.join(root, path))
        up(on(a, bg), k).save(os.path.join(out, os.path.basename(path).replace(".png", "_x%d.png" % k)))
    sheet("enemies/shellgrub.png", 5)
    sheet("enemies/gloam_moth.png", 5)
    sheet("tiles/ruins_tiles.png", 5)
    sheet("vfx/slash_arc.png", 4)
    # misc vfx + ui board
    parts = ["vfx/hit_spark.png", "vfx/dash_puff.png", "vfx/land_dust.png", "vfx/pickup_sparkle.png",
             "ui/icons.png", "ui/health_pip_full.png", "ui/health_pip_empty.png", "ui/panel.png",
             "ui/button_normal.png", "ui/button_hover.png", "ui/button_pressed.png", "ui/slot.png",
             "ui/slot_selected.png", "ui/selector_0.png", "ui/selector_1.png", "ui/pointer.png"]
    imgs = [load(os.path.join(root, p)) for p in parts]
    W = 260
    y = 2
    x = 2
    rowh = 0
    board = np.zeros((200, W, 4), dtype=np.uint8)
    board[...] = BG
    for im in imgs:
        h, w = im.shape[:2]
        if x + w > W:
            x = 2
            y += rowh + 4
            rowh = 0
        blit(board, im, x, y)
        x += w + 4
        rowh = max(rowh, h)
    board = board[:y + rowh + 2]
    up(board, 4).save(os.path.join(out, "vfx_ui_board.png"))
    # backgrounds stacked (2 copies side by side to show horizontal tiling)
    far = load(os.path.join(root, "backgrounds/ruins_bg_far.png"))
    mid = load(os.path.join(root, "backgrounds/ruins_bg_mid.png"))
    near = load(os.path.join(root, "backgrounds/ruins_bg_near.png"))
    comp = C.over(C.over(far, mid), near)
    Image.fromarray(np.concatenate([comp, comp], axis=1)).save(os.path.join(out, "backgrounds_tiled_x2.png"))


def main(root, out):
    os.makedirs(out, exist_ok=True)
    sheets = PV.character_sheets(root, out)
    sheets_preview(root, out)
    scene(root, out, sheets)
    scene_crystal(root, out, sheets)
    PV.parts_catalog(root, out)
    gifs_all(root, out, sheets)
    anim_strips(root, out, sheets)
    boards(root, out)


def _sheet_cell(a, cw, ch, r, c):
    return a[r * ch:(r + 1) * ch, c * cw:(c + 1) * cw]


def scene_crystal(root, out, sheets):
    S = np.zeros((360, 640, 4), dtype=np.uint8)
    far = load(os.path.join(root, "backgrounds/crystal_bg_far.png"))
    mid = load(os.path.join(root, "backgrounds/crystal_bg_mid.png"))
    near = load(os.path.join(root, "backgrounds/crystal_bg_near.png"))
    S[...] = np.roll(far, -100, axis=1)
    blit(S, np.roll(mid, -40, axis=1), 0, 0)
    m = [
        "########################################",
        "##########.......#######################",
        "####.................#######.......#####",
        "###...................##............####",
        "##...................................###",
        "##....................................##",
        "#.....................................##",
        "#.........====.........................#",
        "#......................................#",
        "#..........................=====.......#",
        "#......................................#",
        "#......................................#",
        "##.....................................#",
        "###...................................##",
        "####..............................######",
        "#####...........................########",
        "#######################################.",
        "########################################",
        "########################################",
        "########################################",
        "########################################",
        "########################################",
        "########################################",
    ]
    tm = tiles.autotile(m, "crystal")
    blit(S, tm[:360], 0, 0)
    tsheet = load(os.path.join(root, "tiles/crystal_tiles.png"))
    meta = json.load(open(os.path.join(root, "tiles/crystal_tiles.json")))
    tl = {t["name"]: t["atlas"] for t in meta["tiles"]}

    def tile(name, x, y):
        c, r = tl[name]
        blit(S, tsheet[r * 16:(r + 1) * 16, c * 16:(c + 1) * 16], x * 16, y * 16)
    for x, n in ((6, "grass_1"), (9, "crystal"), (14, "grass_2"), (26, "mushrooms"), (31, "grass_3"), (33, "rocks_2")):
        for y in range(1, 22):
            if m[y][x] == "#" and m[y - 1][x] == ".":
                tile(n, x, y - 1)
                break
    for x, y in ((12, 2), (24, 3), (30, 3)):
        tile("roots", x, y)
    tile("vine_top", 18, 2), tile("vine_mid", 18, 3), tile("vine_end", 18, 4)
    tile("lantern", 8, 3)
    rows = {n: i for i, (n, *_r) in enumerate(rig.ANIMS)}
    gy = 16 * 16 - 1
    boss = load(os.path.join(root, "enemies/colossus.png"))
    fx = load(os.path.join(root, "enemies/colossus_slam_fx.png"))
    orb = load(os.path.join(root, "enemies/colossus_orb.png"))
    blit(S, _sheet_cell(fx, 96, 32, 0, 1), 400 - 48, gy - 31)
    blit(S, _sheet_cell(boss, 96, 96, 2, 3)[:, ::-1].copy(), 400 - 48, gy - 95)
    for k, (ox, oy) in enumerate(((330, 205), (300, 190), (270, 214))):
        blit(S, _sheet_cell(orb, 16, 16, 0, k), ox, oy)
    for oi, anim, f, x, y in ((5, "slash_side", 1, 180, gy), (6, "jump", 1, 250, 150), (7, "run", 3, 110, gy),
                              (1, "idle", 0, 200, 9 * 16 - 1)):
        c = C.cell(sheets[oi], rows[anim], f)
        blit(S, c, x - 24, y - 46)
    blit(S, load(os.path.join(root, "vfx/slash_arc.png"))[0:64, 64:128], 180 - 32, gy - 16 - 32)
    lurk = load(os.path.join(root, "enemies/driplurk.png"))
    blit(S, _sheet_cell(lurk, 32, 32, 0, 1), 470, 3 * 16)
    heal = load(os.path.join(root, "vfx/heal_aura.png"))
    blit(S, _sheet_cell(heal, 32, 48, 0, 2), 110 - 16, gy - 45)
    chest = load(os.path.join(root, "props/chest.png"))
    beam = load(os.path.join(root, "vfx/loot_beam.png"))
    blit(S, _sheet_cell(beam, 16, 64, 2, 1), 590 - 8, 14 * 16 - 1 - 63)
    blit(S, _sheet_cell(chest, 32, 32, 2, 0), 590 - 16, 14 * 16 - 1 - 31)
    dig = load(os.path.join(root, "vfx/damage_digits.png"))
    for i, ch in enumerate("128"):
        k = "0123456789".index(ch)
        blit(S, _sheet_cell(dig, 9, 10, 1, k), 330 + i * 7, 150)
    blit(S, np.roll(near, -300, axis=1), 0, 0)
    # HUD: party frames + xp bar
    pf = load(os.path.join(root, "ui/party_frame.png"))
    fills = {k: load(os.path.join(root, f"ui/bar_fill_{k}.png")) for k in ("hp", "mana", "xp")}
    for i in range(3):
        y0 = 6 + i * 27
        blit(S, pf, 6, y0)
        port = C.cell(sheets[[5, 6, 7][i]], 0, 0)[8:26, 15:33]
        blit(S, port, 9, y0 + 3)
        for (k, yy, wfrac) in (("hp", 12, [0.8, 0.45, 1.0][i]), ("mana", 17, [0.6, 0.9, 0.3][i])):
            n = int(52 * wfrac)
            for x in range(0, n, 8):
                blit(S, fills[k][:, :min(8, n - x)], 30 + x, y0 + yy)
    font = load(os.path.join(root, "fonts/pixel_font_regular.png"))

    advance = json.load(open(os.path.join(root, "fonts/fonts.json")))["pixel_font_regular"]["advances"]

    def text(s, x, y):
        for chh in s:
            k = ord(chh) - 32
            blit(S, _sheet_cell(font, 6, 8, k // 16, k % 16), x, y)
            x += advance[k]
    for i, nm in enumerate(("Mira", "Tobb", "Senn")):
        text(nm, 31, 6 + i * 27 + 4)
    bf = load(os.path.join(root, "ui/bar_frame.png"))
    xb = nine(bf, 200, 8, 3)
    blit(S, xb, 220, 346)
    for x in range(0, 120, 8):
        blit(S, fills["xp"], 223 + x, 348)
    text("LV 7", 192, 346)
    boss_bar = nine(bf, 300, 8, 3)
    blit(S, boss_bar, 170, 10)
    for x in range(0, 220, 8):
        blit(S, fills["hp"], 173 + x, 12)
    text("Lantern Colossus", 272, 20)
    up(S, 2).save(os.path.join(out, "mock_scene_crystal.png"))


def gifs_all(root, out, sheets, outfits=(0, 5, 6)):
    d = os.path.join(out, "gifs")
    os.makedirs(d, exist_ok=True)
    for oi in outfits:
        for r, (name, n, fps, loop) in enumerate(rig.ANIMS):
            frames = []
            reps = 3 if loop or n <= 2 else 2
            for _ in range(reps):
                for f in range(n):
                    frames.append(up(on(C.cell(sheets[oi], r, f)), 5).convert("P", palette=Image.ADAPTIVE))
            frames[0].save(os.path.join(d, f"char{oi}_{name}.gif"), save_all=True, append_images=frames[1:],
                           duration=max(60, int(1000 / fps)) if n > 1 else 400, loop=0, disposal=2)
    # enemies
    em = json.load(open(os.path.join(root, "enemies/enemies.json")))
    for key, v in em.items():
        a = load(os.path.join(root, f"enemies/{key}.png"))
        cw, ch = v["cell"]
        k = 5 if cw <= 32 else (3 if cw <= 48 else 2)
        for an, av in v["animations"].items():
            frames = [up(on(_sheet_cell(a, cw, ch, av["row"], f)), k).convert("P", palette=Image.ADAPTIVE)
                      for f in range(av["frames"])] * (2 if av["loop"] else 1)
            frames[0].save(os.path.join(d, f"{key}_{an}.gif"), save_all=True, append_images=frames[1:],
                           duration=max(60, int(1000 / av["fps"])), loop=0, disposal=2)


def anim_strips(root, out, sheets, outfits=(0, 5, 6)):
    """Every animation of the given outfits laid out as onion-skin strips + per-frame cells (for review)."""
    rows = []
    for oi in outfits:
        s = sheets[oi]
        rows.append(on(s))
    img = np.concatenate(rows, axis=1)
    up(img, 2).save(os.path.join(out, "chars_all_anims_round2.png"))


def _stack(imgs, width=None, pad=4):
    W = width or (max(i.shape[1] for i in imgs) + pad)
    x = y = 2
    rowh = 0
    b = np.zeros((4000, W, 4), np.uint8)
    b[...] = BG
    for im in imgs:
        h, w = im.shape[:2]
        if x + w > W:
            x = 2
            y += rowh + pad
            rowh = 0
        blit(b, im, x, y)
        x += w + pad
        rowh = max(rowh, h)
    return b[:y + rowh + 2]


def boards(root, out):
    em = json.load(open(os.path.join(root, "enemies/enemies.json")))
    for k, v in em.items():
        s = {32: 5, 48: 4, 96: 2}[v["cell"][0]]
        up(on(load(os.path.join(root, f"enemies/{k}.png"))), s).save(os.path.join(out, f"enemy_{k}.png"))
        for fk in v.get("fx", {}):
            up(on(load(os.path.join(root, f"enemies/{fk}.png"))), 4).save(os.path.join(out, f"enemy_{fk}.png"))
    pm = json.load(open(os.path.join(root, "props/props.json")))
    up(_stack([load(os.path.join(root, f"props/{k}.png")) for k in pm], width=420), 3).save(os.path.join(out, "props_board.png"))
    d = os.path.join(root, "ui")
    names = ["icons"] + sorted(f[:-4] for f in os.listdir(d) if f.endswith(".png") and f not in ("icons.png", "menu_background.png"))
    up(_stack([load(os.path.join(d, n + ".png")) for n in names], width=300), 4).save(os.path.join(out, "ui_board.png"))
    v2 = [load(os.path.join(root, f"vfx/{n}.png")) for n in
          ("death_poof", "heal_aura", "level_up", "projectile_impact", "loot_beam", "damage_digits")]
    v2 += [load(os.path.join(root, f"fonts/pixel_font_{s}.png")) for s in ("regular", "bold", "outline")]
    up(_stack(v2, width=400), 3).save(os.path.join(out, "vfx2_font_board.png"))
    for b in ("ruins", "crystal"):
        up(on(load(os.path.join(root, f"tiles/{b}_tiles.png"))), 5).save(os.path.join(out, f"{b}_tiles_x5.png"))
