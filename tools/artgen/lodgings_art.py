"""Lodgings (docs/LODGINGS.md): the catalogue of every furnishing a character can place in their
room, and the wall and floor styles.

Writes
- `godot/data/furnishings.json`: the furnishing catalogue (ids are saved and sent: append
  only), with each piece's grid size, mount, budget cost, light, function, source and price,
  and its rectangle in the atlas;
- `godot/assets/lodgings/furnishings.png`: the atlas (pieces packed in shelves, 1 px apart).

The pieces are drawn in `redraw/furnish_*.py`, the room around them (walls, floors, ceiling, trophy
board, plaques, ledger, the decorating cursor) in `redraw/lodge_*.py`. A grid cell is 8 px; a piece
of w x h cells is drawn in a (8w) x (8h) image standing on its bottom row (wall pieces hang, ceiling
pieces touch the top).

`python tools/artgen/lodgings_art.py --sheet OUT.png` writes a contact sheet of every piece.
"""
from __future__ import annotations

import json
import os
import sys

import numpy as np
from PIL import Image

import redraw

CELL = 8

# --- the catalogue ------------------------------------------------------------------------------
# (key, name, cat, w, h, mount, cost, func, light, source, price, blurb)
#   mount: floor (stands on the floor), small (on the floor or on a surface), wall, ceiling, rug
#   func: seat, surface, bed, mannequin, weapon_rack, relic_shelf, mirror, companion_bed,
#         music_box, stash, bell, or None
#   light: (r, g, b, size) size 1 small .. 3 large; costs budget like any piece
#   source: starter | quest:<id> | vendor | seals | glints | craft:<skill>:<station>:<level>:[[item,n],...]:coins
#           | boss:<kind> | event:<kind> | sounding:<depth> | deed:<id>/<step> | giant:<gift> | chart:<gift> | haul:<gift>
V, S, G, Q = "vendor", "seals", "glints", "quest:a_place_of_your_own"


def C(skill, station, level, inputs, coins):
    return {"kind": "craft", "skill": skill, "station": station, "level": level, "in": inputs, "coins": coins}


def tuned(key):
    """Comes with the instrument of that key."""
    return {"kind": "instrument", "instrument": key}


FURNISHINGS = [
    # Starter set: every character owns these.
    ("straw_cot", "Straw Cot", "Beds", 5, 2, "floor", 3, "bed", None, "starter", 0,
     "A lumpy cot. Better than the floor, mostly."),
    ("plain_stool", "Plain Stool", "Seating", 2, 2, "floor", 1, "seat", None, "starter", 0,
     "Three legs, all of them honest."),
    ("tallow_lamp", "Tallow Lamp", "Lights", 1, 2, "small", 2, None, (255, 200, 120, 1), "starter", 0,
     "Smells of mutton, glows like home."),
    ("pine_crate", "Pine Crate", "Storage", 2, 2, "floor", 1, "surface", None, "starter", 0,
     "Holds things. Things can stand on it."),
    # Odile's quest (A Place of Your Own).
    ("oak_table", "Oak Table", "Tables", 5, 2, "floor", 2, "surface", None, Q, 0,
     "Solid oak; a good place for a lamp and a story."),
    ("cushioned_chair", "Cushioned Chair", "Seating", 2, 4, "floor", 2, "seat", None, Q, 0,
     "Odile swears it was her grandmother's."),
    ("patchwork_rug", "Patchwork Rug", "Rugs", 6, 1, "rug", 1, None, None, Q, 0,
     "Squares of every colour Lanternrest ever dyed."),
    ("hanging_lantern", "Hanging Lantern", "Lights", 1, 4, "ceiling", 2, None, (255, 196, 110, 2), Q, 0,
     "Wick's spare. He'll want it back. He won't get it."),
    ("book_nook", "Book Nook", "Wall", 4, 2, "wall", 2, None, None, Q, 0,
     "A short shelf of well-thumbed books."),
    # Bram's cart (coins).
    ("pine_bed", "Pine Bed", "Beds", 6, 3, "floor", 3, "bed", None, V, 260,
     "Sturdy, plain, and long enough for your feet."),
    ("quilted_bed", "Quilted Bed", "Beds", 6, 3, "floor", 3, "bed", None, V, 520,
     "A quilt in Lanternrest red over a carved frame."),
    ("pine_bench", "Pine Bench", "Seating", 5, 2, "floor", 2, "seat", None, V, 140,
     "Room for two, or one who sprawls."),
    ("garden_bench", "High-Backed Bench", "Seating", 5, 3, "floor", 2, "seat", None, V, 240,
     "A bench with ideas above its station."),
    ("green_armchair", "Mossy Armchair", "Seating", 3, 3, "floor", 2, "seat", None, V, 380,
     "Deep, green and impossible to leave."),
    ("plum_armchair", "Plum Armchair", "Seating", 3, 3, "floor", 2, "seat", None, V, 380,
     "The colour of dusk in the Hollow."),
    ("round_table", "Round Table", "Tables", 4, 2, "floor", 2, "surface", None, V, 180,
     "For tea, dice and arguments."),
    ("long_table", "Long Table", "Tables", 8, 2, "floor", 3, "surface", None, V, 320,
     "Seats a party of eight, if they like each other."),
    ("writing_desk", "Writing Desk", "Tables", 5, 3, "floor", 2, "surface", None, V, 300,
     "Ink, a quill and one unfinished letter."),
    ("tall_bookcase", "Tall Bookcase", "Storage", 4, 6, "floor", 3, None, None, V, 420,
     "Every book on it is about lanterns. Mostly."),
    ("pine_cupboard", "Pine Cupboard", "Storage", 4, 5, "floor", 2, "surface", None, V, 260,
     "Whatever is in it is staying in it."),
    ("potted_fern", "Potted Fern", "Plants", 2, 3, "small", 1, None, None, V, 60,
     "Thrives on neglect. Relatable."),
    ("potted_bellcaps", "Potted Bellcaps", "Plants", 2, 3, "small", 1, None, None, V, 90,
     "Cave mushrooms that ring very faintly at night."),
    ("blue_vase", "Blue Vase", "Curios", 1, 3, "small", 1, None, None, V, 70,
     "Holds three flowers and one coin you forgot."),
    ("candle_pair", "Pair of Candles", "Lights", 2, 2, "small", 2, None, (255, 190, 110, 1), V, 80,
     "Two small flames keeping each other company."),
    ("standing_lamp", "Standing Lamp", "Lights", 2, 5, "floor", 2, None, (255, 210, 140, 2), V, 220,
     "A tall lamp with a cream shade."),
    ("wall_clock", "Wall Clock", "Wall", 2, 4, "wall", 1, None, None, V, 200,
     "It is always a little after supper."),
    ("old_map", "Framed Map", "Wall", 4, 3, "wall", 1, None, None, V, 160,
     "The ruins as someone hoped they were."),
    ("landscape_painting", "Landscape Painting", "Wall", 4, 3, "wall", 1, None, None, V, 240,
     "Sky! Grass! Places with a sun!"),
    ("portrait_frame", "Small Portrait", "Wall", 2, 3, "wall", 1, None, None, V, 150,
     "Nobody remembers who it is. Everyone likes them."),
    ("moth_tapestry", "Moth Tapestry", "Wall", 3, 6, "wall", 2, None, None, V, 340,
     "A great pale moth on plum wool."),
    ("red_curtains", "Curtained Window", "Wall", 5, 5, "wall", 2, None, None, V, 300,
     "A painted night sky behind real curtains."),
    ("woven_rug", "Woven Rug", "Rugs", 7, 1, "rug", 1, None, None, V, 120,
     "Red and gold diamonds, warm underfoot."),
    ("blue_runner", "Blue Runner", "Rugs", 8, 1, "rug", 1, None, None, V, 140,
     "A long striped runner for a long room."),
    ("brass_chandelier", "Brass Chandelier", "Lights", 5, 4, "ceiling", 3, None, (255, 205, 130, 3), V, 640,
     "Five candles on a ring of brass."),
    ("lantern_string", "Lantern String", "Lights", 6, 2, "ceiling", 2, None, (255, 190, 140, 2), V, 260,
     "Paper lanterns in every dye."),
    ("dressing_mirror", "Dressing Mirror", "Functional", 3, 6, "floor", 2, "mirror", None, V, 450,
     "Up: dress up, like at the hub's mirror."),
    ("mannequin", "Mannequin", "Functional", 3, 6, "floor", 3, "mannequin", None, V, 400,
     "Shows one of your saved outfits."),
    ("weapon_rack", "Weapon Rack", "Functional", 5, 4, "wall", 2, "weapon_rack", None, V, 360,
     "Shows up to four weapons you own (they stay yours)."),
    ("relic_shelf", "Relic Shelf", "Functional", 5, 2, "wall", 2, "relic_shelf", None, V, 360,
     "Shows up to four relics you own."),
    ("companion_bed", "Companion Bed", "Functional", 3, 1, "floor", 1, "companion_bed", None, V, 180,
     "Your companion naps here while you are home."),
    ("music_box", "Music Box", "Functional", 2, 2, "small", 2, "music_box", None, V, 500,
     "Plays a tune of your choice for everyone in the room."),
    ("keepers_chest", "Keeper's Chest", "Functional", 3, 2, "floor", 2, "stash", None, V, 600,
     "Opens your account stash (the same one Odile keeps)."),
    # Crafted: Anvilwork at the forge.
    ("iron_candelabra", "Iron Candelabra", "Lights", 2, 4, "floor", 2, None, (255, 196, 110, 2),
     C("anvilwork", "forge", 8, [[1102, 2], [953, 2]], 30), 0, "Three candles on a forged stem."),
    ("ring_chandelier", "Iron Ring Chandelier", "Lights", 5, 4, "ceiling", 3, None, (255, 190, 110, 3),
     C("anvilwork", "forge", 16, [[1102, 4], [1101, 2]], 60), 0, "Black iron, three fat candles."),
    ("display_anvil", "Display Anvil", "Curios", 4, 3, "floor", 2, "surface",
     None, C("anvilwork", "forge", 12, [[1102, 3], [1031, 2]], 40), 0, "Polished and never struck. Almost never."),
    ("pot_stove", "Pot-Bellied Stove", "Kitchen", 3, 4, "floor", 3, None, (255, 150, 80, 2),
     C("anvilwork", "forge", 20, [[1102, 4], [1033, 2]], 80), 0, "Warms the room and anyone's feet."),
    ("armour_stand", "Armour Stand", "Curios", 3, 5, "floor", 2, None, None,
     C("anvilwork", "forge", 24, [[1103, 2], [1105, 2]], 90), 0, "An empty suit that stands guard."),
    ("copper_kettle", "Copper Kettle", "Kitchen", 2, 1, "small", 1, None, None,
     C("anvilwork", "forge", 4, [[1101, 1]], 15), 0, "Whistles at the worst moments."),
    # Crafted: Hearthcraft at the kitchen.
    ("berry_pie", "Berry Pie", "Kitchen", 2, 1, "small", 1, None, None,
     C("hearthcraft", "kitchen", 3, [[1011, 2], [1021, 1]], 10), 0, "For display. Mostly."),
    ("tea_set", "Tea Set", "Kitchen", 2, 1, "small", 1, None, None,
     C("hearthcraft", "kitchen", 10, [[1011, 2], [1101, 1]], 25), 0, "A pot and a cup, always one cup short."),
    ("spice_rack", "Spice Rack", "Kitchen", 4, 2, "wall", 1, None, None,
     C("hearthcraft", "kitchen", 14, [[1012, 3], [1031, 2]], 30), 0, "Jars of everything Fen ever dried."),
    ("bread_basket", "Bread Basket", "Kitchen", 1, 1, "small", 1, None, None,
     C("hearthcraft", "kitchen", 6, [[1011, 1], [954, 1]], 12), 0, "A warm loaf under a cloth."),
    ("hearth_oven", "Hearth Oven", "Kitchen", 4, 4, "floor", 3, None, (255, 140, 70, 2),
     C("hearthcraft", "kitchen", 22, [[1031, 6], [956, 4], [1013, 2]], 90), 0, "Stone, clay and a fire that never sulks."),
    ("plate_shelf", "Plate Shelf", "Kitchen", 4, 2, "wall", 1, None, None,
     C("hearthcraft", "kitchen", 18, [[1031, 3], [1101, 1]], 35), 0, "Painted plates nobody eats from."),
    # Crafted: Stillwork at the still.
    ("potion_shelf", "Potion Shelf", "Curios", 4, 2, "wall", 1, None, None,
     C("stillwork", "still", 8, [[953, 3], [1031, 2]], 25), 0, "Coloured bottles catching the light."),
    ("terrarium", "Glow Terrarium", "Plants", 2, 2, "small", 1, None, (140, 240, 220, 1),
     C("stillwork", "still", 14, [[1013, 2], [1001, 1]], 40), 0, "A tiny cave garden under glass."),
    ("alembic", "Display Alembic", "Curios", 2, 3, "small", 1, None, None,
     C("stillwork", "still", 20, [[1001, 2], [1101, 2]], 55), 0, "It distils nothing, beautifully."),
    ("dye_vats", "Dye Vats", "Curios", 4, 2, "floor", 2, None, None,
     C("stillwork", "still", 12, [[1031, 4], [953, 2]], 35), 0, "Red, blue and gold, never mixed."),
    ("glowcap_pot", "Glowcap Pot", "Plants", 2, 3, "small", 1, None, (140, 240, 220, 1),
     C("stillwork", "still", 26, [[1013, 3], [1109, 1]], 60), 0, "Mushrooms that glow teal at dusk."),
    # The trial shop (seals).
    ("seal_banner", "Seal Banner", "Wall", 3, 6, "wall", 2, None, None, S, 30,
     "The teal seal of the Lantern Trials."),
    ("bell_replica", "Bell Replica", "Curios", 2, 3, "small", 1, None, None, S, 25,
     "A trial bell the size of your hand. Do not ring indoors."),
    ("altar_replica", "Altar Replica", "Curios", 3, 3, "floor", 2, None, (140, 240, 220, 2), S, 40,
     "The Gloam Crossing's altar, lit for good."),
    ("plate_rug", "Twinlock Mat", "Rugs", 5, 1, "rug", 1, None, None, S, 20,
     "Pressure plates that press nothing."),
    # Bosses: the first victory over each (and older characters who already won).
    ("colossus_core", "Colossus Core Lamp", "Trophies", 3, 3, "floor", 2, None, (255, 200, 110, 2),
     "boss:colossus", 0, "The Colossus's heart, still warm."),
    ("kiln_mask", "Kilnwraith Mask", "Trophies", 3, 3, "wall", 1, None, None, "boss:kilnwraith", 0,
     "The wraith's face, cooled at last."),
    ("sough_fan", "Soughmother Fan", "Trophies", 4, 3, "wall", 1, None, None, "boss:soughmother", 0,
     "Feathers from the wind's own mother."),
    # World events: the first one completed of each kind.
    ("vigil_beacon", "Vigil Beacon", "Trophies", 2, 4, "floor", 2, None, (255, 200, 110, 2), "event:vigil", 0,
     "A beacon from a vigil you held."),
    ("hunt_trophy", "Hunt Trophy", "Trophies", 4, 3, "wall", 1, None, None, "event:hunt", 0,
     "The quarry's horns, mounted."),
    ("glowfall_planter", "Glowfall Planter", "Plants", 4, 2, "floor", 2, None, (140, 240, 220, 1), "event:glowfall", 0,
     "Cuttings from a glowfall, still shining."),
    # The Sounding: depth milestones.
    ("well_bucket", "Sounding Well", "Trophies", 4, 3, "floor", 2, None, None, "sounding:5", 0,
     "A little well. It is not as deep as the real one."),
    ("deep_lantern", "Deep Lantern", "Lights", 1, 4, "ceiling", 2, None, (120, 220, 230, 2), "sounding:10", 0,
     "A lantern that remembers the dark."),
    ("sounding_chart", "Sounding Chart", "Trophies", 4, 3, "wall", 1, None, None, "sounding:15", 0,
     "Rings and rings of fathoms, the deepest marked."),
    # More from the cart, added last (ids are append-only).
    ("ember_brazier", "Ember Brazier", "Lights", 2, 3, "floor", 2, None, (255, 150, 80, 2), V, 280,
     "Coals in an iron bowl."),
    ("wind_chime", "Wind Chime", "Curios", 2, 3, "ceiling", 1, None, None, V, 120,
     "Rings when a door opens. Or when you sigh."),
    ("flower_pot", "Flower Pot", "Plants", 1, 3, "small", 1, None, None, V, 50,
     "One brave rose."),
    ("little_tree", "Little Tree", "Plants", 3, 4, "floor", 1, None, None, V, 200,
     "A potted tree that will never be big."),
    ("lantern_tapestry", "Lantern Tapestry", "Wall", 3, 6, "wall", 2, None, None, V, 340,
     "Lanternrest's lamp on deep blue."),
    ("feather_banner", "Feather Banner", "Wall", 3, 5, "wall", 2, None, None, V, 300,
     "A single rose feather on cream."),
    ("oak_chest", "Oak Chest", "Storage", 3, 2, "floor", 1, "surface", None, V, 160,
     "Locked. The key is lost. It's fine."),
    ("plum_curtains", "Plum Curtains", "Wall", 5, 5, "wall", 2, None, None, V, 300,
     "Heavy plum velvet and a painted moon."),
    # The Slackwater (act 5).
    ("falselight_lamp", "Falselight Lamp", "Trophies", 3, 4, "floor", 2, None, (230, 255, 128, 2),
     "boss:falselight", 0, "It only tells the truth now. Mostly it says: here is the floor."),
    ("ferry_lantern", "Ferry Lantern", "Lights", 2, 3, "ceiling", 2, None, (230, 255, 128, 2),
     C("anvilwork", "forge", 48, [[1112, 1], [1036, 3], [1004, 1]], 160), 0,
     "Lit for the crossing. Doubles as a night light."),
    ("tide_clock", "Tide Clock", "Wall", 3, 3, "wall", 1, None, None,
     C("anvilwork", "forge", 48, [[1112, 1], [1036, 2], [1004, 2]], 160), 0,
     "Two times on it: in and out."),
    # The Plumbless (act 6).
    ("plumb_mobile", "Plumb Mobile", "Curios", 4, 4, "ceiling", 1, None, None,
     C("anvilwork", "forge", 50, [[1113, 1], [1037, 3], [1005, 1]], 180), 0,
     "Three bobs and a star. Blow on it and wait; it always comes to the same opinion."),
    ("upside_lamp", "Upside Lamp", "Lights", 2, 3, "small", 2, None, (250, 230, 170, 2),
     C("anvilwork", "forge", 50, [[1113, 1], [1037, 2], [1005, 2]], 180), 0,
     "It is the right way up. Ask anyone in Upside Row."),
    ("level_scale", "Level Scale", "Trophies", 4, 4, "floor", 2, None, (250, 230, 170, 2),
     "boss:counterpoise", 0, "It weighs nothing now, and is happier for it."),
    # Instruments at home (redraw/furnish_music.py).
    ("stand_lute", "Wicklute on a Stand", "Functional", 2, 3, "floor", 2, "instrument", None, tuned("lute"), 0,
     "Up: play. The light in it is not a candle. Do not check."),
    ("stand_whistle", "Reed Whistle Rack", "Functional", 2, 2, "small", 2, "instrument", None, tuned("whistle"), 0,
     "Up: play. One reed, six holes, no excuses."),
    ("stand_fiddle", "Moth Fiddle Stand", "Functional", 2, 3, "floor", 2, "instrument", None, tuned("fiddle"), 0,
     "Up: play. Keep it away from the lamps. It drifts."),
    ("stand_bars", "Glowbars on a Stand", "Functional", 3, 3, "floor", 2, "instrument", None, tuned("bars"), 0,
     "Up: play. Hums a little when nobody is looking."),
    ("stand_bellows", "Bellowbox on a Stool", "Functional", 2, 3, "floor", 2, "instrument", None, tuned("bellows"), 0,
     "Up: play. It sighs when you put it down."),
    ("stand_drum", "Hearth Drum Stand", "Functional", 2, 3, "floor", 2, "instrument", None, tuned("drum"), 0,
     "Up: play. Your neighbours already know."),
    # The challenges' glint shelf.
    ("almanac_board", "Almanac Board", "Wall", 4, 4, "wall", 1, None, None, G, 90,
     "Seven pegs to a week. A lit chip for every night somebody kept the lamp."),
    ("jar_of_glints", "Jar of Glints", "Lights", 2, 2, "small", 1, None, (110, 214, 198, 1), G, 70,
     "Loose change of the lamp keepers. It hums if you count it aloud."),
    # Deeds (docs/DEEDS.md).
    ("lantern_pegs", "Five Lantern Pegs", "Lights", 6, 3, "wall", 2, None, (255, 206, 120, 2), "deed:windows/2", 0,
     "A lantern for every finished thing, or as many as there are pegs. The last one is still thinking about it."),
    # Old Fathom (docs/OLD_FATHOM.md).
    ("thumbprint", "Thumbprint", "Curios", 5, 5, "floor", 2, None, None, "giant:thumbprint", 0,
     "A slab of the landing that it leaned on for a moment. It fits nobody's thumb."),
    ("lost_door", "Lost Door", "Curios", 3, 6, "floor", 2, None, (255, 214, 130, 1), "giant:lost_door", 0,
     "Somebody's front door. It leads to a wall, and now and then somebody knocks."),
    # The afterlit bosses (docs/REMATCHES.md).
    ("road_lamp", "Road Lamp", "Trophies", 4, 7, "floor", 2, None, (255, 206, 120, 2), "deed:road_lamps/1", 0,
     "The last lamp of a road nobody finds any more. It leans a little, as if somebody had only just let go."),
    ("glass_float", "Glass Float", "Trophies", 3, 4, "small", 2, None, (255, 190, 110, 1), "deed:shut_that_door/1", 0,
     "Blown in one breath by something that had only the one. There is still a little of it inside."),
    ("quiet_bell", "Quiet Bell", "Trophies", 5, 5, "floor", 2, None, None, "deed:for_whom/1", 0,
     "Tied up with her own ribbon. It hums when somebody in the house is about to sneeze."),
    ("harbour_horn", "Harbour Horn", "Trophies", 6, 5, "floor", 2, None, None, "deed:fair_warning/1", 0,
     "One blast for fog, two for friends, three for supper. It is always foggy when somebody forgets the third."),
    ("day_and_night", "Day and Night", "Trophies", 5, 5, "floor", 2, None, (255, 236, 170, 1), "deed:paid_in_full/1", 0,
     "A small balance with a day in one pan and a night in the other. It is always a little late for the day."),
    # The Eaves (act 7).
    ("sheeted_chair", "Sheeted Chair", "Seating", 3, 4, "floor", 2, "seat", None,
     C("anvilwork", "forge", 50, [[1114, 1], [1038, 3], [1006, 1]], 200), 0,
     "There is a chair under it. Probably. You may sit on it either way."),
    ("landing_light", "Landing Light", "Trophies", 3, 5, "floor", 2, None, (255, 226, 150, 2),
     "boss:caretaker", 0, "Left on. There is a note about it in a very tidy hand."),
    # Halfpace's caches (docs/CHARTS.md).
    ("pinned_scraps", "Nearly a Chart", "Wall", 5, 4, "wall", 1, None, None, "chart:pinned_scraps", 0,
     "Four corners that very nearly fit. Somebody went round and round with a thread until it was late."),
    ("short_stool", "Halfpace's Stool", "Seating", 3, 4, "floor", 1, "seat", None, "chart:short_stool", 0,
     "Up: sit, with your knees round your ears. The staff beside it is marked in halves."),
    ("somebodys_box", "Somebody's Box", "Curios", 5, 5, "floor", 2, None, None, "chart:somebodys_box", 0,
     "To be fetched on Thursday, it says inside the lid. It doesn't say which."),
    # The Dead Mile (docs/LAMP_CART.md).
    ("patience_lamp", "Patience's Lamp", "Lights", 5, 8, "floor", 3, None, (255, 206, 120, 3), "haul:lamp", 0,
     "Her spare. Hob kept it nineteen years in case the first one failed. It was never that one."),
    ("patience_bell", "Patience's Bell", "Curios", 3, 4, "wall", 1, "bell", None, "haul:bell", 0,
     "Pull the cord and it says: on we go. It doesn't say where."),
    # Lamps of one's own (docs/OWN_LAMPS.md).
    ("lamp_at_home", "A Lamp at Home", "Lights", 3, 6, "floor", 2, None, (255, 206, 120, 2), "deed:somebodys_round/2", 0,
     "Ten are out there, for whoever comes by. This one is for you."),
]

WALL_STYLES = ["Lamplit Plaster", "Oak Panelling", "Blue Stripe Paper", "Old Stone", "Moss Damask", "Plum Velvet"]
FLOOR_STYLES = ["Oak Boards", "Pine Planks", "Flagstones", "Checker Tiles", "Red Carpet", "Moss Matting"]
# Plaques of the trophy wall (trophy kinds; logic/lodging/trophies.rs picks the icon by kind, redraw/lodge_trophies.py draws them).
PLAQUES = ["boss", "trial", "sounding", "compendium", "skill", "profession", "coop", "total"]


def _check():
    keys = [f[0] for f in FURNISHINGS]
    assert len(keys) == len(set(keys)), "duplicate furnishing key"
    for f in FURNISHINGS:
        assert f[5] in ("floor", "small", "wall", "ceiling", "rug"), f[0]
        assert 1 <= f[3] <= 10 and 1 <= f[4] <= 8, f[0]


def _pack(images, width=512):
    """Shelf packing in catalogue order (deterministic): returns rects and the atlas height."""
    x = y = 1
    shelf_h = 0
    rects = []
    for im in images:
        h, w = im.shape[:2]
        if x + w + 1 > width:
            x = 1
            y += shelf_h + 1
            shelf_h = 0
        rects.append([x, y, w, h])
        x += w + 1
        shelf_h = max(shelf_h, h)
    return rects, y + shelf_h + 1


def source_of(src):
    if isinstance(src, dict):
        return src
    kind, _, rest = src.partition(":")
    out = {"kind": kind}
    if kind == "quest":
        out["quest"] = rest
    elif kind == "boss":
        out["boss"] = rest
    elif kind == "event":
        out["event"] = rest
    elif kind == "deed":
        out["deed"] = rest
    elif kind in ("giant", "chart", "haul"):
        out["gift"] = rest
    elif kind == "sounding":
        out["depth"] = int(rest)
    return out


def pieces():
    """The drawing of every furnishing, in catalogue order."""
    draw = redraw.tables()["FURNISH"]
    assert set(draw) == {f[0] for f in FURNISHINGS}, "FURNISH tables and the catalogue differ"
    images = [redraw.pixels(draw[f[0]]()) for f in FURNISHINGS]
    for f, im in zip(FURNISHINGS, images):
        assert im.shape[:2] == (f[4] * CELL, f[3] * CELL), f"{f[0]}: size {im.shape} for {f[3]}x{f[4]}"
    return images


def build(out_root):
    _check()
    d = os.path.join(out_root, "lodgings")
    os.makedirs(d, exist_ok=True)
    images = pieces()
    rects, h = _pack(images)
    atlas = np.zeros((h, 512, 4), dtype=np.uint8)
    for im, (x, y, w, hh) in zip(images, rects):
        atlas[y:y + hh, x:x + w] = im
    Image.fromarray(atlas, "RGBA").save(os.path.join(d, "furnishings.png"))
    cat = []
    for i, (f, r) in enumerate(zip(FURNISHINGS, rects)):
        key, name, group, w, hh, mount, cost, func, light, src, price, blurb = f
        cat.append({"id": i + 1, "key": key, "name": name, "cat": group, "w": w, "h": hh, "mount": mount,
                    "cost": cost, "func": func, "light": list(light) if light else None,
                    "source": source_of(src), "price": price, "blurb": blurb, "atlas": r})
    doc = ("Lodging furnishings (docs/LODGINGS.md), generated by tools/artgen/lodgings_art.py with the "
           "atlas assets/lodgings/furnishings.png. Ids are saved and sent: append only. w/h are 8 px grid "
           "cells; mount floor|small|wall|ceiling|rug; cost counts against the room's budget.")
    data = {"_doc": doc, "atlas": "res://assets/lodgings/furnishings.png",
            "walls": WALL_STYLES, "floors": FLOOR_STYLES, "plaques": PLAQUES, "furnishings": cat}
    root = os.path.abspath(os.path.join(out_root, "..", "data"))
    with open(os.path.join(root, "furnishings.json"), "w") as fh:
        json.dump(data, fh, indent=1)
        fh.write("\n")


def contact_sheet(path, scale=2):
    """Every furnishing on a dark wall with its name, at `scale` (the previews)."""
    from PIL import ImageDraw
    images = pieces()
    cols = 8
    cw, ch = 88, 72
    rows = (len(images) + cols - 1) // cols
    sheet = Image.new("RGBA", (cols * cw, rows * ch), (36, 28, 48, 255))
    dr = ImageDraw.Draw(sheet)
    for i, (f, im) in enumerate(zip(FURNISHINGS, images)):
        cx, cy = (i % cols) * cw, (i // cols) * ch
        img = Image.fromarray(im, "RGBA")
        sheet.alpha_composite(img, (cx + (cw - img.width) // 2, cy + 54 - img.height))
        dr.line([(cx + 4, cy + 55), (cx + cw - 4, cy + 55)], fill=(90, 70, 60, 255))
        dr.text((cx + 3, cy + 58), f[1][:15], fill=(240, 228, 200, 255))
    sheet = sheet.resize((sheet.width * scale, sheet.height * scale), Image.NEAREST)
    sheet.save(path)


if __name__ == "__main__":
    if "--sheet" in sys.argv:
        contact_sheet(sys.argv[sys.argv.index("--sheet") + 1])
    else:
        HERE = os.path.dirname(os.path.abspath(__file__))
        build(os.path.join(HERE, "..", "..", "godot", "assets"))
