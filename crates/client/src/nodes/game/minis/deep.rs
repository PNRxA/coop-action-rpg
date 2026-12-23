//! What the mini-bosses of the Slackwater and the Plumbless do to our player: Diver Nought's bubbles
//! carry them up, the Stairwright's mortar makes them heavy. Here too, because every client does it for
//! itself: the small sounds that give a rare foe away.

use std::collections::{BTreeMap, BTreeSet};

use coop_protocol::{EntityId, PlayerId};
use godot::classes::{Node2D, Polygon2D};
use godot::prelude::*;

use super::super::{Game, Session};
use crate::logic::audio::ev;
use crate::logic::enemy_ai::champion::own_deep::{ANCHOR, BUBBLE, at_it, tide};
use crate::logic::enemy_ai::defs::{Own, mix};
use crate::logic::enemy_ai::{EnemyBrain, projectile_id, rare};
use crate::logic::math::V2;
use crate::logic::movement::MoveInput;
use crate::logic::wind::AirCurrent;
use crate::nodes::audio;
use crate::nodes::projectiles::ShotKey;
use crate::nodes::sheet_sprite::{ENEMIES_MANIFEST, SheetSprite};

/// A bubble carries whoever it closed round for this long, this fast.
const CARRIED: f32 = 1.6;
const RISE: f32 = 42.0;
/// Mortar: so heavy that a jump still clears two tiles, for this long.
const HEAVY: f32 = 1.5;
const HEAVY_SECS: f32 = 4.0;
/// A rare foe's own sound carries this far (its caption must not give it away across the zone).
const HEARD: f32 = 360.0;
const GLINT_HEARD: f32 = 180.0;

/// An anchor another client strikes this long after it left our own air still trips her (s).
const LATE: f32 = 0.5;

/// Something drawn on a player for a while; gone with this.
struct Worn(Gd<Node2D>);

impl Drop for Worn {
    fn drop(&mut self) {
        if self.0.is_instance_valid() {
            self.0.queue_free();
        }
    }
}

/// A bubble round somebody.
struct Bubble {
    t: f32,
    sheet: Option<SheetSprite>,
    _node: Worn,
}

impl Bubble {
    fn round(who: &mut Gd<Node2D>) -> Self {
        let mut node = Node2D::new_alloc();
        node.set_position(Vector2::new(0.0, -14.0));
        node.set_z_index(3);
        let sheet = SheetSprite::new(ENEMIES_MANIFEST, BUBBLE, "fly");
        if let Some(s) = &sheet {
            let mut sp = s.sprite.clone();
            sp.set_scale(Vector2::new(1.4, 1.4));
            sp.set_material(&crate::nodes::lighting::unshaded_material());
            // (Who is inside has to be seen.)
            sp.set_modulate(Color::from_rgba(1.0, 1.0, 1.0, 0.6));
            node.add_child(&sp);
        }
        who.add_child(&node);
        Self {
            t: CARRIED,
            sheet,
            _node: Worn(node),
        }
    }

    fn tick(&mut self, dt: f32) {
        self.t -= dt;
        if let Some(s) = &mut self.sheet {
            s.advance(dt);
        }
    }
}

#[derive(Default)]
pub struct State {
    bubble: Option<Bubble>,
    /// The others'.
    theirs: BTreeMap<PlayerId, Bubble>,
    /// Authority: anchors of a moment ago, whose they were and how long they still count.
    anchors: BTreeMap<ShotKey, (EntityId, f32)>,
    /// Attack was pressed since the last tick (a bubble holds the swing itself back).
    lashed: bool,
    heavy: f32,
    mortar: Option<Worn>,
    told: bool,
    /// Rare foes: until its next sound; those whose glint we noticed; those that got away.
    idle: BTreeMap<EntityId, f32>,
    noticed: BTreeSet<EntityId>,
    /// Said once a session how one that hides is found.
    hinted: bool,
    gone: BTreeSet<EntityId>,
    /// Tides of mini-bosses that bring their own.
    tides: BTreeMap<EntityId, f32>,
}

pub fn air(_b: &EnemyBrain, _feet: V2, _player: V2) -> AirCurrent {
    AirCurrent::default()
}

pub fn weight(m: &super::Minis) -> f32 {
    if m.deep.heavy > 0.0 { HEAVY } else { 0.0 }
}

/// Lumps of mortar round somebody's shoes.
fn lumps(who: &mut Gd<Node2D>) -> Worn {
    let mut node = Node2D::new_alloc();
    node.set_z_index(2);
    for (x, y, r, light) in [
        (-5.0, -2.0, 4.0, 0.62),
        (4.0, -2.0, 4.5, 0.7),
        (0.0, -4.0, 3.0, 0.78),
        (-6.0, -8.0, 2.0, 0.7),
        (6.0, -11.0, 1.8, 0.62),
    ] {
        let mut p = Polygon2D::new_alloc();
        let pts: PackedVector2Array = (0..7)
            .map(|i| {
                let a = i as f32 / 7.0 * std::f32::consts::TAU + x;
                Vector2::new(x + a.cos() * r, (y + a.sin() * r * 0.7).min(0.0))
            })
            .collect();
        p.set_polygon(&pts);
        p.set_color(Color::from_rgb(light, light * 0.97, light * 1.04));
        node.add_child(&p);
    }
    who.add_child(&node);
    Worn(node)
}

impl Game {
    /// Our keys this tick, before anything holds them back.
    pub(in crate::nodes::game) fn minis_input(s: &mut Session, input: &MoveInput) {
        s.minis.deep.lashed |= input.attack_pressed;
    }

    pub(super) fn minis_deep_tick(&mut self, s: &mut Session, dt: f32) {
        self.mini_bubbles(s, dt);
        self.mini_mortar(s, dt);
        Self::mini_anchors(s, dt);
        Self::mini_tides(s);
        Self::rare_sounds(s, dt);
    }

    pub(super) fn minis_deep_hurt(&mut self, s: &mut Session, key: &str, _amount: i32) {
        if key == BUBBLE {
            let mut me = s.player.clone().upcast::<Node2D>();
            s.minis.deep.bubble = Some(Bubble::round(&mut me));
            s.minis.deep.lashed = false;
            godot_print!("[mini] a bubble closes round us");
        }
        let trowel = |b: &EnemyBrain| b.def.own() == Own::Mortar && b.def.key == key && at_it(b);
        if s.enemies.values().any(|e| trowel(e.bind().brain())) {
            let mut me = s.player.clone().upcast::<Node2D>();
            s.minis.deep.heavy = HEAVY_SECS;
            s.minis.deep.mortar = Some(lumps(&mut me));
            let feet = s.player.bind().feet();
            audio::play_at(ev::HOLLOW_HEAVY, feet);
            godot_print!("[mini] heavy with mortar");
            if !std::mem::replace(&mut s.minis.deep.told, true) {
                s.toast("Heavy with mortar! A dash shakes it off.");
            }
        }
    }

    /// Up in a bubble, helpless, until it bursts: by itself, or by a slash from inside.
    fn mini_bubbles(&mut self, s: &mut Session, dt: f32) {
        let lashed = std::mem::take(&mut s.minis.deep.lashed);
        let feet = s.player.bind().feet();
        let up = s.combat.vitals.is_alive() && s.player.bind().alive();
        if let Some(b) = &mut s.minis.deep.bubble {
            b.tick(dt);
            let burst = lashed || b.t <= 0.0 || !up;
            let sway = (b.t * 5.0).sin() * 10.0;
            let mut p = s.player.bind_mut();
            let c = p.controller_mut();
            if burst {
                c.impulse(V2::new(0.0, -20.0), 0.0);
            } else {
                // (Held on to a little longer than a tick, so no tick is without it.)
                c.impulse(V2::new(sway, -RISE), 0.05);
            }
            drop(p);
            if burst {
                s.minis.deep.bubble = None;
                Self::bubble_pops(s, feet);
                godot_print!("[mini] the bubble bursts (slashed: {lashed})");
            }
        }
        let mut popped = Vec::new();
        let remotes = &s.remotes;
        s.minis.deep.theirs.retain(|id, b| {
            b.tick(dt);
            let Some(r) = remotes.get(id) else {
                return false;
            };
            // (They slashed: it burst from inside.)
            use coop_protocol::AnimState as A;
            let swings = r
                .bind()
                .last_state()
                .is_some_and(|st| matches!(st.anim, A::AttackSide | A::AttackUp | A::AttackDown));
            let on = b.t > 0.0 && !(swings && b.t < CARRIED - 0.2);
            if !on {
                popped.push(r.bind().feet());
            }
            on
        });
        for at in popped {
            Self::bubble_pops(s, at);
        }
    }

    fn bubble_pops(s: &mut Session, feet: V2) {
        let at = feet - V2::new(0.0, 14.0);
        s.combat.fx.bind_mut().splash(at, 0.5);
        audio::play_at(ev::WATER_KICK, at);
    }

    /// Another client says that a shot is gone (before it goes here): the bubble that landed on somebody
    /// closes round them, and an anchor they still saw in the air when they struck it counts.
    pub(in crate::nodes::game) fn minis_shot_gone(
        s: &mut Session,
        from: PlayerId,
        key: &ShotKey,
        struck: bool,
    ) {
        let kind = s.enc.shots.get(key).map(|x| x.p.kind);
        if struck {
            let late = s.minis.deep.anchors.remove(key);
            if let (None, Some((owner, _))) = (kind, late) {
                Self::minis_shot_struck(s, owner, projectile_id(ANCHOR));
            }
        } else if kind == Some(projectile_id(BUBBLE))
            && let Some(r) = s.remotes.get(&from)
        {
            let mut who = r.clone().upcast::<Node2D>();
            s.minis.deep.theirs.insert(from, Bubble::round(&mut who));
        }
    }

    /// Heavy for a while; a dash shakes it off.
    fn mini_mortar(&mut self, s: &mut Session, dt: f32) {
        if s.minis.deep.heavy <= 0.0 {
            return;
        }
        s.minis.deep.heavy -= dt;
        let (dashes, feet, facing) = {
            let p = s.player.bind();
            (p.controller().is_dashing(), p.feet(), p.facing())
        };
        if dashes {
            use crate::nodes::fx::Dust;
            s.combat.fx.bind_mut().dust(feet, Dust::Land, facing);
            godot_print!("[mini] the mortar is shaken off");
        }
        if dashes || s.minis.deep.heavy <= 0.0 || !s.combat.vitals.is_alive() {
            s.minis.deep.heavy = 0.0;
            s.minis.deep.mortar = None;
        }
    }

    /// The Figurehead's anchor is a shot, so that a slash meets it; once she has it back in her fist (or
    /// it bit), what is left of it in the air or on the floor goes, on every client alike.
    fn mini_anchors(s: &mut Session, dt: f32) {
        let kind = projectile_id(ANCHOR);
        s.minis.deep.anchors.retain(|_, (_, left)| {
            *left -= dt;
            *left > 0.0
        });
        for k in s.enc.shots.keys() {
            let Some(sh) = s.enc.shots.get(&k).filter(|sh| sh.p.kind == kind) else {
                continue;
            };
            let holds = s.enemies.get(&sh.owner).is_some_and(|e| {
                let e = e.bind();
                let b = e.brain();
                b.alive() && at_it(b) && (b.r == 0 || sh.p.vel == V2::ZERO)
            });
            if !sh.p.friendly {
                s.minis.deep.anchors.insert(k, (sh.owner, LATE));
            }
            // (Young ones may be ahead of the state that throws them.)
            if !holds && sh.p.age > 0.3 && !sh.p.friendly {
                s.enc.shots.remove(&k);
            }
        }
    }

    /// Where no basin rings its bell for Sluicejaw, its own tide does.
    fn mini_tides(s: &mut Session) {
        for (id, e) in &s.enemies {
            let e = e.bind();
            let b = e.brain();
            if b.def.own() != Own::Tide || b.phase == 0 {
                continue;
            }
            let now = tide(b);
            let was = s.minis.deep.tides.insert(*id, now).unwrap_or(now);
            let basin = s
                .zone
                .props
                .as_ref()
                .and_then(|p| p.tide_at(e.feet(), s.zone.clock));
            if was <= 0.0 && now > 0.0 && basin.is_none() {
                audio::play_at(ev::TIDE_BELL, e.feet());
            }
        }
    }

    /// What gives a rare foe away while it thinks itself alone, for whoever is near enough to hear; and
    /// the puff of one that got away.
    fn rare_sounds(s: &mut Session, dt: f32) {
        let me = s.player.bind().feet();
        let st = &mut s.minis.deep;
        for (id, e) in &s.enemies {
            let e = e.bind();
            let b = e.brain();
            if !b.def.is_rare() {
                continue;
            }
            let at = e.center();
            let far = (at - me).length();
            if rare::gone(b) {
                if st.gone.insert(*id) {
                    s.combat.fx.bind_mut().play("death_poof", "", at, 1.0);
                    godot_print!("[enemies] rare e={} {} got away", id.0, b.def.key);
                }
                continue;
            }
            st.gone.remove(id);
            if !b.alive() {
                continue;
            }
            if far < GLINT_HEARD && st.noticed.insert(*id) {
                audio::play_at("rare_glint", at);
                // (Aim help leaves it alone until it was struck once.)
                if rare::hidden(b) && !st.hinted {
                    st.hinted = true;
                    s.rpg.hud.push(
                        "Something glints there. Go close and strike: it opens up.",
                        crate::nodes::theme::COL_ACCENT,
                    );
                }
            }
            let left = st.idle.entry(*id).or_insert(1.0);
            *left -= dt;
            if *left <= 0.0 && rare::unaware(b) {
                // Every 4 to 6 s.
                *left = 4.0 + (mix(id.0 ^ s.time.to_bits()) % 21) as f32 / 10.0;
                if far < HEARD
                    && let Some(sound) = &b.def.sounds.idle
                {
                    audio::play_at(sound, at);
                }
            }
        }
    }
}
