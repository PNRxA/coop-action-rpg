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

- The whole of `scripts/smoke.sh` and `critical-path` haven't been run; nobody but its makers has read the diff.
- An older game and an older server were tried with the stages `old-client` and `version-mismatch`, which stand in for them, not with a build of 0.5.2.
- Nobody has listened to the music and the sounds; they are measured. About 4,560 ElevenLabs credits used for the region in all.
- No new named gear (each piece needs a look of its own).

## Limits of tests that moved, and why (the reasons stand beside each number)

- Forged gear above level 66: hits to live x2.65 instead of 2.6; a tier more than twenty levels outgrown: kills x1.1 instead of 1.2.
- The deeds' coins 9,000 instead of 8,200 (seven acts instead of six); the main chain up to 50 instead of 40 (it is 44).
- A tonic may cost a quarter of a kill above level 66 instead of 0.3: its price stops at the skill cap, what foes carry doesn't.
