# Afterlit bosses

A region's boss can be fought again as its hall remembers it: the same creature before it broke, with a body, moves and a
rhythm of its own, in a fight that is harder by what it does and not by a longer bar.

Code: the fight `crates/sim/src/enemy_ai/afterlit.rs` and the boss's entry in `godot/data/enemies.json`, the choice
`crates/sim/src/zone_sim/afterlight.rs`, in the game `crates/client/src/{logic,nodes/game}/afterlight.rs`; art
`tools/artgen/redraw/afterlit_*.py`, `afterlight.py` and `furnish_afterlit.py`.

## Playing

- **The afterlight** stands outside the arena's gate: an iron hoop with light in it and no lamp. It shows to whoever has beaten the
  boss, and to everybody while it is open.
- **Up** opens a small menu: open it (the boss behind the gate becomes the afterlit one, there and then, asleep), close it (as it is
  again), your best times. Keyboard, mouse and gamepad as in every such menu.
- **It counts for everybody in the zone.** Who has never beaten the boss can't open it, but can close it, and can fight and win
  beside those who did: that counts as beating the boss, too.
- Nobody can change it while the boss is awake. A lost fight leaves it open for the next try. It goes out when the
  afterlit boss falls and when everybody has left the zone; then the boss is the ordinary one again.
- **Times** run from the roar to the fall, one best alone and one in company. Who came in later has the win but no time.

## The bosses

| | Body | New moves | In the room |
| --- | --- | --- | --- |
| Afterlit Colossus | its battlement whole, a beacon burning in it, no moss, and the lamp-post it lit the road with | **Reap**: wound up low to one side, then the post swept along the floor in front; jump it or be behind. **Plant**: held high, then driven into the floor; lamps of light stand up out of marked spots on both sides, from phase 2 a second row in the gaps of the first | Road Lamp |
| Afterlit Kilnwraith | a chimney of four flues on its back, feet under it, a blower's pipe as long as itself | **Blow**: cheeks full, pipe up, then two bubbles of glass, one low to jump, one high to run under (strike them and they are gone), from phase 3 a third. **Shut**: claws thrown wide, then clapped; doors of fire run in from both ends of the hall, to be jumped one after the other | Glass Float |
| Afterlit Soughmother | a long tail with a great bell at its end, a crest of plumes, ribbons and chimes on her wings | **Knell**: the bell swung up over her back, then down in front; a wave to both sides, in phase 3 a second one from its bounce. **Furl**: shut in her own wings, then out of them in a ring of plumes with gaps, from phase 2 a second ring in the gaps | Quiet Bell |
| Afterlit Falselight | its tower whole in every phase, bands freshly painted, warm light, a vane, flags and a brass foghorn on the gallery | **Landfall**: the tower leans back over its tail, then comes over and down in front, lamp first; a wave to both sides, from phase 2 marked spots under everybody. It lies there for more than a second: the opening. **Foghorn**: claws over its ears, the horn swells; three blasts along the floor, long, short, long, in phase 3 one behind it, too | Harbour Horn |
| Afterlit Counterpoise | gilt, whole in every phase, a sun in one pan and a moon in the other, an arch of seven stars over its eye (more of them lit in each phase), its line never cut | **Lend**: the pan with the sun is drawn in, then slides out along the floor on its chain and comes back: jump it twice. From phase 2 a wave runs on from where it stops. **Settle**: it looks up its line, is hauled up by it, hangs, and is let go; a wave to both sides, in phase 3 two | Day and Night |

Each keeps the other moves, the size, level and loot of the one it remembers, and has less health (the Colossus 7 %, the Falselight 15 %, the Counterpoise 22 %, the Soughmother 33 %, the Kilnwraith 37 %: the moves are what is hard). It is a number of its own: when four of the ordinary ones got more, these stayed. What makes it harder: the new moves, and **chains**, one
move going over into the next without the usual pause.

## Rewards (no farm)

- First win: a deed each ([DEEDS.md](DEEDS.md)) that brings a trophy for the lodging. All five: the title "the Remembrancer".
- Every win leaves what the ordinary boss does, with the same wait of half a minute until something sleeps there again, in a longer
  fight. So there is no reason to fight it for loot, and nothing of it makes anyone stronger.

## How it is built (protocol 32)

- **A kind of its own that `remembers` another**: in `enemies.json` it says only what is different; the rest is laid over the other
  kind's entry. Wherever foes are told apart by kind (loot, quests, bounties, the compendium, challenges) it counts as that one
  (`EnemyDef::counts_as`).
- **Own moves** are data (`ai.boss.own`): wind-up, `beats` (when each frame of the strike's row begins: the picture is a function of
  the replicated time, so a blow lands when it is drawn), `hits` (boxes in front, from when to when), `fires` (marked spots and shots),
  `go` and `sink` (how it moves, how high it is), `warn` (the strip of floor that is marked), `reach` and `instead`. Rows are called `<name>_windup` and `<name>`.
  A new move needs a number in `AttackId` and nothing else in code.
- **The choice is a prop** of the zone, `afterlight`. A player says how it shall stand, as with a lever; the zone exchanges the sleeping
  boss (the foe of the same id gets another kind, as with rare foes) and answers everybody with how it stands.
- (Since protocol 33 no older game gets in; what follows held for 32.) **Older games** (0.5.0 to 0.5.2) in the same zone don't know the kind: they show the ordinary boss with its name and its bar, and
  the moves and spots they don't know neither show nor hurt there. They are paid as for the ordinary one. An older *host* keeps the prop and does
  nothing with it; the game notices that nothing changed and says so. An older version that reads a saved zone puts the ordinary boss there.
- A save keeps wins and times in `afterlit`. An older version drops them when it saves that character.
- Assist options, outlines, high contrast, the calm picture and the flash limit treat the new moves like all others: they go through
  the same wind-ups, rims, marks and areas.

## Measured

The pilot of [GAMEPLAY.md](GAMEPLAY.md#bosses-measured) as the typical character of the arena's level, alone, 10 minutes of game time, 8 runs:
`LIT=1 BOSSES=<boss> RUNS=8 SECS=600 scripts/boss_measure.sh`. A run ends with the first win; aimed for is a win in about half of the tries.

| Boss (level) | Each piece an affix of its own (`GEAR=mixed`): runs won, tries won | Winning fight: median (all) | As they were tuned, the same affix on all four (`GEAR=alike`): runs won, tries won | Winning fight |
| --- | --- | --- | --- | --- |
| Afterlit Colossus (30) | 5 of 8, 5 of 16 | 3:56 (3:42-4:10) | 7 of 8, 7 of 19 (4 x Attack, 6500 health) | 3:04-3:34 |
| Afterlit Kilnwraith (42) | 8 of 8, 8 of 9 | 2:47 (2:39-3:46) | 7 of 8, 7 of 14 (4 x Move Speed) | 3:16-3:36 |
| Afterlit Soughmother (50) | 8 of 8, 8 of 8 | 2:39 (2:01-3:42) | 7 of 8, 7 of 13 (4 x Move Speed) | 3:06-4:26 |
| Afterlit Falselight (58) | 8 of 8, 8 of 8 | 3:39 (3:00-4:18) | 7 of 8, 7 of 12 (4 x Move Speed) | 4:02-4:50 |
| Afterlit Counterpoise (66) | 8 of 8, 8 of 8 | 3:58 (3:22-5:59) | 6 of 8, 6 of 11 (4 x Move Speed) | 5:04-5:45 |

So they were tuned on a character that few people have. The Colossus was much harder than meant (with its old 6500 health 1 of 8 runs, 1 of 23 tries, 4:24) and has 5500 now, as much less than the
ordinary one as before: nearer to the mark, still on the hard side of it. The others are easier than meant and are what they were; the Counterpoise was measured again with the same result.

Parties (`GEAR=alike PARTIES=3,8 RUNS=2`, real time over a server; the Colossus with its old 6500 health), every one won at the first try; falls are of all players and both runs:

| Boss | Three players | Eight players |
| --- | --- | --- |
| Afterlit Colossus | 2:37, 2:51 (1 fall) | 2:21, 2:21 (no falls) |
| Afterlit Kilnwraith | 2:51, 3:02 (1 fall) | 2:13, 2:15 (no falls) |
| Afterlit Soughmother | 2:25, 3:38 (2 falls) | 2:03, 2:35 (14 falls, mostly her swoop) |
| Afterlit Falselight | 3:44, 3:48 (no falls) | 3:12, 3:14 (no falls) |
| Afterlit Counterpoise | 4:04, 4:04 (no falls) | 3:40, 3:40 (no falls) |

For that each further player adds 20 hits to what staggers one (4 for the ordinary bosses: eight players kept it on its knees) and a little more health than
to other foes (`party_hp`), and with more than three players a move that marks spots under everybody marks one each. Alone nothing of it counts.
Frame time with eight players: scenes `lit-party8` and `lit5-party8` of `scripts/perf.sh`, 0.3 ms of game logic a frame, 575 and 606 nodes.

## Tests

- `enemy_ai/tests_afterlit.rs`: every frame of every own move is shown, blows land on the frame that shows them, warnings are long
  enough and mark the floor they mean.
- `logic/foes_dodged.rs`, `afterlit_moves_leave_a_way_out`: for every own move at every place of every pattern, with whatever
  comes right after it, somebody who reacts a quarter of a second late, decides six times a second and neither dashes nor strikes gets through unhurt (a
  search with the real controller).
- `zone_sim/tests/afterlight.rs`: the choice, its health for as many as are there, mid-fight, after a loss, a win and an empty zone.
- Smoke stages `afterlight`, `afterlight-coop` and `afterlight-halls` (the other four, one character each). `--afterlit` (game, or `--sim-flags` of a server) has it burn all the time.
