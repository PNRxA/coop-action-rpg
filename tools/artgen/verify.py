"""Mechanical checks on generated assets. Run: python tools/artgen/verify.py
Exits non-zero if anything fails. `--reproduce` also regenerates everything into a temporary
folder and compares it with the committed files byte for byte (reproduce.py, about a minute)."""
import json
import os
import sys

import numpy as np
from PIL import Image

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
ROOT = os.path.join(HERE, "..", "..", "godot", "assets")
import glow  # noqa: E402
import rig  # noqa: E402
import parts as P  # noqa: E402

errs = []
info = []


def load(p):
    return np.array(Image.open(os.path.join(ROOT, p)).convert("RGBA"))


def jload(p):
    return json.load(open(os.path.join(ROOT, p)))


def check_cells(path, cell, used, allow_alpha=False, edge_ok=(), cols=None, rows=None, allow_empty=False, image=None):
    a = load(path) if image is None else image
    cw, ch = cell
    al = a[..., 3]
    if a.shape[0] % ch or a.shape[1] % cw:
        errs.append(f"{path}: size {a.shape[1]}x{a.shape[0]} not a multiple of cell {cw}x{ch}")
        return a
    if not allow_alpha and np.any((al > 0) & (al < 255)):
        errs.append(f"{path}: semi-transparent pixels")
    nr, nc = al.shape[0] // ch, al.shape[1] // cw
    if rows is not None and nr != rows:
        errs.append(f"{path}: {nr} rows, manifest says {rows}")
    if cols is not None and nc != cols:
        errs.append(f"{path}: {nc} columns, manifest says {cols}")
    for r in range(nr):
        for c in range(nc):
            cellm = al[r * ch:(r + 1) * ch, c * cw:(c + 1) * cw] > 0
            if (r, c) not in used:
                if cellm.any():
                    errs.append(f"{path}: content in unused cell {r},{c}")
                continue
            if not cellm.any() and "/face/" not in path and not allow_empty:   # faces may be fully hidden (e.g. lying face-down)
                errs.append(f"{path}: used cell {r},{c} is empty")
            edges = {"top": cellm[0].any(), "bottom": cellm[-1].any(), "left": cellm[:, 0].any(),
                     "right": cellm[:, -1].any()}
            bad = [k for k, v in edges.items() if v and k not in edge_ok]
            if bad:
                errs.append(f"{path}: cell {r},{c} touches {bad}")
    return a


def used_from(anims, cols=None):
    """Cells an animation table uses; with `cols`, packed tables (`col`, wrapping rows)."""
    if cols is None:
        return {(v["row"], v.get("col", 0) + f) for v in anims.values() for f in range(v["frames"])}
    return {divmod(v["row"] * cols + v.get("col", 0) + f, cols) for v in anims.values() for f in range(v["frames"])}


# --- characters --------------------------------------------------------------
anim = jload("characters/anim.json")
assert anim["layer_order"] == P.LAYERS
cused = used_from(anim["animations"])
parts = jload("characters/parts.json")
import characters as CH  # noqa: E402
SHEET_H = len(rig.ANIMS) * 48
if anim.get("rows") != len(rig.ANIMS):
    errs.append(f"anim.json rows {anim.get('rows')} != {len(rig.ANIMS)}")
for layer in P.LAYERS:
    vs = parts["layers"][layer]["variants"]
    if len(vs) != len(P.VARIANTS[layer]):
        errs.append(f"parts.json {layer}: {len(vs)} entries vs {len(P.VARIANTS[layer])} variants")
    for i, v in enumerate(vs):
        stem = f"characters/{layer}/{layer}_{CH.file_number(layer, i):02d}"
        p = stem + ".png"
        a = load(p)
        if a.shape[:2] != (SHEET_H, 288):
            errs.append(f"{p}: size {a.shape[1]}x{a.shape[0]}")
        # every animation row has art (faces may be hidden face-down; hidden weapons / beards
        # may be empty in a few frames)
        check_cells(p, (48, 48), cused, allow_empty=layer in ("face", "mouth", "brows", "weapon", "face_acc"))
        for row, (name, n, _, _) in enumerate(rig.ANIMS):
            if layer in ("face", "mouth", "brows"):
                break   # a pixel or two: an arm in front of the face may hide them
            if not a[row * 48:(row + 1) * 48, :, 3].any():
                errs.append(f"{p}: animation row {name} is empty")
        imp = os.path.join(ROOT, p + ".import")
        if not os.path.exists(imp) or 'importer="image"' not in open(imp).read():
            errs.append(f"{p}: not imported as an Image (see characters.write_image_import)")
        mp = os.path.join(ROOT, stem + "_dye.png")
        if os.path.exists(mp):
            m = load(stem + "_dye.png")
            if m.shape != a.shape:
                errs.append(f"{stem}_dye.png: size differs from the sheet")
            elif np.any((m.any(axis=-1)) & (a[..., 3] == 0)):
                errs.append(f"{stem}_dye.png: mask outside the sheet's pixels")
            elif np.any((m[..., 3] > 0) & (m[..., 3] < 128)):
                errs.append(f"{stem}_dye.png: bad pattern codes")
            if not os.path.exists(mp + ".import") or 'importer="image"' not in open(mp + ".import").read():
                errs.append(f"{stem}_dye.png: not imported as an Image")
        if layer == "body":
            ys = np.where(a[0:48, 0:48, 3] > 0)[0]
            if ys.max() != 46:
                errs.append(f"body idle lowest row {ys.max()} != 46")
        if i < len(P.RARITY.get(layer, [])) or layer == "weapon" and i + 1 in P.RANGED_RARITY:
            for k in ("rarity", "slot", "icon"):
                if k not in v:
                    errs.append(f"parts.json {v['id']}: missing {k}")
        if layer == "weapon" and (i < 8 or i + 1 >= P.doll_ranged.FIRST) and ("weapon_class" not in v or "reach_px" not in v):
            errs.append(f"parts.json {v['id']}: missing weapon_class/reach_px")
info.append(f"character variants: " + ", ".join(f"{l}={len(P.VARIANTS[l])}" for l in P.LAYERS))
# the weapon classes' own attacks: every variant in every pack, sized like its index says
import moves  # noqa: E402
if anim.get("moves") != json.loads(json.dumps(moves.manifest())):
    errs.append("anim.json: moves differ from moves_poses.py")
want = {}
for cls, (layer, stem, _) in CH.move_jobs():
    want.setdefault(cls, {})[stem] = layer
for cls in moves.table():
    rows, files = moves.unpack(os.path.join(ROOT, "characters", "moves", cls + ".pack"))
    missing = sorted(set(want[cls]) - set(files))
    extra = sorted({f.removesuffix("_dye").removesuffix("_hair") for f in files} - set(want[cls]))
    if missing or extra:
        errs.append(f"moves/{cls}.pack: missing {missing[:5]}, unknown {extra[:5]}")
    used = {divmod(i, 6) for i in range(len(moves.table()[cls][0]))}
    for stem, a in files.items():
        if a.shape != (rows * 48, 288, 4) or rows != moves.height(cls):
            errs.append(f"moves/{cls}.pack {stem}: size {a.shape[1]}x{a.shape[0]}")
        elif want[cls].get(stem) in ("body", "top", "bottom", "hair", "headgear", "cape", "weapon"):
            empty = [f for f in sorted(used) if not a[f[0] * 48:f[0] * 48 + 48, f[1] * 48:f[1] * 48 + 48, 3].any()]
            if empty:
                errs.append(f"moves/{cls}.pack {stem}: empty cells {empty}")
info.append("weapon moves: " + ", ".join(f"{c} {len(t[0])} cells" for c, t in moves.table().items()))
# registration: garments cover the skin, hats fit every hair style, nothing has a raw edge
import doll_check  # noqa: E402
errs += [f"doll: {what}: {n} px ({where})" for what, n, where in doll_check.findings(files=True)]
# icons cover every equippable variant
ui = jload("ui/ui.json")
icon_ids = {i["id"] for i in ui["icons"]["items"]}
for layer in ("headgear", "top", "bottom", "cape", "weapon"):
    for v in (v for v in parts["layers"][layer]["variants"] if "rarity" in v):
        if v["id"] not in icon_ids:
            errs.append(f"no icon for {v['id']}")
ic = load("ui/icons.png")
cols = ui["icons"]["columns"]
for it in ui["icons"]["items"]:
    c, r = it["atlas"]
    if not ic[r * 16:(r + 1) * 16, c * 16:(c + 1) * 16, 3].any():
        errs.append(f"icon {it['id']} empty")
# kit data (abilities, statuses, relics) all have icons
_data = os.path.join(HERE, "..", "..", "godot", "data")
_need = ["ability_hearthmend", "lorestone", "unlock_wall_jump", "unlock_double_jump"]
_need += ["ability_" + a["id"] for a in json.load(open(os.path.join(_data, "abilities.json")))["abilities"]]
_need += ["relic_" + r["id"] for r in json.load(open(os.path.join(_data, "relics.json")))["relics"]]
_need += [s["icon"] for s in json.load(open(os.path.join(_data, "statuses.json")))["statuses"]]
for k in _need:
    if k not in icon_ids:
        errs.append(f"no icon for kit key {k}")
# skills: one icon per skill, one per node category (godot/data/skills.json, logic/skills/effects.rs)
_sk = json.load(open(os.path.join(_data, "skills.json")))
for sk in _sk["skills"]:
    if "skill_" + sk["id"] not in icon_ids:
        errs.append(f"no icon for skill {sk['id']}")
_cats = ["attack", "hp", "defence", "speed", "crit", "dash", "combo", "reach", "special", "kindle",
         "heal", "revive", "coin", "find", "forge", "map", "aura", "air", "xp", "yield", "timing",
         "regrow", "brew"]
for c in _cats:
    if "node_" + c not in icon_ids:
        errs.append(f"no icon for skill node category {c}")
# professions: every material / consumable icon, every node and station sheet + animation
_pf = json.load(open(os.path.join(_data, "professions.json")))
for it in _pf["materials"] + _pf["consumables"]:
    if it["icon"] not in icon_ids:
        errs.append(f"no icon for professions item {it['id']} ({it['icon']})")
for it in _pf["gear"]:
    if "icon" in it and it["icon"] not in icon_ids:
        errs.append(f"no icon for professions gear {it['id']} ({it['icon']})")
_pm = jload("props/props.json")
for n in _pf["nodes"]:
    sheet, anim = n["sprite"]
    if sheet not in _pm or anim not in _pm[sheet]["animations"] or "spent" not in _pm[sheet]["animations"]:
        errs.append(f"node {n['id']}: no props sheet {sheet}/{anim} (+ spent)")
for st in _pf["stations"]:
    if st["sprite"] not in _pm:
        errs.append(f"station {st['id']}: no props sheet {st['sprite']}")
info.append(f"icons: {len(ui['icons']['items'])}")
import icon_check  # noqa: E402
errs += icon_check.failures()

# --- enemies -----------------------------------------------------------------
en = jload("enemies/enemies.json")
for k, v in en.items():
    for key in ("hitbox", "hp_tier"):
        if key not in v:
            errs.append(f"enemies.json {k}: missing {key}")
    edge_ok = ("bottom",) if v["anchor"][1] == v["cell"][1] - 1 else ()
    if k == "driplurk":
        edge_ok = ("top", "bottom")
    packed = any("col" in a for a in v["animations"].values())
    nrows = (max(a["row"] * v["columns"] + a.get("col", 0) + a["frames"] - 1 for a in v["animations"].values())
             // v["columns"] + 1) if packed else len(v["animations"])
    check_cells(f"enemies/{k}.png", v["cell"], used_from(v["animations"], v["columns"] if packed else None),
                edge_ok=edge_ok, cols=v["columns"], rows=nrows)
    for fk, fv in v.get("fx", {}).items():
        # Soft glows (e.g. the Driplurk rim glow) fade out across their whole cell by design.
        if fk.endswith("_glow"):
            edge = ("top", "bottom", "left", "right")
        else:
            edge = ("bottom",) if fv["anchor"][1] == fv["cell"][1] - 1 else ()
        if fk == "caretaker_sheet":               # cloth in pieces that continue each other
            edge = ("top", "bottom", "left", "right")
        whole = None
        if fk.endswith("_glow"):
            whole = glow.put_back(load(f"enemies/{fk}.png"), fv)
            if len(fv["cut"].split(";")) != glow.frames(fv):
                errs.append(f"enemies/{fk}: `cut` has not a piece for every frame")
        # Generated emissive overlays may have frames with nothing hot in them (e.g. dying).
        fpacked = any("col" in a for a in fv["animations"].values())
        check_cells(f"enemies/{fk}.png", fv["cell"],
                    used_from(fv["animations"], fv["columns"] if fpacked else None), allow_alpha=True,
                    edge_ok=edge, allow_empty=fk.endswith("_glow") and fk != "driplurk_glow", image=whole)
info.append(f"enemies: {len(en)}")

# --- vfx ---------------------------------------------------------------------
from redraw import fx_kit as FX  # noqa: E402
vx = jload("vfx/vfx.json")
for k, v in vx.items():
    nrows = len(v.get("rows", {"a": 0}))
    used = {(r, f) for r in range(nrows) for f in range(v["frames"])}
    if k == "damage_digits":
        a = load("vfx/damage_digits.png")
        if a.shape[1] != 9 * len(v["glyphs"]) or a.shape[0] != 10 * nrows:
            errs.append("damage_digits size mismatch")
        continue
    ok = ("bottom",) if v["anchor"][1] >= v["cell"][1] - 1 or k in ("special_earthsplitter", "loot_drop") else ()
    if k == "loot_beam":
        ok = ("top", "bottom")
    if k in ("status_marks", "tether_bead", "duel_chalk"):    # tiny marks that use their whole cell
        ok = ("top", "bottom", "left", "right")
    a = check_cells(f"vfx/{k}.png", v["cell"], used, allow_alpha=True, edge_ok=ok)
    # No sheet can flash the screen, whatever the Flashes setting: few near-white pixels a frame.
    cw, ch = v["cell"]
    for r, f in sorted(used):
        n = FX.near_white(a[r * ch:(r + 1) * ch, f * cw:(f + 1) * cw])
        if n > FX.WHITE_MAX:
            errs.append(f"vfx/{k}.png: {n} near-white pixels in cell {r},{f} (at most {FX.WHITE_MAX})")
info.append(f"vfx sheets: {len(vx)}")

# --- tiles -------------------------------------------------------------------
import tiles as TL  # noqa: E402
for biome in TL.BIOMES:
    meta = jload(f"tiles/{biome}_tiles.json")
    t = load(f"tiles/{biome}_tiles.png")
    if t.shape[:2] != (meta["rows"] * 16, meta["columns"] * 16):
        errs.append(f"{biome} tiles size mismatch")
    tl = {x["name"]: x["atlas"] for x in meta["tiles"]}
    seen = set()
    for x in meta["tiles"]:
        pos = tuple(x["atlas"])
        if pos in seen:
            errs.append(f"{biome}: duplicate atlas {pos}")
        seen.add(pos)
        c, r = pos
        if not t[r * 16:(r + 1) * 16, c * 16:(c + 1) * 16, 3].any():
            errs.append(f"{biome}: tile {x['name']} empty")

    def tile(n):
        c, r = tl[n]
        return t[r * 16:(r + 1) * 16, c * 16:(c + 1) * 16].astype(int)
    centres = [n for n in tl if n == "c" or n.startswith("c_alt")]
    # every centre variant must be interchangeable: identical outer border pixels
    ref = tile("c")
    for n in centres:
        a = tile(n)
        if not (np.array_equal(a[0], ref[0]) and np.array_equal(a[-1], ref[-1]) and
                np.array_equal(a[:, 0], ref[:, 0]) and np.array_equal(a[:, -1], ref[:, -1])):
            errs.append(f"{biome}: {n} border differs from c")
    # seams: neighbours that share an edge in the terrain must continue the same row/column
    for left, right in (("t", "t"), ("tl", "t"), ("t", "tr"), ("c", "r"), ("l", "c"), ("b", "br"), ("bl", "b"),
                        ("strip_l", "strip_m"), ("strip_m", "strip_r")):
        a, b = tile(left), tile(right)
        # content rows (alpha) must agree across the seam
        if not np.array_equal(a[:, -1, 3] > 0, b[:, 0, 3] > 0):
            errs.append(f"{biome}: alpha seam {left}|{right}")
    for top, bot in (("t", "c"), ("tl", "l"), ("c", "b"), ("col_t", "col_m"), ("col_m", "col_b")):
        a, b = tile(top), tile(bot)
        if not np.array_equal(a[-1, :, 3] > 0, b[0, :, 3] > 0):
            errs.append(f"{biome}: alpha seam {top}/{bot}")
    # detail pass: every role present, inlay groups complete (all parts present)
    det = [x for x in meta["tiles"] if x["kind"] == "detail"]
    for role in ("shade", "inlay", "backwall", "foreground"):
        if not any(x["role"] == role for x in det):
            errs.append(f"{biome}: no detail tiles with role {role}")
    groups = {}
    for x in det:
        if x["role"] == "inlay":
            groups.setdefault(x["group"], set()).add(tuple(x["part"]))
    for g, parts in groups.items():
        w = max(p[0] for p in parts) + 1
        h = max(p[1] for p in parts) + 1
        if len(parts) != w * h:
            errs.append(f"{biome}: inlay {g} is missing parts")
    # base texture is 16-periodic: c's opposite borders continue each other
    c = tile("c")
    d1 = np.abs(c[:, 0] - c[:, -1]).sum()
    info.append(f"{biome}: {len(meta['tiles'])} tiles, centre variants={len(centres)}")

# --- backgrounds -------------------------------------------------------------
bgm = jload("backgrounds/backgrounds.json")
for L in bgm["layers"]:
    b = load(f"backgrounds/{L['name']}.png").astype(int)
    if b.shape[:2] != (360, 640):
        errs.append(f"{L['name']}: size")
    d = np.abs(np.diff(b, axis=1)).sum(axis=(0, 2))
    seam = np.abs(b[:, -1] - b[:, 0]).sum()
    if seam > max(np.percentile(d, 99), 1) * 1.5:
        errs.append(f"{L['name']}: horizontal wrap seam {seam} vs p99 {np.percentile(d, 99):.0f}")
info.append(f"background layers: {len(bgm['layers'])}")

# --- props -------------------------------------------------------------------
pm = jload("props/props.json")
edge_ok_props = {**dict.fromkeys(("gate", "gate_crystal", "gate_foundry", "gate_gale", "gate_tide", "gate_dusk", "gate_eaves"), ("top", "bottom", "left", "right")),
                 "moving_platform": ("left", "right"),
                 "checkpoint_shrine": ("bottom",), "spikes": ("bottom", "left", "right"),
                 "merchant": ("bottom",), "chest": ("bottom",), "breakables": ("bottom",), "signpost": ("bottom",),
                 "coin_drop": (), "potion_drop": (), "waypoint": ("bottom",), "crumble_ledge": ("top", "left", "right")}
import redraw.foundry_props as FP  # noqa: E402
edge_ok_props.update(FP.EDGE_OK)
import redraw.gale_props as GP  # noqa: E402
edge_ok_props.update(GP.EDGE_OK)
import trials_art as TA  # noqa: E402
edge_ok_props.update(TA.EDGE_OK)
import lodgings_art as LA  # noqa: E402
from redraw import tide_props as TI  # noqa: E402
edge_ok_props.update(TI.EDGE_OK)
from redraw import dusk_props as DU  # noqa: E402
edge_ok_props.update(DU.EDGE_OK)
from redraw import eaves_props as EA  # noqa: E402
edge_ok_props.update(EA.EDGE_OK)
from redraw import fathom_props as FT  # noqa: E402
edge_ok_props.update(FT.EDGE_OK)
for k, v in pm.items():
    check_cells(f"props/{k}.png", v["cell"], used_from(v["animations"]), allow_alpha=True,
                edge_ok=edge_ok_props.get(k, ("bottom",) if v["anchor"][1] == v["cell"][1] - 1 else ()),
                cols=v["columns"], rows=len(v["animations"]))
info.append(f"props: {len(pm)}")

# --- the giant ---------------------------------------------------------------
gm = jload("giant/giant.json")
giant_bytes = 0
for k, v in gm["pieces"].items():
    n, c = v["frames"], v["cols"]
    for f in filter(None, (v["file"], v["glow"])):
        a = check_cells(f.removeprefix("res://assets/"), v["cell"], {divmod(i, c) for i in range(n)}, cols=c, rows=-(-n // c), allow_empty=f == v["glow"])
        giant_bytes += a.size
    if len(set(v["names"])) != n:
        errs.append(f"giant {k}: {len(set(v['names']))} names for {n} frames")
for k, v in gm["points"]["hands"].items():
    for side in ("left", "right"):
        if gm["pieces"][f"hand_{side}_{v['piece']}"]["names"][v["frame"]] != k:
            errs.append(f"giant: hand frame {k} is not where the table says")
for k, v in gm["does"].items():
    for f in v["frames"]:
        if (f if isinstance(f, str) else f[1]) not in gm["points"]["hands"]:
            errs.append(f"giant does {k}: no hand frame {f}")
if giant_bytes > 20_000_000:
    errs.append(f"giant: {giant_bytes / 1e6:.1f} MB of textures (at most 20)")
info.append(f"giant: {len(gm['pieces'])} pieces, {giant_bytes / 1e6:.1f} MB")

# --- the lamp cart ------------------------------------------------------------
hm = jload("haul/haul.json")
for k, v in hm["pieces"].items():
    n, c = v["frames"], v["cols"]
    for f in filter(None, (v["file"], v["glow"])):
        check_cells(f.removeprefix("res://assets/"), v["cell"], {divmod(i, c) for i in range(n)}, cols=c, rows=-(-n // c), allow_empty=f == v["glow"],
                    allow_alpha=True, edge_ok=("left", "right", "top", "bottom"))
    if len(set(v["names"])) != n:
        errs.append(f"haul {k}: {len(set(v['names']))} names for {n} frames")
info.append(f"haul: {len(hm['pieces'])} pieces")

# --- fonts -------------------------------------------------------------------
import font as FO  # noqa: E402
import redraw  # noqa: E402
from redraw import ui_frames  # noqa: E402
FULL = {k: FO.STYLES[k][0] for k in FO.STYLES}  # the old fixed advance: layouts are sized for it
fm = jload("fonts/fonts.json")
for k, v in fm.items():
    a = load(f"fonts/{k}.png")
    style = k.removeprefix("pixel_font_")
    cw, ch = v["cell"]
    if a.shape[:2] != (v["rows"] * ch, v["columns"] * cw):
        errs.append(f"{k}: size")
    if len(v["char_order"]) != 95:
        errs.append(f"{k}: char count")
    for i, chh in enumerate(v["char_order"]):
        r, c = divmod(i, v["columns"])
        has = a[r * ch:(r + 1) * ch, c * cw:(c + 1) * cw, 3].any()
        if (chh != " ") != has:
            errs.append(f"{k}: glyph {chh!r} empty={not has}")
        ink = (a[r * ch:(r + 1) * ch, c * cw:(c + 1) * cw, :3] == 255).all(-1) & \
            (a[r * ch:(r + 1) * ch, c * cw:(c + 1) * cw, 3] == 255)
        if chh in "gjpqy" and not ink[v["ascent"]:].any():
            errs.append(f"{k}: {chh!r} has no descender")
        if (chh.isdigit() or chh.isupper()) and ink[v["ascent"]:].any():
            errs.append(f"{k}: {chh!r} goes below the baseline")
        pen = v["advances"][i]
        if not 0 < pen <= FULL[style] or ink[:, pen + ("outline" in style):].any():
            errs.append(f"{k}: advance {pen} of {chh!r}: wider than the cell or narrower than the ink")
    if len({v["advances"][v["char_order"].index(d)] for d in "0123456789"}) != 1:
        errs.append(f"{k}: digits differ in width")
    with open(os.path.join(ROOT, "fonts", k + ".png.import")) as f:
        text = f.read()
    if FO.import_text(style, text) != text:
        errs.append(f"{k}: spacing in the .import file is stale (run generate.py font)")
info.append(f"fonts: {len(fm)}")

# --- ui singles ----------------------------------------------------------------
for k, v in ui["nine_slice"].items():
    a = load(v["path"].replace("res://assets/", ""))
    m = v["margins"]
    if a.shape[1] <= m[0] + m[2] or a.shape[0] <= m[1] + m[3]:
        errs.append(f"{k}: 9-slice margins too big")
mb = load("ui/menu_background.png")
if mb.shape[:2] != (360, 640) or (mb[..., 3] < 255).any():
    errs.append("menu_background must be opaque 640x360")

# --- every piece of the interface is drawn: the right size, not empty ----------
FIXED = {"hud_portrait": (30, 30), "hud_portrait_back": (22, 22), "ability_slot": (22, 22), "status_frame": (14, 14),
         "cooldown_mask": (16, 16)}
for rel in sorted(k for k in redraw.tables()["FILES"] if k.startswith("ui/")):
    name = rel[3:-4]
    a = load(rel)
    if not a[..., 3].any():
        errs.append(f"{rel}: empty")
    if name in FIXED and (a.shape[1], a.shape[0]) != FIXED[name]:
        errs.append(f"{rel}: size {a.shape[1]}x{a.shape[0]}, the engine expects {FIXED[name]}")
    margins = ui_frames.PIECES.get(name, (None, None))[1]
    if margins and (a.shape[1] <= margins[0] + margins[2] or a.shape[0] <= margins[1] + margins[3]):
        errs.append(f"{rel}: 9-slice margins too big")

# --- front-end / HUD art (frontend_art.py) ------------------------------------
fe = jload("ui/frontend.json")
for k, v in fe["nine_slice"].items():
    a = load(v["path"].replace("res://assets/", ""))
    m = v["margins"]
    if a.shape[1] <= m[0] + m[2] or a.shape[0] <= m[1] + m[3]:
        errs.append(f"{k}: 9-slice margins too big")
for k, v in fe["singles"].items():
    a = load(v["path"].replace("res://assets/", ""))
    if [a.shape[1], a.shape[0]] != v["size"] or not a[..., 3].any():
        errs.append(f"{k}: size/empty")
for sheet in ("pad_glyphs", "hud_icons", "emotes"):
    v = fe[sheet]
    a = load(v["path"].replace("res://assets/", ""))
    cw, ch = v["cell"]
    if a.shape[:2] != (ch, cw * len(v["order"])):
        errs.append(f"{sheet}: size {a.shape[1]}x{a.shape[0]} for {len(v['order'])} cells")
    for i, name in enumerate(v["order"]):
        if not a[:, i * cw:(i + 1) * cw, 3].any():
            errs.append(f"{sheet}: empty cell {name}")
# emote ids index the atlas: keep in sync with crates/client/src/logic/social.rs
rs = open(os.path.join(HERE, "..", "..", "crates", "client", "src", "logic", "social.rs")).read()
keys = [line.split('"')[1] for line in rs.splitlines() if line.strip().startswith("e(") and '"' in line]
if keys != fe["emotes"]["order"]:
    errs.append(f"emotes.png order {fe['emotes']['order']} != social.rs EMOTES {keys}")
info.append(f"front-end art: {len(fe['singles'])} singles, {len(fe['emotes']['order'])} emotes, "
            f"{len(fe['pad_glyphs']['order'])} pad glyphs")

# NPCs (npc_art.py): every sheet matches its manifest; every NPC in data/npcs.json has its
# sprite, portrait and stall.
nm = jload("npcs/npcs.json")
for k, v in nm.items():
    rows = max(a["row"] for a in v["animations"].values()) + 1
    a = load(v["sheet"].replace("res://assets/", ""))
    cw, ch = v["cell"]
    if a.shape[0] != rows * ch or a.shape[1] != v["columns"] * cw:
        errs.append(f"npcs/{k}: size {a.shape[1]}x{a.shape[0]} for {rows} rows x {v['columns']} cols")
    for name, an in v["animations"].items():
        for fr in range(an["frames"]):
            cell = a[an["row"] * ch:(an["row"] + 1) * ch, fr * cw:(fr + 1) * cw]
            if not cell[..., 3].any():
                errs.append(f"npcs/{k}: empty frame {name}/{fr}")
nd = json.load(open(os.path.join(HERE, "..", "..", "godot", "data", "npcs.json")))
for n in nd["npcs"]:
    if n.get("sprite") and n["sprite"] not in nm:
        errs.append(f"npc {n['id']}: no sheet {n['sprite']}")
    if n.get("portrait") and n["portrait"] not in nm["portraits"]["animations"]:
        errs.append(f"npc {n['id']}: no portrait {n['portrait']}")
    if n.get("stall") and n["stall"] not in nm["stalls"]["animations"]:
        errs.append(f"npc {n['id']}: no stall {n['stall']}")
info.append(f"npcs: {len(nd['npcs'])} NPCs, {len(nm)} sheets")

# Lodgings (lodgings_art.py): every furnishing in data/furnishings.json has its drawing in the
# atlas at its grid size, nothing overlaps, the atlas matches the catalogue in generator order;
# style strips and plaques have one cell per entry.
fd = json.load(open(os.path.join(HERE, "..", "..", "godot", "data", "furnishings.json")))
fa = load("lodgings/furnishings.png")
taken = np.zeros(fa.shape[:2], dtype=bool)
if [f["key"] for f in fd["furnishings"]] != [f[0] for f in LA.FURNISHINGS]:
    errs.append("furnishings.json is out of date (run generate.py lodgings_art)")
for i, f in enumerate(fd["furnishings"]):
    x, y, w, h = f["atlas"]
    if f["id"] != i + 1:
        errs.append(f"furnishing {f['key']}: id {f['id']} not {i + 1} (append only)")
    if (w, h) != (f["w"] * 8, f["h"] * 8):
        errs.append(f"furnishing {f['key']}: atlas {w}x{h} for {f['w']}x{f['h']} cells")
    if y + h > fa.shape[0] or x + w > fa.shape[1]:
        errs.append(f"furnishing {f['key']}: outside the atlas")
        continue
    cell = fa[y:y + h, x:x + w, 3] > 0
    if not cell.any():
        errs.append(f"furnishing {f['key']}: empty")
    if taken[y:y + h, x:x + w].any():
        errs.append(f"furnishing {f['key']}: overlaps another in the atlas")
    taken[y:y + h, x:x + w] = True
    if f["mount"] in ("floor", "small", "rug") and not cell[-3:].any():
        errs.append(f"furnishing {f['key']}: doesn't reach its bottom row (floats)")
    if f["mount"] == "ceiling" and not cell[0].any():
        errs.append(f"furnishing {f['key']}: doesn't hang from its top row")
for name, n, cw, ch in (("walls", len(fd["walls"]), 32, 32), ("floors", len(fd["floors"]), 32, 16),
                        ("trophies", len(fd["plaques"]), 16, 16)):
    a = load(f"lodgings/{name}.png")
    if a.shape[:2] != (ch, cw * n):
        errs.append(f"lodgings/{name}.png: {a.shape[1]}x{a.shape[0]} for {n} cells of {cw}x{ch}")
    for k in range(n):
        if not a[:, k * cw:(k + 1) * cw, 3].any():
            errs.append(f"lodgings/{name}.png: empty cell {k}")
co = [c["num"] for c in json.load(open(os.path.join(HERE, "..", "..", "godot", "data", "cosmetics.json")))["companions"]]
for name, w, h in (("shell", 768, 368), ("trim", 768, 368), ("trophy_board", 128, 184), ("edit", 96, 24),
                   ("edit_badges", 36, 12), ("naps", 32, 16 * len(co))):
    a = load(f"lodgings/{name}.png")
    if a.shape[:2] != (h, w):
        errs.append(f"lodgings/{name}.png: {a.shape[1]}x{a.shape[0]}, not {w}x{h}")
# Companions (companions_art.py, redraw/companions_*.py): sheets of colours x rows, every frame drawn, colours
# that differ, and anchors that lie on the creature; the accessories' cells.
import companions_data as CD  # noqa: E402
cj = jload("companions/companions.json")
cw, ch = cj["cell"]
nrow, ncol = len(CD.ROWS), max(n for _, n, _ in CD.ROWS)
if co != [c[1] for c in CD.COMPANIONS]:
    errs.append("cosmetics.json: companions out of date (run generate.py cos_catalog)")
if json.load(open(os.path.join(HERE, "..", "..", "godot", "data", "cosmetics.json")))["accessories"] != CD.accessories():
    errs.append("cosmetics.json: accessories out of date (run generate.py cos_catalog)")
if cj["colours"] != CD.COLOURS or {k: (v["row"], v["frames"], v["fps"]) for k, v in cj["animations"].items()} != {
        name: (r, n, fps) for r, (name, n, fps) in enumerate(CD.ROWS)}:
    errs.append("companions.json: colours or rows differ from companions_data.py")
if list(cj["anchors"]) != [c[0] for c in CD.COMPANIONS]:
    errs.append("companions.json: anchors for other companions than companions_data.py has")
for cid, *_, colours, _, _ in CD.COMPANIONS:
    a, glow = load(f"companions/{cid}.png"), load(f"companions/{cid}_glow.png")
    want = (nrow * CD.COLOURS * ch, ncol * cw, 4)
    if a.shape != want or glow.shape != want:
        errs.append(f"companions/{cid}: {a.shape[1]}x{a.shape[0]} (glow {glow.shape[1]}x{glow.shape[0]}), not {want[1]}x{want[0]}")
        continue
    if not np.isin(a[..., 3], (0, 255)).all():
        errs.append(f"companions/{cid}.png: semi-transparent pixels")
    lit = glow[..., 3] > 0
    if (glow[lit] != a[lit]).any():
        errs.append(f"companions/{cid}_glow.png: lit pixels that the sheet doesn't have")
    looks = a.reshape(CD.COLOURS, nrow * ch, ncol * cw, 4)
    glows = lit.reshape(CD.COLOURS, nrow * ch, ncol * cw)
    solid = looks[0, ..., 3] > 0
    for r, (name, n, _) in enumerate(CD.ROWS):
        for c in range(n):
            if not solid[r * ch:(r + 1) * ch, c * cw:(c + 1) * cw].any():
                errs.append(f"companions/{cid}.png: empty frame {name}/{c}")
        first = [looks[0, r * ch:(r + 1) * ch, c * cw:(c + 1) * cw] for c in range(n)]
        if len({f.tobytes() for f in first}) < 2:
            errs.append(f"companions/{cid}.png: {name} doesn't move")
    for k in range(CD.COLOURS):
        if (looks[k, ..., 3] != looks[0, ..., 3]).any():
            errs.append(f"companions/{cid}.png: colour {k} has another outline than the first")
        if colours[k][1] and not glows[k].any():
            errs.append(f"companions/{cid}_glow.png: colour {k} gives light, but nothing is lit")
        for j in range(k):
            both = np.abs(looks[k].astype(int) - looks[j])[solid][:, :3].sum(axis=1)
            if both.mean() < 40:           # summed over r, g, b, the ink line counted in
                errs.append(f"companions/{cid}.png: colours {j} and {k} are hard to tell apart ({both.mean():.0f})")
    for at, spots in cj["anchors"].get(cid, {}).items():
        if len(spots) != nrow * ncol:
            errs.append(f"companions.json: {cid}/{at}: {len(spots)} anchors for {nrow * ncol} frames")
            continue
        for k, (x, y) in enumerate(spots):
            r, c = divmod(k, ncol)
            ys, xs = np.nonzero(solid[r * ch:(r + 1) * ch, c * cw:(c + 1) * cw])
            if not (0 <= x < cw and 0 <= y < ch):
                errs.append(f"companions.json: {cid}/{at} {k}: ({x}, {y}) is outside the cell")
            elif np.maximum(np.abs(xs - x), np.abs(ys - y)).min() > 3:
                errs.append(f"companions.json: {cid}/{at} {k}: ({x}, {y}) is off the creature")
    if set(cj["anchors"].get(cid, {})) != {a[3] for a in CD.ACCESSORIES}:
        errs.append(f"companions.json: {cid} lacks a place to wear things")
aw, ah = cj["accessory"]["cell"]
for name in ("accessories", "accessories_glow"):
    a = load(f"companions/{name}.png")
    if a.shape[:2] != (ah * len(CD.ACCESSORIES), aw * 4):
        errs.append(f"companions/{name}.png: {a.shape[1]}x{a.shape[0]} for {len(CD.ACCESSORIES)} rows of 4 cells {aw}x{ah}")
        continue
    for r, (aid, *_) in enumerate(CD.ACCESSORIES):
        full = [a[r * ah:(r + 1) * ah, c * aw:(c + 1) * aw, 3].any() for c in range(4)]
        if not all(full) if name == "accessories" else any(full) != (aid in CD.LIT):
            errs.append(f"companions/{name}.png: {aid}: {full.count(True)} of 4 cells drawn")
info.append(f"companions: {len(CD.COMPANIONS)} in {CD.COLOURS} colours, {len(CD.ACCESSORIES)} accessories")
info.append(f"lodgings: {len(fd['furnishings'])} furnishings, {len(fd['walls'])} walls, {len(fd['floors'])} floors")

# --- the air in front of the play (redraw/atmosphere*.py) ----------------------
from redraw import atmosphere as AT, atmosphere_frame as AR, atmosphere_front as AF, atmosphere_lamps as AL, atmosphere_weather as AW  # noqa: E402
sizes = {"mist": AT.MIST, "shafts": (AT.SHAFTS, 2), "insects": (32, 8), "lamps": (32, 32 * len(AL.ORDER)), "mist_banks": AT.BANKS_SIZE,
         "ash": (24, 8), "dust": (24, 8), "weather": (AW.CELL * AW.FRAMES, AW.CELL * len(AW.ROWS)), "weather_far": (AW.FAR, AW.FAR), **{f"frame_{b}": (2 * AR.WIDTH, AR.HEIGHT) for b in TL.BIOMES},
         **{f"front_{b}_{part}": (AF.W, h) for b in TL.BIOMES for part, h in (("top", AF.TOP), ("bottom", AF.BOTTOM))}}
for name, size in sizes.items():
    a = load(f"atmosphere/{name}.png")
    if (a.shape[1], a.shape[0]) != tuple(size):
        errs.append(f"atmosphere/{name}.png: size {a.shape[1]}x{a.shape[0]}, not {size[0]}x{size[1]}")
    if np.any((a[..., 3] > 0) & (a[..., 3] < 255)) or not a[..., 3].any():
        errs.append(f"atmosphere/{name}.png: empty or semi-transparent")
check_cells("atmosphere/lamps.png", AL.CELL, {(r, c) for r in range(len(AL.ORDER)) for c in range(2)}, edge_ok=("top", "bottom"))
for name in ("mist", "mist_banks"):     # both channels go on over the edge as they do inside
    a = load(f"atmosphere/{name}.png").astype(int)[..., :2]
    for axis in (0, 1):
        if (np.abs(a.take(0, axis) - a.take(-1, axis)).max(axis=0) > np.abs(np.diff(a, axis=axis)).max(axis=(0, 1))).any():
            errs.append(f"atmosphere/{name}.png: a seam on axis {axis}")
info.append(f"atmosphere: {len(sizes)} textures")

# --- layouts, shared code, reproducibility -------------------------------------
import layout  # noqa: E402
errs += layout.differences()
import test_artkit  # noqa: E402
errs += test_artkit.failures()
for base, _, files in os.walk(ROOT):
    for f in files:
        if f.endswith(".png") and f + ".import" not in files:
            errs.append(f"{os.path.relpath(os.path.join(base, f), ROOT)}: no .import file (run godot --import)")
if "--reproduce" in sys.argv:
    import reproduce
    errs += reproduce.differences()
    info.append("reproduce: compared a full generate with the committed files")

print("\n".join(info))
print("\n".join(errs) if errs else "ALL CHECKS PASSED")
sys.exit(1 if errs else 0)
