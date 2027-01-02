"""The cosmetics catalogue (`godot/data/cosmetics.json`) plus its art that is not a paper-doll
layer: wardrobe thumbnails (`ui/cosmetics/thumbs.png`) and companion sheets (`companions/`). The
nameplate badges (`ui/cosmetics/badges.png`) are drawn in redraw/ui_marks.py.

Every paper-doll variant is one catalogue item (`<layer>_NN`, the same id as in
`characters/parts.json`) with a display name, a wardrobe category, its set, default dyes and how
it is earned (`source`). The game embeds the same JSON as its fallback
(`crates/client/src/logic/cosmetics.rs`); `verify.py` and the Rust tests check both.
"""
from __future__ import annotations

import json
import os
import re

import numpy as np
from PIL import Image

import companions_data
import parts as P
import rig

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.abspath(os.path.join(HERE, "..", ".."))

SLOT = {"cape": "Cape", "body": "Body", "bottom": "Bottom", "top": "Top", "face": "Face",
        "hair": "Hair", "headgear": "Headgear", "weapon": "Weapon", "brows": "Brows",
        "mouth": "Mouth", "face_acc": "FaceAcc", "hip": "Hip"}
CATEGORY = {"hair": "hair", "face": "face", "mouth": "face", "brows": "face", "body": "body",
            "headgear": "head", "top": "top", "bottom": "bottom", "cape": "back",
            "hip": "accessory", "face_acc": "accessory", "weapon": "weapon"}
LEGACY = {"cape": 5, "body": 1, "bottom": 8, "top": 10, "face": 8, "hair": 10, "headgear": 10,
          "weapon": 8, "brows": 0, "mouth": 8, "face_acc": 0, "hip": 0}
GEAR = ("headgear", "top", "bottom", "cape", "weapon")
WEAPON_SKILLS = ["thornblade", "longedge", "stonebreak", "reedlance", "fangwork", "hewing", "rootstaff",
                 "reaping"]
RANGED_SKILLS = ["quickstring", "windlass", "skipstone"]        # bow, arbalest, sling (docs/RANGED.md)
RANGED_GEAR = (*range(33, 48), *range(54, 57), *range(95, 98))  # tiers I to V, VI, then VII: looks of items
MAGIC_SKILLS = ["mothlight", "threadwork", "smoulder"]          # wisplamp, spindle, censer (docs/MAGIC.md)
MAGIC_GEAR = (*range(57, 75), *range(98, 101))                  # tiers I to VI, then VII


def dye_table():
    """Dye id -> rgb, read from the game's catalogue so thumbnails use the real colours."""
    src = open(os.path.join(REPO, "crates", "client", "src", "logic", "cosmetics.rs")).read()
    out = {}
    for m in re.finditer(r'mk_dye\(\s*"([a-z_]+)",\s*"[^"]*",\s*(\d+),\s*(\d+),\s*(\d+)', src):
        out[m.group(1)] = (int(m.group(2)), int(m.group(3)), int(m.group(4)))
    # the Slackwater's dyes, in case the art is built before the game's list has them
    out.setdefault("drowned_light", (230, 255, 128))
    out.setdefault("coral_rust", (208, 110, 88))
    return out


def deed_names():
    """Deed id -> name, read from the game's list (None: shuttered, its name is a secret)."""
    src = open(os.path.join(REPO, "crates", "client", "src", "logic", "deeds", "list.rs")).read()
    row = r'(shut\(\s*)?\bd\(\s*\d+,\s*"([a-z_]+)",\s*\w+,\s*"([^"]+)"'
    return {m.group(2): None if m.group(1) else m.group(3) for m in re.finditer(row, src)}


def by_name(layer, name):
    for i, e in enumerate(P.VARIANTS[layer]):
        if e[0] == name:
            return f"{layer}_{i + 1:02d}"
    raise KeyError((layer, name))


# ---------------------------------------------------------------------------
# Sets: (id, name, theme, [(layer, piece name)], default dyes [p, s, t])
# ---------------------------------------------------------------------------

SETS = [
    ("mossbound", "Mossbound", "biome:ruins",
     [("headgear", "Mossbound Hood"), ("top", "Mossbound Tunic"), ("bottom", "Mossbound Leggings"),
      ("cape", "Fern Cloak"), ("face_acc", "Leaf Mask"), ("hip", "Glowmoss Sprig")],
     ["fern", "moss", "mint"]),
    ("geode", "Geode", "biome:crystal",
     [("headgear", "Geode Circlet"), ("top", "Geode Vest"), ("bottom", "Geode Greaves"),
      ("cape", "Geode Shards"), ("face_acc", "Geode Face-Gems")],
     ["slate", "teal", "glacier"]),
    ("cinderforged", "Cinderforged", "biome:foundry",
     [("headgear", "Cinderforged Helm"), ("top", "Cinderforged Coat"), ("bottom", "Cinderforged Trousers"),
      ("cape", "Chimney Pack"), ("face_acc", "Soot Smudges")],
     ["charcoal", "rust", "amber_glow"]),
    ("colossus", "Lantern Colossus", "boss:colossus",
     [("headgear", "Lantern-Cage Helm"), ("top", "Colossus Plate"), ("bottom", "Colossus Greaves"),
      ("cape", "Lantern on a Pole")],
     ["slate", "sand", "lantern_gold"]),
    ("kilnwraith", "Kilnwraith", "boss:kilnwraith",
     [("headgear", "Wraith Hood"), ("top", "Ashen Wraith Robe"), ("bottom", "Wraith Tatters"),
      ("cape", "Ember-Hem Cloak"), ("face_acc", "Kiln Mask")],
     ["pewter", "charcoal", "kiln_glow"]),
    ("delver", "Delver", "skill:delving",
     [("headgear", "Delver's Lamp Helmet"), ("top", "Delver's Padded Vest"), ("bottom", "Delver's Knee-pads"),
      ("cape", "Ore Pack")],
     ["olive", "cocoa", "marigold"]),
    ("forager", "Forager", "skill:foraging",
     [("headgear", "Forager's Wide Hat"), ("hip", "Herb Satchel"), ("top", "Forager's Leaf Poncho"),
      ("hip", "Glowmoss Sprig")],
     ["straw", "fern", "blossom"]),
    ("angler", "Angler", "skill:angling",
     [("headgear", "Angler's Rain Hat"), ("hip", "Fishing Creel"), ("top", "Angler's Oilskin"),
      ("bottom", "Angler's Waders")],
     ["buttercup", "navy", "pewter"]),
    ("scrounger", "Scrounger", "skill:scrounging",
     [("headgear", "Scrounger's Patch Cap"), ("bottom", "Scrounger's Patched Trousers"),
      ("top", "Scrounger's Patchwork"), ("cape", "Junk Pack")],
     ["tanbark", "olive", "brick"]),
    ("hearth_cook", "Hearth Cook", "skill:hearthcraft",
     [("hip", "Ladle and Spoon"), ("headgear", "Cook's Toque"), ("top", "Cook's Apron"),
      ("bottom", "Checked Kitchen Trousers")],
     ["chalk", "brick", "pewter"]),
    ("stillworker", "Stillworker", "skill:stillwork",
     [("hip", "Hip Flask"), ("face_acc", "Filter Mask"), ("top", "Stillworker's Coat"),
      ("hip", "Bottle Bandolier"), ("headgear", "Stillworker's Cap")],
     ["chalk", "seafoam", "sporebloom"]),
    ("anvilwright", "Anvilwright", "skill:anvilwork",
     [("headgear", "Smith's Cap"), ("top", "Smith's Leather Apron"), ("hip", "Hammer Loop")],
     ["cocoa", "charcoal", "rust"]),
    ("lamplighter", "Lamplighter", "faction:lamplighters",
     [("headgear", "Lamplighter's Peaked Hat"), ("top", "Lamplighter Longcoat"),
      ("bottom", "Lamplighter Boots"), ("hip", "Belt Lantern")],
     ["navy", "charcoal", "lantern_gold"]),
    ("warden", "Warden", "faction:wardens",
     [("headgear", "Warden Kettle Helm"), ("top", "Warden Brigandine"), ("bottom", "Warden Legplates"),
      ("cape", "Warden Banner")],
     ["pewter", "crimson", "straw"]),
    ("wanderer", "Wandering Moth", "faction:wanderers",
     [("headgear", "Moth-Feather Hat"), ("top", "Wanderer's Layered Robe"), ("cape", "Moth Wings"),
      ("hip", "Coin Purse")],
     ["lavender", "plum", "sand"]),
    ("mender", "Mender", "faction:menders",
     [("headgear", "Mender's Veil"), ("top", "Mender's Robe"), ("bottom", "Mender's Long Skirt"),
      ("face_acc", "Mender's Face Veil")],
     ["chalk", "sky", "lantern_gold"]),
    ("cartographer", "Cartographer", "faction:cartographers",
     [("headgear", "Wayfinder's Folded Hat"), ("top", "Cartographer's Coat"), ("hip", "Map Case"),
      ("cape", "Map Tube"), ("face_acc", "Monocle")],
     ["teal", "sand", "straw"]),
    ("windwarden", "Windwarden", "biome:gale",
     [("headgear", "Windwarden Hood"), ("top", "Windwarden Wrap"), ("bottom", "Windwarden Leggings"),
      ("cape", "Prayer-Cloth Streamer")],
     ["glacier", "rose", "galeglass"]),
    ("soughmother", "Soughmother", "boss:soughmother",
     [("headgear", "Sough Cowl"), ("top", "Gill-Light Mantle"), ("bottom", "Undertow Tatters"),
      ("cape", "Ray-Wing Cloak")],
     ["ink", "navy", "sough_breath"]),
    ("sounding", "Sounding", "endgame:sounding",
     [("cape", "Fathom Cloak"), ("headgear", "Line-Walker's Lamp Hood"), ("top", "Deep-Sounded Coat")],
     ["navy", "chalk", "galeglass"]),
    ("seal_bearer", "Seal-Bearer", "endgame:trials",
     [("headgear", "Seal-Bearer's Circlet"), ("cape", "Twinlock Mantle"), ("top", "Gloamwalker Coat")],
     ["teal", "charcoal", "lantern_gold"]),
    ("falselight", "Falselight", "boss:falselight",
     [("headgear", "Beacon Crown"), ("top", "Lampkeeper's Shell Coat"), ("cape", "Lighthouse Pack")],
     ["shell_bone", "coral_rust", "drowned_light"]),
    ("saltworn", "Saltworn", "biome:tide",
     [("headgear", "Saltworn Tricorn"), ("top", "Saltworn Oilcoat"), ("bottom", "Saltworn Breeches"),
      ("hip", "Glass Float"), ("face_acc", "Barnacle Half-Mask")],
     ["wine", "shell_bone", "seafoam"]),
    ("ferryfolk", "Ferryfolk", "faction:ferryfolk",
     [("headgear", "Ferrykeeper's Souwester"), ("top", "Ferrykeeper's Coat"), ("cape", "Tide-Net Cape"),
      ("hip", "Pearl String")],
     ["slate", "straw", "lantern_gold"]),
    ("rigger", "Rigger", "biome:dusk",
     [("headgear", "Rigger's Jib Cap"), ("top", "Rigger's Line Coat"), ("bottom", "Ballast Breeches"),
      ("cape", "Line-Coil Pack"), ("hip", "Plumb Bob")],
     ["heather", "crimson", "pewter"]),
    ("counterpoise", "Counterpoise", "boss:counterpoise",
     [("headgear", "Balance Crown"), ("top", "Coursed Stone Coat"), ("cape", "Plumb-Line Mantle"),
      ("face_acc", "Level Mask")],
     ["slate", "starsteel", "shell_bone"]),
    ("housekeeper", "Housekeeper", "biome:eaves",
     [("headgear", "Housekeeper's Mob Cap"), ("top", "Ticking Smock"), ("bottom", "Scrubbing Breeches"),
      ("cape", "Broom and Beater"), ("hip", "Feather Duster")],
     ["lilac_slate", "shell_bone", "tanbark"]),
    ("caretaker", "Caretaker", "boss:caretaker",
     [("headgear", "Lamp-Snuffer Cap"), ("top", "Coat of a Hundred Keys"), ("cape", "The Great Dust Sheet"),
      ("face_acc", "A Fold for a Face")],
     ["pewter", "inkwash", "tallowlight"]),
    ("foundry_hand", "Foundry Hand", "faction:foundry",
     [("headgear", "Foundry Soot Cap"), ("top", "Foundry Overalls"), ("face_acc", "Neck Scarf")],
     ["cornflower", "rust", "charcoal"]),
    ("tallykeeper", "Tallykeeper", "endgame:challenges",
     [("headgear", "Glintglass Brim"), ("cape", "Tallykeeper's Mantle"), ("hip", "Pocket Almanac")],
     ["straw", "cocoa", "sough_breath"]),
    ("night_door", "Night Door", "named:night_door",
     [("weapon", "Cellar Door"), ("weapon", "The Long Pause"), ("weapon", "Come-Along"), ("headgear", "Keyhole Helm"),
      ("top", "Doorkeeper's Coat"), ("bottom", "Heavy Welcome")],
     ["cornflower", "pewter", "lantern_gold"]),
    ("sickroom_candles", "Sickroom Candles", "named:sickroom_candles",
     [("weapon", "Kind Regards"), ("weapon", "Guest Fire"), ("weapon", "The Last Straw"), ("headgear", "Matron's Cap"),
      ("cape", "Nightwatch Blanket"), ("top", "Lamplit Apron")],
     ["chalk", "brick", "lantern_gold"]),
    ("call_and_answer", "Call and Answer", "named:call_and_answer",
     [("weapon", "Small Print"), ("weapon", "Hand-Me-Down"), ("weapon", "Round Trip"), ("headgear", "Prompter's Hat"),
      ("top", "Echo Waistcoat"), ("cape", "Cue Cloak")],
     ["plum", "shell_bone", "lavender"]),
    ("featherweight", "Featherweight", "named:featherweight",
     [("weapon", "Arm's Length"), ("weapon", "Homesick"), ("weapon", "Knock-On Effect"), ("bottom", "Stilt Breeches"),
      ("cape", "Paper Wings"), ("headgear", "Juggler's Cap")],
     ["coral", "shell_bone", "pewter"]),
    ("close_shave", "Close Shave", "named:close_shave",
     [("weapon", "The Other Hand"), ("weapon", "Running Repairs"), ("top", "Moth-Eaten Duster"), ("bottom", "Quick Goodbyes"),
      ("cape", "Stand-In")],
     ["sand", "cocoa", "shell_bone"]),
    ("lost_property", "Lost Property", "boss:giant",
     [("headgear", "Crooked Chimney"), ("top", "Rope-Bound Coat"), ("cape", "Beard of Lines"), ("hip", "Someone's Kettle")],
     ["lampblack_rose", "shell_bone", "crimson"]),
    ("halfpace", "Halfpace", "chart",
     [("headgear", "Halfpace's Hat"), ("top", "Measured Coat"), ("cape", "Bundle of Charts")],
     ["tanbark", "shell_bone", "straw"]),
]

# Pieces that wear their own dyes rather than their set's.
ITEM_DYES = {
    ("cape", "Tide-Net Cape"): ["seafoam", "straw", "drowned_light"],
    ("hip", "Pearl String"): ["chalk", "drowned_light", "lantern_gold"],
    ("cape", "Tallykeeper's Mantle"): ["lampblack_rose", "tallowlight", "sough_breath"],
    ("hip", "Pocket Almanac"): ["tanbark", "shell_bone", "sough_breath"],
    ("headgear", "Keyhole Helm"): ["starsteel", "pewter", "lantern_gold"],
    ("bottom", "Heavy Welcome"): ["heather", "tanbark", "pewter"],
    ("cape", "Nightwatch Blanket"): ["cornflower", "brick", "straw"],
    ("top", "Lamplit Apron"): ["teal", "chalk", "lantern_gold"],
    ("headgear", "Prompter's Hat"): ["plum", "shell_bone", "lantern_gold"],
    ("cape", "Cue Cloak"): ["crimson", "wine", "lantern_gold"],
    ("cape", "Paper Wings"): ["shell_bone", "sand", "brick"],
    ("headgear", "Paper Boat"): ["chalk", "pewter", "slate"],
    ("cape", "Lantern-Strung Cloak"): ["navy", "tanbark", "lantern_gold"],
    ("cape", "Scarf for Two"): ["brick", "chalk", "straw"],
    ("hip", "Tin Mug"): ["chalk", "pewter", "cornflower"],
    ("face_acc", "Moonless Blindfold"): ["soot", "slate", "lavender"],
    ("headgear", "Juggler's Cap"): ["teal", "coral", "buttercup"],
    ("bottom", "Quick Goodbyes"): ["pine", "tanbark", "shell_bone"],
    ("cape", "Stand-In"): ["teal", "sand", "marigold"],
    ("headgear", "Candle Thief"): ["indigo", "sand", "lantern_gold"],
    ("cape", "Long Shadow"): ["inkwash", "quartzlight", "lantern_gold"],
    ("top", "Yesterday's Coat"): ["cornflower", "lavender", "lantern_gold"],
    ("top", "Deep Pockets"): ["inkwash", "sand", "amber_glow"],
    ("cape", "Owed and Paid"): ["sand", "inkwash", "crimson"],
    ("headgear", "Crooked Chimney"): ["slate", "lampblack_rose", "lantern_gold"],
    ("cape", "Beard of Lines"): ["shell_bone", "slate", "lantern_gold"],
    ("headgear", "Housekeeper's Mob Cap"): ["shell_bone", "lilac_slate", "tanbark"],
    ("cape", "Broom and Beater"): ["pewter", "sand", "tanbark"],
    ("hip", "Feather Duster"): ["lavender", "shell_bone", "tanbark"],
    ("headgear", "Lamp-Snuffer Cap"): ["pewter", "stray_pewter", "tallowlight"],
    ("cape", "The Great Dust Sheet"): ["pewter", "lilac_slate", "tanbark"],
    ("face_acc", "A Fold for a Face"): ["shell_bone", "tallowlight", "tallowlight"],
    ("hip", "Someone's Kettle"): ["stray_pewter", "crimson", "shrimp_brass"],
}

# ---------------------------------------------------------------------------
# Sources
# ---------------------------------------------------------------------------


def src(kind, **kw):
    d = {"kind": kind}
    d.update(kw)
    return d


SKILL_REWARDS = {
    # skill: {level: (layer, name) | ("pattern"|"companion"|"badge"|"stance"|"plate", id)}
    "stride": {10: ("bottom", "Stride Runners"), 25: ("face_acc", "Neck Scarf"), 40: ("pattern", "pinstripes"),
               50: ("badge", "boot")},
    "vaulting": {10: ("top", "Acrobat's Wrap"), 25: ("bottom", "Acrobat's Tights"), 40: ("stance", "proud"),
                 50: ("cape", "Half Cape")},
    "barkhide": {10: ("top", "Barkhide Cuirass"), 25: ("headgear", "Barkhide Antler Crown"),
                 40: ("body", "Stoneborn"), 50: ("badge", "shield")},
    "emberlore": {10: ("headgear", "Emberlore Circlet"), 25: ("top", "Emberlore Mantle"),
                  40: ("hair", "Ember Wisps"), 50: ("companion", "spark")},
    "tending": {10: ("headgear", "Flower Crown"), 25: ("hip", "Bell Charm"), 40: ("companion", "moss_sprite"),
                50: ("badge", "heart")},
    "anvilwork": {10: ("headgear", "Smith's Cap"), 25: ("top", "Smith's Leather Apron"),
                  40: ("hip", "Hammer Loop"), 50: ("badge", "anvil")},
    "gleaning": {10: ("hip", "Key Ring"), 25: ("cape", "Travel Pack"), 40: ("pattern", "dots"),
                 50: ("badge", "key")},
    "haggling": {10: ("hip", "Coin Purse"), 25: ("face_acc", "Monocle"), 40: ("headgear", "Tall Hat"),
                 50: ("badge", "coin")},
    "wayfaring": {10: ("cape", "Bedroll Pack"), 25: ("headgear", "Feathered Cap"), 40: ("cape", "Hooded Cloak"),
                  50: ("badge", "compass")},
    "kinship": {10: ("companion", "potlid_crab"), 25: ("headgear", "Paper Party Crown"),
                40: ("top", "Festival Shirt"), 50: ("companion", "lantern_jelly")},
    "delving": {10: ("headgear", "Delver's Lamp Helmet"), 25: ("top", "Delver's Padded Vest"),
                40: ("bottom", "Delver's Knee-pads"), 50: ("cape", "Ore Pack")},
    "foraging": {10: ("headgear", "Forager's Wide Hat"), 25: ("hip", "Herb Satchel"),
                 40: ("top", "Forager's Leaf Poncho"), 50: ("companion", "pebble_snail")},
    "angling": {10: ("headgear", "Angler's Rain Hat"), 25: ("hip", "Fishing Creel"), 40: ("top", "Angler's Oilskin"),
                50: ("bottom", "Angler's Waders")},
    "scrounging": {10: ("headgear", "Scrounger's Patch Cap"), 25: ("bottom", "Scrounger's Patched Trousers"),
                   40: ("top", "Scrounger's Patchwork"), 50: ("cape", "Junk Pack")},
    "hearthcraft": {10: ("hip", "Ladle and Spoon"), 25: ("headgear", "Cook's Toque"), 40: ("top", "Cook's Apron"),
                    50: ("bottom", "Checked Kitchen Trousers")},
    "stillwork": {10: ("hip", "Hip Flask"), 25: ("face_acc", "Filter Mask"), 40: ("top", "Stillworker's Coat"),
                  50: ("hip", "Bottle Bandolier")},
}
# weapon skills: 10 a badge, 25/40/50 the three themed skins of their class
for ci, sk_id in enumerate(WEAPON_SKILLS):
    SKILL_REWARDS[sk_id] = {10: ("badge", "blade" if ci in (0, 1, 4) else "hammer" if ci in (2, 5) else "staff"),
                            25: ("weapon", 9 + ci), 40: ("weapon", 17 + ci), 50: ("weapon", 25 + ci)}
# ranged skills: 10 a badge, 25/40 the two skins of their family, 50 a title style (their Cinderforged look
# is tier III gear)
for ci, sk_id in enumerate(RANGED_SKILLS):
    SKILL_REWARDS[sk_id] = {10: ("badge", ("bow", "arbalest", "sling")[ci]), 25: ("weapon", 48 + ci),
                            40: ("weapon", 51 + ci), 50: ("plate", ("fletched", "arbalester", "rippled")[ci])}
for ci, sk_id in enumerate(MAGIC_SKILLS):                       # the same for the magic ones
    SKILL_REWARDS[sk_id] = {10: ("badge", ("wisplamp", "spindle", "censer")[ci]), 25: ("weapon", 75 + ci),
                            40: ("weapon", 78 + ci), 50: ("plate", ("mothlit", "threadbound", "smouldering")[ci])}

BOSS_REWARDS = {
    "colossus": [("headgear", "Lantern-Cage Helm"), ("top", "Colossus Plate"), ("cape", "Lantern on a Pole"),
                 ("badge", "lantern"), ("pattern", "diamonds"), ("companion", "lamp_bearer")],
    "kilnwraith": [("headgear", "Wraith Hood"), ("top", "Ashen Wraith Robe"), ("face_acc", "Kiln Mask"),
                   ("cape", "Ember-Hem Cloak"), ("badge", "flame"), ("companion", "ember_newt")],
    "soughmother": [("headgear", "Sough Cowl"), ("top", "Gill-Light Mantle"), ("bottom", "Undertow Tatters"),
                    ("cape", "Ray-Wing Cloak"), ("badge", "gale"), ("companion", "breath_wisp")],
    "falselight": [("headgear", "Beacon Crown"), ("top", "Lampkeeper's Shell Coat"), ("cape", "Lighthouse Pack"),
                   ("badge", "beacon"), ("companion", "drowned_wisp")],
    "counterpoise": [("headgear", "Balance Crown"), ("top", "Coursed Stone Coat"), ("cape", "Plumb-Line Mantle"),
                     ("face_acc", "Level Mask"), ("companion", "pennyweight")],
    "caretaker": [("headgear", "Lamp-Snuffer Cap"), ("top", "Coat of a Hundred Keys"), ("cape", "The Great Dust Sheet"),
                  ("face_acc", "A Fold for a Face"), ("companion", "nightlight")],
}
SOUNDING_REWARDS = {   # deepest fathom of the Sounding ever cleared (character)
    5: [("cape", "Fathom Cloak")], 10: [("headgear", "Line-Walker's Lamp Hood")],
    15: [("companion", "fathom_ray")], 20: [("top", "Deep-Sounded Coat"), ("badge", "fathom")],
}
TRIAL_SHOP = {   # the Lantern Trials' shop (docs/TRIALS.md): price in trial seals
    ("badge", "seal"): 20, ("plate", "sealbound"): 25, ("headgear", "Seal-Bearer's Circlet"): 30,
    ("cape", "Twinlock Mantle"): 40, ("top", "Gloamwalker Coat"): 45,
}
CHALLENGE_SHOP = {   # the glint shelf of the daily and weekly challenges: price in glints
    ("badge", "tally"): 90, ("hip", "Pocket Almanac"): 100, ("plate", "glintworked"): 120,
    ("headgear", "Glintglass Brim"): 150, ("cape", "Tallykeeper's Mantle"): 180,
}
NAMED_FIRST = 1701      # named gear (docs/NAMED_GEAR.md): the looks in the order of their item ids; own the item, wear the look
NAMED_GEAR = [*(("weapon", n) for n in range(81, 95)),
              ("headgear", "Keyhole Helm"), ("top", "Doorkeeper's Coat"), ("bottom", "Heavy Welcome"),
              ("headgear", "Matron's Cap"), ("cape", "Nightwatch Blanket"), ("top", "Lamplit Apron"),
              ("headgear", "Prompter's Hat"), ("top", "Echo Waistcoat"), ("cape", "Cue Cloak"),
              ("bottom", "Stilt Breeches"), ("cape", "Paper Wings"), ("headgear", "Juggler's Cap"),
              ("top", "Moth-Eaten Duster"), ("bottom", "Quick Goodbyes"), ("cape", "Stand-In"),
              ("headgear", "Candle Thief"), ("cape", "Long Shadow"), ("top", "Yesterday's Coat"),
              ("top", "Deep Pockets"), ("cape", "Owed and Paid")]
DEED_REWARDS = {    # deeds (docs/DEEDS.md): the step that brings it, `<id>/<step>` of logic/deeds/list.rs
    ("headgear", "Paper Boat"): "rising_tide/1", ("hip", "Tin Mug"): "larder/2", ("badge", "duet"): "in_time/1",
    ("cape", "Scarf for Two"): "all_hands/2", ("face_acc", "Moonless Blindfold"): "nothing_to_see_by/1",
    ("badge", "strung"): "windows/1", ("cape", "Lantern-Strung Cloak"): "windows/3",
    ("plate", "shuttered"): "loose_shutters/1", ("stance", "off_duty"): "nowhere_to_be/1",
}
DUSK_NAMED = 1730       # from this item id on: only from bosses in a darkened world, and in no set
GIANT_NAMED = 1733      # and from this one on: out of Old Fathom's beard (docs/OLD_FATHOM.md), in no set either
GIANT_REWARDS = {       # what else it gives back: the gift's id in logic/giant.rs
    ("hip", "Someone's Kettle"): "kettle", ("companion", "ravel"): "ravel", ("headgear", "Crooked Chimney"): "chimney",
    ("top", "Rope-Bound Coat"): "rope_coat", ("cape", "Beard of Lines"): "line_cape",
}
CHART_REWARDS = {       # Halfpace's caches (docs/CHARTS.md): the gift's id in logic/charts/gifts.rs
    ("headgear", "Halfpace's Hat"): "halfpace_hat", ("top", "Measured Coat"): "measured_coat",
    ("cape", "Bundle of Charts"): "bundle_of_charts",
}
QUEST_REWARDS = {
    "kindred_flames": [("headgear", "Lamplighter's Peaked Hat")],
    "lamplighters_dash": [("hip", "Belt Lantern")],
    "signal_fires": [("bottom", "Lamplighter Boots")],
    "embers_home": [("top", "Lamplighter Longcoat"), ("plate", "ember")],
    "glimmer_and_grief": [("headgear", "Mender's Veil")],
    "warm_hands": [("top", "Mender's Robe")],
    "forager_basket": [("face_acc", "Mender's Face Veil")],
    "kitchen_duty": [("bottom", "Mender's Long Skirt")],
    "down_the_hollow": [("headgear", "Wayfinder's Folded Hat")],
    "blank_spaces": [("top", "Cartographer's Coat")],
    "beacon_run": [("hip", "Map Case"), ("pattern", "stripes")],
    "smoke_child": [("headgear", "Foundry Soot Cap")],
    "small_repairs": [("face_acc", "Neck Scarf")],
    "up_the_flue": [("top", "Foundry Overalls")],
    "kiln_heart": [("pattern", "hem")],
    "shoulder_to_shoulder": [("plate", "warden")],
    "jorys_pack": [("hip", "Coin Purse")],
    "bottled_sparks": [("companion", "glow_moth")],
    "candle_ends": [("companion", "wickling")],
    # the Slackwater (act 5)
    "lantern_quay": [("headgear", "Ferrykeeper's Souwester")],
    "dregs_salvage": [("cape", "Tide-Net Cape")],
    "bell_ringer": [("companion", "ferry_crab")],
    "the_last_crossing": [("top", "Ferrykeeper's Coat")],
    # the Plumbless (act 6)
    "riggers_rest": [("top", "Rigger's Line Coat")],
    "dead_weight": [("headgear", "Rigger's Jib Cap")],
    "even_keel": [("cape", "Line-Coil Pack")],
    "loose_change": [("companion", "kiteling")],
    # the Eaves (act 7)
    "the_landing": [("top", "Ticking Smock")],
    "spring_cleaning": [("headgear", "Housekeeper's Mob Cap")],
    "still_in_use": [("cape", "Broom and Beater")],
    "odd_buttons": [("companion", "tuffet")],
}
BOUNTY_REWARDS = {   # bounties completed (account compendium)
    3: [("headgear", "Warden Kettle Helm")], 8: [("top", "Warden Brigandine")],
    15: [("bottom", "Warden Legplates")], 25: [("cape", "Warden Banner"), ("badge", "star")],
    35: [("bottom", "Colossus Greaves")], 45: [("bottom", "Wraith Tatters")],
}
COMPENDIUM_REWARDS = {   # looks unlocked (compendium "Looks" metric)
    ("looks", 15): [("pattern", "checks")], ("looks", 40): [("plate", "gilded")],
    ("looks", 80): [("badge", "crown")], ("zones", 12): [("cape", "Map Tube")],
    ("zones", 19): [("plate", "wayfinder")], ("kinds", 11): [("badge", "moth")],
}
CRAFT_REWARDS = [   # (recipe id, station skill, level, inputs, (kind, id))
    ("tailor_cinder_helm", "anvilwork", 15, [[956, 3], [970, 1]], ("headgear", "Cinderforged Helm")),
    ("tailor_cinder_coat", "anvilwork", 20, [[956, 4], [954, 4], [970, 1]], ("top", "Cinderforged Coat")),
    ("tailor_cinder_trousers", "anvilwork", 18, [[956, 3], [954, 3]], ("bottom", "Cinderforged Trousers")),
    ("tailor_chimney_pack", "anvilwork", 25, [[956, 5], [970, 2]], ("cape", "Chimney Pack")),
    ("tailor_wanderer_robe", "stillwork", 12, [[954, 6], [953, 4]], ("top", "Wanderer's Layered Robe")),
    ("tailor_moth_hat", "stillwork", 10, [[954, 3], [957, 2]], ("headgear", "Moth-Feather Hat")),
    ("tailor_soot_smudges", "stillwork", 1, [[955, 2]], ("face_acc", "Soot Smudges")),
    ("tailor_pattern_checks", "hearthcraft", 8, [[954, 4]], ("pattern", "checks")),
    ("tailor_pearl_string", "anvilwork", 48, [[1004, 4], [978, 2], [1036, 1]], ("hip", "Pearl String")),
    ("companion_crumb_mouse", "hearthcraft", 6, [[1011, 3], [1031, 2]], ("companion", "crumb_mouse")),
    ("companion_rivet_beetle", "anvilwork", 20, [[956, 4], [954, 2], [970, 1]], ("companion", "rivet_beetle")),
]
DROP_SETS = {   # rare drops in a biome: per mille per kill
    "ruins": [("headgear", "Mossbound Hood"), ("top", "Mossbound Tunic"), ("bottom", "Mossbound Leggings"),
              ("cape", "Fern Cloak"), ("face_acc", "Leaf Mask"), ("hair", "Mossy Tangle"), ("hip", "Glowmoss Sprig")],
    "crystal": [("headgear", "Geode Circlet"), ("top", "Geode Vest"), ("bottom", "Geode Greaves"),
                ("cape", "Geode Shards"), ("face_acc", "Geode Face-Gems"), ("hair", "Crystal Crest")],
    "foundry": [("cape", "Gloam Wings")],
    "gale": [("headgear", "Windwarden Hood"), ("top", "Windwarden Wrap"), ("bottom", "Windwarden Leggings"),
             ("cape", "Prayer-Cloth Streamer")],
    "tide": [("headgear", "Saltworn Tricorn"), ("top", "Saltworn Oilcoat"), ("bottom", "Saltworn Breeches"),
             ("hip", "Glass Float"), ("face_acc", "Barnacle Half-Mask")],
    "dusk": [("bottom", "Ballast Breeches"), ("hip", "Plumb Bob")],
    "eaves": [("bottom", "Scrubbing Breeches"), ("hip", "Feather Duster")],
}
COMPANION_DROPS = {   # companions some foes of a biome leave behind: foes (enemies.json ids), per mille per kill
    "geode_urchin": ("crystal", [4, 5], 20), "thistle_wren": ("gale", [12], 25),
}
COMPANION_CATCH = {"lily_hopper": ("ruins", 50)}     # hooked while fishing in a biome: per mille per catch
COMPANION_EVENT = {"vigil_owl": 1}                   # world events seen through to their goal
SECRETS = {
    "mirror_dance": [("face", "Glow-eyed"), ("body", "Glowing Antennae")],
    "group_photo": [("companion", "ink_bat"), ("badge", "camera")],
}
FREE = {
    "top": ["Linen Shirt", "Knit Sweater", "Sailor Blouse"],
    "bottom": ["Cargo Trousers", "Wrap Skirt", "Sandalled Leggings"],
    "headgear": ["Beret", "Knit Beanie", "Bandana"],
    "face_acc": ["Round Glasses", "War Paint", "Head Bandage", "Half-Moon Spectacles"],
    "hip": ["Belt Pouch"],
    "cape": [],
}
SHOP = {   # merchant's rotating cosmetics stock: price
    ("top", "Quilted Gambeson"): 260, ("top", "Layered Tabard"): 300, ("top", "Shawl Wrap"): 220,
    ("top", "Laced Jerkin"): 240, ("top", "Puff-Sleeve Doublet"): 320, ("bottom", "Puffed Breeches"): 200,
    ("bottom", "Pleated Skirt"): 200, ("bottom", "Riding Trousers"): 240, ("headgear", "Straw Hat"): 160,
    ("headgear", "Bucket Hat"): 150, ("headgear", "Feathered Cap"): 0, ("headgear", "Fox-Eared Hood"): 420,
    ("cape", "Quiver"): 260, ("cape", "Snail-Shell Pack"): 380, ("hip", "Chained Tome"): 180,
    ("hip", "Bell Charm"): 0, ("face_acc", "Face Scarf"): 140, ("face_acc", "Domino Mask"): 220,
    ("face_acc", "Shade Visor"): 260, ("face_acc", "Lowered Goggles"): 180, ("face_acc", "Glowing Goggles"): 600,
    ("hip", "Hip Flask"): 0, ("headgear", "Tall Hat"): 0,
}

PATTERNS = [   # num matches compose::pattern_on
    ("stripes", 1, "Stripes"), ("checks", 2, "Checks"), ("pinstripes", 3, "Pinstripes"), ("dots", 4, "Dots"),
    ("diamonds", 5, "Diamonds"), ("hem", 6, "Hem Band"),
]
PLATES = [   # nameplate / title styles: id, num, name, rgb, outline glow. Append only; outfit codes hold num <= 15
    ("plain", 0, "Plain", (245, 214, 120), False), ("gilded", 1, "Gilded", (255, 214, 90), True),
    ("ember", 2, "Ember", (255, 130, 60), True), ("warden", 3, "Warden", (200, 210, 230), False),
    ("wayfinder", 4, "Wayfinder", (110, 220, 200), False), ("moss", 5, "Moss", (150, 220, 110), False),
    ("sealbound", 6, "Sealbound", (120, 232, 214), True),
    ("fletched", 7, "Fletched", (255, 140, 165), True), ("arbalester", 8, "Arbalester", (186, 156, 255), True),
    ("rippled", 9, "Rippled", (112, 178, 255), True),
    ("glintworked", 10, "Glintworked", (206, 250, 226), True),
    ("mothlit", 11, "Mothlit", (206, 255, 190), True), ("threadbound", 12, "Threadbound", (255, 112, 210), True),
    ("smouldering", 13, "Smouldering", (255, 104, 84), True),
    ("shuttered", 14, "Shuttered", (240, 200, 164), True),
]
STANCES = [("steady", 0, "Steady", "idle"), ("relaxed", 1, "Hand on Hip", "idle_b"),
           ("proud", 2, "Arms Folded", "idle_c"), ("off_duty", 3, "Off Duty", "lean")]
# Append only: the number (index + 1) is saved and sent, and outfit codes hold at most 31.
BADGES = ["lantern", "blade", "hammer", "staff", "boot", "shield", "heart", "anvil", "key", "coin", "compass",
          "star", "crown", "flame", "moth", "camera", "leaf", "gale", "fathom", "seal", "beacon",
          "bow", "arbalest", "sling", "tally", "wisplamp", "spindle", "censer", "strung", "duet"]
BADGE_NAMES = {"lantern": "Lantern", "blade": "Crossed Blades", "hammer": "Hammer", "staff": "Staff",
               "boot": "Winged Boot", "shield": "Bark Shield", "heart": "Heart", "anvil": "Anvil", "key": "Key",
               "coin": "Coin", "compass": "Compass", "star": "Star", "crown": "Crown", "flame": "Flame",
               "moth": "Moth", "camera": "Snapshot", "leaf": "Leaf", "gale": "Gale Plume",
               "fathom": "Fathom Line", "seal": "Trial Seal", "beacon": "Falselight Beam",
               "bow": "Drawn Bow", "arbalest": "Arbalest", "sling": "Loaded Sling",
               "tally": "Tally Lamp", "wisplamp": "Loosed Wisp", "spindle": "Wound Spindle", "censer": "Lit Censer",
               "strung": "Strung Lanterns", "duet": "Two Notes"}

COMPANION_HINTS = {   # where to find them, for the Companions tab (the rest: `hint`)
    "wickling": "Something is at Odile's candles in Lanternrest. Ask her",
    "glow_moth": "Mott keeps sparks in bottles. Help him",
    "ferry_crab": "Marl on Lantern Quay needs a new bell-rope",
    "crumb_mouse": "Bake it a crust at a kitchen (Hearthcraft 6)",
    "rivet_beetle": "Forge its body at an anvil (Anvilwork 20)",
    "lily_hopper": "Fishing in the Mossy Ruins, now and then",
    "vigil_owl": "See a world event through to its goal",
    "geode_urchin": "Stonehorns and Driplurks of the Crystal Caverns shelter it",
    "thistle_wren": "Nests where the Galewell's Galeshrikes hunt",
    "kiteling": "Farthing's kite needs a weight. Find Farthing first, then ask what they are folding",
    "tuffet": "Whisk is sorting buttons on the Landing and is a few short",
    "ink_bat": "It likes to be in pictures with friends",
    "ravel": "Old Fathom has something small and tangled in its beard. See it off, and again another day",
}


def _ref(kind, name):
    """(category key, id) for a reward reference."""
    if kind == "pattern":
        return "pattern", name
    if kind == "companion":
        return "companion", name
    if kind == "badge":
        return "badge", name
    if kind == "stance":
        return "stance", name
    if kind == "plate":
        return "plate", name
    if kind == "weapon" and isinstance(name, int):
        return "item", f"weapon_{name:02d}"
    return "item", by_name(kind, name)


def sources():
    """id-keyed {('item'|'pattern'|...), id) -> source} for everything that is earned."""
    out = {}

    def put(ref, s):
        out.setdefault(_ref(*ref), s)

    for sk_id, levels in SKILL_REWARDS.items():
        for lvl, ref in levels.items():
            put(ref, src("skill", skill=sk_id, level=lvl))
    for boss, refs in BOSS_REWARDS.items():
        for ref in refs:
            put(ref, src("boss", boss=boss))
    for q, refs in QUEST_REWARDS.items():
        for ref in refs:
            put(ref, src("quest", quest=q))
    for n, refs in BOUNTY_REWARDS.items():
        for ref in refs:
            put(ref, src("bounty", count=n))
    for (metric, n), refs in COMPENDIUM_REWARDS.items():
        for ref in refs:
            put(ref, src("compendium", metric=metric, count=n))
    for rid, skill, lvl, _ins, ref in CRAFT_REWARDS:
        put(ref, src("craft", recipe=rid, skill=skill, level=lvl))
    for biome, refs in DROP_SETS.items():
        for ref in refs:
            put(ref, src("drop", biome=biome, per_mille=6))
    for cid, (biome, foes, pm) in COMPANION_DROPS.items():
        put(("companion", cid), src("drop", biome=biome, foes=foes, per_mille=pm))
    for cid, (biome, pm) in COMPANION_CATCH.items():
        put(("companion", cid), src("catch", biome=biome, per_mille=pm))
    for cid, n in COMPANION_EVENT.items():
        put(("companion", cid), src("event", count=n))
    for depth, refs in SOUNDING_REWARDS.items():
        for ref in refs:
            put(ref, src("sounding", level=depth))
    for sid, refs in SECRETS.items():
        for ref in refs:
            put(ref, src("secret", secret=sid))
    for ref, price in TRIAL_SHOP.items():
        put(ref, src("trial", price=price))
    for ref, price in CHALLENGE_SHOP.items():
        put(ref, src("challenge", price=price))
    for ref, step in DEED_REWARDS.items():
        put(ref, src("deed", deed=step))
    for ref, gift in GIANT_REWARDS.items():
        put(ref, src("giant", gift=gift))
    for ref, gift in CHART_REWARDS.items():
        put(ref, src("chart", gift=gift))
    for k, ref in enumerate(NAMED_GEAR):
        put(ref, src("named", item=NAMED_FIRST + k))
    for (layer, name), price in SHOP.items():
        if price:
            put((layer, name), src("shop", price=price))
    return out


def hint(s):
    k = s["kind"]
    if k == "free":
        return "Free"
    if k == "gear":
        return "Own the matching gear, or buy the look from the merchant"
    if k == "skill":
        return f"Reach {s['skill'].capitalize()} {s['level']}"
    if k == "boss":
        return {"colossus": "First victory over the Lantern Colossus",
                "kilnwraith": "First victory over the Kilnwraith",
                "soughmother": "First victory over the Soughmother",
                "falselight": "First victory over the Falselight",
                "counterpoise": "First victory over the Counterpoise",
                "caretaker": "First victory over the Caretaker"}[s["boss"]]
    if k == "quest":
        return "Quest reward"
    if k == "bounty":
        return f"Complete {s['count']} bounties"
    if k == "compendium":
        what = {"looks": "looks unlocked", "zones": "zones found", "kinds": "enemy kinds defeated"}[s["metric"]]
        return f"Compendium: {s['count']} {what}"
    if k == "craft":
        return f"Craft it ({s['skill'].capitalize()} {s['level']})"
    if k == "drop":
        return {"ruins": "Rare find in the Mossy Ruins", "crystal": "Rare find in the Crystal Caverns",
                "foundry": "Rare find in the Cinderworks", "gale": "Rare find in the Galewell",
                "tide": "Rare find in the Slackwater",
                "dusk": "Rare find in the Plumbless",
                "eaves": "Rare find in the Eaves"}[s["biome"]]
    if k == "sounding":
        return f"The Sounding: clear fathom {s['level']}"
    if k == "trial":
        return f"Lantern Trials: the trial shop at the Trial Gate, {s['price']} seals"
    if k == "challenge":
        return f"Challenges: the glint shelf, {s['price']} glints"
    if k == "deed":
        name = deed_names()[s["deed"].split("/")[0]]
        return f"Deeds: {name}" if name else "Deeds: a shuttered one"
    if k == "giant":
        return "Old Fathom: it gives something back on the first win of a day"
    if k == "chart":
        return "Treasure charts: now and then in a cache"
    if k == "named" and s["item"] >= GIANT_NAMED:
        return "Named gear: Old Fathom gives it back"
    if k == "named" and s["item"] >= DUSK_NAMED:
        return "Named gear: bosses in a darkened world"
    if k == "named":
        return "Named gear: find the piece itself"
    if k == "secret":
        return "A secret"
    if k == "catch":
        return "A rare catch"
    if k == "event":
        return f"World events: {s['count']} seen through to the goal"
    if k == "shop":
        return f"Pell's cosmetics, {s['price']} coins (stock rotates daily; buy in the dressing room)"
    return ""


# ---------------------------------------------------------------------------
# Catalogue
# ---------------------------------------------------------------------------

# Pieces per layer when act 5 began: later ones take their thumbnail cells after all of these, so
# existing cells of thumbs.png keep their place.
THUMB_BASE = {"cape": 26, "body": 10, "bottom": 30, "top": 44, "hip": 14, "face": 21, "mouth": 20, "brows": 10,
              "face_acc": 17, "hair": 34, "headgear": 44, "weapon": 32}


def catalogue():
    srcs = sources()
    set_of = {}
    set_dyes = {}
    for sid, _name, _theme, pieces, dyes in SETS:
        for layer, name in pieces:
            set_of.setdefault(by_name(layer, name), sid)
            set_dyes.setdefault(by_name(layer, name), dyes)
    set_dyes.update({by_name(l, n): d for (l, n), d in ITEM_DYES.items()})
    free_ids = {by_name(l, n) for l, ns in FREE.items() for n in ns if any(e[0] == n for e in P.VARIANTS[l])}
    items = []
    thumb, late = 0, sum(THUMB_BASE.values())
    giant = sum(len(rows) for rows in P.doll_giant.ROWS.values())
    mine = P.doll_halfpace.ROWS                          # Halfpace's, behind everybody's
    eaves = {layer: len(P.VARIANTS[layer]) - len(rows) - len(mine.get(layer, ()))
             for layer, rows in P.doll_eaves.ROWS.items()}      # numbers above these: act 7
    charts = sum(len(P.VARIANTS[layer]) for layer in P.LAYERS if layer != "hair_back") - sum(len(rows) for rows in mine.values())
    act7 = charts - sum(len(rows) for rows in P.doll_eaves.ROWS.values())
    last = act7 - giant - (GIANT_NAMED - NAMED_FIRST)
    last -= sum(ref[0] in P.LAYERS for ref in DEED_REWARDS)
    fresh = last + GIANT_NAMED - NAMED_FIRST
    newest = fresh + sum(ref[0] in P.LAYERS for ref in DEED_REWARDS)
    for layer in P.LAYERS:
        if layer == "hair_back":
            continue
        for i, entry in enumerate(P.VARIANTS[layer]):
            num = i + 1
            iid = f"{layer}_{num:02d}"
            if layer in GEAR and num <= LEGACY[layer] or layer == "weapon" and (num in RANGED_GEAR or num in MAGIC_GEAR):
                s = src("gear")
            elif ("item", iid) in srcs:
                s = srcs[("item", iid)]
            elif layer in ("hair", "face", "mouth", "brows", "body") or iid in free_ids:
                s = src("free")
            else:
                s = src("shop", price=200)
            it = {"id": iid, "slot": SLOT[layer], "variant": num, "name": entry[0],
                  "category": CATEGORY[layer], "source": s, "hint": hint(s), "thumb": thumb if i < THUMB_BASE[layer] else late}
            if s["kind"] == "chart":                        # Halfpace's last of all
                it["thumb"] = charts
                charts += 1
            elif num > eaves.get(layer, num):               # the Eaves' after every older cell
                it["thumb"] = act7
                act7 += 1
            elif s["kind"] == "giant" or s.get("item", 0) >= GIANT_NAMED:     # Old Fathom's last of all
                it["thumb"] = newest
                newest += 1
            elif s["kind"] == "named":                      # after everything else, so no older cell moves
                it["thumb"] = last + s["item"] - NAMED_FIRST
            elif s["kind"] == "deed":                       # and these after those
                it["thumb"] = fresh
                fresh += 1
            elif i < THUMB_BASE[layer]:
                thumb += 1
            else:
                late += 1
            if iid in set_of:
                it["set"] = set_of[iid]
            if iid in set_dyes and layer != "weapon":
                it["dyes"] = set_dyes[iid]
            if layer == "weapon":
                it["weapon_class"] = P.weapon_class(num)
            items.append(it)
    sets = [{"id": sid, "name": name, "theme": theme,
             "pieces": [by_name(l, n) for l, n in pieces]} for sid, name, theme, pieces, _ in SETS]

    def extra(kind, key):
        return srcs.get((kind, key), src("free"))

    pats = []
    for pid, num, name in PATTERNS:
        s = extra("pattern", pid)
        pats.append({"id": pid, "num": num, "name": name, "source": s, "hint": hint(s)})
    comps = []
    for row in companions_data.COMPANIONS:
        s = extra("companion", row[0])
        comps.append({**companions_data.entry(row), "source": s,
                      "hint": COMPANION_HINTS.get(row[0]) or hint(s)})
    badges = []
    for k, bid in enumerate(BADGES):
        s = extra("badge", bid)
        badges.append({"id": bid, "num": k + 1, "name": BADGE_NAMES[bid], "atlas": k, "source": s,
                       "hint": hint(s)})
    plates = []
    for pid, num, name, rgb, glow in PLATES:
        s = extra("plate", pid)
        plates.append({"id": pid, "num": num, "name": name, "rgb": list(rgb), "glow": glow, "source": s,
                       "hint": hint(s)})
    stances = []
    for sid, num, name, row in STANCES:
        s = extra("stance", sid)
        stances.append({"id": sid, "num": num, "name": name, "row": row, "source": s, "hint": hint(s)})
    recipes = [{"id": rid, "skill": skill, "level": lvl, "in": ins, "unlock": "/".join(_ref(*ref))}
               for rid, skill, lvl, ins, ref in CRAFT_REWARDS]
    return {
        "_doc": ("Generated by tools/artgen/cos_catalog.py - edit the tables there and regenerate. "
                 "Every paper-doll part (item id <layer>_NN), dye pattern, companion, nameplate badge, "
                 "title style and idle stance, with how it is earned (source.kind: free, gear, shop, skill, "
                 "boss, quest, bounty, compendium, craft, drop, catch, event, secret, sounding, trial, challenge, named, deed, giant, chart). See "
                 "docs/COSMETICS.md."),
        "version": 1,
        "thumb_cell": 32,
        "thumb_columns": 16,
        "items": items, "sets": sets, "patterns": pats, "companions": comps,
        "accessories": companions_data.accessories(), "badges": badges,
        "plates": plates, "stances": stances, "recipes": recipes,
    }


# ---------------------------------------------------------------------------
# Thumbnails
# ---------------------------------------------------------------------------

THUMB = 32
THUMB_ORIGIN = {"hair": (8, 2), "face": (12, 6), "mouth": (12, 6), "brows": (12, 6), "face_acc": (10, 4),
                "headgear": (8, 0), "body": (8, 6), "top": (8, 12), "bottom": (8, 16), "cape": (0, 6),
                "hip": (8, 14), "weapon": (14, 10)}


def _tint(img, mask, cols):
    import cos_preview as C
    return C.tint_layer(img, mask, *cols)[0]


def thumbnails(out_root, cat, dyes):
    import cos_preview as C
    C.ROOT = out_root
    C._cache.clear()
    cols = 16
    items = cat["items"]
    rows = (len(items) + cols - 1) // cols
    atlas = np.zeros((rows * THUMB, cols * THUMB, 4), dtype=np.uint8)
    default = [dyes["cornflower"], dyes["straw"], dyes["brick"]]
    for it in items:
        layer = it["id"].rsplit("_", 1)[0]
        num = it["variant"]
        d = [dyes.get(x, default[k]) if x else default[k] for k, x in enumerate(it.get("dyes", [None] * 3))]
        if layer == "hair":
            d = [dyes["tanbark"], dyes["straw"], dyes["straw"]]
        if layer == "brows":
            d = [dyes["loam"]] * 3
        # A light stone mannequin: the old dark one (95, 88, 110) merged with dark pieces and the
        # dark grid cells at 640x360.
        look = {"body": (1, (178, 170, 190))}
        if layer not in ("body",):
            look[layer] = (num, d[0], d[1], d[2], 0)
        else:
            look["body"] = (num, (224, 172, 130), (230, 225, 210))
        if layer in ("face", "mouth", "brows"):
            look["body"] = (1, (224, 172, 130))
            look[layer] = (num, (255, 255, 255), (60, 150, 190) if layer == "face" else (110, 70, 40), d[2], 0)
            if layer == "brows":
                look[layer] = (num, dyes["loam"])
        if layer == "mouth" and num >= 14:
            look[layer] = (num, (255, 255, 255), dyes["tanbark"], d[2], 0)
        if layer == "weapon":
            look[layer] = (num, (255, 255, 255))
        frame = C.over(*C.compose(look, (1, 1) if layer == "cape" else (0, 0)))
        if layer in ("face", "mouth", "brows"):
            small = frame[14:30, 17:33]
            crop = np.repeat(np.repeat(small, 2, axis=0), 2, axis=1)
        else:
            ox, oy = (14, 15) if it.get("weapon_class") in ("sling", "censer") else THUMB_ORIGIN[layer]     # it hangs low
            crop = frame[oy:oy + THUMB, ox:ox + THUMB]
        if crop.shape[:2] != (THUMB, THUMB):
            pad = np.zeros((THUMB, THUMB, 4), dtype=np.uint8)
            pad[:crop.shape[0], :crop.shape[1]] = crop
            crop = pad
        k = it["thumb"]
        r, c = divmod(k, cols)
        atlas[r * THUMB:(r + 1) * THUMB, c * THUMB:(c + 1) * THUMB] = crop
    d = os.path.join(out_root, "ui", "cosmetics")
    os.makedirs(d, exist_ok=True)
    Image.fromarray(atlas, "RGBA").save(os.path.join(d, "thumbs.png"))


def build(out_root):
    import companions_art
    cat = catalogue()
    with open(os.path.join(out_root, "..", "data", "cosmetics.json"), "w") as f:
        json.dump(cat, f, indent=1)
        f.write("\n")
    thumbnails(out_root, cat, dye_table())
    companions_art.build(out_root)
    return cat
