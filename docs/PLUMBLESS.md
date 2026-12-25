# The Plumbless (act 6)

The design of the sixth biome and act: the one place its names, ids and numbers are fixed. How each
part works in detail is in the document of its system ([LEVELS.md](LEVELS.md), [GAMEPLAY.md](GAMEPLAY.md),
[QUESTS.md](QUESTS.md), ...).

## The idea

Everything in the Underways that is lost sinks: warmth, breath, water, light. The Slackwater's far
shore is where that stops, because past it there is no *down* left. The old plumbwrights knew: the
Underways were never dug. They were **hung**, street by street, from lines, over an open dusk that has no
floor, and kept level by one great balance. Where a line has gone slack, weight comes loose.

For years the Falselight kept every light that sank. Now they all cross at once, and they weigh
something. The balance has tipped. In Lanternrest a kettle hangs in the air above its hook, and the
first new spark in years, who came up too light, has fallen *off* the world. You go down after them,
to the bottom of everything, and find it is a sky.

**Look.** A wide orchid dusk with faint far lights *below* you; in front of it night-blue dressed stone with a
pale silver lip, and buildings, lamps and stairs that hang head-down from plumb lines. Long verticals,
taut lines, bobs, counterweights, floating slabs.
**Sound.** Glass, a slow detuned music box, taut wire, big iron moving far away, a lot of silence.
**Tone.** As the rest of the game: dry, kind, a little sad.

| | Colour family (`tools/artgen/redraw/dusk_kit.py`) |
| --- | --- |
| Air / backdrop | orchid and plum dusk, deeper to magenta-black at the top, faint primrose lights near the bottom |
| Rock | blue-black night slate, dressed blocks (straight coursed masonry, unlike any other biome's rock) |
| Lit edge | silver-lilac, thin and even (a mason's edge, not a crust) |
| Metal | dull pewter and lead |
| Accent | pale starlight, primrose white (`STAR`); oxblood red thread and wax seals, small |

Never: green or teal (Galewell, Slackwater, ruins), cyan frost (caverns), brass and orange (Cinderworks).

## The mechanic: hollows

A **hollow** is a rectangle in a zone where weight has come loose (`crates/sim/src/weight.rs`). It moves nobody by itself; it
changes how heavy a *player* is. Foes, loot and shots don't care.

| State | Gravity | A full jump | Falls | Feet |
| --- | --- | --- | --- | --- |
| ordinary | x1 | 3.3 tiles | 380 px/s | x1 |
| **light** | x0.42 | 7.9 tiles | 160 px/s | x1 |
| **heavy** | x1.6 | 2.0 tiles | 500 px/s | x0.85 |

- Kinds: always `light`, always `heavy`, or **turning**: light, a chime and a warning of 1.6 s, then heavy, and
  back, on the shared wall clock like tides and vents: nothing is sent. The change itself takes 0.8 s, so nobody
  drops like a stone.
- Dashes, runs, coyote time and jump buffering stay as they are. Knockback and pogo bounces fly further in a
  light hollow and shorter in a heavy one. Nothing about weight hurts by itself.
- **Reading it**: motes drift slowly *up* in a light hollow and stream *down* in a heavy one, the edge of the hollow
  is a dotted line, and the plumb lines (`prop plumb_line`) hanging in it float slack or hang dead straight. Before a
  turn the motes stop and the lines tremble. Never colour alone, no flash; the chime has a caption; motes follow
  the graphics setting, the edge and the lines don't go away.
- Zone text: `hollow <w> <h> light|heavy|turn [period] [phase]` from the cell at its bottom-left;
  `hollow <w> <h> scale` belongs to the arena's boss (as `flood` did).
- Design rule: up to **7 tiles** for a ledge in an always-light hollow or a turning one (plan 6); heavy hollows
  must never hold the only way on unless a step of 1 tile does it. In a turning hollow a player can always wait.

## Zones

| Id | Name | Level | What |
| --- | --- | --- | --- |
| `loose_stair` | The Loose Stair | 59 | from the False Harbour's west door (opens once the Falselight is down). Teaches: a light hollow over a stair with a gap (nothing to fear below), a heavy one on flat ground, then a turning one with a bob to read. Thudkins, a glintwing. A shrine if the walk needs one. |
| `riggers_rest` | Riggers' Rest | 60 | the rest stop: waypoint, shrine, camp-fire, Edda Trice; a rigger's loft of winches. No fights. |
| `upside_row` | Upside Row | 61 | a street built head-down: walk on ceilings' undersides, doors overhead, climb through light hollows. Farthing is stuck up there. Lacunas, thudkins, two splicers. |
| `slack_lines` | The Slack Lines | 62 | wide spans of rope and slab over the dusk, turning hollows between; falling is not death: ledges and a light hollow bring you back up. Glintwings, lintelhobs, splicers, two thudkins. Secret wall down to the Assay. |
| `assay_room` | The Assay | 63 | optional, secret: where the plumbwrights weighed things. The Assayer, two chests. |
| `long_plumb` | The Long Plumb | 64 | a deep shaft down along the greatest line, then two room-gated halls. Lodehulks, splicers, everything. A shrine before the boss. |
| `great_balance` | The Great Balance | 66 | the boss's arena: The Counterpoise. |

Biome key **`dusk`** (`Biome::Dusk`, tileset `dusk_tiles`, backdrops `dusk_bg_far|mid|near`, `fog_dusk`, `gate_dusk`,
`signpost_dusk`, `waypoint_dusk`, map plate, door surround).

## Foes

Feet anchor, size = hurtbox. All regular kinds: no `respawn`. Every wind-up at least 0.45 s with a row of its own,
held on its last frame.

| Id | Key | Name | Archetype | Size | What it teaches |
| --- | --- | --- | --- | --- | --- |
| 26 | `thudkin` | Thudkin | `leaper` | 22x22 | A squat plumb-bob on two stone feet. **Bound** (45): squats, marks a spot, springs in an arc onto it; a short thud wave leaves both ways. Move off the mark, jump the wave, hit it while it is sunk in. |
| 27 | `glintwing` | Glintwing | `sniper` | 22x14, flies | **Punishes standing far away.** Hangs high, looks at the *farthest* player in sight, a thin line, then one fast star-bolt (**Glint** 46; can be struck back). After it, it sinks to head height, spent. Nobody within reach of it is ever its target while someone is farther. |
| 28 | `lacuna` | Lacuna | `blinker` | 14x34 | **Punishes distance.** A person-shaped hole in the dusk. From afar it folds away and a ring shows where it will step out beside you (**Step** 47), then one posed cut (**Reave** 48). Then it is solid and open. |
| 29 | `lintelhob` | Lintelhob | `bearer` | 28x26 | **Armoured above and behind**: carries an arch's keystone on its back. Slashes from behind, down-slashes and lobbed shots ring off; its front is soft, which is where it butts (**Stoop** 49, a short heavy box). After a butt the stone has slipped: open all round. |
| 30 | `lodehulk` | Lodehulk | `crusher` | 32x42 | **Punishes hugging.** Within 60 px of it you are heavy (x1.6). Raises both fists, then **Press** (50): a ring 64 px round, on the ground and in the air. Hit and step out. |
| 31 | `splicer` | Splicer | `splicer` | 16x22 | **Works with others.** Hides behind its friends and ties a red line to the nearest (**Splice** 51): while the line holds, that foe takes 30 % of a hit. Any hit on the splicer, or 180 px between them, snaps it. |
| 32 | `assayer` | The Assayer | `blinker` | 18x40 | The elite lacuna of the Assay: steps twice, and slings a weight (**Throw** 36). |
| 33 | `counterpoise` | The Counterpoise | `boss`, style `scales` | 56x84 | the act's boss |

Projectiles: 25 `thud_wave` (ground), 26 `glint_bolt`, 27 `press_ring`, 28 `assay_weight`, 29 `pan_wave` (ground),
30 `counterweight` (lobbed), 31 `plumb_fall` (falls on a mark).

### The Counterpoise

The Underways' own scale, which learned to want. A pillar of dark stone and lead that walks on its plinth, a
beam for shoulders, a pan on chains for each hand, and one star-white eye at the pivot. Every light that crossed
sits in its pans.

- **Pan** (52): one pan is hauled up over a marked spot, then dropped; waves both ways along the floor. Jump them.
- **Swing** (53): both chains drawn to one side, then a low sweep in front. Jump it, or be behind.
- **Tip** (54), the biome's mechanic: the beam tilts and holds (the tell); then for about 6 s the side of the *low* pan is
  **heavy** and the other **light**. The eye opens at the pivot (extra damage): from the light side a jump reaches it, from
  afar everyone does. It lobs weights meanwhile from phase 2. The beam swings level again with a wave both ways.
- **Weights** (55): lobbed counterweights, one player after another. Can be struck down.
- Phase 2: **Summon** (glintwings and thudkins asleep in the arena) and **Plumbfall** (56): bobs drop on marked spots.
- Phase 3: its line snaps and the pillar comes off its plinth. **Whirl** (57): it spins across the arena, pans out,
  low enough to jump. Pans fall twice.

Goals: solo typical gear 2 to 6 attempts and a winning fight of 4 to 5.5 minutes; forged gear over 2 minutes.

## Sheets (`tools/artgen/redraw/dusk_foes*.py`)

Rows by kind (frames 2 to 6; boss death 8). fx in brackets.
- `thudkin` 40x40: `idle walk windup leap recover hurt death` [`thudkin_wave` row `roll`]
- `glintwing` 48x48 centred: `glide windup shoot recover hurt death` [`glintwing_bolt`]
- `lacuna` 48x48: `idle walk fade appear windup reave recover hurt death` [`lacuna_ring`]
- `assayer` 64x64: as `lacuna` + `throw_windup throw` [`assayer_weight`]
- `lintelhob` 48x48: `idle walk windup stoop recover hurt death`
- `lodehulk` 64x64: `idle walk windup press recover hurt death` [`lodehulk_ring` 128 px across, transparent middle]
- `splicer` 40x40: `idle walk windup splice recover hurt death`
- `counterpoise` 192x160, feet (96,159), packed: per phase (`_2`, `_3`) `idle walk pan_windup pan swing_windup swing
  tip_windup tip heave lob hurt`; phases 2 and 3 `gather cast`; phase 3 `whirl_windup_3 whirl_3`; `rest roar death`
  [`counterpoise_weight` rows `fly burst`, `counterpoise_plumb`, `counterpoise_wave` row `shockwave`].
  `meta.points`: the eye per phase and pose (`eye*`, `eye_tip*`, `eye_rest`), as the Falselight's lamp.

## People

- **Edda Trice** (`edda`), the last rigger. Sixty, small, wiry, one eyebrow always up, a coil of line over the shoulder, a pewter bob on a
  cord. Talks in weights and measures, and hates approximations. In Riggers' Rest.
- **Farthing** (`farthing`), the spark you waved at. Child-sized, all hair and coat, ballast stones in every pocket, a line round
  the waist so they don't drift. Asks everything. They/them. Upside Row, later Riggers' Rest, at the end Lanternrest.

## Main line (act 6, orders 30 to 37)

`loose_ends` (Wick: the kettle that floats; the new spark is gone), `riggers_rest` (Edda, light the beacon),
`half_a_farthing` (Upside Row: find Farthing), `dead_weight` (thudkins and lodehulks; bring Edda lead), `what_holds_it_up`
(home: Tamsin's oldest map is upside down, Bran remembers the anchor), `the_long_plumb`, `the_counterpoise`, `even_keel`
(level the balance with Edda; home with Farthing; title **Plumbwright**).
Sides: `true_vertical` (Edda, combat with lintelhobs), `loose_change` (Farthing, Angling or Scrounging; the Kiteling),
`the_assay` (Edda; the secret room), `night_bells` (Fen, Foraging), `line_and_sinker` (Nell, Delving), `cut_the_cord` (Hask, splicers, optional co-op).

## Numbers

| What | Ids |
| --- | --- |
| Trophies (drops) | 983 Thud Lead, 984 Glint Pinion, 985 Lacuna Scrap, 986 Keystone Chip, 987 Lode Heart, 988 Oxblood Line, 989 Assay Weight, 990 Counterpoise Eye |
| Gathered (node tier 9, level 50) | 1005 Starlead (`starlead_seam`, sprite `starlead`), 1019 Duskbell (`duskbell`, `duskbell`), 1037 Plumbwright's Pewter (`fallen_counterweight`, `counterweight`), fish 1041 Glass Loach and 1042 Lanternless (`dusk_pool`, `dusk`) |
| Refined | 1113 Starlead Bar |
| Meals, tonic, bomb | 1213 Loach Broth, 1214 Lanternless Pie, feast 1225 The Level Table; tonic 1304 Plumbline Bitters; bomb 1326 Lead Bomb |
| Notes | 1360 Starhung Arms, 1361 The Level Table |
| Tier VI **Starhung**: melee | 1441-1448 (short blade, long blade, maul, pike, dagger, hatchet, staff, scythe) |
| ranged | 1463 bow, 1464 arbalest, 1465 sling; weapon looks 54, 55, 56 |
| armour | 1541 hood, 1542 coat, 1543 leggings, 1544 cloak |
| Relics | items 738-743, nums 38-43: Plumb Bob, Loose Thread, Lead Heart, Star-Glass Loupe, Even Scale, Eye of the Counterpoise (boss) |
| Companions | 21 `pennyweight` Pennyweight (a tiny walking scale; boss), 22 `kiteling` Kiteling (a paper-kite creature on a line; Farthing's `loose_change`) |
| Looks | set `rigger`: headgear 48, top 48, bottom 32, cape 29, hip 17; set `counterpoise` (boss): headgear 49, top 49, cape 30, face_acc 19 |
| Furnishings | 84 `plumb_mobile` (ceiling), 85 `upside_lamp`; the boss's trophy |
| Titles | `plumbwright` (story), `levelheaded` (all side quests' finisher `the_assay`) |
| Icons | materials `mat_thud_lead mat_glint_pinion mat_lacuna_scrap mat_keystone_chip mat_lode_heart mat_oxblood_line mat_assay_weight mat_counterpoise_eye ore_starlead herb_duskbell mat_pewter fish_glass_loach fish_lanternless bar_starlead`; `meal_loach_broth meal_lanternless_pie feast_level_table tonic_plumbline bomb_lead`; `gear_starhung_{shortblade,longblade,maul,pike,dagger,hatchet,staff,scythe,hood,coat,leggings,cloak}`; `relic_{plumb_bob,loose_thread,lead_heart,star_glass_loupe,even_scale,counterpoise_eye}` |
| Props | `plumb_line` 16x64 hanging (`light turning heavy`), `turn_chime` 16x32 (`idle ring`), decorative `hung_lamp` 16x48, `rigger_winch` 48x48, `lead_stack` 32x32, `inverted_door` 32x48, `star_jar` 16x16, `scale_pan` 48x64, `slab_chain` 16x48 |
| Sounds (events) | `hollow_turn hollow_light hollow_heavy`; `thudkin_windup thudkin_land thudkin_death glintwing_aim glintwing_shot glintwing_death lacuna_fade lacuna_step lacuna_reave lacuna_death lintelhob_butt lintelhob_clang lintelhob_death lodehulk_lift lodehulk_press lodehulk_death splicer_tie splicer_snap splicer_death assayer_step assayer_throw assayer_death`; `poise_roar poise_pan poise_swing poise_tip poise_level poise_heave poise_whirl poise_line_snap poise_death`; `ambience_dusk` |
| Music | `exploration_dusk`, `boss_counterpoise` |

Skills and Combat stop at 50 as before. Zones run to 66, drops to item level 68; Starhung is worn at Combat 50 and made at item level 58.
