# Who runs the world

**The server simulates every zone that has players in it.** No player's game does so for others. The
server is a library inside the game of whoever hosts, and a program on a dedicated machine: one simulation serves both. Playing
alone, and going on alone after a lost connection, run the same simulation inside the game itself. There is one path.

| What | Who decides |
| --- | --- |
| Foes, bosses, statuses on foes, shots of foes, elites, rare foes | the zone's simulation |
| Boss gate, "cleared" and room gates, trial gates | the zone's simulation |
| Trials, world events in the zone | the zone's simulation |
| Your character, your hits on foes, damage to you | you |
| Levers, votes, secrets, chests, loot, XP, quests | you |

A player is only a player: whoever leaves, lags, freezes or crashes takes nothing along that others need.

## Parts

| Where | What |
| --- | --- |
| `crates/sim` (`coop-sim`) | Engine-free, no network, no clock of its own (`client/src/logic` re-exports it): `math`, `level`, `zone`, `world`, `enemy_ai`, `projectile`, `trials`, `sounding`, `world_events`, `tide`, `weight`, `daylight`, `rest`, `tuning`, statuses, the parts of `dusk`, `minis`, `balance`, `coop` that a zone needs, `body` (what `move_and_slide` did), `terrain` (rock, ledges, gates, lifts, crumbling ledges as they stand now), `zone_sim` (one zone), `content` (levels and data, compiled in) |
| `crates/server/src/zones.rs` | Runs one `ZoneSim` per occupied zone on worker threads; hands what players say in, what happened out |
| `client/src/nodes/game/local.rs` | The same `ZoneSim` when there is no server: ticked by the game, no delay |
| `client/src/nodes/enemy.rs` | Shows a foe. It decides nothing |

## A zone's simulation

```rust
ZoneSim::new(&Arc<Content>, Setup { zone, dusk, seed, from, clock, hooks, first }) -> Option<ZoneSim>
sim.enters(player, Visitor) / leaves(player) / state(player, &PlayerState) / hears(player, &GameEvent) / rests(player)
sim.tick(dt, clock) ; sim.take_out() -> Vec<Out>      // events in order
sim.states(full) -> Vec<EntityState> ; sim.kept() -> Kept   // snapshot; what the world store writes
```

- Fixed step of 1/60 s on the server; alone it is the game's own tick (pause and time scale work).
- What goes by the clock (platforms, vents, gusts and updrafts, tides, hollows, shafts of daylight, the quarterjacks' beat and Half-Past) goes by the server's, measured
  to hundredths of a second (`ServerMsg::Clock`; until it is, by the whole seconds of the welcome). Alone it stands still while a menu is open and goes
  on from there, not from where the wall clock is; in company nothing ever waits. Never keep a clock in an `f32`: Unix time has steps of 128 s there,
  and a test on a small clock doesn't show it (`crates/sim/src/testing.rs` holds both).
- **Everything in it is data of that zone**: room rules, darkness and test hooks too (`Rules`), for a server has many zones.
- Randomness is seeded (zone seed, spawner, life), so a run can be repeated from its inputs. That is what the unit tests do.
- What it says comes from `PlayerId::ZONE`. Everybody hears it, whoever caused it.
- **Hits**: `GameEvent::Hit` carries what only the attacker knows: damage, knockback, how long the foe is held (hit-stop), where a
  shooter stood, status, limning. Applied once for each (attacker, seq), as soon as it is heard, answered by `HitResolved` to all.
- **Its view of players**: `PlayerState` at 20 Hz with flags (in the air, spared by a duel, wisp that lures), `GameEvent::Lure`
  when a decoy stands, downed and revived events. Alone: every tick.
- **Wakelamps** (`daylight.rs`, the Eaves): shafts of light are functions of the clock, but whether a lamp still burns is memory, and the zone's:
  it knows who is beside one, counts down after they left (or were cut off), and takes and loses caps (`BrainEvent::CapLamp`, blows as
  `HazardTriggered`). Every change is told as the lamp's prop state (cold, tenths of a second left, held, capped with so many blows to go), and
  `Kept` has how it stands *now*, so newcomers and a zone that is made again go on from there. No message of its own. A game lights the
  lamp its own player is beside at once and counts down by itself; a word of the zone's never takes a ledge from under anybody in less than
  0.8 s, crumbling. Foes don't stand on dust; `ZoneSim::daylight` answers what is lit, and which lamp may be capped.
- **Terrain**: tiles are looked up by cell, so a foe costs the same in a large zone. `body::slide` has to give what the
  engine gives: `scripts/smoke.sh foe-physics` drives a real `CharacterBody2D` and ours side by side for every kind.

## The server

- Connections push into the zone's inbox, under the lock of its world. Worker threads (one for each core, but at least two and at most four) take a
  zone that is due, tick it without holding any world's lock, then take the lock briefly to hand out what happened. Nobody occupies
  a zone: no thread wakes.
- **Asleep**: the last player leaves, the zone is put down as `Kept` (what docs/WORLD_STORE.md writes to the disk, same format). Who
  comes next wakes it from there, after a restart too.
- **A zone that panics** is made again from its last published snapshot; three times within a minute, and it starts afresh; if that
  falls too, nobody simulates it until everybody has left (players still see each other there, and every gate but a trial's is open: nothing
  would open it any more). The other zones never notice. **One that is slow** loses time (it catches up five steps at most) and holds one
  worker, not the server.
- **A zone that hangs** in one step for three to four seconds has its thread given up and starts afresh on another; if it hangs again, nobody simulates
  it either. The given-up threads may never end: while two hang in one zone, it isn't simulated for whoever comes back to it. However many
  hang, two more are at work for the other zones.
- **A trial that has begun** is given up when its zone starts afresh or isn't simulated any more. Everybody in it gets a second
  `ZoneWelcome`, with `stale`, and their game takes them back to the Trial Gate.
- `ZoneWelcome` has everything for the first frame: foes, gates, shots in the air, the trial's and the event's state, the scaling.
- What only a zone may say (`zones::meant_for`: hits' outcomes, deaths, telegraphs, shots of foes, trial and event states...) is passed on
  from no player. Blows, decoys and requests to a trial go to the zone alone.
- Snapshots (`ServerMsg::EntityStates`) at 15 Hz, interest management and bundling: [ARCHITECTURE.md](ARCHITECTURE.md#co-op-layer-and-interest-management-protocol-v13).
- Protocol 31 is the first with this scheme; older games and servers are refused with a sentence, and refuse us with theirs
  ([ARCHITECTURE.md](ARCHITECTURE.md#transport-and-encoding)).
- Levels and data are compiled in. A game that hosts passes its own, so a changed level counts for host and guests alike.

## The game

- **One path**: `Game::handle_event` hears what happens and `Game::zone_states` how the foes stand, whoever says it. `Session::send` tells
  the server, or our own simulation if there is none. Alone, what it answers to a blow of ours is dealt with before the next one.
- **One's own hit is felt at once**, the host's and a guest's alike: flash, hit-stop, recoil, number and a push on the foe. What it takes is
  worked out by the zone's own rules on what we know of the foe (`EnemyNode::foresee`). A foe that dies by our own count (its health less our
  unanswered hits, `logic/own_hits.rs`) goes down at once, harmless and untouchable, and gets up again if the answer says otherwise (`[feel] wrong down`
  in the log, with the count). Its bar shows the blow at once. XP, loot and quests wait for the zone's word. A blow that the foe may yet foil doesn't
  count towards that: on one that dives or folds away, on one that can turn a guard to it (`EnemyBrain::may_foil`), on one that a choir is singing to.
  Those fall when the zone says so. A blow without an answer is forgotten after a few seconds: a zone that had to be made again has lost the last tick's.
- **Wind-ups**: a foe's warning is an event and starts when it arrives. Its strike is seen where the foe is drawn, and hits only there: at
  the server's place of 100 ms ago or more (`InterpBuffer`). A round trip shifts both alike. A warning that had to be sent again comes late, and its strike
  would come early: so a strike or a shot waits until the wind-up and a little more (`LEAD`) have passed since the warning was seen (`logic/warned.rs`).
  That holds for everybody, the host too, and rests on the zone never striking before its own warning is over (a test in `enemy_ai/tests.rs`).
- **Set down or running**: a foe that changes places in a fight, or is put back at home, is there at once; one that runs never hops, however late its
  snapshot. No message says which it was: what the foe does there tells how far it can have come by itself (`EnemyBrain::reached`, `InterpBuffer::leaps`).
  One nobody told of for more than a second (it was out of range) is where it is.
- **Losing the connection**: a local simulation starts from what is on the screen (foes, shots in the air, trial, event, gates, scaling) and is given
  our own unanswered hits. Coming back drops it.
- **Alone**: the simulation's states are shown as they are, without the 100 ms of interpolation.

## Looking into it

- Every line a zone logs is at debug, target `zone`, on a server: `RUST_LOG=info,zone=debug`. Alone the game prints them as its own.
- `--sim-flags` gives a server the test hooks the game takes as flags (`--enemies`, `--respawn`, `--mini`, `--rare`, `--elite-seed`, `--all-elite`, `--world-event`), and `--trip=<zone>:<secs>:<panics>`: that zone panics so often once it has run for so long (`trial-l-*`: the first whose name begins so).
- `--interp-log` says how evenly the foes come to a screen, `--block-after=SECS:FOR` stops a game's main thread.
- `scripts/feel.sh dodge|hits|downs` measures how a fight feels at a distance ([below](#how-a-fight-feels-at-a-distance)); `--feel-log` prints what it reads.
- Smoke stages: who goes in the middle (`gone-fight`, `gone-boss`, `gone-trial`, `world-event-hunt`, `two-zones`, `host-stands`), who comes
  (`first-frame`, `trials-latejoin`), nobody left (`left-fight`, `kept-boss`), nobody there (`lost-boss`),
  a bad connection (`dodge`, `wrong-downs`).

## How a fight feels at a distance

`scripts/feel.sh` starts a server and headless games in real time on one machine and delays their messages with `netsim` (75 ms each way is a round
trip of 150 ms; a loss of 2 % holds everything behind a lost message back for 200 ms). Every game logs what its own screen shows (`--feel-log`),
to the frame (17 ms). "Before" is the build in which the first player in a zone ran its foes, with the same probe. In `dodge` and `hits` one player
has no delay (before: the one who ran the foes) and the other has the connection in the table. The machine had 4 cores and a load of 0.3 to 1.8
in `dodge` and `hits`; other work ran beside some of the `downs`, whose load is in the table: they count, they don't time.

### Time to dodge

From the first frame of a warning to the first in which its strike or shot can hurt, less the wind-up the foe has by definition: min / p5 / median in ms.
Below zero is too early. (123 blows of a boss, 650 to 654 in melee, 345 to 351 shots in each case, 160 s.)

| Whose screen, connection | | boss | melee | shots | early by more than a frame |
|---|---|---|---|---|---|
| far, 0 ms | before | -17 / -17 / 18 | -19 / -1 / 30 | -3 / 0 / 181 | 1 of 1126 |
| | now | 52 / 52 / 66 | 52 / 55 / 64 | 52 / 62 / 216 | 0 of 1125 |
| far, 150 ms | before | 9 / 18 / 45 | -28 / -1 / 35 | 9 / 14 / 181 | 1 of 1126 |
| | now | 52 / 52 / 66 | 52 / 55 / 64 | 52 / 62 / 216 | 0 of 1118 |
| far, 150 ms, 2 % loss | before | -169 / -100 / 52 | -219 / -118 / 20 | -186 / -3 / 181 | 85 of 1128 |
| | now | 52 / 52 / 66 | 52 / 54 / 64 | 60 / 63 / 216 | 0 of 1120 |
| near (before: runs the foes) | before | -10 / -4 / 11 | -21 / -5 / 2 | 10 / 14 / 181 | 5 of 3380 |
| | now | 52 / 52 / 65 | 52 / 54 / 64 | 52 / 62 / 216 | 0 of 3366 |

The whole time, median: boss 952 ms (before 869 to 945 far, 911 near), melee 614 (545 to 566, 545), shots 766 to 769 (725 to 731, 731).

### One's own blow

From the frame of the blow to what the foe shows of it, median / p95 in ms, 300 s. A minus is the same frame.

| Whose screen, connection | | blows | flash | health bar | push |
|---|---|---|---|---|---|
| far, 0 ms | before | 618 | -1 / -1 | 19 / 34 | 184 / 717 |
| | now | 756 | -1 / -1 | -1 / -1 | 20 / 565 |
| far, 150 ms | before | 692 | -1 / -1 | 178 / 198 | 68 / 750 |
| | now | 727 | -1 / -1 | -1 / -1 | 20 / 482 |
| far, 150 ms, 2 % loss | before | 703 | -1 / -1 | 185 / 330 | 88 / 833 |
| | now | 710 | -1 / -1 | -1 / -1 | 68 / 710 |
| near, all three | before | 2070 | -1 / -1 | -1 / -1 | 93 to 377 / 716 to 936 |
| | now | 2197 | -1 / -1 | -1 / -1 | 20 to 68 / 497 to 702 |

The push is the first frame in which the foe moves the way it was struck: a foe that charges the other way comes late there, on every screen.
A foe that dies of the blow is down in the same frame (median, 83 to 99 a case; before 32, 185 and 198 ms). The p95 of 0.4 to 0.75 s are foes
that the other player finished.

### Down by one's own count, and up again

Players on a few foes at a time, among them the kinds that make a count wrong (guards, a burrower, a healer, a splicer, elites), 300 s, blows of five
times the strength.

| Players, connection | Kills | Struck by all | Down ahead of the zone's word | Wrongly | Load at the end |
|---|---|---|---|---|---|
| 2, 150 ms | 167 | 159 | 88 | 0 | 1.0 |
| 2, 150 ms, 2 % loss | 178 | 170 | 112 | 0 | 1.3 |
| 4, 150 ms | 195 | 184 | 145 | 0 | 2.0 |
| 4, 150 ms, 2 % loss | 164 | 149 | 110 | 0 | 8.3 |
| 8, 150 ms | 124 | 102 | 94 | 0 | 15.5 |
| 8, 150 ms, 2 % loss | 101 | 83 | 95 | 0 | 17.5 |

Everybody was paid once for each kill the zone told them of, and for nothing else.

A crowd breaks it: with up to 200 foes in the zone (the most the developer tools put there) and loss, a choir had sung before its singer was shown at all, and
2 of 41 foes got up again, after 0.03 and 0.10 s. Without `may_foil` and the choir's rule, the same crowd gave 15 of 300 (2 players), 10 of 112 (with loss),
18 of 306 (4), 9 of 193 (with loss), 3 of 202 (8) and 4 of 219 (with loss), for 0.13 to 0.21 s (median) and 0.64 s at most: burrowers that had
dived, guards that had turned, foes that had been mended.
