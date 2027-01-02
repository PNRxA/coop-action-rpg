//! `Companion`: the creature following a player, local or remote (docs/COMPANIONS.md). Who it is and
//! how it looks comes from the owner's `Appearance::style`, what it does from the owner's animation
//! (`logic::companion::follow`), so every client shows the same without extra messages. Top-level, so
//! it moves in world space independently of its owner node. Three sprites at most: the sheet, its
//! glow pixels again unshaded, and what it wears. Glowing ones add a small light (`light()`, read by
//! the lighting pass).

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::OnceLock;

use coop_protocol::{AnimState, Style};
use godot::classes::{AtlasTexture, Image, ImageTexture, Label, Node, Node2D, Sprite2D, Texture2D};
use godot::prelude::*;
use serde::Deserialize;

use super::gv;
use crate::logic::companion::follow::{FIGHT_SECS, Owner};
use crate::logic::companion::{Act, Follow, Mood, Row, bond, perk};
use crate::logic::cosmetic_catalog::{CosExtra, Extra, catalog};
use crate::logic::level::Level;
use crate::logic::math::V2;
use crate::logic::zone::TILE;

const CELL: f32 = 16.0;
const ANCHOR: Vector2 = Vector2::new(8.0, 15.0);
const WEAR_PATH: &str = "res://assets/companions/accessories.png";
const WEAR_GLOW_PATH: &str = "res://assets/companions/accessories_glow.png";
/// Seconds a little heart rises.
const HEART_SECS: f32 = 1.1;

/// `companions/companions.json` (written with the sheets): where things sit on each frame.
#[derive(Debug, Deserialize)]
pub(crate) struct Manifest {
    pub colours: i32,
    pub accessory: AccessoryCells,
    pub anchors: HashMap<String, Anchors>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct AccessoryCells {
    pub cell: [i32; 2],
    pub pivot: HashMap<String, [i32; 2]>,
}

/// Cell pixel of the anchor on each frame: idle, move, happy, sleep, 4 each.
#[derive(Debug, Deserialize)]
pub(crate) struct Anchors {
    pub head: Vec<[i32; 2]>,
    pub neck: Vec<[i32; 2]>,
}

pub(crate) fn manifest() -> &'static Manifest {
    static M: OnceLock<Manifest> = OnceLock::new();
    M.get_or_init(|| {
        serde_json::from_str(include_str!(
            "../../../../godot/assets/companions/companions.json"
        ))
        .expect("companions.json parses")
    })
}

/// Cells of the current zone something can stand on (walkers don't stand over nothing).
#[derive(Default)]
struct Ground {
    w: i32,
    h: i32,
    cells: Vec<bool>,
}

thread_local! {
    static GROUND: RefCell<Ground> = RefCell::default();
}

/// Tells companions about the zone just entered.
pub fn set_ground(l: &Level) {
    let (w, h) = (l.width as i32, l.height as i32);
    let mut cells = vec![false; (w * h).max(0) as usize];
    for r in l.solids.iter().chain(&l.platforms) {
        let y = (r.pos.y / TILE) as i32;
        let (a, b) = (r.pos.x / TILE, (r.pos.x + r.size.x) / TILE);
        for x in a as i32..b as i32 {
            if (0..w).contains(&x) && (0..h).contains(&y) {
                cells[(y * w + x) as usize] = true;
            }
        }
    }
    GROUND.with(|g| *g.borrow_mut() = Ground { w, h, cells });
}

/// Whether something can be stood on right under `p` (true where nothing is known).
fn floor_at(p: V2) -> bool {
    GROUND.with(|g| {
        let g = g.borrow();
        let (x, y) = (
            (p.x / TILE).floor() as i32,
            ((p.y + 3.0) / TILE).floor() as i32,
        );
        if g.cells.is_empty() || !(0..g.w).contains(&x) || !(0..g.h).contains(&y) {
            return true;
        }
        g.cells[(y * g.w + x) as usize]
    })
}

#[derive(GodotClass)]
#[class(base = Node2D, init)]
pub struct Companion {
    base: Base<Node2D>,
    /// Who and how, as last configured.
    look: Style,
    def: Option<&'static CosExtra>,
    sprite: Option<Gd<Sprite2D>>,
    glow: Option<Gd<Sprite2D>>,
    /// Accessory and its lit pixels.
    worn: Vec<Gd<Sprite2D>>,
    label: Option<Gd<Label>>,
    follow: Follow,
    light: Option<Color>,
    /// Sheet row 0 of its colour, last frame and facing drawn.
    drawn: Option<(i32, i8)>,
    /// Seconds until the next idle chirp (only while it stands still).
    chirp_t: f32,
    /// Seconds of keeping back left after the owner's last blow.
    fight_t: f32,
    name_w: f32,
    /// Where the label is under it (its name stands on the floor line, below a flier too, so it
    /// never runs into a nameplate).
    label_y: f32,
    napping: bool,
    unwanted: bool,
    reached: bool,
    heart: Option<(Gd<Sprite2D>, f32)>,
    /// Its name is wanted (another player's: with their nameplate).
    #[init(val = true)]
    named: bool,
}

#[godot_api]
impl Companion {
    /// Species number (tests).
    #[func]
    pub fn species(&self) -> i32 {
        i32::from(self.look.companion)
    }
}

fn def(num: u8) -> Option<&'static CosExtra> {
    catalog().extra(Extra::Companion, num)
}

fn load(path: &str) -> Option<Gd<Texture2D>> {
    godot::tools::try_load::<Texture2D>(path).ok()
}

/// A sprite showing one 16x16 frame of a sheet of `rows` rows.
fn sheet(tex: &Gd<Texture2D>, rows: i32) -> Gd<Sprite2D> {
    let mut s = Sprite2D::new_alloc();
    s.set_texture(tex);
    s.set_centered(false);
    s.set_offset(-ANCHOR);
    s.set_hframes(4);
    s.set_vframes(rows);
    s
}

fn rgb(c: [u8; 3]) -> Color {
    Color::from_rgba8(c[0], c[1], c[2], 255)
}

impl Companion {
    /// Takes on the companion part of `look`; returns false if the species is unknown (the caller
    /// removes it).
    pub fn configure(&mut self, look: &Style) -> bool {
        let Some(d) = def(look.companion) else {
            return false;
        };
        let m = manifest();
        if look.companion != self.look.companion || self.def.is_none() {
            self.def = Some(d);
            for mut n in [self.sprite.take(), self.glow.take()].into_iter().flatten() {
                n.queue_free();
            }
            let rows = m.colours * Row::COUNT;
            if let Some(tex) = d.sheet.as_deref().and_then(load) {
                let mut s = sheet(&tex, rows);
                s.set_material(&super::lighting::soft_material());
                self.base_mut().add_child(&s);
                self.sprite = Some(s);
            }
            if let Some(tex) = d.glow_path().and_then(load) {
                let mut g = sheet(&tex, rows);
                g.set_material(&super::lighting::unshaded_material());
                self.base_mut().add_child(&g);
                self.glow = Some(g);
            }
            let name = format!("Companion_{}", d.id);
            self.base_mut().set_name(&name);
        }
        for mut n in std::mem::take(&mut self.worn) {
            n.queue_free();
        }
        if catalog().accessory(look.companion_wears).is_some() {
            for (path, lit) in [(WEAR_PATH, false), (WEAR_GLOW_PATH, true)] {
                let Some(tex) = load(path) else { continue };
                let mut s = Sprite2D::new_alloc();
                s.set_texture(&tex);
                s.set_centered(false);
                s.set_hframes(4);
                s.set_vframes(tex.get_height() / m.accessory.cell[1].max(1));
                if lit {
                    s.set_material(&super::lighting::unshaded_material());
                } else {
                    s.set_material(&super::lighting::soft_material());
                }
                self.base_mut().add_child(&s);
                self.worn.push(s);
            }
        }
        self.look = look.clone();
        self.light = d
            .colours
            .get(self.colour() as usize)
            .and_then(|c| c.light)
            .or(d.light)
            .map(rgb);
        self.drawn = None;
        if self.label.is_none() {
            let mut l = Label::new_alloc();
            l.add_theme_font_size_override("font_size", 8);
            l.set_horizontal_alignment(godot::global::HorizontalAlignment::CENTER);
            l.set_size(Vector2::new(90.0, 10.0));
            l.set_position(Vector2::new(-45.0, 1.0));
            l.set_modulate(Color::from_rgba(0.86, 0.9, 1.0, 0.75));
            super::theme::apply(&mut l);
            super::theme::use_outline_font(&mut l);
            l.set_material(&super::lighting::unshaded_material());
            l.set_visibility_layer(super::display::part::NAMES);
            self.base_mut().add_child(&l);
            self.label = Some(l);
        }
        if let Some(l) = &mut self.label {
            let name = look.companion_name.trim();
            l.set_text(name);
            self.name_w = super::theme::text_width(l, name);
        }
        self.show_label();
        true
    }

    fn show_label(&mut self) {
        // Only a name its owner gave it is shown (species names would crowd the screen).
        let on = self.named && !self.look.companion_name.trim().is_empty();
        if let Some(l) = &mut self.label
            && l.is_visible() != on
        {
            l.set_visible(on);
        }
    }

    /// Whether its name may show (another player's shows with their nameplate).
    pub fn set_named(&mut self, on: bool) {
        if self.named != on {
            self.named = on;
            self.show_label();
        }
    }

    /// Where its name is (middle x, y, width), if it has one and is on screen at all.
    pub fn name_spot(&self) -> Option<(f32, f32, f32)> {
        if self.unwanted || self.napping || self.name_w <= 0.0 {
            return None;
        }
        Some((self.follow.pos.x, self.follow.floor_y(), self.name_w))
    }

    /// Off when the player wants no companions of others on screen.
    pub fn set_wanted(&mut self, on: bool) {
        self.unwanted = !on;
        self.show();
    }

    /// Asleep on its bed in a lodging, where the room draws it.
    pub fn set_napping(&mut self, on: bool) {
        self.napping = on;
        self.show();
    }

    fn show(&mut self) {
        let on = !self.unwanted && !self.napping;
        if self.base().is_visible() != on {
            self.base_mut().set_visible(on);
        }
    }

    fn colour(&self) -> i32 {
        let n = self.def.map_or(1, |d| d.colours.len().max(1)) as i32;
        i32::from(self.look.companion_colour) % n
    }

    /// Follows the owner at `feet` (world px), who faces `facing` and does `anim`.
    pub fn update(&mut self, feet: V2, facing: i8, anim: AnimState, dt: f32) {
        use AnimState as A;
        let flying = self.def.is_some_and(|d| d.flies);
        if matches!(anim, A::AttackSide | A::AttackUp | A::AttackDown | A::Hurt) {
            self.fight_t = FIGHT_SECS;
        }
        self.fight_t = (self.fight_t - dt).max(0.0);
        let mood = match anim {
            A::Downed | A::Dead => Mood::Hide,
            A::Sit => Mood::Rest,
            _ if self.fight_t > 0.0 => Mood::Fight,
            _ => Mood::Calm,
        };
        // It knows its owner well: it joins in.
        let dancing = matches!(anim, A::Dance | A::Cheer | A::Wave)
            && self.look.companion_bond >= bond::DANCE_LEVEL;
        if dancing {
            self.follow.cheer(0.5);
        }
        let owner = Owner {
            feet,
            facing,
            mood,
            // (A swing or a blow in mid-air has its own animation: ask the ground.)
            airborne: matches!(anim, A::Jump | A::Fall | A::Dash | A::WallSlide)
                || (self.fight_t > 0.0 && !floor_at(feet)),
        };
        self.reached |= self.follow.step(&owner, flying, dt, floor_at);
        self.tick_heart(dt);
        if !self.base().is_visible() {
            return;
        }
        let pos = self.follow.pos;
        // Now and then a soft chirp while it stands still (positional, culled by distance).
        self.chirp_t -= dt;
        if self.chirp_t <= 0.0 {
            let jitter = (self.follow.t * 13.7).fract() * 6.0;
            self.chirp_t = 9.0 + jitter;
            if self.follow.row == Row::Idle && self.follow.t > 3.0 {
                self.chirp();
            }
        }
        // In a fight it fades a little: nothing may hide a wind-up.
        let a = if mood == Mood::Fight { 0.6 } else { 1.0 };
        let row = self.follow.row as i32;
        let col = self.follow.frame();
        let frame = (self.colour() * Row::COUNT + row) * 4 + col;
        let face = self.follow.facing;
        let changed = self.drawn != Some((frame, face));
        self.drawn = Some((frame, face));
        let mut base = self.base_mut();
        if !base.is_set_as_top_level() {
            base.set_as_top_level(true);
        }
        base.set_global_position(gv(pos));
        let now = base.get_modulate();
        if (now.a - a).abs() > 0.01 {
            let next = now.a + (a - now.a) * (dt * 8.0).min(1.0);
            base.set_modulate(Color::from_rgba(1.0, 1.0, 1.0, next));
        }
        drop(base);
        let y = (self.follow.floor_y() - pos.y).round() + 1.0;
        if (y - self.label_y).abs() >= 1.0 && self.named {
            self.label_y = y;
            if let Some(l) = &mut self.label {
                l.set_position(Vector2::new(-45.0, y));
            }
        }
        if !changed {
            return;
        }
        for s in [&mut self.sprite, &mut self.glow].into_iter().flatten() {
            s.set_frame(frame);
            s.set_flip_h(face < 0);
        }
        self.place_worn(row, col, face);
    }

    /// Puts the accessory on this frame's anchor.
    fn place_worn(&mut self, row: i32, col: i32, face: i8) {
        if self.worn.is_empty() {
            return;
        }
        let (Some(d), Some(a)) = (self.def, catalog().accessory(self.look.companion_wears)) else {
            return;
        };
        let Some((at, pivot)) = worn_at(&d.id, &a.at, row, col) else {
            return;
        };
        let w = manifest().accessory.cell[0] as f32;
        let mut offset = at - ANCHOR - pivot;
        if face < 0 {
            // Mirrored about the feet like the sprite.
            offset.x = -offset.x - w;
        }
        // The sprite's cells mirror about x = 8 of 16, i.e. exactly about the feet.
        let frame = (i32::from(a.num) - 1) * 4 + col;
        for s in &mut self.worn {
            s.set_offset(offset);
            s.set_flip_h(face < 0);
            s.set_frame(frame);
        }
    }

    /// Its owner fights in a way their animation doesn't tell (a bow, an ability).
    pub fn note_fight(&mut self) {
        self.fight_t = FIGHT_SECS;
    }

    /// Its voice, where it is.
    pub fn chirp(&self) {
        use crate::logic::audio::ev;
        let e = match self.def.and_then(|d| d.size.as_deref()) {
            Some("mid") => ev::COMPANION_CHIRP_MID,
            _ => ev::COMPANION_CHIRP_SMALL,
        };
        crate::nodes::audio::play_at(e, self.follow.pos);
    }

    /// Everyone sees it do this (`GameEvent::Companion`).
    pub fn act(&mut self, a: Act) {
        match a {
            Act::Petted => {
                self.follow.petted();
                self.follow.cheer(1.4);
                self.show_heart();
                crate::nodes::audio::play_at(
                    crate::logic::audio::ev::COMPANION_PET,
                    self.follow.pos,
                );
            }
            Act::Called => {
                self.follow.recall();
                self.follow.cheer(0.9);
                self.chirp();
            }
            Act::Cheer => self.follow.cheer(2.0),
        }
    }

    fn show_heart(&mut self) {
        if self.heart.is_some() {
            return;
        }
        let Some(tex) = load("res://assets/ui/emotes.png") else {
            return;
        };
        let mut s = Sprite2D::new_alloc();
        s.set_texture(&tex);
        s.set_hframes(crate::logic::social::EMOTES.len() as i32);
        s.set_frame(1);
        s.set_position(Vector2::new(0.0, -CELL - 6.0));
        s.set_material(&super::lighting::unshaded_material());
        self.base_mut().add_child(&s);
        self.heart = Some((s, HEART_SECS));
    }

    fn tick_heart(&mut self, dt: f32) {
        let Some((s, t)) = &mut self.heart else {
            return;
        };
        *t -= dt;
        let k = (*t / HEART_SECS).clamp(0.0, 1.0);
        s.set_position(Vector2::new(0.0, -CELL - 6.0 - (1.0 - k) * 9.0));
        s.set_modulate(Color::from_rgba(1.0, 1.0, 1.0, (k * 2.0).min(1.0)));
        if *t <= 0.0 {
            s.queue_free();
            self.heart = None;
        }
    }

    /// Sends it on an errand (see [`Follow::send`]).
    pub fn send(&mut self, to: V2) -> bool {
        self.follow.send(to)
    }

    pub fn on_errand(&self) -> bool {
        self.follow.on_errand()
    }

    /// Whether it reached its errand's spot since last asked.
    pub fn take_reached(&mut self) -> bool {
        std::mem::take(&mut self.reached)
    }

    /// A new one joins its owner: it can be petted, and that is said once.
    pub fn joins(&mut self) {
        self.follow.recall();
    }

    /// See [`Follow::just_came`].
    pub fn just_came(&self) -> bool {
        self.follow.just_came()
    }

    /// Seconds its owner has stood still.
    pub fn owner_still(&self) -> f32 {
        self.follow.owner_still()
    }

    pub fn row(&self) -> Row {
        self.follow.row
    }

    /// World position, colour and strength factor of its light, for glowing species.
    pub fn light(&self) -> Option<(V2, Color, f32)> {
        let c = self.light.filter(|_| self.base().is_visible())?;
        // (Asleep, the lamp burns low.)
        let low = if self.follow.row == Row::Sleep {
            0.6
        } else {
            1.0
        };
        let k = perk::lamp_factor(bond::active_perk(&self.look));
        Some((self.follow.pos + V2::new(0.0, -6.0), c, k * low))
    }

    pub fn feet(&self) -> V2 {
        self.follow.pos
    }

    /// Who it is and how it looks, as it is shown here (logs, the `companion` command).
    pub fn looks(&self) -> String {
        let l = &self.look;
        format!(
            "{} name='{}' colour={} wears={} bond={}",
            self.def.map_or("?", |d| d.id.as_str()),
            l.companion_name,
            self.colour(),
            catalog()
                .accessory(l.companion_wears)
                .map_or("none", |a| a.id.as_str()),
            l.companion_bond
        )
    }

    /// [`Self::looks`], how far it is from its owner at `feet`, and what it does.
    pub fn describe(&self, feet: V2) -> String {
        format!(
            "{} px={:.0} does={:?} shown={}",
            self.looks(),
            (self.follow.pos - feet).length(),
            self.follow.row,
            self.base().is_visible()
        )
    }

    /// The sheet of species `id` as a plain sprite facing right (someone not yet met, waiting).
    pub fn waiting(id: &str) -> Option<Gd<Sprite2D>> {
        let d = catalog().companions.iter().find(|e| e.id == id)?;
        let rows = manifest().colours * Row::COUNT;
        let mut s = sheet(&load(d.sheet.as_deref()?)?, rows);
        if let Some(tex) = d.glow_path().and_then(load) {
            // (Lit whatever the light, like the flame it is.)
            let mut g = sheet(&tex, rows);
            g.set_material(&super::lighting::unshaded_material());
            s.add_child(&g);
        }
        Some(s)
    }

    /// A frame of the species' sheet, for menus (dressing room, inspect).
    pub fn icon(num: u8) -> Option<Gd<AtlasTexture>> {
        Self::frame_icon(num, 0, Row::Idle, 0)
    }

    /// One frame of companion `num` in colour `colour`.
    pub fn frame_icon(num: u8, colour: u8, row: Row, col: i32) -> Option<Gd<AtlasTexture>> {
        let tex = load(def(num)?.sheet.as_deref()?)?;
        let mut a = AtlasTexture::new_gd();
        a.set_atlas(&tex);
        let y = (i32::from(colour) * Row::COUNT + row as i32) as f32 * CELL;
        a.set_region(Rect2::new(
            Vector2::new(col as f32 * CELL, y),
            Vector2::new(CELL, CELL),
        ));
        Some(a)
    }

    /// Rows of a species' sheet.
    pub fn sheet_rows() -> i32 {
        manifest().colours * Row::COUNT
    }

    /// The accessories' sheet and its lit pixels, each with its number of rows (menus).
    pub fn wear_sheets() -> [Option<(Gd<Texture2D>, i32)>; 2] {
        [WEAR_PATH, WEAR_GLOW_PATH].map(|p| {
            let tex = load(p)?;
            let rows = tex.get_height() / manifest().accessory.cell[1].max(1);
            Some((tex, rows))
        })
    }

    /// Frame of accessory `wears` and its place in the cell of companion `num` (menus: it faces
    /// right).
    pub fn wear_frame(num: u8, wears: u8, row: Row, col: i32) -> Option<(i32, Vector2)> {
        let a = catalog().accessory(wears)?;
        let (at, pivot) = worn_at(&def(num)?.id, &a.at, row as i32, col)?;
        Some(((i32::from(a.num) - 1) * 4 + col, at - pivot))
    }

    /// Accessory `wears` by itself, cut to its pixels.
    pub fn wear_icon(wears: u8) -> Option<Gd<ImageTexture>> {
        let row = i32::from(catalog().accessory(wears)?.num - 1);
        let [w, h] = manifest().accessory.cell;
        made_icon((false, wears), || {
            let all = pixels(WEAR_PATH)?;
            let cell =
                all.get_region(Rect2i::new(Vector2i::new(0, row * h), Vector2i::new(w, h)))?;
            cell.get_region(cell.get_used_rect())
        })
    }

    /// The bare shape of companion `num`, for one not met yet (menus).
    pub fn shape_icon(num: u8) -> Option<Gd<ImageTexture>> {
        let path = def(num)?.sheet.as_deref()?;
        made_icon((true, num), || {
            let cell = Vector2i::new(CELL as i32, CELL as i32);
            let mut img = pixels(path)?.get_region(Rect2i::new(Vector2i::ZERO, cell))?;
            for y in 0..cell.y {
                for x in 0..cell.x {
                    if img.get_pixel(x, y).a > 0.0 {
                        img.set_pixel(x, y, Color::WHITE);
                    }
                }
            }
            Some(img)
        })
    }
}

thread_local! {
    /// Icons made from the sheets' pixels: accessories (false) and shapes (true) by number.
    static ICONS: RefCell<HashMap<(bool, u8), Gd<ImageTexture>>> = RefCell::default();
}

fn made_icon(
    key: (bool, u8),
    make: impl FnOnce() -> Option<Gd<Image>>,
) -> Option<Gd<ImageTexture>> {
    if let Some(t) = ICONS.with(|c| c.borrow().get(&key).cloned()) {
        return Some(t);
    }
    let t = ImageTexture::create_from_image(&make()?)?;
    ICONS.with(|c| c.borrow_mut().insert(key, t.clone()));
    Some(t)
}

fn pixels(path: &str) -> Option<Gd<Image>> {
    let mut img = load(path)?.get_image()?;
    if img.is_compressed() {
        img.decompress();
    }
    img.convert(godot::classes::image::Format::RGBA8);
    Some(img)
}

/// Lets go of the made icons (the game quits).
pub fn release() {
    ICONS.with(|c| c.borrow_mut().clear());
}

/// Where an accessory for anchor `at` (`head` / `neck`) sits on a frame: the anchor in the
/// companion's cell and the accessory's own pivot.
pub(crate) fn worn_at(id: &str, at: &str, row: i32, col: i32) -> Option<(Vector2, Vector2)> {
    let m = manifest();
    let a = m.anchors.get(id)?;
    let list = if at == "head" { &a.head } else { &a.neck };
    let v = |p: &[i32; 2]| Vector2::new(p[0] as f32, p[1] as f32);
    Some((
        v(list.get((row * 4 + col) as usize)?),
        v(m.accessory.pivot.get(at)?),
    ))
}

/// Keeps `slot` in sync with `style` (creating, reconfiguring or removing the companion) as a
/// child of `owner`.
pub fn sync(owner: &mut Gd<Node>, slot: &mut Option<Gd<Companion>>, style: &Style) {
    if style.companion == 0 {
        if let Some(mut c) = slot.take() {
            c.queue_free();
        }
        return;
    }
    // (Every other change of a look comes through here too.)
    if slot.as_ref().is_some_and(|c| {
        let l = &c.bind().look;
        l.companion == style.companion
            && l.companion_name == style.companion_name
            && l.companion_colour == style.companion_colour
            && l.companion_wears == style.companion_wears
            && l.companion_bond == style.companion_bond
    }) {
        return;
    }
    let mut c = slot.take().unwrap_or_else(|| {
        let c = Companion::new_alloc();
        owner.add_child(&c);
        c
    });
    if c.bind_mut().configure(style) {
        *slot = Some(c);
    } else {
        c.queue_free();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_companion_has_its_anchors_and_colours() {
        let m = manifest();
        for e in &catalog().companions {
            assert_eq!(e.colours.len() as i32, m.colours, "{}", e.id);
            let a = m
                .anchors
                .get(&e.id)
                .unwrap_or_else(|| panic!("{}: no anchors", e.id));
            assert_eq!((a.head.len(), a.neck.len()), (16, 16), "{}", e.id);
            for id in &e.wears {
                let acc = catalog().accessory_by_id(id).expect("known accessory");
                for f in 0..16 {
                    assert!(worn_at(&e.id, &acc.at, f / 4, f % 4).is_some());
                }
            }
        }
    }
}
