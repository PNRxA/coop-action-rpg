# Skills

There is no single character level. Everything the player does trains a **skill**; each skill
levels from 1 to 50 on its own XP and has its own small **tree**, bought with that skill's
points only. Two derived numbers stand in where one number is still needed:

- **Total level** = the sum of every skill's level (30 at the start, 1500 at the end). Relic
  slots grow with it; the inspect panel and character select show it. Thresholds derived from
  Total (relic slots, the compendium's Total milestones) are authored for `total_baseline` (18)
  skills and shift by one for every skill added since (each starts at level 1), so adding
  skills never changes a character's entitlements (`SkillCatalog::total_shift`).
- **Combat level** = `(2 x best weapon skill + Barkhide + Emberlore) / 4` (formula in data).
  Enemy and loot scaling, gear requirements, the merchant's stock and prices, bounty rewards,
  nameplates, the party list and `PlayerState.level` / `PlayerProfile.level` use it.

Code: `crates/client/src/logic/skills/` (engine-free, unit-tested), session glue
`nodes/game/skills.rs`, the Skills tab `nodes/game/skills_menu.rs`, toasts `nodes/skill_toast.rs`.
Data: `godot/data/skills.json` (loaded from `res://data/` at startup; the build embeds the
same file as the fallback).

## The skills

| Skill | Trained by | Its tree (highlights) |
| --- | --- | --- |
| Thornblade, Longedge, Stonebreak, Reedlance, Fangwork, Hewing, Rootstaff, Reaping (one per melee weapon class) | hits and kills with that class (charged specials too) | Attack, weapon damage, crit, an extra combo swing, reach, swing speed, crit damage, a class choice (special power vs. knockback / reach / poison...), a capstone with another combo swing. **Weapon trees only apply while that class is wielded.** |
| Quickstring (bow) | hits and kills with a bow | a sixth arrow, crit and crit damage, faster nocking and refill, range; choice: Fantail damage or more damage while fleet; capstone *Rain of Reeds* (damage, speed, another arrow) |
| Windlass (arbalest) | hits and kills with an arbalest | a second bolt in the rack, crit damage, faster cranking, range, kindle per hit, knockback; choice: Throughbolt damage or more damage to far targets; capstone *The Last Word* (damage, crit damage, a third bolt) |
| Skipstone (sling) | hits and kills with a sling | a fourth stone, more damage per bounce, throwing speed, poison burrs, knockback; choice: Shatterstone damage or a fourth skip; capstone *Ninefold Skip* (damage, one more skip, one more stone) |
| Mothlight (wisplamp) | hits and kills with a wisplamp | a cooler focus, a longer leash, a faster wisp, crit damage; choice: Wispburst damage or a lamp that heats slower; capstone *Swarm of One* (damage, speed, bright sooner) |
| Threadwork (spindle) | hits and kills with a spindle | a fifth knot, longer thread, casting speed, crit damage, a cooler focus; choice: Drawtight damage or knots that hold longer; capstone *Whole Cloth* (damage, speed, another knot) |
| Smoulder (censer) | hits and kills with a censer | a fourth smoulder, longer throws, casting speed, crit damage, a cooler focus; choice: Flare-up damage or ground that burns longer; capstone *The Ground Remembers* (damage, speed, another smoulder) |
| Stride | ground distance actually covered (capped per second) | move speed, dash cooldown, sprint (faster after running a moment), haste after entering a zone, regen |
| Vaulting | jumps, air jumps, wall kicks, dashes, time in the air, wall slides, pogo bounces, deflects (capped per second) | **wall jump**, **double jump**, i-frames, pogo / airborne damage, a second air dash |
| Barkhide | damage taken (per % of Max HP), blows a shell absorbs, kills while hurt | Max HP, Defence, thorns, a periodic shell or stronger thorns, lethal-blow save |
| Emberlore | casting (by kindle spent), ability hits, kindle gathered, its share of kills | **Cinder Bolt, Barkward, Wisp Step, Rootquake, Glare Lure** (the old level unlocks), max kindle, kindle per hit, ability damage, cooldowns, cost, status duration |
| Tending | healing yourself / allies (allies count double), revives | Hearthmend heal / cost / channel time, tonics, **Lantern Pulse**, revive speed / HP, regen, party-heal power |
| Anvilwork | crafting, upgrading (by item level), rerolling, salvaging | cheaper upgrades / rerolls / crafting, more salvage; recipes need its level |
| Gleaning | chests, breakables, materials and coins picked up | pickup reach, coins, extra materials / gear / gems |
| Haggling | coins spent and earned at the merchant | lower prices, better sell prices, extra stock slots |
| Wayfaring | everything through `Game::on_discovery` (new zones a lot, secrets, waypoints lit, levers), known zones a little, shrines, gates | zone haste, a map that shows undiscovered zones, hazard (spike) ward, a bonus to its own XP |
| Kinship | assists, fighting near allies, healing allies, reviving, gathering near allies, serving feasts | **auras** for allies near you (damage, damage taken, regen; empowered), revive speed / HP, more XP from allies' kills, **Quickening Chime** |
| Delving, Foraging, Angling, Scrounging (gathering) | harvesting resource nodes (a skill check each; XP per harvest by node tier, quality, rich nodes) | wider timing windows, more yield, rare finds, rich nodes, faster regrowth; see [PROFESSIONS.md](PROFESSIONS.md) |
| Hearthcraft, Stillwork (production) | cooking at the kitchen / camp-fires, brewing at the still (XP per craft by recipe level) | fine batches, buff strength / duration, saved ingredients, extra outputs |

Quests and talking feed skills too, through `skills.json` `quest_xp` (rates for quest
rewards and dialogue choices, a small payment per finished objective to the skill its type
maps to, and one for meeting someone new): see [QUESTS.md](QUESTS.md#skill-xp-skillsjson-quest_xp).
The level-up jingle is `skill_level_up`, a learned tree rank plays `skill_node_learned`.

## XP sources and anti-grind

All rates are in `skills.json` `xp` / `kill`:

- **Kill XP** (the game's per-kill XP: kind x zone level x elite, times `kill.xp_mul_pct`) is
  split by `xp::split_kill` between the skills that dealt damage to that enemy in *your* view
  of the fight: weapon skills by damage, Emberlore by ability damage (at most
  `kindle_share_max_pct`); plus `toughness_pct` for Barkhide if you were hurt recently,
  `assist_pct` for Kinship if someone else hit it too, `near_ally_pct` if an ally was near.
  A kill you didn't touch (an ally's, in your zone) gives `shared_pct` to the combat skills you
  used in the last `recent_secs` seconds (Kinship's "Warm Company" raises it); idle players get
  nothing for combat skills.
- **Diminishing returns**: a skill more than `dim_grace` levels above the enemy gets
  `dim_step_pct` less per further level, down to `dim_min_pct` (kills and hits).
- **Caps**: running, acrobatics, hit XP and burst Gleaning sources go through token buckets
  (`*_cap_per_sec`). Running counts real ground displacement only (pressing into a wall or
  dashing in place gives nothing); a teleport doesn't count.
- **Flat sources** (chests, discoveries, forge work, revives) grow with the skill's level
  (`level_scale_pct`) so they stay meaningful.
- **Respawn loop** (resting, and only resting, revives fallen enemies): rest, clear, rest is
  ordinary play at matched level; once a skill outgrows the zone, diminishing returns cut kill and hit XP to
  `dim_min_pct`, so resting next to a low zone is not an XP engine.
- The balance simulation (below) asserts that the capped trickles alone need many hours
  (`min_idle_hours`) to max a skill.

## Trees

Each tree is a small graph on a 5 x 7 grid: a spine, side branches, one **exclusive choice**
(`group`: buy one, the other locks until a respec) and a **capstone** at level 45. Every node
has `ranks`, a `cost` per rank, a skill-level requirement `req` and `parents` (any one must
have a rank). One point per level above 1: at 50 a tree has 49 points, enough for everything
except one side of the choice. **Respec** is free and per tree (Skills tab -> a tree ->
Respec, asks once); abilities a tree granted leave the bar.

Node effects use the same vocabulary as relics (`kit::data::EffectKind`): stats (`stat` +
`Stat`), kindle / cooldown / cost / thorns / regen... plus tree kinds: `wall_jump`,
`double_jump`, `ability` (+ `ability` id), `weapon_damage_pct`, `combo_extra`, `reach_pct`,
`swing_speed_pct`, `knockback_pct`, `special_power_pct`, `crit_damage_pct`,
`quiver_refill_pct`, `sweet_spot_pct`, `bounce_extra` (ranged weapons only), `glow_cool_pct`, `bright_pct`,
`bright_early`, `light_secs_pct`, `gutter_pct`, `limn_pct` (focuses only, [MAGIC.md](MAGIC.md#skills-abilities-and-relics)), `sprint_pct`,
`zone_haste_pct`, `ability_damage_pct`, `mend_cost_pct`, `mend_channel_pct`,
`heal_power_pct`, `potion_heal_pct`, `upgrade_cost_pct`, `reroll_cost_pct`,
`craft_cost_pct`, `salvage_bonus_pct`, `material_find_pct`, `gear_find_pct`, `gem_find_pct`,
`buy_discount_pct`, `sell_bonus_pct`, `shop_slots`, `map_reveal`, `hazard_ward_pct`,
`aura_damage`, `aura_defence`, `aura_regen`, `aura_power`, `shared_xp_pct`, `skill_xp_pct`,
and the per-skill profession kinds `yield_pct`, `window_pct`, `rare_find_pct`, `respawn_pct`,
`rich_chance_pct`, `quality_pct`, `input_save_pct`, `buff_secs_pct`, `buff_power_pct` (they act
on the tree's own skill; `Bonuses::prof`).
`skills::effects::tree_bonuses` folds bought nodes into the same `Bonuses` aggregate relics
produce; `Character::bonuses()` merges both, and everything reads that.

## Old saves

Character save v5 replaced `level`, `xp`, `attributes` and `points` with `skills`. v1-v4 saves
are converted on load (`skills::migrate`): the old level becomes the level of the equipped
weapon's skill, Barkhide, Emberlore, Stride and Vaulting (so Combat level = old level), spent
Might / Vigor / Agility add a few levels to the weapon / Barkhide / Stride + Vaulting, the
other skills start at half the old level, the in-level XP carries over to the weapon skill,
every tree is spent in its default order, abilities learned before stay learned, and wall /
double jump earned by level stay unlocked. Relic slots by Total level match the old
slots-by-level for migrated characters.

Professions (after save v5) added six skills and a defaulted `prof` field: older saves load
with the new skills at level 1 and an empty professions state; relic slots and Total-level
milestones stay where they were (`total_baseline`). Brews that moved from the forge to the
still accept Anvilwork at the old level (`legacy`).

The three ranged skills (still save v5) start at level 1 on older saves in the same way: no field
was added, `total_baseline` moves the thresholds by three more. So do the three magic skills.

## Network (protocol v8)

`PlayerState.level` carries Combat level, `PlayerState.total_level` and `PlayerState.aura`
(aura bits; every ally applies auras to itself when within `aura.radius`) were appended;
`PlayerProfile` gained `total_level` and `top_skills` (inspect panel);
`GameEvent::SkillLevelUp { skill, level, combat, total }` shows a flourish and a feed line on
other screens.

## UI

- Character menu -> **Skills**: every skill with its level, XP bar and unspent points; select
  one to open its tree (nodes with icons, links lit when bought, rank badges, `or` between
  exclusive choices, row level marks on the left); press a node to learn a rank; details show
  current / next rank, cost, requirement and why it can't be bought yet. Esc goes back to the
  list. The **Kit** tab is the former "Skills" tab (ability bar, relics).
- Character tab: Combat / Total level, unspent points, best skills.
- In play: a gain only moves the bar under HP, which shows the most recently trained skill (its
  name and level are under it; after a hit, a harvest or a craft that skill stays for 2 s before
  running, jumping, kindle or Kinship take over again, `social::Strip`). A level-up gets a toast, the level-up jingle and a burst. The HUD
  badge shows Combat level.

## Adding a skill

1. Add an entry to `godot/data/skills.json` `skills` with a new `id` and an unused `num`
   (never renumber or rename: they are saved / sent), `name`, `blurb`, `sources` and a `tree`
   (10-16 nodes; `cargo test -p coop-client skills` validates ids, grid positions, parents,
   groups, abilities, point budget).
2. Feed it XP: a rate in `xp` and a call in the session glue (`self.skills_flat(...)`,
   `s.skills.trainer...` or `skills_grant_now` for menus/stations), or put it in
   `combat_level.terms` if it should count for Combat level.
3. Draw `skill_<id>` in `tools/artgen/redraw/icons_skills.py` and list it at the end of `icon_names.py`, run
   `python tools/artgen/generate.py ui` and `python tools/artgen/verify.py`.
4. If its tree needs a new effect, add an `EffectKind` (kit/data.rs), a field + `add` arm in
   `kit/relic.rs` `RelicBonuses` (and `merged`), its text and icon category in
   `skills/effects.rs`, and read it where it acts.

## Balance

`cargo test -p coop-client balance_sim -- --nocapture` prints: time to kill per zone (levels
1-50 at matched Combat level, 51-66 at the level cap) with typical trees (basic swings, with abilities + relics,
elites; Anvilbacks and Slagworms count with their hittable uptime), hits survived from full
HP, every boss solo, every forged tier against typical gear, the progression pace (Combat-level milestones and a weapon skill to 50) and the idle
caps, and what every class does to a fight (`ranged_keeps_pace_with_melee`, see
[RANGED.md](RANGED.md#balance)), with bounds in `crates/client/data/balance.json` `sim`. The typical
character wears Uncommon gear whose four pieces each roll an affix of their own; every figure is the median over the same 201 rolls
(`balance_model::ROLLS`), so that none hangs on a lucky one (`typical_figures_hang_on_no_lucky_roll`).
