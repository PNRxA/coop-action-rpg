//! Mini-bosses and rare foes for *our* player (docs/MINIBOSSES.md): the bar with the name at the foot
//! of the screen, being met (the map marks them from then on), and what beating one brings. The rules
//! are in `logic/minis.rs`; every client pays its own player when it hears of the kill (`EntityDied`),
//! as for any other foe.

use coop_protocol::EntityId;
use godot::prelude::*;

use super::{Game, Session};
use crate::logic::audio::ev;
use crate::logic::balance::balance;
use crate::logic::enemy_ai::{Archetype, EnemyBrain, champion, enemy_def};
use crate::logic::math::V2;
use crate::logic::minis::{self, Spoils};
use crate::logic::quests::QuestEvent;
use crate::nodes::audio;
use crate::nodes::theme;
use crate::nodes::world_map::{self, MiniMark};

/// How near the zone's bottom edge (px) a mini-boss's floor is hidden by a bar at the foot.
const LOW: f32 = 90.0;

/// Whether a mini-boss fights: awake, or (those with a brain of their own) struck and after someone.
fn fights(b: &EnemyBrain, threatens: bool) -> bool {
    if champion::is(b) {
        champion::engaged(b)
    } else {
        b.def.is_mini() && b.alive() && b.hp < b.max_hp && threatens
    }
}

impl Game {
    /// Whether we stand where the fight with mini-boss `eid` is.
    pub(super) fn mini_near(s: &Session, eid: EntityId) -> bool {
        let me = s.player.bind().feet();
        s.enemies.get(&eid).is_some_and(|e| {
            let e = e.bind();
            let leash = e.brain().def.ai.mini.as_ref().map_or(300.0, |m| m.leash);
            let d = me - e.brain().home;
            d.x.abs() < leash && d.y.abs() < leash
        })
    }

    /// Whether we are close to a mini-boss that sleeps: one blow from a fight.
    pub(super) fn mini_sleeps_near(s: &Session) -> bool {
        let me = s.player.bind().feet();
        s.enemies.values().any(|e| {
            let e = e.bind();
            let b = e.brain();
            let d = me - b.home;
            let asleep = champion::is(b) && b.alive() && !champion::engaged(b);
            asleep && d.x.abs() < 130.0 && d.y.abs() < 80.0
        })
    }

    /// Whether mini-boss `eid` lives so near the zone's bottom edge, where the camera stops, that a bar
    /// at the foot of the screen would lie over the fight.
    fn fights_low(s: &Session, eid: EntityId) -> bool {
        let floor = s.zone.zone().pixel_size().y;
        s.enemies
            .get(&eid)
            .is_some_and(|e| e.bind().brain().home.y > floor - LOW)
    }

    /// Where a bar at the top goes: under the tracker of an event or a trial. `None`: with larger text
    /// there is no room for both, and it hangs at the foot after all.
    pub(super) fn bar_under(s: &Session) -> Option<f32> {
        let tracker = s.coop.wev.tracker_bottom().or(s.trials.tracker_bottom());
        match tracker {
            Some(_) if crate::nodes::display::ui_scale() > 1.0 => None,
            t => Some(t.map_or(2.0, |b| b + 2.0)),
        }
    }

    /// The bar of the mini-boss that fights near us (an act boss's goes first: `enc_boss_tick`).
    pub(super) fn mini_bar(&mut self, s: &mut Session, dt: f32) {
        let me = s.player.bind().feet();
        let fight = s
            .enemies
            .iter()
            .filter(|(id, e)| {
                let e = e.bind();
                e.brain().def.is_mini()
                    && fights(e.brain(), e.threatens(me) || e.aggro())
                    && Self::mini_near(s, **id)
            })
            .map(|(id, e)| {
                let e = e.bind();
                (*id, e.brain().def, e.hp(), e.max_hp())
            })
            .next();
        if let Some((id, ..)) = fight
            && s.enc.mini_seen != Some(id)
        {
            s.enc.mini_top = Self::fights_low(s, id);
        }
        let top = s.enc.mini_top.then(|| Self::bar_under(s)).flatten();
        s.enc.hud.set_mini(
            fight.map(|(_, d, hp, max)| (d.name.as_str(), hp, max)),
            top,
            dt,
        );
        let Some((id, def, hp, max)) = fight else {
            s.enc.mini_seen = None;
            return;
        };
        if s.enc.mini_seen != Some(id) {
            s.enc.mini_seen = Some(id);
            // (Those with a brain of their own have no waking to announce them.)
            if def.archetype != Archetype::Champion {
                s.enc.hud.banner(&def.name.to_uppercase(), 2.5);
            }
            godot_print!(
                "[mini] bar e={} {} hp={hp}/{max} auth={}",
                id.0,
                def.key,
                if s.is_authority() { "me" } else { "other" }
            );
        }
        self.mini_met(s, &def.key);
    }

    /// We know this one now: it is on the map.
    fn mini_met(&mut self, _s: &mut Session, key: &str) {
        if !self.character.minis_met.contains(key) {
            self.character.minis_met.insert(key.to_owned());
            godot_print!("[mini] met {key}");
            self.save_character_soon();
        }
    }

    /// The mini-bosses this character has met: one of them named in the legend (the pointer names the
    /// others). `step`: Left / Right goes on to the next.
    pub(super) fn mini_map_marks(
        &self,
        s: &Session,
        root: &mut Gd<godot::classes::Control>,
        named: Option<usize>,
        step: bool,
    ) {
        world_map::add_mini_marks(root, &s.zone.world, &self.mini_marks(s), named, step);
    }

    /// Which of [`Self::mini_marks`] lives in `zone`.
    pub(super) fn mini_mark_in(&self, s: &Session, zone: &str) -> Option<usize> {
        self.mini_marks(s).iter().position(|m| m.zone == zone)
    }

    pub(super) fn mini_marks(&self, s: &Session) -> Vec<MiniMark> {
        let c = &self.character;
        minis::homes(&s.zone.world)
            .into_iter()
            .filter(|(d, ..)| c.minis_met.contains(&d.key))
            .map(|(d, zone, pos)| MiniMark {
                name: d.name.clone(),
                zone: zone.to_owned(),
                pos,
                beaten: c.minis_beaten.contains_key(&d.key),
            })
            .collect()
    }

    /// `eid` fell: if it is a mini-boss or a rare foe, everything that brings (true: done).
    pub(super) fn mini_kill(&mut self, s: &mut Session, eid: EntityId, pos: V2) -> bool {
        let Some(kind) = s.enemies.get(&eid).map(|e| e.bind().kind()) else {
            return false;
        };
        let def = enemy_def(kind);
        if !def.is_mini() && !def.is_rare() {
            return false;
        }
        let key = def.key.as_str();
        let level = balance().zone_level(&s.zone.zone_id);
        // (One spawned by the developer tools is no win over the real one, like a spawned boss.)
        let real = !super::dev::is_dev_enemy(eid);
        let (spoils, xp) = if def.is_rare() {
            let biome = s.zone.zone().biome.id();
            let got = minis::rare_win(self.account(), key, biome, level, &mut s.rng);
            (got, minis::rare_xp(level))
        } else if real {
            // (The win is the character's, a title the account's: `logic/ledger.rs`.)
            let rng = &mut s.rng;
            let won = self.with_account(|c, a| minis::mini_win(c, a, key, level, rng));
            let got = won.unwrap_or_else(|e| {
                // An account that can't be saved: the win counts for the character all the same.
                s.toast(e);
                let nobody = &mut crate::logic::account::Account::default();
                minis::mini_win(&mut self.character, nobody, key, level, &mut s.rng)
            });
            let xp = if got.first {
                minis::first_xp(def)
            } else {
                minis::repeat_xp(def, level)
            };
            (got, xp)
        } else {
            (Spoils::default(), minis::repeat_xp(def, level))
        };
        godot_print!(
            "[mini] {} {key} e={} first={} brings {}",
            if def.is_rare() { "caught" } else { "beat" },
            eid.0,
            spoils.first,
            spoils.what.as_deref().unwrap_or("loot")
        );
        self.grant_kill_xp(s, eid, xp, level);
        if spoils.first || def.is_rare() {
            self.on_kill_loot(s, pos, Some(key), level, true);
        } else {
            // Less loot than the first time, but a kill like any other: what one wears for kills and
            // finds works.
            Self::kill_quickens(s);
            let mut ctx = Self::kill_ctx(s, pos);
            ctx.kind = Some(key);
            let player = self.character.combat_level();
            let mut drops = minis::repeat_loot(&mut s.rng, def, level, player, &ctx);
            let worn = &s.kit.relics;
            crate::logic::loot::find_bonus(&mut s.rng, &mut drops, worn, &ctx, level);
            self.prof_kill_drops(s, &mut drops, false);
            self.spawn_drops(s, pos, drops, 0.15);
            self.kill_counted(s, Some(key));
        }
        self.sync_character(s);
        self.mini_spoils(s, &def.name, def.is_rare(), spoils.clone(), pos);
        // Quests: like an elite. (`first` only where it is one: a spawned one never is.)
        s.quests.push(QuestEvent::Kill {
            kind: key.to_owned(),
            elite: true,
            boss: false,
        });
        s.quests.push(if def.is_rare() {
            QuestEvent::RareFound {
                kind: key.to_owned(),
            }
        } else {
            QuestEvent::MiniBeaten {
                key: key.to_owned(),
                first: spoils.first,
            }
        });
        if real && def.is_mini() {
            let id = key.to_owned();
            self.challenges_deed(s, &crate::logic::challenges::Deed::Named { id });
        }
        if real {
            self.named_after_kill(s, key, true, pos);
        }
        self.stash_test_mini(spoils.first && real);
        self.save_both();
        self.stash_test_mini(false);
        true
    }

    /// Hands out what a win brings beyond its loot, and says so.
    fn mini_spoils(&mut self, s: &mut Session, name: &str, rare: bool, got: Spoils, pos: V2) {
        self.spawn_drops(s, pos + V2::new(0.0, -10.0), got.drops, 0.6);
        if let Some(it) = got.keep {
            // It comes only once: never on the floor of a zone we may leave, nor into the stash, which is
            // in another file than the win (a crash between the two, or an account of a newer game that
            // can't be written, would lose it). With no room in the bag it is owed (`econ_tick` hands it
            // over).
            let over = self.character.add_item(it).err();
            self.character.minis_owed.extend(over.clone());
            if over.is_some() {
                s.toast("Your bag is full: it comes as soon as a slot is free");
            }
        }
        if !got.first {
            if !rare {
                s.toast(format!("{name} is down again."));
            }
            return;
        }
        let what = got.what.unwrap_or_default();
        audio::play(ev::MINI_REWARD);
        let head = if rare {
            format!("Caught: {name}")
        } else {
            format!("First victory over {name}")
        };
        // (The line in the feed says over whom; a long name would run into the quest tracker.)
        let big = if rare { &head } else { "First victory!" };
        s.enc.hud.banner(big, 4.0);
        s.rpg
            .hud
            .push(&format!("{head}! {what}"), theme::COL_ACCENT);
        godot_print!("[mini] reward: {head}: {what}");
    }
}
