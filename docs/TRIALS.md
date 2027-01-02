# Lantern Trials

Short, repeatable challenge rooms built around playing together, for one player or any number.
Each trial has one cooperation mechanic that scales with the party and has a solo variant; a
run takes a few minutes, scores time, falls and how well the party worked the mechanic, and
pays seals for a shop of trial-only looks.

Code: rules `crates/sim/src/trials.rs` (pure, unit-tested), play
`crates/client/src/nodes/game/trials.rs`, rooms `godot/levels/trials/*.zone`, art
`tools/artgen/redraw/trial_props.py`, shop pieces in `tools/artgen/cos_catalog.py` (`TRIAL_SHOP`).

## Playing

- **The Trial Gate** stands on a ledge east of Lanternrest's stage (jump up from the stage's
  east end). Up at it opens the **trial board**: open any of the four trials, open the week's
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
| **Twinlock Vault** (foundry) | Two paths, upper and lower, in two sections. Each of three locks has a plate on each path and opens only while both are held; a plate keeps holding for a moment after you step off (the latch). A hall of four plates ends each section (the first hall's lock opens the way into the second section, the last one ends the run): eight locks in all. A plate whose latch runs out without its lock opening is a miss. | Latch: 12 s alone (16 s at the last hall's four plates), 2.5 s for two, 2 s for three or more (stand on both at once); 6 s when there are fewer players than the lock's plates (two at the last hall). | Latch 12 s: climb to the upper plate first, then drop through the shaft beside it to the twin. |
| **Tethered Hall** (crystal) | Four waves (three alone) of foes bound in tethers (a glowing line). Fell every foe of a tether within the window that starts when the first falls, or the fallen rise again at full HP (a miss). | Tether size 2 (1-2 players), 3 (3-5), 4 (6+); tethers per wave 1 / 2 / 2-3 / 3-4; window 12 s alone, 4.5 s for two, 3.5 s for more. Tether members start in different quarters of the hall (alone: the two middle quarters); each wave's tethers start on the floor, later waves climb to the perches. | Tethers of two with a 12 s window: wear both down, then fell them. |
| **Borrowed Light** (eaves) | Four locks, each with a plate beside a wakelamp and its twin at the far end of the dust that only this lamp's light makes firm: straight over, up, over an islet with a lamp and a plate of its own, and down ([LEVELS.md](LEVELS.md), "Designing with daylight"). The rules are the vault's: a plate holds for the latch; one that runs out without its lock opening is a miss (12 off the bonus). Whoever falls lands on a floor with steps back up. | Latch as in the vault. One stays with lamp and plate, the others cross; once the lock is open the lamp at the far end bears whoever stayed. | The plate by the lamp holds for 12 s, the lamp burns for 9 to 10 s after one leaves it: step on it and run. |

The run's level (enemies, loot, rewards) is the opener's Combat level (1-50), carried in the
run id, so a friend at any level can join.

## Ranged weapons in the trials

No trial needed a rule of its own; what foes do about far shots anywhere
([RANGED.md](RANGED.md), "Foes at range") covers them.

- **Tethered Hall**: foes sleep until their wave and can't be hit before. Sniping one of a tether
  still starts its window, and it rises at full HP if the others don't fall in time: wearing them all
  down first is the plan with any weapon. From the antechamber's doorway or a perch, moths and
  Stonehorns come for the shooter, Shellgrubs too where a ledge is low enough for their spring, and
  Bloomspitters reach all of the doorway's side of the hall. A bolt through two tethered foes is
  a good play, not an exploit.
- **Twinlock Vault**: locks only answer to plates and plates to feet; shots stop at closed gates, so
  nothing behind a lock can be cleared early. Felling a corridor from its far end costs latch time.
- **Gloam Crossing**: the bearer can't attack, and that has to include drawing and loosing (the
  same input block, `trials_input`). Shooting out of the light is allowed: foes that slept in the dark
  now come at the lantern together, and time counts. Outside the light the gloom drains a shooter
  like anyone.

## Weekly featured trial

One trial a week, with one of the Sounding's modifiers (Thick Hide, Sharp Teeth, Swift Foes,
Elite Tide, Glass Lantern, Thin Air, Volatile Deep; not the room-only ones), picked from the
same week number as the Sounding (`logic::trials::featured`). Its first clear each week pays
12 extra seals. The week that counts is the one the run began in (`WeekLock`: locked when the
run leaves the lobby), so a run that crosses the week's end keeps its bonus.

Trials are also goals of the [daily and weekly challenges](CHALLENGES.md), from Combat 5: any trial, a
given one, or the week's featured one.

## Score, ranks, records

- **Score** = 5 x bonus (0-100) + time score (500 at or under par, falling to 0 at 2.5 x par)
  weighted by the bonus (x0.4 with no bonus, x1 at 100: rushing past the mechanic doesn't pay) -
  60 per fall. Par: Gloam Crossing 5:30, Twinlock Vault 5:00, Tethered Hall 5:30; solo runs get a
  fifth more. The bonus: the lantern's flame; 100 - 6 per missed plate (eight locks); 100 - 15 per risen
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
  saved as the last zone and not on the map. Zone memory, interest
  management and travel-to-ally work as for any zone. The run number mixes the time, the
  opener's id and a per-session counter, so a run never reuses a zone the server remembers.
- **The run's state** (`logic::trials::Run`) belongs to the **zone's simulation**: the phase and
  countdown, run time, falls, the most players seen, the lantern's bearer / resting place /
  flame, the plate latches and open locks, the tether wave, its windows and cleared tethers,
  the misses. It travels as `GameEvent::TrialState(TrialSnap)` every 2 s, and on every
  change; whoever comes in has it in `ZoneWelcome::trial`. The screens run the clocks on between states.
- **Requests**: ringing the bell, taking, setting down and delivering the lantern, and the
  bearer being hit are `GameEvent::TrialAct { act, arg, pos }` to the zone.
  A request the state doesn't show after 1.5 s is repeated; requests are idempotent.
- **Plates** are decided by the zone from where it sees every player standing, so a player who disconnects simply stops holding a plate.
- **Tethers** are dormant `summon` spawners of the hall (sorted into four bands by x); the
  zone wakes a wave's tethers and raises a fallen member when its window runs out; the
  wave plan is a pure function of the wave and the party size it was built for (in the state).
- **The lantern**: the bearer's own client drops it when it goes down (`TrialAct` drop) and
  reports its hits. If the bearer leaves the zone or its client dies, the zone drops the
  lantern where it last saw them.
- **Gates** (`gate trial=<n>`: 0 the start gate, n lock n) open from the run's state; opening
  is also shared prop state, so a late joiner's `ZoneWelcome` already has them open.
- **Falls**: the zone counts the downs it hears of (`PlayerDowned`, or a death without one).
- **Notices**: the zone sends `GameEvent::TrialNotice { zone, kind, phase, players }` on
  every phase change, when the world roster changes (someone joins the world or moves) and
  every 15 s while open; the server passes it to the whole world, like chat. The board lists
  runs from the roster (players in trial zones) and the notices.
- **Abandoned runs**: run ids are never reused, so a trial zone the server remembers as left
  empty (its gates opened or foes felled) with nobody in it is a run everyone left mid-way. Its
  state left with the last player: whoever comes in by that id (a stale link, a reconnect
  after everyone left) is sent back to the Trial Gate with "That trial run was abandoned", not
  shown a lobby with the old gates and foes (`ZoneWelcome::stale`, `Game::trials_on_welcome`).
- **Late joiners** get the state on arrival; a joiner mid-run plays on
  (more plate holders, tether size from the next wave, a defender for the bearer).
- Rewards and records are each client's own, from the same final state (`Run::outcome`).
- Everything works the same at 1, 2, 4 and 8 players; more players also mean the usual enemy
  HP / damage scaling.

## Measured

Every number here comes from the human-like player bot (`--pilot`, `logic/pilot`): real key
events through the input map, normal damage and vulnerability, no teleports, a reaction delay of
about a quarter second, range misjudged by -25 %..+20 %, half of the telegraphs dodged, potions
below 35 % HP, the bar cast now and then; the typical character of each level
(`--pilot-level`: the balance simulation's character, its abilities found by then, 4 potions).
Solo runs: `--fixed-fps 60`, run limit 20 minutes of game time (a run still going then counts as
not cleared). `scripts/trial_measure.sh` + `scripts/trial_report.py`; raw runs in
`coop-action-rpg-previews/qa3/runs/`.

What the pilot does not do (so the numbers lean hard): no double or wall jumps in its routes
(double jumps came after these tables, see below), no riding of moving platforms, no
learning between runs, and its tether play (wear every member down, then fell them) loses
time to members on ledges and to flyers. Since round 4 it sees projectiles in flight and jumps
or steps out of their way (half the time, like telegraphs). Changes to the pilot between rounds are
named: the tables of one round all use one pilot.

Since these tables the pilot double-jumps, once its character can, where single jumps find no
way. (8-24 % of the planned two-jump hops used to slip even from the exact spot: they worked by
the last pixel or frame of the planner's simulation. Now a hop is only planned if it also lands
from 4 px to either side and with the second press two frames early or late.) It also no longer
takes a moving platform's whole path for floor, and goes round it. Riding one is still missing:
it needs a planner that knows when the platform is where, so the ways up that only a lift opens
(Cinder Lift, Prism Chimney) stay closed to it.
The boss tables are not touched (no platforms, no double jump planned in any arena). Trials from
level 10 up may differ a little: 9 solo runs at level 20 before and after were all cleared, too few
to tell more. Sweeps of zones with platforms do change (Glimmer Hall, 4 minutes, 4 seeds: 3 foes
left instead of 7, but 2-3 downs instead of 1, as it now reaches the fights).

### With gear of every kind (`GEAR=mixed`)

Solo, 10 runs a row, today's rules and pilot, typical gear with an affix of its own on each piece. Borrowed Light in real time (its
quarterjacks strike on the wall clock's beat), run limit 10 minutes there, 20 for the rest.

| Trial | Players | Level | Teamwork | Runs | Cleared | Clear time median (range) | Falls (mean) | Bonus (mean) | Ranks G/S/B | Score (mean) |
|---|---|---|---|---|---|---|---|---|---|---|
| Gloam Crossing | 1 | 5 | yes | 10 | 10 | 6:19 (2:52-10:07) | 1.7 | 98 | 6/4/0 | 815 |
| Gloam Crossing | 1 | 20 | yes | 10 | 6 | 5:50 (4:18-7:44) | 1.7 | 99 | 4/2/0 | 910 |
| Gloam Crossing | 1 | 40 | yes | 10 | 9 | 3:33 (3:00-5:03) | 1.2 | 98 | 9/0/0 | 984 |
| Twinlock Vault | 1 | 5 | yes | 10 | 10 | 4:55 (4:19-7:44) | 0.1 | 59 | 0/8/2 | 660 |
| Twinlock Vault | 1 | 20 | yes | 10 | 10 | 6:08 (5:06-8:41) | 0.1 | 47 | 0/6/4 | 549 |
| Twinlock Vault | 1 | 40 | yes | 10 | 10 | 4:47 (3:50-9:36) | 0.0 | 53 | 0/8/2 | 609 |
| Tethered Hall | 1 | 5 | yes | 10 | 10 | 3:27 (2:27-4:56) | 1.7 | 91 | 5/5/0 | 826 |
| Tethered Hall | 1 | 20 | yes | 10 | 10 | 4:47 (2:58-7:13) | 1.7 | 84 | 5/3/2 | 764 |
| Tethered Hall | 1 | 40 | yes | 10 | 10 | 3:32 (2:29-4:56) | 0.9 | 88 | 5/5/0 | 850 |
| Borrowed Light | 1 | 5 | yes | 10 | 10 | 1:20 (0:44-2:22) | 0.1 | 83 | 5/5/0 | 857 |
| Borrowed Light | 1 | 20 | yes | 10 | 10 | 2:29 (1:02-9:08) | 0.0 | 78 | 4/5/1 | 792 |
| Borrowed Light | 1 | 40 | yes | 10 | 6 | 4:02 (2:22-7:38) | 0.0 | 69 | 0/4/2 | 626 |

Not cleared means stuck, not beaten: in the Crossing at level 20 the pilot stood still three times without a fall until the limit, twice (levels 20 and 40) at one spot past
the middle among foes after ten falls or more; for Borrowed Light see below. Every trial takes the few minutes it is meant to.

**All tables below** were measured with the same affix on all four pieces, which the level alone decided (`GEAR=alike`; at level 5, 20 and 40 another
one each, so that their levels compare badly), and parties were not measured again.

### Before: the trials as they were (c34a630), pilot round 2

| Trial | Players | Level | Teamwork | Runs | Cleared | Clear time median (range) | Falls (mean) | Bonus (mean) | Ranks G/S/B | Score (mean) |
|---|---|---|---|---|---|---|---|---|---|---|
| Gloam Crossing | 1 | 5 | yes | 5 | 5 | 7:34 (6:02-12:10) | 2.8 | 90 | 2/2/1 | 696 |
| Gloam Crossing | 1 | 20 | yes | 5 | 5 | 8:45 (6:46-10:32) | 3.0 | 84 | 0/4/1 | 646 |
| Gloam Crossing | 1 | 40 | yes | 5 | 5 | 5:24 (3:47-11:45) | 0.0 | 88 | 4/1/0 | 888 |
| Twinlock Vault | 1 | 5 | yes | 5 | 5 | 3:38 (2:56-5:45) | 0.0 | 6 | 0/1/4 | 528 |
| Twinlock Vault | 1 | 20 | yes | 5 | 5 | 9:09 (2:20-18:13) | 0.0 | 6 | 0/1/4 | 330 |
| Twinlock Vault | 1 | 40 | yes | 5 | 0 | - | 0.0 | 0 | 0/0/0 | 0 |
| Tethered Hall | 1 | 5 | yes | 5 | 0 | - | 0.0 | 100 | 0/0/0 | 0 |
| Tethered Hall | 1 | 20 | yes | 5 | 0 | - | 8.2 | 0 | 0/0/0 | 0 |
| Tethered Hall | 1 | 40 | yes | 5 | 2 | 17:31 (16:50-18:12) | 12.2 | 0 | 0/0/2 | 0 |

- The vault alone: every lock's 8 s latch ran out at least once on every run (bonus 6 on
  average; level 40: never cleared within 20 minutes, the last hall's four plates).
- The hall alone: 0 of 10 clears at levels 5 and 20; level 40 2 of 5 in 17-18 minutes. With the
  pilot of round 1 it was 0 of 15 at every level: the first wave's moths never came down to
  the floor (defect 1).

### After round 1: gloom 2 %/s after 3 s, solo latch 12 s (16 s at four plates), solo tether window 12 s, the hall reachable without a double jump; same pilot

| Trial | Players | Level | Teamwork | Runs | Cleared | Clear time median (range) | Falls (mean) | Bonus (mean) | Ranks G/S/B | Score (mean) |
|---|---|---|---|---|---|---|---|---|---|---|
| Gloam Crossing | 1 | 5 | yes | 5 | 5 | 12:29 (4:53-14:02) | 3.4 | 89 | 1/1/3 | 539 |
| Gloam Crossing | 1 | 20 | yes | 5 | 5 | 9:42 (7:55-12:08) | 4.0 | 84 | 1/1/3 | 518 |
| Gloam Crossing | 1 | 40 | yes | 5 | 5 | 4:56 (3:23-6:11) | 0.2 | 90 | 5/0/0 | 940 |
| Twinlock Vault | 1 | 5 | yes | 5 | 5 | 2:49 (2:40-3:04) | 0.0 | 45 | 0/5/0 | 724 |
| Twinlock Vault | 1 | 20 | yes | 5 | 5 | 2:39 (2:20-3:19) | 0.0 | 54 | 3/2/0 | 772 |
| Twinlock Vault | 1 | 40 | yes | 5 | 4 | 2:06 (1:44-2:21) | 0.0 | 61 | 4/0/0 | 880 |
| Tethered Hall | 1 | 5 | yes | 5 | 0 | - | 1.6 | 45 | 0/0/0 | 0 |
| Tethered Hall | 1 | 20 | yes | 5 | 3 | 15:30 (14:56-15:58) | 13.6 | 13 | 0/0/3 | 0 |
| Tethered Hall | 1 | 40 | yes | 5 | 5 | 10:58 (8:56-12:49) | 5.0 | 27 | 0/0/5 | 204 |

### After round 2 (final): Gold from 850, five more foes in the vault, three waves alone in the hall; pilot round 3 (single jumps only, fights foes on a ledge from the ledge)

| Trial | Players | Level | Teamwork | Runs | Cleared | Clear time median (range) | Falls (mean) | Bonus (mean) | Ranks G/S/B | Score (mean) |
|---|---|---|---|---|---|---|---|---|---|---|
| Twinlock Vault | 1 | 5 | yes | 3 | 3 | 2:35 (2:30-3:06) | 0.0 | 52 | 0/3/0 | 760 |
| Twinlock Vault | 1 | 20 | yes | 3 | 3 | 3:05 (3:01-3:11) | 0.0 | 44 | 0/3/0 | 720 |
| Twinlock Vault | 1 | 40 | yes | 3 | 3 | 2:10 (2:04-7:17) | 0.0 | 47 | 1/1/1 | 710 |
| Tethered Hall | 1 | 5 | yes | 2 | 1 | 14:10 (14:10-14:10) | 3.5 | 0 | 0/0/1 | 0 |
| Tethered Hall | 1 | 20 | yes | 2 | 0 | - | 3.0 | 0 | 0/0/0 | 0 |
| Tethered Hall | 1 | 40 | yes | 2 | 2 | 10:39 (8:00-13:18) | 0.0 | 5 | 0/0/2 | 320 |

For comparison, the hall with four waves alone under pilot round 3 (before the three-wave
change):

| Trial | Players | Level | Teamwork | Runs | Cleared | Clear time median (range) | Falls (mean) | Bonus (mean) | Ranks G/S/B | Score (mean) |
|---|---|---|---|---|---|---|---|---|---|---|
| Tethered Hall | 1 | 5 | yes | 5 | 4 | 13:42 (10:58-18:35) | 6.8 | 27 | 0/0/4 | 122 |
| Tethered Hall | 1 | 20 | yes | 5 | 0 | - | 1.6 | 13 | 0/0/0 | 0 |
| Tethered Hall | 1 | 40 | yes | 5 | 1 | 15:51 (15:51-15:51) | 1.2 | 0 | 0/0/1 | 33 |

Note: the tables above keep the ranks and scores the game gave at the time. Under the final
score formula (time score weighted by the bonus, Gold from 850: `scripts/trial_report.py
--rescore`), round 1's Gloam Crossing alone reads: level 5 1/1/3 (G/S/B), level 20 0/2/3,
level 40 4/1/0.

### Parties (final rules except where noted; level 20; pilot round 3; 2 runs per row, run limit 15 minutes, ranks rescored)

Measured while other work loaded the machine (real-time clients; load average 3-9). 4-player
runs without teamwork were not measured (stopped for machine time), 4-player runs with
teamwork are 2 per trial.

| Trial | Players | Level | Teamwork | Runs | Cleared | Clear time median (range) | Falls (mean) | Bonus (mean) | Ranks G/S/B | Score (mean) |
|---|---|---|---|---|---|---|---|---|---|---|
| Gloam Crossing | 2 | 20 | no | 4 | 4 | 0:42 (0:34-0:54) | 0.0 | 22 | 0/0/4 | 375 |
| Gloam Crossing | 2 | 20 | yes | 2 | 2 | 11:53 (8:59-14:47) | 7.5 | 10 | 0/0/2 | 0 |
| Gloam Crossing | 4 | 20 | yes | 2 | 1 | 6:43 (6:43-6:43) | 12.5 | 10 | 0/0/1 | 0 |
| Twinlock Vault | 2 | 20 | no | 4 | 3 | 7:47 (3:22-10:06) | 0.2 | 0 | 0/0/3 | 130 |
| Twinlock Vault | 2 | 20 | yes | 2 | 2 | 1:26 (1:19-1:32) | 0.0 | 94 | 2/0/0 | 950 |
| Twinlock Vault | 4 | 20 | yes | 2 | 2 | 1:37 (1:36-1:39) | 1.5 | 0 | 0/0/2 | 110 |
| Tethered Hall | 2 | 20 | no | 2 | 0 | - | 1.0 | 0 | 0/0/0 | 0 |
| Tethered Hall | 2 | 20 | yes | 2 | 0 | - | 4.0 | 28 | 0/0/0 | 0 |
| Tethered Hall | 4 | 20 | yes | 2 | 0 | - | 6.5 | 0 | 0/0/0 | 0 |

### After the fix round (vault in two sections, hall waves on the floor, one flame dim per blow); pilot round 4

Pilot round 4: the balance model's kit for its level (relics and ability bar,
`logic/balance_model.rs`), sees shots in flight, steps around floor spikes. Solo, 3 runs per
row (5 at Tethered Hall level 20), `final_trials.tsv`; the vault runs of level 5 and 20 were
played under the earlier 12-per-miss bonus and are rescored from their logs (6 per miss).

| Trial | Players | Level | Teamwork | Runs | Cleared | Clear time median (range) | Falls (mean) | Bonus (mean) | Ranks G/S/B | Score (mean) |
|---|---|---|---|---|---|---|---|---|---|---|
| Gloam Crossing | 1 | 5 | yes | 3 | 2 | 10:55 (6:04-15:47) | 1.7 | 100 | 1/0/1 | 618 |
| Gloam Crossing | 1 | 20 | yes | 3 | 3 | 6:15 (5:47-7:34) | 2.0 | 98 | 2/1/0 | 847 |
| Gloam Crossing | 1 | 40 | yes | 3 | 3 | 4:50 (4:35-5:15) | 1.0 | 98 | 3/0/0 | 923 |
| Twinlock Vault | 1 | 5 | yes | 3 | 3 | 5:49 (5:36-5:58) | 0.0 | 46 | 0/1/2 | 567 |
| Twinlock Vault | 1 | 20 | yes | 3 | 3 | 6:12 (6:00-6:52) | 0.7 | 48 | 0/1/2 | 529 |
| Twinlock Vault | 1 | 40 | yes | 3 | 3 | 5:19 (4:23-16:54) | 0.0 | 47 | 1/1/1 | 505 |
| Tethered Hall | 1 | 5 | yes | 3 | 3 | 3:44 (3:25-4:23) | 1.3 | 75 | 0/3/0 | 720 |
| Tethered Hall | 1 | 20 | yes | 5 | 4 | 6:29 (6:21-6:56) | 2.4 | 56 | 0/3/1 | 607 |
| Tethered Hall | 1 | 40 | yes | 3 | 3 | 3:58 (3:03-4:22) | 0.7 | 100 | 3/0/0 | 960 |

Before the hall change, the same pilot at level 20 cleared 0 of 5 in 20 minutes (stuck on the
first wave's perches); the vault before its second section took 2:30-3:10.

Gloam Crossing with two guarding pilots, level 20, 2 runs per row, run limit 15 minutes
(real-time clients):

| Version | Runs | Cleared | Clear time median (range) | Falls (mean) | Flame at the end | Ranks G/S/B |
|---|---|---|---|---|---|---|
| one dim per blow (was: per HP loss, poison ticks included); bearer only waits for the guard | 2 | 2 | 9:50 (8:45-10:56) | 2.5 | 10, 10 | 0/0/2 |
| and the bearer sets the lantern down when a foe is on them, as alone (pilot change) | 2 | 2 | 5:22 (5:05-5:39) | 2.0 | 94, 88 | 0/2/0 |

So the flame ending at 10 in co-op (defect 18) came from two things: poison ticks counted as
hits (a game bug, fixed), and a bearer who held the lantern while foes hit them (how the pilot
played, not a rule: a player can set it down in co-op too). Four-player crossings were not
re-measured.

### What this says (measured vs inferred)

Measured with gear of every kind:
- The **Gloam Crossing** takes a competent player alone about 6 minutes at levels 5 and 20 with 1 to 2 falls, Gold or Silver, and 3:30 at 40, all Gold.
- The **Twinlock Vault** takes 5 to 6 minutes at every level without a fall; the bonus stays near 50, so it is Silver or Bronze and never Gold: the
  one trial whose best rank this player doesn't reach.
- The **Tethered Hall** is done in 3:30 to 4:50 by all 30 runs, half of them Gold.
- **Borrowed Light** takes 1:20 at level 5 to 4:00 at 40. Four of ten at 40 never ended: the pilot falls into the pit under a lock, tries the same way up
  again and again and doesn't find another (people climb out, `way_out` holds it to that). The same four in real time and at the CPU's pace.

Measured before, in the old gear:
- Alone, the **Gloam Crossing** takes a competent player 8-12 minutes at levels 5-20 with 3-4
  falls and ends Bronze or Silver; at level 40 about 5 minutes, mostly Gold (over-levelled). In
  the target range.
- Alone, the **Twinlock Vault** was the trial nobody could do cleanly: the 8 s latch ran out on
  every run (bonus about 6) and at level 40 it was never finished in 20 minutes. With a 12 s
  latch (16 s at four plates) a competent player is Silver every time at levels 5-20 and Gold
  needs a near-clean run. It was short (2:30-3:10); with the second section it takes 5:20-6:50
  (defect 12, fix round).
- Alone, the **Tethered Hall** could not be finished before the room changes (0 of 15 runs at
  any level with pilot round 1; 0 of 10 at levels 5-20 with round 2). After them it is
  finishable but long and punishing: round 2 pilot 3/5 at level 20 (15:30), 5/5 at 40 (11
  min); final rules 1/2 at level 5 (14 min), 0/2 at 20, 2/2 at 40 (8-13 min). After the fix
  round (waves start on the floor; alone, tethers in the two middle quarters) pilot round 4
  clears it 4 of 5 at level 20 in 6:21-6:56 and 3 of 3 at levels 5 and 40 in 3-4.5 minutes
  (defect 11).
- Parties: in the vault two players who each hold a plate clear in under 1:40 with Gold; two
  who don't coordinate take 3-10 minutes and end Bronze (teamwork visibly pays). In the
  crossing, two pilots who rush the lantern past everything finish in under a minute with the
  flame at 10-20 (Bronze under the final formula; Silver before it), while guarding pilots took
  9-15 minutes with 7 falls; four guarding pilots 1 of 2 within 15 minutes. The hall was not
  finished by any party within 15 minutes.

Inferred (not measured):
- The pilot's co-op play is its weakest part (it guards badly and dies a lot), so the party
  numbers say more about the pilot than about the trials; the vault comparison is the one
  that clearly shows teamwork paying.
- The crossing's original scoring rewarded ignoring its mechanic (rushing scored Silver over
  guarding's Bronze); the final formula fixes the incentive on paper (a rush is now Bronze), but
  whether guarding feels worth it needs people playing it.

## Rooms

Hand-made zone files in `godot/levels/trials/` (not part of the world graph: `just levels`
doesn't see them; `cargo test` parses them, checks their mechanics and walks them with the
real movement controller). New objects: `trial_bell`, `trial_lantern`, `trial_altar`,
`plate <lock>`, `gate trial=<n>`, and in the hub `place <x> <y> trials` (the Trial Gate).
Every room has its spawn and bell left of a one-tile doorway with the start gate.

## Tests

- `cargo test -p coop-sim trials` (what needs the movement controller or a save: `-p coop-client trial`): run ids, the featured trial, party scaling, the rooms
  (mechanics, reachable without movement unlocks, deterministic builds), state round trip,
  the lantern (take, dim, drop, a vanished bearer, deliver), plates
  (latches, misses, solo timing, the last lock), tethers (rise, clear, every wave, a zone
  made again), scores and ranks, rewards paid once and in full once a day, records
  as a defaulted save field; `exploits::trial_rewards_pay_once_and_stay_modest`;
  `cosmetic_catalog::the_trial_shop_sells_exclusive_priced_pieces`; the relay test
  `trial_notices_are_world_wide_and_trial_state_stays_in_the_zone`.
- Smoke stages: `trials-solo` (core: all four solo from the gate, a shop purchase),
  `trials-repeat` (featured bonus once, a repeat pays seals only, records survive a restart),
  `trials-lantern-coop`, `trials-plates-coop`, `trials-linked-coop` (two players, joined from
  the board), `trials-latejoin` (a third joins a running hall), `gone-trial` (the bearer's
  client dies mid-carry, then the next one's freezes), `trials-eight` (eight players).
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
