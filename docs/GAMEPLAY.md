# Gameplay

A player-facing overview of the game's systems, with pointers to the data files that define
them. Networking details are in [ARCHITECTURE.md](ARCHITECTURE.md), zones in
[LEVELS.md](LEVELS.md), skills in [SKILLS.md](SKILLS.md).

## World

A world of forty-seven tile-based zones across seven biomes: mossy ruins, crystal caverns, the
Cinderworks foundry, the Galewell, the Slackwater, the Plumbless and the Eaves. There is a hub town (Lanternrest) with a merchant and signposts, branching
paths, vertical shafts, secret walls and nooks, two boss arenas and a shortcut lift, plus
checkpoint shrines, waypoints, chests, gates and levers, spikes, steam vents, crumbling ledges,
conveyors, breakables and moving platforms.

- **Cinderworks** (act 3, past the Lantern Colossus; its arena's west door opens once it is
  down): an abandoned ember-lit foundry of seven zones: the Gate, the Slag Galleries, the
  Bellows Shaft (a shrine part-way up), the secret Ember Vault, the Crucible Hall, the Great Kiln (boss) and the Cinder
  Lift, a rest stop whose old lift is a shortcut back up to Lanternrest (its gate works from
  below only).
- **The Galewell** (act 4, down the Cinder Lift's old shaft): a pale, wind-scoured chasm of
  carved spires, rope bridges and prayer cloth under a cold sky-glow, seven zones: the Sighing
  Stair, the Windbreak Gallery (waypoint, shrine, camp-fire, Corra, the Sounding well), the Chime
  Spires (a vertical climb, a shrine at the top), the secret Hushed Reliquary, the Banner Bridges (spans over the
  chasm), the Breathing Hall (two room gates) and the Soughing Throat (boss). Its own movement:
  **gust lanes** (a pennant flutters for 0.9 s, then the wind shoves whoever is in the lane
  sideways for a moment; on the wall clock, like the vents; a dash cuts straight through) and
  **updrafts** (columns that lift you while you're in them; hold Down to sink out; some breathe on
  and off). Falling off a bridge is not death: the chasm floor has ledges and updrafts back up.
- **The Slackwater** (act 5, through the Soughing Throat's west door, which opens once the
  Soughmother is down): a sunless tidal sea of coral rock, salt crust and drowned lights, seven
  zones: the Weeping Steps (a shrine half-way), Lantern Quay (waypoint, shrine, camp-fire, Hesper Marl), the Tidelocks
  (a lock-shaft you ride up on the tide), Wreckers' Row (a shrine at the near end), the secret Pearl Cellar, the Bell Deeps
  and the False Harbour (boss). Its movement is **water**: basins rise and fall on the wall clock
  (a harbour bell rings 1.6 s before the tide turns). In deep water you float up to the surface,
  sink while holding Down and kick up with Jump; a jump from the surface is a full jump, so high
  water is a lift to ledges and low water opens the passages under it. Nobody drowns, water breaks
  a fall and refreshes the air dash, and foes ignore it.
- **The Plumbless** (act 6, through the False Harbour's west door, which opens once the Falselight is
  down): streets and stairs hung over an open dusk with no floor, seven zones: the Loose Stair, Riggers' Rest
  (waypoint, shrine, camp-fire, Edda Trice), Upside Row, the Slack Lines, the secret Assay, the Long Plumb and the Great Balance
  (boss). Its movement is **weight**: in a light hollow a jump rises 7.9 tiles and you fall slowly, in a heavy one 2
  tiles; some turn from one to the other on the wall clock, with a chime 1.6 s before ([LEVELS.md](LEVELS.md)).
- **The Eaves** (act 7, through the Great Balance's far door, which opens once the Counterpoise is down): the loft that the
  Underways hang from, bright, dusty and full of sheeted furniture, seven zones: the Long Rope, the Landing (waypoint, shrine, camp-fire, Nan
  Tallow), the Covered Rooms, the Rafter Walk, the secret Lumber Room, the Clock Case and the Last Shutter (boss). Its
  movement is **daylight on dust**: dust bears you as a ledge only where a light falls on it. Shafts of daylight open and shut by the shared
  clock or sweep to and fro; wakelamps burn while a player is beside them and for some seconds after, so alone one touches the lamp and
  runs, and with friends one holds it for the others. Ledges crumble at the edges 1.6 s before they go ([LEVELS.md](LEVELS.md)).
- **Hazards**: steam vents (hiss, then a scalding column; on the wall clock, so every player
  sees the same cycle), crumbling ledges (give way under whoever stands on them, for everyone
  in the zone; re-form a few seconds later) and conveyor belts.
- **Side areas**: Ivy Cistern (ruins) off the Sunken Belfry and Geode Hollow (crystal) under
  the Echoing Pools. Secret walls: walk into the rock and it turns see-through.
- **Waypoints**: brass beacons. Touching one lights it for your character (saved) and makes it
  a checkpoint. Press Up at a waypoint to rest, fast-travel to any lit waypoint (world map
  behind the list), or travel straight to a party member in another zone (you land next to
  them). Lanternrest's beacon is always lit.
- **The fallen stay down until someone rests.** A cleared room stays cleared while you explore,
  backtrack, change zones, leave the zone empty or die. Choosing **Rest** at a shrine or
  waypoint brings every fallen regular enemy in the world back, for everyone. Alone in a zone
  you get them all at once; where other players are, only those off everyone's screen return
  right away, the others once nobody can see the spot (or when the zone has emptied). Beaten
  bosses follow their own rule: 30 s later they wait in their arena again, asleep until someone
  walks in. A new session (solo, or a world everyone had left) starts with everyone standing.
- **Resting takes about a second**: you sit down, the shrine's light swells, a bell sounds, the
  screen dims and returns while health and kindle fill up (kindle once a minute at
  most). Opening the shrine's menu no longer
  heals; resting does. It isn't a way out of a fight: not within 4 s of dealing or taking a blow,
  and nothing protects you while you sit; a blow ends the refill where it is. Nothing holds you
  either: move and you are up. Friends nearby see and hear it; everyone else in the world hears a
  distant bell and reads who rested, which is also their warning.
- When a quest or bounty wants more of a kind and the last one here is down, a message says that
  resting brings them back, and the quest tracker's line keeps saying it. (One shut in behind a gate
  doesn't count as standing.)
- **Dangerous ground**: arriving where the foes are more than 8 levels above your Combat level (foes past level 50 count as 50: nobody trains further), a red
  line says so, once a session for each zone; the Party window says it before you travel there, and the world map, the waypoint's list and the quest log
  name the level of every place's foes ("Hollow Drop 14", with a "!" that far above you).
- **Zone memory**: an empty zone is remembered (the server keeps it with the world, a solo
  game for the session), so the next player in continues from it: the wounded stay
  wounded, the dead stay dead, gates and levers stay open.

## RPG layer

- **Skills**: everything you do trains one of 30 skills, each levelling 1-50 with its own tree.
  **Combat level** (weapon, Barkhide, Emberlore) drives enemy and loot scaling and what others
  see; **Total level** (the sum) unlocks relic slots. Character menu -> Skills. Full details in
  [SKILLS.md](SKILLS.md).
- **Stats**: Max HP, Attack, Defence, Move speed, Crit chance, Dash cooldown, from gear and
  skill trees (no automatic growth). How gear adds up: [Gear stats](#gear-stats).
- **Weapons** come in 8 melee classes (short blade, long blade, hammer, spear, dagger, axe, staff,
  scythe) that change hitbox reach, swing speed, damage and knockback, 3 ranged ones (bow,
  arbalest, sling: [RANGED.md](RANGED.md)) and 3 focuses that cast (wisplamp, spindle, censer:
  [MAGIC.md](MAGIC.md)). Wick gives everyone one training
  weapon of their choice after the first quest ([QUESTS.md](QUESTS.md#wicks-training-rack)), Pell sells
  every class from level 1 (they sell back for a coin or two and salvage into one scrap bundle); all classes drop, are forged in six tiers and train a skill of their own.
- **Loot** is rolled per player (instanced): kills and treasure chests pop out coins, gear,
  tonics and materials that are pulled in by a magnet. Rarity (common to epic) decides how many
  rolled affixes an item gets and how strong they are. Nothing is auto-equipped. The item
  catalogue is `crates/client/src/logic/items.rs`.
- **Kill XP** goes to the skills you used in that fight (weapon by damage dealt, Emberlore for
  ability damage, Barkhide if you were hurt, Kinship for assists); allies in the zone get a
  share in the skills they used recently.
- **Loot left lying** goes into the bag when its owner leaves the area, by an exit, fast travel, to a friend, after a death, out of a trial or a
  rematch, or when the session ends (`Game::bring_along`, in `enter_zone`, `end_session` and `exit_tree`; smoke stage `loot-along`), with one
  line in the feed; friends hear of each rare find, as when it is picked up. It lay only in the memory of that client, so a crash loses it and can't double it. Coins lost at a death are left out.
- **Death** drops 10% of carried coins where you fell (go back for them: they wait, also over a restart; smoke stage `fallen-coins`); you respawn at the
  last checkpoint shrine.
- **Looks never cost stats**: the wardrobe can show any part you own (or hide a slot) whatever
  you wear, and hair, face, skin and dyes can be changed any time. Other players see changes
  live.

Professions (gathering nodes, skill checks, kitchen / still / camp-fire, recipes): see
[PROFESSIONS.md](PROFESSIONS.md).

## Economy and long-term goals

The hub has four stations; walk up to one and press Up. All screens are list + details,
keyboard and gamepad navigable (Esc / B backs out), and pause the game only in solo.

- **Pell's Wares** (merchant): staples (tonics, basic materials) always in stock; 8 rotating
  pieces of gear rolled from the world code + the day (on the server's clock online), so friends
  in the same world see the same stock (base item and item level adapt to each viewer's level);
  sell anything (a share of its value, by rarity and item level); buy back the last 6 things you
  sold at the price you got. **Cosmetics**: 28 merchant dyes and every gear look as an
  appearance-only unlock, shared by all your characters (86 dyes in total; the rest come from
  forge recipes, compendium milestones, quests and the glint shelf).
- **Forge**: data-driven recipes (`crates/client/data/recipes.json`: brews, refined materials,
  gear made at your level, gem dyes); **upgrade** gear +1 to +10 (each +1 raises the item level;
  coins + tier ore, rising cost); **reroll** one affix into a different stat; **salvage** gear
  into scrap, ore and resonant embers (rare and above asks to confirm).
- **Stash**: storage chest + coin vault shared by all characters of a profile directory
  (`user://characters.account.json`). A stack goes in or out
  whole, by half or one by one; *Materials you already store* puts away all the materials the
  stash holds some of.
- **No limits**: bag and stash grow as needed (`logic/inventory.rs`: whole rows of 8, with at least 8 free
  slots behind the last thing, never fewer than 32) and shrink again. Bag, stash and friends' chest are
  shown by kind, rarity, level, value, name or newest first (the button of the order in use turns it
  round), and all of it or one kind of thing. Sorting merges stacks. Each page keeps its order
  (`settings.json`, `lists`); what it shows starts on "All" each time the game does. "Newest" goes by `got`, a number each thing gets when it comes into the bag
  or the stash; what older versions saved has none and counts as old.
- **Market** and **friends' chest**: the players of a world sell to each other and share a chest, also
  while they are away; the server keeps both ([MARKET.md](MARKET.md)).
- **Bounty board**: three daily notices (defeat N of a kind, party kills count; bring N of a
  material; open N chests; gather; craft), seeded like the shop; up to 3 active; rewards coins,
  XP and a material. Hunts are only posted for foes that live in zones this character has
  visited (at least two of the kind there); the notice names up to three of those places. Before
  the first road out of town the notice says that instead. Whoever has been everywhere gets the
  plain draw; a bounty already taken stays as it was. Its other
  tabs are the [daily and weekly challenges](CHALLENGES.md) and the glint shelf.
- **Compendium** (character menu -> Compendium): companions met, items found, gear looks and dyes, zones found, the
  [bestiary](BESTIARY.md) with a page for every foe, milestones with permanent rewards (dyes, titles, coins) and
  **titles** (pick one on the character sheet; they show under your nameplate).
- **Challenges** (character menu -> Challenges, or the Bounty Board): three small goals a day and three
  bigger ones a week, picked to suit the character, for coins, a material and glints, which buy looks:
  [CHALLENGES.md](CHALLENGES.md).
- **Deeds** (character menu -> Deeds): 80 things worth doing, some in steps, some shuttered until done, for looks,
  dyes, titles and a little coin, once per account: [DEEDS.md](DEEDS.md).
- **Materials** drop by enemy kind (`enemies.json` ids, with tables for every kind including
  those not yet in the game), by zone biome, plus rare gems; zone levels scale kill XP and loot
  level.
- **Balance** lives in `crates/client/data/balance.json` (prices, sell share, upgrade / reroll /
  salvage costs, zone levels, drop tables, bounty rewards); skill curves and XP rates are in
  `godot/data/skills.json`. The balance simulation is described in
  [DEVELOPMENT.md](DEVELOPMENT.md#tests).

### Coins in and out

`cargo test -p coop-client --lib coins_in_and_out -- --nocapture` prints this from the real loot rolls and prices, and fails
if, from level 10 on, the challenges of a day come near half an hour of play or one first win pays more than an hour of it. An hour is 180
ordinary foes, the pilot's pace with walking and resting, drops sold to Pell. Trial: a first S rank.

| Level | In: an hour's foes | the day's three bounties | the day's challenges | a mini-boss: first / again | a rare foe | trial | Out: tonic | uncommon piece | rare piece | one piece to +10 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 1 | 3575 | 174 | 94 | 68 / 33 | 26 | 36 | 12 | 121 | 215 | 2552 |
| 5 | 4581 | 342 | 186 | 201 / 76 | 51 | 78 | 15 | 247 | 440 | 3517 |
| 10 | 6922 | 552 | 300 | 373 / 112 | 80 | 130 | 20 | 405 | 720 | 4653 |
| 24 | 13466 | 1140 | 619 | 854 / 231 | 194 | 276 | 34 | 845 | 1503 | 9674 |
| 40 | 21540 | 1812 | 984 | 1412 / 354 | 271 | 442 | 49 | 1350 | 2400 | 13901 |
| 50 | 26982 | 3432 | 1863 | 1743 / 452 | 348 | 546 | 59 | 1665 | 2960 | 19641 |
| 64 | 34531 | 3432 | 1863 | 2224 / 383 | 435 | 692 | 59 | 2105 | 3743 | 23749 |

So everything the calendar and the new foes pay is a bonus of 5 to 20 % on an evening's play, and the forge
takes what is earned: a full set of six pieces to +10 is four to five hours. The market asks 80 % of a thing's worth, between what Pell
gives (20 % for gear, 60 % for goods) and what he asks, so a sale helps both sides at every level.

## Afterlit bosses

A boss that was beaten once can be fought as its hall remembers it, with other moves and a changed body, by opening the afterlight
before its gate. Names, moves, rewards and rules: [REMATCHES.md](REMATCHES.md).

## Mini-bosses and rare foes

Every story zone where one fights has a named mini-boss, asleep off the way: it never starts a fight, and whoever leaves is let go. Its first win brings each
character a reward that comes from nowhere else (a relic, a piece of gear with a small effect of its own, or a title); after
a rest it is back, for an elite's loot. The map marks the ones met, ticked once beaten. Now and then one of a zone's ordinary foes is a *rare* one that
runs, hides or calls for help; the first of each kind gives the account a dye, something for companions to wear or a title.
All of them have a page in the [bestiary](BESTIARY.md), with a hint until found. Names, moves and rules: [MINIBOSSES.md](MINIBOSSES.md).

## Named gear

29 pieces with a name, one effect each and a look of their own, five sets among them, each from one known source
(a boss, a mini-boss, a rare foe, a zone's foes, the trials, the Sounding). Every player rolls for themselves, bad luck
has an end, and the compendium's page "Named" says what one knows of each. The list, odds and rules:
[NAMED_GEAR.md](NAMED_GEAR.md). They are a step sideways from the forge, not up.

## Gear stats

A piece of gear gives **base x rarity x level curve + affixes** (`Item::stats`,
`logic/items.rs`):

- **Base** is the item's table; `ItemDef::base_level` says which item level it is written for: 1
  for looted gear (`ITEM_DB`), the level it is worn at for forged gear (`req` in
  `godot/data/professions.json`), or the level it is made at where that is higher (`level`: Starhung,
  worn at 50, made at 58; Daybright at 66; `ItemDef::made_at`).
- **Level curve**: 1 + 6% per item level, *relative to the base level*: `(100 + 6 x (ilvl - 1)) /
  (100 + 6 x (base_level - 1))`. So a level counts once. A forged piece gives exactly its table
  at its own level; new gear (weapons too) should follow the same rule.
- **Rarity**: x1, 1.1, 1.2, 1.35, 1.5 (common to legendary). **Affixes** are stored as rolled
  (+25% of the level-1 roll per item level; upgrades don't change them). An **upgrade** (+1 to
  +10) is one item level.
- **Defence** takes `def / (def + 20)` off a hit up to 10 Defence (a third); beyond that each
  point is worth less, towards a ceiling of 60% (20: 45%, 40: 52%, 70: 56%, 120: 57%)
  (`stats::mitigation`). A guard's shell gains a point of absorption per point of Defence up to
  10, then at most 10 more.

**Forged gear against typical gear** (`balance_model::TYPICAL_SET`: uncommon, short blade, helm,
coat, boots; a forged set adds its cape). Short blade, average of 24 affix rolls, the zone of
that level; "best loot" is the strongest looted uncommon piece of every slot, "best" is every forged piece Epic, +10, with a trinket. Before = item levels counted twice
and Defence without a ceiling.

| Level | Set | Kill (s) before | after | Hits to die before | after | Damage x typical before | after | Hits x typical before | after |
|---|---|---|---|---|---|---|---|---|---|
| 5 | typical | 3.3 | 3.3 | 8.6 | 8.6 | 1.00 | 1.00 | 1.00 | 1.00 |
| 15 | typical | 3.0 | 3.0 | 10.2 | 10.2 | 1.00 | 1.00 | 1.00 | 1.00 |
| 15 | best loot | 1.7 | 1.7 | 35.1 | 22.5 | 1.71 | 1.71 | 3.44 | 2.20 |
| 15 | Tempered | 2.0 | 2.0 | 50.2 | 24.2 | 1.47 | 1.47 | 4.91 | 2.37 |
| 15 | Tempered, best | 0.8 | 1.0 | 124.0 | 38.4 | 3.52 | 2.99 | 12.15 | 3.76 |
| 30 | typical | 2.8 | 2.8 | 10.6 | 10.3 | 1.00 | 1.00 | 1.00 | 1.00 |
| 30 | best loot | 1.8 | 1.8 | 39.2 | 21.0 | 1.54 | 1.54 | 3.71 | 2.04 |
| 30 | Tempered | 2.0 | 1.8 | 55.7 | 22.6 | 1.42 | 1.58 | 5.27 | 2.19 |
| 30 | Tempered, best | 0.9 | 1.0 | 134.6 | 31.7 | 3.19 | 2.90 | 12.74 | 3.08 |
| 30 | Cinderforged | 1.1 | 1.7 | 96.3 | 23.5 | 2.63 | 1.66 | 9.11 | 2.29 |
| 30 | Cinderforged, best | 0.6 | 0.9 | 187.2 | 32.2 | 4.46 | 3.14 | 17.71 | 3.13 |
| 45 | typical | 2.7 | 2.7 | 8.6 | 7.8 | 1.00 | 1.00 | 1.00 | 1.00 |
| 45 | best loot | 1.7 | 1.7 | 34.0 | 14.8 | 1.59 | 1.59 | 3.97 | 1.90 |
| 45 | Tempered | 1.9 | 1.7 | 49.5 | 16.4 | 1.42 | 1.56 | 5.77 | 2.11 |
| 45 | Tempered, best | 0.8 | 0.9 | 127.6 | 23.4 | 3.22 | 2.92 | 14.88 | 2.99 |
| 45 | Cinderforged | 1.0 | 1.6 | 91.8 | 17.0 | 2.71 | 1.68 | 10.71 | 2.17 |
| 45 | Cinderforged, best | 0.6 | 0.8 | 176.5 | 23.8 | 4.43 | 3.18 | 20.59 | 3.04 |
| 45 | Galeborn | 0.9 | 1.5 | 130.2 | 17.7 | 3.03 | 1.78 | 15.19 | 2.27 |
| 45 | Galeborn, best | 0.6 | 0.8 | 256.5 | 24.8 | 4.66 | 3.26 | 29.92 | 3.17 |
| 55 | typical | 3.5 | 3.5 | 7.2 | 6.4 | 1.00 | 1.00 | 1.00 | 1.00 |
| 55 | best loot | 2.2 | 2.2 | 32.7 | 12.8 | 1.62 | 1.62 | 4.57 | 1.99 |
| 55 | Tempered | 2.4 | 2.2 | 47.8 | 14.4 | 1.46 | 1.63 | 6.68 | 2.25 |
| 55 | Tempered, best | 1.1 | 1.2 | 127.9 | 20.6 | 3.30 | 3.03 | 17.89 | 3.22 |
| 55 | Cinderforged | 1.2 | 2.0 | 91.6 | 14.8 | 2.88 | 1.74 | 12.80 | 2.31 |
| 55 | Cinderforged, best | 0.8 | 1.1 | 174.4 | 21.0 | 4.57 | 3.22 | 24.39 | 3.28 |
| 55 | Galeborn | 1.1 | 1.9 | 130.8 | 15.5 | 3.16 | 1.88 | 18.29 | 2.42 |
| 55 | Galeborn, best | 0.7 | 1.1 | 245.3 | 21.9 | 4.80 | 3.35 | 34.30 | 3.41 |
| 55 | Tidewrought | 1.0 | 1.8 | 158.5 | 16.1 | 3.58 | 1.94 | 22.17 | 2.51 |
| 55 | Tidewrought, best | 0.7 | 1.0 | 291.7 | 22.8 | 5.39 | 3.46 | 40.79 | 3.56 |
| 60 | typical | - | 3.5 | - | 6.7 | - | 1.00 | - | 1.00 |
| 60 | best loot | - | 2.1 | - | 13.5 | - | 1.68 | - | 2.01 |
| 60 | Tempered | - | 2.4 | - | 13.8 | - | 1.45 | - | 2.05 |
| 60 | Tempered, best | - | 1.3 | - | 19.8 | - | 2.80 | - | 2.95 |
| 60 | Cinderforged | - | 2.2 | - | 14.2 | - | 1.59 | - | 2.11 |
| 60 | Cinderforged, best | - | 1.2 | - | 20.1 | - | 3.01 | - | 2.99 |
| 60 | Galeborn | - | 2.1 | - | 14.7 | - | 1.70 | - | 2.19 |
| 60 | Galeborn, best | - | 1.1 | - | 20.8 | - | 3.08 | - | 3.10 |
| 60 | Tidewrought | - | 2.0 | - | 15.4 | - | 1.77 | - | 2.30 |
| 60 | Tidewrought, best | - | 1.1 | - | 21.5 | - | 3.17 | - | 3.21 |
| 60 | Starhung | - | 1.8 | - | 17.0 | - | 1.96 | - | 2.53 |
| 60 | Starhung, best | - | 1.0 | - | 23.6 | - | 3.46 | - | 3.52 |
| 65 | typical | - | 4.0 | - | 6.4 | - | 1.00 | - | 1.00 |
| 65 | best loot | - | 2.3 | - | 13.1 | - | 1.71 | - | 2.06 |
| 65 | Tempered | - | 2.9 | - | 12.7 | - | 1.39 | - | 2.00 |
| 65 | Tempered, best | - | 1.5 | - | 18.2 | - | 2.67 | - | 2.87 |
| 65 | Cinderforged | - | 2.6 | - | 13.2 | - | 1.52 | - | 2.07 |
| 65 | Cinderforged, best | - | 1.4 | - | 18.5 | - | 2.87 | - | 2.92 |
| 65 | Galeborn | - | 2.5 | - | 13.6 | - | 1.62 | - | 2.15 |
| 65 | Galeborn, best | - | 1.4 | - | 19.3 | - | 2.94 | - | 3.04 |
| 65 | Tidewrought | - | 2.4 | - | 14.3 | - | 1.69 | - | 2.25 |
| 65 | Tidewrought, best | - | 1.3 | - | 20.0 | - | 3.03 | - | 3.15 |
| 65 | Starhung | - | 2.1 | - | 15.7 | - | 1.87 | - | 2.46 |
| 65 | Starhung, best | - | 1.2 | - | 22.1 | - | 3.30 | - | 3.48 |
| 68 | typical | - | 4.2 | - | 6.2 | - | 1.00 | - | 1.00 |
| 68 | best loot | - | 2.4 | - | 12.9 | - | 1.71 | - | 2.07 |
| 68 | Tempered | - | 3.0 | - | 12.3 | - | 1.39 | - | 1.98 |
| 68 | Tempered, best | - | 1.6 | - | 17.6 | - | 2.67 | - | 2.84 |
| 68 | Cinderforged | - | 2.8 | - | 12.7 | - | 1.52 | - | 2.04 |
| 68 | Cinderforged, best | - | 1.5 | - | 17.9 | - | 2.86 | - | 2.88 |
| 68 | Galeborn | - | 2.6 | - | 13.2 | - | 1.62 | - | 2.12 |
| 68 | Galeborn, best | - | 1.4 | - | 18.6 | - | 2.93 | - | 2.99 |
| 68 | Tidewrought | - | 2.5 | - | 13.8 | - | 1.68 | - | 2.22 |
| 68 | Tidewrought, best | - | 1.4 | - | 19.3 | - | 3.02 | - | 3.10 |
| 68 | Starhung | - | 2.2 | - | 15.2 | - | 1.87 | - | 2.44 |
| 68 | Starhung, best | - | 1.3 | - | 21.2 | - | 3.29 | - | 3.41 |
| 68 | Daybright | - | 2.1 | - | 16.2 | - | 1.99 | - | 2.61 |
| 68 | Daybright, best | - | 1.2 | - | 23.0 | - | 3.51 | - | 3.69 |
| 72 | typical | - | 4.3 | - | 6.0 | - | 1.00 | - | 1.00 |
| 72 | best loot | - | 2.4 | - | 12.6 | - | 1.75 | - | 2.09 |
| 72 | Tempered | - | 3.2 | - | 11.6 | - | 1.35 | - | 1.93 |
| 72 | Tempered, best | - | 1.7 | - | 16.7 | - | 2.59 | - | 2.77 |
| 72 | Cinderforged | - | 2.9 | - | 12.0 | - | 1.47 | - | 2.00 |
| 72 | Cinderforged, best | - | 1.5 | - | 17.0 | - | 2.78 | - | 2.83 |
| 72 | Galeborn | - | 2.7 | - | 12.4 | - | 1.57 | - | 2.07 |
| 72 | Galeborn, best | - | 1.5 | - | 17.6 | - | 2.85 | - | 2.93 |
| 72 | Tidewrought | - | 2.6 | - | 13.0 | - | 1.63 | - | 2.16 |
| 72 | Tidewrought, best | - | 1.5 | - | 18.2 | - | 2.94 | - | 3.03 |
| 72 | Starhung | - | 2.4 | - | 14.2 | - | 1.82 | - | 2.37 |
| 72 | Starhung, best | - | 1.3 | - | 20.0 | - | 3.20 | - | 3.33 |
| 72 | Daybright | - | 2.2 | - | 15.3 | - | 1.94 | - | 2.55 |
| 72 | Daybright, best | - | 1.3 | - | 21.7 | - | 3.41 | - | 3.61 |

Levels 60 and up came later (no "before"): there a forged set counts as new, tiers II to V at item level 50 (the most a
Combat level makes), Starhung at 58, Daybright at 66, "best" ten levels over that.

`forged_gear_is_strong_not_invincible` (`logic/balance_sim.rs`) holds every tier, weapon class
and level to it: a current tier kills 1.35-2 times as fast as typical gear of the level and
class and takes 1.8-2.6 times as many hits (2.65 above level 66), each tier beats the last, and the best a forge can
make stays under 4.3 and 4.8 times; `forged_tables_hold_the_stats_of_their_level` holds the
tables to the rule.

## Abilities, relics and statuses

- **Kindle** (the second resource, a warm orange meter) fills when your hits land (more for
  charged heavies, crits and pogos) and is spent on abilities and **Hearthmend**: kneel for
  1.1 s and draw warmth from it (heals a third of your Max HP; it roots you, and taking damage
  or being staggered breaks it).
- **Abilities** (`godot/data/abilities.json`, 14; the Galewell's Lorestones: Gale Lance (a far
  piercing wind spear that staggers), Sough Vortex (a lingering whirl that cuts and chills),
  Updraft Whirl (a long spinning cut you hang in)): Cinder Bolt (burning bolt), Rootquake
  (staggering ground burst; plunges first in the air), Wisp Step (blink with i-frames), Gyre Cut
  (spinning cut, hangs in the air), Barkward (a shell that blunts the next hit), Lantern Pulse
  (heals you and nearby allies), Moonhook (returning blade), Glare Lure (a decoy lantern enemies
  chase, bursts at the end), Quickening Chime (party haste), Rime Thistle (chilling burst),
  Spore Veil (poison cloud). Each has a kindle cost, a cooldown, a telegraph and scales with
  your stats (damage with Attack, heals with Max HP, shells with Defence, cooldowns with the
  Dash stat). Three go on the **ability bar** (character menu -> Kit). They come from skill trees
  (Emberlore: Cinder Bolt, Barkward, Wisp Step, Rootquake, Glare Lure; Tending: Lantern Pulse;
  Kinship: Quickening Chime) and from **Lorestones** (elites, bosses, chests, Pell's Wares, the
  forge).
- **Weapon classes** each have their own swing feel (reach, speed, knockback, combo length 1-4
  with a stronger finisher), attack animations of their own ([ASSETS.md](ASSETS.md#weapon-moves)) and a **class special** on the charged heavy swing: Riposte Flurry
  (short blade), Crescent Wave (long blade), Earthsplitter shockwaves (hammer), Lunge (spear),
  Venomed Edge (dagger), Cleaving Whirl (axe), Ember Burst (staff), Reaping Arc lifesteal
  (scythe).
- **Ranged weapons** shoot from a small quiver that refills by itself; the last shot of one that
  was full is the finisher (so: volley, move, volley). Bow: light arrows, better in the air or out of a dash, a dash hands one back; full
  draw **Fantail** (three at once). Arbalest: one heavy bolt, better from afar, cranked faster
  standing still; full draw **Throughbolt** (pierces, staggers). Sling: stones that skip off walls
  and floors, harder each time, and come back if they skipped before they hit; full draw
  **Shatterstone** (bursts). They kill about as fast as melee weapons; a boss's thick
  hide takes only part of a shot; nothing bounces you off a down-shot.
- **Focuses** cast, and casting makes them glow: from 60 on every cast does more, at 100 the focus goes dark for
  two seconds, and the special pours the glow out, stronger the more there was. Wisplamp: hold and
  steer a wisp through foes; let go in the gold, **Wispburst**. Spindle: needles tie knots, knotted foes feel each other's needles;
  **Drawtight** pulls them together. Censer: coals leave burning ground; **Flare-up** sets it all off.
  Foes they hit are **limned**: the next blow that isn't a focus's (a friend's, or any ability) does 60 % more and cools the
  caster. Details: [MAGIC.md](MAGIC.md).
- **Relics** (`godot/data/relics.json`; the Galewell's six: Stormcrest Quill (a second air
  dash and +30% airborne damage for less Max HP), Soughing Gill (kindle while airborne), Galeglass
  Lens (gusts and inhales barely move you), Cairn Heart (Defence and thorns, slower), Shrike Talon
  (haste after kills, harder crits), Lantern-Line Knot (a co-op aura of Defence and regen, fast
  revives); the Slackwater's six: Tide Gauge (far more damage in deep water, haste after a dash),
  Drowned Wick (harder hits when nearly out, crits heal), Barnacle Heart (Defence and shells that
  regrow, a slower dash), Ferryman's Coin (survive a lethal blow, more coins), Choir Pearl
  (stronger healing and a co-op regen aura), Falselight Shard (stronger abilities and more kindle
  for less Defence); the Plumbless' six: Plumb Bob (far more damage while light in a hollow or falling fast in a heavy one),
  Loose Thread (hollows and Lodehulks hardly weigh you down), Lead Heart (Defence and shove, slower), Star-Glass
  Loupe (more gems, materials and gear), Even Scale (a little of everything), Eye of the Counterpoise (harder hits when nearly
  out, shells, a lethal-blow save); the Eaves' six: Wake Taper (far more damage while you stand in a light), Dust Cloth (what
  foes leave on you wears off in half the time), Pin Cushion (thorns), Bellman's Beat (every 4 s it taps, with the
  quarterjacks: what you strike from 0.3 s before to 0.4 s after does 60 % more), Landing Light (a co-op aura of Defence, fast
  and strong revives), Night-Light (shells, stronger Hearthmend, more damage in a light)): passive equippables in relic slots that grow with
  Total level (1 at the start, 5 at Total 240): more kindle per hit, a second air dash,
  full-health waves, thorns, coin magnet, longer i-frames, crit heals, airborne damage, faster
  revives, on-hit burn / chill / poison, shells, a lethal-blow save and more. Copies stack per
  the relic's rule (unique / add / diminishing); some pairs exclude each other. They drop from
  elites, bosses and chests; some are sold by Pell or forged.
- **Statuses** (`godot/data/statuses.json`): burn, chill (slow), poison (stacks), stagger,
  shielded, haste, on players and enemies, with icons over heads and on the HUD. Some enemy
  attacks inflict them (spitter globs poison, colossus orbs burn, shockwaves stagger).
- **Movement unlocks**: wall jump and double jump (Vaulting tree, or Mossgrip Claws / Updraft
  Plume from bosses), saved per character.

## Enemies and bosses

- **Roster** (`godot/data/enemies.json`, AI in `crates/sim/src/enemy_ai/`):
  - Shellgrub: crawler; patrols, chases, telegraphed lunge.
  - Gloam Moth: hovers, locks on and dives, rises back slowly.
  - Bloomspitter: rooted, lobs a glob onto where you stood (jump it, step out or slash it down).
  - Stonehorn: winds up and charges with heavy knockback; into a wall it stuns itself and takes
    extra damage.
  - Driplurk: hides on ceilings with a faint rim glow, drops when you pass below, pounces,
    climbs back.
  - Anvilback (Cinderworks): a slow shield-bearer whose slab turns aside side hits from the
    front; get behind it or strike from above or below. Telegraphed bash, guard down while it
    recovers.
  - Slagworm (Cinderworks): swims under the floor where it can't be hit, surfaces under you
    after a rumbling telegraph, then lies exposed.
  - Cinderpot (Cinderworks): a walking kiln that keeps its distance and lobs a spread of ember
    bombs.
  - Sparkmites (Cinderworks): tiny swarms that circle you and dart in one by one.
  - Galeshrike (Galewell): glides high, out of easy reach; the moment you're airborne it
    swings out and rakes flat across your height (a red line marks it). Grounded players draw
    only an occasional lazy rake; it labours back up afterwards (the window to hit it).
  - Reelhook (Galewell): throws a barbed hook (a line telegraphs it; slash the hook down) that
    reels you in, then snaps at whoever it dragged close. Dash out of the pull or hit it first.
  - Cairnwarden (Galewell): a stone ward-bearer that comes in pairs. Its ward turns side hits
    from the front; while its partner stands close their wards link (a pale ring) and turn side
    hits from behind too. Part them, go over their heads, or punish the opening after a shove
    (a wall of wind that rolls along the floor and pushes hard).
  - Hushpiper (Galewell): keeps its distance and plays to call hushmotes out of the dark
    (dormant minions placed beside it; one more per two extra players); cornered, it hushes (a
    burst around it). Silence the piper first.
  - Wicklure (Slackwater): looks like a harbour lantern until you are near; its flame gutters
    white, then the neck snaps forward low and long. It lies stretched out afterwards: hit it then.
  - Ballastback (Slackwater): tucks into its shell and rolls, ricocheting off walls; blades glance
    off the rolling shell, but a down-slash stops it. It ends dizzy on its back (extra damage).
  - Knelljelly (Slackwater): drifts after you, swells and brightens, then tolls: a ring bursts
    around it. Step out of reach, then hit it while it hangs limp.
  - Inkcuttle (Slackwater): spits a burst of three ink bolts from range; come close or hit it and
    it jets away, leaving a chilling ink cloud where it was.
  - Drowned Oarsman (Slackwater): a duellist with two clearly posed swings: a low sweep (jump it)
    and an overhead smash with a short ground wave (step back or dash through). After two it leans
    on the oar.
  - Brinechoir (Slackwater): keeps behind its allies and chants; any hit breaks the chant, an
    unbroken one mends every other foe nearby. Kill it first.
  - The Ferrymaster (Slackwater): the elite oarsman of the Pearl Cellar; also throws his ferry
    lamp (strike it down or deflect it).
  - Thudkin (Plumbless): a plumb-bob on two stone feet. Squats, marks a spot and springs onto it in
    an arc; a short thud wave leaves both ways. Off the mark, over the wave, then hit it while it is
    stuck in the floor (harmless, a little extra damage).
  - Glintwing (Plumbless): hangs high and looks at the *farthest* player it can see: a thin line
    follows them, stands still, then one fast star-bolt (strike it back). It never shoots anyone
    within 88 px; spent, it sinks to head height.
  - Lacuna (Plumbless): a person-shaped hole. From afar it folds away (a hit before it is gone keeps
    it here) and a ring shows where it steps out beside you; one posed cut, then it stands open.
  - Lintelhob (Plumbless): a keystone on its back turns slashes from behind, down-slashes and lobbed
    shots. Its face is soft, and that is where it butts; then the stone has slipped, open all round.
  - Lodehulk (Plumbless): within 60 px of it you are heavy (short jumps, slow feet). It raises both
    fists, a circle shows how far, then a burst 64 px round, in the air too: hit and step out.
  - Splicer (Plumbless): hides behind its friends and ties a red thread to the nearest: hits on that
    foe do 30 %. Any hit on the splicer, or 180 px between them, snaps it and leaves it tangled.
  - The Assayer (Plumbless): the elite lacuna of the Assay: steps twice, and slings a weight
    (strike it down).
  - Dustkin (Eaves): a ball of fluff. Loose, a blow does 40 %; it gathers itself to tumble at you, and from
    then until it has shaken loose, or while it is in a light, it takes everything.
  - Douser (Eaves): caps the wakelamps nobody minds (one blow frees them), else hops up and drops its cone on a marked spot.
  - Swathe (Eaves): looks like sheeted furniture until somebody is near. Billows up, comes down wide, then lies open.
  - Castor (Eaves): a footstool on wheels: charges, comes back off the wall twice, each time slower, then tips over. Jump
    it, or tip it with a down-slash.
  - Pincushion (Eaves): two blows within a second and all its pins fly, over the head of whoever steps back. Then it is bare: extra damage.
  - Quarterjack (Eaves): a clock's bellman. All of them strike together every four seconds on the shared clock: out from under the
    hammer, over the ring.
- Every attack is telegraphed (red pulse + warning mark, at least 0.35 s) with fixed timings;
  down-slash pogo works on all of them.
- **Shot from afar** (bow, arbalest, sling, or cast at with a focus) a foe is roused: walkers come running, Shellgrubs and
  Driplurks spring up to a ledge, spitters, Cinderpots, Inkcuttles and the Ferrymaster answer at
  two to three times their range. Who can't get to you backs off behind a pale ward (far shots do a
  quarter) and tries again. Shots flatter than 45 degrees ring off an Anvilback's slab, lobbed stones
  drop over it; a folded Wicklure's glass and a rolling Ballastback turn every far shot. Bosses that
  are only shot at from high ledges pick the attacks that get there; asleep they can't be hit.
  Details and numbers: [RANGED.md](RANGED.md), "Foes at range".
- **The Soughmother** (the Soughing Throat, the Galewell): a vast wind-ray that glides above
  the floor, just in reach of a jump and an up-slash (the throat's two updrafts carry you up to
  her). Swoop (a dipping sweep marked by a line; from phase 2 she comes round for a second pass
  with its own line), Lances (a wind-lance marked on every player, more per phase; from phase 2 a
  second volley marked where you are by then), Inhale (she sinks low and pulls every player
  toward her mouth, each client pulling its own player from her replicated state; her gills open
  and she takes extra damage while she inhales; from phase 2 the draught also drags a marked gust
  wave in along the floor from each side; it ends with a gust wave both ways), Squall (she rears
  up over you, marks the floor beneath her in red and drops on it, then beats gust waves along the
  floor, both ways from phase 2: jump them; the longest opening), from phase 2 Summon (galeshrikes
  and hushmotes sleeping in the arena; she goes straight on to her next move), in phase 3 Shards
  (the roof gives: debris on marked spots around everyone, still falling as her next move winds
  up). Standing under her is not safe. Same boss framework as the others (intro, sealed gate,
  stagger, co-op
  scaling, late join, first-kill reward, rematch); her own theme.
- **The Falselight** (the False Harbour, the Slackwater): a hermit leviathan wearing a drowned
  lighthouse. Pincer (a raised claw, then a lunging snap), Beam (a thin line to a locked point,
  then a bright beam that sweeps away from the boss: run in under it or dash through), Barnacles
  (lobbed, can be struck down), Surge (it bellows and the harbour floods: float up to its open
  lamp, which takes extra damage; waves leave both ways as the water drops), from phase 2 Summon
  (knelljellies and inkcuttles), and in phase 3, out of its shell, Scuttle (a dash across the
  arena) and Flares (falling lights on marked spots). Same boss framework, its own theme.
- **The Counterpoise** (the Great Balance, the Plumbless): the Underways' own scale, a pillar with
  a beam for shoulders, a pan for each hand and one white eye at the pivot. Pan (one pan hauled up
  over a marked spot, then dropped; waves both ways), Swing (a low sweep in front: jump it or be
  behind), Weights (lobbed one player after another, can be struck down), Tip (the beam tilts and
  holds, then for about 6 s the side of the low pan is heavy and the other light; its body is
  harmless meanwhile, so run past it to the light side, where a jump reaches the open eye: slashes on
  the eye do 300 %, shots get there from anywhere and do 160 %; as it levels a wave leaves both ways), from phase 2
  Summon (glintwings, thudkins) and Plumbfall (bobs on marked spots), and it lobs weights while the
  arena is tipped; in phase 3, off its plinth, Whirl (spinning across the arena, low enough to jump),
  and the pans fall twice. A player up on a ledge gets weights and bobs instead of what can't reach
  them. Every client works out its own player's weight from the boss's replicated state
  (`scales::tilt`), without a step when it is staggered, changes phase or falls mid-tip.
- **The Caretaker** (the Last Shutter, the Eaves): a clothes-horse four times your height under a grey sheet, a broom in
  one hand, a pole with a candle-snuffer in the other. Three wakelamps stand in its arena. Sweep (the broom low along the
  floor, a roll of dust runs on: jump it or be on a ledge), Beat (the broom down on a marked spot, waves both ways), Cap (the
  snuffer onto a lamp, a ring round it first: dark until three blows knock the cone off, or 14 s), Cover (it holds up the great
  sheet, 2.6 s, then it falls on the whole room, and only the light of a burning lamp spares you; one lamp is always left
  that everybody can reach in time. Afterwards it stands tangled, the night-light in its ribs showing: 140 % for a slash there);
  from phase 2 Shake (mothballs, one player after another, can be struck down), Turn Out (dustkins and a douser) and two caps
  at a time; in phase 3, the sheet off, Spring Clean (behind its broom across the room and back, low enough to jump), and the great
  sheet comes after 2.0 s.
- **Elites** (tinted, larger, tougher) carry one modifier (shielded: absorbs hits; swift; or
  volatile: a fused blast where it dies), appear more often with more players, guard chests and
  drop better loot. Which ordinary foes turn out elite differs from session to session (none in
  the first combat zone, none that a room's gate waits for); a rest rolls anew for what it brings back and for the zones nobody is
  in. The chest guards always are, and Lantern Trials and the Sounding are the same for everyone.
  Enemy level = the zone's level (HP, damage, XP, loot).
- **Lantern Colossus** (Shardcrown Arena): wakes when you cross the arena gate (roar, boss
  music, the gate seals, boss bar); three phases (slam + shockwaves you must jump, orb volleys,
  summoned moths, falling shards); staggers after enough hits; HP and patterns scale with the
  party. While it fights, downed players can only be revived by allies; if everyone falls it
  resets. Victory opens the gate, bursts loot for everyone, marks the boss defeated in each
  participant's save and gives a first-kill reward. It can be fought again.
- **Kilnwraith** (The Great Kiln, Cinderworks): an agile fire spirit. It dashes across the kiln
  leaving flames on the floor, leaps above you and dives onto a marked spot (fire waves both
  ways), fans ember bolts, springs onto the walls to shoot down; phase 3 dashes back and forth.
  Same framework as the Colossus (boss bar, intro, sealed gate, co-op scaling, late join,
  first-kill reward, rematch) and its own theme.
- A fall in a solo boss fight respawns you at the shrine outside the sealed gate; enemies in a
  sealed arena don't see players outside it, so the fight resets and the gate opens (it used to
  stay sealed, the boss keeping its HP and hitting you through the gate). Enemy shots stop at
  closed gates, and the rock over each arena's gate reaches the ceiling (the Kiln's could be
  jumped and the Throat's floated over on an updraft).

### Bosses, measured

#### All six, each piece of gear rolled by itself

**This is the table that counts.** Measured with today's numbers, `scripts/boss_measure.sh` with its defaults but for the length of a run (25 minutes):
the pilot of [below](#how-it-was-first-measured) in typical gear of the arena's level, each piece with an affix of its own (`GEAR=mixed`).
Every older table of bosses in typical gear, here and in [REMATCHES.md](REMATCHES.md), was measured with the same affix on all four pieces (`GEAR=alike`), and
the level alone decides which: **4 x Attack for the Colossus, 4 x Move Speed for the other five**. So the Colossus looked easier than it is, and the others harder.
Measured in mixed gear, all but the Falselight missed their mark, and **five got other health** (nothing else about them changed): Lantern Colossus 7000 -> 5900, Kilnwraith 3400 -> 4700,
Soughmother 2050 -> 2900, Counterpoise 4500 -> 5800, Caretaker 3200 -> 4000. This is what they are with it; the last column is what they were, in the same gear.

| Boss (level) | Aimed for: tries, winning fight | Won (16 runs) | Tries a win | Winning fight: median (middle half; all) | Least life left: median, lowest | Before, with the old health (16 runs): won, tries a win, median |
|---|---|---|---|---|---|---|
| Lantern Colossus (30) | 3-6, 2-5 min | 13 | 3.6 | 4:28 (4:22-4:54; 4:12-5:22) | 27 %, under 1 % | 8, 9.5, 5:16 |
| Kilnwraith (42) | 3-6, 2-5 min | 14 | **2.9** | 4:51 (4:34-5:38; 4:16-6:39) | 23 %, 6 % | 16, 1.4, 3:37 |
| Soughmother (50) | 3-6, 2-5 min | 16 | **2.2** | 4:34 (4:20-4:49; 2:33-5:37) | 29 %, under 1 % | 16, 1.2, 3:21 |
| Falselight (58), unchanged | 3-6, 2-5 min | 16 | **1.2** | 4:40 (4:07-4:56; 3:18-5:35) | 32 %, 4 % | the same |
| Counterpoise (66) | 2-6, 4-5.5 min; forged over 2 min | 14 | **1.6** | 4:29 (4:16-5:35; 3:16-7:16) | 35 %, 1 % | 16, 1.0, 3:32 |
| Caretaker (74) | 2-6, 4-5.5 min; forged over 2 min | 16 | **1.0** | 4:43 (3:49-5:54; 2:17-7:22) | 36 %, 34 % | 16, 1.0, 3:47 |

(Bold: not what was aimed for. "Tries a win": all tries of all runs over the wins. "Least life left": of the winning fights. The aims are those of
[PLUMBLESS.md](PLUMBLESS.md#the-counterpoise) and [EAVES.md](EAVES.md#the-caretaker); the first four have none of their own, only the general one below.)

What hurts most, as a share of all harm: the Colossus' orbs 32 %, its shockwaves 24 %, its body as it throws 15 %; the Kilnwraith's ember bolts 28 %, its trail 25 %;
the Soughmother's squall waves 23 %, swoop 17 %, inhale 16 %; the Falselight's barnacles 20 %, pincer 12 %, the bolts of its Inkcuttles 12 %; the bolts of the Counterpoise's
glintwings 23 %, its pan waves 18 %, its weights 11 %; the waves of the Caretaker's Beat 17 %, its dustkins 13 %, its mothballs 10 %.

| | New player (`SKILL=novice`, 6 runs): won, tries a win, median | Forged, no upgrades (`GEAR=forged`, 6 runs; all won at the first try): median (all) | Two players (4 runs): won at the first try, median (all) | Four players (4 runs) |
|---|---|---|---|---|
| Lantern Colossus | 0 in 54 tries, at best 19 % left | 3:03 (2:29-3:56) | 4, 3:30 (3:16-3:38) | 4, 2:44 (2:37-2:51) |
| Kilnwraith | 1, 49.0, 3:52 | 3:00 (2:11-4:10) | 4, 2:50 (2:39-3:22) | 4, 2:08 (1:53-2:17) |
| Soughmother | 5, 3.4, 4:48 | 2:32 (1:51-3:06) | 4, 2:54 (2:33-3:00) | 4, 2:18 (2:07-2:58) |
| Falselight, unchanged | 6, 1.0, 4:03 | 2:07 (1:45-2:47) | 4, 3:05 (2:15-4:34) | 4, 2:35 (2:05-2:49) |
| Counterpoise | 3, 7.7, 4:31 | 2:34 (2:07-2:58) | 4, 3:30 (3:04-4:38) | 4, 3:12 (2:56-3:58) |
| Caretaker | 5, 2.2, 5:23 | 2:07 (1:43-3:08) | 4, 4:23 (2:11-4:40) | 4, 2:56 (2:21-3:08) |

In company nobody lost a fight, and in all 40 of them somebody went down twice. With the old health a new player won against the Counterpoise in 1.3 tries and against the Caretaker in 1.0:
it is them the longer fights cost the most.

**Fast and in real time.** Solo runs play some 25 times as fast as the clock (`--fixed-fps`), and what goes by the wall clock (platforms, gusts, tides, turning hollows, quarterjacks) all but stands
still in them. None of these five arenas has such a thing: the Caretaker's wakelamps burn by game time, the Counterpoise's hollow follows the boss, the Soughmother's updraft never changes.
Parties were measured in real time. Alone, the same four seeds both ways (`REALTIME=1`; seeds 1 to 4 happen to be hard ones at the Colossus), runs won, tries, median of the winning fights:

| | Fast, seeds 1-4 | In real time, seeds 1-4 |
|---|---|---|
| Lantern Colossus | 2, 20, 4:55 | 2, 22, 4:36 |
| Kilnwraith | 3, 10, 4:48 | 2, 17, 5:10 |
| Soughmother | 4, 11, 4:18 | 3, 12, 3:32 |
| Counterpoise | 3, 7, 4:26 | 4, 6, 5:53 |
| Caretaker | 4, 4, 5:06 | 4, 4, 4:56 |

No boss is clearly harder in real time; four seeds can't tell more (the Kilnwraith's 17 tries against 10 may be chance).

**How sure.** (Worked out with the old health.) Sixteen runs each: nine times in ten the median of the winning fight would come out within 16 s of this at the Colossus, within 40 s
at the next four, within 75 s at the Caretaker, whose length hangs on the gear the most (1:51 with Attack 83, 3:12 to 6:25 with Attack 48). With six runs it would be up to a
minute and more, so six are enough to see a boss miss its mark by far and no more. The Colossus' 9.5 tries a win were anything from 5.6 to 18. Alone, a run with the same seed
plays out the same blow for blow, alone on the machine or beside three others (compared); parties run in real time, eight at once with half of
the machine idle (four players at the Kilnwraith: 1:21 to 1:39 so, 1:27 to 1:43 with nothing beside them).

**Where the pilot is no person.** It never learns: a fight it loses it loses again for the same reason, where a person's fifth try is not their first. On the other hand it
knows every move from the first try: it answers a boss's move eight times in ten, runs to the lamp the Caretaker leaves burning and to the light side of the
Counterpoise without being told. So:

- *Colossus*: a poor stand-in, too weak. It stands at the boss's feet as the orbs are thrown, has no answer to the throw itself and dodges an orb by the toss of a coin; orbs, shockwaves
  and the body as it throws are over two thirds of all harm. A person steps back or learns to dash through. The length of the fight is real, though: without a roll of Attack (34) it took 4:59 with the old health, the one time in six it was won.
- *Counterpoise, Caretaker*: a poor stand-in, too strong. Their point is to understand the tip and the sheet, and it does. Its tries say nothing about a person's first evening; its times do.
- *Soughmother, Kilnwraith, Falselight*: fair for the length of the fight; the tries of a person probably lie between its own and the new player's.

**What was tried before the health was chosen**, in a scratch copy, 12 runs each (`hp` in `godot/data/enemies.json`; the same gear and seeds):

| Boss | Health before | Tried: tries a win, median | Chosen |
|---|---|---|---|
| Lantern Colossus | 7000 | 5500: 1.6, 4:24. 5900: 4.4, 4:28. 6200: 5.6, 4:48 | **5900** |
| Kilnwraith | 3400 | 4500: 2.6, 4:33. 4700: 2.5, 4:48. 4900: 4.2, 4:50 | **4700** |
| Soughmother | 2050 | 2900: 2.5, 4:29. 3100: 2.1, 4:35. 3300: 2.3, 4:38 | **2900** |
| Falselight | 5400 | 5800: 1.2, 4:49. With 5400, `attack` 3 instead of 2: 1.2, 4:15; `cooldown` 0.9 instead of 1.35: 1.2, 4:00; `helper_harm_pct` 90 instead of 45: 1.2, 4:15 | none: its length is right, and no single number tried changes the tries |
| Counterpoise | 4500 | 5800: 1.5, 4:26. 6200: 1.0, 4:48. 5800 with `cooldown` 1.2 instead of 1.75: 1.6, 4:38 | **5800** |
| Caretaker | 3200 | 4000: 1.0, 4:43. The same with `attack` 3 instead of 2: 1.0, 4:43; with `cooldown` 1.1 instead of 1.7: 1.1, 4:34; with `helper_harm_pct` 100 instead of 60: 1.0, 4:43 | **4000** |

(The Falselight's 5400 over these 12 seeds: 1.2, 4:15.) Health mends the length; the tries hardly move at the last two. The afterlit ones have health of their own and don't follow: [REMATCHES.md](REMATCHES.md#measured).

#### How it was first measured

*(In typical gear of the old kind, `GEAR=alike`: 4 x Attack for the Colossus, 4 x Move Speed for the others. So are all tables from here to "Named gear, measured" that don't name another gear.)*

The human-like pilot (`--pilot`, `logic/pilot`: real key events, normal damage, a quarter-second
reaction, misjudged range) as the typical character of the arena's level (`--pilot-level`: the
balance model's character with the relics and ability bar the model assumes for it, 4 potions,
topped up after each fall as a player restocks), solo, `--pilot-sweep=900`: 15 minutes of game
time. An attempt runs from the boss's intro to its reset (a fall) or its defeat; "%" is the
boss's HP left when the attempt ended (read from the `[boss]` cues and `[combat-status]` lines of
each run's log; the logs themselves are not kept in the repository). Command per run:
`godot --headless --fixed-fps 60 --path godot -- --solo --zone=<arena> --pilot --pilot-sweep=900
--pilot-level=<level> --pilot-seed=<1-5>`.

| Boss (arena level) | Runs | Won | Attempts to the win (per run) | Winning fight | Earlier |
|---|---|---|---|---|---|
| Lantern Colossus (30) | 5 | 5 | 2, 1, 4, 2, 3 | 3:34-3:58 | QA: not beaten in 15 min (36 downs). Kitted pilot, old stats: 0 of 6 runs; HP 7800: 0 of 5 (best: 4 % left) |
| Kilnwraith (42) | 5 | 4 | 4, 1, - (6 attempts, best 15 % left), 2, 3 | 3:26-3:44 | QA: beaten after 21 downs. Kitted pilot, old stats: 0 of 6; HP 3200: 1 of 5 |
| Soughmother (50) | 5 | 5 | 2, 1, 2, 1, 1 | 4:22-5:29 | QA: not beaten (13 downs). Kitted pilot, old stats: 0 of 6 (it floated out over the gate); HP 3200: 4 of 5 (5:16-7:22 fights) |

What changed (from the pilot's measurements, in order): the pilot got the balance model's kit
(the relics and bar it had lacked), learned to answer a boss's moves (dash through a charge,
back out of a slam or a dive's marked spot, jump waves to full height, step out of lingering
fire, keep to the boss rather than chase its minions); the arena fixes above; then the bosses:

| | Before | After |
|---|---|---|
| Lantern Colossus | HP 9000, contact 5, shockwave 8, orb burn 15 | HP 7000, contact 4, shockwave 6, orb burn 10 |
| Kilnwraith | HP 5000, contact 5, its burn 12, ember bolt burn 15, trail flames 5 + burn 15 | HP 2700, contact 4, burn 5, bolt burn 6, trail flames 3, no burn |
| Soughmother | HP 4500, contact 5 | HP 2600, contact 3 |

(HP before level scaling; at the arenas' levels the Colossus has 63,840, the Kilnwraith 33,696,
the Soughmother 38,272 solo.) The balance model's hittable share of a fight is now 0.65 for the
Kilnwraith and 0.5 for the Soughmother (0.85 for the Colossus): its 200 s estimates assumed both
stood still far more than they do.

Again after the art pass (first biome and the Colossus redrawn, every boss holding its wind-up
row; no timing, hitbox or damage values changed there), same pilot and stats, 5 runs each:

| Boss (arena level) | Runs | Won | Attempts to the win (per run) | Winning fight |
|---|---|---|---|---|
| Lantern Colossus (30) | 5 | 4 | 2, - (5 attempts, best 10 % left), 2, 4, 2 | 3:44-3:56 |
| Kilnwraith (42) | 5 | 5 | 4, 3, 2, 4, 4 | 3:12-3:40 |
| Soughmother (50) | 5 | 5 | 1, 1, 1, 1, 1 (no falls) | 4:10-5:29 |

Two pilots over a relay (real time), one run per boss after the art pass: all won at the first
attempt without a fall (Colossus 2:50, Kilnwraith 2:13, Soughmother 4:32), as in the 3 runs each
before it (2:23-3:24): a pair is clearly stronger than one, as the HP scaling intends.

With 25 minutes (as the `critical-path` stage now allows; measured just before the art pass), the
Colossus run of seed 30, which had not won in 15, did so on its fifth attempt (17:49). The Soughmother was then easier than aimed for ([since changed](#the-soughmother-made-harder); won
at the first attempt every time); its contact damage 3 -> 4 changed nothing measurable (5 of 5
first attempts, 5:00-6:01), so it was left at 3: what would make it harder is a designer's call
(more of its gale lance and squall waves rather than HP, which would stretch the fight past 5
minutes).

Read with care: the pilot never learns between attempts and dodges by dice, so a person learns a
boss faster than these attempt counts say; it also takes potions at 35 % HP and never retreats to
heal. Wins in one or two attempts at the Colossus and the Soughmother may be easier than the
3-6 attempts aimed for; fights of 3.5-5.5 minutes are in the 2-5 minute target.

#### The Soughmother made harder

*(Typical gear here is `GEAR=alike`; with gear of every kind: [above](#all-six-each-piece-of-gear-rolled-by-itself).)*

Measured again before the change, on main with the Slackwater's relics in the pilot's kit
(`scripts/boss_measure.sh`), she already took 1-3 attempts where she was won (5 of 7 runs in 15
minutes). The logs said why she was easy: 12 hits staggered her, five times a minute, so she spent
24 % of the fight stunned and 42 % recovering or idle; about one swoop in five and one lance volley
in five hit; and the pilot could stand on the floor right under her. An old fault also made her squall harsher
than written: its waves left 0.3 s apart instead of 0.6 s (its timer ran twice as fast).

| | Before | After |
|---|---|---|
| Swoop | one pass | two passes from phase 2, the second with its own line and 0.7 s wind-up |
| Lances | one volley, damage 8 | a second volley 0.9 s later from phase 2, marked anew; damage 6 |
| Inhale | gust waves only as it ends | from phase 2 a gust wave from either side as well, marked 0.7 s before it moves |
| Squall | settles on the floor (wind-up 0.7 s); 1 / 2 / 3 waves, to one side until phase 3 | drops on a marked spot (0.95 s, a hard hit); 2 / 2 / 3 waves 0.75 s apart, both ways from phase 2; wave damage 5 (was 7) |
| Summon, Shards | a pause after | straight into the next move (from phase 2; phase 3) |
| Stagger, pauses | 12 hits; recover 0.9 s, cooldown 1.1 s | 18 hits; 0.7 s, 0.8 s |
| HP, contact, attack | 2600, 3, 9 | 2050, 2, 7 |

`BOSSES=soughmother RUNS=8 SECS=1500 scripts/boss_measure.sh` (25 minutes each, so that a run is not
cut off mid-streak), and parties in real time over a relay (measured at HP 2150):

| Players | Runs | Won | Attempts to the win (per run) | Winning fight |
|---|---|---|---|---|
| 1 | 8 | 8 | 5, 1, 4, 3, 1, 5, 1, 3 (6 of them within 15 minutes) | 3:42-4:54 |
| 2 | 3 | 3 | 1, 1, 1 (3 falls in all, revived) | 2:56-3:26 |
| 4 | 3 | 3 | 1, 1, 1 (no falls) | 2:11-2:39 |

The luck of a run is wide: at HP 2150 ten 15-minute runs gave 7 wins (1-3 attempts, 4:18-5:41), but
two 25-minute ones gave none in 7 and 8 attempts, which is why it went down to 2050.

#### All four, after the gear stats change

*(Typical gear here is `GEAR=alike`; with gear of every kind: [above](#all-six-each-piece-of-gear-rolled-by-itself).)*

`scripts/boss_measure.sh`, solo, runs of up to 25 minutes; "Attempts a win" is all attempts of all
runs over the wins, so runs cut off without a win count.

| Boss (level) | Typical: won | Attempts (per run) | Attempts a win | Winning fight | Forged: winning fight (5 of 5, first attempt) |
|---|---|---|---|---|---|
| Lantern Colossus (30) | 5 of 5 | 1, 3, 4, 1, 3 | 2.4 | 3:40-3:58 | 2:49-4:46, mean 3:47 |
| Kilnwraith (42) | 4 of 5 | 2, 3, 1, - (7, best 1 % left), 1 | 3.5 | 3:50-4:10 | 1:49-2:47, mean 2:15 |
| Soughmother (50) | 7 of 10 | - (7, best 0 % left), 2, - (7, best 13 % left), 3, 1, 1, 2, - (8, best 9 % left), 3, 1 | 5.0 | 3:50-4:54 | 1:45-2:56, mean 2:10 |
| Falselight (58) | 5 of 5 | 4, 4, 4, 3, 1 | 3.2 | 4:57-5:31 | 1:35-2:56, mean 2:19 |

What changed for the Kilnwraith and the Falselight: a longer health bar and lighter blows, so that
a forged set still meets a fight (with the new gear stats but their old numbers, one beat the Falselight in 0:52-0:54 and the Kilnwraith
in 1:19-1:29) while a typical character's odds stay the same or better. On main the typical character
beat the Falselight in 3 of 10 fifteen-minute runs (59 attempts, 20 a win) and the Kilnwraith in 7 of
10; the Colossus is untouched and measures the same (10 of 10 before and after).

| | Before | After |
|---|---|---|
| Kilnwraith | HP 2700, contact 4, attack 9, ember bolt 7, trail flames 3 | HP 3400, contact 3, attack 7, ember bolt 6, trail flames 2 |
| Falselight | HP 3000, contact 2, attack 7, beam 7, barnacle 6, flare 8, wave 8; cooldown and recover 0.9 s; helpers 2 / 3 (phase 2 / 3) | HP 5400, contact 1, attack 2, beam 2, barnacle 2, flare 3, wave 2; cooldown 1.35 s, recover 1.2 s; helpers 1 / 2 |

Parties (one run each, real time over a relay) won at the first attempt: two players the Kilnwraith in
3:00, the Soughmother in 3:18, the Falselight in 3:56; four the Soughmother in 2:15.

In forged gear (`GEAR=forged`: the level's best tier as forged, no upgrades) every run is won at the
first attempt; fully upgraded Epic sets are about
1.8 times as fast again in the balance model. (The typical character of level 30 happens to roll
Attack on its gear and hits about half again as hard as the average roll, which is why Cinderforged gear hardly shortens the Colossus.)


#### The Falselight's helpers

*(Typical gear here is `GEAR=alike`; with gear of every kind: [above](#all-six-each-piece-of-gear-rolled-by-itself).)*

Alone, the typical character of level 58 nearly always lost to it, whatever the weapon: with everything but the blade 2 of 30
fifteen-minute runs were won. The logs and pictures of the lost fights showed why. Its own blows had been made light when the gear
stats changed (a barnacle does 12 of 195 health); the helpers it calls from phase 2 on had not: one bolt of an Inkcuttle did 36
to 44, a fifth of the bar. A single cuttle did more harm to a shooter than the boss, two thirds of all harm in phase 3, where two cuttles and two
Knelljellies can be out at once. Everything has its wind-up and a dash goes through it; nothing of the boss itself had to change.

- Its helpers do 45 % of what they do out in their own zones (`helper_harm_pct` of its entry in `enemies.json`; 100 turns it off; no other
  boss has it).
- The bot, with a bow or a focus, now shoots a helper that shoots at it before it goes on with the boss (`pilot::boss_fight`), as a person would.
  It used to leave them alive for a minute and more. With a blade it keeps to the boss as ever: chasing a flyer cost it the fight.

Runs of 15 minutes won, and what the boss had left in a lost attempt, on average (3 to 7 seeds before, 6 now for the first three, 3 for the others):

| | Blade | Bow | Wisplamp | Arbalest | Sling | Spindle | Censer |
|---|---|---|---|---|---|---|---|
| Before | 3 of 7, 18 % | 1 of 7, 29 % | 1 of 7, 19 % | 0 of 3, 17 % | 0 of 3, 22 % | 0 of 3, 32 % | 0 of 7, 24 % |
| Now | 5 of 6, 16 % | 0 of 6, 18 % | 6 of 6, 10 % | 3 of 3 | 0 of 3, 19 % | 0 of 3, 23 % | 0 of 3, 19 % |

Two players, a blade and a bow, ten minutes, three seeds each: before 2 of 3, 290, 298 s, 8 falls; now 3 of 3, 246, 270, 278 s, no falls.

Also tried: only the bot's change, helpers at full strength (blade 1 of 3, bow 0 of 3, wisplamp 2 of 3); 5000 instead of 5400 HP on top (3 of 3, 1 of 3,
3 of 3), left out so that it stays a long, hard fight. The bow is still the weakest here: barnacles and the bolts of phase 3 wear it down.

#### The Counterpoise

*(Typical gear here is `GEAR=alike`; with gear of every kind: [above](#all-six-each-piece-of-gear-rolled-by-itself).)*

Same commands (`BOSSES=counterpoise`), the typical character of level 66 in the gear of act 6, runs of
up to 25 minutes; parties in real time over a relay, 10 minutes each.

| Players | Runs | Won | Attempts to the win (per run) | Winning fight |
|---|---|---|---|---|
| 1 | 6 | 5 | 1, 4, - (5, best 3 % left), 2, 1, 4: 3.4 a win | 4:51-5:29 |
| 1, forged (Starhung) | 5 | 5 | 1, 1, 1, 1, 1 | 1:39-2:49, mean 2:04 |
| 2 | 3 | 3 | 1, 1, 1 (no falls) | 4:08-4:22 |
| 4 | 3 | 3 | 1, 1, 1 (no falls) | 3:38-3:56 |

How it got there (solo; "a win" = all attempts over the wins):

| Numbers | Typical | Forged |
|---|---|---|
| HP 5600, staggers at 24, then 32 hits | 0 wins in 11 attempts of 4-6 minutes, 11-44 % left | |
| HP 4500 | 0 in 8, 0-23 % left after 4:00-5:00 | |
| HP 4000 | 5 of 6 runs, 4.4 a win, 4:27-4:59 | 1:19-2:15 (4 runs) |
| HP 4300, cooldown 1.5 s, recover 1.35 s, blows ring off it between phases (4 s) | 4 of 6, 5.8 a win, 4:45-5:02 | 1:33-2:33 |
| HP 4400, cooldown 1.75 s, recover 1.5 s | 4 of 6, 4.5 a win, 5:04-5:33; again 6 of 6, 1.8 a win, 5:06-5:27 | 1:45-2:27; again 1:35-2:09 |
| **HP 4500** | the table above | |

(The gear and the numbers of its helpers changed once on the way.) What hurts most: its floor waves,
the star-bolts of its glintwings and its weights. The pilot crosses to the light side in every tip and
lands some six slashes on the open eye; a slash there does 300 % because each takes a jump (at 160 %
staying on the floor was worth more), and no blow counts towards a stagger while the eye is open.

#### The Caretaker

*(Typical gear here is `GEAR=alike`; with gear of every kind: [above](#all-six-each-piece-of-gear-rolled-by-itself).)*

Same commands (`BOSSES=caretaker`), the typical character of level 50 in the gear of act 7, runs of up to 15 minutes; parties in real
time over a relay, one run each (two at the final numbers, all won in the first try).

| Numbers | 1 player | 3 | 8 |
|---|---|---|---|
| HP 4700 | 0 wins in 2 runs of 10 minutes (phase 3 in some 6 minutes) | | |
| HP 3300 | 3 of 3, in 1, 1 and 2 tries, 4:56, 5:31 and 6:15 | | |
| HP 3000 | 3 of 3, in 1, 1 and 2 tries, 4:46-4:50 | 2:43 | |
| HP 3000, each more player 14 hits to a stagger instead of 4 | as before | 3:06 | 2:11 |
| HP 3000, 26 hits | as before | 3:12 | 2:39 |
| **HP 3200, 26 hits** | 2 of 3 in 15 minutes, in 1 and 2 tries, 5:08 and 5:15; the third had 1 % left in its third | 3:12 and 3:18 | 2:43 and 2:43 |
| the same, with the weapons' own swings | 3 of 3, in 2, 2 and 3 tries, 4:52, 5:02 and 5:31 | 3:18 | |

**With the gear of somebody who arrives** (the pilot alone, real damage, all won at the first try, nobody down):

| Gear | Attack | Fight (s) | Blows taken | Tonics |
|---|---|---|---|---|
| level 70, Uncommon, each piece an affix of its own (`CARETAKER_LEVEL=70 GEAR=mixed`, 6 seeds) | 47 to 88 | 139, 167, 192, 268, 337, 351 | 18 to 60 | 1 to 3 |
| Starhung as forged (`CARETAKER_LEVEL=65 GEAR=forged`, 3 seeds) | | 107, 121, 143 | 15 to 21 | 0 |
| the tables' own character, level 74 (3 seeds) | 48 | 300, 319, 331 | 38 to 50 | 4 or 5 |
| the same at level 70 (3 seeds) | 111 | 125, 131, 137 | 14 to 18 | 1 |

The least life left was 7 % (the level-74 one), 26 % with mixed gear, 73 % in Starhung. Most harm is its body and the dustkins it turns out, then the waves of
its Beat; the great sheet struck nine times in the 15 fights. **The character of the tables is a lottery**: it has the same affix on all four pieces, and which one goes by the level alone (4 x Move Speed at 42, 50, 58, 66 and 74, 4 x
Attack at 30, 62, 70 and 76, [DEVELOPMENT.md](DEVELOPMENT.md)). So its times say as much about the level's affix as about the boss, here and in every table of bosses measured with typical gear.

No party lost anybody. The more there are the shorter it gets, as with every boss: each more player adds six tenths of its health
(`hp_per_player`) and the whole of their blows.

#### Named gear, measured

`GEAR=best` is all a forge can make of the level's best tier: every piece Epic and +10. The bosses don't change; the bot wears
that set, or that set with four pieces of a named one in its place, made at the arena's level and upgraded as far
(`WEAR=1701,1727,1728,1729`, `WEAR=1702,1715,1716,1717`). Solo, three seeds each, seconds of the winning fight on average. Every run was won
at the first attempt without a fall.

| | Forged as made (Rare, no upgrades) | Best of the forge | Close Shave, short blade | Night Door, long blade |
|---|---|---|---|---|
| Lantern Colossus (30) | 256 | 132 | 152 | 157 |
| Kilnwraith (42) | 161 | 91 | 98 | 113 |
| Soughmother (50) | 127 | 84 | 79 | 87 |
| Falselight (58) | 144 | 82 | 103 | 106 |
| Counterpoise (66) | 146 | 82 | 94 | 112 |

So four named pieces are no step up from a fully forged set: about as fast at best, up to a third slower. As they drop, not upgraded, they
are ahead of a forged set as made (Close Shave: 141, 110, 90, 110, 116), as Legendary finds should be, and behind what the forge
makes of that set in the end. The bot dashes through blows by dice and never waits for the Long Pause; a person who plays to
an effect gets more out of it. `named_gear_is_a_step_sideways` holds every piece and set to 0.8-1.15 times the hits of the best forged set.

## The Sounding (endgame)

The Galewell's wardens measured the deep with a lantern line. From the well in the Windbreak
Gallery, dive fathom by fathom through rooms remixed from the rest of the world (re-rolled foes,
walled exits), every fifth fathom a quiet landing where the party votes a modifier onto the rest
of the run. The week's seed (server clock) fixes the rooms for everyone; your deepest fathom of
the week and of all time are kept, and depth unlocks the Sounding's looks and a title. Friends
drop into a run with travel-to-ally. Rewards are skill XP, a few coins and cosmetics, not power.
Details: [ENDGAME.md](ENDGAME.md).

**Act 4 gear**: Galeborn arms and armour (Anvilwork 44-46, forge; galeglass bars, chime brass,
windthistle and Galewell trophies), the scythe from a recipe note the Soughmother drops.

**Act 5 gear**: Tidewrought arms and armour (Combat 50, Anvilwork 48-50, forge; pearlsteel, ferry
brass, saltlavender and Slackwater trophies), the scythe from the note the story pays for the
Falselight. Skills still stop at 50; the Slackwater's zones run to level 58, so from here on
strength comes from gear (its drops reach item level 60).

**Act 6 gear**: Starhung arms and armour (Combat 50, Anvilwork 50, forge; starlead, plumbwright's pewter, duskbell and
Plumbless trophies), made at item level 58, the scythe from the note the story pays for the Counterpoise. The
Plumbless' zones run to level 66, its drops to item level 68, and upgrades from item level 59 take Starlead Bars. The last levels
before the cap pay far more for a bounty (`reward_coins_late`): they stand for every zone beyond it.

**Act 7 gear**: Daybright arms and armour (Combat 50, Anvilwork 50, forge; waxed heartwood, beeswort, bone buttons and
trophies of the Eaves), made at item level 66: what the level curve makes of Starhung there and a percent or two more
(a set that is new kills at most twice as fast as typical gear of the level, so there is no room for a bigger step). The scythe comes from
the note and needs a key of the Caretaker's. The Eaves' zones run to level 74, its drops to item level 76, and
upgrades from item level 67 take Waxed Heartwood.

## Shared co-op combat

- Everyone sees and hears every swing, hit, number and kill; enemy HP and damage scale with the
  number of players present.
- In co-op, 0 HP means **downed** (15 s bleed-out; teammates revive by holding E nearby, and you
  get up where you lie). A full death (bleed-out, or solo) applies the death penalty and respawns you at the last shrine.
- Party list (top right: Combat level, health, Kindle, direction and distance), markers at the
  screen edge for party members and pings off screen, a ping wheel (here / help / loot /
  danger), the Party window (P: travel to a player anywhere after a short channel, trade face
  to face), world events every 15 minutes, and combos that train Kinship. Details:
  [COOP.md](COOP.md).

## Assist options

Settings, Access (`logic/access.rs`); rules in `logic/assist.rs`, glue in `nodes/game/assist.rs`. They
change the player's **own** character on the player's own client. Defaults are the usual game.

| Option | Does | Limits |
| --- | --- | --- |
| Damage taken (100 / 75 / 50 / 25 / 10%) | What a foe does to you: its body, attacks, shots, a boss's beam, and the burn or poison they leave. Applied once, after defence and shells. | A blow that does damage does at least 1. Knock-back, the safe second after a hit and stagger are the usual ones. |
| Hazards (100 / 50 / 0%) | What the level does to you: thorns, spikes, steam vents and their burn, the gloom of the Gloam Crossing, the dark of the Dead Mile. | At 0% spikes and vents still throw you back. Falling out of a level never cost anything, deep water neither. |
| Time to react (100 / 150 / 200 / 300%) | That much longer: late and early jumps, early attacks and shots, combos, a dash's protection, the deflect window, a down-slash's bounce, the wait before a held Up talks instead of aiming, a tap of Up (pet) or Ping, the grace before the gloom or the dark of the Dead Mile bites. The checks of the trades and the focus hit run that much slower. | A dash's protection ends at least 0.08 s before the next dash (0.37 s with the usual cooldown); the deflect window ends with the swing. No speed, height or dash length changes. |
| Foes' wind-ups (100 / 125 / 150%) | Foes and bosses stay in their wind-up longer: pose, rim, marks and floor warnings with it. The lamp cart's oil lasts as much longer. | Only alone in the zone. When somebody comes in, the next wind-up is the usual length. The Counterpoise's tip and a blinker's step (no strikes) keep their length: sound and picture are made to it. |
| Aim help (Off / Normal / Strong) | How far off the aim a shot is still drawn to a foe: not at all; the family's cone (9-16 degrees); twice that, at least 24, so that one of the eight directions of the keys always finds it. | Strong also turns a slash to a foe right behind you if no direction is held and nobody is in front. |

**Never touched:** what other players see, take, hit or earn; foes' health, damage, speed, XP and
loot; coins, quality and XP of a check; shared clocks (vents, gusts, tides, platforms), shots in
flight, bleed-out, trades and votes, the plate latches and tether windows of the trials. Nothing is
sent about the options: friends see the health you really have, in the party list too.

Training and rewards stay whole: Barkhide learns from a foe's blow, and thorns relics answer it, as
if it had hit in full. A hazard teaches only what it really cost, or a bed of spikes at 0% would
train whoever stands in it. Trials and the Sounding allow every option: their records are each
character's own, there is no table to compare them on.

Measured with the preset "More time to react" (half damage and hazards, 200% time, 150% wind-ups,
strong aim help): `SKILL=novice BOSSES=colossus RUNS=3 SETTINGS=<file> scripts/boss_measure.sh`, the
weak pilot against the Lantern Colossus at level 30, 15 minutes of game time, seeds 1-3. (Gear: `GEAR=alike`, 4 x Attack.)

| | Won | Attempts per run | Winning fight | Boss's health left at best |
| --- | --- | --- | --- | --- |
| Usual game | 0 of 3 | 6, 6, 6 | - | 27%, 14%, 20% |
| Preset | 3 of 3 | 1, 1, 1 | 3:40, 4:02, 3:54 | - |
| The same without the damage options | 3 of 3 | 1, 2, 1 | 3:42, 3:36, 3:54 | - |

Three runs a row are few, and the same seed doesn't play out the same twice. Here the longer windows and wind-ups alone were enough to win.

`--assist-log` prints every wind-up's length and `[assist] Blow: 14 -> 7` lines tell what was eased
(only with an option on). Smoke stages `assist` and `assist-coop`.

## HUD and social

- **HUD**: top left the player frame (live portrait, Combat level, HP bar, the Kindle meter, the
  most recently trained skill's XP bar and name), coins, unspent skill-tree points with their key
  glyph, skill level-up toasts under the top edge (a plain XP gain only moves the bar), buffs and status marks; top right
  the connection / party state, zone name and the party list; bottom right the quick bar (the
  three ability slots and Hearthmend, then the tonic: icons, cooldown sweeps, counts, key /
  button glyphs); bottom centre the interaction prompt; bottom left messages, pickups and chat.
- **Emotes**: ten pixel bubbles (wave, heart, laugh, cheer, nice, huh?, look out!, sad, grr,
  sleepy) from the emote wheel, shown over your head on every screen in the zone.
- **Chat**: lines go to the whole world (feed) and show as bubbles over the speaker's head.
- **Titles** chosen on the character sheet show under your nameplate; **inspect** (V near a
  player) shows their look, Combat / Total level, HP, equipped gear and best skills.

## Feel and audio

- **Feel**: hit-stop (attacker + victim only, never a global pause), trauma-model camera shake,
  camera look-ahead with a vertical dead zone, hit-flash shader, slash arcs / hit sparks / dust /
  death poofs / heal and level-up bursts from `assets/vfx/` (generated placeholders if missing),
  sprite-digit damage numbers (crits bigger, gold, "!"), low-health vignette + heartbeat,
  attack buffering and dash i-frames. Every tunable lives in `godot/data/tuning.json`.
- **Audio**: the `Audio` autoload (`AudioDirector`) plays named events from
  `assets/audio/sfx/manifest.json` with variation, pitch / volume jitter, polyphony limits and
  cooldowns; other players' and enemies' sounds are positional. Buses Master / Music / SFX / UI /
  Ambience (`default_bus_layout.tres`), volumes in Settings.
- **Music**: exploration themes per biome (ruins, caverns, Cinderworks, Galewell, Slackwater,
  Plumbless, Eaves) crossfading to combat music (enemies near / recent fighting), boss themes for all six
  bosses, and a title theme.
- **Ambience and effects**: ambience beds per biome (crossfaded when you change biome), a
  wall-slide loop, per-surface footsteps (stone, moss, crystal, iron) synced to the run cycle,
  and sounds for every enemy, hazard, boss move and the waypoints.

## Lighting and atmosphere

The world is lit like a lantern-carrier's descent (`crates/client/src/nodes/lighting.rs`):

- **Ambient**: a `CanvasModulate` darkens the world canvas to a per-biome colour (the town a
  little brighter); HUD, toasts and menus are on canvas layers and never darkened. Boss fights
  shift it by phase (the Colossus' arena cools and dims, the Great Kiln heats up and pulses in
  the last phase) and the lights gutter for a moment when a fight begins.
- **Lights**: a fixed pool of `PointLight2D` (20 on High, 8 on Low; additive, no shadows) is
  handed out every frame: every player's lantern first (each remote player is a moving light
  too), then bosses and short light pops from hits, kills and heals, then the zone's own
  sources (lanterns, crystals, glowing mushrooms, furnaces, crucibles, the forge, the merchant,
  shrines and waypoints, which brighten once activated) by distance to the view, plus glowing
  projectiles. Sources are plain structs in reused vectors (no per-frame allocation), each
  light has an additive halo so it also reads in open air, and fire flickers subtly (High).
- **Readability**: VFX, projectiles, telegraphs, shields, loot and enemy glow overlays (eyes,
  cores, flames) are unshaded; characters and enemies partly undo the ambient through the
  hit-flash shader (`lantern_lift`), so nothing that matters goes dark. Parallax layers are
  unlit and authored for a far > mid > playfield value order, with a fog band and light shafts.
- **Ambient particles** per biome: spores and dust (ruins), crystal motes (caverns), rising
  embers and falling ash (Cinderworks), grit and teal motes (Galewell), rising drowned lights and
  salt mist (Slackwater). Off turns all of it off (flat, fully lit world).

Cost (debug build, software GL under xvfb, 640x360): about 3 ms per frame on top of Off, and
about the same on Low and High; on a GPU it is negligible.

