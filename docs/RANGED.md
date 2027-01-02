# Ranged combat

Three weapon families that shoot. They are weapon classes like the eight melee ones (own skill, own
tree, gear tiers I-V, looks, special), built on the same stat system. All numbers live in
`godot/data/ranged.json` (flight, draw, quiver, special) and `WeaponClass::params` (damage, cadence).

## The families

| | Bow | Arbalest | Sling |
| --- | --- | --- | --- |
| Class key; `class as u8`; id on the wire (`coop::weapon_class`) | `bow` 8, 9 | `arbalest` 9, 10 | `sling` 10, 11 |
| Skill (id, num) | Quickstring (`quickstring`, 25) | Windlass (`windlass`, 26) | Skipstone (`skipstone`, 27) |
| Plays as | fast, light, keep moving | slow, heavy, pick your spot | lobbed stones that skip off the terrain |
| Attack | every press is an arrow; keep holding to draw the special, let go to loose it | hold to draw, release to loose | hold to wind up (further), release to throw |
| Full draw (class special) | **Fantail**: three arrows in a fan | **Throughbolt**: pierces everything, staggers | **Shatterstone**: bursts into shards where it ends |
| Quiver (`combo` in the params) | 5 arrows | 1 bolt | 3 stones |
| Comes back | 1 arrow at a time, sooner while you don't shoot; **every dash hands you one** | cranking after each shot; **standing still cranks faster** | one by one; **a hit after a bounce hands the stone back** |
| Gives up | falls off past its short range | slow feet while drawing; weak up close | arcs, weak without a bounce |
| Sweet spot | airborne or just out of a dash ("fleet"): more damage | far targets: more damage (it tires again towards the edge of the screen) | each bounce adds damage |

## The resource: the quiver

No arrows are bought or carried. Every ranged weapon has a small quiver that refills by itself
(`refill_secs` per shot after `refill_delay` without shooting) and faster by the family's own
habit above. The **last shot of a quiver that has been
full** since it was last empty is the finisher (melee's combo finisher rule: `finisher_pct`; its pip
turns gold). Shooting every arrow as it comes back never earns one, and a rack of one bolt has none. Empty: the button clicks, nothing flies.
Resting does nothing to it: a rest needs 4 s without a blow (a shot that hits is one), and by then
every quiver is full again.

The bow shoots on the press like a slash swings on it, and holding on charges its special like a
heavy swing: tap to shoot, hold for the Fantail. Holding never repeats (the right stick does: it
has no taps). The Fantail takes up to three arrows and is as many arrows as it got. For the other
two a tap is the weakest shot and a full draw *is* the special; held right through the cranking,
the next draw starts by itself. A press up to 0.15 s early waits for the weapon. A hit taken, a
stagger, a dash or an open menu lets the string down without a shot; still holding, the draw
starts over. Putting the weapon away ends the shots in the air.

Damage of a hit = a melee hit's own numbers (`roll_hit`, `kit_blow`: relics, auras, crit heal,
kindle, statuses, coatings, the finisher) times `ranged::damage_pct`: draw x distance x bounces x
fleet. A special pays its kindle once, however many arrows land (the others pay as ordinary hits).
The special multiplies that by its `power` (`abilities.json` `weapon_specials`, percent of
**such a hit**, not of Attack) and `special_power_pct`. A Shatterstone hits a foe once: the stone,
its 26 px burst or one of its splinters (half damage, 62 px further). It bounces like any stone and
breaks on a foe or where its last bounce ends.

Shots count as what slashes count as: the tutorial's "attack", the "special" quests, weapon skill XP,
Kindred Strike, the full-health wave relic (once per attack, not per arrow). Never pogo, no
deflecting, no recoil.

Tree and relic effects keep one meaning each: `combo_extra` = +1 quiver, `reach_pct` = range,
`swing_speed_pct` = cadence, draw and refill, `special_power_pct` = the full-draw special,
`weapon_damage_pct`, `knockback_pct`, crit and on-hit statuses as in melee. Pogo bonuses never
apply (a downward shot doesn't bounce you).

Hands that draw don't refill: nothing comes back into the arbalest's rack or the sling's pouch
during a draw (a second bolt is a quicker volley, not twice the bolts). The bow does refill while
its Fantail is drawn.

Three effects belong to ranged trees only (`Bonuses` fields, applied by `ranged_build::tuned`,
whose `RangedDef` is what the game shoots with):

| Effect | Does |
| --- | --- |
| `quiver_refill_pct` | shots come back that much faster (on top of `swing_speed_pct`) |
| `sweet_spot_pct` | points on the family's own habit: bow `fleet_pct`, arbalest `sweet_pct`, sling `bounce_damage_pct` |
| `bounce_extra` | stones skip this many more times |

Relics: everything that speaks of hits, crits, kills, damage in the air, in deep water or at low
health works for shots; so does the full-health wave (one per attack). Only the pogo bonuses don't.

## Specials (`abilities.json`, `weapon_specials`)

`power` is percent **of the family's ordinary shot** (weapon damage and sweet spots included), not
of Attack as for melee specials. Fantail: 75 per arrow, up to three arrows. Throughbolt: 150 and
a stagger, on everything in line. Shatterstone: 144 to whoever it strikes or its burst catches
(26 px); splinters do a third of that to others.

## Thick hides

A boss is large, slow and in sight: the pilot landed 75-98% of its shots on them and never had to
wait, while a blade reaches it less than half the time. So a boss's hide takes only part of every
arrow, bolt and stone: `shot_pct` of its entry in `enemies.json` (100 when left out).

| | Colossus | Kilnwraith | Soughmother | Falselight | Counterpoise | Ferrymaster | Assayer |
| --- | --- | --- | --- | --- | --- | --- | --- |
| A shot does | 60% | 54% | 54% | 68% | 62% | 60% | 60% |

It counts for shots alone (specials and splinters too), from any distance. Abilities, burns, poison
and blades do their full harm. The shooter's client takes it off with the rest of its damage sum
(`game/ranged.rs`), so the damage number is what the boss lost. Players read about it in Help,
"Thick hides". Ordinary foes and elites have no hide.

**Stagger.** A boss counts the hits it takes and staggers at its `stagger_hits`. A hit of someone
with a ranged weapon counts `stagger_pct` (`ranged.json`) of a blow: bolts and stones 100, arrows
50, so two arrows are a blow. The zone keeps the fraction.

## Balance

Judged by the pilot (`scripts/ranged_measure.sh`), solo, as the typical character of the place:

- a boss from the distance a family likes: 85-100% of the short blade's DPS on average over the
  three; from as far off as the weapon carries (`EXTRA=--pilot-afar`) 80-95%;
- zones: kills per minute and time to kill within about 15% of melee;
- the families within about 12% of each other.

Bosses, typical gear with an affix of its own on each piece (`GEAR=mixed`), competent pilot, runs of 15 minutes; means of 16 seeds
for the blade, of 6 (Colossus, Kilnwraith) or 10 for the rest. DPS is the boss's lost HP per second over every attempt:

| Boss (level) | Melee | Bow | Arbalest | Sling | Ranged / melee | From afar (model) |
| --- | --- | --- | --- | --- | --- | --- |
| Lantern Colossus (30) | 190 | 203 | 172 | 175 | 0.96 | 0.90 |
| Kilnwraith (42) | 194 | 196 | 190 | 182 | 0.98 | 0.95 |
| Soughmother (50) | 159 | 170 | 173 | 144 | 1.02 | 0.94 |
| Falselight (58) | 346 | 313 | 300 | 259 | **0.84** | 0.79 |
| Counterpoise (66) | 395 | 328 | 329 | 269 | **0.78** | 0.75 |
| Caretaker (74) | 338 | 324 | 354 | 282 | 0.95 | 0.89 |
| Runs won | 83 of 96 | 49 of 52 | 46 of 52 | 46 of 52 | | |

What misses the goal: the Falselight by a hair, the Counterpoise by 0.07 (both hides let through too little: `shot_pct` 68 and 62), and the sling,
0.84 of the blade over the six where bow and arbalest have 0.97 and 0.95. Nothing was changed for it. A ratio of two such means is worth
about +-0.1 (bootstrap, 90 %), at the Caretaker +-0.2. At the Colossus nobody wins often: the blade 5 of 16 runs, the three together 5 of 18.

(These tables used to be measured with the same affix on all four pieces, which the level alone decided: 277 DPS for the blade at the
Colossus, 128 to 279 at the others. Older ones yet missed the end of an attempt when the boss was hurt again by the next status line.)

What follows, down to the zones, was measured in that gear (`GEAR=alike`) and not again:

**Why bow and sling won so seldom then.** Not corners: they take 11 and 16 % of their hits at the arena's wall, a blade 13 %.
Not healing either: every weapon loses 0.53-0.58 of a health bar a minute and gets 0.31-0.36 back. It is the length of
the fight: a pilot lasts about 220-250 s whatever it holds, and a win takes 230-350 s, so a little less damage decides:
the best attempt of a 15-minute run (a win = 0) leaves the boss 2 % on average with a blade, 7 % with the arbalest, 8 % with
the sling, 12 % with the bow. What hurts a shooter most is the boss running into it (well over a third of the harm), then
its bolts and orbs.

**Thrown clear.** The body of a boss or mini-boss (walking into you, or in a rush, a leap, a swoop) does 25 % less harm to
somebody with a ranged weapon or a focus in hand, and throws them 30 % further: back to where their weapon works. Its blows, claws,
bolts, waves and the floor's dangers do what they always did, and a blade gets nothing of it (`CombatTuning::body_blow`,
`tuning.json` `clear_harm_pct`, `clear_knock_pct`; 100 and 100 turn it off). Fifteen-minute runs, three seeds each (blade: 16 runs), `GEAR=alike`, won
/ least the boss had left on average (0 = won):

| | Blade | Bow | Arbalest | Sling | Wisplamp | Spindle | Censer | All six |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Before | 10 of 16, 2 % | 3 of 15, 11 % | 4 of 15, 9 % | 2 of 15, 11 % | 4 of 15, 8 % | 1 of 15, 13 % | 6 of 15, 15 % | **20 of 90** |
| Now | the same | 4 of 15, 10 % | 8 of 15, 6 % | 6 of 15, 7 % | 6 of 15, 5 % | 6 of 15, 10 % | 6 of 15, 11 % | **36 of 90** |

By boss (all six, before / now): Colossus 8 / 12 of 18, Kilnwraith 3 / 4, Soughmother 6 / 12, Falselight 0 / 0, Counterpoise 3 / 8. DPS is
the same (0.9 of the blade's). (The Falselight's helpers have been made lighter since: [GAMEPLAY.md](GAMEPLAY.md#the-falselights-helpers).) A thinner hide
for it (73 / 80 % let through) was tried first: DPS then passed the blade's and still only 2 of 24 won, so the hide stayed as it was.

Zones, `GEAR=mixed`, competent pilot, 5 minutes a run, means of 8 seeds: kills per minute / median seconds to kill / harm to a foe per second:

| Zone (level) | Melee | Bow | Arbalest | Sling | Ranged / melee |
| --- | --- | --- | --- | --- | --- |
| Rootwound (5) | 3.3 / 6.8 / 9 | 5.2 / 8.2 / 14 | 4.3 / 10.9 / 10 | 5.6 / 8.6 / 15 | 1.54 / 1.36 / 1.43 |
| Glimmer Hall (26) | 5.7 / 13.2 / 44 | 3.6 / 15.6 / 24 | 3.7 / 12.9 / 40 | 4.0 / 14.0 / 41 | 0.66 / 1.07 / 0.81 |
| Chime Spires (46) | 1.6 / 12.5 / 56 | 3.2 / 6.4 / 94 | 3.1 / 10.4 / 62 | 2.2 / 7.9 / 101 | 1.72 / 0.66 / 1.53 |
| Slack Lines (62) | 2.0 / 9.3 / 198 | 2.0 / 6.4 / 279 | 2.5 / 4.2 / 427 | 2.1 / 6.1 / 292 | 1.08 / 0.60 / 1.68 |

Only Slack Lines is within the 15 % in kills. But it goes both ways, and where an archer kills faster (Rootwound) each kill takes longer: it is the
way from foe to foe that decides, not the damage, so no single number puts it right. Time to kill on paper is on par
(`ranged_keeps_pace_with_melee`).

**Pace.** These runs go faster than real time, and then whatever goes by the wall clock (platforms, gusts, turning hollows) all but stands still.
At the game's own pace (`REALTIME=1`) Slack Lines comes out the same (4 seeds: bow / melee 1.11 in kills, 1.03 before). Glimmer Hall with its two
platforms, 8 seeds, nothing else on the machine: blade 5.2 kills a minute, bow 3.7 (0.70, nine times in ten between 0.62 and 0.80), censer 4.7 (0.90).
None of the arenas has a platform, a gust, a tide or a hollow that turns.

**Why the bow is slower in Glimmer Hall.** Not the height: hardly anybody fights the foes on the upper ledge, whatever the weapon. It fells as many
Shellgrubs as the blade (8.9 a run, 7.6) but less than half of what stands in the crowded middle (Stonehorns 1.5 instead of 4.9, Bloomspitters 2.5 and 5.5,
Driplurks 2.4 and 4.8): it backs off from the crowd, is at either end of the hall a quarter of the time (the blade a ninth), and a wounded
Stonehorn lasts 73 s instead of 18. Of its arrows 68 % hit, 22 % end in rock. In all it does 0.79 of the blade's damage. Most of that is how the bot
walks, so no number is proposed; a person should try the hall with a bow.

The model follows: `balance_model::played` is the character on paper (the best a competent player
keeps up out of taps, specials and both, trickled or in volleys, with the real quiver and draw)
times what the pilot measured: `PLAY` (habits by family: zones, bosses, bosses from afar),
`BOSS_FIGHTS` (the share of a fight each side gets to use), `ZONE_SHOTS` and `ZONE_KIT`.
`cargo test -p coop-client --lib balance_sim -- --nocapture` holds it to the goals above
(`ranged_keeps_pace_with_melee`, `shooting_a_boss_is_no_shortcut`), to the measurements
(`the_model_says_what_the_pilot_measured`), and the rhythm to its purpose
(`volleys_beat_trickling`: the best volley beats shooting each shot as it returns).

### Measuring again

After a change to gear, trees or a boss (or when `the_model_says_what_the_pilot_measured` fails):

1. `cargo build -p coop-client`, then with `B=shardcrown_arena:30,wraith_arena:42,sough_arena:50,false_harbour:58,great_balance:66,last_shutter:74`:
   `OUT=m PLACES=$B WEAPONS=melee,bow,arbalest,sling RUNS=6 JOBS=4 scripts/ranged_measure.sh`; the
   same with `OUT=a WEAPONS=bow,arbalest,sling EXTRA=--pilot-afar`; and `OUT=z
   PLACES=rootwound:5,glimmer_hall:26,chime_spires:46` with all four. About 25 minutes on four cores.
   (Don't rebuild or edit `godot/data` meanwhile: measure in a copy of the worktree.)
2. `scripts/ranged_report.py table m/runs.tsv`. Compare `dps_all`; a single run is worth +-20%.
3. Off by the same factor for all three families on one boss: that boss's `shot_pct`. One family off
   everywhere: its `damage_pct` (`WeaponClass::params`) or refill. All of ranged off in zones: the
   three `damage_pct`, then the hides the other way.
4. Bring the model along: `PLAY` from the columns named in its comments; `BOSS_FIGHTS` = `by_weapon`
   (for ranged over the hide, for melee over 1 / 0.65) and `by_ability + by_status` over what
   `focus_shares_on_paper` (an ignored test) prints; the shares in the test's `MEASURED`. One
   seed can be off by 20 % (each has gear of its own too), so take six or more, and more for the blade: every ratio hangs on it.
5. Zones need `RESPAWN` (the script's default, 20 s): foes don't come back by themselves.

## Aiming

Eight directions from the movement keys / left stick (neutral = the way you face), on the ground
and in the air. The shot then bends to the nearest foe with a clear line inside a narrow cone
(`assist_deg`). Extra: **Aim** (hold: `aim`, L / F on the keyboard) plants your feet so the
direction keys only aim, and shows the flight line (a sling shows its arc whenever it is wound up).
Straight down on the ground means down ahead. The aim leads a moving foe (the bracket stays on the foe), and a lobbed stone is thrown
above its target at the arc its power allows; without a target a level throw leaves `loft_deg` upwards.
While anything of this is going on, Up is a direction: it opens nothing.

- **Mouse**: the left button is Attack at the pointer, at any angle: a bow shoots on the press and looses its Fantail
  when you let go, the other two draw while it is held and loose to where the pointer is as it comes up. The body turns
  to the pointer and the flight line shows meanwhile. The line runs from the weapon, not the chest, and the shot leaves
  high enough to come down on the pointer: a sling's stone in the flat arc of its power, or, out of reach, as far along
  the line to the pointer as its power throws (so there is no `loft_deg`). It still bends to a foe in the cone. The keys
  keep walking, and the options for the hands count for the button as for Attack. Not in menus, on the developer tools
  or during a fade: a draw that one of them cuts off is let down, a click still waiting for the weapon too, and a button
  that went down for something else has to come up before it shoots.
- **Right stick** (gamepad): aims freely at any angle and shoots while it is pushed (for draw weapons: push to draw, let go to
  loose, the way it was last pushed).

What aims a shot is decided in `logic/aim.rs`: a shot leaves on the tick its stick or button comes up, or a moment later if
it was early, so the last direction counts until then, and no longer.

## Shots in the world

Shots stop at solid tiles, closed gates and sealed boss gates; stones bounce off them. They fly
through one-way platforms, doors standing open, moving platforms and crumbling ledges, as enemy shots
do, and water doesn't slow them. They break what they fly through that breaks (and fly on), strike down strikable enemy projectiles (both are spent; a Throughbolt goes on), never touch players
(no friendly fire) or resource nodes or levers. Guarded sides turn them like a slash from there.

## Network (protocol v18)

- `GameEvent::ShotLoosed { seq, shot, pos, vel }`: every client in the zone flies the same shot
  (`logic/ranged.rs`, deterministic: position, velocity, gravity, bounces against the same solids).
  `shot`: class id, top bit = full-draw special.
- `GameEvent::ShotEnded { seq, pos, how }`: the shooter's client is the only one that tests its shots
  against foes (as with slashes); its hits go through `Hit` -> `HitResolved`. This tells the
  others where it stopped and on what (0 spent, 1 rock, 2 foe, 3 shield, 4 projectile). Sent for every
  shot; one the receiver doesn't know (it hit the wall there first, or was loosed before they came) is
  ignored.
- One `ShotLoosed` per arrow, the Fantail's too. The Shatterstone's splinters are not sent: every
  client makes the same ones where the stone ended.
- A flight is flown in fixed steps of 1/240 s whatever the frame rate (under 3 px at top speed), so it is
  the same everywhere and can't skip a thin wall.
- Receivers refuse NaN, absurd positions and speeds over 1200 px/s and keep at most 24 shots per friend,
  160 in all. A friend's stone may skip up to three times more than the plain sling
  (`bounce_extra`); `ShotEnded` says when it really stopped.
- `PlayerState::aim` (u8, 0 = not aiming): bits 0-2 direction (1 side, 2 up-diagonal, 3 up,
  4 down-diagonal, 5 down), bits 3-4 phase (0 raising, 1 full draw, 2 loose, 3 follow-through),
  bit 5 = throwing (sling: the slash rows). `AnimState` stays what the legs do.

## Doll rows

`rig.ANIMS`, appended after `craft` (row = 22..), 4 frames each unless noted, frame = the phase above:
`aim_side`, `aim_up` (45 deg up), `aim_high` (straight up), `aim_down` (45 deg down): standing;
`air_side`, `air_up`, `air_high`, `air_down`, `air_low` (straight down): the same arms, legs as in a jump;
`run_aim`, `run_aim_up` (6 frames, looping): the run cycle's legs with the weapon held at full draw.
Bow and arbalest use them (front hand holds the weapon, back hand draws). The sling reuses the
`slash_side` / `slash_up` / `slash_down` rows: frame 0 is the wind-up, 1-3 the throw.

Weapon looks: variants 33-56 of the `weapon` layer, class = `[bow, arbalest, sling][(v - 33) % 3]`;
33-35 plain (tier I), 36-38 Tempered (II), 39-41 Cinderforged (III), 42-44 Galeborn (IV), 45-47
Tidewrought (V), 48-50 Mossbound, 51-53 Geode (cosmetic skins),
54-56 Starhung (VI). 95-97 are Daybright (VII): from 95 on six looks go by a list
(`cosmetic_catalog::DAYBRIGHT_LOOKS`: bow, arbalest, sling, wisplamp, spindle, censer).

Items: 131-133 tier I (Withy Bow, Millwright's Arbalest, Drover's Sling), 134-136 training weapons (one of them free from Wick),
1451-1453 Tempered, 1454-1456 Cinderforged, 1457-1459 Galeborn, 1460-1462 Tidewrought, 1463-1465 Starhung, 1489-1491 Daybright (order bow,
arbalest, sling).

## Effect sheets

| Sheet | Rows | What |
| --- | --- | --- |
| `shot_arrow`, `shot_bolt` | `a0 a22 a45 a67 a90` | flying right, turned up by that many degrees (the engine mirrors the rest); 2+ frames, short streak behind |
| `shot_arrow_full`, `shot_bolt_full` | same | the special's shot, brighter, longer streak |
| `shot_stone`, `shot_stone_hot`, `shot_stone_full` | none | tumbling stone; `_hot`: after a bounce; `_full`: the Shatterstone |
| `shot_shard` | none | a splinter of the Shatterstone |
| `loose_bow`, `loose_arbalest`, `loose_sling` | `a0 a45 a90` | release at the weapon |
| `shot_hit` | `flesh stone shield` | impact |
| `shot_stuck` | `arrow bolt` | a miss: the shaft shivers in the rock and crumbles (pointing right, mirrored) |
| `stone_skip` | `one two three` | the puff of the 1st / 2nd / 3rd bounce, brighter each |
| `stone_burst` | none | the Shatterstone's burst, radius = its hit circle (26 px) |
| `sling_whirl` | none, loop | the cord whirling overhead while winding up |
| `aim_dot` | `line end lock` | flight preview: a dot, the end, the bracket on an assisted target |

HUD: `ui/hud_quiver.png` (+ `ui.json` entry `hud_quiver`): 8x12 cells, rows `arrow bolt stone`,
columns `full empty last filling`.

## Sound events

`bow_draw bow_loose arbalest_crank arbalest_ready arbalest_loose sling_whirl` (loop) `sling_throw
stone_skip stone_shatter shot_hit_flesh shot_hit_stone shot_hit_shield quiver_empty quiver_refill`

## Code and tests

`logic/ranged.rs` (pure: aim, quiver, shooter, flight, damage), `logic/aim.rs` (pure: keys, stick or mouse, and the button), `nodes/game/ranged.rs` (input, hits,
network, poses, sounds, the test bot), `nodes/ranged_fx.rs` (all world art in one canvas item),
`nodes/quiver_hud.rs`. `--weapon=bow|arbalest|sling|<item id>[:item level]` wields one from the start;
`--bot --fight` then fights with it. Log lines: `[ranged] loosed seq= shot= aim= draw= [full] [at e=] [to=]` (`to`: the pointer),
`hit e= seq= dist= bounces= dmg=`, `ended seq= how= at=`, `remote shot by #`, `remote ended by #`. `--shot-storm=N` keeps N shots of every
kind in the air (perf scene `ranged-storm`, [PERFORMANCE.md](PERFORMANCE.md#ranged-combat)). Smoke
stages `ranged-bow`, `-arbalest`, `-sling`, `-mouse` (real mouse, menus, keys and right stick), `-gate`, `-coop`. The dev cheat `infinite` keeps the quiver
full; the debug view's hitbox layer shows shots. For the pilot: `View::ranged` (quiver, draw, ready) and
`Keys::aim`.

## Foes at range

Code: `crates/sim/src/enemy_ai/rouse.rs`; data: `ai.rouse` per kind in `enemies.json` (defaults:
`RouseParams` in `defs.rs`); tests: `enemy_ai/tests_range.rs`.

### The rule

- A hit is **far** when more than 90 px lie between the attacker's chest and the foe's body
  (`rouse::FAR`; the longest charged slash the controller allows reaches 83 px from the feet)
  **and** the attacker wields a ranged weapon or a focus ([MAGIC.md](MAGIC.md)) (`Hit::shooter` says where
  the shooter stood, and how much such a hit staggers). Damage over time is never far. Melee players never
  trigger any of this.
- An ordinary foe hit from afar is **roused** for `secs` (6) after the last such hit. It sees
  `sight` px (460), chases `haste` times faster while the shooter is far, no longer flinches at far
  shots (they push it a quarter as much; a chant still breaks), and shooters and casters use their
  attack at `range` / `height`. With a player close it fights as always.
- Who can `leap` springs up a ledge that high, or over a gap, at a shooter within 120 px to the side
  (0.45 s wind-up).
- After `patience` s (1.2) without getting closer it **takes cover** for 2.5 s: it backs off (the
  shield-bearers hold their ground) behind the pale ward of an elite shield and takes only `cover` %
  (25) of far shots; then it tries again. Shoot when the ward is down, or go closer: the ward does
  nothing against near hits.
- Bosses don't take cover. Shot from afar with nobody within 90 px for `patience` s (2.5) they are
  **kept at range**: they walk `haste` times faster, and against a target more than `height` px over
  the arena's floor they take the attacks in `swap` instead of those that can't get there. A player
  in melee, or 8 s without a far shot, ends it.
- Everything is replicated in `EntityState::ai` as it was: ordinary foes never used `phase` and
  `meter`; they now carry the stage (1 hunt, 2 cover, 3 leap) and the tenths of a second left.
  A boss's "kept at range" isn't sent: a zone made again finds out within `patience` s.

### What a shot can touch

- Under the floor (Slagworm), sleeping minions, a boss asleep or roaring (from afar):
  `EnemyBrain::shootable` is false; shots should fly through, the zone ignores the hit.
  Before this, every boss could be hit asleep from outside its trigger: the triggers are 260-300 px
  and the arbalest reaches 420.
- Hiding foes (Driplurk on the ceiling, folded Wicklure, burrowed Slagworm): `shows_itself` is
  false: no aim assist, or the bracket gives them away.
- Armour goes by the shot's flight at the impact (`blocks_shot`): flatter than 45 degrees it meets
  the slab or ward, steeper it goes over it. A lobbed stone is the answer to an Anvilback or to linked
  Cairnwardens.

### Per kind

"Today" is what it did before when shot from beyond its sight (aggro) or from a ledge.
Bow 230 px, arbalest 420 px, sling 200 px and more. Every foe on foot stood on its patrol and
died; hits only stunned the light ones over and over.

| Foe | Body, sight | Armour / hidden | Before | Now |
| --- | --- | --- | --- | --- |
| Shellgrub | 20x14, 110 | - | patrolled on | runs you down (400 px in 3.3 s), springs up 72 px; cover |
| Gloam Moth | 16x16, 130, only below it | - | hovered on | flies at you x3, dives up as well as down |
| Bloomspitter | 15x22, 190, 140 up/down | - | rooted, nothing beyond 190 | globs up to 450 px, 260 up/down |
| Stonehorn | 34x26, 170 | - | patrolled on | charges from afar (400 px in 2 s); cover under a ledge |
| Driplurk | 18x14, 120 | on the ceiling: no aim assist | fell, prowled, climbed back | an arrow knocks it down; hunts, springs up 112 px; cover |
| Anvilback | 26x24, 150 | front: flat shots turned | stood there, safe from the front | walks at you x2.2 behind its slab; slab up (cover) against shots from above |
| Slagworm | 18x22, 170 | under the floor untouchable | same | same; only hittable after it surfaced at someone |
| Cinderpot | 18x20, 210 | - | nothing beyond 210 | bombs up to 450 px, 260 up/down |
| Sparkmite, Hushmote | 8-10 px, 150 / 220 | asleep until called | hovered on | swarm the shooter; motes of a piper under fire come roused |
| Galeshrike | 22x14, 200, 60 above it | - | hovered on | rakes at the shooter, on the ground or on a ledge up to 300 above it |
| Reelhook | 20x18, 190 | - | patrolled on | comes x2.2, hooks up to 190 px and off ledges; cover |
| Cairnwarden | 22x28, 160 | front, linked: both sides | stood there | comes x2 but not out of its link; ward up against shots from above |
| Hushpiper | 16x26, 200 | - | stood there | calls motes from 450 px; cover in between |
| Wicklure | 12x44, 50 | a lantern | shot to pieces, rooted | from afar its glass turns every shot while folded; lure it out, shoot the neck |
| Ballastback | 28x24, 180 | rolling: everything from afar, also lobs | stood there | starts its roll from 360 px; only a shot from right above (or a pogo) stops it; cover |
| Knelljelly | 20x20, 170 | - | drifted on | swims at you x2.6 (400 px in 3.6 s) |
| Inkcuttle | 26x15, 220 | - | jetted once | ink bolts from 420 px, jets as ever |
| Drowned Oarsman | 18x36, 180 | - | stood there | strides at you x2.2; cover |
| Brinechoir | 24x30, 200 | - | stood there | backs off behind its ward; its song opens it (any hit breaks it) |
| Thudkin | 22x22, 170 | - | (new) | bounds up to 230 px, springs up 96 px; cover |
| Glintwing | 22x14, 250 | - | (new) | shoots from 440 px, any height |
| Lacuna | 14x34, 200 | folded: shots fly through | (new) | steps out beside you from up to 460 px, ledges too, wherever it sees you and there is floor; else cover |
| Lintelhob | 28x26, 160 | behind and above: lobs ring off | (new) | walks at you x2.4, its soft face first; cover turns the stone to you |
| Lodehulk | 32x42, 170 | - | (new) | comes x2.8; cover |
| Splicer | 16x22, 200 | - | (new) | goes on tying; alone it backs off behind its ward |
| The Assayer | 18x40, 250 | folded: shots fly through | (new) | as the Lacuna; slings its weight up to 460 px |
| The Ferrymaster | 20x40, 260 | - | lamp up to 200 px, one floor | lamp up to 400 px and up to ledges, one throw after another |

In the simulation (a shot every 0.8 s, 200 and 400 px on the level, ledges 140 and 200 px up that
nothing can climb) every kind acts within 2.0 s, except the Slagworm and the Wicklure, which can't
be hurt from there. Walkers under an unreachable ledge take 55-65 % of the damage shot at them,
shield-bearers 30-55 %.

### Bosses

Hits a minute on a shooter who never moves, from the best ranged spots of each arena (simulated;
the first number: nobody shoots, so it fights the way it did before; the range is over its three phases).

| Boss | Far corner | Side ledges | Top ledge | What changes when kept at range |
| --- | --- | --- | --- | --- |
| Lantern Colossus | 16-19 -> 13-15 | 6-11 -> 5-9 | **0 -> 9-15** | walks x2; slams become shards for a target 60 px up or more; it sees whoever shot it at any height |
| Kilnwraith | 26-54 -> 32-56 | 11-14 -> 15-23 | 4-7 -> 14-17 | dashes become leaps at a target 60 px up or more, and leaps then land on the ledge |
| Soughmother | 12-16 -> 18-23 | 8-40 -> 6-34 | 3-6 -> 6-7 | lances, squalls and debris become swoops at a target 170 px up or more (they start 190 px up) |
| Falselight | 33-59 -> 37-59 | 8-17 -> 8-17 | 6-16 -> 9-16 | walks x2; pincer, beam and scuttle become flares for a target 110 px up or more |
| Counterpoise | 11-40 -> 11-22 | 9-20 -> 8-19 (48 px up) | 9-20 -> 8-17 (96 px up) | walks x2; pan, swing and whirl become plumbfall for a target 40 px up or more (not kept at range, someone on a ledge gets weights instead of them). During a tip a shot through its open eye does 160 % |

(Lower numbers with shots than without: twelve hits stagger the Colossus.) The Colossus' top ledge
was a bug as well: 160 px up counted as nobody there, so the fight reset after 3 s.

### To check in play

Everything above is from the state machines on simulated flat ground. With the engine's shots merged:

1. Each boss from its top ledge with the arbalest: the Kilnwraith lands on the ledge and gets off it
   again; the Soughmother's swoop passes the one-way ledges; shards and flares over a ledge are seen in time.
2. A Shellgrub and a Driplurk springing up in a real zone (Glimmer Hall): no getting stuck in corners.
3. The ward of a foe in cover reads as "less damage", alone and online.
4. A bow at 100-230 px: the roused foe arrives, arrows don't pin it.
5. Shots pass a sleeping boss and a burrowed worm; the Wicklure clanks.
6. Two players, one in melee, one shooting: the boss keeps its normal pattern.
