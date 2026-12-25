//! `EnemyNode`: a world enemy of any kind in `data/enemies.json`. Simulated (AI + physics) only
//! on the zone's authority client; a replicated puppet everywhere else.
//!
//! The brain (`logic::enemy_ai`) decides; this node senses (floor/wall/ceiling contacts,
//! targets), applies the brain's [`Drive`] with `move_and_slide`, and draws: sprite sheet
//! aligned so the sheet's `sprite_feet` pixel sits on the hurtbox's bottom-centre, facing,
//! telegraphs (the held wind-up pose in a red rim, `logic/telegraph_look.rs`, + a warning mark, the boss's ground warning), elite tint/scale/shield,
//! the dropper's hidden ceiling pose (dim body, glinting eyes) and a health bar.
//!
//! HP changes arrive reliably (`HitResolved`) and are applied immediately; the latest-wins
//! snapshots also carry HP, but are ignored for a short window after a reliable update so a
//! stale snapshot can't roll the bar back.

use coop_protocol::{AnimState, EntityId, EntityState};
use godot::classes::{
    CharacterBody2D, CollisionShape2D, Line2D, Node2D, Polygon2D, RectangleShape2D, ShaderMaterial,
};
use godot::prelude::*;

use super::fx::{LoopSprite, flash_material, inherit_material, rim_material, set_flash, set_rim};
use super::sheet_sprite::{ENEMIES_MANIFEST, SheetSprite};
use super::{gv, layers, lv, rect_points};
use crate::logic::access::Outline;
use crate::logic::enemy_ai::beacon::{self, Beam};
use crate::logic::enemy_ai::cues;
use crate::logic::enemy_ai::keep;
use crate::logic::enemy_ai::pose::{self, Clip};
use crate::logic::enemy_ai::{
    Archetype, Around, AttackId, BrainEvent, Elite, EnemyBrain, HitResult, Mode, Sense, blinker,
    champion, enemy_def, leaper, rare, scales, wraith,
};
use crate::logic::feel::HitStop;
use crate::logic::interp::InterpBuffer;
use crate::logic::math::{Rect, V2, between};
use crate::logic::rules;
use crate::logic::telegraph_look::{self, Options, Tell, look};

const GRAVITY: f32 = 900.0;
/// After a reliable HP update, snapshot HP is ignored for this long (seconds).
const HP_LOCK: f64 = 0.4;

/// What happened during one enemy tick / state application.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct EnemyTick {
    pub respawned: bool,
    /// Put back at its home, alive.
    pub returned: bool,
    pub died: bool,
    /// Brain events (authority only): telegraphs, projectiles, cues, summons.
    pub events: Vec<BrainEvent>,
}

impl EnemyTick {
    pub fn is_empty(&self) -> bool {
        !self.respawned && !self.returned && !self.died && self.events.is_empty()
    }
}

/// How an enemy spawner was set up (from the zone file + level).
#[derive(Debug, Clone, Copy, Default)]
pub struct SpawnInfo {
    pub level: u16,
    /// Feet position while hanging from the ceiling found above the spawner (droppers).
    pub ceiling: Option<V2>,
    pub forced_elite: bool,
    pub summon_only: bool,
    /// Percent of its harm (0: all of it).
    pub harm_pct: i32,
}

/// After a boss's death row ends, its last frame stays this long (s from the death), then the
/// heap fades away over the next moment.
const BOSS_DEATH_HOLD: f32 = 1.6;
/// The heap then takes this long to fade.
const BOSS_DEATH_FADE: f32 = 0.6;
/// Ordinary foes: the last frame of the death row stays this long (s).
const DEATH_HOLD: f32 = 0.15;

/// A hanging boss's line: its strands, and where it leaves each frame (none: snapped).
type HungLine = ([Gd<Line2D>; 3], Vec<Option<f32>>);

#[derive(GodotClass)]
#[class(base = CharacterBody2D, init)]
pub struct EnemyNode {
    base: Base<CharacterBody2D>,
    pub id: EntityId,
    #[init(val = EnemyBrain::new(enemy_def(1), V2::ZERO, 1))]
    brain: EnemyBrain,
    interp: InterpBuffer,
    wall: i8,
    on_floor: bool,
    on_ceiling: bool,
    shape: Option<Gd<RectangleShape2D>>,
    col: Option<Gd<CollisionShape2D>>,
    visual: Option<Gd<Node2D>>,
    flash_mat: Option<Gd<ShaderMaterial>>,
    bar_root: Option<Gd<Node2D>>,
    bar_fill: Option<Gd<Polygon2D>>,
    /// The alert mark over a wind-up, in the telegraph's colour.
    warn: Option<LoopSprite>,
    shield: Option<Gd<Polygon2D>>,
    aura: Option<Gd<Polygon2D>>,
    /// The line a hanging boss (the Counterpoise) is drawn on, from the top of its cell up into the
    /// rock: outline and core, and where it leaves each frame (px from the feet; none: snapped).
    hung: Option<HungLine>,
    /// Boss ground warning under the slam.
    ground_warn: Option<SheetSprite>,
    /// Aim line of line attacks (rake, hook, swoop, a squall's drop) during their telegraph.
    aim_line: Option<Gd<Line2D>>,
    /// The Falselight's beam (telegraph line, then the burning beam).
    beam: Option<BeamFx>,
    /// An attack went live since the last [`Self::take_started`] (cosmetic cues every client
    /// derives from the replicated state).
    started: Option<AttackId>,
    was_live: Option<AttackId>,
    /// How it looked at the last frame, and the sound of what changed since ([`cues`]).
    was_look: cues::Look,
    changed: Option<&'static str>,
    /// The spot a bound or a step is headed for.
    mark: Option<SheetSprite>,
    mark_loop: Option<LoopSprite>,
    /// Mini-bosses: the marks of their moves and what only they have.
    mini_fx: Option<super::mini_fx::MiniFx>,
    /// Rare foes: what gives one away.
    rare_fx: Option<super::rare_fx::RareFx>,
    /// How far a lodehulk's press reaches, while it winds up.
    reach_ring: Option<Gd<Line2D>>,
    /// Sprite-sheet visual (placeholder shapes if missing).
    sprite: Option<SheetSprite>,
    /// Readability overlay (`<sprite>_glow`, e.g. the Driplurk's rim light), synced to `sprite`.
    glow: Option<SheetSprite>,
    /// Telegraph / stun outline: the same frame again, above the glow, only its rim drawn.
    rim: Option<SheetSprite>,
    rim_mat: Option<Gd<ShaderMaterial>>,
    outline: super::outline::SpriteOutline,
    elite_word: Option<Gd<godot::classes::Label>>,
    /// The rim shows a wind-up (it stays on through the strike's frames before the hit).
    rim_held: bool,
    /// Last wind-up logged (`[pose]`, one line per row and clip).
    logged_pose: Option<(&'static str, Clip)>,
    /// Set while following snapshots (non-authority).
    puppet_mode: bool,
    /// Status effects: simulated on the authority (DoT, chill, stagger), shown elsewhere from
    /// the replicated mask (see `game/kit.rs`).
    pub statuses: crate::logic::kit::status::StatusSet,
    /// Replicated status mask (puppets).
    pub shown_status: u16,
    /// Replicated status durations / strengths (protocol v9), continued on take-over.
    shown_status_secs: [u8; 8],
    shown_status_power: [u16; 8],
    knockback: V2,
    stop: HitStop,
    hp_lock_until: f64,
    /// Puppet: animation from the latest snapshot.
    snap_anim: AnimState,
    /// Remaining telegraph flash (seconds).
    telegraph_t: f32,
    telegraph_len: f32,
    bar_t: f32,
    /// Whether the bar, and an elite's word over it, are shown.
    bar_shown: (bool, bool),
    shown_elite: Elite,
    /// Seconds since spawn (cosmetic pulses).
    clock: f32,
    /// Seconds since this enemy died (a boss's death row plays out before it vanishes).
    dead_t: f32,
    /// It was alive on this client (its death is one to show; the zone's memory of the dead and
    /// sleeping minions are not).
    seen_alive: bool,
    /// Its state is settled: rolled by us, or told by the zone's authority. Otherwise whoever
    /// runs the zone next still has to roll it.
    pub known: bool,
    /// Horizontal limits (zone edges minus a tile): enemies never wander out through exits.
    bounds: Option<(f32, f32)>,
    /// Authority: whether it has to be put back at its home.
    keep: keep::Keep,
}

#[godot_api]
impl EnemyNode {
    #[func]
    pub fn get_hp(&self) -> i32 {
        self.brain.hp
    }
}

fn ellipse(rx: f32, ry: f32, color: Color) -> Gd<Polygon2D> {
    let mut p = Polygon2D::new_alloc();
    let pts: PackedVector2Array = (0..20)
        .map(|i| {
            let a = i as f32 / 20.0 * std::f32::consts::TAU;
            Vector2::new(a.cos() * rx, a.sin() * ry)
        })
        .collect();
    p.set_polygon(&pts);
    p.set_color(color);
    p
}

/// Drawing of the beacon boss's beam, on every client from the replicated state.
struct BeamFx {
    /// The telegraph: a thin line, and the ground it is about to sweep.
    line: Gd<Line2D>,
    wedge: Gd<Polygon2D>,
    /// The beam: a wide soft layer, a bright one and a white core (additive).
    layers: [Gd<Line2D>; 3],
    flash: Option<SheetSprite>,
}

impl BeamFx {
    const WIDTHS: [f32; 3] = [30.0, 15.0, 5.0];

    fn new(parent: &mut Gd<Node2D>) -> Self {
        let add = super::lighting::additive_material();
        let mut wedge = Polygon2D::new_alloc();
        wedge.set_material(&add);
        wedge.set_z_index(3);
        wedge.set_visible(false);
        parent.add_child(&wedge);
        let mut mk = |w: f32| {
            let mut l = Line2D::new_alloc();
            l.set_width(w);
            l.set_material(&add);
            l.set_z_index(4);
            l.set_visible(false);
            parent.add_child(&l);
            l
        };
        let line = mk(1.5);
        let layers = Self::WIDTHS.map(&mut mk);
        let mut flash = SheetSprite::new(ENEMIES_MANIFEST, "falselight_beam_flash", "fly");
        if let Some(f) = &mut flash {
            if let Some(a) = f.def.animations.keys().next().cloned()
                && !f.has_anim("fly")
            {
                f.play(&a);
            }
            f.sprite.set_material(&add);
            f.sprite.set_z_index(4);
            f.sprite.set_visible(false);
            parent.add_child(&f.sprite);
        }
        Self {
            line,
            wedge,
            layers,
            flash,
        }
    }

    fn show(&mut self, b: Option<Beam>, feet: V2, clock: f32, dt: f32) {
        let live = b.is_some_and(|b| b.live);
        self.line.set_visible(b.is_some() && !live);
        self.wedge.set_visible(b.is_some() && !live);
        for l in &mut self.layers {
            l.set_visible(live);
        }
        if let Some(f) = &mut self.flash {
            f.sprite.set_visible(live);
        }
        let Some(b) = b else {
            return;
        };
        let rel = |p: V2| Vector2::new(p.x - feet.x, p.y - feet.y);
        let pts = PackedVector2Array::from([rel(b.origin), rel(b.end)].as_slice());
        if live {
            // It swells in, shimmers and thins out at the end of the sweep.
            let k = (b.progress * 12.0).min((1.0 - b.progress) * 8.0 + 0.25);
            let k = k.clamp(0.25, 1.0)
                * super::prefs::steady_fast(0.94 + 0.06 * (clock * 47.0).sin(), 1.0);
            let colors = [
                Color::from_rgba(0.72, 0.88, 0.29, 0.28),
                Color::from_rgba(0.9, 1.0, 0.5, 0.55),
                Color::from_rgba(1.0, 1.0, 0.9, 0.95),
            ];
            // Settings -> Access -> Outline: foes: the beam's edge takes the colour.
            let edge = super::prefs::outline_foes().rgb();
            let layers = self.layers.iter_mut().zip(Self::WIDTHS).zip(colors);
            for (i, ((l, w), c)) in layers.enumerate() {
                l.set_points(&pts);
                l.set_width(w * k);
                l.set_default_color(match edge {
                    Some(hex) if i == 0 => super::outline::rgb(hex).with_alpha(0.8),
                    _ => c,
                });
            }
            if let Some(f) = &mut self.flash {
                f.sprite.set_position(rel(b.end));
                f.advance(dt);
                if f.finished() {
                    let a = f.anim().to_owned();
                    f.play("");
                    f.play(&a);
                }
            }
        } else {
            self.line.set_points(&pts);
            // Blinks faster as it is about to burn.
            // (Calm: it only gets stronger and wider.)
            let blink = super::prefs::steady_fast(
                0.75 + 0.25 * (clock * (14.0 + 30.0 * b.progress)).sin(),
                0.9,
            );
            let a = (0.45 + 0.5 * b.progress) * blink;
            self.line
                .set_default_color(Color::from_rgba(1.0, 0.95, 0.55, a));
            self.line.set_width(1.0 + 1.5 * b.progress);
            self.wedge.set_polygon(&PackedVector2Array::from(
                [rel(b.origin), rel(b.end), rel(b.sweep_to)].as_slice(),
            ));
            self.wedge
                .set_color(Color::from_rgba(0.9, 1.0, 0.5, 0.05 + 0.08 * b.progress));
        }
    }
}

/// The sheet row to draw for `want`: itself, else the same pose of phase 1 (`beam_3` ->
/// `beam`), else whatever this sheet has for standing around.
fn anim_or_fallback(has: impl Fn(&str) -> bool, want: &'static str) -> &'static str {
    let base = want
        .strip_suffix("_2")
        .or_else(|| want.strip_suffix("_3"))
        .unwrap_or(want);
    [
        want, base, "idle", "hover", "cling", "drift", "swim", "disguise",
    ]
    .into_iter()
    .find(|a| has(a))
    .unwrap_or("idle")
}

pub fn elite_tint(e: Elite) -> Color {
    match e {
        Elite::None => Color::WHITE,
        Elite::Shielded => Color::from_rgba8(170, 215, 255, 255),
        Elite::Fast => Color::from_rgba8(255, 235, 140, 255),
        Elite::Volatile => Color::from_rgba8(255, 150, 120, 255),
        Elite::Smouldering => Color::from_rgba8(255, 190, 110, 255),
        Elite::Warding => Color::from_rgba8(200, 170, 255, 255),
    }
}

impl EnemyNode {
    pub fn setup(&mut self, id: EntityId, kind: u16, home: V2, info: SpawnInfo) {
        self.id = id;
        let def = enemy_def(kind);
        let mut brain = EnemyBrain::with_rules(def, home, info.level, rules::current());
        brain.forced_elite = info.forced_elite;
        brain.set_ceiling(info.ceiling);
        if info.summon_only {
            brain.make_summon_only();
        }
        if info.harm_pct > 0 {
            brain.harm_pct = info.harm_pct;
        }
        self.brain = brain;
        let size = self.brain.size();

        let mut shape = RectangleShape2D::new_gd();
        shape.set_size(gv(size));
        let mut col = CollisionShape2D::new_alloc();
        col.set_shape(&shape);
        col.set_position(Vector2::new(0.0, -size.y / 2.0));

        let mut visual = Node2D::new_alloc();
        // Elite aura behind the body.
        let mut aura = ellipse(
            size.x * 0.75,
            size.y * 0.7,
            Color::from_rgba(1.0, 1.0, 1.0, 0.0),
        );
        aura.set_position(Vector2::new(0.0, -size.y / 2.0));
        aura.set_visible(false);
        visual.add_child(&aura);
        self.sprite = SheetSprite::new(ENEMIES_MANIFEST, &def.sprite, "idle");
        if let Some(s) = &mut self.sprite {
            s.sprite
                .set_offset(Vector2::new(-def.sprite_feet[0], -def.sprite_feet[1]));
            visual.add_child(&s.sprite);
            self.glow = SheetSprite::new(ENEMIES_MANIFEST, &format!("{}_glow", def.sprite), "idle");
            if let Some(g) = &mut self.glow {
                g.sprite
                    .set_offset(Vector2::new(-def.sprite_feet[0], -def.sprite_feet[1]));
                visual.add_child(&g.sprite);
            }
            self.rim = SheetSprite::new(ENEMIES_MANIFEST, &def.sprite, "idle");
            if let Some(r) = &mut self.rim {
                r.sprite.set_visible(false);
                // Over other bodies: a wind-up has to read in a crowd.
                r.sprite.set_z_index(1);
                visual.add_child(&r.sprite);
            }
        } else {
            // Placeholder body (no sheet): a squat blob with an eye.
            let mut body = Polygon2D::new_alloc();
            body.set_polygon(&rect_points([-size.x / 2.0, -size.y, size.x, size.y]));
            body.set_color(Color::from_rgba8(150, 60, 70, 255));
            let mut eye = Polygon2D::new_alloc();
            eye.set_polygon(&rect_points([size.x / 2.0 - 6.0, -size.y + 3.0, 3.0, 3.0]));
            eye.set_color(Color::from_rgba8(250, 230, 120, 255));
            visual.add_child(&body);
            visual.add_child(&eye);
        }
        // One flash material for the whole visual (sprite or placeholder parts).
        let mut mat = flash_material();
        // Enemies take less of the readability lift than players: lanterns light them too, and
        // big bright bodies would wash out (see `hit_flash.gdshader`).
        mat.set_shader_parameter("self_lit", &0.3f32.to_variant());
        // A boss is large and struck without a pause by a whole party: all white it is a blank shape
        // and glares, so its outline and seams stay out of the flash. (A mini-boss as well.)
        if def.is_boss() || def.archetype == Archetype::Champion {
            mat.set_shader_parameter("keep_lines", &1.0f32.to_variant());
        }
        visual.set_material(&mat);
        inherit_material(&visual.clone().upcast());
        // Glow overlays (eyes, cores, rims) are emissive: they stay bright in the dark.
        if let Some(g) = &mut self.glow {
            g.sprite.set_use_parent_material(false);
            g.sprite.set_material(&super::lighting::unshaded_material());
        }
        if let Some(r) = &mut self.rim {
            let mut m = rim_material();
            let [w, h] = r.def.cell;
            m.set_shader_parameter("cell", &Vector2::new(w as f32, h as f32).to_variant());
            r.sprite.set_use_parent_material(false);
            r.sprite.set_material(&m);
            self.rim_mat = Some(m);
        }

        // Telegraph mark above the head, elite shield bubble.
        // Telegraphs and shields must read in any light.
        let warn = LoopSprite::new("warn_mark", "");
        if let Some(w) = &warn {
            let mut sp = w.sprite.clone();
            sp.set_visible(false);
            sp.set_material(&super::lighting::unshaded_material());
        }
        let mut shield = ellipse(
            size.x * 0.8 + 4.0,
            size.y * 0.75 + 4.0,
            Color::from_rgba8(130, 200, 255, 70),
        );
        shield.set_position(Vector2::new(0.0, -size.y / 2.0));
        shield.set_visible(false);
        shield.set_material(&super::lighting::unshaded_material());

        // Boss: ground warning sprite for the slam.
        if def.is_boss() {
            self.ground_warn = SheetSprite::new(ENEMIES_MANIFEST, "colossus_slam_fx", "telegraph");
            if let Some(g) = &mut self.ground_warn {
                g.sprite.set_visible(false);
                // Hot and wide: the warning has to read against any floor.
                g.sprite.set_modulate(Color::from_rgba(1.9, 1.0, 0.7, 1.0));
                g.sprite.set_scale(Vector2::new(1.25, 1.1));
                g.sprite.set_material(&super::lighting::unshaded_material());
            }
        }

        // Line attacks: a red line shows where the rake / hook / swoop / drop will go.
        let lined = matches!(
            def.archetype,
            Archetype::Skimmer | Archetype::Grappler | Archetype::Jetter | Archetype::Sniper
        ) || (def.is_boss() && def.ai.boss.style == "sough");
        if lined {
            let mut l = Line2D::new_alloc();
            l.set_width(2.0);
            l.set_default_color(Color::from_rgba8(255, 80, 60, 200));
            l.set_material(&super::lighting::unshaded_material());
            l.set_visible(false);
            l.set_z_index(3);
            self.aim_line = Some(l);
        }

        if def.is_boss() && def.ai.boss.style == "scales" {
            let tops = self.sprite.as_ref().map(line_tops).unwrap_or_default();
            let lines = [
                (4.0, [21, 15, 34]),
                (2.0, [220, 210, 196]),
                (2.0, [220, 210, 196]),
            ]
            .map(|(w, [r, g, b])| {
                let mut l = Line2D::new_alloc();
                l.set_width(w);
                l.set_default_color(Color::from_rgba8(r, g, b, 255));
                l.set_material(&super::lighting::soft_material());
                // (Behind the rock, so the ceiling hides where it ends.)
                l.set_z_as_relative(false);
                l.set_z_index(super::zone_view::z::TERRAIN - 1);
                l.set_visible(false);
                l
            });
            // (The last one bridges the outline that closes the drawn line at the top of its cell.)
            let mut lines = lines;
            lines[2].set_z_as_relative(true);
            lines[2].set_z_index(1);
            self.hung = Some((lines, tops));
        }

        // Marked spots: where a thudkin comes down, where a hole steps out.
        match def.archetype {
            Archetype::Leaper => {
                self.mark_loop = LoopSprite::new("landing_mark", "");
                if let Some(m) = &mut self.mark_loop {
                    m.sprite.set_material(&super::lighting::unshaded_material());
                    m.sprite.set_visible(false);
                    m.sprite.set_z_index(2);
                }
            }
            Archetype::Blinker => {
                self.mark = SheetSprite::new(ENEMIES_MANIFEST, "lacuna_ring", "ring");
                if let Some(m) = &mut self.mark {
                    m.sprite.set_material(&super::lighting::unshaded_material());
                    m.sprite.set_visible(false);
                    m.sprite.set_z_index(2);
                }
            }
            Archetype::Crusher => {
                let r = crate::logic::enemy_ai::projectile_def(def.ai.projectile)
                    .map_or(64.0, |p| p.size[0] / 2.0);
                let mut l = Line2D::new_alloc();
                l.set_width(1.0);
                l.set_closed(true);
                let pts: PackedVector2Array = (0..40)
                    .map(|i| {
                        let a = i as f32 / 40.0 * std::f32::consts::TAU;
                        Vector2::new(a.cos() * r, a.sin() * r - size.y / 2.0)
                    })
                    .collect();
                l.set_points(&pts);
                l.set_material(&super::lighting::unshaded_material());
                l.set_visible(false);
                l.set_z_index(3);
                self.reach_ring = Some(l);
            }
            _ => {}
        }

        // Health bar, shown for a few seconds after taking damage (bosses use the boss bar).
        let w = size.x.min(40.0) + 4.0;
        let mut bar_root = Node2D::new_alloc();
        bar_root.set_position(Vector2::new(-w / 2.0, -size.y - 7.0));
        let mut back = Polygon2D::new_alloc();
        back.set_polygon(&rect_points([-1.0, -1.0, w + 2.0, 4.0]));
        back.set_color(super::theme::alpha(super::theme::COL_PIT, 0.86));
        let mut fill = Polygon2D::new_alloc();
        fill.set_polygon(&rect_points([0.0, 0.0, w, 2.0]));
        fill.set_color(super::theme::COL_HP);
        bar_root.add_child(&back);
        bar_root.add_child(&fill);
        bar_root.set_visible(false);

        let mut base = self.base_mut();
        base.set_collision_layer(layers::ENEMIES);
        base.set_collision_mask(layers::WORLD);
        base.add_child(&col);
        base.add_child(&visual);
        base.add_child(&shield);
        if let Some(w) = &warn {
            base.add_child(&w.sprite);
        }
        base.add_child(&bar_root);
        base.set_global_position(gv(home));
        drop(base);
        if let Some(g) = &self.ground_warn {
            let mut s = g.sprite.clone();
            self.base_mut().add_child(&s);
            s.set_z_index(-1);
        }
        if let Some(l) = &self.aim_line {
            let l = l.clone();
            self.base_mut().add_child(&l);
        }
        if let Some((lines, _)) = &self.hung {
            for l in lines.clone() {
                self.base_mut().add_child(&l);
            }
        }
        let marks = [
            self.mark.as_ref().map(|m| m.sprite.clone().upcast()),
            self.mark_loop.as_ref().map(|m| m.sprite.clone().upcast()),
            self.reach_ring.as_ref().map(|l| l.clone().upcast()),
        ];
        for n in marks.into_iter().flatten() {
            let n: Gd<Node2D> = n;
            self.base_mut().add_child(&n);
        }
        if def.archetype == Archetype::Champion {
            let mut me = self.base().clone().upcast::<Node2D>();
            self.mini_fx = Some(super::mini_fx::MiniFx::new(&mut me, def.own()));
        }
        if def.is_rare() {
            let mut me = self.base().clone().upcast::<Node2D>();
            self.rare_fx = Some(super::rare_fx::RareFx::new(&mut me, id.0));
        }
        if def.is_boss() && def.ai.boss.style == "beacon" {
            let mut me = self.base().clone().upcast::<Node2D>();
            self.beam = Some(BeamFx::new(&mut me));
        }
        self.visual = Some(visual);
        self.flash_mat = Some(mat);
        self.bar_root = Some(bar_root);
        self.bar_fill = Some(fill);
        self.warn = warn;
        self.shield = Some(shield);
        self.aura = Some(aura);
        self.shape = Some(shape);
        self.col = Some(col);
        self.on_floor = true;
        if let Some(c) = info.ceiling {
            self.base_mut().set_global_position(gv(c));
        }
        self.refresh_elite_visual();
    }

    /// Keeps the enemy inside `[min_x, max_x]` (feet), treating the limits as walls.
    pub fn set_bounds(&mut self, min_x: f32, max_x: f32) {
        self.bounds = Some((min_x, max_x));
    }

    /// Authority: where it patrols / converges (world events steer their creatures).
    pub fn set_home(&mut self, home: V2) {
        self.brain.home = home;
    }

    pub fn brain(&self) -> &EnemyBrain {
        &self.brain
    }

    pub fn kind(&self) -> u16 {
        self.brain.def.id
    }

    /// Statuses to draw: the simulated set on the authority, the replicated mask elsewhere.
    pub fn status_mask(&self) -> u16 {
        if self.puppet_mode {
            self.shown_status
        } else {
            self.statuses.mask()
        }
    }

    /// The light a focus left on it: seconds left, and how much more (percent) the blow that
    /// strikes it out does.
    pub fn limned(&self) -> Option<(f32, i32)> {
        use crate::logic::kit::data::StatusKind;
        if !self.puppet_mode {
            return self
                .statuses
                .get(StatusKind::Limned)
                .map(|st| (st.secs, st.power));
        }
        let d = crate::logic::kit::kit().status_by_kind(StatusKind::Limned)?;
        let i = usize::from(d.num);
        (self.shown_status & (1 << d.num) != 0).then(|| {
            (
                f32::from(self.shown_status_secs[i]) / 10.0,
                i32::from(self.shown_status_power[i]),
            )
        })
    }

    pub fn kind_key(&self) -> &'static str {
        self.brain.def.key.as_str()
    }

    pub fn is_boss(&self) -> bool {
        self.brain.def.is_boss()
    }

    pub fn alive(&self) -> bool {
        self.brain.alive()
    }

    pub fn hp(&self) -> i32 {
        self.brain.hp
    }

    pub fn max_hp(&self) -> i32 {
        self.brain.max_hp
    }

    /// The zone's rules have changed under it: its harm and what its health is worked out from follow; the
    /// health it has stays until the next scaling.
    pub fn heed_rules(&mut self) {
        self.brain.rules = rules::current();
    }

    /// Unscaled max HP (kind x level x elite); callers apply player-count scaling.
    pub fn base_max_hp(&self) -> i32 {
        self.brain.base_max_hp()
    }

    pub fn aggro(&self) -> bool {
        self.brain.aggro
    }

    /// Alive, near `at` and after someone (whom it hunts is only known where it is simulated;
    /// elsewhere: close enough to notice `at`).
    pub fn threatens(&self, at: V2) -> bool {
        let d = (self.feet() - at).length();
        self.alive()
            // (A mini-boss lets everyone be until it is struck.)
            && !champion::asleep(&self.brain)
            && if self.puppet_mode {
                d < self.brain.def.aggro
            } else {
                self.brain.aggro && d < 260.0
            }
    }

    pub fn elite(&self) -> Elite {
        self.brain.elite
    }

    pub fn feet(&self) -> V2 {
        lv(self.base().get_global_position())
    }

    pub fn center(&self) -> V2 {
        self.feet() - V2::new(0.0, self.brain.size().y / 2.0)
    }

    pub fn body_color(&self) -> Color {
        match self.brain.def.archetype {
            Archetype::Flyer => Color::from_rgba8(110, 200, 210, 255),
            Archetype::Turret => Color::from_rgba8(170, 80, 150, 255),
            Archetype::Brute => Color::from_rgba8(120, 95, 80, 255),
            Archetype::Dropper => Color::from_rgba8(80, 200, 210, 255),
            Archetype::Boss => Color::from_rgba8(255, 190, 90, 255),
            Archetype::Crawler => Color::from_rgba8(150, 60, 70, 255),
            Archetype::Guard => Color::from_rgba8(150, 140, 150, 255),
            Archetype::Burrower => Color::from_rgba8(200, 110, 60, 255),
            Archetype::Lobber => Color::from_rgba8(210, 120, 70, 255),
            Archetype::Swarm => Color::from_rgba8(255, 200, 90, 255),
            Archetype::Skimmer => Color::from_rgba8(200, 225, 230, 255),
            Archetype::Grappler => Color::from_rgba8(120, 150, 140, 255),
            Archetype::Warden => Color::from_rgba8(190, 185, 170, 255),
            Archetype::Summoner => Color::from_rgba8(150, 200, 190, 255),
            Archetype::Ambusher => Color::from_rgba8(90, 167, 138, 255),
            Archetype::Roller => Color::from_rgba8(239, 226, 196, 255),
            Archetype::Pulser => Color::from_rgba8(230, 255, 128, 255),
            Archetype::Jetter => Color::from_rgba8(132, 88, 164, 255),
            Archetype::Duelist => Color::from_rgba8(110, 160, 150, 255),
            Archetype::Mender => Color::from_rgba8(255, 220, 200, 255),
            Archetype::Leaper => Color::from_rgba8(120, 122, 150, 255),
            Archetype::Sniper => Color::from_rgba8(240, 232, 190, 255),
            Archetype::Blinker => Color::from_rgba8(176, 150, 230, 255),
            Archetype::Bearer => Color::from_rgba8(150, 90, 130, 255),
            Archetype::Crusher => Color::from_rgba8(100, 104, 130, 255),
            Archetype::Splicer => Color::from_rgba8(160, 36, 52, 255),
            Archetype::Champion => Color::from_rgba8(230, 170, 90, 255),
            Archetype::Rare => Color::from_rgba8(255, 226, 140, 255),
        }
    }

    pub fn hurtbox(&self) -> Rect {
        self.brain.hurt_rect(self.feet())
    }

    /// The part of the body that hurts on touch.
    pub fn contact_box(&self) -> Rect {
        self.brain.contact_rect(self.feet())
    }

    /// A live melee strike (oar, claw, snapping neck): box, damage, knockback multiplier.
    pub fn strike(&self) -> Option<(Rect, i32, f32)> {
        self.brain.strike(self.feet())
    }

    /// A mini-boss's live burst all round: middle, radius, damage, knockback multiplier.
    pub fn burst(&self) -> Option<(V2, f32, i32, f32)> {
        let d = self.brain.def;
        champion::burst(&self.brain, self.feet())
            .map(|(c, r)| (c, r, self.brain.scale_damage(d.attack), d.knockback))
    }

    /// The Falselight's beam as this client sees it.
    pub fn beam(&self) -> Option<Beam> {
        beacon::beam(&self.brain, self.feet())
    }

    /// The open weak spot (the Counterpoise's eye): its box and what a slash and a
    /// shot on it are worth, percent.
    pub fn weak_spot(&self) -> Option<(Rect, [i32; 2])> {
        self.brain.weak_spot(self.feet())
    }

    /// Any client: a splicer's line holds on it (from the splicers' replicated state).
    pub fn set_tied(&mut self, tied: bool) {
        self.brain.tied = tied;
    }

    /// Any client: a Warding elite covers it, or no longer.
    pub fn set_warded(&mut self, on: bool) {
        self.brain.warded = on;
    }

    /// The sound of what it just did, since the last call (any client).
    pub fn take_changed(&mut self) -> Option<&'static str> {
        self.changed.take()
    }

    /// An attack that went live since the last call (any client).
    pub fn take_started(&mut self) -> Option<AttackId> {
        self.started.take()
    }

    /// Authority: a choir's chord. Returns the HP it got back.
    pub fn heal(&mut self, pct: u8) -> i32 {
        let gain = self.brain.heal(pct);
        if gain > 0 {
            self.bar_t = 3.0;
            self.refresh_bar();
        }
        gain
    }

    /// Contact damage (level + elite applied; callers scale it for the player count) and its
    /// knockback multiplier, if touching it hurts right now.
    pub fn contact_damage(&self) -> Option<(i32, f32)> {
        self.brain.contact_damage()
    }

    /// Damage of one of its projectiles (level + elite applied).
    pub fn projectile_damage(&self, base: i32) -> i32 {
        self.brain.scale_damage(base)
    }

    pub fn xp(&self) -> u32 {
        self.brain.def.xp
    }

    pub fn loot_rolls(&self) -> u32 {
        self.brain.def.loot_rolls
    }

    pub fn kind_level(&self) -> u16 {
        self.brain.level
    }

    /// Authority: changes max HP (player-count scaling), keeping the HP fraction.
    pub fn rescale(&mut self, new_max: i32) {
        self.brain.rescale(new_max);
        self.refresh_bar();
    }

    /// Puppet: max HP used for the health bar (HP itself comes from the authority).
    pub fn set_display_max(&mut self, max: i32) {
        self.brain.max_hp = max.max(1);
        self.refresh_bar();
    }

    /// Authority: sets the elite modifier (on spawn/respawn). Returns true if it changed.
    pub fn set_elite(&mut self, e: Elite) -> bool {
        let changed = self.brain.set_elite(e);
        if changed {
            self.refresh_elite_visual();
        }
        changed
    }

    /// Authority only: apply a hit. `shooter`: where the attacker stands and with what, if
    /// they wield a ranged weapon. Returns the outcome and the damage it was worth (less behind a guard).
    pub fn take_hit(
        &mut self,
        damage: i32,
        knockback: V2,
        shooter: Option<(V2, crate::logic::stats::WeaponClass)>,
    ) -> (HitResult, i32) {
        let feet = self.feet();
        // On its way to a far shooter: arrows don't push it back.
        let steady =
            self.brain.roused() && shooter.is_some_and(|(p, _)| self.brain.far_from(feet, p));
        let (r, damage) = match shooter {
            Some((from, class)) => {
                self.brain.blow_pct = crate::logic::ranged::ranged(class).map_or_else(
                    || crate::logic::magic::magic(class).map_or(100, |d| d.focus.stagger_pct),
                    |d| d.stagger_pct,
                );
                let worth = self.brain.shot_damage(damage, feet, from);
                let worth = self.brain.worth(worth, knockback);
                (self.brain.take_shot(damage, knockback, feet, from), worth)
            }
            None => {
                // (What a splicer's line or a mini-boss's shell takes off it, as it stands now.)
                let worth = self.brain.worth(damage, knockback);
                (self.brain.take_hit_from(damage, knockback), worth)
            }
        };

        if matches!(
            r,
            HitResult::Damaged | HitResult::Killed | HitResult::Shielded
        ) {
            let def = self.brain.def;
            let k = if def.is_boss()
                || def.archetype == Archetype::Champion
                || self.brain.hanging()
                || def.archetype == crate::logic::enemy_ai::Archetype::Ambusher
            {
                0.0
            } else if def.poise || steady {
                0.25
            } else {
                1.0
            };
            self.knockback = knockback * k;
            self.keep.touched();
            self.bar_t = 3.0;
            self.refresh_bar();
        }
        (r, damage)
    }

    /// Authority: it was called by a foe someone shoots at from afar.
    pub fn rouse(&mut self) {
        self.brain.rouse();
    }

    /// Authority: somebody struck one of its shots (its key) out of the air.
    pub fn shot_struck(&mut self, key: &str) {
        champion::struck(&mut self.brain, key);
    }

    /// Authority: where its shots still lie (x, seconds left), from what is really there.
    pub fn set_spots(&mut self, spots: Vec<V2>) {
        self.brain.mini.spots = spots;
    }

    /// Drains the brain's pending events (hits can cause cues: stagger, phase change).
    pub fn take_events(&mut self) -> Vec<BrainEvent> {
        std::mem::take(&mut self.brain.events)
    }

    /// Any client: the authority's verdict on a hit (reliable). Returns true if it died now.
    pub fn apply_resolved(&mut self, now: f64, hp: i32, max_hp: i32, killed: bool) -> bool {
        let was_alive = self.brain.alive();
        self.hp_lock_until = now + HP_LOCK;
        self.brain.max_hp = max_hp.max(1);
        if killed || hp <= 0 {
            self.brain.mark_dead();
        } else {
            self.brain.hp = hp;
        }
        self.bar_t = 3.0;
        self.refresh_bar();
        was_alive && !self.brain.alive()
    }

    /// Any client: instant local feedback.
    pub fn flash(&mut self) {
        self.brain.flash();
    }

    /// Hit-stop: hold this enemy for `secs` (simulation on the authority, display elsewhere).
    pub fn freeze(&mut self, secs: f32) {
        self.stop.add(secs);
    }

    /// A wind-up shows on it right now.
    pub fn winding_up(&self) -> bool {
        self.brain.alive() && (self.telegraph_t > 0.0 || self.brain.winding_up())
    }

    /// Puppet: show the attack telegraph (from `EnemyTelegraph`).
    pub fn telegraph(&mut self, secs: f32) {
        self.telegraph_t = secs;
        self.telegraph_len = secs.max(0.01);
    }

    /// Zone memory: a dead enemy's remaining countdown (if its kind has one).
    pub fn set_respawn_in(&mut self, secs: f32) {
        self.brain.set_respawn_in(secs);
    }

    /// Someone rested: a dead regular enemy is called back (true if so).
    pub fn rest(&mut self) -> bool {
        self.brain.rest()
    }

    /// Authority: a dead regular enemy returns on the next tick (true if it does).
    pub fn return_now(&mut self) -> bool {
        self.brain.return_now()
    }

    /// Authority, picking a zone up from memory: whole and back in its place, as if nothing had been.
    pub fn start_over(&mut self, max_hp: i32) {
        self.brain.start_over(max_hp);
        self.statuses = Default::default();
        self.shown_status = 0;
        self.knockback = V2::ZERO;
        let home = self.brain.home;
        self.interp = InterpBuffer::default();
        let mut base = self.base_mut();
        base.set_global_position(gv(home));
        base.set_velocity(Vector2::ZERO);
        drop(base);
        self.refresh_bar();
    }

    /// Zone memory: a boss everyone left mid-fight goes home (`EnemyBrain::left_alone`).
    pub fn left_alone(&mut self, empty_secs: f32) -> bool {
        let over = self.brain.left_alone(empty_secs);
        if over {
            let home = self.brain.home;
            self.base_mut().set_position(gv(home));
            self.refresh_bar();
        }
        over
    }

    /// Developer tools (authority): the next hit lands.
    pub fn expose(&mut self) {
        self.brain.expose();
    }

    /// Developer tools (authority): a boss just before phase `n`: the next hit starts it.
    pub fn before_phase(&mut self, n: u8) {
        self.brain.before_phase(n);
    }

    /// Authority: silently remove a boss minion.
    pub fn despawn(&mut self) {
        self.brain.despawn();
        self.refresh_bar();
    }

    /// Authority: wake a dormant boss minion at `pos`.
    pub fn activate(&mut self, pos: V2) {
        self.brain.activate(pos);
        let mut base = self.base_mut();
        base.set_global_position(gv(pos));
        base.set_velocity(Vector2::ZERO);
    }

    /// Stands at `pos` from now on, as it is (a remembered place).
    pub fn stand_at(&mut self, pos: V2) {
        let mut base = self.base_mut();
        base.set_global_position(gv(pos));
        base.set_velocity(Vector2::ZERO);
    }

    /// Authority: factor on the wind-ups that start from now on (assist option).
    pub fn set_windups(&mut self, mul: f32) {
        self.brain.windup_mul = mul;
    }

    /// Authority: AI + physics.
    pub fn simulate(
        &mut self,
        dt: f32,
        targets: &[V2],
        airborne: &[bool],
        around: &Around,
        players: u32,
    ) -> EnemyTick {
        let mut out = EnemyTick::default();
        self.puppet_mode = false;
        if self.stop.tick(dt) {
            self.brain.tick_cosmetic(dt);
            self.refresh_visual(dt);
            return out;
        }
        let was_alive = self.brain.alive();
        let pos = self.feet();
        let mut vel = lv(self.base().get_velocity());
        let ledge = self.on_floor && self.brain.alive() && self.ledge_ahead();
        let sense = Sense {
            dt,
            pos,
            vel,
            on_floor: self.on_floor,
            wall: self.wall,
            on_ceiling: self.on_ceiling,
            ledge,
            targets,
            players,
            airborne,
            partner: around.partner,
            wounded: around.wounded,
            allies: around.allies,
            footing: around.footing,
            hazards: around.hazards,
            water: around.water,
        };
        if let Some(why) = around
            .bounds
            .and_then(|z| self.keep.tick(&self.brain, &z, &sense))
        {
            godot_print!(
                "[foe] e={} brought home from ({:.0},{:.0}): {why:?}",
                self.id.0,
                pos.x,
                pos.y
            );
            let mut to = self.brain.home;
            if let Some(z) = around.bounds {
                // (One made over a shaft gets the floor beside it for a home.)
                to = z.settle(to, self.brain.size(), self.brain.def.flies());
                self.brain.home = to;
                to = z.way_back(&self.brain, targets).unwrap_or(to);
            }
            self.brain.brought_home();
            self.knockback = V2::ZERO;
            self.wall = 0;
            self.stand_at(to);
            out.returned = true;
            self.refresh_visual(dt);
            return out;
        }
        let drive = self.brain.tick(&sense);
        out.events = std::mem::take(&mut self.brain.events);
        if out.events.contains(&BrainEvent::Respawned) {
            out.respawned = true;
            self.bar_t = 0.0;
            vel = V2::ZERO;
        }
        if let Some(p) = drive.snap {
            self.base_mut().set_global_position(gv(p));
            if !out.respawned {
                vel = V2::ZERO;
            }
        }
        for e in &out.events {
            if let BrainEvent::Telegraph { secs, .. } = e {
                self.telegraph(*secs);
            }
        }
        out.died = was_alive && !self.brain.alive();
        if self.brain.alive() {
            vel.x = drive.vx;
            if let Some(vy) = drive.vy {
                vel.y = vy;
            }
            let struck = self.knockback != V2::ZERO;
            let legs = self.keep.legs(drive.vy, self.on_floor, struck);
            if struck {
                vel = self.knockback;
                self.knockback = V2::ZERO;
            }
            if drive.gravity {
                vel.y = (vel.y + GRAVITY * dt).min(400.0);
                if let Some(z) = &around.bounds {
                    let step = self.base().get_physics_process_delta_time() as f32;
                    let size = self.brain.size();
                    if let Some(vx) = keep::brink(z, pos, vel, size, legs, step) {
                        vel.x = vx;
                    }
                }
            }
            let mut base = self.base_mut();
            base.set_velocity(gv(vel));
            base.move_and_slide();
            let wall = if base.is_on_wall() {
                if base.get_wall_normal().x > 0.0 {
                    -1
                } else {
                    1
                }
            } else {
                0
            };
            let (floor, ceiling) = (base.is_on_floor(), base.is_on_ceiling());
            drop(base);
            let mut wall = wall;
            if let Some((lo, hi)) = self.bounds {
                let half = self.brain.size().x / 2.0;
                let mut p = self.feet();
                if p.x - half < lo || p.x + half > hi {
                    wall = if p.x - half < lo { -1 } else { 1 };
                    p.x = between(p.x, lo + half, (hi - half).max(lo + half));
                    let mut base = self.base_mut();
                    base.set_global_position(gv(p));
                    let v = base.get_velocity();
                    base.set_velocity(Vector2::new(0.0, v.y));
                }
            }
            // What flies doesn't leave through an exit in the floor or the ceiling either. (Bosses and
            // mini-bosses have moves of their own up there.)
            let mut ceiling = ceiling;
            let big = self.brain.def.is_boss() || self.brain.def.archetype == Archetype::Champion;
            if let Some(z) = around.bounds.filter(|_| !drive.gravity && !big) {
                let mut p = self.feet();
                let y = between(p.y, self.brain.size().y, z.height);
                if y != p.y {
                    ceiling |= y > p.y;
                    p.y = y;
                    let mut base = self.base_mut();
                    base.set_global_position(gv(p));
                    let v = base.get_velocity();
                    base.set_velocity(Vector2::new(v.x, 0.0));
                }
            }
            self.wall = wall;
            self.on_floor = floor;
            self.on_ceiling = ceiling;
        } else if self.seen_alive && !self.on_floor {
            self.drop_body(vel.y, dt);
        }
        self.refresh_visual(dt);
        out
    }

    /// Killed in the air: the body drops while its death row plays.
    fn drop_body(&mut self, vy: f32, dt: f32) {
        let mut base = self.base_mut();
        base.set_velocity(Vector2::new(0.0, (vy + GRAVITY * dt).clamp(0.0, 400.0)));
        base.move_and_slide();
        let floor = base.is_on_floor();
        drop(base);
        self.on_floor = floor;
    }

    /// No floor just in front of the feet (a ledge or a pit), probed with a short test move.
    fn ledge_ahead(&mut self) -> bool {
        let half = self.brain.size().x / 2.0;
        let facing = f32::from(self.brain.facing);
        let mut base = self.base_mut();
        let mut xf = base.get_global_transform();
        xf.origin += Vector2::new(facing * (half + 3.0), -2.0);
        !base.test_move(xf, Vector2::new(0.0, 10.0))
    }

    /// Non-authority: follow replicated state.
    pub fn puppet(&mut self, now: f64, dt: f32) {
        self.brain.tick_puppet(dt);
        self.puppet_mode = true;
        if self.stop.tick(dt) {
            self.refresh_visual(dt);
            return;
        }
        if self.brain.alive() || !self.seen_alive {
            if let Some(p) = self.interp.sample(now) {
                self.base_mut().set_global_position(gv(p));
            }
            self.on_floor = false;
        } else if !self.on_floor {
            // The dead come only with every full snapshot: the body falls here by itself.
            let vy = self.base().get_velocity().y;
            self.drop_body(vy, dt);
        }
        self.refresh_visual(dt);
    }

    /// Applies an authority snapshot. Reports deaths/respawns seen through snapshots.
    pub fn apply_state(&mut self, now: f64, s: &EntityState) -> EnemyTick {
        let mut out = EnemyTick::default();
        let pos = V2::from_arr(s.pos);
        let was_dead = !self.brain.alive();
        self.known = true;
        if self.brain.set_elite(Elite::from_u8(s.elite)) {
            self.refresh_elite_visual();
        }
        self.brain.shield = s.shield;
        self.shown_status = s.status;
        self.shown_status_secs = s.status_secs;
        self.shown_status_power = s.status_power;
        if s.max_hp > 0 {
            self.brain.max_hp = s.max_hp;
        }
        if now >= self.hp_lock_until {
            if s.hp <= 0 {
                if !was_dead {
                    self.brain.mark_dead();
                    out.died = true;
                }
                // The authority's countdown, if any, and whether a rest called it back (zone
                // memory / hand-over).
                // (A regular enemy without `--respawn` or a room's timer has none, whatever an
                // older client says.)
                if s.ai.t >= 0.0 && self.brain.respawn_secs().is_finite() {
                    self.brain.set_respawn_in(s.ai.t);
                }
                self.brain.set_rested(&s.ai);
            } else {
                if was_dead {
                    out.respawned = true;
                    self.bar_t = 0.0;
                }
                self.brain.hp = s.hp;
            }
        }
        if self.brain.alive() {
            let was_windup = self.brain.winding_up();
            self.brain.restore(&s.ai);
            if self.brain.winding_up() && !was_windup && self.telegraph_t <= 0.0 {
                // Missed the telegraph event (late joiner): show the rest of it.
                self.telegraph(self.brain.t);
            }
        }
        self.brain.facing = s.facing;
        self.snap_anim = s.anim;
        // Teleports (respawn, dropper snapping to its ceiling, boss reset) don't interpolate.
        let leap = self.interp.sample(now).map_or(0.0, |p| (p - pos).length());
        let jump = leap > 48.0;
        // (Its authority put it back: it is calm, at home, and came a long way at once.)
        out.returned = !out.respawned
            && self.brain.alive()
            && self.brain.is_ordinary()
            && leap > 96.0
            && matches!(self.brain.mode, Mode::Idle | Mode::Prowl)
            && (pos - self.brain.home).length() < 200.0;
        if out.respawned || self.interp.is_empty() || jump {
            self.interp.reset(now, pos);
        } else {
            self.interp.push(now, pos, V2::from_arr(s.vel));
        }
        // Keep velocity so a future authority migration continues smoothly.
        self.base_mut()
            .set_velocity(Vector2::new(s.vel[0], s.vel[1]));
        self.refresh_bar();
        out
    }

    pub fn state(&self) -> EntityState {
        let vel = lv(self.base().get_velocity());
        let (status_secs, status_power) = self.statuses.wire();
        EntityState {
            id: self.id,
            kind: self.brain.def.id,
            pos: self.feet().arr(),
            vel: vel.arr(),
            facing: self.brain.facing,
            hp: self.brain.hp,
            anim: self.brain.anim(vel.x),
            max_hp: self.brain.max_hp,
            ai: self.brain.wire(),
            elite: self.brain.elite as u8,
            shield: self.brain.shield,
            status: self.statuses.mask(),
            status_secs,
            status_power,
            aggro: self.brain.aggro,
        }
    }

    /// Called when this client becomes the authority, so simulation starts from what we see:
    /// the displayed position, the last replicated velocity, HP, AI state and respawn countdown.
    pub fn take_over(&mut self) {
        self.interp = InterpBuffer::default();
        self.keep = keep::Keep::default();
        // (From here on `statuses` is the truth, for the hits replayed before the first tick too.)
        self.puppet_mode = false;
        // Statuses continue with their replicated durations and strengths (protocol v9);
        // anything without a duration gets a short tail at a nominal strength.
        let dot = (self.brain.max_hp / 60).max(1);
        self.statuses = crate::logic::kit::status::StatusSet::from_wire(
            self.shown_status,
            &self.shown_status_secs,
            &self.shown_status_power,
            1.0,
            dot,
        );
    }

    fn refresh_elite_visual(&mut self) {
        let e = self.brain.elite;
        self.shown_elite = e;
        let size = self.brain.size();
        if let Some(s) = &mut self.shape {
            s.set_size(gv(size));
        }
        if let Some(c) = &mut self.col {
            c.set_position(Vector2::new(0.0, -size.y / 2.0));
        }
        if let Some(a) = &mut self.aura {
            a.set_visible(e.is_elite());
            let tint = elite_tint(e);
            a.set_color(Color::from_rgba(tint.r, tint.g, tint.b, 0.28));
            a.set_position(Vector2::new(0.0, -size.y / 2.0));
        }
        if let Some(s) = &mut self.sprite {
            s.sprite.set_modulate(elite_tint(e));
        }
        // Which kind, in a word over the health bar: tints alone look the same to many eyes.
        if let Some(b) = &mut self.bar_root {
            let mut l = self.elite_word.take().unwrap_or_else(|| {
                let mut l = godot::classes::Label::new_alloc();
                super::theme::apply(&mut l);
                super::theme::world_text_backing(&mut l);
                l.add_theme_font_size_override("font_size", super::theme::FONT_SMALL);
                l.set_material(&super::lighting::unshaded_material());
                l.set_visible(false);
                b.add_child(&l);
                l
            });
            l.set_text(e.label());
            l.reset_size();
            let w = size.x.min(40.0) + 4.0;
            let x = ((w - l.get_size().x) / 2.0).round();
            l.set_position(Vector2::new(x, -11.0));
            self.elite_word = Some(l);
        }
        if let Some(b) = &mut self.bar_root {
            let w = size.x.min(40.0) + 4.0;
            b.set_position(Vector2::new(
                -w / 2.0,
                -size.y * self.brain.visual_scale() - 7.0,
            ));
        }
    }

    fn refresh_bar(&mut self) {
        let frac = (self.brain.hp as f32 / self.brain.max_hp.max(1) as f32).clamp(0.0, 1.0);
        if let Some(f) = &mut self.bar_fill {
            f.set_scale(Vector2::new(frac.max(0.001), 1.0));
        }
    }

    /// Shows or hides the health bar and the elite's word over it.
    fn show_bar(&mut self) {
        use super::prefs;
        // Elites always, and by name, for whoever chose colours, contrast or an outline to tell
        // foes apart by; for everybody else the bar of a foe just hit, without a word.
        let named = self.shown_elite.is_elite()
            && (prefs::colorblind()
                || prefs::high_contrast()
                || prefs::outline_foes() != Outline::Off);
        // (A burrower under the floor is only an ash trail, its sheet's `burrow` row.)
        let show = (self.bar_t > 0.0 || named)
            && self.brain.alive()
            && !self.brain.untouchable()
            // (Theirs stand at the foot of the screen.)
            && !self.brain.def.is_boss()
            && !self.brain.def.is_mini();
        if self.bar_shown == (show, named) {
            return;
        }
        self.bar_shown = (show, named);
        if let Some(b) = &mut self.bar_root {
            b.set_visible(show);
        }
        if let Some(l) = &mut self.elite_word {
            l.set_visible(named);
            if show && named {
                godot_print!("[look] elite named: e={}", self.id.0);
            }
        }
    }

    fn refresh_visual(&mut self, dt: f32) {
        self.clock += dt;
        let live = (self.brain.alive() && self.brain.mode == Mode::Attack).then_some(self.brain.n);
        if live != self.was_live {
            self.was_live = live;
            self.started = live.or(self.started);
        }
        self.changed = cues::sound(self.was_look, &self.brain).or(self.changed);
        self.was_look = cues::Look::of(&self.brain);
        self.telegraph_t = (self.telegraph_t - dt).max(0.0);
        self.bar_t = (self.bar_t - dt).max(0.0);
        self.show_bar();
        let vel = lv(self.base().get_velocity());
        let alive = self.brain.alive();
        let def = self.brain.def;
        self.dead_t = if alive { 0.0 } else { self.dead_t + dt };
        // The death row plays out under the death burst (a boss lies there a moment longer);
        // nothing touches the body any more: only the picture stays.
        // (A rare foe that got away leaves no body.)
        let gone = rare::gone(&self.brain);
        self.seen_alive |= alive && (!self.puppet_mode || !self.interp.is_empty());
        self.seen_alive &= !gone;
        // (when it starts to fade, when it is gone)
        let (death_fade, death_end) = self
            .sprite
            .as_ref()
            .and_then(|s| s.def.animations.get("death"))
            .map_or((f32::MAX, 0.0), |a| {
                let row = a.frames as f32 / a.fps.max(1.0);
                if def.is_boss() {
                    let hold = row.max(BOSS_DEATH_HOLD);
                    (hold, hold + BOSS_DEATH_FADE)
                } else {
                    (f32::MAX, row + DEATH_HOLD)
                }
            });
        let death_shown = !alive && self.seen_alive && self.dead_t < death_end;
        self.seen_alive &= alive || death_shown;
        let hurt_snap = alive
            && self.puppet_mode
            && self.snap_anim == AnimState::Hurt
            && self.brain.mode != Mode::Stunned
            && !def.is_boss();
        let hanging = alive && self.brain.hanging();
        if let Some(a) = &mut self.aura {
            a.set_visible(alive && self.shown_elite.is_elite());
        }
        if let Some(s) = &mut self.sprite {
            let want = if hurt_snap {
                "hurt"
            } else {
                self.brain.sprite_anim(vel)
            };
            let anim = anim_or_fallback(|a| s.has_anim(a), want);
            let clip = if anim == want && !hurt_snap {
                pose::clip(&self.brain)
            } else {
                Clip::Row
            };
            s.play_clip(anim, clip);
            s.advance(dt);
            let feet = if hanging {
                def.sprite_feet_hanging.unwrap_or(def.sprite_feet)
            } else {
                def.sprite_feet
            };
            s.sprite.set_offset(Vector2::new(-feet[0], -feet[1]));
            // Hidden on the ceiling: a darker body; the rim glow (below) still reads.
            s.sprite.set_self_modulate(if hanging {
                Color::from_rgba(0.7, 0.75, 0.85, 1.0)
            } else {
                Color::WHITE
            });
            if let Some(g) = &mut self.glow {
                g.play_clip(anim, clip);
                g.advance(dt);
                g.sprite.set_offset(Vector2::new(-feet[0], -feet[1]));
                // Hiding on the ceiling: a slow pulse; otherwise a steady rim.
                let a = if hanging {
                    super::prefs::steady(0.75 + 0.25 * (self.clock * 2.2).sin().abs(), 0.9)
                } else {
                    0.6
                };
                g.sprite.set_modulate(Color::from_rgba(1.0, 1.0, 1.0, a));
            }
            if let Some(r) = &mut self.rim {
                r.sprite.set_frame(s.sprite.get_frame());
                r.sprite.set_offset(Vector2::new(-feet[0], -feet[1]));
            }
            if !self.brain.winding_up() {
                self.logged_pose = None;
            } else if self.logged_pose != Some((want, clip)) {
                self.logged_pose = Some((want, clip));
                godot_print!(
                    "[pose] e={} k={} {} {}: row {anim} {clip:?}",
                    self.id.0,
                    def.key,
                    if self.puppet_mode {
                        "puppet"
                    } else {
                        "authority"
                    },
                    self.brain.n.name()
                );
            }
        }
        let facing = f32::from(self.brain.facing);
        let flashing = self.brain.flashing();
        let telegraph = alive && (self.telegraph_t > 0.0 || self.brain.winding_up());
        let attacking = alive && self.brain.mode == Mode::Attack && !self.stop.active();
        // Squash while winding up, stretch while attacking (not for the big ones).
        let squashy = matches!(def.archetype, Archetype::Crawler | Archetype::Dropper);
        let (sx, sy) = if !squashy {
            (1.0, 1.0)
        } else if telegraph {
            (1.15, 0.85)
        } else if attacking {
            (1.2, 0.9)
        } else {
            (1.0, 1.0)
        };
        let scale = self.brain.visual_scale();
        // A charged-up shiver during telegraphs (everyone reads it, even off-colour).
        let shake = if telegraph {
            super::prefs::still((self.telegraph_t * 60.0).sin().round(), 0.0)
        } else {
            0.0
        };
        if let Some(v) = &mut self.visual {
            v.set_visible(alive && !gone || death_shown);
            let faded = ((self.dead_t - death_fade) / BOSS_DEATH_FADE).clamp(0.0, 1.0);
            v.set_modulate(Color::from_rgba(1.0, 1.0, 1.0, 1.0 - faded));
            let p = champion::posture(&self.brain);
            let side = if p.side == 0 { facing } else { p.side.into() };
            // (Head down on the ceiling: turned over within its hurtbox.)
            let (flip, up) = if p.turned {
                (-1.0, -self.brain.size().y)
            } else {
                (1.0, 0.0)
            };
            v.set_scale(Vector2::new(side * sx * scale, sy * scale * flip));
            v.set_position(Vector2::new(shake, up));
            v.set_rotation(p.tilt);
        }
        if let Some(w) = &mut self.warn {
            w.sprite.set_visible(telegraph);
            if telegraph {
                // Over what is drawn, not over the hurtbox: raised fists, wings and lines go higher.
                let [x, y] = self.brain.warn_at();
                let top = if hanging { 12.0 } else { y * scale - 11.0 };
                w.sprite
                    .set_position(Vector2::new((x * facing * scale).round(), top.round()));
                w.advance(dt);
            }
        }
        if let Some(sh) = &mut self.shield {
            let ward = self.brain.linked() || self.brain.guarding();
            let tied = self.brain.tied;
            sh.set_visible(alive && (self.brain.shield > 0 || ward || tied));
            if self.brain.shield > 0 {
                let a = 0.18 + 0.06 * (self.brain.shield as f32);
                sh.set_color(Color::from_rgba(0.55, 0.8, 1.0, a.min(0.45)));
            } else if tied && !ward {
                // Behind a splicer's thread: an oxblood haze.
                let a = super::prefs::steady(0.1 + 0.05 * (self.clock * 3.0).sin().abs(), 0.14);
                sh.set_color(Color::from_rgba(0.75, 0.16, 0.24, a));
            } else {
                // Linked wardens, and foes in cover from far shots: a pale ward, breathing.
                let a = super::prefs::steady(0.16 + 0.08 * (self.clock * 3.0).sin().abs(), 0.22);
                sh.set_color(Color::from_rgba(0.7, 1.0, 0.92, a));
            }
        }
        if let Some((lines, tops)) = &mut self.hung {
            let frame = self.sprite.as_ref().map_or(0, |s| s.sprite.get_frame());
            let top = tops
                .get(frame as usize)
                .copied()
                .flatten()
                .filter(|_| alive);
            // It hangs from one point over its feet: a leaning pose leans the line, not the ceiling.
            let up = Vector2::new(0.0, -620.0);
            for (n, l) in lines.iter_mut().enumerate() {
                l.set_visible(top.is_some());
                if let Some(x) = top {
                    let at = Vector2::new(x * facing + shake, -157.0);
                    let to = if n == 2 { at.lerp(up, 0.02) } else { up };
                    let from = if n == 2 {
                        at + Vector2::new(0.0, 4.0)
                    } else {
                        at
                    };
                    l.set_points(&PackedVector2Array::from([from, to]));
                }
            }
        }
        let feet_line = self.feet();
        let body_h = self.brain.size().y;
        if let Some(l) = &mut self.aim_line {
            let n = self.brain.n;
            let show = alive
                && self.brain.winding_up()
                && matches!(
                    n,
                    AttackId::Rake
                        | AttackId::Hook
                        | AttackId::Swoop
                        | AttackId::Squall
                        | AttackId::InkSpit
                        | AttackId::Glint
                );
            l.set_visible(show);
            if show {
                let feet = feet_line;
                let aim = self.brain.aim;
                let rel = |p: V2| Vector2::new(p.x - feet.x, p.y - feet.y);
                let pts: Vec<Vector2> = match n {
                    // Flat across the locked altitude.
                    AttackId::Rake => vec![
                        rel(V2::new(aim.x - 110.0, aim.y)),
                        rel(V2::new(aim.x + 110.0, aim.y)),
                    ],
                    // From its arm to your chest.
                    AttackId::Hook => {
                        vec![Vector2::new(0.0, -body_h * 0.6), rel(aim)]
                    }
                    // Through your chest and on: the bolts fly straight.
                    AttackId::InkSpit => {
                        let from = Vector2::new(0.0, -body_h * 0.5);
                        let to = rel(aim);
                        vec![from, from + (to - from) * 1.3]
                    }
                    // Out of its lens, through your chest and on.
                    AttackId::Glint => {
                        let from = Vector2::new(12.0 * facing, -body_h * 0.5);
                        let to = rel(aim);
                        vec![from, from + (to - from) * 1.6]
                    }
                    // The spot she drops on: the floor under it, turned up at both ends.
                    AttackId::Squall => {
                        let half = self.brain.size().x / 2.0 - self.brain.def.contact_inset;
                        let y = self.brain.home.y - 2.0;
                        [(-half, -8.0), (-half, 0.0), (half, 0.0), (half, -8.0)]
                            .iter()
                            .map(|(x, up)| rel(V2::new(aim.x + x, y + up)))
                            .collect()
                    }
                    // Its dipping path through the target.
                    _ => (0..=8)
                        .map(|i| {
                            let u = i as f32 / 4.0 - 1.0;
                            let y = aim.y - 14.0 + 70.0 * u * u;
                            rel(V2::new(aim.x + u * 170.0, y))
                        })
                        .collect(),
                };
                l.set_points(&PackedVector2Array::from(pts.as_slice()));
                // (A spot to leave, on the busy floor: bolder than a path.)
                l.set_width(match n {
                    AttackId::Squall => 4.0,
                    // A hair until it stands still.
                    AttackId::Glint if self.brain.t > crate::logic::enemy_ai::SNIPER_LOCK => 1.0,
                    _ => 2.0,
                });
                let left = (self.telegraph_t / self.telegraph_len.max(0.01)).clamp(0.0, 1.0);
                let a = 0.35 + 0.5 * (1.0 - left);
                l.set_default_color(Color::from_rgba(1.0, 0.32, 0.24, a));
            }
        }
        let feet_now = self.feet();
        if self.beam.is_some() {
            let beam = self.beam();
            let clock = self.clock;
            if let Some(fx) = &mut self.beam {
                fx.show(beam, feet_now, clock, dt);
            }
        }
        let spot = leaper::marked(&self.brain).or_else(|| blinker::marked(&self.brain));
        if let Some(m) = &mut self.mark {
            m.sprite.set_visible(spot.is_some());
            if let Some(p) = spot {
                m.sprite.set_position(gv(p - feet_now).round());
                m.advance(dt);
            }
        }
        if let Some(m) = &mut self.mark_loop {
            m.sprite.set_visible(spot.is_some());
            if let Some(p) = spot {
                m.sprite.set_position(gv(p - feet_now).round());
                m.advance(dt);
            }
        }
        if let Some(l) = &mut self.reach_ring {
            l.set_visible(telegraph);
            if telegraph {
                let left = (self.telegraph_t / self.telegraph_len.max(0.01)).clamp(0.0, 1.0);
                l.set_width(1.0 + (1.0 - left));
                l.set_default_color(Color::from_rgba(1.0, 0.32, 0.24, 0.25 + 0.5 * (1.0 - left)));
            }
        }
        let panned = scales::marked(&self.brain);
        if let Some(g) = &mut self.ground_warn {
            let n = self.brain.n;
            let slam = alive
                && (self.brain.winding_up() || pose::pre_impact(&self.brain))
                && matches!(n, AttackId::Slam | AttackId::Leap)
                || panned.is_some();
            g.sprite.set_visible(slam);
            if slam {
                g.advance(dt);
                // The wraith's leap marks the spot it will dive onto, on the floor.
                let at = if let Some(p) = panned {
                    gv(p - feet_now)
                } else if n == AttackId::Leap {
                    Vector2::new(
                        self.brain.aim.x - feet_now.x,
                        wraith::leap_ground(&self.brain) - feet_now.y,
                    )
                } else {
                    Vector2::ZERO
                };
                g.sprite.set_position(at);
            }
        }
        let tell = if telegraph {
            let left = (self.telegraph_t / self.telegraph_len.max(0.01)).clamp(0.0, 1.0);
            Some(Tell::Windup(1.0 - left))
        } else if self.rim_held && pose::pre_impact(&self.brain) {
            // At full strength until the blow lands.
            Some(Tell::Windup(1.0))
        } else if alive && self.brain.opening() {
            Some(Tell::Vulnerable)
        } else {
            None
        };
        self.rim_held = matches!(tell, Some(Tell::Windup(_)));
        // Beats start with the wind-up.
        let clock = if telegraph {
            self.telegraph_len - self.telegraph_t
        } else {
            self.clock
        };
        let options = Options {
            flashes: super::prefs::flash_scale(),
            colorblind: super::prefs::colorblind(),
            high_contrast: super::prefs::high_contrast(),
        };
        let look = tell.map(|t| look(t, clock, options));
        if let Some(fx) = &mut self.mini_fx {
            let left = (self.brain.t / self.telegraph_len.max(0.01)).clamp(0.0, 1.0);
            let f = super::mini_fx::Frame {
                b: &self.brain,
                feet: feet_now,
                clock: self.clock,
                dt,
                urgency: if telegraph { 1.0 - left } else { 1.0 },
            };
            // (While the blow is live there is no rim: the warning's colour at its strongest.)
            let color = if telegraph && let Some(l) = &look {
                l.color
            } else {
                telegraph_look::look(Tell::Windup(1.0), 0.0, options).color
            };
            fx.update(&f, color, self.sprite.as_mut());
        }
        if let Some(fx) = &mut self.rare_fx {
            fx.update(&self.brain, dt);
        }
        if let Some(r) = &mut self.rim {
            r.sprite.set_visible(look.is_some());
        }
        // Settings -> Access -> Outline: foes. The rim of a wind-up or a stun takes its place.
        if let Some(s) = &self.sprite {
            let want = if look.is_some() || !alive || self.brain.untouchable() {
                Outline::Off
            } else {
                super::prefs::outline_foes()
            };
            self.outline.follow(&s.sprite, want);
        }
        if let (Some(m), Some(l)) = (&mut self.rim_mat, &look) {
            set_rim(m, l);
        }
        if let Some((lines, _)) = &mut self.hung {
            // (The line's outline tells what the boss's does.)
            let [r, g, b] = look.as_ref().map_or([0.08, 0.06, 0.13], |l| l.color);
            lines[0].set_default_color(Color::from_rgb(r, g, b));
        }
        if telegraph && let (Some(w), Some(l)) = (&mut self.warn, &look) {
            let [r, g, b] = l.color;
            w.sprite.set_modulate(Color::from_rgb(r, g, b));
        }
        if let Some(m) = &mut self.flash_mat {
            match look {
                // Much weaker during a wind-up or a stun: a party's blows would keep a boss
                // plain white and hide the pose.
                Some(_) if flashing => set_flash(m, 0.35, Color::WHITE),
                None if flashing => set_flash(m, 1.0, Color::WHITE),
                Some(l) => {
                    let [r, g, b] = l.color;
                    set_flash(m, l.tint, Color::from_rgb(r, g, b));
                }
                None => set_flash(m, 0.0, Color::WHITE),
            }
        }
    }
}

/// Where the line a boss hangs on leaves the top of every frame (px from the feet, facing right).
fn line_tops(s: &SheetSprite) -> Vec<Option<f32>> {
    let d = &s.def;
    let (w, h) = (d.cell[0] as i32, d.cell[1] as i32);
    let Some(img) = s.sprite.get_texture().and_then(|t| t.get_image()) else {
        return Vec::new();
    };
    (0..(d.columns * d.rows()) as i32)
        .map(|f| {
            let (x0, y) = (f % d.columns as i32 * w, f / d.columns as i32 * h + 1);
            let (mut n, mut sum) = (0, 0);
            for x in (0..w).filter(|x| img.get_pixel(x0 + x, y).a > 0.5) {
                n += 1;
                sum += x;
            }
            (n > 0).then(|| (sum as f32 / n as f32 + 0.5) - d.anchor[0])
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::anim_or_fallback;

    #[test]
    fn a_missing_sheet_row_falls_back_to_something_close() {
        let has = |rows: &'static [&'static str]| move |a: &str| rows.contains(&a);
        assert_eq!(
            anim_or_fallback(has(&["beam_3", "beam"]), "beam_3"),
            "beam_3"
        );
        assert_eq!(anim_or_fallback(has(&["beam", "idle"]), "beam_3"), "beam");
        assert_eq!(anim_or_fallback(has(&["swim"]), "aim"), "swim");
        assert_eq!(anim_or_fallback(has(&[]), "aim"), "idle");
    }
}
