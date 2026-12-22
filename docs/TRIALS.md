# Lantern Trials

Short, repeatable challenge rooms built around playing together, for one player or any number.
Each trial has one cooperation mechanic that scales with the party and has a solo variant; a
run takes a few minutes, scores time, falls and how well the party worked the mechanic, and
pays seals for a shop of trial-only looks.

Code: rules `crates/client/src/logic/trials.rs` (pure, unit-tested), play
`crates/client/src/nodes/game/trials.rs`, rooms `godot/levels/trials/*.zone`, art
`tools/artgen/trials_art.py`, shop pieces in `tools/artgen/cos_catalog.py` (`TRIAL_SHOP`).

## Playing

- **The Trial Gate** stands on a ledge east of Lanternrest's stage (jump up from the stage's
  east end). Up at it opens the **trial board**: open any of the three trials, open the week's
  **featured trial** (with its modifier), join a trial a party member is in (`Join Ann: Gloam
  Crossing (waiting, 2 inside)`), and the **trial shop**. Each trial line shows your best rank
  and time and whether you cleared it today.
- Opening a trial walks you into its **antechamber**; everyone in the world hears about it (a
  toast in the hub: "Ann opened the Gloam Crossing: join at the Trial Gate"). Friends join from
  the board (it is the usual travel to a party member), before or after the start.
- **The bell** (Up) begins the run: a 4 s countdown, then the start gate opens. Anyone can ring
  it; there is no ready check (a late friend simply joins mid-run). The bell also offers
  *Leave the trial* (back to the Trial Gate) and, after a clear, the results again.
- **Inside a running trial** Up is the lantern and the bell; trading waits for the antechamber
  or the end (no "Up: trade", the Party window's trade says "Trade after the trial"). Reviving,
  pings, emotes and chat work as anywhere.
- **Dying** respawns you in the antechamber (not at your last shrine); the start gate stays
  open, so you run back in. Falls cost score.
- A run ends when its goal is met; the **results panel** (the world events' presentation)
  shows rank, time, falls, the mechanic bonus, the party size, score and best, and what you
  earned. Up at the bell to leave.
- The tracker (top centre, the world event tracker's place) shows the run: time, the goal and
  progress, and your part (who carries the lantern, plates held, the tether window).

## The trials

| Trial | Mechanic | Scaling with the party | Solo |
| --- | --- | --- | --- |
| **Gloam Crossing** (ruins) | Carry a lantern from the gate to the altar at the far end of a dark crossing. The bearer can't attack, dash or cast; outside its light the gloom drains 2 % of Max HP a second (after 3 s). Each hit the bearer takes dims the flame (-6, -20 for going down, never below 10); the flame is the bonus and sets the light's radius. | Usual enemy HP / damage scaling; the bearer needs guarding, the light keeps the party together. | Set the lantern down (Up), fight in its light, pick it up again. |
| **Twinlock Vault** (foundry) | Two paths, upper and lower. Each of three locks has a plate on each path and opens only while both are held; a plate keeps holding for a moment after you step off (the latch). The last hall has four plates. A plate whose latch runs out without its lock opening is a miss. | Latch: 12 s alone (16 s at the last hall's four plates), 2.5 s for two, 2 s for three or more (stand on both at once); 6 s when there are fewer players than the lock's plates (two at the last hall). | Latch 12 s: climb to the upper plate first, then drop through the shaft beside it to the twin. |
| **Tethered Hall** (crystal) | Four waves (three alone) of foes bound in tethers (a glowing line). Fell every foe of a tether within the window that starts when the first falls, or the fallen rise again at full HP (a miss). | Tether size 2 (1-2 players), 3 (3-5), 4 (6+); tethers per wave 1 / 2 / 2-3 / 3-4; window 12 s alone, 4.5 s for two, 3.5 s for more. Tether members start in different quarters of the hall. | Tethers of two with a 12 s window: wear both down, then fell them. |

The run's level (enemies, loot, rewards) is the opener's Combat level (1-50), carried in the
run id, so a friend at any level can join.

## Weekly featured trial

One trial a week, with one of the Sounding's modifiers (Thick Hide, Sharp Teeth, Swift Foes,
Elite Tide, Glass Lantern, Thin Air, Volatile Deep; not the room-only ones), picked from the
same week number as the Sounding (`logic::trials::featured`). Its first clear each week pays
12 extra seals. The week that counts is the one the run began in (`WeekLock`: locked when the
run leaves the lobby), so a run that crosses the week's end keeps its bonus.

## Score, ranks, records

- **Score** = 5 x bonus (0-100) + time score (500 at or under par, falling to 0 at 2.5 x par)
  weighted by the bonus (x0.4 with no bonus, x1 at 100: rushing past the mechanic doesn't pay) -
  60 per fall. Par: Gloam Crossing 5:30, Twinlock Vault 5:00, Tethered Hall 5:30; solo runs get a
  fifth more. The bonus: the lantern's flame; 100 - 12 per missed plate; 100 - 15 per risen
  tether.
- **Rank**: Gold from 850, Silver from 550, Bronze for any clear.
- **Records** per character (`Character::trials`, a defaulted save field): best score, rank,
  fastest time, falls and party size of each trial, and its clears.

## Rewards (no farm)

| | Day's first clear of a trial | Later clears that day |
| --- | --- | --- |
| Seals | 6 / 9 / 14 (bronze / silver / gold) | 1 / 2 / 3 |
| Coins | (20 + 8 x level) x 1 / 1.15 / 1.3 | - |
| Skill XP | (150 + 12 x level) x the same, to your weapon skill (half to Kinship with friends) | - |
| Trial caches (loot rolls) | 1 / 2 / 3 | - |

- A run pays each player once (a reconnect or a second finish message pays nothing: the last
  24 run ids are kept), and only if they were in it at least 45 s or half the run.
- A gold first clear pays less than a level-matched bounty; a whole day of repeats adds only
  seals (`logic/exploits.rs`).
- Foes in a run give the usual kill XP and loot and never come back inside a run.
- **Skills**: Kinship trains on co-op moments: a lock opened while you held one of its plates
  (with friends), a tether foe you and a friend both hit, every 10 s escorting the lantern with
  friends in its light. Kill XP trains your weapon skills as anywhere.

## The trial shop

Cosmetics with source `trial` in `godot/data/cosmetics.json`, bought with seals at the board
(they unlock for the account, worn from the dressing room): the Trial Seal badge (20), the
Sealbound title style (25), the Seal-Bearer's Circlet (30), the Twinlock Mantle (40) and the
Gloamwalker Coat (45), together the Seal-Bearer set. They can't be earned any other way.

## Co-op and the netcode (protocol v15)

- **Instances**: a run's zone id is `trial-<kind>-<run>-<level>-<mods>` (hex; kind `l`, `p`,
  `k`). Every client builds the room from its id and the hand-made base room
  (`logic::trials::build_run`, deterministic), exactly like the Sounding's rooms; it is never
  saved as the last zone and not on the map. Zone authority, hand-over, zone memory, interest
  management and travel-to-ally work as for any zone. The run number mixes the time, the
  opener's id and a per-session counter, so a run never reuses a zone the relay remembers.
- **The run's state** (`logic::trials::Run`) belongs to the zone's **authority**: the phase and
  countdown, run time, falls, the most players seen, the lantern's bearer / resting place /
  flame, the plate latches and open locks, the tether wave, its windows and cleared tethers,
  the misses. It travels as `GameEvent::TrialState(TrialSnap)` every 2 s, on every change and
  when someone enters the zone. Other clients extrapolate the clocks between states and take
  what they hear (`Run::merge`: the authority's clock and state win, the phase never goes
  back, done stays done, counts only go up).
- **Requests**: ringing the bell, taking, setting down and delivering the lantern, and the
  bearer being hit are `GameEvent::TrialAct { act, arg, pos }` to the authority (the authority
  applies its own directly). A request the state doesn't show after 1.5 s is repeated (the
  authority may have left in between); requests are idempotent.
- **Plates** are decided by the authority from where it sees every player standing (its own
  feet and the remote puppets), so a player who disconnects simply stops holding a plate.
- **Tethers** are dormant `summon` spawners of the hall (sorted into four bands by x); the
  authority wakes a wave's tethers and raises a fallen member when its window runs out; the
  wave plan is a pure function of the wave and the party size it was built for (in the state),
  so a new authority continues the same wave.
- **The lantern**: the bearer's own client drops it when it goes down (`TrialAct` drop) and
  reports its hits. If the bearer leaves the zone or its client dies, the authority sees the
  bearer gone from the zone and drops the lantern where it last saw them; if the bearer *was*
  the authority, the new authority does the same from its own last sight of them.
- **Gates** (`gate trial=<n>`: 0 the start gate, n lock n) open from the run's state; opening
  is also shared prop state, so a late joiner's `ZoneWelcome` already has them open.
- **Falls**: every client counts the downs it sees in the zone (`PlayerDowned`, or a death
  without one); the authority's count goes into the state, and a new authority continues from
  the larger of its own count and the last state it heard.
- **Notices**: the authority sends `GameEvent::TrialNotice { zone, kind, phase, players }` on
  every phase change, when the world roster changes (someone joins the world or moves) and
  every 15 s while open; the relay passes it to the whole world, like chat. The board lists
  runs from the roster (players in trial zones) and the notices.
- **Abandoned runs**: run ids are never reused, so a trial zone the relay remembers as left
  empty (its gates opened or foes felled) with nobody in it is a run everyone left mid-way. Its
  state left with the last player: whoever comes in by that id (a stale link, a reconnect
  after everyone left) is sent back to the Trial Gate with "That trial run was abandoned", not
  shown a lobby with the old gates and foes (`Game::trials_on_welcome`).
- **Late joiners** get the state from the authority on arrival; a joiner mid-run plays on
  (more plate holders, tether size from the next wave, a defender for the bearer).
- Rewards and records are each client's own, from the same final state (`Run::outcome`).
- Everything works the same at 1, 2, 4 and 8 players; more players also mean the usual enemy
  HP / damage scaling.

## Rooms

Hand-made zone files in `godot/levels/trials/` (not part of the world graph: `just levels`
doesn't see them; `cargo test` parses them, checks their mechanics and walks them with the
real movement controller). New objects: `trial_bell`, `trial_lantern`, `trial_altar`,
`plate <lock>`, `gate trial=<n>`, and in the hub `place <x> <y> trials` (the Trial Gate).
Every room has its spawn and bell left of a one-tile doorway with the start gate.

## Tests

- `cargo test -p coop-client trials`: run ids, the featured trial, party scaling, the rooms
  (mechanics, reachable without movement unlocks, deterministic builds), state round trip and
  merge, the lantern (take, dim, drop, a vanished bearer, deliver), plates
  (latches, misses, solo timing, the last lock), tethers (rise, clear, every wave, a new
  authority continuing), scores and ranks, rewards paid once and in full once a day, records
  as a defaulted save field; `exploits::trial_rewards_pay_once_and_stay_modest`;
  `cosmetic_catalog::the_trial_shop_sells_exclusive_priced_pieces`; the relay test
  `trial_notices_are_world_wide_and_trial_state_stays_in_the_zone`.
- Smoke stages: `trials-solo` (core: all three solo from the gate, a shop purchase),
  `trials-repeat` (featured bonus once, a repeat pays seals only, records survive a restart),
  `trials-lantern-coop`, `trials-plates-coop`, `trials-linked-coop` (two players, joined from
  the board), `trials-latejoin` (a third joins a running hall), `trials-handover` (the bearer's
  client dies mid-carry, then the authority's while carrying), `trials-eight` (eight players).
- `trials-week` (the week turns mid-run, the featured bonus is still paid), `trials-abandon`
  (an abandoned run's id entered again), `trials-pilot-lantern` (two human-like pilots without
  teamwork: gloom damage and hits on the bearer dimming the flame, seen on both clients, no
  trade prompt mid-run), `trials-input` (the board, shop, wearing the badge, bell and Help with
  real keys and a gamepad).
- Measurements: `scripts/trial_measure.sh` with the pilot (see "Measured" below).
- Test hooks: `--trial-bot` (plays the trial it is in by short teleports: rings the bell once
  `--trial-wait=N` players are in; `--trial-bearer` takes the lantern), `--trial-open=l,p,k`
  (`f` = the featured trial; one after another with `--trial-leave`), `--trial-join`,
  `--trial-buy`, `--trial-quit`, `--trial-board`, `--trial-shots=DIR`, and `--zone=<run id>`
  to start inside a run.
