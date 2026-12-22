//! Balance simulation (test only): plays out the expected income of farming the zone that fits
//! each Combat level from 1 to 50 (through the Galewell), then the Slackwater's zones (51-58) for
//! a character at the level cap (real loot rolls, prices and zone files), time to kill by zone
//! with typical skill-tree investment (ordinary enemies, elites, the boss), the skill progression
//! pace (Combat-level milestones, a weapon skill to 50) and the idle caps, and asserts all of it
//! stays within the bounds in `balance.json`'s `sim` block. Run with
//! `cargo test -p coop-client balance_sim -- --nocapture` to see the tables.

use std::path::Path;

use coop_protocol::Rarity;

use super::balance::{Balance, balance};
use super::bounties;
use super::enemy_ai::enemy_def;
use super::items::{Item, RED_TONIC};
use super::loot::{Drop, KillCtx, Rng, roll_kill_in};
use super::world::WorldDef;
use crate::nodes::sheet_sprite::enemy_kind_id as kind_id_for_key;

/// One farmable zone.
struct Farm {
    id: String,
    level: u16,
    biome: &'static str,
    kinds: Vec<String>,
}

/// Expected numbers for a character of one level.
#[derive(Debug)]
struct Row {
    level: u16,
    zone: String,
    xp_per_kill: f64,
    coins_per_kill: f64,
    kills_per_clear: f64,
}

impl Row {
    fn income_per_clear(&self) -> f64 {
        self.coins_per_kill * self.kills_per_clear
    }
}

fn farms() -> Vec<Farm> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../godot/levels");
    let w = WorldDef::load_dir(&dir).unwrap_or_else(|e| panic!("{}", e.join("\n")));
    let b = balance();
    let mut out: Vec<Farm> = w
        .zones
        .values()
        .filter_map(|z| {
            // Boss arenas are not farms (one long fight, its own loot burst).
            let kinds: Vec<String> = z
                .enemy_spawns()
                .into_iter()
                .map(|(k, _)| k)
                .filter(|k| kind_id_for_key(k).is_none_or(|id| !enemy_def(id).is_boss()))
                .collect();
            // A single guard over a treasure nook is not a farm either.
            (kinds.len() >= 2).then(|| Farm {
                id: z.id.clone(),
                level: b.zone_level(&z.id),
                biome: z.biome.id(),
                kinds,
            })
        })
        .collect();
    out.sort_by_key(|f| f.level);
    out
}

/// Expected coin value of a kill: coins + what the drops sell for.
fn coins_per_kill(b: &Balance, rng: &mut Rng, farm: &Farm, level: u16, kills: u32) -> f64 {
    let mut total = 0u64;
    for n in 0..kills {
        let kind = &farm.kinds[n as usize % farm.kinds.len()];
        // Enemies are the zone's level (`balance.json` `zone_levels`).
        let enemy_level = farm.level;
        let ctx = KillCtx {
            kind: Some(kind),
            biome: Some(farm.biome),
            zone_level: farm.level,
            elite: false,
        };
        for d in roll_kill_in(rng, enemy_level, level, &ctx) {
            total += u64::from(match d {
                Drop::Coins(c) => c,
                Drop::Item(it) => b.sell_price(&it),
            });
        }
    }
    total as f64 / f64::from(kills)
}

/// Highest character level simulated: the skill cap. Zones above it (the Slackwater, 51-58) are
/// simulated for a character at the cap in gear of the zone's item level ([`model::typical`]);
/// what forged tier IV and V sets do there is `forged_sets_at_the_cap`.
const SIM_MAX: u16 = 50;

fn simulate() -> Vec<Row> {
    let b = balance();
    let farms = farms();
    assert!(!farms.is_empty());
    let mut rng = Rng::new(0xBA1A);
    // The best zone for every character level, then every zone above the cap.
    let up_to_cap = (1..=SIM_MAX).map(|level| {
        let farm = farms.iter().rev().find(|f| f.level <= level);
        (level, farm.unwrap_or(&farms[0]))
    });
    let above = farms
        .iter()
        .filter(|f| f.level > SIM_MAX)
        .map(|f| (f.level, f));
    up_to_cap
        .chain(above)
        .map(|(level, farm)| {
            let xp_per_kill = model::kill_xp(&farm.kinds, farm.level);
            Row {
                level,
                zone: farm.id.clone(),
                xp_per_kill,
                coins_per_kill: coins_per_kill(b, &mut rng, farm, level.min(SIM_MAX), 3_000),
                kills_per_clear: farm.kinds.len() as f64,
            }
        })
        .collect()
}

fn full_upgrade_coins(b: &Balance, ilvl: u16) -> u32 {
    let mut it = Item::new(101, 1);
    it.ilvl = ilvl;
    let mut total = 0;
    while let Some(c) = b.upgrade_cost(&it) {
        total += c.coins;
        // Materials, at their shop value.
        total += c
            .items
            .iter()
            .map(|(d, n)| b.material_value(*d) * u32::from(*n))
            .sum::<u32>();
        it.upgrades += 1;
        it.ilvl += 1;
    }
    total
}

fn within(v: f64, (lo, hi): (f64, f64), what: &str, level: u16) {
    assert!(
        (lo..=hi).contains(&v),
        "level {level}: {what} = {v:.2}, expected {lo}..={hi} (tune data/balance.json)"
    );
}

#[test]
fn balance_curves_stay_sane() {
    let b = balance();
    let s = &b.sim;
    let rows = simulate();
    eprintln!("cmb zone              xp/kill coins/kill clear$  unc$  upg$  bounty$");
    for r in &rows {
        let unc = {
            let mut it = Item::new(101, 1);
            it.ilvl = r.level;
            it.rarity = Rarity::Uncommon;
            f64::from(b.buy_price(&it, r.level.min(SIM_MAX)))
        };
        let upgrade = f64::from(full_upgrade_coins(b, r.level));
        let bounty = f64::from(b.bounty_reward(r.level.min(SIM_MAX)).0);
        let tonic = f64::from(b.buy_price(&Item::new(RED_TONIC, 1), r.level.min(SIM_MAX)));
        eprintln!(
            "{:>3} {:<17} {:>7.1} {:>10.1} {:>6.0} {:>5.0} {:>5.0} {:>7.0}",
            r.level,
            r.zone,
            r.xp_per_kill,
            r.coins_per_kill,
            r.income_per_clear(),
            unc,
            upgrade,
            bounty
        );
        let clear = r.income_per_clear();
        within(
            unc / clear,
            s.uncommon_price_clears,
            "uncommon gear price in clears",
            r.level,
        );
        within(
            tonic / r.coins_per_kill,
            s.tonic_price_kills,
            "tonic price in kills",
            r.level,
        );
        within(
            upgrade / clear,
            s.full_upgrade_clears,
            "full +N upgrade in clears",
            r.level,
        );
        within(
            bounty / clear,
            s.bounty_reward_clears,
            "bounty reward in clears",
            r.level,
        );
    }
    // Every act-3 kind is farmed somewhere in the simulated range.
    for k in ["anvilback", "slagworm", "cinderpot", "sparkmite"] {
        assert!(
            farms()
                .iter()
                .any(|f| f.level < SIM_MAX && f.kinds.iter().any(|x| x == k)),
            "{k} is not in any simulated farm"
        );
    }
    // The zones above the cap are simulated too.
    assert!(
        rows.iter().filter(|r| r.level > SIM_MAX).count() >= 4,
        "the Slackwater is not simulated"
    );
}

#[test]
fn curves_are_monotonic() {
    let b = balance();
    for l in 1..30u16 {
        assert!(b.gear_value(l + 1, Rarity::Common) > b.gear_value(l, Rarity::Common));
        assert!(b.bounty_reward(l + 1).0 > b.bounty_reward(l).0);
        assert!(full_upgrade_coins(b, l + 1) > full_upgrade_coins(b, l));
    }
    // Selling never pays more than buying.
    for r in [Rarity::Common, Rarity::Rare, Rarity::Legendary] {
        let mut it = Item::new(205, 1);
        it.rarity = r;
        it.ilvl = 10;
        assert!(b.sell_price(&it) * 2 < b.buy_price(&it, 10));
    }
    // Bounty boards hand out sane goals for every day.
    for d in 0..50 {
        for o in bounties::offers("sim", d) {
            assert!(o.goal.target() <= 20);
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Skills: time to kill, progression pace, idle caps
// ---------------------------------------------------------------------------------------------

mod model {
    use coop_protocol::{EquipSlot, Rarity};

    use super::super::character::Character;
    use super::super::enemy_ai::{catalog, enemy_def};
    use super::super::items::{Item, roll_affixes};
    use super::super::kit::RELIC_ITEM_BASE;
    use super::super::kit::ability::{Caster, ability_damage, cooldown, cost};
    use super::super::kit::data::{AbilityKind, StatusKind, kit};
    use super::super::kit::relic::{Bonuses, can_wear};
    use super::super::skills::SkillSave;
    use super::super::skills::migrate::{Legacy, migrate};
    use super::super::stats::{Stat, WeaponClass};
    use crate::nodes::sheet_sprite::enemy_kind_id as kind_id_for_key;

    /// Share of swings that connect, airborne share of hits, pogo share of hits.
    const ACCURACY: f64 = 0.65;
    const AIRBORNE: f64 = 0.3;
    const POGO: f64 = 0.15;

    /// Uncommon gear of item level `ilvl` (short blade, helm, coat, boots).
    pub fn gear(c: &mut Character, ilvl: u16) {
        for (slot, def) in [
            (EquipSlot::Weapon, 101),
            (EquipSlot::Head, 201),
            (EquipSlot::Body, 301),
            (EquipSlot::Legs, 401),
        ] {
            wear(c, slot, def, Rarity::Uncommon, ilvl);
        }
    }

    pub fn wear(c: &mut Character, slot: EquipSlot, def: u16, rarity: Rarity, ilvl: u16) {
        let mut it = Item::new(def, 1);
        it.rarity = rarity;
        it.ilvl = ilvl;
        let mut k = u32::from(ilvl);
        it.affixes = roll_affixes(rarity, ilvl, |n| {
            k = k.wrapping_mul(2_654_435_761).wrapping_add(7);
            k % n
        });
        c.equipment.insert(slot, it);
    }

    /// A typical character for a zone of `level`: its core skills at that level (at most the
    /// cap), the others at half, every tree spent in its default order (the same shape the
    /// old-save migration produces), uncommon gear of the zone's level.
    pub fn typical(level: u16) -> Character {
        let mut c = Character::new("Sim");
        c.skills = migrate(&Legacy {
            level: level.min(super::SIM_MAX),
            weapon: Some(WeaponClass::ShortBlade),
            ..Default::default()
        });
        gear(&mut c, level);
        c.sync_kit();
        c
    }

    /// A character with these skills, gear of its Combat level and trees spent.
    pub fn with_skills(s: &SkillSave) -> Character {
        let mut c = Character::new("Sim");
        c.skills = s.clone();
        for d in &super::super::skills::skills().skills {
            c.skills.auto_spend(&d.id);
        }
        let l = c.combat_level();
        gear(&mut c, l);
        c.sync_kit();
        c
    }

    /// Basic-swing DPS (expected crits, accuracy, combo finishers) and swings per second.
    pub fn basic(c: &Character, r: &Bonuses) -> (f64, f64) {
        let p = c.combat();
        let crit = f64::from(p.crit_pct.min(75)) / 100.0;
        let combo = f64::from(p.weapon.combo.max(1));
        let finisher = if p.weapon.combo > 1 {
            (f64::from(p.weapon.finisher_pct) / 100.0 - 1.0) / combo
        } else {
            0.0
        };
        let hit =
            f64::from(p.hit_damage(false)) * (1.0 - crit) + f64::from(p.hit_damage(true)) * crit;
        let hit = hit * (1.0 + finisher);
        let rate = ACCURACY / f64::from(p.weapon.cooldown);
        let relic = 1.0
            + AIRBORNE * f64::from(r.airborne_damage_pct) / 100.0
            + POGO * f64::from(r.pogo_damage_pct) / 100.0;
        // On-hit DoTs (burn 15% Attack x 6 ticks, poison 10% x 5).
        let attack = f64::from(p.attack);
        let dot = f64::from(r.on_hit_burn) / 100.0 * attack * 0.15 * 6.0
            + f64::from(r.on_hit_poison) / 100.0 * attack * 0.10 * 5.0;
        ((hit * relic + dot) * rate, rate)
    }

    /// Ability DPS: kindle income from hits spent on the most kindle-efficient damage
    /// abilities the character knows or can get at its Combat level (cooldowns respected).
    pub fn abilities(c: &Character, r: &Bonuses, swings_per_sec: f64) -> f64 {
        let p = c.combat();
        let level = c.combat_level();
        let caster = Caster {
            attack: p.attack,
            max_hp: p.max_hp,
            defence: p.defence,
            dash_pct: c.stats().get(Stat::DashCooldown),
        };
        let k = &kit().kindle;
        let mut kindle = swings_per_sec
            * (f64::from(k.per_hit) + POGO * f64::from(k.per_pogo + r.pogo_kindle as f32))
            * f64::from(100 + r.kindle_on_hit_pct)
            / 100.0;
        let mut options: Vec<(f64, f64, f64)> = kit()
            .abilities
            .iter()
            .filter(|a| a.kind.is_offensive() && a.power > 0)
            .filter(|a| {
                c.kit.knows(&a.id)
                    || (a.unlock.drop > 0 && a.unlock.min_level <= level)
                    || (a.unlock.shop.is_some() && a.unlock.shop_level <= level)
            })
            .map(|a| {
                let ticks = match a.kind {
                    AbilityKind::Spin => f64::from(a.ticks),
                    AbilityKind::Cloud => f64::from(a.secs / a.interval.max(0.05)),
                    AbilityKind::Boomerang => 2.0,
                    _ => 1.0,
                };
                let mut dmg = f64::from(ability_damage(a.power, p.attack, false)) * ticks;
                if let Some(st) = &a.status
                    && let Some(sd) = kit().status_by_id(&st.0)
                    && matches!(sd.kind, StatusKind::Burn | StatusKind::Poison)
                {
                    dmg += f64::from(p.attack * st.2 / 100) * f64::from(st.1 / sd.tick.max(0.1));
                }
                // Tree power; abilities hit less reliably than they're cast.
                let dmg = dmg * f64::from(100 + r.ability_damage_pct) / 100.0 * 0.8;
                (
                    dmg,
                    f64::from(cost(a, r)),
                    f64::from(cooldown(a, &caster, r)),
                )
            })
            .collect();
        options.sort_by(|a, b| (b.0 / b.1.max(1.0)).total_cmp(&(a.0 / a.1.max(1.0))));
        let mut dps = 0.0;
        for (dmg, cost, cd) in options.into_iter().take(3) {
            let casts = (1.0 / cd).min(kindle / cost.max(1.0));
            kindle -= casts * cost;
            dps += casts * dmg;
            kindle += casts * f64::from(k.per_ability_hit);
        }
        dps
    }

    /// Total DPS of `c` wearing relic set `worn`: (basic, abilities).
    pub fn dps(c: &Character, worn: &[u16]) -> (f64, f64) {
        let mut c = c.clone();
        c.kit.relics = worn
            .iter()
            .map(|n| Item::new(RELIC_ITEM_BASE + n, 1))
            .collect();
        let b = c.bonuses();
        let (basic, rate) = basic(&c, &b);
        (basic, abilities(&c, &b, rate))
    }

    /// Greedy best damage relic set (slots from Total level, stacking and exclusions).
    pub fn best_relics(c: &Character) -> Vec<u16> {
        let slots = c.relic_slots();
        let mut worn: Vec<u16> = Vec::new();
        for _ in 0..slots {
            let mut best: Option<(f64, u16)> = None;
            for r in &kit().relics {
                if can_wear(&worn, r.num, slots, c.combat_level()).is_err() {
                    continue;
                }
                let mut set = worn.clone();
                set.push(r.num);
                let (a, b) = dps(c, &set);
                if best.is_none_or(|(v, _)| a + b > v) {
                    best = Some((a + b, r.num));
                }
            }
            match best {
                Some((_, n)) => worn.push(n),
                None => break,
            }
        }
        worn
    }

    /// Share of a fight an enemy can actually be hit: an Anvilback blocks frontal side hits
    /// (only its back, pogos and its recovery are open), a Slagworm is underground most of the
    /// time (only while it erupts and lies exposed); bosses spend some time in intros, phase
    /// shifts and out of reach.
    pub fn uptime(key: &str) -> f64 {
        let Some(def) = kind_id_for_key(key).map(enemy_def) else {
            return 1.0;
        };
        if def.is_boss() {
            // The Soughmother glides above the floor between moves (reach it with a jump and an
            // up-slash, or ride an updraft).
            // The Falselight walks the floor, but its surges lift everyone off it.
            return match key {
                "soughmother" => 0.7,
                "falselight" => 0.8,
                _ => 0.85,
            };
        }
        match key {
            "anvilback" => 0.55,
            "slagworm" => 0.45,
            // Linked wardens block both sides; skimmers hang high between rakes.
            "cairnwarden" => 0.5,
            "galeshrike" => 0.6,
            "hushpiper" => 0.85,
            // Slackwater: a rolling shell turns hits, a cuttle jets out of reach, a choir hides
            // behind its allies, an oarsman wants reading; a bell is left alone as it tolls.
            "ballastback" => 0.6,
            "inkcuttle" => 0.65,
            "brinechoir" => 0.75,
            "oarsman" | "ferrymaster" => 0.85,
            "knelljelly" => 0.75,
            "wicklure" => 0.85,
            _ => 1.0,
        }
    }

    /// Average effective HP (HP / uptime) of the kinds at `level`.
    pub fn enemy_hp(kinds: &[String], level: u16) -> f64 {
        let ls = &catalog().level_scaling;
        let total: f64 = kinds
            .iter()
            .map(|k| {
                let hp = kind_id_for_key(k).map_or(40, |id| enemy_def(id).hp);
                f64::from(ls.hp(hp, level)) / uptime(k)
            })
            .sum();
        total / kinds.len().max(1) as f64
    }

    /// Average kill XP of the kinds in a zone of level `level` (as the game grants it: the
    /// kind's XP scaled by the zone level, `Game::scaled_kill_xp`).
    pub fn kill_xp(kinds: &[String], level: u16) -> f64 {
        let b = super::super::balance::balance();
        let total: f64 = kinds
            .iter()
            .map(|k| {
                let base = kind_id_for_key(k).map_or(12, |id| enemy_def(id).xp);
                f64::from(b.kill_xp(base, level))
            })
            .sum();
        total / kinds.len().max(1) as f64
    }

    pub fn elite_hp_mul() -> f64 {
        f64::from(catalog().elite.hp_mul)
    }

    /// Average hits of an enemy's attack (contact / attack damage, the larger) a character
    /// survives from full HP.
    pub fn hits_to_die(c: &Character, kinds: &[String], level: u16) -> f64 {
        let p = c.combat();
        let ls = &catalog().level_scaling;
        let dmg: f64 = kinds
            .iter()
            .map(|k| {
                let raw = kind_id_for_key(k)
                    .map_or(6, |id| enemy_def(id).contact.max(enemy_def(id).attack));
                f64::from(p.damage_taken(ls.damage(raw, level)))
            })
            .sum::<f64>()
            / kinds.len().max(1) as f64;
        f64::from(p.max_hp) / dmg.max(1.0)
    }

    /// Every boss with the level of its arena: (key, HP at that level / uptime, level).
    pub fn bosses() -> Vec<(String, f64, u16)> {
        let b = super::super::balance::balance();
        let arenas = [
            ("colossus", "shardcrown_arena"),
            ("kilnwraith", "wraith_arena"),
            ("soughmother", "sough_arena"),
            ("falselight", "false_harbour"),
        ];
        catalog()
            .kinds
            .iter()
            .filter(|d| d.is_boss())
            .map(|d| {
                let zone = arenas
                    .iter()
                    .find(|(k, _)| *k == d.key)
                    .map_or("shardcrown_arena", |(_, z)| *z);
                let level = b.zone_level(zone);
                let hp = f64::from(catalog().level_scaling.hp(d.hp, level)) / uptime(&d.key);
                (d.key.clone(), hp, level)
            })
            .collect()
    }
}

#[test]
fn time_to_kill_by_zone_with_typical_trees() {
    let s = &balance().sim;
    let farms = farms();
    eprintln!("lvl zone              hp   ttk(basic) ttk(kit)  elite  mult hits2die relics");
    let mut checks = Vec::new();
    for farm in &farms {
        let level = farm.level;
        let c = model::typical(level);
        let (basic, _) = model::dps(&c, &[]);
        let worn = model::best_relics(&c);
        let (b, a) = model::dps(&c, &worn);
        let full = b + a;
        let hp = model::enemy_hp(&farm.kinds, level);
        let (t0, t1) = (hp / basic, hp / full);
        let elite = hp * model::elite_hp_mul() / full;
        let survive = model::hits_to_die(&c, &farm.kinds, level);
        let names: Vec<&str> = worn
            .iter()
            .filter_map(|n| crate::logic::kit::kit().relic_by_num(*n))
            .map(|r| r.id.as_str())
            .collect();
        eprintln!(
            "{level:>3} {:<17} {hp:>4.0} {t0:>10.1} {t1:>8.1} {elite:>6.1} {:>5.2} {survive:>8.1} {}",
            farm.id,
            full / basic,
            names.join(",")
        );
        checks.push((
            t1,
            s.ttk_seconds,
            "time to kill (typical trees, kit)",
            level,
        ));
        checks.push((
            t0,
            s.ttk_basic_seconds,
            "time to kill (basic swings)",
            level,
        ));
        checks.push((elite, s.elite_ttk_seconds, "time to kill an elite", level));
        checks.push((full / basic, s.kit_dps_mult, "kit DPS multiplier", level));
        checks.push((survive, s.hits_to_die, "hits survived from full HP", level));
    }
    let mut bosses = Vec::new();
    for (key, boss_hp, level) in model::bosses() {
        let c = model::typical(level);
        let worn = model::best_relics(&c);
        let (b, a) = model::dps(&c, &worn);
        let secs = boss_hp / (b + a);
        eprintln!(
            "boss {key}: {boss_hp:.0} effective HP at level {level}: {secs:.0} s solo at combat level {}",
            level.min(SIM_MAX)
        );
        bosses.push((secs, level));
    }
    assert!(bosses.len() >= 2, "both bosses simulated");
    for (v, band, what, level) in checks {
        within(v, band, what, level);
    }
    for (secs, level) in bosses {
        within(secs, s.boss_seconds, "solo boss fight", level);
    }
}

/// Every Slackwater kind on its own over the levels it is met on: time to kill and hits survived
/// within the same bounds as whole zones (which mix them).
#[test]
fn slackwater_kinds_fit_their_levels() {
    let s = &balance().sim;
    eprintln!("kind           ttk(basic) ttk(kit)  elite hits2die");
    for key in [
        "wicklure",
        "ballastback",
        "knelljelly",
        "inkcuttle",
        "oarsman",
        "brinechoir",
        "ferrymaster",
    ] {
        // (Averaged over the levels: a single character's gear rolls swing its defence a lot.)
        let mut sum = [0.0f64; 4];
        let levels = 51u16..=56;
        for level in levels.clone() {
            let c = model::typical(level);
            let (basic, _) = model::dps(&c, &[]);
            let (b, a) = model::dps(&c, &model::best_relics(&c));
            let kinds = [key.to_owned()];
            let hp = model::enemy_hp(&kinds, level);
            sum[0] += hp / basic;
            sum[1] += hp / (b + a);
            sum[2] += hp * model::elite_hp_mul() / (b + a);
            sum[3] += model::hits_to_die(&c, &kinds, level);
        }
        let [basic, kit, elite, die] = sum.map(|v| v / levels.len() as f64);
        eprintln!("{key:<14} {basic:>9.1} {kit:>8.1} {elite:>6.1} {die:>8.1}");
        if key != "ferrymaster" {
            within(kit, s.ttk_seconds, key, 56);
            within(basic, s.ttk_basic_seconds, key, 56);
        }
        within(elite, s.elite_ttk_seconds, key, 56);
        within(die, s.hits_to_die, key, 56);
    }
}

/// Plays a character fighting in the best zone for its Combat level, splitting kill XP like the
/// game, levelling and spending trees as it goes; reports when Combat level milestones and a
/// weapon skill at 50 are reached.
#[test]
fn skill_progression_pace() {
    use super::skills::xp::{KillInput, ids, split_kill};
    use super::skills::{SkillSave, skills};
    let s = &balance().sim;
    let cat = skills();
    let farms = farms();
    let weapon = "thornblade";
    let mut save = SkillSave::default();
    let mut c = model::with_skills(&save);
    let mut worn = model::best_relics(&c);
    let mut secs = 0.0f64;
    let mut kills = 0u32;
    let mut milestones: Vec<(String, f64)> = Vec::new();
    let mut last_levels = (0u16, 0u16);
    let mut first_level = None;
    while save.level(weapon) < cat.max_level && secs < 80.0 * 3600.0 {
        let l = save.combat_level();
        let farm = farms
            .iter()
            .rev()
            .find(|f| f.level <= l.max(1))
            .unwrap_or(&farms[0]);
        if (save.level(weapon), l) != last_levels {
            last_levels = (save.level(weapon), l);
            c = model::with_skills(&save);
            worn = model::best_relics(&c);
        }
        let (b, a) = model::dps(&c, &worn);
        let ttk = model::enemy_hp(&farm.kinds, farm.level) / (b + a);
        let fight = ttk + s.kill_overhead_seconds;
        secs += fight;
        kills += 1;
        let xp = model::kill_xp(&farm.kinds, farm.level).round() as u32;
        let mut k = KillInput {
            xp,
            enemy_level: farm.level,
            hurt: true,
            ..Default::default()
        };
        k.dealt.insert(weapon.into(), b as f32);
        k.dealt.insert(ids::EMBERLORE.into(), a as f32);
        let split = split_kill(cat, &k, |id| save.level(id));
        // Hit XP (capped per second) on top.
        let hits = ttk * 2.0;
        let hit_xp = (f64::from(cat.xp.weapon_hit_base)
            + f64::from(cat.xp.weapon_hit_per_level) * f64::from(farm.level))
            * hits;
        let hit_xp = hit_xp.min(f64::from(cat.xp.weapon_hit_cap_per_sec) * ttk);
        let dim = f64::from(super::skills::xp::dim_pct(
            cat,
            save.level(weapon),
            farm.level,
        ));
        let before = save.level(weapon);
        save.add_xp(weapon, (hit_xp * dim / 100.0) as u32);
        for (id, n) in split {
            save.add_xp(&id, n);
        }
        // Moving between fights: running and jumping (well under their caps).
        let run = (s.kill_overhead_seconds * 100.0 / f64::from(cat.xp.run_px_per_xp))
            .min(f64::from(cat.xp.run_cap_per_sec) * s.kill_overhead_seconds);
        save.add_xp(ids::STRIDE, run as u32);
        save.add_xp(
            ids::VAULTING,
            (fight * f64::from(cat.xp.acro_cap_per_sec) * 0.4) as u32,
        );
        if first_level.is_none() && save.level(weapon) > before {
            first_level = Some(secs);
        }
        let cl = save.combat_level();
        for m in [5u16, 10, 20, 30, 40, 50] {
            let key = format!("combat {m}");
            if cl >= m && !milestones.iter().any(|(k, _)| *k == key) {
                milestones.push((key, secs));
            }
        }
        for m in [10u16, 25, 40, 50] {
            let key = format!("weapon {m}");
            if save.level(weapon) >= m && !milestones.iter().any(|(k, _)| *k == key) {
                milestones.push((key, secs));
            }
        }
    }
    for (k, t) in &milestones {
        eprintln!("{k:<10} after {:>6.2} h", t / 3600.0);
    }
    let hours = |k: &str| {
        milestones
            .iter()
            .find(|(m, _)| m == k)
            .map(|(_, t)| t / 3600.0)
    };
    eprintln!(
        "{kills} kills; stride {} vaulting {} barkhide {} emberlore {} total {}",
        save.level(ids::STRIDE),
        save.level(ids::VAULTING),
        save.level(ids::BARKHIDE),
        save.level(ids::EMBERLORE),
        save.total_level()
    );
    let first = first_level.unwrap_or(f64::MAX);
    assert!(first < 120.0, "first weapon level after {first:.0} s");
    let w50 = hours("weapon 50").expect("weapon 50 reached");
    within(w50, s.weapon_50_hours, "hours to weapon skill 50", 50);
    let c10 = hours("combat 10").expect("combat 10 reached");
    assert!(
        c10 <= s.max_hours_to_combat_10,
        "{c10:.2} h to combat level 10"
    );
}

/// No skill can be maxed by idling: the capped trickles (running, acrobatics, Kinship time
/// near allies) take many hours of nothing else at their cap.
#[test]
fn capped_sources_cannot_max_a_skill_quickly() {
    use super::skills::skills;
    let cat = skills();
    let x = &cat.xp;
    let total = f64::from(cat.xp_for_level(cat.max_level));
    let min = balance().sim.min_idle_hours;
    for (what, rate) in [
        ("running at the cap", x.run_cap_per_sec),
        ("acrobatics at the cap", x.acro_cap_per_sec),
        ("standing near allies", x.near_ally_per_sec),
    ] {
        let hours = total / f64::from(rate) / 3600.0;
        eprintln!("{what}: {hours:.0} h to max a skill");
        assert!(hours >= min, "{what}: {hours:.1} h");
    }
    // Hitting a training dummy far below the skill: diminished to the minimum.
    let hit = (x.weapon_hit_base + x.weapon_hit_per_level) * cat.kill.dim_min_pct as f32 / 100.0;
    let hours = total / f64::from(hit.min(x.weapon_hit_cap_per_sec) * 2.0) / 3600.0;
    eprintln!("hitting level-1 enemies forever: {hours:.0} h");
    assert!(hours >= min);
}

/// Professions pacing: one gathering skill trained alone from 1 to 50 on the best node its
/// level allows (each harvest = the skill check's real length with a steady player, plus
/// walking to the next node), early levels fast, 50 in the same order as a weapon skill.
/// Also: coins per hour from selling what you gather vs fighting at the same level.
#[test]
fn profession_pacing_and_income() {
    use super::prof::data::{ids, prof};
    use super::prof::minigame::{MiniGame, Outcome, Status, simulate};
    use super::prof::nodes::{best_node, harvest, pick_catch};
    use super::skills::{SkillSave, skills};
    let b = balance();
    let s = &b.sim;
    let p = prof();
    let cat = skills();
    // A steady (not perfect) player: the bot's timing, three-quarter quality.
    const QUALITY: u32 = 75;
    let check_secs = |node: &super::prof::data::NodeDef, rng: &mut Rng| -> f64 {
        let mut total = 0.0;
        for seed in 1..=8u32 {
            let fish = pick_catch(node, node.level, 0, rng).and_then(|c| p.fish(c));
            let mut g = MiniGame::new(&p.tuning, node.game, node.tier, 0, fish, seed * 7919);
            let (st, t) = simulate(&mut g, None);
            assert!(matches!(st, Status::Done(_)), "{}: {st:?}", node.id);
            total += f64::from(t);
        }
        // A person needs a little longer than the bot.
        total / 8.0 * 1.3
    };
    let mut rng = Rng::new(0x9A7E);
    eprintln!("skill       first-lvl   lvl10   lvl25   lvl40   lvl50   harvests");
    for skill in ids::GATHERING {
        let mut save = SkillSave::default();
        let mut secs = 0.0f64;
        let mut harvests = 0u32;
        let mut marks: Vec<(u16, f64)> = Vec::new();
        let mut first = None;
        while save.level(skill) < cat.max_level && secs < 80.0 * 3600.0 {
            let lvl = save.level(skill);
            let node = best_node(p, skill, lvl).expect("a node for every level");
            let cycle = check_secs(node, &mut rng) + s.gather_travel_seconds;
            // A batch of harvests at this level before re-evaluating (keeps the sim quick).
            for _ in 0..10 {
                let catch = pick_catch(node, lvl, 0, &mut rng);
                let h = harvest(
                    p,
                    cat,
                    node,
                    Outcome {
                        quality: QUALITY,
                        perfects: 1,
                        misses: 0,
                    },
                    save.level(skill),
                    rng.chance(p.rich_pct),
                    catch,
                    &Default::default(),
                    0,
                    &mut rng,
                );
                secs += cycle;
                harvests += 1;
                let before = save.level(skill);
                save.add_xp(skill, h.xp);
                if first.is_none() && save.level(skill) > before {
                    first = Some(secs);
                }
                for m in [10u16, 25, 40, 50] {
                    if save.level(skill) >= m && !marks.iter().any(|(k, _)| *k == m) {
                        marks.push((m, secs));
                    }
                }
                if save.level(skill) != lvl {
                    break;
                }
            }
        }
        let h = |m: u16| {
            marks
                .iter()
                .find(|(k, _)| *k == m)
                .map_or(f64::NAN, |x| x.1 / 3600.0)
        };
        let first = first.unwrap_or(f64::MAX);
        eprintln!(
            "{skill:<11} {first:>7.0} s {:>6.2}h {:>6.2}h {:>6.2}h {:>6.2}h {harvests:>9}",
            h(10),
            h(25),
            h(40),
            h(50)
        );
        assert!(first < 150.0, "{skill}: first level after {first:.0} s");
        within(
            h(50),
            s.gather_50_hours,
            &format!("hours to {skill} 50"),
            50,
        );
        assert!(h(10) < 1.2, "{skill}: {:.2} h to level 10", h(10));
    }

    // Coins per hour: selling raw gathered goods vs fighting at the same level.
    let farms = farms();
    eprintln!("lvl  fight c/h  gather c/h (delving foraging angling scrounging)  ratio");
    for level in [3u16, 12, 22, 32, 42, 48, 50] {
        let farm = farms
            .iter()
            .rev()
            .find(|f| f.level <= level)
            .unwrap_or(&farms[0]);
        let c = model::typical(level);
        let worn = model::best_relics(&c);
        let (bd, ad) = model::dps(&c, &worn);
        let ttk = model::enemy_hp(&farm.kinds, farm.level) / (bd + ad);
        let per_kill = coins_per_kill(b, &mut rng, farm, level, 2_000);
        let fight = per_kill * 3600.0 / (ttk + s.kill_overhead_seconds);
        let mut per_skill = Vec::new();
        for skill in ids::GATHERING {
            let node = best_node(p, skill, level).expect("node");
            let cycle = check_secs(node, &mut rng) + s.gather_travel_seconds;
            let mut coins = 0u64;
            let n = 400;
            for _ in 0..n {
                let catch = pick_catch(node, level, 0, &mut rng);
                let h = harvest(
                    p,
                    cat,
                    node,
                    Outcome {
                        quality: QUALITY,
                        perfects: 1,
                        misses: 0,
                    },
                    level,
                    rng.chance(p.rich_pct),
                    catch,
                    &Default::default(),
                    0,
                    &mut rng,
                );
                for (d, k) in h.items {
                    coins += u64::from(b.sell_price(&Item::new(d, k)));
                }
            }
            per_skill.push(coins as f64 / f64::from(n) * 3600.0 / cycle);
        }
        let gather = per_skill.iter().sum::<f64>() / per_skill.len() as f64;
        eprintln!(
            "{level:>3} {fight:>10.0} {gather:>11.0} ({:>6.0} {:>6.0} {:>6.0} {:>6.0})  {:.2}",
            per_skill[0],
            per_skill[1],
            per_skill[2],
            per_skill[3],
            gather / fight
        );
        within(
            gather / fight,
            s.gather_gold_ratio,
            "gathering vs fighting coins/h",
            level,
        );
    }
}

/// Consumables (the best meal and weapon coating a character can make, fine, with a full
/// tree) must not trivialise combat: ordinary enemies still take a moment, bosses minutes.
#[test]
fn consumables_dont_trivialise_fights() {
    use super::prof::data::{ConsumableKind, prof};
    let s = &balance().sim;
    let p = prof();
    let best_attack = p
        .consumables
        .iter()
        .filter(|c| matches!(c.kind, ConsumableKind::Meal | ConsumableKind::Feast))
        .map(|c| c.effects.scaled(50).attack_pct)
        .max()
        .unwrap_or(0);
    let coating = p
        .consumables
        .iter()
        .filter(|c| c.kind == ConsumableKind::Coating)
        .map(|c| c.chance)
        .max()
        .unwrap_or(0);
    let buffed = |c: &super::character::Character, worn: &[u16]| -> (f64, f64) {
        let (b, a) = model::dps(c, worn);
        let attack = f64::from(c.combat().attack);
        let (_, rate) = model::basic(c, &c.bonuses());
        // Burn from the coating: 15% Attack x 6 ticks per proc (x1.5 fine + tree).
        let dot = f64::from(coating) / 100.0 * rate * attack * 0.15 * 6.0 * 1.5;
        let base = b + a;
        let with = b * f64::from(100 + best_attack) / 100.0 + a + dot;
        (base, with)
    };
    eprintln!("best meal attack +{best_attack}%, coating {coating}%");
    eprintln!("lvl zone              ttk  buffed  mult");
    for farm in farms() {
        let c = model::typical(farm.level);
        let worn = model::best_relics(&c);
        let (base, with) = buffed(&c, &worn);
        let hp = model::enemy_hp(&farm.kinds, farm.level);
        let (t0, t1) = (hp / base, hp / with);
        eprintln!(
            "{:>3} {:<17} {t0:>4.1} {t1:>7.1} {:>5.2}",
            farm.level,
            farm.id,
            with / base
        );
        assert!(
            with / base <= s.buff_dps_mult_max,
            "{}: consumables multiply DPS by {:.2}",
            farm.id,
            with / base
        );
        assert!(
            t1 >= s.buffed_ttk_min_seconds,
            "{}: {t1:.1} s per kill with consumables",
            farm.id
        );
    }
    for (key, boss_hp, level) in model::bosses() {
        let c = model::typical(level);
        let worn = model::best_relics(&c);
        let (_, with) = buffed(&c, &worn);
        let secs = boss_hp / with;
        eprintln!("boss {key} with consumables: {secs:.0} s");
        within(secs, s.boss_seconds, "buffed solo boss fight", level);
    }
}

/// What a full forged set (Rare, item level 50) does to a fight at the level cap, against the
/// zone's typical uncommon gear: tier V is one modest step over tier IV, for every weapon
/// class. (Forged sets are far above the typical gear the `sim` bounds are tuned for: item
/// level multiplies their larger base stats. The printed table shows how far.)
#[test]
fn forged_sets_at_the_cap() {
    use coop_protocol::EquipSlot;
    let set = |level: u16, weapon: u16, armour: u16| {
        let mut c = model::typical(level);
        for (slot, def) in [
            (EquipSlot::Weapon, weapon),
            (EquipSlot::Head, armour),
            (EquipSlot::Body, armour + 1),
            (EquipSlot::Legs, armour + 2),
        ] {
            model::wear(&mut c, slot, def, Rarity::Rare, SIM_MAX);
        }
        c
    };
    let total = |c: &super::character::Character| {
        let (b, a) = model::dps(c, &model::best_relics(c));
        b + a
    };
    eprintln!("lvl zone              set          ttk hits2die");
    for farm in farms().iter().filter(|f| f.level >= SIM_MAX - 2) {
        let hp = model::enemy_hp(&farm.kinds, farm.level);
        for (name, c) in [
            ("typical", model::typical(farm.level)),
            ("galeborn", set(farm.level, 1421, 1521)),
            ("tidewrought", set(farm.level, 1431, 1531)),
        ] {
            eprintln!(
                "{:>3} {:<17} {name:<11} {:>4.1} {:>8.1}",
                farm.level,
                farm.id,
                hp / total(&c),
                model::hits_to_die(&c, &farm.kinds, farm.level)
            );
        }
    }
    let (_, boss_hp, level) = model::bosses()
        .into_iter()
        .find(|(k, ..)| k == "falselight")
        .expect("the Falselight is simulated");
    for (name, w, a) in [("galeborn", 1421, 1521), ("tidewrought", 1431, 1531)] {
        let secs = boss_hp / total(&set(level, w, a));
        eprintln!("falselight in {name}: {secs:.0} s");
    }
    for i in 0..8u16 {
        let (four, five) = (set(SIM_MAX, 1421 + i, 1521), set(SIM_MAX, 1431 + i, 1531));
        let dps = total(&five) / total(&four);
        let (p4, p5) = (four.combat(), five.combat());
        let hp = f64::from(p5.max_hp) / f64::from(p4.max_hp);
        eprintln!(
            "{:<24} dps x{dps:.2}, max hp x{hp:.2}",
            Item::new(1431 + i, 1).display_name()
        );
        assert!(
            (1.05..=1.35).contains(&dps),
            "weapon {}: x{dps:.2}",
            1431 + i
        );
        assert!((1.02..=1.25).contains(&hp), "max hp x{hp:.2}");
    }
}
