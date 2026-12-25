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
| `crates/sim` (`coop-sim`) | Engine-free, no network, no clock of its own (`client/src/logic` re-exports it): `math`, `level`, `zone`, `world`, `enemy_ai`, `projectile`, `trials`, `sounding`, `world_events`, `tide`, `weight`, `rest`, `tuning`, statuses, the parts of `dusk`, `minis`, `balance`, `coop` that a zone needs, `body` (what `move_and_slide` did), `terrain` (rock, ledges, gates, lifts, crumbling ledges as they stand now), `zone_sim` (one zone), `content` (levels and data, compiled in) |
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
- **Everything in it is data of that zone**: room rules, darkness and test hooks too (`Rules`), for a server has many zones.
- Randomness is seeded (zone seed, spawner, life), so a run can be repeated from its inputs. That is what the unit tests do.
- What it says comes from `PlayerId::ZONE`. Everybody hears it, whoever caused it.
- **Hits**: `GameEvent::Hit` carries what only the attacker knows: damage, knockback, how long the foe is held (hit-stop), where a
  shooter stood, status, limning. Applied once for each (attacker, seq), as soon as it is heard, answered by `HitResolved` to all.
- **Its view of players**: `PlayerState` at 20 Hz with flags (in the air, spared by a duel, wisp that lures), `GameEvent::Lure`
  when a decoy stands, downed and revived events. Alone: every tick.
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
  in the log, with the count). XP, loot and quests wait for the zone's word. A blow without an answer is forgotten after a few seconds: a zone that had to be
  made again has lost the last tick's.
- **Wind-ups**: a foe's warning is an event and starts when it arrives. Its strike is seen where the foe is drawn, and hits only there: at
  the server's place of 100 ms ago or more (`InterpBuffer`). Both travel the same way, so a round trip shifts the two alike, and the time to get out of the way is the
  wind-up and those 100 ms, for everybody, the host too. Shots fly from the moment they arrive, so nobody meets one that is already half way.
- **Losing the connection**: a local simulation starts from what is on the screen (foes, shots in the air, trial, event, gates, scaling) and is given
  our own unanswered hits. Coming back drops it.
- **Alone**: the simulation's states are shown as they are, without the 100 ms of interpolation.

## Looking into it

- Every line a zone logs is at debug, target `zone`, on a server: `RUST_LOG=info,zone=debug`. Alone the game prints them as its own.
- `--sim-flags` gives a server the test hooks the game takes as flags (`--enemies`, `--respawn`, `--mini`, `--rare`, `--elite-seed`, `--all-elite`, `--world-event`), and `--trip=<zone>:<secs>:<panics>`: that zone panics so often once it has run for so long (`trial-l-*`: the first whose name begins so).
- `--interp-log` says how evenly the foes come to a screen, `--block-after=SECS:FOR` stops a game's main thread.
- Smoke stages: who goes in the middle (`gone-fight`, `gone-boss`, `gone-trial`, `world-event-hunt`, `two-zones`, `host-stands`), who comes
  (`first-frame`, `trials-latejoin`), nobody left (`left-fight`, `kept-boss`), nobody there (`lost-boss`).
