//! Named gear in play (a child module of `game`; what the pieces are and do: `logic/named/`,
//! docs/NAMED_GEAR.md): tells the rules what our character does, carries out what they answer, shows
//! friends' pieces at work, and hands out what a source brings.
//!
//! Nothing new goes over the wire: what a friend wears is in their profile (`GearInfo::def`), what a
//! piece does shows by `AbilityCast` with a number of `fight::sign`, hits, heals and shells take the
//! roads they always took.

use coop_protocol::{ClientMsg, EntityId, GameEvent, PlayerId, Rarity};
use godot::prelude::*;

use super::{Game, Session};
use crate::logic::audio::ev;
use crate::logic::balance::balance;
use crate::logic::coop::HitStatus;
use crate::logic::dusk;
use crate::logic::enemy_ai::Elite;
use crate::logic::kit::ability::{Area, Decoy, HitInfo, Shot, StatusApply};
use crate::logic::kit::data::StatusKind;
use crate::logic::kit::kit;
use crate::logic::math::{Rect, V2};
use crate::logic::movement::AttackDir;
use crate::logic::named::fight::{self, Blow, Body, Caught, Fighter, sign};
use crate::logic::named::source::{self, Source};
use crate::logic::named::{self, Power, SetId, Worn};
use crate::nodes::audio;
use crate::nodes::kit_fx::Loose;
use crate::nodes::player::TickOut;
use crate::nodes::theme;
use crate::nodes::{display, fx};

/// How long the beam stands where a piece turned up.
const BEAM_SECS: f32 = 2.6;
/// A light's way to whoever it is for.
const MOTE_SECS: f32 = 0.55;
/// How far a foe may fall for its light to be ours.
const NEAR_FALL: f32 = 176.0;
/// Friends' ghost axes and homing arrows in the air at once.
const FRIENDS_SHOTS: usize = 24;

/// A second blow on its way.
struct Later {
    t: f32,
    eid: EntityId,
    damage: i32,
    knock: V2,
}

/// Something that stays on the screen for a while.
struct Stays {
    key: &'static str,
    at: V2,
    to: Option<V2>,
    left: bool,
    age: f32,
    secs: f32,
    /// A friend's.
    theirs: bool,
}

pub(super) struct NamedSession {
    pub worn: Worn,
    pub fight: Fighter,
    later: Vec<Later>,
    /// The blow being worked out will echo.
    echo: Option<EntityId>,
    /// Foes our set lit, and when (session time).
    lit: std::collections::HashMap<EntityId, f32>,
    /// Foes whose fall the Long Shadow has carried on, and when.
    reached: std::collections::HashMap<EntityId, f32>,
    stays: Vec<Stays>,
    /// Standing at a hearth now.
    hearth: bool,
    was_braced: bool,
    /// The numbers of the shots that came out of the Deep Pockets, the last few.
    given: Vec<u32>,
}

impl NamedSession {
    pub(super) fn new() -> Self {
        Self {
            worn: Worn::default(),
            fight: Fighter::new(),
            later: Vec::new(),
            echo: None,
            lit: Default::default(),
            reached: Default::default(),
            stays: Vec::new(),
            hearth: false,
            was_braced: false,
            given: Vec::new(),
        }
    }

    pub(super) fn zone_reset(&mut self) {
        self.fight.new_zone();
        self.later.clear();
        self.echo = None;
        self.lit.clear();
        self.reached.clear();
        self.stays.clear();
    }

    /// What our shot number `seq` does to a foe, if it came out of a pocket (1.0: a blow).
    pub(super) fn given_back(&self, seq: u32) -> Option<f32> {
        let out = self.given.contains(&seq);
        out.then_some(fight::POCKET_PCT as f32 / 100.0)
    }

    fn stay(&mut self, key: &'static str, at: V2, left: bool, secs: f32) {
        if self.stays.len() < 64 {
            self.stays.push(Stays {
                key,
                at,
                to: None,
                left,
                age: 0.0,
                secs,
                theirs: fx::is_theirs(),
            });
        }
    }
}

fn stagger(secs: f32) -> Option<StatusApply> {
    kit()
        .status_by_kind(StatusKind::Stagger)
        .map(|d| StatusApply {
            num: d.num,
            secs,
            power: 0,
        })
}

impl Game {
    /// What friend `id` wears of the named pieces, as far as they told.
    pub(super) fn named_of_friend(s: &Session, id: PlayerId) -> Worn {
        s.social
            .profile(id)
            .map_or_else(Worn::default, |p| Worn::of(p.gear.iter().map(|g| g.def)))
    }

    /// Friends in this zone on their feet within `r` px, and where.
    fn named_friends(s: &Session, r: f32) -> Vec<(PlayerId, V2)> {
        let me = s.player.bind().feet();
        s.remotes
            .iter()
            .filter_map(|(id, p)| {
                let p = p.bind();
                let up = p.last_state().is_some_and(|st| st.hp > 0) && !p.is_downed();
                let at = p.feet();
                (up && (at - me).length() <= r).then_some((*id, at))
            })
            .collect()
    }

    /// Test hook `--wear=<id>,<id>...[:item level]`: named (or any) gear worn from the start.
    /// (After `--pilot-level`, which dresses its character first.)
    pub(super) fn named_dress(&mut self, s: &mut Session) {
        let Some((ids, level)) = self.opts.wear.clone() else {
            return;
        };
        for id in ids {
            let mut it =
                crate::logic::dev::content::make(id, None, level.unwrap_or(50), &mut s.rng);
            if self.pilot.as_ref().is_some_and(|p| p.opts.best) {
                it.upgrades = crate::logic::pilot::preset::BEST as u8;
                it.ilvl += crate::logic::pilot::preset::BEST;
            }
            let Some(slot) = it.def().and_then(|d| d.equip_slot()) else {
                godot_warn!("--wear={id}: no such gear");
                continue;
            };
            godot_print!("[named] test hook: wearing {}", it.display_name());
            self.character.equipment.insert(slot, it);
        }
        self.apply_character(s);
        self.kit_refresh(s);
    }

    /// Called with everything else that follows from what is worn (`kit_refresh`).
    pub(super) fn named_refresh(&self, s: &mut Session) {
        // (A duel is no matter for it.)
        s.named.worn = if s.coop.duel.on() {
            Default::default()
        } else {
            self.character.named_worn()
        };
        let w = s.named.worn;
        let base = crate::logic::movement::MoveParams::default().pogo_velocity;
        let mut p = s.player.bind_mut();
        let params = &mut p.controller_mut().params;
        params.pogo_velocity = if w.has(Power::Stilts) {
            base * fight::STILT_BOUNCE
        } else {
            base
        };
        params.glide_secs = if w.has(Power::PaperWings) {
            fight::GLIDE_SECS
        } else {
            0.0
        };
    }

    // -----------------------------------------------------------------------------------------
    // What our character does
    // -----------------------------------------------------------------------------------------

    /// Right after the player's tick, before its swing lands on anybody.
    pub(super) fn named_after_player(&mut self, s: &mut Session, out: &TickOut, dt: f32) {
        let w = s.named.worn;
        if w.none() {
            return;
        }
        let (body, facing, box_, dashing, down) = {
            let p = s.player.bind();
            let c = p.controller();
            let body = Body {
                feet: p.feet(),
                on_floor: p.on_floor(),
                held: p.swimming() || out.wall_sliding || !p.alive(),
                speed: p.velocity().x.abs(),
                busy: c.busy() || !p.alive(),
                fighting: s.time - s.combat.last_fight_t < 4.0,
            };
            let down = matches!(p.attack_hitbox(), Some((_, AttackDir::Down, _)));
            (
                body,
                f32::from(p.facing()),
                p.hurtbox(),
                c.is_dashing(),
                down,
            )
        };
        // The down-slash of the Cellar Door that meets the floor.
        if body.on_floor && down {
            self.named_door(s, body.feet, false);
        }
        let t = s.named.fight.tick(&w, body, dt);
        if t.ready {
            audio::play(ev::UI_MOVE);
            s.combat
                .fx
                .bind_mut()
                .play("named_glint", "", body.feet - V2::new(0.0, 18.0), facing);
        }
        if t.thump {
            godot_print!("[named] Heavy Welcome");
            let at = body.feet - V2::new(0.0, 4.0);
            self.named_burst(
                s,
                sign::THUMP,
                at,
                48.0,
                fight::WELCOME_PCT,
                1.6,
                stagger(0.7),
            );
            s.combat.camera.bind_mut().add_trauma(0.2);
            audio::play(ev::LAND);
        }
        if let Some(power) = t.burst {
            godot_print!("[named] Featherweight burst {power}%");
            let at = body.feet - V2::new(0.0, 12.0);
            self.named_burst(s, sign::FEATHERS, at, 64.0, power, 1.2, None);
        }
        if t.bell {
            self.named_bell(s, body.feet);
        }
        if out.events.dashed {
            s.named.fight.dashed(&w, body.feet, facing);
            if w.has(Power::Shade) {
                Self::named_say(s, sign::SHADE, body.feet, [facing, 0.0]);
            }
        }
        if dashing && (w.has(Power::Duster) || w.has(Power::Goodbyes)) {
            self.named_dash_through(s, box_);
        }
        if out.events.attack.is_some() && out.events.heavy {
            self.named_turn_out(s);
        }
        if let Some(dir) = out.events.attack
            && s.named.fight.swung(&w)
            && let Some((at, faces, _)) = s.named.fight.shade
        {
            // (It cuts the way it faces; up and down as we do.)
            let off = match dir {
                AttackDir::Side => V2::new(faces * 20.0, -16.0),
                AttackDir::Up => V2::new(0.0, -42.0),
                AttackDir::Down => V2::new(0.0, -4.0),
            };
            let mut hit = HitInfo::new(sign::SHADE_CUT, self.named_power(fight::SHADE_PCT));
            hit.knock = 0.6;
            let mut a = Area::new(at + off, 26.0, 1, 0.1, hit);
            a.half = Some(V2::new(30.0, 18.0));
            godot_print!("[named] the shade slashes");
            Self::named_area(s, a, faces);
        }
    }

    /// We struck a shot out of the air: whether the Deep Pockets keep it.
    pub(super) fn named_pockets(&mut self, s: &mut Session, c: Caught) -> bool {
        // (A wave along the floor fits into no pocket.)
        let fits = crate::logic::enemy_ai::projectile_def(c.kind).is_some_and(|d| !d.ground);
        let w = s.named.worn;
        let kept = fits && s.named.fight.pocket(&w, c);
        if kept {
            godot_print!("[named] pocketed ({})", s.named.fight.pocketed());
            audio::play(ev::ITEM);
        }
        kept
    }

    /// Everything in the Deep Pockets flies at the nearest foes, each at another as far as there are some.
    fn named_turn_out(&mut self, s: &mut Session) {
        let w = s.named.worn;
        let caught = s.named.fight.turn_out(&w);
        if caught.is_empty() {
            return;
        }
        let from = s.player.bind().chest();
        let mut foes: Vec<V2> = s
            .enemies
            .values()
            .filter(|e| e.bind().alive() && e.bind().brain().touchable())
            .map(|e| e.bind().center())
            .filter(|p| (*p - from).length() <= fight::POCKET_REACH)
            .collect();
        foes.sort_by(|a, b| (*a - from).length().total_cmp(&(*b - from).length()));
        godot_print!("[named] Deep Pockets: {} back", caught.len());
        Self::named_say(s, sign::POCKETS, from, [1.0, 0.0]);
        for (i, c) in caught.into_iter().enumerate() {
            // (One above the other, or they would be one shot to look at.)
            let at = from - V2::new(0.0, 6.0 * i as f32);
            let to = (!foes.is_empty()).then(|| foes[i % foes.len()]);
            if let Some(seq) = Self::enc_throw(s, c.kind, at, to) {
                s.named.given.push(seq);
                if c.timed {
                    self.deeds_deflected(s, seq, EntityId(c.owner));
                }
            }
        }
        let old = s.named.given.len().saturating_sub(4 * fight::POCKETS);
        s.named.given.drain(..old);
        audio::play(ev::CLANK);
    }

    /// Owed and Paid: what is owed comes off, bit by bit.
    fn named_collects(&mut self, s: &mut Session, dt: f32) {
        // (A duel is no matter for it: it waits.)
        if s.coop.duel.on() {
            return;
        }
        let hp = if s.combat.vitals.is_alive() {
            s.player.bind().hp
        } else {
            0
        };
        let due = s.named.fight.collect(hp, dt);
        let safe = self.opts.invulnerable || self.dev.cheats.untouchable() || self.rpg.peaceful;
        if due <= 0 || safe {
            return;
        }
        let dealt = s.player.bind_mut().take_dot(due);
        let (feet, hp) = {
            let p = s.player.bind();
            (p.feet(), p.hp)
        };
        godot_print!("[named] owed: {dealt} came off, hp={hp}");
        let fb = s.combat.tuning.feedback.clone();
        s.combat.fx.bind_mut().damage_number(
            feet - V2::new(0.0, 34.0),
            dealt,
            false,
            true,
            fb.damage_number_life,
            fb.damage_number_rise,
        );
    }

    /// A power in percent of a weapon blow, as percent of Attack (what areas and shots count in).
    fn named_power(&self, pct: i32) -> i32 {
        self.character.combat().weapon.damage_pct * pct / 100
    }

    /// Tells the others that a piece of ours does something.
    fn named_say(s: &mut Session, num: u8, pos: V2, dir: [f32; 2]) {
        s.send(ClientMsg::Event(GameEvent::AbilityCast {
            ability: num,
            pos: pos.arr(),
            dir,
            windup: 0.0,
        }));
    }

    /// An area of ours goes into the world, on every screen.
    fn named_area(s: &mut Session, a: Area, facing: f32) {
        Self::named_say(s, a.hit.source, a.center, [facing, 0.0]);
        s.kit.add_area(a, facing);
    }

    #[allow(clippy::too_many_arguments)]
    fn named_burst(
        &mut self,
        s: &mut Session,
        num: u8,
        at: V2,
        radius: f32,
        pct: i32,
        knock: f32,
        status: Option<StatusApply>,
    ) {
        let mut hit = HitInfo::new(num, self.named_power(pct));
        hit.knock = knock;
        hit.status = status;
        let mut a = Area::new(at, radius, 1, 0.1, hit);
        if matches!(num, sign::DOOR | sign::THUMP) {
            // (A ring along the floor, as it is drawn: wide and low.)
            a.half = Some(V2::new(radius, 22.0));
        }
        Self::named_area(s, a, 1.0);
    }

    /// The Cellar Door falls shut, if we fell far enough.
    fn named_door(&mut self, s: &mut Session, feet: V2, bounce: bool) {
        let w = s.named.worn;
        if let Some(pct) = s.named.fight.door(&w, feet, bounce) {
            godot_print!("[named] Cellar Door {pct}%");
            let at = feet - V2::new(0.0, 4.0);
            self.named_burst(s, sign::DOOR, at, 48.0, pct, 1.5, None);
            s.combat.camera.bind_mut().add_trauma(0.25);
            audio::play(ev::LAND);
        }
    }

    /// The Night Door's shell: round us and whoever stands near.
    fn named_bell(&mut self, s: &mut Session, feet: V2) {
        let Some(d) = kit().status_by_kind(StatusKind::Shielded) else {
            return;
        };
        godot_print!("[named] Night Door shell");
        s.kit.status.apply(d, 20.0, fight::BELL_SHELL, false);
        audio::play("ability_shell");
        s.send(ClientMsg::Event(GameEvent::SupportPulse {
            ability: sign::SHELL,
            pos: feet.arr(),
            radius: fight::PARTY,
            heal_pct: 0,
            heal_bonus_pct: 0,
            status: d.num,
            secs: 20.0,
            power: fight::BELL_SHELL,
        }));
    }

    /// Heals friends near `pos` (`pct` of their health) and shows it.
    fn named_mend_friends(s: &mut Session, num: u8, pos: V2, radius: f32, pct: i32) {
        s.send(ClientMsg::Event(GameEvent::SupportPulse {
            ability: num,
            pos: pos.arr(),
            radius,
            heal_pct: pct,
            heal_bonus_pct: 0,
            status: 255,
            secs: 0.0,
            power: 0,
        }));
    }

    /// Foes we dash through.
    fn named_dash_through(&mut self, s: &mut Session, me: Rect) {
        let w = s.named.worn;
        let met: Vec<(EntityId, V2)> = s
            .enemies
            .iter()
            .filter(|(_, e)| {
                let e = e.bind();
                e.alive() && e.brain().touchable() && e.hurtbox().intersects(&me)
            })
            .map(|(id, e)| (*id, e.bind().center()))
            .collect();
        for (id, at) in met {
            if !s.named.fight.through(&w, id.0) {
                continue;
            }
            let facing = f32::from(s.player.bind().facing());
            s.combat.fx.bind_mut().play("named_glint", "", at, facing);
            if w.has(Power::Goodbyes) {
                godot_print!("[named] dash again (through e={})", id.0);
                s.player.bind_mut().controller_mut().refresh_dash();
            }
            if w.has(Power::Duster) {
                let (d, _, crit) = self.roll_hit(s);
                let d = d * fight::DUSTER_PCT / 100;
                self.named_strike(s, id, d, crit, V2::new(facing * 60.0, -20.0), None, "dash");
            }
        }
    }

    // -----------------------------------------------------------------------------------------
    // Blows
    // -----------------------------------------------------------------------------------------

    /// A blow of ours is about to land on `eid`: what the pieces make of it. `swing`: by hand, that way.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn named_blow(
        &mut self,
        s: &mut Session,
        eid: EntityId,
        damage: i32,
        crit: bool,
        heavy: bool,
        swing: Option<AttackDir>,
        airborne: bool,
        worth: f32,
    ) -> (i32, bool) {
        let w = s.named.worn;
        if w.none() {
            return (damage, crit);
        }
        let Some((hb, left, max, big, mask, center)) = s.enemies.get(&eid).map(|e| {
            let e = e.bind();
            let d = e.brain().def;
            (
                e.hurtbox(),
                e.hp(),
                e.max_hp(),
                // (Nor does one fall at once that shrugs off a part of every blow now.)
                d.is_boss() || d.is_mini() || d.is_part() || e.brain().worth(100, V2::ZERO) < 100,
                e.status_mask(),
                e.center(),
            )
        }) else {
            return (damage, crit);
        };
        let feet = s.player.bind().feet();
        let k = s.player.bind().controller().params.attack_reach;
        let reach = swing.map(|d| {
            let near = match d {
                AttackDir::Side if hb.center().x >= feet.x => hb.pos.x - feet.x,
                AttackDir::Side => feet.x - (hb.pos.x + hb.size.x),
                AttackDir::Up => feet.y - 28.0 - (hb.pos.y + hb.size.y),
                AttackDir::Down => hb.pos.y - feet.y,
            };
            fight::along(near.max(0.0), 30.0 * k)
        });
        let ailing = Self::named_ails(mask);
        let o = s.named.fight.blow(
            &w,
            Blow {
                foe: eid.0,
                heavy,
                reach,
                airborne,
                left_pct: (i64::from(left) * 100 / i64::from(max.max(1))) as i32,
                big,
                ailing,
                crit,
                worth,
            },
        );
        // (A charged shot or a focus's special has no swing: they fly when it lands.)
        if heavy {
            self.named_turn_out(s);
        }
        let mut damage = (damage * o.pct / 100).max(1);
        if o.sure_crit {
            damage = damage * self.character.combat().crit_mult_pct / 100;
            godot_print!("[named] sure crit e={}", eid.0);
        }
        if o.fells {
            damage = damage.max(left);
            godot_print!("[named] the last straw e={}", eid.0);
        }
        if o.kindle > 0 {
            s.kit.kindle.gain(o.kindle as f32);
        }
        let facing = f32::from(s.player.bind().facing());
        if o.tip || o.sure_crit || o.fells || o.slips > 0 {
            s.combat
                .fx
                .bind_mut()
                .play("named_glint", "", center, facing);
        }
        if o.slips > 0 {
            godot_print!("[named] small print e={} slips={}", eid.0, o.slips);
        }
        if o.regards {
            self.named_regards(s, feet);
        }
        if o.echo {
            s.named.echo = Some(eid);
        }
        if swing == Some(AttackDir::Down) {
            self.named_door(s, feet, true);
        }
        (damage, crit || o.sure_crit)
    }

    /// The blow that [`Self::named_blow`] looked at does `damage` in the end: its echo is worth a share of
    /// that.
    pub(super) fn named_echo(s: &mut Session, eid: EntityId, damage: i32) {
        if s.named.echo.take() != Some(eid) {
            return;
        }
        let facing = f32::from(s.player.bind().facing());
        s.named.later.push(Later {
            t: fight::ECHO_AFTER,
            eid,
            damage: (damage * fight::ECHO_PCT / 100).max(1),
            knock: V2::new(facing * 40.0, -20.0),
        });
    }

    /// Whether a status mask has a burn, chill or poison in it, or a light.
    fn named_ails(mask: u16) -> bool {
        [
            StatusKind::Burn,
            StatusKind::Chill,
            StatusKind::Poison,
            StatusKind::Limned,
        ]
        .into_iter()
        .filter_map(|k| kit().status_by_kind(k))
        .any(|d| mask & (1 << d.num) != 0)
    }

    fn named_regards(&mut self, s: &mut Session, feet: V2) {
        godot_print!("[named] Kind Regards");
        audio::play_at("ability_chime", feet);
        s.combat
            .fx
            .bind_mut()
            .play("named_mend", "", feet - V2::new(0.0, 14.0), 1.0);
        Self::named_say(s, sign::REGARDS, feet - V2::new(0.0, 14.0), [1.0, 0.0]);
        Self::named_mend_friends(s, sign::REGARDS, feet, fight::PARTY, fight::REGARDS_FRIENDS);
        let max = s.player.bind().max_hp;
        self.kit_heal_self(s, (max * fight::REGARDS_SELF / 100).max(1), None);
    }

    /// The status a blow by hand carries: the Juggler's hold, the light of Call and Answer.
    pub(super) fn named_status(
        &mut self,
        s: &mut Session,
        eid: EntityId,
        swing: AttackDir,
        heavy: bool,
        status: Option<HitStatus>,
    ) -> Option<HitStatus> {
        let w = s.named.worn;
        if swing == AttackDir::Up {
            let big = s.enemies.get(&eid).is_none_or(|e| {
                let e = e.bind();
                let d = e.brain().def;
                d.is_boss() || d.is_mini() || d.is_part()
            });
            if s.named.fight.juggles(&w, eid.0, big)
                && let Some(st) = stagger(fight::JUGGLE_SECS)
            {
                godot_print!("[named] juggled e={}", eid.0);
                if let Some(at) = s.enemies.get(&eid).map(|e| e.bind().feet()) {
                    s.named.stay("named_hold", at, false, fight::JUGGLE_SECS);
                }
                return Some(super::kit::to_hit_status(st, 1));
            }
        }
        if heavy {
            return self.named_limns(s, eid, status);
        }
        status
    }

    /// Call and Answer: a special or an ability of ours lights `eid` up.
    pub(super) fn named_limns(
        &mut self,
        s: &mut Session,
        eid: EntityId,
        status: Option<HitStatus>,
    ) -> Option<HitStatus> {
        if !s.named.worn.two(SetId::CallAnswer) {
            return status;
        }
        // (One that is lit already is struck, not lit again.)
        let dark = s
            .enemies
            .get(&eid)
            .is_some_and(|e| e.bind().limned().is_none());
        if !dark || !s.magic.lights(eid, s.time) {
            return status;
        }
        s.named.lit.retain(|_, t| s.time - *t < fight::LIT_SAFE);
        s.named.lit.insert(eid, s.time);
        Some(crate::logic::magic::limning(status, 0))
    }

    /// Our own set lit this foe a moment ago: the rest of the same spin doesn't put it out again.
    pub(super) fn named_just_lit(s: &Session, eid: EntityId) -> bool {
        let lit = s.named.lit.get(&eid);
        lit.is_some_and(|t| s.time - *t < fight::LIT_SAFE)
    }

    /// A light of ours was struck out (`magic_light_struck`).
    pub(super) fn named_light_struck(&mut self, s: &mut Session) {
        if !s.named.worn.four(SetId::CallAnswer) || !s.named.fight.cued() {
            return;
        }
        godot_print!("[named] Call and Answer");
        s.kit.cds.sooner(fight::CUE_COOLDOWN);
        s.kit.kindle.gain(fight::CUE_PARTY as f32);
        let at = s.player.bind().chest();
        s.combat.fx.bind_mut().play("named_mend", "", at, 1.0);
        Self::named_say(s, sign::CUE, at, [1.0, 0.0]);
    }

    /// A blow that no swing makes: number, spark, sound and the hit itself.
    #[allow(clippy::too_many_arguments)]
    fn named_strike(
        &mut self,
        s: &mut Session,
        eid: EntityId,
        damage: i32,
        crit: bool,
        knock: V2,
        status: Option<HitStatus>,
        what: &str,
    ) {
        let Some(center) = s
            .enemies
            .get(&eid)
            .filter(|e| e.bind().alive())
            .map(|e| e.bind().center())
        else {
            return;
        };
        let damage = self.test_hit_mul(damage.max(1));
        if let Some(e) = s.enemies.get_mut(&eid) {
            e.bind_mut().flash();
        }
        s.hold_foe(eid, 0.04);
        audio::play_at(ev::HIT, center);
        let fb = s.combat.tuning.feedback.clone();
        let shown = self.coop_kindred_preview(s, eid, damage);
        {
            let mut fx = s.combat.fx.bind_mut();
            fx.hit_spark(center, knock, crit);
            fx.damage_number(
                center - V2::new(0.0, 14.0),
                shown,
                crit,
                false,
                fb.damage_number_life,
                fb.damage_number_rise,
            );
        }
        s.combat.last_fight_t = s.time;
        godot_print!("[named] hit e={} {what} dmg={damage}", eid.0);
        self.skills_weapon_hit(s, eid, damage);
        let seq = Self::next_hit_seq(s);
        self.send_enemy_hit_ex(s, seq, eid, damage, crit, knock, status);
    }

    /// The last blow of a combo throws the axe's ghost (`kit_melee_hit` and swings into the air alike).
    pub(super) fn named_finisher(&mut self, s: &mut Session) {
        if !s.named.worn.has(Power::RoundTrip) {
            return;
        }
        let (chest, facing) = {
            let p = s.player.bind();
            (p.chest(), f32::from(p.facing()))
        };
        let dir = V2::new(facing, 0.0);
        let mut hit = HitInfo::new(sign::AXE, self.named_power(fight::AXE_PCT));
        hit.knock = 0.4;
        let shot = Shot::boomerang(chest + dir * 10.0, dir, 260.0, 88.0, 10.0, hit);
        godot_print!("[named] Round Trip");
        Self::named_say(s, sign::AXE, chest, [facing, 0.0]);
        s.kit.add_shot(shot, None);
    }

    /// An arrow of ours that hit nobody turns round (`pos`: where it ended).
    pub(super) fn named_homesick(&mut self, s: &mut Session, pos: V2) {
        if !s.named.worn.has(Power::Homesick) {
            return;
        }
        let hit = HitInfo::new(sign::HOMESICK, self.named_power(fight::HOMESICK_PCT));
        godot_print!("[named] Homesick");
        let to = s.player.bind().chest() - pos;
        let shot = Shot::homing(pos, to, 330.0, 6.0, hit);
        Self::named_say(s, sign::HOMESICK, pos, [to.x.signum(), 0.0]);
        s.kit.add_shot(shot, None);
    }

    /// A stone of ours skipped.
    pub(super) fn named_skipped(&mut self, s: &mut Session, pos: V2) {
        if s.named.worn.has(Power::KnockOn) {
            self.named_burst(s, sign::KNOCK, pos, 26.0, fight::KNOCK_PCT, 0.4, None);
        }
    }

    // -----------------------------------------------------------------------------------------
    // Blows on us, abilities, mending
    // -----------------------------------------------------------------------------------------

    /// What a foe's blow still is once our pieces and our friends' have had their say.
    pub(super) fn named_guarded(&self, s: &Session, raw: i32) -> i32 {
        let w = s.named.worn;
        let mut raw = raw;
        if s.named.fight.stout_t > 0.0 {
            raw = raw * (100 - fight::STOUT_WARD) / 100;
        }
        if s.named.hearth {
            raw = raw * (100 - fight::HEARTH_WARD) / 100;
        }
        if w.has(Power::Blanket) && s.kit.mend.active() {
            raw /= 2;
        }
        if Self::named_friends(s, fight::PARTY)
            .iter()
            .any(|(id, _)| Self::named_of_friend(s, *id).four(SetId::NightDoor))
        {
            raw = raw * (100 - fight::GUARD_PCT) / 100;
        }
        raw.max(1)
    }

    /// The Doorkeeper stands his ground.
    pub(super) fn named_stands(s: &Session) -> bool {
        s.named.worn.has(Power::Doorkeeper) && s.named.fight.stout_t > 0.0
    }

    /// A friend was hurt: the Night Door's keeper takes a part of it.
    pub(super) fn named_shares(&mut self, s: &mut Session, from: PlayerId, amount: i32) {
        if !s.named.worn.four(SetId::NightDoor) || !s.combat.vitals.is_alive() {
            return;
        }
        let near = Self::named_friends(s, fight::PARTY + 24.0)
            .iter()
            .any(|(id, _)| *id == from);
        if !near {
            return;
        }
        // (They took two thirds; of the third that is missing we take half.)
        let mine = (amount.clamp(0, 100_000) / 4).min(s.player.bind().hp - 1);
        if mine > 0 {
            let got = s.player.bind_mut().take_dot(mine);
            godot_print!("[named] took {got} for #{}", from.0);
            let feet = s.player.bind().feet();
            let fb = s.combat.tuning.feedback.clone();
            s.combat.fx.bind_mut().damage_number(
                feet - V2::new(0.0, 34.0),
                got,
                false,
                true,
                fb.damage_number_life,
                fb.damage_number_rise,
            );
        }
    }

    /// A blow goes through our dash (`what`: how it was dealt).
    pub(super) fn named_dodged(&mut self, s: &mut Session, what: &str) {
        // (To run through somebody who does nothing is no dodge.)
        if matches!(what, "touch" | "touch:windup" | "")
            || !s.player.bind().controller().is_dashing()
        {
            return;
        }
        self.deeds_dodged();
        let w = s.named.worn;
        if !s.named.fight.shaved(&w) {
            return;
        }
        godot_print!("[named] close shave ({what})");
        s.kit.kindle.gain(fight::SHAVE_KINDLE as f32);
        let (chest, facing) = {
            let p = s.player.bind();
            (p.chest(), f32::from(p.facing()))
        };
        s.combat
            .fx
            .bind_mut()
            .play("named_glint", "", chest, facing);
        audio::play("ability_blink");
        if w.four(SetId::CloseShave)
            && let Some(d) = kit().status_by_kind(StatusKind::Chill)
        {
            let slow = StatusApply {
                num: d.num,
                secs: fight::SHAVE_SLOW,
                power: 40,
            };
            self.named_burst(
                s,
                sign::SHAVE,
                chest,
                fight::SHAVE_RADIUS,
                5,
                0.2,
                Some(slow),
            );
        }
    }

    /// The Long Shadow: a blow that fells `eid` goes on to the nearest other foe.
    /// (The blow is known to land: called past every guard.)
    pub(super) fn named_goes_on(s: &mut Session, eid: EntityId, damage: i32) {
        if !s.named.worn.has(Power::LongShadow) {
            return;
        }
        // (Once for each that falls, though others' word for it takes a moment.)
        let now = s.time;
        s.named.reached.retain(|_, t| now - *t < 1.5);
        if s.named.reached.contains_key(&eid) {
            return;
        }
        let felled = s.enemies.get(&eid).and_then(|e| {
            let e = e.bind();
            let left = e.hp();
            (e.alive()
                && left > 0
                && e.brain().shield == 0
                && e.brain().worth(damage, V2::ZERO) >= left)
                .then(|| e.feet())
        });
        let Some(at) = felled else { return };
        s.named.reached.insert(eid, now);
        let next = s
            .enemies
            .iter()
            .filter(|(id, e)| **id != eid && e.bind().brain().touchable())
            .map(|(id, e)| (*id, e.bind().feet()))
            .filter(|(_, p)| (*p - at).length() <= fight::REACH)
            .min_by(|a, b| (a.1 - at).length().total_cmp(&(b.1 - at).length()));
        let Some((next, to)) = next else { return };
        let way = if to.x >= at.x { 1.0 } else { -1.0 };
        godot_print!("[named] the long shadow e={} -> e={}", eid.0, next.0);
        s.combat
            .fx
            .bind_mut()
            .play(sign::art(sign::REACH), "", at, way);
        Self::named_say(s, sign::REACH, at, [way, 0.0]);
        s.named.later.push(Later {
            t: fight::ECHO_AFTER,
            eid: next,
            damage: (damage * fight::REACH_PCT / 100).max(1),
            knock: V2::new(way * 60.0, -30.0),
        });
    }

    /// Yesterday's Coat: a blow about to cost `cost` finds us somewhere else (true).
    pub(super) fn named_rewinds(&mut self, s: &mut Session, cost: i32) -> bool {
        let w = s.named.worn;
        let (max, from, safe) = {
            let p = s.player.bind();
            (p.max_hp, p.feet(), p.controller().is_invulnerable())
        };
        // (Nor what a shell would take, or what doesn't land at all.)
        let shell = s
            .kit
            .status
            .get(StatusKind::Shielded)
            .map_or(0, |x| x.power);
        if safe {
            return false;
        }
        let Some(to) = s.named.fight.rewinds(&w, cost - shell, max) else {
            return false;
        };
        // (Never through the gate of a sealed arena.)
        if Self::sealed_arena(s).is_some_and(|a| a.inside(from) != a.inside(to)) {
            return false;
        }
        godot_print!("[named] back to where we stood ({cost} spared)");
        // (Safe for the usual moment, like after any hit.)
        if !s
            .player
            .bind_mut()
            .shoved(from.x, crate::logic::movement::STANDS)
        {
            return false;
        }
        s.player.bind_mut().teleport(to);
        for at in [from, to] {
            s.combat
                .fx
                .bind_mut()
                .play(sign::art(sign::REWIND), "", at, 1.0);
            Self::named_say(s, sign::REWIND, at, [1.0, 0.0]);
        }
        audio::play("ability_blink");
        true
    }

    /// The Candle Thief takes what made the elite that fell at `pos` one.
    fn named_theft(&mut self, s: &mut Session, elite: Elite, pos: V2) {
        if elite == Elite::None
            || !s.named.worn.has(Power::CandleThief)
            || !s.combat.vitals.is_alive()
            || (s.player.bind().feet() - pos).length() > NEAR_FALL
        {
            return;
        }
        godot_print!("[named] stolen: {}", elite.label());
        let me = s.player.bind().chest();
        s.combat
            .fx
            .bind_mut()
            .play(sign::art(sign::THEFT), "", me, 1.0);
        Self::named_say(s, sign::THEFT, me, [1.0, 0.0]);
        let secs = fight::THEFT_SECS as f32;
        let gift = match elite {
            Elite::Shielded => Some((StatusKind::Shielded, fight::THEFT_SHELL)),
            Elite::Fast => Some((StatusKind::Haste, 30)),
            _ => None,
        };
        if let Some((kind, power)) = gift {
            if let Some(d) = kit().status_by_kind(kind) {
                s.kit.status.apply(d, secs, power, false);
                audio::play("ability_shell");
            }
        } else if elite == Elite::Warding {
            s.named.fight.covered();
            audio::play("ability_shell");
        } else {
            let at = pos - V2::new(0.0, 12.0);
            self.named_burst(s, sign::FIRE, at, 60.0, fight::THEFT_BURST_PCT, 1.6, None);
        }
        s.toast(format!("Stolen: {}", elite.label()));
    }

    /// A foe's blow landed on us.
    pub(super) fn named_hurt(&mut self, s: &mut Session) {
        let w = s.named.worn;
        if w.none() || !s.named.fight.hurt(&w) {
            return;
        }
        let feet = s.player.bind().feet();
        godot_print!("[named] the stand-in takes over");
        let decoy = Decoy {
            pos: feet,
            secs: fight::STANDIN_SECS,
            radius: fight::STANDIN_RADIUS,
            small: true,
        };
        s.send(ClientMsg::Event(super::kit::lure(&decoy)));
        s.kit.add_decoy(s.me(), decoy, sign::STANDIN);
        Self::named_say(s, sign::STANDIN, feet, [1.0, 0.0]);
    }

    /// A shell of ours broke.
    pub(super) fn named_shell_broke(&mut self, s: &mut Session) {
        if s.named.worn.four(SetId::NightDoor) {
            godot_print!("[named] the shell bursts");
            let at = s.player.bind().chest();
            self.named_burst(
                s,
                sign::SHELL,
                at,
                56.0,
                fight::SHELL_BURST_PCT,
                2.0,
                stagger(0.6),
            );
        }
    }

    /// A shot from `from_x` meets us standing still behind the Keyhole.
    pub(super) fn named_rings_off(&mut self, s: &mut Session, from_x: f32) -> bool {
        let w = s.named.worn;
        if !s.named.fight.braced(&w) {
            return false;
        }
        let (me, facing) = {
            let p = s.player.bind();
            (p.chest(), f32::from(p.facing()))
        };
        if (from_x - me.x) * facing <= 0.0 {
            return false;
        }
        godot_print!("[named] a shot rings off");
        audio::play(ev::CLANK);
        let at = me + V2::new(facing * 10.0, 0.0);
        s.combat
            .fx
            .bind_mut()
            .clank(at, V2::new(facing * 40.0, 0.0));
        true
    }

    /// An ability of ours goes off.
    pub(super) fn named_cast(&mut self, s: &mut Session) {
        let w = s.named.worn;
        s.named.fight.cast(&w);
        if w.has(Power::Prompter)
            && let Some(d) = kit().status_by_kind(StatusKind::Haste)
        {
            s.kit.status.apply(d, fight::PROMPT_SECS, 0, false);
            let feet = s.player.bind().feet();
            s.send(ClientMsg::Event(GameEvent::SupportPulse {
                ability: sign::CUE,
                pos: feet.arr(),
                radius: fight::PARTY,
                heal_pct: 0,
                heal_bonus_pct: 0,
                status: d.num,
                secs: fight::PROMPT_SECS,
                power: 0,
            }));
        }
    }

    /// Our Hearthmend is done.
    pub(super) fn named_mended(&mut self, s: &mut Session) {
        if s.named.worn.two(SetId::Sickroom) {
            let own = kit().mend.heal_pct * (100 + s.kit.relics.mend_heal_pct.max(0)) / 100;
            let feet = s.player.bind().feet();
            Self::named_say(s, sign::REGARDS, feet - V2::new(0.0, 14.0), [1.0, 0.0]);
            Self::named_mend_friends(s, sign::REGARDS, feet, fight::PARTY, own * 2 / 3);
        }
    }

    /// We drank a tonic that heals `pct`.
    pub(super) fn named_drank(&mut self, s: &mut Session, pct: i32) {
        if s.named.worn.has(Power::Matron) {
            let feet = s.player.bind().feet();
            Self::named_say(s, sign::REGARDS, feet - V2::new(0.0, 14.0), [1.0, 0.0]);
            Self::named_mend_friends(s, sign::REGARDS, feet, fight::PARTY, pct / 2);
        }
    }

    /// `by` got us up again: more health and a shell, if they are of the Sickroom.
    pub(super) fn named_got_up(s: &mut Session, by: PlayerId, max: i32) -> i32 {
        if !Self::named_of_friend(s, by).four(SetId::Sickroom) {
            return 0;
        }
        if let Some(d) = kit().status_by_kind(StatusKind::Shielded) {
            s.kit.status.apply(d, 20.0, fight::BELL_SHELL, false);
        }
        max * fight::REVIVE_MORE / 100
    }

    // -----------------------------------------------------------------------------------------
    // Every tick
    // -----------------------------------------------------------------------------------------

    /// Before `kit_tick` (which draws what this leaves).
    pub(super) fn named_tick(&mut self, s: &mut Session, dt: f32) {
        // Second blows.
        let mut due = Vec::new();
        s.named.later.retain_mut(|l| {
            l.t -= dt;
            if l.t <= 0.0 {
                due.push((l.eid, l.damage, l.knock));
            }
            l.t > 0.0
        });
        for (eid, damage, knock) in due {
            if let Some(at) = s.enemies.get(&eid).map(|e| e.bind().center()) {
                s.combat.fx.bind_mut().play("named_echo", "", at, 1.0);
                Self::named_say(s, sign::ECHO, at, [1.0, 0.0]);
            }
            self.named_strike(s, eid, damage, false, knock, None, "echo");
        }
        self.named_hearths(s, dt);
        self.named_collects(s, dt);
        for x in &mut s.named.stays {
            x.age += dt;
        }
        s.named.stays.retain(|x| x.age < x.secs);
        self.named_draw(s);
    }

    /// Whether we stand at a hearth of ours or a friend's, and what it does.
    fn named_hearths(&mut self, s: &mut Session, dt: f32) {
        let feet = s.player.bind().feet();
        let at_one = |spots: &[V2]| {
            spots
                .iter()
                .any(|p| (feet.x - p.x).abs() <= 34.0 && (feet.y - p.y).abs() <= 24.0)
        };
        let mut near = s.named.worn.has(Power::GuestFire) && at_one(&s.magic.hearths(None));
        if !near && !s.remotes.is_empty() {
            let friends: Vec<PlayerId> = s.remotes.keys().copied().collect();
            near = friends.into_iter().any(|id| {
                let spots = s.magic.hearths(Some(id));
                !spots.is_empty()
                    && Self::named_of_friend(s, id).has(Power::GuestFire)
                    && at_one(&spots)
            });
        }
        s.named.hearth = near && s.combat.vitals.is_alive();
        if s.named.hearth && s.named.fight.hearth(dt) {
            let max = s.player.bind().max_hp;
            let hp = s.player.bind().hp;
            if hp < max {
                godot_print!("[named] the hearth warms us");
                self.kit_heal_self(s, (max * fight::HEARTH_HEAL / 100).max(1), None);
            }
        }
    }

    fn named_draw(&mut self, s: &mut Session) {
        let w = s.named.worn;
        let mut out: Vec<Loose> = Vec::new();
        let others = display::shows_others();
        for x in s.named.stays.iter().filter(|x| others || !x.theirs) {
            let k = (x.age / x.secs).clamp(0.0, 1.0);
            // (A light flies in a low arc.)
            let at = x.to.map_or(x.at, |to| {
                x.at.lerp(to, k) - V2::new(0.0, (k * std::f32::consts::PI).sin() * 18.0)
            });
            out.push(Loose {
                key: x.key,
                at,
                left: x.left,
                age: x.age,
                frame: None,
                alpha: if k > 0.8 { 0.6 } else { 1.0 },
                back: x.key == "named_drop",
            });
        }
        if !w.none() {
            let (feet, chest, facing, gliding) = {
                let p = s.player.bind();
                (p.feet(), p.chest(), p.facing(), p.controller().is_gliding())
            };
            let left = facing < 0;
            let mut put = |key, at, left, frame, back| {
                out.push(Loose {
                    key,
                    at,
                    left,
                    age: s.time,
                    frame,
                    alpha: 1.0,
                    back,
                });
            };
            if let Some((at, faces, _)) = s.named.fight.shade {
                put("named_shade", at, faces < 0.0, None, true);
            }
            let braced = s.named.fight.braced(&w);
            if braced {
                let at = chest + V2::new(f32::from(facing) * 13.0, 0.0);
                put("named_brace", at, left, None, false);
            }
            if braced && !s.named.was_braced {
                audio::play(ev::UI_MOVE);
            }
            s.named.was_braced = braced;
            if gliding {
                put("named_wings", feet, left, None, true);
            }
            let slips: Vec<(u32, u8)> = s.named.fight.slips().collect();
            for (id, n) in slips {
                if let Some(e) = s.enemies.get(&EntityId(id)).filter(|e| e.bind().alive()) {
                    let hb = e.bind().hurtbox();
                    let at = V2::new(hb.center().x, hb.pos.y - 18.0);
                    put("named_mark", at, false, Some(u32::from(n) - 1), false);
                }
            }
            let lift = s.named.fight.lift;
            if lift > 0 {
                let at = feet - V2::new(0.0, 50.0);
                put(
                    "named_mark",
                    at,
                    false,
                    Some(u32::from(lift.min(5)) - 1),
                    false,
                );
            }
            // What is in the pockets, at the hip; what is owed, over the head.
            let held = s.named.fight.pocketed() as u32;
            if held > 0 {
                let at = feet + V2::new(f32::from(-facing) * 9.0, -14.0);
                put("named_pocket", at, left, Some(held - 1), false);
            }
            let owes = s.named.fight.owes();
            if owes > 0 && lift == 0 {
                let most = s.player.bind().max_hp.max(1);
                let slips = (owes * 25 / most).clamp(0, 4) as u32;
                put(
                    "named_mark",
                    feet - V2::new(0.0, 50.0),
                    false,
                    Some(slips),
                    false,
                );
            }
            if s.named.fight.echo_waits() || s.named.fight.sure() {
                let at = chest + V2::new(f32::from(-facing) * 8.0, -20.0);
                put("named_mote", at, false, None, false);
            }
        }
        // Friends who glide.
        for (id, r) in s.remotes.iter().filter(|_| others) {
            let r = r.bind();
            let Some(st) = r.last_state() else { continue };
            let falls = st.anim == coop_protocol::AnimState::Fall && st.vel[1] > 0.0;
            if falls
                && st.vel[1] <= crate::logic::movement::GLIDE_FALL + 2.0
                && Self::named_of_friend(s, *id).has(Power::PaperWings)
            {
                out.push(Loose {
                    key: "named_wings",
                    at: r.feet(),
                    left: st.facing < 0,
                    age: s.time,
                    frame: None,
                    alpha: 1.0,
                    back: true,
                });
            }
        }
        s.kit.loose = out;
    }

    // -----------------------------------------------------------------------------------------
    // Friends' pieces
    // -----------------------------------------------------------------------------------------

    /// A friend's piece does something: shown here, and what it does for us.
    pub(super) fn named_on_cast(
        &mut self,
        s: &mut Session,
        from: PlayerId,
        num: u8,
        pos: V2,
        dir: [f32; 2],
    ) {
        if !(pos.x.is_finite() && pos.y.is_finite()) || pos.length() > 1.0e5 {
            return;
        }
        godot_print!("[named] #{}: {}", from.0, sign::name(num));
        let facing = if dir[0] < 0.0 { -1.0 } else { 1.0 };
        match num {
            sign::SHADE => {
                s.named
                    .stay("named_shade", pos, facing < 0.0, fight::SHADE_SECS);
            }
            sign::STANDIN => {
                if !s.kit.has_decoy(from, num) {
                    s.kit.add_decoy(
                        from,
                        Decoy {
                            pos,
                            secs: fight::STANDIN_SECS,
                            radius: fight::STANDIN_RADIUS,
                            small: true,
                        },
                        num,
                    );
                }
            }
            sign::AXE | sign::HOMESICK if s.kit.friends_shots() < FRIENDS_SHOTS => {
                let hit = HitInfo::new(num, 0);
                let shot = if num == sign::AXE {
                    Shot::boomerang(pos, V2::new(facing, 0.0), 260.0, 88.0, 10.0, hit)
                } else {
                    let home = s.remotes.get(&from).map_or(pos, |r| r.bind().feet());
                    Shot::homing(pos, home - pos, 330.0, 6.0, hit)
                };
                s.kit.add_shot(shot, Some(from));
            }
            sign::MOTE => {
                let d = V2::from_arr(dir);
                if d.x.is_finite() && d.y.is_finite() && d.length() < 1000.0 {
                    self.named_mote(s, pos, pos + d);
                }
            }
            _ => {
                let art = sign::art(num);
                if !art.is_empty() && num != sign::HOMESICK && num != sign::AXE {
                    s.combat.fx.bind_mut().play(art, "", pos, facing);
                }
                let near = (s.player.bind().feet() - pos).length() <= fight::PARTY + 8.0;
                if num == sign::CUE
                    && near
                    && Self::named_of_friend(s, from).four(SetId::CallAnswer)
                {
                    s.kit.kindle.gain(fight::CUE_PARTY as f32);
                }
            }
        }
    }

    fn named_mote(&mut self, s: &mut Session, from: V2, to: V2) {
        s.named.stay("named_mote", from, false, MOTE_SECS);
        if let Some(x) = s.named.stays.last_mut() {
            x.to = Some(to);
        }
    }

    /// A foe fell at `pos`: the Thief's prize, the Apron's light.
    pub(super) fn named_foe_fell(&mut self, s: &mut Session, elite: Elite, pos: V2) {
        self.named_theft(s, elite, pos);
        if !s.named.worn.has(Power::Apron) || !s.combat.vitals.is_alive() {
            return;
        }
        let (me, hp, max) = {
            let p = s.player.bind();
            (p.feet(), p.hp, p.max_hp.max(1))
        };
        if (me - pos).length() > NEAR_FALL {
            return;
        }
        let share = |hp: i32, max: i32| i64::from(hp) * 1000 / i64::from(max.max(1));
        let mut worst = (share(hp, max), None, me);
        for (id, at) in Self::named_friends(s, NEAR_FALL) {
            let st = s.remotes.get(&id).and_then(|r| r.bind().last_state());
            if let Some(st) = st
                && share(st.hp, st.max_hp) < worst.0
            {
                worst = (share(st.hp, st.max_hp), Some(id), at);
            }
        }
        if worst.0 >= 1000 {
            return;
        }
        let from = pos - V2::new(0.0, 10.0);
        let to = worst.2 - V2::new(0.0, 14.0);
        self.named_mote(s, from, to);
        let d = to - from;
        Self::named_say(s, sign::MOTE, from, d.arr());
        match worst.1 {
            None => {
                godot_print!("[named] a light for us");
                self.kit_heal_self(s, (max * fight::APRON_PCT / 100).max(1), None);
            }
            Some(id) => {
                godot_print!("[named] a light for #{}", id.0);
                Self::named_mend_friends(s, sign::MOTE, worst.2, 40.0, fight::APRON_PCT);
            }
        }
    }

    // -----------------------------------------------------------------------------------------
    // Where they come from
    // -----------------------------------------------------------------------------------------

    /// `tries` at a source for our own character, at `pos` in the zone we are in.
    pub(super) fn named_try(&mut self, s: &mut Session, src: Source, tries: u16, pos: V2) {
        let level = balance().zone_level(&s.zone.zone_id);
        let before = self.character.named.tries_at(src);
        if self.opts.named_luck {
            self.character
                .named
                .tries
                .insert(src.key(), src.odds().sure);
        }
        // (In a darker world oftener.)
        let luck = if dusk::reaches(&s.zone.zone_id) {
            dusk::step(dusk::now()).luck
        } else {
            100
        };
        let got = source::drop_from(&mut self.character, src, tries, luck, level, &mut s.rng);
        if !matches!(src, Source::Zone(_)) || got.is_some() {
            godot_print!(
                "[named] try {} {before}+{tries}: {}",
                src.key(),
                got.as_ref().map_or(
                    "nothing".to_owned(),
                    crate::logic::items::Item::display_name
                )
            );
        }
        let Some(it) = got else {
            return;
        };
        self.named_found(s, it, pos);
    }

    /// A named piece for us: into the bag at once (it comes so seldom that no crash, full bag or door may
    /// swallow it), with everything that says so.
    pub(super) fn named_found(&mut self, s: &mut Session, it: crate::logic::items::Item, pos: V2) {
        let name = it.def().map_or("", |d| d.name);
        let what = named::of(it.def).map_or_else(String::new, |p| p.power.describe());
        let first = self.account().compendium.see_item(it.def);
        let over = self.character.add_item(it).err();
        if over.is_some() {
            s.toast("Your bag is full: it comes as soon as a slot is free");
        }
        self.character.minis_owed.extend(over);
        s.named.stay("named_drop", pos, false, BEAM_SECS);
        audio::play(ev::MINI_REWARD);
        s.enc.hud.banner(&name.to_uppercase(), 4.0);
        s.rpg.hud.push(
            &format!("Named gear: {name}. {what}"),
            theme::rarity_color(Rarity::Legendary),
        );
        godot_print!("[named] found {name} first={first}");
        s.send(ClientMsg::Event(GameEvent::LootFound {
            rarity: Rarity::Legendary,
            name: name.to_owned(),
        }));
        self.save_both();
    }

    /// Everything a fallen foe may bring by its kind or its zone.
    pub(super) fn named_after_kill(&mut self, s: &mut Session, kind: &str, elite: bool, pos: V2) {
        if let Some(src) = source::of_foe(kind) {
            self.named_try(s, src, 1, pos);
            if matches!(src, Source::Boss(_)) && dusk::reaches(&s.zone.zone_id) {
                for n in 1..=dusk::now() {
                    self.named_try(s, Source::Dusk(n), 1, pos);
                }
            }
        } else if let Some(src) = source::of_zone(&s.zone.zone_id.clone()) {
            let n = if elite { source::ELITE_TRIES } else { 1 };
            self.named_try(s, src, n, pos);
        }
    }

    /// Pieces that friends near us wear are no rumour any more.
    pub(super) fn named_seen(&mut self, s: &Session) {
        let mut news: Vec<u16> = Vec::new();
        for id in s.remotes.keys() {
            let gear = s.social.profile(*id).map(|p| p.gear.as_slice());
            news.extend(
                gear.into_iter()
                    .flatten()
                    .map(|g| g.def)
                    .filter(|d| source::is_named(*d)),
            );
        }
        if !news.is_empty() {
            let book = &mut self.account().compendium;
            let mut new = false;
            for id in news {
                new |= book.named_seen.insert(id);
            }
            if new {
                self.econ_mark_dirty();
            }
        }
    }
}
