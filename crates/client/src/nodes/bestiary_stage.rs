//! The bestiary's stage: one foe, large and moving, on a strip of its own region's floor and in that
//! region's light. What it does comes from [`Show`], which poses a real brain, so its rows, their speed
//! and the length of a wind-up are those of play; the rim and the mark of a warning are the ones of play
//! too. It runs on while the page pauses the game.

use std::collections::HashMap;

use godot::classes::control::{LayoutPreset, MouseFilter};
use godot::classes::node::ProcessMode;
use godot::classes::{
    Control, IControl, Label, Line2D, Node2D, ShaderMaterial, Sprite2D, Texture2D,
};
use godot::prelude::*;

use super::fx::{LoopSprite, rim_material, set_rim};
use super::sheet_sprite::{self, ENEMIES_MANIFEST, SheetSprite};
use super::theme;
use crate::logic::bestiary::Region;
use crate::logic::enemy_ai::defs::Own;
use crate::logic::enemy_ai::life::Life;
use crate::logic::enemy_ai::show::{Act, Show};
use crate::logic::enemy_ai::{Archetype, EnemyDef};
use crate::logic::telegraph_look::{self, Options, Tell};
use crate::logic::zone::Biome;

/// What is to be seen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Sight {
    /// Nothing but the place, and a question mark: a boss nobody has met.
    Nobody,
    /// Its shape.
    Shape(&'static EnemyDef),
    Foe {
        def: &'static EnemyDef,
        phase: u8,
        act: Act,
    },
    /// Old Fathom, a long way off.
    Fathom { met: bool },
}

/// Height of the floor at the foot of the stage, in pixels of the picture.
const FLOOR: f32 = 10.0;
const TILE: f32 = 16.0;
/// How much of a ceiling shows over those that hang from one.
const ROOF: f32 = 5.0;
/// How high those that fly keep (share of the room over the floor).
const AIR: f32 = 0.28;
/// Px a second the floor goes by under somebody who walks without a speed of their own.
const PACE: f32 = 42.0;

thread_local! {
    /// The top of a sheet's standing frames, px over the feet.
    static TALL: std::cell::RefCell<HashMap<String, [f32; 2]>> = std::cell::RefCell::default();
}

#[derive(GodotClass)]
#[class(base = Control, init)]
pub struct BestiaryStage {
    base: Base<Control>,
    region: Option<Region>,
    sight: Option<Sight>,
    /// Everything in the picture, as many times its size as there is room for.
    world: Option<Gd<Node2D>>,
    /// The question mark.
    nobody: Option<Gd<Label>>,
    zoom: f32,
    show: Option<Show>,
    life: Life,
    body: Option<Gd<Node2D>>,
    sprite: Option<SheetSprite>,
    glow: Option<SheetSprite>,
    rim: Option<SheetSprite>,
    rim_mat: Option<Gd<ShaderMaterial>>,
    warn: Option<LoopSprite>,
    line: Option<Gd<Line2D>>,
    floor: Option<Gd<Node2D>>,
    back: Vec<(Gd<Sprite2D>, f32)>,
    far: Option<Gd<Sprite2D>>,
    clock: f32,
    went: f32,
    /// The size everything was laid out for.
    laid: Vector2,
}

fn biome(r: Region) -> Biome {
    match r {
        Region::Ruins => Biome::Ruins,
        Region::Crystal => Biome::Crystal,
        Region::Foundry => Biome::Foundry,
        Region::Gale => Biome::Gale,
        Region::Tide => Biome::Tide,
        Region::Dusk | Region::Landing => Biome::Dusk,
    }
}

fn plain(tex: &Gd<Texture2D>) -> Gd<Sprite2D> {
    let mut s = Sprite2D::new_alloc();
    s.set_texture(tex);
    s.set_centered(false);
    s
}

/// How tall and how wide a foe stands (px): over its feet, over every frame of its first row.
fn standing(def: &EnemyDef, s: &SheetSprite, row: &str) -> [f32; 2] {
    if let Some(v) = TALL.with(|t| t.borrow().get(&def.sprite).copied()) {
        return v;
    }
    let cell = s.def.cell.map(|v| v as i32);
    let mut out = [def.size[1], def.size[0]];
    let img = s.sprite.get_texture().and_then(|t| t.get_image());
    if let (Some(mut img), Some(a)) = (img, s.def.animations.get(row)) {
        if img.is_compressed() {
            img.decompress();
        }
        for f in 0..a.frames {
            let at = a.row * s.def.columns + a.col + f;
            let (x, y) = ((at % s.def.columns) as i32, (at / s.def.columns) as i32);
            let part = Rect2i::new(
                Vector2i::new(x * cell[0], y * cell[1]),
                Vector2i::new(cell[0], cell[1]),
            );
            if let Some(used) = img.get_region(part).map(|p| p.get_used_rect()) {
                out[0] = out[0].max(def.sprite_feet[1] - used.position.y as f32);
                out[1] = out[1].max(used.size.x as f32);
            }
        }
    }
    TALL.with(|t| t.borrow_mut().insert(def.sprite.clone(), out));
    out
}

#[godot_api]
impl IControl for BestiaryStage {
    fn ready(&mut self) {
        let mut me = self.base_mut();
        me.set_clip_contents(true);
        me.set_process_mode(ProcessMode::ALWAYS);
        me.set_mouse_filter(MouseFilter::IGNORE);
    }

    fn process(&mut self, dt: f64) {
        if self.base().get_size() != self.laid {
            self.build();
        }
        self.advance(dt as f32);
    }
}

impl BestiaryStage {
    /// Puts somebody on the stage. (The same as before goes on where it is.)
    pub fn set(&mut self, region: Region, sight: Sight) {
        if self.region == Some(region) && self.sight == Some(sight) {
            return;
        }
        self.region = Some(region);
        self.sight = Some(sight);
        self.build();
    }

    /// For the log: who, and doing what.
    fn told(&self) -> String {
        match (&self.show, self.sight) {
            (Some(s), Some(Sight::Foe { def, act, .. })) => format!(
                "{} {act:?} row {} zoom {}",
                def.key,
                s.pose().0,
                self.zoom as i32
            ),
            (_, Some(Sight::Shape(d))) => format!("shape of {}", d.key),
            (_, Some(Sight::Fathom { met })) => format!("fathom met={met}"),
            _ => "nobody".to_owned(),
        }
    }

    fn clear(&mut self) {
        if let Some(mut w) = self.world.take() {
            w.queue_free();
        }
        if let Some(mut l) = self.nobody.take() {
            l.queue_free();
        }
        self.show = None;
        self.body = None;
        (self.sprite, self.glow, self.rim) = (None, None, None);
        (self.rim_mat, self.warn, self.line) = (None, None, None);
        (self.floor, self.far) = (None, None);
        self.back.clear();
    }

    fn build(&mut self) {
        let size = self.base().get_size();
        self.laid = size;
        self.clear();
        let (Some(region), Some(sight)) = (self.region, self.sight) else {
            return;
        };
        if size.x < 8.0 || size.y < 8.0 {
            return;
        }
        // (Whole pixels only: as large as it may be and still stand in the picture.)
        let fit = |tall: f32, wide: f32| {
            let room = Vector2::new(size.x - 16.0, size.y - FLOOR - 8.0);
            (room.y / tall).min(room.x / wide).floor().clamp(1.0, 5.0)
        };
        let sprite = match sight {
            Sight::Foe { def, .. } | Sight::Shape(def) => {
                let phase = match sight {
                    Sight::Foe { phase, .. } => phase,
                    _ => 1,
                };
                let row = Show::new(def, phase, Act::Stand).pose().0;
                SheetSprite::new(ENEMIES_MANIFEST, &def.sprite, row).map(|s| (def, s, row))
            }
            _ => None,
        };
        self.zoom = match (&sprite, sight) {
            (Some((def, s, row)), _) => {
                let [tall, wide] = standing(def, s, row);
                // (Room for what it does with its arms.)
                let air = if glides(def) { 1.0 + AIR } else { 1.0 };
                fit(tall * air + 6.0, wide * 1.2)
            }
            _ => 1.0,
        };
        let contrast = super::prefs::high_contrast();
        let light = super::lighting::biome_ambient(biome(region), false);
        // The air of the place: its own colour, a good deal brighter than the zone keeps it.
        let lift = |k: f32| {
            let c = |v: f32| (v * k).min(1.0);
            Color::from_rgb(c(light.r), c(light.g), c(light.b))
        };

        let mut world = Node2D::new_alloc();
        let z = self.zoom;
        world.set_scale(Vector2::new(z, z));
        world.set_position(Vector2::new(
            (size.x / 2.0).round(),
            size.y - FLOOR * z.min(2.0),
        ));
        let half = (size.x / z / 2.0 + TILE).ceil();
        let biome_id = region.biome();
        // Far and near walls, at half the zoom at most: they are a long way off.
        let walls = if contrast { 0.35 } else { 1.0 };
        for (name, tint, pace) in [("far", 1.15, 0.1), ("mid", 1.35, 0.3)] {
            let path = format!("res://assets/backgrounds/{biome_id}_bg_{name}.png");
            if let Some(tex) = sheet_sprite::texture(&path) {
                let mut s = plain(&tex);
                s.set_region_enabled(true);
                let h = tex.get_height() as f32;
                let (w, tall) = (half * 2.0 + 32.0, (size.y / z).min(h));
                s.set_region_rect(Rect2::from_components(150.0, h - tall - 40.0, w, tall));
                s.set_position(Vector2::new(-half, -tall + FLOOR / 2.0));
                s.set_texture_repeat(godot::classes::canvas_item::TextureRepeat::ENABLED);
                s.set_modulate(lift(tint * walls));
                world.add_child(&s);
                self.back.push((s, pace));
            }
        }
        // The light it stands in.
        if !contrast && let Some(tex) = sheet_sprite::texture("res://assets/lights/light_l.png") {
            let mut s = Sprite2D::new_alloc();
            s.set_texture(&tex);
            let w = tex.get_width().max(1) as f32;
            let k = size.x / z / w;
            s.set_scale(Vector2::new(k * 1.1, k * 0.9));
            s.set_position(Vector2::new(0.0, -size.y / z * 0.35));
            let c = super::lighting::rest_glow(biome(region));
            s.set_modulate(Color::from_rgba(c.r, c.g, c.b, 0.3));
            s.set_material(&super::lighting::additive_material());
            world.add_child(&s);
        }
        let hung = matches!(&sprite, Some((d, ..)) if d.archetype == Archetype::Dropper);
        let roof = hung.then(|| -(size.y - FLOOR * z.min(2.0)) / z);
        self.add_floor(&mut world, biome_id, half, roof, lift(1.5 * walls.max(0.6)));
        match sight {
            Sight::Nobody | Sight::Fathom { met: false } => {}
            Sight::Fathom { met: true } => {
                let path = "res://assets/giant/far_figure.png";
                if let Some(tex) = sheet_sprite::texture(path) {
                    let mut s = plain(&tex);
                    s.set_hframes(2);
                    s.set_vframes(2);
                    s.set_offset(Vector2::new(-74.0, -130.0));
                    world.add_child(&s);
                    // (Behind the edge of the landing.)
                    if let Some(f) = &self.floor {
                        world.move_child(&s, f.get_index());
                    }
                    self.far = Some(s);
                }
            }
            Sight::Shape(_) | Sight::Foe { .. } => {
                if let Some((def, s, _)) = sprite {
                    let c = if contrast {
                        Color::WHITE
                    } else {
                        // (A little of the place's colour, and no less light than it needs.)
                        let c = lift(1.6);
                        c.lerp(Color::WHITE, 0.45)
                    };
                    self.add_body(&mut world, def, s, sight, c);
                }
            }
        }
        self.base_mut().add_child(&world);
        self.world = Some(world);
        if matches!(sight, Sight::Nobody | Sight::Fathom { met: false }) {
            let mut l = Label::new_alloc();
            l.set_text("?");
            l.set_theme_type_variation("TitleLabel");
            l.add_theme_font_size_override("font_size", 64);
            l.set_horizontal_alignment(godot::global::HorizontalAlignment::CENTER);
            l.set_vertical_alignment(godot::global::VerticalAlignment::CENTER);
            l.add_theme_color_override("font_color", theme::text());
            l.set_anchors_preset(LayoutPreset::FULL_RECT);
            l.set_mouse_filter(MouseFilter::IGNORE);
            self.base_mut().add_child(&l);
            self.nobody = Some(l);
        }
        self.advance(0.0);
        godot_print!("[bestiary] on stage: {}", self.told());
    }

    /// The floor, and a ceiling whose top edge is at `roof`.
    fn add_floor(
        &mut self,
        world: &mut Gd<Node2D>,
        biome: &str,
        half: f32,
        roof: Option<f32>,
        c: Color,
    ) {
        let Some(tex) = sheet_sprite::texture(&format!("res://assets/tiles/{biome}_tiles.png"))
        else {
            return;
        };
        let mut floor = Node2D::new_alloc();
        floor.set_modulate(c);
        let n = (half / TILE).ceil() as i32 + 1;
        for x in -n..=n {
            // The same tiles of every sheet: a top edge, and what is under it.
            for (row, at) in [(0, [1.0, 0.0]), (1, [1.0, 1.0])] {
                let mut s = plain(&tex);
                s.set_region_enabled(true);
                s.set_region_rect(Rect2::from_components(
                    at[0] * TILE,
                    at[1] * TILE,
                    TILE,
                    TILE,
                ));
                s.set_position(Vector2::new(x as f32 * TILE, row as f32 * TILE));
                floor.add_child(&s);
            }
        }
        for x in -n..=n {
            let Some(top) = roof else { break };
            let mut s = plain(&tex);
            s.set_region_enabled(true);
            s.set_region_rect(Rect2::from_components(TILE, 2.0 * TILE, TILE, TILE));
            s.set_position(Vector2::new(x as f32 * TILE, top + ROOF - TILE));
            floor.add_child(&s);
        }
        world.add_child(&floor);
        self.floor = Some(floor);
    }

    fn add_body(
        &mut self,
        world: &mut Gd<Node2D>,
        def: &'static EnemyDef,
        mut s: SheetSprite,
        sight: Sight,
        light: Color,
    ) {
        let feet = Vector2::new(-def.sprite_feet[0], -def.sprite_feet[1]);
        let mut body = Node2D::new_alloc();
        // (Its shadow on the floor, for whoever keeps to the air as well.)
        let shape = matches!(sight, Sight::Shape(_));
        if hangs(def) && !shape {
            let mut l = Line2D::new_alloc();
            l.set_width(1.0);
            l.set_default_color(Color::from_rgba(0.85, 0.8, 0.72, 0.8));
            l.set_points(&PackedVector2Array::from([
                Vector2::new(0.0, -def.size[1] * 0.8),
                Vector2::new(0.0, -600.0),
            ]));
            world.add_child(&l);
            self.line = Some(l);
        }
        s.sprite.set_offset(feet);
        // (The page has no lamps: no shader that waits for them.)
        s.sprite.set_material(&super::lighting::unshaded_material());
        s.sprite.set_self_modulate(if shape {
            let c = theme::COL_PIT;
            Color::from_rgba(c.r, c.g, c.b, 0.92)
        } else {
            light
        });
        if shape {
            // Nothing but the shape: black as it comes.
            s.sprite
                .set_self_modulate(Color::from_rgba(0.02, 0.02, 0.05, 0.94));
        }
        body.add_child(&s.sprite);
        let (phase, act) = match sight {
            Sight::Foe { phase, act, .. } => (phase, act),
            _ => (1, Act::Stand),
        };
        if !shape {
            let glow = format!("{}_glow", def.sprite);
            self.glow = SheetSprite::new(ENEMIES_MANIFEST, &glow, s.anim());
            if let Some(g) = &mut self.glow {
                g.sprite.set_offset(feet);
                g.sprite.set_material(&super::lighting::unshaded_material());
                g.sprite.set_modulate(Color::from_rgba(1.0, 1.0, 1.0, 0.6));
                body.add_child(&g.sprite);
            }
            self.rim = SheetSprite::new(ENEMIES_MANIFEST, &def.sprite, s.anim());
            if let Some(r) = &mut self.rim {
                let mut m = rim_material();
                let [w, h] = r.def.cell;
                m.set_shader_parameter("cell", &Vector2::new(w as f32, h as f32).to_variant());
                r.sprite.set_offset(feet);
                r.sprite.set_material(&m);
                r.sprite.set_visible(false);
                body.add_child(&r.sprite);
                self.rim_mat = Some(m);
            }
            self.warn = LoopSprite::new("warn_mark", "");
            if let Some(w) = &self.warn {
                let mut sp = w.sprite.clone();
                sp.set_visible(false);
                sp.set_material(&super::lighting::unshaded_material());
                body.add_child(&sp);
            }
        }
        world.add_child(&body);
        self.body = Some(body);
        self.sprite = Some(s);
        self.show = Some(Show::new(def, phase, act));
        self.life = Life::new(u32::from(def.id));
    }

    fn advance(&mut self, dt: f32) {
        self.clock += dt;
        if let Some(f) = &mut self.far {
            // It waves, slowly, and holds the hand up a while before it does again.
            let t = self.clock % 5.0;
            f.set_frame(if t < 2.4 { (t / 0.3) as i32 % 4 } else { 0 });
        }
        let (Some(show), Some(s)) = (&mut self.show, &mut self.sprite) else {
            return;
        };
        let def = show.b.def;
        show.tick(dt);
        let calm = super::prefs::calm();
        let shown = self.life.show(&show.b, show.vel(), false, calm, &s.def, dt);
        s.show(shown.row, shown.frame);
        let hanging = show.b.hanging();
        let feet = if hanging {
            def.sprite_feet_hanging.unwrap_or(def.sprite_feet)
        } else {
            def.sprite_feet
        };
        let offset = Vector2::new(-feet[0], -feet[1]);
        s.sprite.set_offset(offset);
        if let Some(g) = &mut self.glow {
            g.show(shown.row, shown.frame);
            g.sprite.set_offset(offset);
        }
        let telling = show.winding();
        let squashes = match def.archetype {
            Archetype::Crawler => !s.has_anim("lunge"),
            a => a == Archetype::Dropper,
        };
        let tell = match telling {
            Some(u) => Some(Tell::Windup(u)),
            None if show.open() => Some(Tell::Vulnerable),
            None => None,
        };
        let look = tell.map(|t| {
            let options = Options {
                flashes: super::prefs::flash_scale(),
                colorblind: super::prefs::colorblind(),
                high_contrast: super::prefs::high_contrast(),
            };
            telegraph_look::look(t, self.clock, options)
        });
        if let Some(r) = &mut self.rim {
            r.sprite.set_frame(s.sprite.get_frame());
            r.sprite.set_offset(offset);
            r.sprite.set_visible(look.is_some());
        }
        if let (Some(m), Some(l)) = (&mut self.rim_mat, &look) {
            set_rim(m, l);
        }
        // (Wherever its mark would be in play, it stays in the picture.)
        let room = (self.laid.y - FLOOR * self.zoom.min(2.0)) / self.zoom;
        let over = if glides(def) { room * AIR } else { 0.0 };
        if let Some(w) = &mut self.warn {
            w.sprite.set_visible(telling.is_some());
            if let (Some(_), Some(l)) = (telling, &look) {
                let [x, y] = show.b.warn_at();
                let top = if hanging {
                    def.size[1] + 8.0
                } else {
                    (y - 11.0).max(over - room + 9.0)
                };
                let [r, g, b] = l.color;
                w.sprite.set_modulate(Color::from_rgb(r, g, b));
                w.sprite.set_position(Vector2::new(x.round(), top.round()));
                w.advance(dt);
            }
        }
        // Up where it keeps, and down where it dies.
        let mut up = over;
        if !show.b.alive() {
            up *= (1.0 - self.fallen(dt)).max(0.0);
        } else {
            self.went = 0.0;
        }
        let Some(show) = &self.show else { return };
        if let Some(d) = show.dropped() {
            // (From under the ceiling, its back against it.)
            up = (room - ROOF - def.size[1]) * (1.0 - d);
        }
        let (sx, sy) = match telling {
            Some(_) if squashes => (1.15, 0.85),
            _ => (1.0, 1.0),
        };
        if let Some(b) = &mut self.body {
            b.set_position(Vector2::new(0.0, -up.round()));
            b.set_scale(Vector2::new(sx, sy));
        }
        if let Some(l) = &mut self.line {
            l.set_position(Vector2::new(0.0, -up.round()));
            l.set_visible(show.b.alive());
        }
        if show.moving() {
            let pace = if matches!(self.sight, Some(Sight::Foe { act: Act::Walk, .. })) {
                def.speed.max(PACE)
            } else {
                PACE * 4.0
            };
            self.pass(pace * dt);
        }
    }

    /// The floor and the walls go by.
    fn pass(&mut self, px: f32) {
        if let Some(f) = &mut self.floor {
            let x = (f.get_position().x - px).rem_euclid(TILE);
            f.set_position(Vector2::new(x, 0.0));
        }
        for (s, pace) in &mut self.back {
            let mut r = s.get_region_rect();
            r.position.x += px * *pace;
            s.set_region_rect(r);
        }
    }

    /// How far somebody who died in the air has come down (0..1).
    fn fallen(&mut self, dt: f32) -> f32 {
        self.went = (self.went + dt * 2.2).min(1.0);
        self.went * self.went
    }
}

/// Those that keep to the air (the Soughmother too, whose kind is that of the other bosses).
fn glides(def: &EnemyDef) -> bool {
    def.flies() || def.ai.boss.style == "sough"
}

/// Those that hang from something, and what one sees of it here.
fn hangs(def: &EnemyDef) -> bool {
    matches!(
        def.own(),
        Own::Thread | Own::Pendulum | Own::Rail | Own::String
    )
}
