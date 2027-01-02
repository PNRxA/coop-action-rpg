# The Eaves: where it stands

Act 7 ([EAVES.md](EAVES.md)) is built and ready to be looked at. Delete this file when it lands.

1. **Merged with main** (up to 680fbd49: bestiary, afterlit bosses, armour pictures, weapon swings). Protocol 33 (why: `crates/protocol/src/lib.rs`).
   Renumbered for it: the Caretaker is kind 106 and deed 67, five of its attacks 90 to 94, two furnishings 103 and 104.
2. **Foes placed, room gates, the story from end to end**: done. The bestiary has the region's 15 pages and a title for all of them beaten.
3. **The Caretaker**: 317 frames. Measured at its final health ([GAMEPLAY.md](GAMEPLAY.md#the-caretaker)): alone 5:08 and 5:15, one run of three not won in 15 minutes;
   3:12 and 3:18 with three, 2:43 twice with eight. Again with the weapons' own swings: alone 3 of 3, 4:52 to 5:31 in two or three tries; 3:18 with three.
4. **Smoke**: 35 stages passed after the merge with 7bc9c8b4; after the one with 680fbd49 24 of 25, those of the region among them. The 25th, `contrast`, fails on the
   Kite-Abbot's warning mark behind what hangs in front on the Gale Stair, which `claude/next-main` mends in efc69627. The region passes `contrast_check.py` in clear weather (draught and mist: before the second merge).
5. **The Trial** *Borrowed Light*: the pilot clears it alone in 3:52, three of them in 3:25 (Silver, a level 40 party, one run; another was cut off at 4:30 with three locks of four open).
6. **Watched in the game**: every mini-boss and rare foe once, warnings against the background; every bestiary page.

## Open

- The whole of `scripts/smoke.sh` and `critical-path` haven't been run.
- An older game and an older server were tried with the stages `old-client` and `version-mismatch`, which stand in for them, not with a build of 0.5.2.
- Nobody has listened to the music and the sounds; they are measured. About 4,560 ElevenLabs credits used for the region in all.
- No new named gear (each piece needs a look of its own).

## Limits of tests that moved, and why (the reasons stand beside each number)

- Forged gear above level 66: hits to live x2.65 instead of 2.6; a tier more than twenty levels outgrown: kills x1.1 instead of 1.2.
- The deeds' coins 9,000 instead of 8,200 (seven acts instead of six); the main chain up to 50 instead of 40 (it is 44).
- A tonic may cost a quarter of a kill above level 66 instead of 0.3: its price stops at the skill cap, what foes carry doesn't.

## A second pair of eyes

Read: the daylight rules, lamps, the Caretaker, the foes and mini-bosses, what the wire and the saves carry, the main quests. Only skimmed: the
Trial's room, deeds, item and balance numbers. Not read: the pilot, the art tools, the sheets.

**Over a bad connection** (`scripts/feel.sh dust --net="150 30 3"`; 80, 150 and 250 ms each way with jitter and loss, four clients, a minute each): nobody fell
through a ledge they saw, in 24 falls that came as the light went. What bears a player and what they see is one number on their own screen. Two
screens turn a lamp's light on and off as far apart as the way is long (0.12, 0.20, 0.31 s at the 95th percentile), so a friend may be
shown on a ledge that is gone here, for up to about half a second (80 ms) to a second (250 ms).

**On foot**, real keys steered by what the log and pictures said, damage on, the finished character of
`tests/fixtures/characters/v0.4.1-finished.json` (everything Epic and +10: too strong to judge how hard a fight is). Starts by console: each
section was entered by `goto`, not walked to from the one before.

| | Seen |
| --- | --- |
| The Long Rope | Sign, light and tip come at the right moment for each of the three kinds. A fall: 4 s and the wait for the light (at the shaft), 5 to 10 s (at the lamps) |
| The Rafter Walk | The walking light: 12 s over, up to 19 s of waiting for it. Each lamp span takes 2 of its 8 s. A fall into the net 12 s, to the very bottom 18 s and its foes |
| The Caretaker | Red teeth on the floor everywhere but in a light, arrows over the cold lamps, the sheet arches over whoever is in one |
| Borrowed Light | Two games, each its part, all four locks in 1:47 with the foes taken away; the first lock also with them |

Not done: the Landing, the Covered Rooms, the Lumber Room and the Clock Case on foot; the fight won by hand at a fitting strength; the Counterpoise before the
far door; real distance between two computers.

To decide:

- **The far door.** Whoever had finished act six before the update finds the Counterpoise back in front of it. Recommended: the door stands open for who has beaten it once.
- **The clock between computers.** A game keeps its own clock if it is less than two seconds from the server's (`Welcome::server_time` is whole seconds), so its shafts may open up to
  almost two seconds before or after the zone's own, and the Bellman's Beat may tap beside the quarterjacks' stroke. Recommended: send milliseconds, while protocol 33 is still new.
- **First Morning** is 226 208 238 in [EAVES.md](EAVES.md) and 255 206 150 in the game.
- **The pilot** can't get out of the pit at the second lock of Borrowed Light (two pilots, 4 minutes, 33 slips): it tries four tiles up instead of two to the side.
