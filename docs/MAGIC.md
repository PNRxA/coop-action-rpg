# Magic

Three weapon families that cast: the **focuses**. They are weapon classes like the melee and ranged
ones (own skill, own tree, gear tiers I-VI, looks, special), built on the same stat system. All
numbers live in `godot/data/magic.json` (glow, casts, lights) and `WeaponClass::params` (damage,
cadence, how many lights); what a special does per hit is `abilities.json` `weapon_specials`.

## The families

| | Wisplamp | Spindle | Censer |
| --- | --- | --- | --- |
| What it is | a caged lamp whose light leaves the cage | a drop spindle of bright thread | a swinging pot of coals on a chain |
| Class key; `class as u8`; id on the wire (`coop::weapon_class`) | `wisplamp` 11, 12 | `spindle` 12, 13 | `censer` 13, 14 |
| Skill (id, num) | Mothlight (`mothlight`, 28) | Threadwork (`threadwork`, 29) | Smoulder (`smoulder`, 30) |
| Plays as | **steer**: one light you fly through foes | **link**: stitch foes together, then pull | **place**: burning ground you lead foes over |
| Attack | hold: the wisp is out and flies the way you aim; let go: it comes home | each press throws a needle; it ties a **knot** (up to 4) | each press lobs a coal; where it lands it **smoulders** (up to 3) |
| Special | let go in the bright band: the wisp **bursts** where it is (**Wispburst**) | hold, let go: all threads **pull tight** (**Drawtight**) | hold, let go: all smoulders **flare up** (**Flare-up**) |

**Wisplamp.** The wisp flies at 230 px/s and turns 430 degrees a second towards where you steer; with
no direction held it goes for the nearest foe within 96 px, or straight on. It passes through foes,
the same one at most every 0.4 s, and slides along walls. At 230 px from the lamp it only turns
back; carried off further (1.6 times that) it comes home by itself. On its way home it flies through
everything and strikes what it meets outside the rock. It eats enemy projectiles that can be struck
down, 9 glow each. A guard turns it round.

**Spindle.** A needle flies straight for 200 px. The one that lands ties a knot to the foe, or one
more; a new knot renews all of them (6 s). At the limit the oldest is untied for it. Every *other*
knotted foe feels a needle that lands: 40 % of it (the echo). A knot is lost with its foe, or
340 px from you.

**Censer.** A coal is lobbed; its strike on a foe does 60 % and it drops at the foe's feet. It comes
to rest on floors and one-way ledges, and from a wall it falls straight down. A smoulder is 52 px
wide, burns 4.5 s and bites whoever stands in it every 0.5 s for 30 % of a hit, 50 % of that more for
each further smoulder under the same foe. It doesn't bite through rock. A new one at the limit puts the
oldest out.

## The rhythm: glow

Casting costs nothing you have to save up. It makes the focus **glow**, 0 to 100, and glow is
good until it is too much:

- every cast adds glow (needle 10, coal 17, the wisp 20 a second while it is out); from 0.7 s after the
  last one it cools by 72 a second;
- from 60 on the focus is **bright** (the gold part of the meter): every cast does 40 % more
  damage. A needle or a coal is worth what the glow was when it left, a wisp's pass and a smoulder's bite
  what it is at that moment;
- at 100 it **gutters**: dark for two seconds, no casting. The wisp goes out; knots and smoulders stay.
  The cast that puts it out still leaves, but a special being charged is lost with the glow;
- the special **pours the glow out**: the more there was, the harder it hits (20 % of its strength from an
  empty glow, 100 % from a full one, and the bright bonus on top), and it leaves none.

So the choice, all the time: stay in the gold and dance on the edge, or cash it in now.

**Neither quiver nor kindle.** The quiver is the other way round: a store that empties and asks for
a pause. A focus is never empty; it is the *eager* hand it punishes. Kindle is a third thing: earned by hits,
spent on abilities. The two meet in one place: casting an **ability draws 12 glow off**. A caster
with kindle to spend can stay in the gold longer, and an ability also strikes out the lights the focus left
(below), so the two hands feed each other.

The glow belongs to the character, not to the lamp: changing to another weapon and back keeps it as it was
(it doesn't cool meanwhile), but what was lit goes out. Leaving the zone resets it.

## Casting

A press up to the attack buffer early waits for the focus. Spindle and censer cast on every press; keep
holding to charge the special (0.4 s, faster with casting speed), let go to pour it. Letting go before
that does nothing more. Charged with nothing lit, or pressed while dark, it only clicks. A hit taken,
a stagger, a dash or an open menu breaks the charge, and calls the wisp home without a burst (a
dash doesn't: you can steer on through it).

Damage of a hit = a melee hit's own numbers (`roll_hit`, `kit_blow_worth`: Attack, crit, relics, auras, crit heal,
kindle, statuses, coatings) times the cast's percentage. There is no finisher (`combo` in the params is
how many lights it keeps). Hits that come often are only a part of a blow for kindle and for relics'
chances (`worth`): needle, coal and wisp a whole one, a bite 0.35, an echo 0.3. Of a special
the first foe pays in full, the others 0.4. Coatings come off whole blows only.

Casts count as what slashes count as: the tutorial's "attack", the "special" quests, weapon skill XP,
Kindred Strike, the full-health wave relic (once per cast). Never pogo, no deflecting, no recoil.

### Specials (`abilities.json`, `weapon_specials`)

`power` is percent of the family's hit, before the glow's strength, `special_power_pct` and the bright bonus.

| | Power | Does |
| --- | --- | --- |
| Wispburst | 330 | everyone within 40 px of the wisp, not through rock or closed gates |
| Drawtight | 80 per knot | everyone knotted, from any distance; 15 % more for each further foe on the thread (up to 45 %). Two or more are pulled together, one alone comes to you |
| Flare-up | 140 | everyone within 36 px of a smoulder; more under several, as the bites; burns (3 s) |

## Limned

Foes struck by a focus are **limned** for 4 s (status 6, a pale mark over the head). The next
blow that is *not* a focus's strikes the light out: a friend's blade or shot, or any ability, yours too. That blow does
**60 %** more, and the caster's glow cools by 8. For 1.5 s after that the foe can't be limned again. Damage
over time neither limns nor strikes.

- Alone it is a reason to use abilities: cast, then Cinder Bolt.
- With friends it is a gift to whoever hits hard, and it buys the caster more casts.
- Two casters don't use up each other's lights; they renew them.
- Only foes are limned. A message that says otherwise about a player is not believed
  (`StatusKind::on_players`).

It doesn't count for Kindred Strike (that asks for burn, chill, poison or stagger); both can fall on one blow.

**Statuses.** Relic chances and coatings ail foes through casts as through blows. **Drawing tight spreads
ailments**: if one foe on the thread burns, is poisoned or chilled (the first of these that applies), all of them get
it, anew (burn 3 s, poison 5 s, chill 3 s).

## Skills, abilities and relics

A cast trains its weapon's own skill, like any weapon hit. It is no ability: it trains no Emberlore, and
`ability_damage_pct`, ability cost and cooldowns don't touch it. *Status duration* (Emberlore, relics) lengthens the
statuses relics put on your hits and Flare-up's burn; it does nothing for limned or for what Drawtight spreads.

Tree and relic effects keep one meaning each: `combo_extra` = one more knot or smoulder, `reach_pct` = range
(needle, coal, the wisp's leash), `swing_speed_pct` = casting and charging (the wisp: how fast it
flies, turns and strikes again), `special_power_pct`, `weapon_damage_pct`, `knockback_pct`, crit and
on-hit statuses as in melee. Pogo bonuses never apply.

Six effects are for focuses only (`Bonuses` fields; all but the last applied by `magic_build::tuned`,
whose `MagicDef` is what the game casts with):

| Effect | Does | Cap |
| --- | --- | --- |
| `glow_cool_pct` | glow cools that much faster | 60 |
| `bright_pct` | points more damage while bright | 40 |
| `bright_early` | the gold begins that many points earlier | 25 |
| `light_secs_pct` | knots and smoulders last longer; the wisp heats its lamp that much slower | 60 |
| `gutter_pct` | shorter darkness | 70 |
| `limn_pct` | a light you limned is struck out for that many points more, and cools you that much more | 60 |

Relics made for them: Smoked Glass (gold 12 earlier), Snuffer's Cap (half the darkness, cools 10 % faster), Moth
Locket (lights 30 % longer, +8 while bright), Wickbinder's Cord (`limn_pct` 30, quicker revives). Everything
that speaks of hits, crits, kills, damage in the air, in deep water or at low health works for casts.

## Aiming

As with ranged weapons ([RANGED.md](RANGED.md#aiming)): eight directions from the movement keys or the left stick, neutral = the
way you face; needles and coals bend to the nearest foe with a clear line in a narrow cone (14 and 16 degrees); **Aim** (hold:
L / F) plants your feet so the keys only aim, or only steer. A level coal leaves 24 degrees upwards.

- **Mouse**: the left button casts at the pointer; held, the wisp flies after the pointer. It works
  beside the attack key, and not in menus or on the developer tools.
- **Right stick**: aims at any angle and casts while it is pushed (it has no taps, so it repeats and never
  charges); the wisp is out while it is pushed and goes home, or bursts, when you let go.

While anything of this is going on, Up is a direction and opens nothing.

## Casts in the world

- Solid tiles, closed gates and sealed boss gates stop needles, coals and the wisp; a burst or a flare doesn't
  reach through them. All three fly through one-way platforms (a falling coal rests on one).
- They break pots and crates on their way. They **pull no lever**, touch no resource node and no player.
- A wisp may find a gap over a closed gate that is too low for a body. That opens nothing.
- What a shot can't touch, a cast can't: foes under the floor, a boss asleep (from afar). Hiding foes draw no
  aim and no wisp. Guards turn casts as they turn shots, by the direction of flight.
- Hit from further than 90 px, foes are roused and bosses kept at range as by a shot
  ([RANGED.md](RANGED.md#foes-at-range)).
- A boss's hide takes its part: `cast_pct` of its entry in `enemies.json`, or `shot_pct` where there is none. Towards a boss's
  stagger a hit counts `stagger_pct` of a blow: wisp 60, needle 50, coal and bites 40.
- The bearer of a trial's lantern can't cast.

## Network (protocol v24)

- `GameEvent::FocusCast { seq, cast, pos, vel }` (zone): a cast. `cast` = class id, top bit = the special
  (`vel[0]` is then its strength 0..1). Every client flies the same needle or coal from it (`Bolt`, fixed steps of 1/240 s).
- `GameEvent::FocusLit { seq, pos, entity, how }`: what became of it: 0 gone, 1 a smoulder, 2 a knot on `entity`,
  3 turned by a guard, 4 a smoulder went out, 5 the light on `entity` was struck out (both `seq` 0). With a knot the high half of `how` is how many the
  caster keeps; 4 with an `entity` unties that foe.
- `PlayerState::glow` (0-100, 255 = guttered) and `PlayerState::wisp` (px from the player, none = in its lamp): friends see the wisp
  glide after it. `PlayerState::aim` carries the pose, as for ranged weapons.
- Only the caster's client tests its casts against foes; hits go through `Hit` -> `HitResolved`.
- **Limned** rides in the hit: `Hit::limn` (how long, and the caster's `limn_pct`) if it limns, `Hit::strikes` if it strikes a light
  out, beside the status it carries itself. The zone decides, multiplies the blow and replicates the status like any other.
- When a blow strikes a light out, the zone says so (`FocusLit` with `how` 5 and the foe): every client
  shows it, and the caster whose light it was cools.
- Receivers refuse NaN, absurd positions and speeds, and keep at most 12 bolts and 6 lights per friend; a friend's
  light nobody ends goes out by itself (10 s).

## Doll rows

No rows of their own. Wisplamp and spindle are held out with the ranged `aim_*`, `air_*` and `run_aim*` rows, the censer
swings with `slash_side` / `slash_up` / `slash_down` like the sling (bit 5 of `aim`). While the wisp is out the lamp
points after it. The dressing room calls these poses "Cast" and "Cast up".

## Items and looks

Weapon looks: variants 57-80 of the `weapon` layer, class = `[wisplamp, spindle, censer][(v - 57) % 3]`; 57-59 plain (tier
I), 60-62 Tempered, 63-65 Cinderforged, 66-68 Galeborn, 69-71 Tidewrought, 72-74 Starhung, 75-77 Mossbound, 78-80
Geode (cosmetic skins). 98-100 are Daybright ([RANGED.md](RANGED.md)).

Items: 141-143 tier I (Fenlight Lamp, Carder's Spindle, Chandler's Censer), 144-146 training weapons (Pell sells them),
1466-1468 Tempered, 1469-1471 Cinderforged, 1472-1474 Galeborn, 1475-1477 Tidewrought, 1478-1480 Starhung, 1492-1494 Daybright (order wisplamp,
spindle, censer).

## Effect sheets and HUD

| Sheet | Rows | What |
| --- | --- | --- |
| `cast_focus` | `wisplamp spindle censer` | a cast at the focus |
| `wisp`, `wisp_trail` | `calm bright`; none | the wisp and the motes it leaves |
| `wisp_burst`, `wisp_out` | none | Wispburst (40 px); going out or home |
| `needle` | `a0 a22 a45 a67 a90` | flying right, turned up by that many degrees (the engine mirrors the rest) |
| `knot`, `knot_snap` | `calm bright`; none | a knot on a foe; pulled tight |
| `coal` | none | in flight |
| `smoulder` | `fresh low` | burning ground, anchor = its middle on the ground; `low`: the last second |
| `smoulder_light`, `smoulder_out`, `smoulder_flare` | none | it settles; it dies; Flare-up (36 px) |
| `glow_bright`, `glow_gutter` | none | sparks round a bright focus; it goes dark |
| `limn_mark`, `limn_strike` | none | over a limned foe; the light struck out |

A limned foe shows `limn_mark` in place of a `status_marks` row; the icon is `status_limned`. The thread between knots is drawn by `nodes/magic_fx.rs`.

HUD: `ui/hud_glow.png` (`ui.json` entry `hud_glow`): the meter sits where the quiver does, with a pip for every light the
focus can keep.

## Sound events

`wisp_out wisp_hum` (loop) `wisp_home wisp_burst needle_throw knot_tie threads_snap coal_lob smoulder_light
smoulder_flare cast_hit glow_bright glow_gutter limn_strike`; a dark focus clicks with `quiver_empty`. Captioned: `glow_bright`,
`glow_gutter`, `quiver_empty`.

## Balance

Judged by the pilot (`logic/pilot/mage.rs`, `scripts/ranged_measure.sh` with `WEAPONS=melee,magic`) by the bounds the ranged
weapons have ([RANGED.md](RANGED.md#balance)): bosses at 85-100 % of the short blade's DPS on average over the three
families, zones about as quick, the families within 12 % of each other.

**Bosses** (typical gear with an affix of its own on each piece, `GEAR=mixed`; competent pilot, 15 minutes a run; means of 16 seeds for the blade, of 6
(Colossus, Kilnwraith) or 10 for a focus; DPS = the boss's lost HP per second over every attempt):

| Boss (level) | Melee | Wisplamp | Spindle | Censer | Magic / melee | From afar (model) | A cast does (`cast_pct`) |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Lantern Colossus (30) | 190 | 169 | 179 | 200 | 0.96 | 0.90 | 72 % |
| Kilnwraith (42) | 194 | 190 | 207 | 233 | **1.08** | 1.03 | 98 % |
| Soughmother (50) | 159 | 190 | 176 | 108 | 0.99 | 0.95 | 57 % |
| Falselight (58) | 346 | 318 | 267 | 284 | **0.84** | 0.83 | 75 % |
| Counterpoise (66) | 395 | 368 | 342 | 408 | 0.94 | 0.92 | 85 % |
| Caretaker (74) | 338 | 374 | 342 | 412 | **1.11** | 1.08 | 85 % |
| Won | 83 of 96 | 47 of 52 | 47 of 52 | 48 of 52 | | | |

Families over the six bosses: 1.00, 0.96, 1.00 of melee. The censer is poor against the Soughmother: she flies, and
coals burn on the ground. What misses the goal: Kilnwraith and Caretaker let a little too much through, the Falselight a hair too little. Each ratio
is worth about +-0.1 (bootstrap, 90 %), the Caretaker's +-0.2. Nothing was changed for it.

(Bosses throw casters clear. Measured when that came, `GEAR=alike`: the three won 18 of 45 instead of 11, with the same DPS, see
[RANGED.md](RANGED.md#balance), "Thrown clear".)

**Zones** (`GEAR=mixed`, 5 minutes a run, foes come back after 20 s; means of 8 seeds; kills a minute / median seconds to kill / harm to a foe
per second):

| Zone (level) | Melee | Wisplamp | Spindle | Censer | Magic / melee |
| --- | --- | --- | --- | --- | --- |
| Rootwound (5) | 3.3 / 6.8 / 9 | 4.6 / 8.7 / 12 | 5.9 / 6.5 / 16 | 4.9 / 7.3 / 12 | 1.57 / 1.10 / 1.48 |
| Glimmer Hall (26) | 5.7 / 13.2 / 44 | 4.8 / 14.5 / 41 | 4.5 / 12.5 / 37 | 4.9 / 11.7 / 44 | 0.83 / 0.97 / 0.94 |
| Chime Spires (46) | 1.6 / 12.5 / 56 | 2.6 / 10.4 / 92 | 3.1 / 5.8 / 122 | 2.4 / 12.3 / 44 | 1.64 / 0.76 / 1.53 |
| Slack Lines (62) | 2.0 / 9.3 / 198 | 2.2 / 8.4 / 209 | 2.1 / 6.3 / 297 | 2.1 / 6.2 / 340 | 1.06 / 0.75 / 1.42 |

As with the ranged weapons ([there](RANGED.md#balance), also on the pace these runs go at) the way from foe to foe decides the kills a minute.

**The glow** (`balance_sim::the_gold_is_where_to_be`): sustained damage on one target, in plain hits a second, level 30, with a person's
rhythm:

| | Under the gold | In the gold, no special | Up to the top, then the special (its share) | Hammering, it gutters |
| --- | --- | --- | --- | --- |
| Wisplamp | 1.4 | 2.8 (bursts at once) | 3.0 (33 %) | 1.6 |
| Spindle | 1.1 | 1.5 | 2.7 (39 %) | 1.4 |
| Censer | 1.7 | 2.3 | 2.8 (43 %) | 1.8 |

In play the pilot has it bright 16-33 % of a boss fight and lets it gutter 0.1-0.8 times a minute. (Before the first
tree nodes a censer's three coals burn about as well as they flare.)

**Measuring again**: as [there](RANGED.md#measuring-again), with `WEAPONS=melee,magic`. One boss off for all three: its
`cast_pct` in `enemies.json`. One family off everywhere: its `damage_pct` (`WeaponClass::params`). Then the model
(`balance_model`): `CASTS` from the columns named in its comments, `casts` and `cast_kit` of `BOSS_FIGHTS` = the measured
`by_weapon` over the hide, and `by_ability + by_status`, over what `focus_shares_on_paper` (an ignored test) prints; the shares in `the_model_says_what_the_pilot_measured_of_magic`.

### Two players

Two pilots against a boss, one run each, `GEAR=alike` (`MIX=melee,<focus> PARTIES=2 scripts/boss_measure.sh`), seconds to the win.
Every pair won at the first attempt with nobody down. The blade struck out a light every two to three seconds.

| Boss (level) | Two blades | Blade and wisplamp | Blade and spindle | Blade and censer | Blade and bow |
| --- | --- | --- | --- | --- | --- |
| Lantern Colossus (30) | 178 | 173 | 161 | 163 | 171 |
| Kilnwraith (42) | 184 | 202 | 161 | 190 | 182 |

## With the Access options

([SETTINGS.md](SETTINGS.md#access), "For new features" in [UI.md](UI.md))

- **Hold to keep attacking**: spindle and censer cast at their own pace while held. The wisplamp counts as a weapon
  that is drawn, with the glow as its draw: at 85 it lets go, so it bursts wisp after wisp in the gold and never goes
  dark. **Charged attack** pours the special with one press (`Focus::in_hand`). Both hold for the mouse button too.
- **Aim help**: needles and coals bend as shots do. On Strong a wisp nobody steers makes for foes 192 px off, not 96.
- **More time**: an early press waits longer. The right stick doesn't aim where it walks.
- The meter tells its states by shape: a tick and a white line in the gold, broken slabs when dark, pips full or hollow.
  Bright and dark have captions, dark is read aloud. The calm picture keeps the threads from shivering.

## Code and tests

`logic/magic.rs` (pure: glow, presses to casts, wisp, bolts, lights), `logic/magic_build.rs` (bonuses, the words of tooltip
and character sheet), `nodes/game/magic.rs` (input, hits, marks, network, poses, sounds, the test bot),
`nodes/magic_fx.rs` (all world art in one canvas item), `nodes/glow_hud.rs`.

`--weapon=wisplamp|spindle|censer|<item id>[:item level]` wields one from the start; `--bot --fight` then fights with
it. Log lines: `[magic] cast seq= <class> glow= [at e=]`, `wisp out seq=`, `wisp home from=`, `ended seq= <how> at=`, `smoulder at=`,
`hit e= <what> dmg=`, `special <name> strength= [bright]`, `guttered`, `light of e= struck out by #`, `our light on e= struck
out`, `remote cast by #`, `remote lit by #`. The dev cheat `infinite` keeps the focus from going dark; the debug view's hitbox
layer shows casts and smoulders. For the pilot: `View::magic` (`magic::Wielded`).

Smoke stages: `taps-magic` (the options for the hands), `magic-wisplamp`, `-spindle`, `-censer` (the bot in Rootwound), `-gate` (real keys: a lever, a closed and an open gate, a
sealed arena, guttering) and `-coop` (a censer and a blade: the same hits and casts on both screens, lights struck out by
the friend). Tests: `logic::magic`, `magic_build`, `barriers::casts_never_pass_a_closed_gate`,
`barriers::casts_and_shots_pull_no_lever`, `casts_glow_and_wisp_stay_in_the_zone` (relay), `focuses_and_magic_skills_round_trip`
(saves). The UI tour has a `*magic*` step for every screen a focus shows in.
