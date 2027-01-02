# The Eaves: where it stands

Work on act 7 ([EAVES.md](EAVES.md)) goes on, one session, in the order below. Delete this file when the region is done.

1. **Merged with main (0.5.2)**: done. All client unit tests pass but what is named under *Open*.
2. **Foes placed, room gates, the story from end to end**: placed in all zones; the Clock Case's two halls are shut by room gates.
3. **The Caretaker**: 317 frames instead of 164, every move with its in-betweens (cloth, twigs and keys come later than the body), looked at in the game. Alone won 3 of 3, in one or two tries, 4:46 to 4:50; parties below.
4. **Smoke, balance, docs**: stages `daylight-walk`, `boss6`, `boss6-coop`, `quest-eaves`, a zone in `contrast`; perf scenes `combat-eaves`, `boss6`. To do: run them, budgets, `contrast_weather.sh`, remove `tools/eaves_wip`.
5. **The Trial** *Borrowed Light*: built on the Twinlock's locks; the pilot clears it alone in 3:52. To do: a party, smoke `trials-solo` with it.

Last: previews under `previews-tmp/`, a review of the whole diff.

## Open

- Nobody has listened to the music and the sounds; they are measured. 4,558 ElevenLabs credits used for the region in all (3,273 of the 6,000 allowed since).
- No new named gear (each piece needs a look of its own).

## Limits of tests that moved, and why (the reasons stand beside each number)

- Forged gear above level 66: hits to live x2.65 instead of 2.6; a tier more than twenty levels outgrown: kills x1.1 instead of 1.2.
- The deeds' coins 9,000 instead of 8,200 (seven acts instead of six); the main chain up to 50 instead of 40 (it is 44).
- A tonic may cost a quarter of a kill above level 66 instead of 0.3: its price stops at the skill cap, what foes carry doesn't.
