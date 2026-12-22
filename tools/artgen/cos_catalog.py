"""The cosmetics catalogue (`godot/data/cosmetics.json`) plus its art that is not a paper-doll
layer: wardrobe thumbnails (`ui/cosmetics/thumbs.png`), companion sheets (`companions/`),
nameplate badges (`ui/cosmetics/badges.png`).

Every paper-doll variant is one catalogue item (`<layer>_NN`, the same id as in
`characters/parts.json`) with a display name, a wardrobe category, its set, default dyes and how
it is earned (`source`). The game embeds the same JSON as its fallback
(`crates/client/src/logic/cosmetics.rs`); `verify.py` and the Rust tests check both.
"""
from __future__ import annotations

import json
import math
import os
import re

import numpy as np
from PIL import Image

import parts as P
import raster as R
import rig
from palette import hx

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.abspath(os.path.join(HERE, "..", ".."))
DATA = os.path.join(REPO, "godot", "data", "cosmetics.json")

SLOT = {"cape": "Cape", "body": "Body", "bottom": "Bottom", "top": "Top", "face": "Face",
        "hair": "Hair", "headgear": "Headgear", "weapon": "Weapon", "brows": "Brows",
        "mouth": "Mouth", "face_acc": "FaceAcc", "hip": "Hip"}
CATEGORY = {"hair": "hair", "face": "face", "mouth": "face", "brows": "face", "body": "body",
            "headgear": "head", "top": "top", "bottom": "bottom", "cape": "back",
            "hip": "accessory", "face_acc": "accessory", "weapon": "weapon"}
LEGACY = {"cape": 5, "body": 1, "bottom": 8, "top": 10, "face": 8, "hair": 10, "headgear": 10,
          "weapon": 8, "brows": 0, "mouth": 8, "face_acc": 0, "hip": 0}
GEAR = ("headgear", "top", "bottom", "cape", "weapon")
WEAPON_CLASSES = ["short_blade", "long_blade", "hammer", "spear", "dagger", "axe", "staff", "scythe"]
WEAPON_SKILLS = ["thornblade", "longedge", "stonebreak", "reedlance", "fangwork", "hewing", "rootstaff",
                 "reaping"]


def dye_table():
    """Dye id -> rgb, read from the game's catalogue so thumbnails use the real colours."""
    src = open(os.path.join(REPO, "crates", "client", "src", "logic", "cosmetics.rs")).read()
    out = {}
    for m in re.finditer(r'mk_dye\("([a-z_]+)", "[^"]*", (\d+), (\d+), (\d+)', src):
        out[m.group(1)] = (int(m.group(2)), int(m.group(3)), int(m.group(4)))
    # the Slackwater's dyes, in case the art is built before the game's list has them
    out.setdefault("drowned_light", (230, 255, 128))
    out.setdefault("coral_rust", (208, 110, 88))
    return out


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
    ("foundry_hand", "Foundry Hand", "faction:foundry",
     [("headgear", "Foundry Soot Cap"), ("top", "Foundry Overalls"), ("face_acc", "Neck Scarf")],
     ["cornflower", "rust", "charcoal"]),
]

# Pieces that wear their own dyes rather than their set's.
ITEM_DYES = {
    ("cape", "Tide-Net Cape"): ["seafoam", "straw", "drowned_light"],
    ("hip", "Pearl String"): ["chalk", "drowned_light", "lantern_gold"],
}

# ---------------------------------------------------------------------------
# Sources
# ---------------------------------------------------------------------------


def src(kind, **kw):
    d = {"kind": kind}
    d.update(kw)
    return d


SKILL_REWARDS = {
    # skill: {level: (layer, name) | ("pattern"|"companion"|"badge"|"stance", id)}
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

BOSS_REWARDS = {
    "colossus": [("headgear", "Lantern-Cage Helm"), ("top", "Colossus Plate"), ("cape", "Lantern on a Pole"),
                 ("badge", "lantern"), ("pattern", "diamonds")],
    "kilnwraith": [("headgear", "Wraith Hood"), ("top", "Ashen Wraith Robe"), ("face_acc", "Kiln Mask"),
                   ("cape", "Ember-Hem Cloak"), ("badge", "flame"), ("companion", "ember_newt")],
    "soughmother": [("headgear", "Sough Cowl"), ("top", "Gill-Light Mantle"), ("bottom", "Undertow Tatters"),
                    ("cape", "Ray-Wing Cloak"), ("badge", "gale"), ("companion", "breath_wisp")],
    "falselight": [("headgear", "Beacon Crown"), ("top", "Lampkeeper's Shell Coat"), ("cape", "Lighthouse Pack"),
                   ("badge", "beacon"), ("companion", "drowned_wisp")],
}
SOUNDING_REWARDS = {   # deepest fathom of the Sounding ever cleared (character)
    5: [("cape", "Fathom Cloak")], 10: [("headgear", "Line-Walker's Lamp Hood")],
    15: [("companion", "fathom_ray")], 20: [("top", "Deep-Sounded Coat"), ("badge", "fathom")],
}
TRIAL_SHOP = {   # the Lantern Trials' shop (docs/TRIALS.md): price in trial seals
    ("badge", "seal"): 20, ("plate", "sealbound"): 25, ("headgear", "Seal-Bearer's Circlet"): 30,
    ("cape", "Twinlock Mantle"): 40, ("top", "Gloamwalker Coat"): 45,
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
    # the Slackwater (act 5)
    "lantern_quay": [("headgear", "Ferrykeeper's Souwester")],
    "dregs_salvage": [("cape", "Tide-Net Cape")],
    "bell_ringer": [("companion", "ferry_crab")],
    "the_last_crossing": [("top", "Ferrykeeper's Coat")],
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
}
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
PLATES = [   # nameplate / title styles: id, num, name, rgb, outline glow
    ("plain", 0, "Plain", (245, 214, 120), False), ("gilded", 1, "Gilded", (255, 214, 90), True),
    ("ember", 2, "Ember", (255, 130, 60), True), ("warden", 3, "Warden", (200, 210, 230), False),
    ("wayfinder", 4, "Wayfinder", (110, 220, 200), False), ("moss", 5, "Moss", (150, 220, 110), False),
    ("sealbound", 6, "Sealbound", (120, 232, 214), True),
]
STANCES = [("steady", 0, "Steady", "idle"), ("relaxed", 1, "Hand on Hip", "idle_b"),
           ("proud", 2, "Arms Folded", "idle_c")]
BADGES = ["lantern", "blade", "hammer", "staff", "boot", "shield", "heart", "anvil", "key", "coin", "compass",
          "star", "crown", "flame", "moth", "camera", "leaf", "gale", "fathom", "seal", "beacon"]
BADGE_NAMES = {"lantern": "Lantern", "blade": "Crossed Blades", "hammer": "Hammer", "staff": "Staff",
               "boot": "Winged Boot", "shield": "Bark Shield", "heart": "Heart", "anvil": "Anvil", "key": "Key",
               "coin": "Coin", "compass": "Compass", "star": "Star", "crown": "Crown", "flame": "Flame",
               "moth": "Moth", "camera": "Snapshot", "leaf": "Leaf", "gale": "Gale Plume",
               "fathom": "Fathom Line", "seal": "Trial Seal", "beacon": "Falselight Beam"}

COMPANIONS = [   # id, num, name, light rgb or None
    ("glow_moth", 1, "Glow-moth", (255, 220, 140)), ("potlid_crab", 2, "Pot-lid Crab", None),
    ("spark", 3, "Spark", (255, 170, 80)), ("moss_sprite", 4, "Moss Sprite", (150, 240, 160)),
    ("lantern_jelly", 5, "Lantern Jelly", (140, 220, 255)), ("pebble_snail", 6, "Pebble Snail", None),
    ("ember_newt", 7, "Ember Newt", (255, 120, 60)), ("ink_bat", 8, "Ink Bat", None),
    ("breath_wisp", 9, "Breath Wisp", (150, 240, 225)), ("fathom_ray", 10, "Fathom Ray", (150, 200, 255)),
    ("drowned_wisp", 11, "Drowned Light", (230, 255, 128)), ("ferry_crab", 12, "Ferry Crab", (200, 240, 130)),
]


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
    for depth, refs in SOUNDING_REWARDS.items():
        for ref in refs:
            put(ref, src("sounding", level=depth))
    for sid, refs in SECRETS.items():
        for ref in refs:
            put(ref, src("secret", secret=sid))
    for ref, price in TRIAL_SHOP.items():
        put(ref, src("trial", price=price))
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
                "falselight": "First victory over the Falselight"}[s["boss"]]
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
                "tide": "Rare find in the Slackwater"}[s["biome"]]
    if k == "sounding":
        return f"The Sounding: clear fathom {s['level']}"
    if k == "trial":
        return f"Lantern Trials: the trial shop at the Trial Gate, {s['price']} seals"
    if k == "secret":
        return "A secret"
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
    for layer in P.LAYERS:
        if layer == "hair_back":
            continue
        for i, entry in enumerate(P.VARIANTS[layer]):
            num = i + 1
            iid = f"{layer}_{num:02d}"
            if layer in GEAR and num <= LEGACY[layer]:
                s = src("gear")
            elif ("item", iid) in srcs:
                s = srcs[("item", iid)]
            elif layer in ("hair", "face", "mouth", "brows", "body") or iid in free_ids:
                s = src("free")
            else:
                s = src("shop", price=200)
            it = {"id": iid, "slot": SLOT[layer], "variant": num, "name": entry[0],
                  "category": CATEGORY[layer], "source": s, "hint": hint(s), "thumb": thumb if i < THUMB_BASE[layer] else late}
            if i < THUMB_BASE[layer]:
                thumb += 1
            else:
                late += 1
            if iid in set_of:
                it["set"] = set_of[iid]
            if iid in set_dyes:
                it["dyes"] = set_dyes[iid]
            if layer == "weapon":
                it["weapon_class"] = WEAPON_CLASSES[(num - 1) % 8]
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
    for cid, num, name, light in COMPANIONS:
        s = extra("companion", cid)
        comps.append({"id": cid, "num": num, "name": name, "sheet": f"res://assets/companions/{cid}.png",
                      "glow": f"res://assets/companions/{cid}_glow.png", "light": list(light) if light else None,
                      "source": s, "hint": hint(s)})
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
                 "boss, quest, bounty, compendium, craft, drop, secret, sounding, trial). See "
                 "docs/COSMETICS.md."),
        "version": 1,
        "thumb_cell": 32,
        "thumb_columns": 16,
        "items": items, "sets": sets, "patterns": pats, "companions": comps, "badges": badges,
        "plates": plates, "stances": stances, "recipes": recipes,
    }


# ---------------------------------------------------------------------------
# Thumbnails
# ---------------------------------------------------------------------------

THUMB = 32
THUMB_ORIGIN = {"hair": (8, 2), "face": (12, 6), "mouth": (12, 6), "brows": (12, 6), "face_acc": (10, 4),
                "headgear": (8, 0), "body": (8, 6), "top": (8, 12), "bottom": (8, 16), "cape": (0, 8),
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
        sheet, glow = C.compose(look)
        r0, c0 = (1, 1) if layer == "cape" else (0, 0)
        frame = C.over(C.cell(sheet, r0, c0), C.cell(glow, r0, c0))
        if layer in ("face", "mouth", "brows"):
            small = frame[9:25, 18:34]
            crop = np.repeat(np.repeat(small, 2, axis=0), 2, axis=1)
        else:
            ox, oy = THUMB_ORIGIN[layer]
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


# ---------------------------------------------------------------------------
# Badges (10x10)
# ---------------------------------------------------------------------------

BADGE = 10


def _badge(name):
    a = np.zeros((BADGE, BADGE, 4), dtype=np.uint8)
    W_ = H_ = BADGE
    ink = hx("1a1426")
    gold, cream, red, teal, green, steel = hx("f5c45a"), hx("fbeaa6"), hx("d2533e"), hx("3fb3b8"), hx("8cc25a"), hx("b9c2cf")

    def put(m, c):
        a[m] = c

    def outline(m):
        ring = R.dilate(m, diag=True) & ~m
        put(ring, ink)

    if name == "lantern":
        m = R.rect(W_, H_, 3, 3, 7, 8)
        outline(m); put(m, gold); put(R.rect(W_, H_, 4, 4, 6, 7), cream); put(R.rect(W_, H_, 4, 1, 6, 2), ink)
    elif name in ("blade", "staff", "hammer"):
        m = R.line(W_, H_, (1.5, 8.5), (8.5, 1.5))
        if name == "blade":
            m |= R.line(W_, H_, (1.5, 1.5), (8.5, 8.5))
        outline(m); put(m, steel)
        if name == "hammer":
            h = R.rect(W_, H_, 5, 1, 9, 4)
            outline(h); put(h, steel)
        if name == "staff":
            put(R.ellipse(W_, H_, 7.5, 2.5, 1.6, 1.6), teal)
    elif name == "boot":
        m = R.rect(W_, H_, 3, 2, 6, 8) | R.rect(W_, H_, 3, 6, 9, 8)
        outline(m); put(m, red); put(R.line(W_, H_, (1.5, 3.5), (2.5, 5.5)), cream)
    elif name == "shield":
        m = R.polygon(W_, H_, [(2, 1.5), (8, 1.5), (8, 5), (5, 9), (2, 5)])
        outline(m); put(m, hx("7a4c36")); put(R.line(W_, H_, (5, 2), (5, 8)), green)
    elif name == "heart":
        m = R.ellipse(W_, H_, 3.5, 3.8, 2, 2) | R.ellipse(W_, H_, 6.5, 3.8, 2, 2) | R.polygon(W_, H_, [(1.6, 4.4), (8.4, 4.4), (5, 8.8)])
        outline(m); put(m, red); put(R.rect(W_, H_, 3, 3, 4, 4), cream)
    elif name == "anvil":
        m = R.rect(W_, H_, 1, 3, 9, 5) | R.rect(W_, H_, 3, 5, 7, 7) | R.rect(W_, H_, 2, 7, 8, 9)
        outline(m); put(m, steel)
    elif name == "key":
        m = R.ellipse(W_, H_, 3, 3.5, 2, 2) | R.rect(W_, H_, 4, 3, 9, 5) | R.rect(W_, H_, 7, 5, 9, 7)
        outline(m); put(m, gold); put(R.rect(W_, H_, 2, 3, 4, 4), ink)
    elif name == "coin":
        m = R.ellipse(W_, H_, 5, 5, 3.6, 3.6)
        outline(m); put(m, gold); put(R.rect(W_, H_, 4, 3, 6, 7), cream)
    elif name == "compass":
        m = R.ellipse(W_, H_, 5, 5, 3.6, 3.6)
        outline(m); put(m, cream); put(R.polygon(W_, H_, [(5, 1.8), (6, 5), (5, 8.2), (4, 5)]), red)
    elif name == "star":
        m = R.polygon(W_, H_, [(5, 0.8), (6.2, 3.8), (9.2, 4), (6.8, 6), (7.6, 9), (5, 7.4), (2.4, 9), (3.2, 6),
                                (0.8, 4), (3.8, 3.8)])
        outline(m); put(m, gold)
    elif name == "crown":
        m = R.polygon(W_, H_, [(1, 8), (1, 3), (3, 5), (5, 2), (7, 5), (9, 3), (9, 8)])
        outline(m); put(m, gold); put(R.rect(W_, H_, 4, 6, 6, 7), red)
    elif name == "flame":
        m = R.polygon(W_, H_, [(5, 0.8), (8, 5), (7, 8.8), (3, 8.8), (2, 5), (4, 4)])
        outline(m); put(m, hx("ef8d3c")); put(R.ellipse(W_, H_, 5, 6.6, 1.2, 1.6), cream)
    elif name == "moth":
        m = R.ellipse(W_, H_, 3, 4, 2.2, 2.6) | R.ellipse(W_, H_, 7, 4, 2.2, 2.6) | R.rect(W_, H_, 4, 3, 6, 9)
        outline(m); put(m, hx("9a86a8")); put(R.rect(W_, H_, 4, 3, 6, 9), ink); put(R.rect(W_, H_, 2, 3, 3, 4), cream)
        put(R.rect(W_, H_, 7, 3, 8, 4), cream)
    elif name == "camera":
        m = R.rect(W_, H_, 1, 3, 9, 8) | R.rect(W_, H_, 3, 2, 5, 3)
        outline(m); put(m, steel); put(R.ellipse(W_, H_, 5, 5.5, 1.6, 1.6), teal)
    elif name == "gale":
        m = R.polygon(W_, H_, [(2, 8.5), (3, 4), (6, 1.2), (8.6, 2), (6.5, 5.5), (4, 8.8)])
        outline(m); put(m, hx("a8c4d0")); put(R.line(W_, H_, (2.5, 8.5), (7.5, 2.2)), hx("f2f4ee"))
        put(R.rect(W_, H_, 6, 6, 7, 7), teal)
    elif name == "fathom":
        m = R.rect(W_, H_, 4, 0, 5, 5) | R.rect(W_, H_, 3, 5, 6, 8)
        outline(m); put(R.rect(W_, H_, 4, 0, 5, 5), hx("e8a0ae")); put(R.rect(W_, H_, 3, 5, 6, 8), hx("cfd0d0"))
        put(R.rect(W_, H_, 4, 6, 5, 7), hx("8ff0e0"))
    elif name == "seal":
        m = R.ellipse(W_, H_, 5, 5, 3.6, 3.6)
        outline(m); put(m, hx("8a5a2a")); put(R.ellipse(W_, H_, 5, 5, 2.6, 2.6), gold)
        put(R.ellipse(W_, H_, 5, 5, 1.2, 1.2), teal); put(R.rect(W_, H_, 5, 2, 5, 3), cream)
    elif name == "beacon":   # a lighthouse throwing its beam both ways
        t = R.rect(W_, H_, 4, 0, 5, 3) | R.rect(W_, H_, 3, 4, 6, 8)
        outline(t); put(t, hx("efe2c4")); put(R.rect(W_, H_, 3, 6, 6, 6), hx("a84c4a"))
        put(R.rect(W_, H_, 4, 0, 5, 0), hx("a84c4a")); put(R.rect(W_, H_, 4, 1, 5, 3), hx("e6ff80"))
        put(R.rect(W_, H_, 1, 2, 2, 2) | R.rect(W_, H_, 7, 2, 8, 2), hx("e6ff80"))
        put(R.rect(W_, H_, 0, 1, 0, 3) | R.rect(W_, H_, 9, 1, 9, 3), hx("b8e04a"))
    elif name == "leaf":
        m = R.ellipse(W_, H_, 5, 5, 2.4, 4.2, 0.7)
        outline(m); put(m, green); put(R.line(W_, H_, (2.5, 7.5), (7.5, 2.5)), hx("2f5a3f"))
    return a


def badges(out_root):
    atlas = np.zeros((BADGE, BADGE * len(BADGES), 4), dtype=np.uint8)
    for k, b in enumerate(BADGES):
        atlas[:, k * BADGE:(k + 1) * BADGE] = _badge(b)
    d = os.path.join(out_root, "ui", "cosmetics")
    os.makedirs(d, exist_ok=True)
    Image.fromarray(atlas, "RGBA").save(os.path.join(d, "badges.png"))


# ---------------------------------------------------------------------------
# The dressing mirror prop (hub): 32x48, anchor (16, 46), 4-frame shimmer
# ---------------------------------------------------------------------------

def mirror_sheet():
    from palette import INK, WOOD_D, WOOD, WOOD_L, GOLD, GOLD_L, CREAM, TEAL_D, TEAL, CYAN, AQUA, WHITE, MIST
    W_, H_ = 32, 48
    out = np.zeros((H_, W_ * 4, 4), dtype=np.uint8)
    for f in range(4):
        a = np.zeros((H_, W_, 4), dtype=np.uint8)

        def put(m, c):
            a[m] = c
        frame = R.ellipse(W_, H_, 16, 19, 10.5, 15.5)
        glass = R.ellipse(W_, H_, 16, 19, 8.0, 13.0)
        legs = R.line(W_, H_, (9, 33), (6, 46)) | R.line(W_, H_, (23, 33), (26, 46)) | R.line(W_, H_, (16, 34), (16, 46))
        legs = R.dilate(legs)
        put(R.dilate(legs) & ~legs, INK)
        put(legs, WOOD)
        put(R.dilate(frame, diag=True) & ~frame, INK)
        put(frame, WOOD)
        put(frame & ~R.shift(frame, 0, 1), WOOD_L)
        put(frame & ~R.shift(frame, 0, -1), WOOD_D)
        # brass ornaments
        for (x, y) in ((16, 3), (16, 35), (5, 19), (27, 19)):
            put(R.ellipse(W_, H_, x, y, 1.6, 1.6), GOLD)
            put(R.ellipse(W_, H_, x - 0.4, y - 0.4, 0.6, 0.6), GOLD_L)
        put(glass, TEAL_D)
        put(glass & R.ellipse(W_, H_, 15, 17, 6.5, 11.0), TEAL)
        # a moving highlight band
        band = R.polygon(W_, H_, [(6 + f * 5, 30), (10 + f * 5, 30), (16 + f * 5, 6), (12 + f * 5, 6)]) & glass
        put(band, CYAN)
        put(band & R.shift(band, 1, 0) & ~R.shift(band, -1, 0), AQUA)
        put(R.ellipse(W_, H_, 12, 11, 1.2, 2.0) & glass, WHITE)
        put(R.ellipse(W_, H_, 19, 27, 0.8, 0.8) & glass, MIST)
        a[0, :] = 0
        a[47, :] = 0
        out[:, f * W_:(f + 1) * W_] = a
    return out


def mirror(out_root):
    d = os.path.join(out_root, "props")
    Image.fromarray(mirror_sheet(), "RGBA").save(os.path.join(d, "dressing_mirror.png"))
    pj = os.path.join(d, "props.json")
    props = json.load(open(pj))
    props["dressing_mirror"] = {
        "sheet": "res://assets/props/dressing_mirror.png", "cell": [32, 48], "columns": 4,
        "anchor": [16, 46], "collision": None,
        "animations": {"idle": {"row": 0, "frames": 4, "fps": 4, "loop": True}},
        "note": "hub dressing mirror: opens the dressing room (tools/artgen/cos_catalog.py)"}
    with open(pj, "w") as f:
        json.dump(props, f, indent=2)


def build(out_root):
    import companions_art
    mirror(out_root)
    cat = catalogue()
    with open(DATA, "w") as f:
        json.dump(cat, f, indent=1)
        f.write("\n")
    thumbnails(out_root, cat, dye_table())
    badges(out_root)
    companions_art.build(out_root)
    return cat
