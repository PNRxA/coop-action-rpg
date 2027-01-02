"""Refreshes the tables of docs/ART_PASS.md: every art asset of the game, counted from the shipped
manifests, with what the art pass has redrawn (the `redraw/` tables) and which session owns the rest.

    python3 tools/artgen/inventory.py            # rewrite the tables
    python3 tools/artgen/inventory.py --check    # exit 1 if they are out of date

One row per sheet or set, so parallel sessions change different lines. After a merge just run it.
"""
from __future__ import annotations

import json
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import redraw  # noqa: E402
from companions_data import ACCESSORIES, COLOURS, ROWS  # noqa: E402

ROOT = os.path.abspath(os.path.join(HERE, "..", ".."))
ASSETS = os.path.join(ROOT, "godot", "assets")
DOC = os.path.join(ROOT, "docs", "ART_PASS.md")
BEGIN, END = "<!-- inventory:begin -->", "<!-- inventory:end -->"

BIOMES = {"ruins": "foundation", "crystal": "caverns", "foundry": "cinderworks", "gale": "galewell", "tide": "slackwater",
          "dusk": "plumbless", "eaves": "eaves"}
ENEMY = {**dict.fromkeys(("shellgrub", "gloam_moth", "bloomspitter", "stonehorn", "driplurk", "colossus"), "foundation"),
         **dict.fromkeys(("anvilback", "slagworm", "cinderpot", "sparkmite", "kilnwraith"), "cinderworks"),
         **dict.fromkeys(("galeshrike", "reelhook", "cairnwarden", "hushpiper", "hushmote", "soughmother"), "galewell"),
         **dict.fromkeys(("wicklure", "ballastback", "knelljelly", "inkcuttle", "oarsman", "brinechoir", "ferrymaster",
                          "falselight"), "slackwater"),
         **dict.fromkeys(("thudkin", "glintwing", "lacuna", "assayer", "lintelhob", "lodehulk", "splicer", "counterpoise"),
                         "plumbless"),
         **dict.fromkeys(("dustkin", "douser", "swathe", "castor", "pincushion", "quarterjack", "caretaker"), "eaves")}
PROP = {**dict.fromkeys(("steam_vent", "steam_column", "conveyor", "furnace", "anvil_stack", "crucible", "chain_hoist",
                         "pipe_valve"), "cinderworks"),
        **dict.fromkeys(("gust_vane", "gust_streak", "updraft_grate", "updraft_column", "sounding_well", "windbanner",
                         "chime_post", "rope_post"), "galewell"),
        **dict.fromkeys(("trial_bell", "trial_plate", "trial_lantern", "trial_altar"), "caverns"),
        **dict.fromkeys(("water_surface", "water_bubble", "tide_gauge", "tide_bell", "drowned_light", "ferry_boat", "harbour_lamp",
                         "wreck_rib", "mooring_post", "diving_bell", "net_rack", "lock_gate_wheel", "gate_tide"), "slackwater"),
        **dict.fromkeys(("plumb_line", "turn_chime", "hung_lamp", "rigger_winch", "lead_stack", "inverted_door", "star_jar",
                         "scale_pan", "slab_chain", "gate_dusk"), "plumbless"),
        **dict.fromkeys(("dust_ledge", "wakelamp", "sheeted_armchair", "sheeted_table", "hat_stand", "loft_trunk", "book_stack", "loft_ladder", "great_reel",
                         "button_pile", "linen_pile", "jar_of_buttons", "broken_toy", "stopped_clock", "slatted_hatch", "nailed_note", "hung_coat",
                         "clock_weight", "great_rope", "pendulum", "cobweb_corner", "spikes_eaves", "gate_eaves"), "eaves"),
        "merchant": "people", "lodge_ledger": "effects"}
# Drawn in the first place by the art pass or a set that has one owner.
UI = {"title": ("menu_background", "title_logo"), "save slots": ("card", "card_selected"),
      "HUD": ("bar_fill_hp", "bar_fill_mana", "bar_fill_xp", "bar_frame", "health_pip_empty", "health_pip_full",
              "hud_plate", "hud_portrait", "hud_portrait_back", "hud_icons", "level_badge", "ability_slot",
              "cooldown_mask", "status_frame", "party_frame", "nameplate"),
      "glyphs": ("keycap", "pad_glyphs", "pointer", "selector_0", "selector_1"),
      "chat and emotes": ("chat_bubble", "chat_tail", "emotes", "wheel_slot", "wheel_slot_active")}


def load(rel):
    with open(os.path.join(ASSETS, rel)) as f:
        return json.load(f)


def pngs(folder):
    return sorted(f[:-4] for f in os.listdir(os.path.join(ASSETS, folder)) if f.endswith(".png"))


def frames(e):
    return sum(a["frames"] for a in e["animations"].values())


def rows():
    """[(group, asset, amount, done, owner)]"""
    new = redraw.tables()
    files = new["FILES"]
    out = []

    def add(group, asset, amount, done, owner):
        out.append((group, asset, amount, bool(done), owner))

    for f in pngs("tiles"):
        b = f[:-6]
        add("Tilesets", f, "64 tiles", b in new["TILES"], BIOMES.get(b, "its own session"))
    for layer in load("backgrounds/backgrounds.json")["layers"]:
        add("Parallax", layer["name"], "640x360", layer["name"] in new["BACKGROUNDS"],
            BIOMES.get(layer["biome"], "its own session"))
    for key, e in load("enemies/enemies.json").items():
        fx = [k for k in e.get("fx", {}) if not k.endswith("_glow")]
        done = key in new["ENEMIES"] and all(k in new["ENEMY_FX"] for k in fx)
        boss = "Bosses" if e["cell"][0] >= 96 else "Enemies"
        add(boss, key + "".join(f", {k}" for k in fx), f"{frames(e)} frames"
            + (f" + {sum(frames(e['fx'][k]) for k in fx)} fx" if fx else ""), done, ENEMY.get(key, "its own session"))
    for key, e in load("props/props.json").items():
        add("Props", key, f"{frames(e)} frames", key in new["PROPS"], PROP.get(key, "foundation"))
    for key, e in load("npcs/npcs.json").items():
        rel = f"npcs/{key}.png"
        name = {"portraits": "Portraits", "stalls": "Props", "marks": "UI kit"}.get(key, "NPC sprites")
        owner = {"stalls": "foundation", "marks": "ui"}.get(key, "people")
        if key == "portraits":
            for who, a in e["animations"].items():
                add(name, who, f"{a['frames']} cells", rel in files, owner)
        else:
            add(name, key if key != "marks" else "npcs/marks (quest marks)", f"{frames(e)} frames", rel in files, owner)
    for layer, v in load("characters/parts.json")["layers"].items():
        add("Paper doll", layer, f"{len(v['variants'])} variants x 128 frames", True, "doll")
    add("Paper doll", "ui/cosmetics thumbs (derived)", "302 cells", True, "doll")
    kinds = {}
    for it in load("ui/ui.json")["icons"]["items"]:
        kinds.setdefault(it["id"].split("_")[0], []).append(it["id"])
    for k, ids in kinds.items():
        n = sum(i in new["ICONS"] for i in ids)
        add("Icons", f"{k}_*" if len(ids) > 1 else ids[0], f"{len(ids)} cells" + (f", {n} done" if 0 < n < len(ids) else ""),
            n == len(ids), "icons")
    left = [f for f in pngs("ui") if f != "icons"]
    for name, members in UI.items():
        have = [m for m in members if m in left]
        left = [f for f in left if f not in have]
        add("UI kit" if name != "title" else "Title screen", f"{name}: {', '.join(have)}", f"{len(have)} files",
            all(f"ui/{m}.png" in files for m in have), "ui")
    add("UI kit", "panels, buttons, slots, tabs: " + ", ".join(left), f"{len(left)} files",
        all(f"ui/{m}.png" in files for m in left), "ui")
    kit = pngs("ui/kit")
    add("UI kit", "ui/kit: " + ", ".join(kit), f"{len(kit)} files", all(f"ui/kit/{m}.png" in files for m in kit), "ui")
    add("UI kit", "ui/cosmetics badges", "28 cells", "ui/cosmetics/badges.png" in files, "ui")
    add("UI kit", "fonts: " + ", ".join(pngs("fonts")), f"{len(pngs('fonts'))} x 95 glyphs", all(f"fonts/{m}.png" in files for m in pngs("fonts")), "ui")
    add("UI kit", "world map (ui/map, nodes/world_map.rs)", f"{len(pngs('ui/map'))} files", all(f"ui/map/{m}.png" in files for m in pngs("ui/map")), "ui")
    add("UI kit", "app icon (godot/icon.png, icon.py)", "1 file", True, "ui")
    for key, v in load("vfx/vfx.json").items():
        n = v.get("frames", 0) * len(v.get("rows", {"a": 0})) or len(v.get("glyphs", ""))
        add("Effects", key, f"{n} frames", key in new["VFX"], "effects")
    lights = pngs("lights")
    add("Effects", "lights and fog: " + ", ".join(lights), f"{len(lights)} files", all(f"lights/{m}.png" in files for m in lights),
        "effects")
    for key in pngs("companions"):
        if key == "accessories":
            add("Companions", f"{key} ({', '.join(a[0] for a in ACCESSORIES)})", f"{len(ACCESSORIES)} x 4 frames + glow",
                f"companions/{key}.png" in files, "effects")
        elif not key.endswith("_glow"):
            n = sum(n for _, n, _ in ROWS)
            add("Companions", key, f"{n} frames x {COLOURS} colours + glow", f"companions/{key}.png" in files, "effects")
    with open(os.path.join(ROOT, "godot", "data", "furnishings.json")) as f:
        fd = json.load(f)
    for key, n in (("furnishings", len(fd["furnishings"])), ("walls", len(fd["walls"])), ("floors", len(fd["floors"])),
                   ("trophies", len(fd["plaques"])), ("trophy_board", 1)):
        add("Lodgings", key, f"{n} drawings", f"lodgings/{key}.png" in files or key == "furnishings" and len(new["FURNISH"]) == n,
            "effects")
    return out


def table():
    data = rows()
    groups = list(dict.fromkeys(r[0] for r in data))
    out = ["| Group | Done | Of |", "| --- | --- | --- |"]
    for g in groups:
        rs = [r for r in data if r[0] == g]
        out.append(f"| {g} | {sum(r[3] for r in rs)} | {len(rs)} |")
    for g in groups:
        out += ["", f"### {g}", "", "| Asset | Amount | Status | Session |", "| --- | --- | --- | --- |"]
        out += [f"| {a} | {n} | {'**done**' if d else 'todo'} | {o} |" for gg, a, n, d, o in data if gg == g]
    return "\n".join(out)


def current():
    """(the document, the document with fresh tables)"""
    with open(DOC) as f:
        text = f.read()
    return text, re.sub(f"{BEGIN}.*{END}", lambda _: f"{BEGIN}\n{table()}\n{END}", text, flags=re.S)


if __name__ == "__main__":
    old, fresh = current()
    if "--check" in sys.argv:
        print("up to date" if old == fresh else "docs/ART_PASS.md is out of date: run tools/artgen/inventory.py")
        sys.exit(old != fresh)
    with open(DOC, "w") as f:
        f.write(fresh)
