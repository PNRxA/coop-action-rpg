# Who runs the world

*(Design, being built on `claude/server-sim`. It becomes the description of the final state.)*

**The server simulates every zone that has players in it.** No player's game does so for others any more. The
server is a library inside the game of whoever hosts, and a program on a dedicated machine: one simulation serves both. Playing
alone, and going on alone after a lost connection, run the same simulation inside the game itself. There is one path.

| | Before (protocol 30) | Now (protocol 31) |
| --- | --- | --- |
| Foes, bosses, statuses on foes, shots of foes, elites, rare foes | first player in the zone | the zone's simulation |
| Boss gate, "cleared" and room gates, trial gates | that player / whoever saw it first | the simulation |
| Trials, world events in the zone | that player | the simulation |
| Your character, your hits on foes, damage to you | you | you |
| Levers, votes, secrets, chests, loot, XP, quests | you | you |
| When that player leaves, lags, freezes | hand-over, ledger replay, zone snapshots | nothing: a player is only a player |

## Parts

| Where | What |
| --- | --- |
| `crates/sim` (`coop-sim`) | Engine-free, no network, no clock of its own. Moved out of `client/src/logic` (the client re-exports it, so its paths stay): `math`, `level`, `zone`, `world`, `enemy_ai`, `projectile`, `trials`, `sounding`, `world_events`, `tide`, `weight`, `rest`, `tuning`, statuses, the parts of `dusk`, `minis`, `balance`, `coop` that a zone needs. New: `body` (what `move_and_slide` did), `terrain` (rock, ledges, gates, lifts, crumbling ledges as they stand now), `zone_sim` (one zone), `content` (levels and data, compiled in) |
| `crates/server/src/zones.rs` | Runs one `ZoneSim` per occupied zone on worker threads; hands what players say in, what happened out |
| `client/src/nodes/game/local.rs` | The same `ZoneSim` when there is no server: ticked by the game, no delay |
| `client/src/nodes/enemy.rs` | Shows a foe. It decides nothing |

## A zone's simulation

```rust
ZoneSim::new(&Arc<Content>, Setup { zone, dusk, seed, kept, empty_secs, clock, hooks }) -> Option<ZoneSim>
sim.enters(player) / leaves(player) / state(player, PlayerState) / hears(player, &GameEvent) / rests(player)
sim.tick(dt, clock) ; sim.take_out() -> Vec<Out>      // events in order
sim.states(full) -> Vec<EntityState> ; sim.kept() -> Kept   // snapshot; what the world store writes
```

- Fixed step of 1/60 s on the server; alone it is the game's own tick (pause and time scale work).
- **Everything in it is data of that zone.** Room rules, darkness and test hooks were process-wide; a server has many zones, so they
  are fields now (`Rules`).
- Randomness is seeded (zone seed, spawner, life), so a run can be repeated from its inputs. That is what the unit tests do.
- What it says comes from `PlayerId::ZONE`. Everybody hears it, whoever caused it.
- **Hits**: `GameEvent::Hit` carries what only the attacker knows: damage, knockback, how long the foe is held (hit-stop), where a
  shooter stood, status, limning. Applied once for each (attacker, seq), as soon as it is heard, answered by `HitResolved` to all.
- **Its view of players**: `PlayerState` at 20 Hz with new flags (in the air, spared by a duel, wisp that lures), `GameEvent::Lure`
  when a decoy stands, downed and revived events. Alone: every tick.
- **Terrain**: tiles are looked up by cell, so a foe costs the same in a large zone. `body::slide` has to give what the
  engine gives: `scripts/smoke.sh foe-physics` drives a real `CharacterBody2D` and ours side by side for every kind.

## The server

- Connections push into the zone's inbox, under the lock they had already. Worker threads (up to four, one for each core) take a
  zone that is due, tick it without holding any world's lock, then take the lock briefly to hand out what happened. Nobody occupies
  a zone: no thread wakes.
- **Asleep**: the last player leaves, the zone is put down as `Kept` (what docs/WORLD_STORE.md writes to the disk, same format). Who
  comes next wakes it from there, after a restart too.
- **A zone that panics** is made again from its last published snapshot; three times within a minute, and it starts afresh; the others
  never notice. **One that is slow** loses time (it catches up five steps at most) and holds one worker, not the server.
- `ZoneWelcome` has everything for the first frame: foes, gates, shots in the air, the trial's and the event's state, the scaling.
- Snapshots at 15 Hz, interest management and bundling as before.
- Levels and data are compiled in. A game that hosts passes its own, so a changed level counts for host and guests alike.

## The game

- **One's own hit is felt at once**: flash, hit-stop, recoil, number, and now a push on the foe; a foe that dies by our own count (its
  health less our unanswered hits) goes down at once, harmless and untouchable, and gets up again if the answer says otherwise.
- **Losing the connection**: a local simulation starts from what is on the screen and is given our own unanswered hits. Coming back drops it.
- **Alone**: the simulation's states are shown as they are, without the 100 ms of interpolation.

## Protocol 31

Gone: `AuthorityChanged`, `ClientMsg::EntityStates`, `ClientMsg::ZoneMemo`, `ServerMsg::ZoneMemo`, `authority` in the welcomes, the events of v1 combat, relaying
hits to everybody. The handshake and the refusal of other versions stay byte for byte. Worlds and characters of 0.2.0 load.

## Order of work

1. `coop-sim` with what moves over; the client uses it. Nothing changes in play.
2. `body` and `terrain`, compared with the engine while the engine still moves the foes.
3. `ZoneSim`, unit-tested; the client alone plays on it. Balance measured against 0.2.0.
4. Protocol 31, the server's workers, the client online. Hand-over, ledger and their tests go.
5. Feel under delay (measured), late joiners, promises 1-4 as smoke stages.
6. Load, numbers, docs; a duel's result by the server if that is small.

Steps 1-3 can stand on `main` by themselves. From 4 on it lands whole.
