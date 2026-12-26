# The Eaves: where it stands (paused, unfinished)

Work on act 7 ([EAVES.md](EAVES.md)) was paused half-way. The branch compiles (`cargo check --all-targets`), but **the tests have not been run since everything was
merged**, and it is not ready to land. Delete this file when the region is done.

## Done

- **Mechanic**: shafts, sweeping shafts, wakelamps, dust ledges; the zone's simulation keeps the lamps' times and says changes as prop states (no new message). Drawing, collision,
  captions, hints, planners, player bot. Seen in the game at normal, low, calm and high contrast; tried at 150 ms and 2 % loss, and with a lamp's holder killed.
- **Art**: tiles, backdrops, props, nodes, six foes, the Caretaker, five mini-bosses, three rare foes, Nan and Whisk, companions, furnishings, 48 icons, two sets of looks, Daybright's weapon looks. `verify.py --reproduce` passed.
- **Sound**: 58 events, `exploration_eaves` (composed in code), `boss_caretaker`. 1,285 ElevenLabs credits used (155,025 to 156,310) of the 2,500 allowed. Checked by measurement; nobody has listened yet.
- **Levels**: all seven zones and the door out of the Great Balance; the route bot walked from the Long Rope to the Last Shutter and back (without foes).
- **Foes**: simulation, client, rewards of all of them. Seen in the game: dustkin, douser, swathe, castor, quarterjack.
- **Items**: node tier 10, food, bomb, Daybright (18 pieces), relics 60-67, loot up to level 76; a save of 0.4.1 that finished act 6 loads.
- **Story**: seven main and six side quests, lore, deeds, trophies, the stripe of morning. `quest-ff` and all six `--quest-play` ran to their end on the quests' own branch.

## Half done

- **Foes in the levels** were put there by a script only to test the quests (commit dd708fb1). Place them properly: wishes stand as comments in the zone files (`// foe`, `// place ... miniboss`), the Clock Case's
  two room gates too. `tools/eaves_wip/z1.py` to `z4.py` made the levels (paths in them are of the old machine; running them overwrites later edits by hand). Delete that folder at the end.
- `tools/eaves_wip/after_foes_merge.py` (never run): puts the six foes into the balance simulation, the bounties and the strays of darker worlds.
- `docs/LEVELS.md` has three placeholders for tables: `@REST@`, `@SIDE@`, `@MINI@`.
- The Caretaker's `BOSS_FIGHTS` numbers are copied from the Counterpoise.

## Next

1. All unit tests on the merged branch, then fix the known faults below.
2. Place the foes, then `mini_places`, `every_level`, `barriers`, `rest_walk`.
3. Look at the pincushion, the Caretaker, the mini-bosses and rare foes in the game.
4. Measure the Caretaker with the pilot: 1, 3 and 8 players, usual and forged gear. Goal: 4 to 5.5 minutes alone.
5. The Trial *Borrowed Light* (not begun), then the deeds that count trials.
6. Smoke stages for the region (walk, boss, boss together, contrast), perf scenes and budgets, the critical path.
7. Previews under `previews-tmp/` (none yet), the whole of `scripts/smoke.sh`, art check, a review of the whole diff, merge of `main` (last merged: b5de7f08).

## Known faults

Before the merge, client unit tests failed on the single branches (6 of about 1,300 on the mechanic's, 8 on the items', 16 on the foes'; not all looked into, some only for want of the others' parts):

- `no_stretch_without_a_rest_is_too_long`: Rafter Walk to Clock Case is 310.9 tiles, the limit is 310.
- `every_move_of_the_eaves_is_answered`: a castor comes off a wall too soon to be dodged. Untried idea: `BOUNCE` 0.4, `SQUASHED` 0.2, the pilot jumps at `cd < 0.3`.
- `a_named_foe_goes_the_whole_way` (needs the mini-bosses placed), `real_manifest_has_every_hooked_event`, `every_sound_is_classified_once`, `needs_match_what_there_is`,
  `names_stay_with_their_zones` and `names_with_room_grow` (world map), node spacing in `rafter_walk`.
- Smoke stage `quest-eaves` fails; cause not found.
- The way to the Lumber Room and back is long: 456 tiles.

To decide, since they loosen a test: two bounds for forged gear (hits 2.6 to 2.65 above level 66; outgrown tiers 1.2 to 1.1), the deeds' coins (8,200 to 9,000), the length of the main chain (40 to 50).
Left out: new named gear (each piece needs a look of its own).
