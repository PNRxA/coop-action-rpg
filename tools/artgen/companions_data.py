"""The companions' table (docs/COMPANIONS.md): who they are, what they do, their colours and what they may
wear. `cos_catalog.py` writes it into `godot/data/cosmetics.json`; the art modules read the colour count and
the accessories from here. Append only: `num` of a companion, of an accessory and the place of a colour are
saved and sent (outfit codes hold companion numbers up to 31).
"""
from __future__ import annotations

COLOURS = 4             # colours of every companion; the first is the one it comes in
ROWS = [("idle", 4, 6), ("move", 4, 10), ("happy", 4, 9), ("sleep", 4, 2)]     # name, frames, fps

# id, num, name, where it sits on the companion ("head" or "neck" anchor of each frame). The first six come with
# bonding (`wears` below); those in FOUND come from a rare foe (docs/MINIBOSSES.md) and fit any companion.
ACCESSORIES = [
    ("bow", 1, "Ribbon Bow", "head"),
    ("bell", 2, "Little Bell", "neck"),
    ("lantern", 3, "Tiny Lantern", "neck"),
    ("scarf", 4, "Knit Scarf", "neck"),
    ("sprig", 5, "Glowmoss Sprig", "head"),
    ("crown", 6, "Paper Crown", "head"),
    ("moss_monocle", 7, "Moss Monocle", "head"),
    ("shard_pin", 8, "Shard Pin", "head"),
    ("ember_stud", 9, "Ember Stud", "head"),
    ("prayer_tag", 10, "Prayer Tag", "neck"),
    ("pearl_drop", 11, "Pearl Drop", "neck"),
    ("latch_key", 12, "Latch Key", "neck"),
    ("odd_button", 13, "Odd Button", "neck"),
]
# Found, not given by a bond level: `"found": true` in the catalogue. No companion's `wears` may name one.
FOUND = ("moss_monocle", "shard_pin", "ember_stud", "prayer_tag", "pearl_drop", "latch_key", "odd_button")
LIT = ("lantern", "sprig", "ember_stud")          # those with pixels in accessories_glow.png

# id, num, name, biome, act, flies, size, perk, [(colour, light rgb or None) x4], accessories (in the order
# bonding brings them), what it is
COMPANIONS = [
    ("glow_moth", 1, "Glow-moth", "ruins", 1, True, "small", "lamp",
     [("Pale", (255, 220, 140)), ("Dusk", (214, 170, 255)), ("Verdigris", (150, 240, 200)),
      ("Ember", (255, 150, 90))], ("bow", "sprig", "bell"),
     "Mott let it out of a jar. It has followed the brightest thing in the room ever since, and that is you."),
    ("potlid_crab", 2, "Pot-lid Crab", "ruins", 1, False, "mid", "fetch",
     [("Kitchen Red", None), ("Slate", None), ("Moss", None), ("Brass", None)], ("bell", "scarf", "bow"),
     "It outgrew its shell and moved into the crockery. Pinches crumbs, coins and hems."),
    ("spark", 3, "Spark", "foundry", 3, True, "small", "lamp",
     [("Cinder", (255, 170, 80)), ("Bluefire", (120, 190, 255)), ("Greenflame", (150, 240, 120)),
      ("Rosefire", (255, 130, 170))], ("sprig", "crown", "bell"),
     "A coal that never learned to go out. It hums when it is pleased."),
    ("moss_sprite", 4, "Moss Sprite", "ruins", 1, False, "small", "forage",
     [("Moss", (150, 240, 160)), ("Autumn", (250, 180, 90)), ("Heather", (210, 150, 240)),
      ("Frost", (170, 225, 245))], ("bow", "scarf", "crown"),
     "Grows where someone was looked after. Pats every plant it passes."),
    ("lantern_jelly", 5, "Lantern Jelly", "crystal", 2, True, "mid", "lamp",
     [("Teal", (140, 220, 255)), ("Amethyst", (200, 150, 255)), ("Honey", (255, 210, 120)),
      ("Rose", (255, 160, 190))], ("bow", "crown", "bell"),
     "Drifted up out of the Echoing Pools and forgot that air is not water."),
    ("pebble_snail", 6, "Pebble Snail", "crystal", 2, False, "small", "forage",
     [("Dusk Shell", None), ("Rose Quartz", None), ("Malachite", None), ("Sandstone", None)],
     ("scarf", "sprig", "bell"),
     "In no hurry. Has never once arrived late."),
    ("ember_newt", 7, "Ember Newt", "foundry", 3, False, "small", "nose",
     [("Soot", (255, 120, 60)), ("Slag Blue", (110, 180, 255)), ("Copper", (255, 170, 70)),
      ("Ash", (255, 110, 130))], ("scarf", "bow", "lantern"),
     "It slept through the Kilnwraith's whole reign under a warm brick."),
    ("ink_bat", 8, "Ink Bat", "crystal", 2, True, "small", "nose",
     [("Ink", None), ("Moth Grey", None), ("Rust", None), ("Deep Teal", None)], ("bow", "bell", "scarf"),
     "Hangs upside down in the corner of every picture anyone takes."),
    ("breath_wisp", 9, "Breath Wisp", "gale", 4, True, "mid", "guide",
     [("First Breath", (150, 240, 225)), ("Evening", (190, 170, 255)), ("Warm Draught", (255, 200, 140)),
      ("Storm", (140, 180, 240))], ("bell", "scarf", "crown"),
     "The first breath the Soughmother let go of. It always knows which way is on."),
    ("fathom_ray", 10, "Fathom Ray", "gale", 4, True, "mid", "guide",
     [("Fathom", (150, 200, 255)), ("Coral", (255, 170, 140)), ("Kelp", (170, 230, 140)),
      ("Moonlit", (225, 225, 255))], ("lantern", "bow", "bell"),
     "Swam up the Sounding line hand over hand, or would have, with hands."),
    ("drowned_wisp", 11, "Drowned Light", "tide", 5, True, "mid", "lamp",
     [("Drowned", (230, 255, 128)), ("Harbour Blue", (130, 200, 255)), ("Signal Red", (255, 130, 110)),
      ("Pearl", (240, 235, 255))], ("scarf", "bow", "crown"),
     "One of the lamps the Falselight kept. It would rather not queue."),
    ("ferry_crab", 12, "Ferry Crab", "tide", 5, False, "mid", "fetch",
     [("Coral", (200, 240, 130)), ("Brine", (150, 220, 255)), ("Tar", (255, 190, 110)),
      ("Seafoam", (190, 255, 210))], ("bell", "scarf", "sprig"),
     "Marl's smallest colleague. One passenger at a time, no luggage."),
    # ---- the second dozen: append below ----
    ("wickling", 13, "Wickling", "ruins", 1, False, "small", "lamp",
     [("Tallow", (255, 205, 120)), ("Beeswax", (255, 180, 80)), ("Rosewax", (255, 160, 180)),
      ("Bluewax", (140, 200, 255))], ("bow", "scarf", "bell"),
     "A candle end that got up and walked. Odile counts her stores twice since."),
    ("crumb_mouse", 14, "Crumb Mouse", "ruins", 1, False, "small", "fetch",
     [("Crust", None), ("Rye", None), ("Sugar", None), ("Burnt", None)], ("scarf", "bow", "bell"),
     "Leave a warm crust by the hearth and it is yours. So is the hearth."),
    ("lily_hopper", 15, "Lily Hopper", "ruins", 1, False, "small", "forage",
     [("Pond", None), ("Marigold", None), ("Plum", None), ("Pale", None)], ("sprig", "bow", "bell"),
     "Hung on to the line all the way up and would not be thrown back."),
    ("vigil_owl", 16, "Vigil Owlet", "ruins", 1, True, "mid", "guide",
     [("Tawny", (255, 214, 130)), ("Snow", (200, 225, 255)), ("Soot", (255, 150, 90)),
      ("Dawn", (255, 180, 170))], ("scarf", "bell", "crown"),
     "Sits up with lanterns. Whoever stood by the beacon is good enough for it."),
    ("geode_urchin", 17, "Geode Urchin", "crystal", 2, False, "small", "nose",
     [("Amethyst", (205, 150, 255)), ("Citrine", (255, 215, 110)), ("Aquamarine", (130, 235, 235)),
      ("Garnet", (255, 120, 130))], ("bow", "sprig", "crown"),
     "All spines and sparkle. Rolls towards anything shut."),
    ("lamp_bearer", 18, "Little Bearer", "crystal", 2, False, "mid", "nose",
     [("Limestone", (255, 215, 130)), ("Basalt", (255, 150, 80)), ("Jade", (160, 245, 180)),
      ("Marble", (190, 215, 255))], ("scarf", "bow", "crown"),
     "What was left of the Colossus when the great light went home: a few stones and a small lamp."),
    ("rivet_beetle", 19, "Rivet Beetle", "foundry", 3, False, "mid", "fetch",
     [("Iron", (255, 150, 70)), ("Brass", (255, 200, 90)), ("Blued Steel", (130, 180, 255)),
      ("Red Lead", (255, 120, 80))], ("bell", "lantern", "bow"),
     "You made the body. Nobody is quite sure who wound it up."),
    ("thistle_wren", 20, "Thistle Wren", "gale", 4, True, "small", "guide",
     [("Thistle", None), ("Straw", None), ("Slate", None), ("Heath", None)], ("sprig", "scarf", "bow"),
     "Nests in shrikes' leavings and comes out scolding."),
    # the Plumbless (act 6)
    ("pennyweight", 21, "Pennyweight", "dusk", 6, False, "mid", "nose",
     [("Pewter", (250, 230, 170)), ("Night Slate", (250, 230, 170)), ("Sealing Wax", (250, 230, 170)),
      ("Moonstone", (222, 196, 255))], ("bow", "bell", "crown"),
     "The Counterpoise's smallest weight, grown legs. It leans towards anything worth having."),
    ("kiteling", 22, "Kiteling", "dusk", 6, True, "mid", "guide",
     [("Letter Paper", (250, 230, 170)), ("Dusk", (250, 230, 170)), ("Rose Tissue", (250, 230, 170)),
      ("Newsprint", (250, 230, 170))], ("scarf", "bow", "bell"),
     "Farthing let the line out and it kept going. It has come back to show you where."),
    # out of Old Fathom's beard (docs/OLD_FATHOM.md)
    ("ravel", 23, "Ravel", "dusk", 6, False, "small", "fetch",
     [("Undyed", None), ("Tarred", None), ("Oxblood", None), ("Evening", None)], ("scarf", "bow", "bell"),
     "Line that nobody needed any more, and a button. It gets shorter when it runs and winds itself up again."),
    # the Eaves (act 7)
    ("tuffet", 24, "Tuffet", "eaves", 7, False, "mid", "fetch",
     [("Ticking", None), ("Sat-Out Rose", None), ("Billiard Baize", None), ("Horsehair", None)], ("bell", "bow", "scarf"),
     "A footstool that got tired of waiting for feet. It comes after yours now, just in case you sit down."),
    ("nightlight", 25, "Glim", "eaves", 7, False, "small", "lamp",
     [("Butter", (255, 226, 150)), ("Rose Glass", (255, 170, 170)), ("Forget-me-not", (160, 190, 255)),
      ("Violet", (214, 170, 255))], ("scarf", "bow", "crown"),
     "The Caretaker's own, off its shelf and on two feet. Somebody said it might go out for a bit. It didn't go out."),
]


def entry(row):
    """The part of a companion's catalogue entry that comes from this table."""
    cid, num, name, biome, act, flies, size, perk, colours, wears, blurb = row
    assert len(colours) == COLOURS and len(wears) == 3 and not set(wears) & set(FOUND)
    light = colours[0][1]
    return {"id": cid, "num": num, "name": name, "sheet": f"res://assets/companions/{cid}.png",
            "glow": f"res://assets/companions/{cid}_glow.png", "light": list(light) if light else None,
            "biome": biome, "act": act, "flies": flies, "size": size, "perk": perk,
            "colours": [{"name": n, "light": list(c) if c else None} for n, c in colours],
            "wears": list(wears), "blurb": blurb}


def accessories():
    return [{"id": aid, "num": num, "name": name, "at": at} | ({"found": True} if aid in FOUND else {})
            for aid, num, name, at in ACCESSORIES]
