# Professions: gathering and production

Besides fighting, the world is full of things to work: ore veins, herbs, pools and old
machinery. Four **gathering** skills harvest them with a short skill check each; three
**production** skills turn the materials into meals, tonics, coatings, bombs, dyes, bars, gear
and relics at stations. Everything feeds back into combat and the economy (and Total level).

Code: pure rules in `crates/client/src/logic/prof/` (unit-tested), session glue
`nodes/game/professions.rs`, station screens `nodes/game/prof_station.rs` (inside the shared
`game/station.rs` layout), test hooks `nodes/game/prof_test.rs`. Data:
`godot/data/professions.json` (loaded from `res://data/` with the compiled-in copy as fallback),
recipes in `crates/client/data/recipes.json`, skills and trees in `godot/data/skills.json`.

## The skills

| Skill | Trained by | Tree highlights |
| --- | --- | --- |
| **Delving** | ore veins and crystal seams (strike check) | wider sweet spots, more ore, gems, rich veins, faster regrowth; capstone Heart of Stone |
| **Foraging** | herbs, fungi, mosses (cut check) | wider windows, more stems, rare blooms, thorn ward, regen capstone |
| **Angling** | pools, flooded halls, slag pools (reel check) | wider tension band, double hook, treasure line, Cinder Line (heat ward) |
| **Scrounging** | root tangles, wrecks, old machinery (pry check) | more parts, spare parts (rare), forge discounts, salvage yield |
| **Hearthcraft** | cooking at the hub kitchen and camp-fires | fine batches, longer / stronger meals, saved ingredients, bigger batches |
| **Stillwork** | brewing at the still (tonics, coatings, bombs, dyes) | potent mixtures, fine brews, saved reagents, tonic healing |
| Anvilwork (existing) | the forge: now also smelting, tempered / cinderforged arms and armour, relic crafting | unchanged tree |

Each is level 1-50 on the shared curve with a 14-node tree of the same shape as every other
tree. New effect kinds (per skill: they act on the tree's own skill): `yield_pct`, `window_pct`,
`rare_find_pct`, `respawn_pct`, `rich_chance_pct`, `quality_pct`, `input_save_pct`,
`buff_secs_pct`, `buff_power_pct` (`logic/prof/bonus.rs`).

## Resource nodes

Placed in zone files (`node <id> [rich]` in a legend, or `place <x> <y> node <id>`; see
[LEVELS.md](LEVELS.md)). Node kinds are data (`professions.json` `nodes`): skill, check,
tier 1-10, level needed, base XP, respawn seconds, yield / extras / rare finds (per mille), pool
catch tables.

- **Per-player copies.** Every player harvests their own copy: the harvest time is saved per
  character (`Character::prof`), so co-op never competes. Other players see you work it
  (`GameEvent::Gathering`: sparks at the node, a fishing line from you) and a small loot pop
  over you (`GameEvent::Gathered`).
- **Tiers.** A node needs its skill level; the prompt says so ("Iron Lode: needs Delving 10")
  or how long until it grows back. Low tiers are near the hub, high ones in the Cinderworks.
- **Rich nodes.** Each respawn rolls rich (8% + tree; deterministic from node, cycle and
  player): double yield, 150% XP, a sparkle and a brighter glint. `node <id> rich` forces it.
- **In the dark.** Ready nodes glint (a small light source, coloured by kind; rich ones
  brighter); spent nodes are dimmed. Mini-game bars, prompts, lines and loot pops are drawn on
  a world-following canvas layer that the ambient darkening doesn't touch.
- **Under pressure.** Enemies still attack. A hit interrupts the check: strikes and pries keep
  their progress for 6 s (go straight back in), a cut plant loses a stem, a fragile plant
  (Prismbloom, Emberroot) snaps shut, a fish is lost. Dash cancels.
- **Kinship.** Finishing a harvest with an ally nearby gives Kinship XP.

| Biome | Delving | Foraging | Angling | Scrounging |
| --- | --- | --- | --- | --- |
| Ruins (hub ... Ivy Cistern) | Copper Vein 1, Iron Lode 10 | Moss Patch 1, Hearthleaf Tuft 5, Bellcap Cluster 12 (ledges) | Mud Pool 1, Deep Pool 8 | Root Tangle 1, Rotted Wagon 10 |
| Crystal (Hollow Drop ... Glimmerdeep) | Prism Seam 18, Glowquartz Seam 26 | Glimmercap Ring 18 (ledges), Prismbloom 28 (fragile) | Glow Pool 20 | Fossil Husk 20 |
| Foundry (Cinderworks) | Cinderite Lode 32, Starsteel Vein 40 | Ashmoss Bed 32, Emberroot 42 (fragile, ledges) | Slag Pool 35 (heat-proof catches) | Seized Engine 30, Boiler Wreck 40 |
| Gale (the Galewell) | Galeglass Seam 44 | Windthistle 44 (fragile) | Sky Pool 44 | Chime Cache 44 |
| Tide (the Slackwater) | Pearlstone Reef 48 | Saltlavender 48 | Black Pool 48 | Sunken Hull 48 |
| Dusk (the Plumbless) | Starlead Seam 50 | Duskbell 50 | Dusk Pool 50 | Fallen Counterweight 50 |
| Eaves (the Eaves) | Heartwood Beam 50 | Beeswort 50 | Rain Bath 50 | Button Tin 50 |

The hub (Lanternrest) has practice nodes of every gathering skill, the **Hearth Kitchen**, the
**Copper Still** and a **camp-fire**; every rest waypoint (Ivy Cistern, Geode Hollow,
Glimmerdeep Hall, Cinderworks Gate, Cinder Lift) has a camp-fire.

## The skill checks (`logic/prof/minigame.rs`)

All are small deterministic state machines with a bot policy (used by the smoke tests and the
balance sim). Prompts use the input-glyph system.

- **Strike** (Delving): a marker sweeps a bar; press attack in the sweet spot (gold), the bright
  centre is a perfect (2 points). Each strike moves the spot and quickens the rhythm; get enough
  points before the swings run out. Higher tiers: narrower spots, more points. Fairness floors
  (`tuning.strike`): the rhythm stops quickening at `min_period_pct` of its start, and the spot
  / its centre stay open at least `min_good_ms` / `min_perfect_ms` per pass however quick the
  marker (scaled by the tree's wider windows).
- **Cut** (Foraging): the plant opens and closes; cut (attack) while it's open, near the peak for
  a clean cut (judged by time from the peak, not by how open it looks). Cutting it shut bruises it (three bruises and it wilts). Several stems per plant.
- **Reel** (Angling), two buttons: hold attack to reel (tension rises), tap jump to give line
  (tension drops, the fish gains a little). The fish pulls in bursts. Keep the tension in the
  band to bring it in; over the top snaps the line, too slack for too long and it gets away.
- **Pry** (Scrounging): press the shown direction before the beat runs out; the wrong way jams.
- **Focus** (crafting, optional): one strike on a sweeping bar over the station screen; a
  perfect makes the whole batch **fine** (consumables +20% strength and duration, gear one
  rarity up, materials +1). Trees add a chance of fine results without it.

Quality (0-100) raises the yield within its range, the rare-find chance, and the XP (60% at
quality 0, 100% at 100).

## Production

Stations: the forge (Anvilwork), the **Hearth Kitchen** and **camp-fires** (Hearthcraft), the
**Copper Still** (Stillwork). Screens list recipes by category with level, "have/need" per
ingredient, how many you can make now, and the where-to-find of every ingredient; actions:
Make 1 / Make 5 / Make all / Focus: fine batch. XP per craft = `prof_craft_base +
prof_craft_per_level x recipe level` (scaled with the skill like flat sources), +20% for fine.

`recipes.json` fields (all optional, defaults keep the old forge recipes as they were):
`skill` (default `anvilwork`), `stations` (default `["forge"]`), `discover` (`known` | `note` |
`experiment`), `legacy` (a skill that also qualifies at the same level), `xp`, and the output
`feast` (a camp-fire feast).

- **Meals** (one at a time, 4-10 min): Max HP / Attack / Defence / speed / crit / regen / heat
  ward / gathering XP. Attack buffs from consumables don't stack: the strongest applies (meals vs
  Ember Elixir / Wrath Tincture).
- **Feasts** (camp-fire only): cooked once, eaten by everyone within 150 px (the cook sends
  `GameEvent::CampFeast`; every client in range applies it to itself, like support pulses).
- **Tonics**: the old brews moved to the still (Stillwork) with `legacy: anvilwork`, so anyone
  who could brew them at the forge still can; two new stronger tonics.
- **Coatings** (one at a time, 2 min): weapon hits may poison / chill / burn.
- **Bombs**: thrown ahead, damage + a status in an area through the normal hit path. The Pin Bomb also
  throws `pins`: they go round the foes within 130 px, nearest first, at most three into one
  (`buffs::pins_fly`), so it is worth most among many.
- **Dyes**: four new still-brewed dyes (account unlocks).
- **Anvilwork**: smelting (copper / iron / cinderite / starsteel bars, rootwood hafts,
  glowquartz lenses, brass fittings, galeglass bars), Tempered (tier II), Cinderforged (tier III)
  and Galeborn (tier IV, Anvilwork 44-46, act 4) arms for every weapon class (melee,
  ranged and magic) and armour, ten
  relic recipes. Every tier comes out Rare; what a set is worth:
  [GAMEPLAY.md](GAMEPLAY.md#gear-stats). **Tier 7 nodes** (level 44, the Galewell): Galeglass Seam (Delving), Windthistle
  (Foraging, fragile), Sky Pool (Angling: skyskates), Chime Cache (Scrounging); with them a
  Skyskate Fillet (Hearthcraft), the Gust Flask bomb and the Galeglass dye (Stillwork). Upgrades from item level 30 take
  Cinderite Bars, from item level 51 Pearlsteel Bars, from 59 Starlead Bars, from
  67 Waxed Heartwood.
- **Tier V, Tidewrought** (Anvilwork 48-50, act 5): fourteen weapons and four armour pieces, a
  step over Galeborn, worn at Combat 50. Pearlsteel Bars (pearlstone + ferry brass) and
  the trophies of the Slackwater's foes; the scythe comes from a note and needs the Falselight's
  lens. **Tier 8 nodes** (level 48) feed them and the rest of the act's goods: Lampsole Chowder,
  Moonfin Supper (by experiment) and the Ferryfolk's Table feast (note) in Hearthcraft; the
  Slackwater Cordial (full heal), the Brine Bomb (chills) and the Coral Rust dye in Stillwork;
  three relics (Tide Gauge, Drowned Wick, Choir Pearl) at the forge.

**Furnishings** (category *Furnishings*, `furn_<key>`): 22 lodging furnishings from existing
materials, 11 at the forge (Anvilwork), 6 at the kitchen (Hearthcraft), 5 at the still
(Stillwork); they go into the crafter's lodging storage, never the bag ([LODGINGS.md](LODGINGS.md)).

**Discovery**: recipes marked `note` are taught by Recipe Notes (enemy drops: 0.6%, elites and
bosses 6%; two are sold by Pell); `experiment` recipes are found by experimenting at their
station while carrying one of each ingredient (a hint names one). Discovered recipes live in
the account's compendium (`Compendium::recipes`).

### Tier VI, Starhung

Anvilwork 50, act 6: fourteen weapons and four armour pieces. Skills and Combat stop at 50 and the zones don't, so
Starhung is worn at Combat 50 but **made at item level 58**: `level` beside `req` in `professions.json` `gear`
(default: `req`) is the level its table is written for (`ItemDef::base_level`) and the least it is made at
(`ItemDef::made_at`). Starlead Bars (starlead + plumbwright's pewter) and the Plumbless' trophies; the scythe comes
from the note the story pays for the Counterpoise and needs its eye. **Tier 9 nodes** (level 50) feed them
and Loach Broth, Lanternless Pie (by experiment) and the Level Table feast (note) in Hearthcraft; Plumbline
Bitters (full heal, two a brew) and the Lead Bomb (staggers) in Stillwork; three relics (Plumb Bob, Loose Thread, Star-Glass Loupe)
and two furnishings at the forge.

### Tier VII, Daybright

Anvilwork 50, act 7: fourteen weapons and four armour pieces, worn at Combat 50 and **made at item level 66**. Waxed
Heartwood and the trophies of the Eaves; the scythe comes from a note and needs a key of the Caretaker's. All fourteen weapons
have ids in a row, 1481-1494, so nothing may be worked out from the tier for them (`GearSet::weapon_of`). Four relics
at the forge (Wake Taper, Dust Cloth, Pin Cushion, Landing Light) and one furnishing.

**Tier 10 nodes** (level 50, act 7): heartwood, beeswort and bone buttons; rafter bream and dustfin from rain baths. Two
heartwood and a beeswort are a Waxed Heartwood, which upgrades take from item level 67 on; bone buttons go into the armour. With them Bream in Paper, Dustfin Toast
(by experiment) and The Long Breakfast (feast, note) in Hearthcraft; Beeswax Cordial (full heal, three a brew) and the Pin
Bomb in Stillwork.

### Forged ranged weapons

Made like the melee ones (hafts and a string or cord where they take blades), at the same
Anvilwork levels; each tier has a look of its own.

| Tier (Combat) | Bow | Arbalest | Sling | Besides bars and hafts |
| --- | --- | --- | --- | --- |
| I (2 / 5 / 3) | 131 Withy Bow | 132 Millwright's Arbalest | 133 Drover's Sling | rootwound fibre, amber / iron / shells |
| II Tempered (14) | 1451 | 1452 | 1453 | lurk silk / horn chip / fibre, shells |
| III Cinderforged (30) | 1454 | 1455 | 1456 | lurk silk / fittings / horn chips |
| IV Galeborn (44) | 1457 | 1458 | 1459 | reel line / reel line / ward shards |
| V Tidewrought (50) | 1460 | 1461 | 1462 | sting thread / ballast plate / choir shells |
| VI Starhung (50, made at 58) | 1463 | 1464 | 1465 | oxblood line / oxblood line / thud lead |
| VII Daybright (50, made at 66) | 1489 | 1490 | 1491 | dust skein / jack's hammer / linen hem |

### Forged focuses

At the same Anvilwork levels, and like the bows they cost no blades ([MAGIC.md](MAGIC.md)).

| Tier (Combat) | Wisplamp | Spindle | Censer | Besides bars and hafts |
| --- | --- | --- | --- | --- |
| I (2 / 3 / 5) | 141 Fenlight Lamp | 142 Carder's Spindle | 143 Chandler's Censer | iron, fibre / fibre, shells / iron, glimmer dust |
| II Tempered (14) | 1466 | 1467 | 1468 | lurk silk / lurk silk / horn chip |
| III Cinderforged (30) | 1469 | 1470 | 1471 | lurk silk / lurk silk / fittings |
| IV Galeborn (44) | 1472 | 1473 | 1474 | reel line |
| V Tidewrought (50) | 1475 | 1476 | 1477 | sting thread / sting thread / ballast plate |
| VI Starhung (50, made at 58) | 1478 | 1479 | 1480 | oxblood line |
| VII Daybright (50, made at 66) | 1492 | 1493 | 1494 | douser's cone / bent pins / castor wheel |

## Economy

- The merchant buys raw and refined goods (materials) at `goods_sell_pct` (60%) of their value
  (gear and consumables keep 20%); Haggling's sell bonus applies as before, but he never pays
  more than `resale_cap_pct` (50%) of the cheapest way the seller could get the item from him:
  his own price, or making it from his goods at the best yield (`shop::resale_cap`). Selling
  him his own stock trains no Haggling, and buying something back takes back the XP its sale
  paid. `logic/exploits.rs` fails on any buy / sell / craft / salvage loop that mints coins
  or XP. Staples now include
  rootwood, mudskips, copper bars, herb paste and two recipe notes.
- Daily bounties gained **Gather** ("Mine 9 ore or crystal") and **Craft** ("Make 4 meals")
  notices; their XP goes to that skill.
- Gathering and crafting are also goals of the [daily and weekly challenges](CHALLENGES.md), which pay
  no XP.
- Enemy drops stay relevant: the new gear, coatings, bombs and relics need monster materials
  (horn chips, lurk silk, wingscales, bloom seeds, lantern cores...).
- Item tooltips (station screens) show "Where to find" once the item is in the compendium:
  nodes, enemies, stations, the merchant (`logic/prof/find.rs`).

## Balance (`cargo test -p coop-client balance_sim -- --nocapture`)

`balance.json` `sim`: `gather_50_hours` (15-25), `gather_travel_seconds`, `gather_gold_ratio`
(0.4-1.6), `buffed_ttk_min_seconds`, `buff_dps_mult_max`. Current numbers: a gathering skill
alone reaches 10 in ~0.6-0.9 h and 50 in 17-22 h (first level after 80-110 s); gathering and
selling earns 0.48-0.87x the coins per hour of fighting at the same level; the best meal +
coating multiply DPS by at most ~1.32 (ordinary fights stay >= 1.6 s, bosses ~170 s solo).

## Hooks for other systems

`Game::on_gathered(s, skill, item, count)`, `Game::on_caught(s, item)` and
`Game::on_crafted(recipe, skill, item, count)` in `nodes/game/professions.rs` are called once
per finished harvest / catch / batch (bounties count there); quests can listen there.

## Tests and test hooks

Unit tests: mini-game scoring and bots (every tier wins, mashing loses, a human-like player
with 40 ms timing error / 0.3 s reactions wins at every tier while a sloppy one scores worse:
`checks_are_fair_and_skill_expressive`), node respawn / rich /
gates / yields / XP, catches by level, buffs and caps, batch / fine / discovery / legacy
recipes, data lint (every material has a source and a sink, every recipe reachable, every item
made somewhere, zone placement), Total-level entitlements, pre-professions save migration.

Launch flags: `--prof-test` (solo: every node of the zone, then kitchen, still, forge, a focus
hit, eat / coat / learn / throw; logs `[prof] self-test ok`), `--prof-test=coop [--prof-feast]`,
`--prof-bot` (the bot plays any check), `--prof-shots=<dir>` (windowed screenshots).

## Sounds

`sfx/professions/` (ElevenLabs, prompts in `tools/audiogen/prompts.json`): pick strike on ore
and a ringing perfect, a crystal chime (seams), leaf snip (cuts), plant snapping shut (fragile
plants when hit), a reel click loop while reeling, line snap, splash (a catch), pry creak / jam
clunk, sizzle (kitchen and camp-fire batches), bubbling still, a positional camp-fire crackle
loop, bomb throw / pop.
