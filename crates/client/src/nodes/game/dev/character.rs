//! Character commands: levels, skills, cheats, coins. Levels and gear are set by
//! `logic/dev/grow.rs` and `content.rs`; the cheats act where the matching test hooks do
//! (`--invulnerable`, `--hit-mul`, `--kindle-full`).

use coop_protocol::{ClientMsg, GameEvent};

use super::{Command, Out, say};
use crate::logic::dev::menu::View;
use crate::logic::dev::registry::{opt, req};
use crate::logic::dev::{Args, Cheats, Domain, Kind, Names, Section, Spec, content, fly, grow};
use crate::logic::items::{Item, RED_TONIC};
use crate::logic::kit::kit;
use crate::logic::math::V2;
use crate::logic::skills::skills;
use crate::nodes::game::{Game, Session};
use crate::nodes::player::HURTBOX;

/// Highest level the arguments accept (the skill data has the real limit).
const LEVELS: Kind = Kind::Int(1, 999);
const SKILL: Kind = Kind::NameOr(Domain::Skill, &["all"]);
const PURSE: Kind = Kind::Int(0, 999_999_999);
/// `noclip` speed (px/s), times `speed`. Running is about 130.
const FLY_SPEED: f32 = 420.0;
/// Healing tonics `refill` makes sure of.
const TONICS: u16 = 10;

/// A cheat that is on or off.
macro_rules! cheat {
    ($field:ident, $name:literal, $about:literal, $more:literal) => {
        Command::session(
            spec($name, $about)
                .args(&[opt("on", Kind::OnOff)])
                .more($more),
            |g, s, a| {
                g.dev.cheats.$field = a.toggle("on", g.dev.cheats.$field);
                g.dev_fly_tick(s);
                cheats_line(&g.dev.cheats)
            },
        )
    };
}

const fn spec(name: &'static str, about: &'static str) -> Spec {
    Spec::new(name, Section::Character, about)
}

pub(super) const COMMANDS: &[Command] = &[
    Command::session(
        spec(
            "level",
            "Sets your Combat level (weapon, toughness and kindle skills)",
        )
        .args(&[req("n", LEVELS)])
        .more("Gear stays. Trees that no longer fit are refunded; `spend` spends the points.")
        .examples(&["level 26; spend"]),
        |g, s, a| {
            let n = level(a)?;
            let got = grow::set_combat_level(&mut g.character, n);
            g.dev_character_changed(s);
            say(format!("Combat level {got}, {}", points(g)))
        },
    ),
    Command::session(
        spec("skill", "Sets a skill's level, or every skill's")
            .args(&[req("skill", SKILL), req("n", LEVELS)])
            .examples(&["skill stride 20", "skill all 50"]),
        |g, s, a| {
            let n = level(a)?;
            let id = one(a, "skill");
            grow::set_skill(&mut g.character, id, n);
            g.dev_character_changed(s);
            say(format!(
                "{} {n} (Combat {}, Total {}), {}",
                id.unwrap_or("every skill"),
                g.character.combat_level(),
                g.character.total_level(),
                points(g)
            ))
        },
    ),
    Command::session(
        spec("prof", "Sets a profession's level, or every profession's")
            .args(&[req("profession", SKILL), req("n", LEVELS)])
            .examples(&["prof all 30", "prof angling 12"]),
        |g, s, a| {
            let n = level(a)?;
            let all = content::professions();
            let ids: Vec<&str> = match one(a, "profession") {
                None => all.into_iter().collect(),
                Some(id) if all.contains(id) => vec![id],
                Some(id) => {
                    return Err(format!(
                        "prof: `{id}` is not a profession: expected {} or all",
                        all.into_iter().collect::<Vec<_>>().join(", ")
                    ));
                }
            };
            for id in &ids {
                grow::set_skill(&mut g.character, Some(id), n);
            }
            g.dev_character_changed(s);
            say(format!("{} at {n}, {}", ids.join(", "), points(g)))
        },
    ),
    Command::session(
        spec(
            "spend",
            "Spends a skill tree's points in its usual order (all trees if left out)",
        )
        .args(&[opt("skill", SKILL)])
        .more("Points come from levels (one each), so raise the skill for more."),
        |g, s, a| {
            let n = grow::spend(&mut g.character, one(a, "skill"));
            g.dev_character_changed(s);
            say(format!("{n} rank(s) bought, {}", points(g)))
        },
    ),
    Command::session(
        spec(
            "respec",
            "Takes a skill tree's points back (all trees if left out)",
        )
        .args(&[opt("skill", SKILL)]),
        |g, s, a| {
            let n = grow::respec(&mut g.character, one(a, "skill"));
            g.dev_character_changed(s);
            say(format!("{n} point(s) back, {}", points(g)))
        },
    ),
    Command::session(
        spec(
            "learn",
            "Learns an ability, or all of them (and both movement unlocks)",
        )
        .args(&[req("ability", Kind::NameOr(Domain::Ability, &["all"]))]),
        |g, s, a| {
            let out = match one(a, "ability") {
                None => format!(
                    "{} ability(s) learned",
                    content::learn_all(&mut g.character)
                ),
                Some(id) if g.character.kit.learn(id) => format!("learned {id}"),
                Some(id) => format!("{id} was already learned"),
            };
            g.dev_character_changed(s);
            say(out)
        },
    ),
    Command::session(
        spec(
            "relic",
            "Wears a relic (others come off if they must), or takes all off",
        )
        .args(&[req("relic", Kind::NameOr(Domain::Relic, &["none"]))])
        .more("Relics that come off go to the bag. Slots grow with the total level."),
        relic,
    ),
    Command::session(
        spec("coins", "Sets your coins").args(&[req("n", PURSE)]),
        |g, s, a| {
            g.character.coins = a.int("n").unwrap_or(0) as u32;
            g.dev_character_changed(s);
            say(format!("{} coins", g.character.coins))
        },
    ),
    Command::session(
        spec("seals", "Sets your trial seals").args(&[req("n", PURSE)]),
        |g, s, a| {
            g.character.trials.seals = a.int("n").unwrap_or(0) as u32;
            g.dev_character_changed(s);
            say(format!("{} seals", g.character.trials.seals))
        },
    ),
    Command::session(
        spec("heal", "Fills your HP and clears statuses"),
        |_, s, _| {
            if !s.combat.vitals.is_alive() {
                return Err("heal: you are down: `revive`".into());
            }
            heal(s);
            say(format!("HP {}", s.player.bind().hp))
        },
    ),
    Command::session(
        spec("revive", "Back on your feet where you are, with full HP"),
        |g, s, _| {
            if s.combat.vitals.is_alive() && s.player.bind().alive() {
                return Err("revive: you are not down (`heal` fills your HP)".into());
            }
            g.dev_get_up(s);
            say(format!("up again, HP {}", s.player.bind().hp))
        },
    ),
    Command::session(
        spec(
            "refill",
            "HP, kindle and healing tonics full, nothing on cooldown",
        ),
        |g, s, _| {
            if s.combat.vitals.is_alive() {
                heal(s);
            }
            let max = s.kit.kindle.max;
            s.kit.kindle.gain(max);
            ready(s);
            let have = g.character.healing_potions() as u16;
            if have < TONICS {
                // (A full bag keeps what it has.)
                let _ = g.character.add_item(Item::new(RED_TONIC, TONICS - have));
            }
            g.save_character_soon();
            say(format!(
                "HP {}, kindle {max:.0}, {} healing tonics",
                s.player.bind().hp,
                g.character.healing_potions()
            ))
        },
    ),
    Command::session(
        spec(
            "hurt",
            "Takes this much HP from you (no defence, no shields)",
        )
        .args(&[req("n", Kind::Int(1, 1_000_000))]),
        |g, s, a| {
            if !s.combat.vitals.is_alive() || !s.player.bind().alive() {
                return Err("hurt: you are down already".into());
            }
            let n = a.int("n").unwrap_or(1) as i32;
            let dealt = s.player.bind_mut().take_dot(n);
            let hp = s.player.bind().hp;
            s.send(ClientMsg::Event(GameEvent::PlayerHurt {
                amount: dealt,
                hp,
                source: None,
            }));
            if hp <= 0 {
                g.combat_on_lethal(s, true);
            }
            say(format!("-{dealt} HP, {hp} left"))
        },
    ),
    Command::session(
        spec(
            "die",
            "Drops you to 0 HP (downed with friends near, else you respawn)",
        ),
        |g, s, _| {
            if !s.combat.vitals.is_alive() || !s.player.bind().alive() {
                return Err("die: you are down already".into());
            }
            s.player.bind_mut().kill_now();
            g.combat_on_lethal(s, false);
            say("down")
        },
    ),
    Command::game(
        spec(
            "reset",
            "Starts this character over: only name and look stay",
        )
        // (It makes its own backup each time: `dev_replace_character`.)
        .harmless()
        .args(&[req("confirm", Kind::Word(&["confirm"]))])
        .more("Map and quests start over too. The account (stash, unlocks) stays."),
        |g, _| {
            let c = grow::fresh(&g.character);
            let name = c.name.clone();
            g.dev_replace_character(&c, &Default::default())?;
            say(format!("{name} starts over"))
        },
    ),
    cheat!(
        god,
        "god",
        "Nothing hurts you",
        "Enemies, projectiles, hazards, damage over time, the trials' gloom. `hurt` and `die` still work."
    ),
    cheat!(
        infinite,
        "infinite",
        "Kindle, the quiver and consumables never run out; a focus never goes dark",
        ""
    ),
    cheat!(
        one_hit,
        "onehit",
        "Every hit of yours that lands kills",
        "Shields and guards still stop a hit; a boss can't be hit during its intro."
    ),
    cheat!(
        no_cooldown,
        "nocooldown",
        "Abilities and tonics are always ready",
        ""
    ),
    Command::session(
        spec("noclip", "Fly through walls with the move keys")
            .args(&[opt("on", Kind::OnOff)])
            .more("Nothing hurts you meanwhile and Up uses nothing; exits still take you along. Off inside a wall, you come out at the nearest free place. `speed` makes it faster."),
        |g, s, a| {
            g.dev.cheats.noclip = a.toggle("on", g.dev.cheats.noclip);
            let mut out = cheats_line(&g.dev.cheats)?;
            if let Some(p) = g.dev_fly_tick(s) {
                out.push(format!("out of the wall at ({:.0}, {:.0})", p.x, p.y));
            }
            Ok(out)
        },
    ),
    Command::session(
        spec("speed", "Multiplies your move speed (1 = normal)")
            .args(&[req("x", Kind::Num(0.1, 10.0))]),
        |g, s, a| {
            g.dev.cheats.speed = a.num("x").unwrap_or(1.0);
            g.dev_fly_tick(s);
            cheats_line(&g.dev.cheats)
        },
    ),
    Command::session(
        spec(
            "cheats",
            "Lists the cheats that are on, or turns them all off",
        )
        .args(&[opt("off", Kind::Word(&["off"]))]),
        |g, s, a| {
            if a.str("off").is_some() {
                g.dev.cheats = Cheats::default();
                g.dev_fly_tick(s);
            }
            cheats_line(&g.dev.cheats)
        },
    ),
];

pub(super) fn names(_g: &Game, n: &mut Names) {
    content::fill(n);
}

pub(super) fn view(g: &Game, v: &mut View) {
    let c = &g.character;
    v.seals = c.trials.seals;
    v.skills = skills()
        .skills
        .iter()
        .map(|s| (s.id.clone(), c.skill_level(&s.id)))
        .collect();
}

/// The argument, unless it is the word for "all of them" / "none".
fn one<'a>(a: &'a Args, name: &str) -> Option<&'a str> {
    a.str(name).filter(|w| !matches!(*w, "all" | "none"))
}

fn level(a: &Args) -> Result<u16, String> {
    let (n, max) = (a.int("n").unwrap_or(1), skills().max_level);
    if n > i64::from(max) {
        return Err(format!("`{n}` is too high: levels go from 1 to {max}"));
    }
    Ok(n as u16)
}

fn points(g: &Game) -> String {
    match g.character.skills.unspent_total() {
        0 => "no points to spend".into(),
        n => format!("{n} point(s) to spend (`spend`)"),
    }
}

fn cheats_line(c: &Cheats) -> Out {
    say(c.marker().unwrap_or_else(|| "no cheats on".into()))
}

fn relic(g: &mut Game, s: &mut Session, a: &Args) -> Out {
    let c = &mut g.character;
    let (off, mut out) = match one(a, "relic") {
        None => {
            let off: Vec<Item> = std::mem::take(&mut c.kit.relics);
            let n = off.len();
            (off, format!("{n} relic(s) off"))
        }
        Some(id) => {
            let off = content::wear_relic(c, id).map_err(|e| format!("relic {id}: {e}"))?;
            let name = kit().relic_by_id(id).map_or(id, |r| r.name.as_str());
            (off, format!("wearing {name}"))
        }
    };
    for it in off {
        let name = it.display_name();
        out.push_str(&match c.add_item(it) {
            Ok(()) => format!(", {name} to the bag"),
            Err(_) => format!(", {name} is gone (bag full)"),
        });
    }
    g.dev_character_changed(s);
    say(out)
}

fn heal(s: &mut Session) {
    s.kit.status.clear();
    let mut p = s.player.bind_mut();
    p.hp = p.max_hp;
}

/// No cooldown runs.
fn ready(s: &mut Session) {
    s.kit.cds.clear();
    s.rpg.potion_cd = 0.0;
}

impl Game {
    /// The character was changed from outside play: shows it at once (stats, look, kit, HUD),
    /// tells the others the normal way and saves it.
    pub(super) fn dev_character_changed(&mut self, s: &mut Session) {
        self.character.sync_kit();
        self.apply_character(s);
        // (As on a level-up; otherwise the next session start would pay them out of the blue.)
        self.econ_skills_milestones();
        self.save_character_soon();
    }

    fn dev_get_up(&mut self, s: &mut Session) {
        s.combat.vitals.life = crate::logic::coop::Life::Alive;
        {
            let mut p = s.player.bind_mut();
            let max = p.max_hp;
            p.revive_in_place(max);
        }
        heal(s);
        // (Up again without a teammate: for the others that is what a respawn is.)
        s.send(ClientMsg::Event(GameEvent::PlayerRespawned));
    }

    /// Cheats that act every tick.
    pub(super) fn dev_character_tick(&mut self, s: &mut Session, _dt: f32) {
        if self.dev.cheats.infinite {
            let max = s.kit.kindle.max;
            s.kit.kindle.gain(max);
            s.ranged.refill();
            s.magic.refill();
        }
        if self.dev.cheats.no_cooldown {
            ready(s);
        }
        if self.dev.cheats.noclip || s.player.bind().fly.is_some() {
            self.dev_fly_tick(s);
        }
    }

    /// Flying follows `noclip`: keeps the player inside the level, and lands them somewhere
    /// free when it ends. Returns where, if that was somewhere else.
    pub(super) fn dev_fly_tick(&mut self, s: &mut Session) -> Option<V2> {
        let size = s.level.pixel_size();
        let mut p = s.player.bind_mut();
        let feet = p.feet();
        if self.dev.cheats.noclip && p.alive() {
            p.fly = Some(FLY_SPEED * self.dev.cheats.speed);
            let half = HURTBOX.x / 2.0;
            let x = feet.x.clamp(half, (size.x - half).max(half));
            let y = feet.y.clamp(HURTBOX.y, size.y.max(HURTBOX.y));
            if (x, y) != (feet.x, feet.y) {
                p.teleport(V2::new(x, y));
            }
        } else if p.fly.take().is_some() {
            let to = fly::free_spot(&s.level.solids, size, HURTBOX, feet);
            p.teleport(to);
            return (to != feet).then_some(to);
        }
        None
    }

    /// Drinking or throwing something with `infinite` on: it stays in the bag.
    pub(in crate::nodes::game) fn dev_put_back(&mut self, slot: usize, used: Option<Item>) {
        if self.dev.cheats.infinite
            && let Some(mut it) = used
        {
            it.count = 1;
            let _ = self.character.bag.put_at(slot, it);
        }
    }
}
