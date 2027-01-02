# The Eaves: where it stands

Act 7 ([EAVES.md](EAVES.md)) is built and ready to be looked at. Delete this file when it lands.

1. **Merged with main (0.5.2)**: done. All unit tests and clippy pass. Protocol 33 (why: `crates/protocol/src/lib.rs`).
2. **Foes placed, room gates, the story from end to end**: placed in all zones; the Clock Case's two halls are shut by room gates.
3. **The Caretaker**: 317 frames instead of 164, every move with its in-betweens (cloth, twigs and keys come later than the body), looked at in the game in all phases. Measured
   ([GAMEPLAY.md](GAMEPLAY.md#the-caretaker)): alone 5:08 to 5:15 in one to three tries; 3:12 with three and 2:39 with eight, a little less health than now.
4. **Smoke, balance, docs**: `daylight-walk`, `boss6`, `boss6-coop`, `quest-eaves`, `quest-ff`, `trials-solo`, the six `kind-*` and 15 other stages pass; `contrast_check.py` passes for the region in all its weathers;
   perf scenes `combat-eaves`, `boss6`. To do: the whole of `scripts/smoke.sh`.
5. **The Trial** *Borrowed Light*: built on the Twinlock's locks; the pilot clears it alone in 3:52, `trials-solo` has it. A party hasn't been measured.

Last: a review of the whole diff by somebody with fresh eyes.

## Open

- The whole of `scripts/smoke.sh` and `critical-path` with the new zones haven't been run; nobody but its makers has read the diff.
- The Trial was tried alone only; the Caretaker with parties in one run each, before its health went from 3,000 to 3,200.
- Old Bellpull, the Tallboy, Half-Past, the Good Chair and the rare foes fight in tests and smoke stages; of the mini-bosses nobody has watched a fight.
- Nobody has listened to the music and the sounds; they are measured. 4,558 ElevenLabs credits used for the region in all (3,273 of the 6,000 allowed since).
- No new named gear (each piece needs a look of its own).

## Limits of tests that moved, and why (the reasons stand beside each number)

- Forged gear above level 66: hits to live x2.65 instead of 2.6; a tier more than twenty levels outgrown: kills x1.1 instead of 1.2.
- The deeds' coins 9,000 instead of 8,200 (seven acts instead of six); the main chain up to 50 instead of 40 (it is 44).
- A tonic may cost a quarter of a kill above level 66 instead of 0.3: its price stops at the skill cap, what foes carry doesn't.
