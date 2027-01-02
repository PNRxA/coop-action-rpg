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

Each keeps the moves, size, health, level and loot of the one it remembers. What makes it harder: the new moves, and **chains**, one
move going over into the next without the usual pause.

## Rewards (no farm)

- First win: a deed each ([DEEDS.md](DEEDS.md)) that brings a trophy for the lodging.
- Every win leaves what the ordinary boss does, with the same wait of half a minute until something sleeps there again, in a longer
  fight. So there is no reason to fight it for loot, and nothing of it makes anyone stronger.

## How it is built (protocol 32)

- **A kind of its own that `remembers` another**: in `enemies.json` it says only what is different; the rest is laid over the other
  kind's entry. Wherever foes are told apart by kind (loot, quests, bounties, the compendium, challenges) it counts as that one
  (`EnemyDef::counts_as`).
- **Own moves** are data (`ai.boss.own`): wind-up, `beats` (when each frame of the strike's row begins: the picture is a function of
  the replicated time, so a blow lands when it is drawn), `hits` (boxes in front, from when to when), `fires` (marked spots and shots),
  `go` (how it moves), `warn` (the strip of floor that is marked), `reach` and `instead`. Rows are called `<name>_windup` and `<name>`.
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

The pilot of [GAMEPLAY.md](GAMEPLAY.md#bosses-measured) as the typical character of the arena's level, alone, 10 minutes of game time:
`LIT=1 BOSSES=<boss> RUNS=4 SECS=600 scripts/boss_measure.sh`.

| Boss (level) | Runs | Won | Winning fight | Best of the others |
| --- | --- | --- | --- | --- |
| Afterlit Colossus (30) | 4 | 1 | 3:28 | 5 %, 12 % and 13 % left |

## Tests

- `enemy_ai/tests_afterlit.rs`: every frame of every own move is shown, blows land on the frame that shows them, warnings are long
  enough and mark the floor they mean.
- `logic/foes_dodged.rs`, `afterlit_moves_leave_a_way_out`: for every own move at every place of every pattern, with whatever
  comes right after it, somebody who reacts a quarter of a second late, decides six times a second and neither dashes nor strikes gets through unhurt (a
  search with the real controller).
- `zone_sim/tests/afterlight.rs`: the choice, mid-fight, after a loss, a win and an empty zone.
- Smoke stages `afterlight` and `afterlight-coop`. `--afterlit` (game, or `--sim-flags` of a server) has it burn all the time.
