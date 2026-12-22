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
| Attack | press looses at once; hold repeats | hold to draw, release to loose | hold to wind up (further), release to throw |
| Full draw (class special) | **Fantail**: three arrows in a fan | **Throughbolt**: pierces everything, staggers | **Shatterstone**: bursts into shards where it ends |
| Quiver (`combo` in the params) | 5 arrows | 1 bolt | 3 stones |
| Comes back | 1 arrow at a time, sooner while you don't shoot; **every dash hands you one** | cranking after each shot; **standing still cranks faster** | one by one; **a hit after a bounce hands the stone back** |
| Gives up | falls off past its short range | slow feet while drawing; weak up close | arcs, weak without a bounce |
| Sweet spot | airborne or just out of a dash ("fleet"): more damage | far targets: more damage | each bounce adds damage |

## The resource: the quiver

No arrows are bought or carried. Every ranged weapon has a small quiver that refills by itself
(`refill_secs` per shot after `refill_delay` without shooting) and faster by the family's own
habit above. The **last shot in the quiver** is the finisher (melee's combo finisher rule:
`finisher_pct`). Empty: the button clicks, nothing flies.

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
of Attack as for melee specials. Fantail: 100 per arrow, up to three arrows. Throughbolt: 150 and
a stagger, on everything in line. Shatterstone: 144 to whoever it strikes or its burst catches
(26 px); splinters do half of that to others.

## Balance

`cargo test -p coop-client ranged_keeps_pace -- --nocapture` plays a minute with the real quiver
and draw (`ranged::Shooter`) for the typical character of each class (`balance_model::typical_with`)
and compares times to kill: within 15% of the short blade and of the mean of the melee classes at
every tier, bosses shot from the greatest distance 5-20% slower. What it assumes about the person
(`balance_model::Play`), one target at a time:

| | Bow | Arbalest | Sling |
| --- | --- | --- | --- |
| Shots that land (ordinary / boss from afar; melee 65%) | 72 / 68% | 78 / 64% | 64 / 58%, a quarter of missed Shatterstones still catch |
| Sweet spot | fleet 45 / 60% | far 30 / 80% | one skip 40 / 35% |
| Dashes, standing still | every 3.5 s, 20% | every 4 / 3 s, 40 / 25% | every 4 s, 20% |

These are estimates, not measurements: check them with the pilot (`pilot/preset.rs`
`typical_with`) before moving the bounds. What a throughbolt or a fan does to a crowd comes on top.

## Aiming

Eight directions from the movement keys / left stick (neutral = the way you face), on the ground
and in the air. The shot then bends to the nearest foe with a clear line inside a narrow cone
(`assist_deg`). Extra: **Aim** (hold: `aim`, L / F on the keyboard) plants your feet so the
direction keys only aim, and shows the flight line. On a gamepad the **right stick** aims freely
at any angle and shoots while it is pushed (for draw weapons: push to draw, let go to loose).

## Shots in the world

Shots stop at solid tiles, closed gates and boss gates; stones bounce off them. They break
breakables, strike down strikable enemy projectiles (both are spent), never touch players
(no friendly fire) or resource nodes or levers. Guarded sides turn them like a slash from there.

## Network (protocol v18)

- `GameEvent::ShotLoosed { seq, shot, pos, vel }`: every client in the zone flies the same shot
  (`logic/ranged.rs`, deterministic: position, velocity, gravity, bounces against the same solids).
  `shot`: class id, top bit = full-draw special.
- `GameEvent::ShotEnded { seq, pos, how }`: the shooter's client is the only one that tests its shots
  against foes (as with slashes); its hits go through `EntityHit` -> `HitResolved`. This tells the
  others where it stopped and on what.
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

Weapon looks: variants 33-53 of the `weapon` layer, class = `[bow, arbalest, sling][(v - 33) % 3]`;
33-35 plain (tier I), 36-38 Tempered (II), 39-41 Cinderforged (III), 42-44 Galeborn (IV), 45-47
Tidewrought (V), 48-50 Mossbound, 51-53 Geode (cosmetic skins).

Items: 131-133 tier I (Withy Bow, Millwright's Arbalest, Drover's Sling), 134-136 training weapons,
1451-1453 Tempered, 1454-1456 Cinderforged, 1457-1459 Galeborn, 1460-1462 Tidewrought (order bow,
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
