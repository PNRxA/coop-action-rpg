//! The display pipeline (Settings -> Video; `docs/SETTINGS.md`).
//!
//! - **World at 640x360, always.** The play world is drawn into a 640x360 `SubViewport`
//!   ("WorldView") that shares the root's `World2D` (same physics, same canvas): the root does
//!   not draw the world (`canvas_cull_mask` without [`WORLD_VIS`], the bit `world_root` carries)
//!   and the sub-viewport draws only it. Its texture is shown on a canvas layer below everything
//!   at a whole-number scale, or in fit mode at any scale through nearest or sharp-bilinear
//!   filtering. So the world looks exactly as it did with Godot's `viewport` stretch mode.
//! - **UI at screen resolution.** The root renders at the window's size with
//!   `content_scale_factor = sigma` (logical pixels = world pixels), so every canvas layer
//!   (menus, HUD, windows) is drawn at full resolution: the UI scale can grow pieces by a
//!   third or a half and still land on whole screen pixels.
//! - **Letterbox.** When the window is not a multiple of 640x360 (16:10, ultrawide, 1366x768),
//!   the world and the UI stay 16:9 in the middle and a themed border fills the rest (the menu
//!   backdrop, darkened, and a panel frame): never stretched.
//! - **UI scale.** Every frame each UI canvas layer's top-level pieces are scaled about the
//!   point of the view they hug (`logic::display::grow`): HUD pieces grow, windows that already
//!   fill the view stay as they are.
//!
//! The camera (`nodes/camera.rs`) renders into the sub-viewport (`custom_viewport`); the
//! root's canvas transform is kept equal to it (plus the letterbox offset) so mouse positions
//! and `follow_viewport` layers line up with the world.

use std::cell::{Cell, RefCell};

use godot::builtin::Side;
use godot::classes::control::{LayoutPreset, MouseFilter};
use godot::classes::sub_viewport::UpdateMode;
use godot::classes::texture_rect::{ExpandMode, StretchMode};
use godot::classes::viewport::DefaultCanvasItemTextureFilter;
use godot::classes::window::{ContentScaleMode, ContentScaleStretch};
use godot::classes::{
    CanvasItem, CanvasLayer, ColorRect, Container, Control, INode, NinePatchRect, Node2D, Panel,
    PanelContainer, Shader, ShaderMaterial, SubViewport, TextureRect,
};
use godot::prelude::*;

use crate::logic::display::{self as layout, Layout, Piece, VIEW_H, VIEW_W};

/// Visibility-layer bit of the play world (`world_root`): drawn by the world view only.
pub const WORLD_VIS: u32 = 1 << 1;
/// Bits of what a photo may leave out (`nodes/game/photo.rs`): the world view draws all of them, but for
/// those its mask lacks meanwhile ([`set_mask`]). A node with one of them takes its children along.
pub mod part {
    /// Damage numbers, bubbles, what the developer tools draw: in no photo.
    pub const NEVER: u32 = 1 << 2;
    /// Names, health bars, quest marks, pings, the player's marker.
    pub const NAMES: u32 = 1 << 3;
    /// Other players, with all that hangs on them.
    pub const OTHERS: u32 = 1 << 4;
    /// The player's own companion.
    pub const PET: u32 = 1 << 5;
}
/// Canvas layers of the display itself (below every game layer).
const LAYER_BORDER: i32 = -101;
const LAYER_WORLD: i32 = -100;

thread_local! {
    static DISPLAY: RefCell<Option<Gd<Display>>> = const { RefCell::new(None) };
    static LAYOUT: Cell<Option<Layout>> = const { Cell::new(None) };
    static TIP: RefCell<Tip> = const { RefCell::new(Tip::new(None)) };
}

/// The hint card (`game/hints.rs`), docked at the right edge apart from the other pieces.
struct Tip {
    card: Option<Gd<Control>>,
    /// Where the other pieces were drawn when it was placed.
    others: Vec<(Gd<Control>, Rect2)>,
    /// What was given up so far to show the card at the asked scale ([`tip_squeeze`]).
    squeeze: u8,
    /// Frames until the pieces have laid themselves out for `squeeze`.
    settle: u8,
    /// Height the party list may have, once it has to fold further.
    list_room: Option<f32>,
}

impl Tip {
    const fn new(card: Option<Gd<Control>>) -> Self {
        Self {
            card,
            others: Vec::new(),
            squeeze: 0,
            settle: 0,
            list_room: None,
        }
    }
}

/// Room to make for the hint card, for as long as it is up: 1 = the party list folds its
/// members in other zones into one row, 2 = the card also drops its last line, 3 = the list
/// folds further ([`tip_list_room`]).
pub fn tip_squeeze() -> u8 {
    TIP.with(|t| t.borrow().squeeze)
}

/// The height (at 100 %) that leaves the hint card its room under the party list, when that has
/// to fold its members in this zone too.
pub fn tip_list_room() -> Option<f32> {
    TIP.with(|t| t.borrow().list_room)
}

/// The HUD is still making room for the hint card: it has no place of its own yet.
pub fn tip_settling() -> bool {
    TIP.with(|t| t.borrow().settle > 0)
}

/// Meta of a piece that hangs from the top edge at every UI scale, however tall it is.
const HANGS: &str = "ui_hangs";

/// Meta of a piece that asks for less than the UI scale.
const HELD: &str = "ui_held";

/// Meta of a piece that steps aside where the firm ones have no room at the UI scale.
const YIELDS: &str = "ui_yields";

/// Rather than hold back the player frame, `c` goes out of sight for as long as it is in the way.
pub fn yields(c: &mut Gd<Control>) {
    c.set_meta(YIELDS, &true.to_variant());
}

/// `c` stays at 100 % whatever the UI scale. Returns how far what stands above it has grown.
pub fn stays_small(c: &mut Gd<Control>) -> f32 {
    c.set_meta(HELD, &1.0f32.to_variant());
    current().ui_scale.max(1.0)
}

/// Places the panel of an event or trial tracker (`logic::display::tracker_lane`); returns the
/// width for its lines and whether it has room only for the short form. Firm (at the UI scale,
/// `firm_issues` tells when not) but under a dialogue box.
pub fn place_tracker(panel: &mut Gd<PanelContainer>, dialogue: bool) -> (f32, bool) {
    let l = current();
    let (x, w, short) = layout::tracker_lane(l.ui_scale);
    let mut c = panel.clone().upcast::<Control>();
    hang(&mut c, !dialogue);
    c.set_meta(HELD, &l.ui_scale.to_variant());
    c.set_custom_minimum_size(Vector2::new(w, 0.0));
    c.reset_size();
    c.set_position(Vector2::new(x, 2.0));
    (w - 8.0, short)
}

/// Places `panel` in the tracker's lane, `y` px down the screen (as drawn); returns its width at 100 %.
pub fn place_in_lane(panel: &mut Gd<PanelContainer>, y: f32) -> f32 {
    let l = current();
    let (x, w, _) = layout::tracker_lane(l.ui_scale);
    let mut c = panel.clone().upcast::<Control>();
    hang(&mut c, false);
    c.set_meta(HELD, &l.ui_scale.to_variant());
    // (It grows about the top edge.)
    c.set_position(Vector2::new(x, (y / l.ui_scale.max(1.0)).round()));
    w
}

/// `c` is placed and scaled like any other piece again.
pub fn unhang(c: &mut Gd<Control>) {
    for m in [HANGS, HELD] {
        if c.has_meta(m) {
            c.remove_meta(m);
        }
    }
}

/// The firm pieces ([`hang`]) on screen that are not at the asked UI scale (the UI tour).
pub fn firm_issues() -> Vec<String> {
    DISPLAY.with(|d| {
        d.borrow()
            .as_ref()
            .map_or_else(Vec::new, |d| d.bind().behind.clone())
    })
}

/// `c` keeps hugging the top edge as it grows downwards. `firm`: other pieces give way to it.
pub fn hang(c: &mut Gd<Control>, firm: bool) {
    c.set_meta(HANGS, &firm.to_variant());
}

/// The card to dock at the right edge from now on (a direct child of its canvas layer).
pub fn set_tip(card: Option<Gd<Control>>) {
    TIP.with(|t| *t.borrow_mut() = Tip::new(card));
}

/// The hint card and `body` (a rectangle of the world), both in the UI's 640x360 coordinates.
pub fn tip_and(body: crate::logic::math::Rect) -> Option<[crate::logic::math::Rect; 2]> {
    use crate::logic::math::Rect;
    let card = TIP.with(|t| t.borrow().card.clone())?;
    let (p, s) = (card.get_position(), card.get_size() * card.get_scale());
    Some([Rect::new(p.x, p.y, s.x, s.y), on_ui(body)?])
}

/// A rectangle of the world in the UI's 640x360 coordinates.
pub fn on_ui(body: crate::logic::math::Rect) -> Option<crate::logic::math::Rect> {
    use crate::logic::math::Rect;
    let view = world_viewport()?.get_canvas_transform();
    let l = current();
    let at = view * Vector2::new(body.pos.x, body.pos.y) + Vector2::new(l.origin.0, l.origin.1)
        - Vector2::new(l.ui_origin.0, l.ui_origin.1);
    let k = l.ui_layer_scale;
    let zoom = view.scale();
    Some(Rect::new(
        at.x / k,
        at.y / k,
        body.size.x * zoom.x / k,
        body.size.y * zoom.y / k,
    ))
}

/// What is wrong with the place of the hint card on screen (the UI tour): it has to be up, in
/// the view, right of where the player fights, on top of no other piece and at the UI scale.
pub fn tip_issues() -> Vec<String> {
    const PLAY_RIGHT: f32 = 400.0;
    TIP.with(|t| {
        let t = t.borrow();
        let Some(c) = t.card.as_ref().filter(|c| c.is_visible()) else {
            return vec!["no hint card on screen".to_owned()];
        };
        let r = Rect2::new(c.get_position(), c.get_size() * c.get_scale());
        godot_print!("[display] hint card at {r:?}, scale {}", c.get_scale().x);
        let mut out = Vec::new();
        if r.position.x < PLAY_RIGHT
            || r.position.y < 0.0
            || r.end().x > VIEW_W
            || r.end().y > VIEW_H
        {
            out.push(format!("hint card out of its place: {r:?}"));
        }
        if c.get_scale().x < ui_scale() - 1e-3 {
            out.push(format!(
                "hint card at {:.0} %, not the UI scale",
                c.get_scale().x * 100.0
            ));
        }
        for (o, or) in t.others.iter().filter(|(o, _)| o.is_instance_valid()) {
            if r.intersects(*or) {
                out.push(format!("hint card {r:?} on {} {or:?}", o.get_path()));
            }
        }
        out
    })
}

/// The current layout (defaults to 640x360 at 1x before the display is up).
pub fn current() -> Layout {
    LAYOUT.with(Cell::get).unwrap_or_default()
}

/// The UI scale in effect (1 = 100 %).
pub fn ui_scale() -> f32 {
    current().ui_scale
}

/// The world view, for the camera.
pub fn world_viewport() -> Option<Gd<SubViewport>> {
    DISPLAY.with(|d| d.borrow().as_ref().and_then(|d| d.bind().sv.clone()))
}

/// The [`part`]s the world view leaves out (0: none).
pub fn set_mask(without: u32) {
    if let Some(mut sv) = world_viewport() {
        sv.set_canvas_cull_mask(!without);
    }
}

/// The other players and what is theirs are to be seen (a photo may be without them).
pub fn shows_others() -> bool {
    mask() & part::OTHERS == 0
}

pub fn mask() -> u32 {
    world_viewport().map_or(0, |sv| !sv.get_canvas_cull_mask())
}

/// Shows `texture` (640x360) in place of the world view's own (`None`: that again).
pub fn show_instead(texture: Option<Gd<godot::classes::Texture2D>>) {
    DISPLAY.with(|d| {
        let mut d = d.borrow_mut();
        let Some(d) = d.as_mut() else { return };
        let mut d = d.bind_mut();
        let own = d.sv.as_ref().and_then(|sv| sv.get_texture());
        if let (Some(tr), Some(t)) = (&mut d.world_rect, texture.or(own.map(|t| t.upcast()))) {
            tr.set_texture(&t);
        }
    });
}

/// Marks `world_root` as the play world: drawn by the world view, not by the root.
pub fn adopt_world(world_root: &mut Gd<Node2D>) {
    world_root.set_visibility_layer(WORLD_VIS);
    DISPLAY.with(|d| {
        if let Some(d) = d.borrow_mut().as_mut() {
            d.bind_mut().world = Some(world_root.clone());
        }
    });
}

/// Re-reads the settings (called when Video settings change).
pub fn refresh() {
    DISPLAY.with(|d| {
        if let Some(d) = d.borrow_mut().as_mut() {
            d.bind_mut().dirty = true;
        }
    });
}

/// Adds the display node under `parent` (the game root). Once.
pub fn install(parent: &mut Gd<Node>) {
    if DISPLAY.with(|d| d.borrow().is_some()) {
        return;
    }
    let mut d = Display::new_alloc();
    d.set_name("Display");
    // Last in every frame: after the camera moved and the HUD laid itself out.
    d.set_process_priority(i32::MAX - 8);
    parent.add_child(&d);
    DISPLAY.with(|c| *c.borrow_mut() = Some(d));
}

/// Drops the static reference (shutdown).
pub fn release() {
    DISPLAY.with(|d| d.borrow_mut().take());
    set_tip(None);
}

const SHARP_BILINEAR: &str = r#"
shader_type canvas_item;
// Sharp bilinear: scale up by a whole number with nearest neighbour, smooth only the rest.
uniform vec2 tex_size = vec2(640.0, 360.0);
uniform float scale = 1.0;
void fragment() {
    vec2 texel = UV * tex_size;
    float pre = max(floor(scale), 2.0);
    float range = 0.5 - 0.5 / pre;
    vec2 base = floor(texel);
    vec2 d = fract(texel) - 0.5;
    vec2 f = (d - clamp(d, -range, range)) * pre + 0.5;
    COLOR = texture(TEXTURE, (base + f) / tex_size);
}
"#;

#[derive(GodotClass)]
#[class(base = Node, init)]
pub struct Display {
    base: Base<Node>,
    sv: Option<Gd<SubViewport>>,
    world_layer: Option<Gd<CanvasLayer>>,
    world_rect: Option<Gd<TextureRect>>,
    sharp: Option<Gd<ShaderMaterial>>,
    border_layer: Option<Gd<CanvasLayer>>,
    border_bg: Option<Gd<TextureRect>>,
    border_frame: Option<Gd<NinePatchRect>>,
    border_dim: Option<Gd<ColorRect>>,
    world: Option<Gd<Node2D>>,
    world_on: bool,
    layers: Vec<Gd<CanvasLayer>>,
    /// Controls that joined the tree this frame, with the plain typeface: many are given their
    /// size and type right after, so they are looked at once more.
    fresh: Vec<Gd<Control>>,
    /// Window size and settings the layout was made for.
    made_for: Option<(Vector2i, bool, u16, bool)>,
    dirty: bool,
    /// UI scale applied last frame (a pass at 1 resets what a larger one scaled).
    last_scale: f32,
    /// Pieces at the asked scale / pieces, last pass.
    scaled: (usize, usize),
    /// Firm pieces below the asked scale, last pass.
    behind: Vec<String>,
}

fn is_plain_control(c: &Gd<Control>) -> bool {
    c.get_class() == "Control"
}

/// A control that dims or covers most of the view (the backdrop of a modal screen).
fn is_backdrop(c: &Gd<Control>) -> bool {
    let s = c.get_size();
    if s.x * s.y < VIEW_W * VIEW_H * 0.6 {
        return false;
    }
    c.clone().try_cast::<ColorRect>().is_ok()
        || c.clone().try_cast::<TextureRect>().is_ok()
        || c.clone().try_cast::<Panel>().is_ok()
}

/// Where a piece actually draws, in its parent's coordinates: its own rect for anything that
/// draws (panels, labels, textures), the union of its visible children for plain holders and
/// layout containers (a wide `CenterContainer` around a small prompt is only the prompt).
fn visual_rect(c: &Gd<Control>, depth: u32) -> Option<Rect2> {
    let pos = c.get_position();
    let size = c.get_size();
    let own = Rect2::new(pos, size);
    if c.get_modulate().a * c.get_self_modulate().a < 0.05 {
        return None;
    }
    // Full-view overlays (fades, flashes, vignettes) are not pieces: they cover everything.
    if size.x >= VIEW_W * 0.9 && size.y >= VIEW_H * 0.9 && !is_plain_control(c) {
        return None;
    }
    if let Ok(cr) = c.clone().try_cast::<ColorRect>()
        && cr.get_color().a < 0.05
    {
        return None;
    }
    if let Ok(l) = c.clone().try_cast::<godot::classes::Label>()
        && l.get_text().is_empty()
    {
        return None;
    }
    let transparent = (is_plain_control(c)
        || (c.clone().try_cast::<Container>().is_ok()
            && c.clone().try_cast::<PanelContainer>().is_err()))
        && depth < 4;
    if !transparent {
        return (size.x >= 1.0 && size.y >= 1.0).then_some(own);
    }
    let mut r: Option<Rect2> = None;
    for ch in c.get_children().iter_shared() {
        let Ok(ch) = ch.try_cast::<Control>() else {
            continue;
        };
        if !ch.is_visible() || ch.get_modulate().a < 0.05 {
            continue;
        }
        let Some(cr) = visual_rect(&ch, depth + 1) else {
            continue;
        };
        let cr = Rect2::new(pos + cr.position, cr.size);
        r = Some(match r {
            Some(a) => a.merge(cr),
            None => cr,
        });
    }
    r
}

fn set_piece_scale(c: &mut Gd<Control>, f: f32, pivot: Vector2) {
    let want = Vector2::new(f, f);
    if (f - 1.0).abs() < 1e-4 {
        if c.get_scale() != Vector2::ONE {
            c.set_scale(Vector2::ONE);
        }
        return;
    }
    let local = pivot - c.get_position();
    if c.get_pivot_offset() != local {
        c.set_pivot_offset(local);
    }
    if c.get_scale() != want {
        c.set_scale(want);
    }
}

fn r4(r: Rect2) -> (f32, f32, f32, f32) {
    (r.position.x, r.position.y, r.size.x, r.size.y)
}

/// The UI scale pass over every UI layer: windows of modal screens grow as far as they fit;
/// everything else (HUD pieces, toasts, prompts, trackers, non-modal panels) is planned
/// together so no two pieces that were apart at 100 % end up on top of each other
/// (`logic::display::plan`). Returns (pieces at the asked scale, pieces).
///
/// The hint card is no part of that plan (a list next to it would shrink each time a hint
/// comes up): it takes the room the others leave at the right edge.
fn scale_ui(
    layers: &[Gd<CanvasLayer>],
    want: f32,
    whole: f32,
    mut tip: Option<Gd<Control>>,
) -> (usize, usize, Vec<String>) {
    let mut free: Vec<(Gd<Control>, Rect2)> = Vec::new();
    for layer in layers {
        for child in layer.get_children().iter_shared() {
            let Ok(mut c) = child.try_cast::<Control>() else {
                continue;
            };
            if !c.is_visible() || tip.as_ref() == Some(&c) {
                continue;
            }
            let size = c.get_size();
            let holder = is_plain_control(&c)
                && size.x >= VIEW_W * 0.9
                && size.y >= VIEW_H * 0.9
                && c.get_position().length() < 1.0;
            if !holder {
                if let Some(r) = visual_rect(&c, 0) {
                    let r = ink(&c, r);
                    free.push((c, r));
                } else {
                    set_piece_scale(&mut c, 1.0, Vector2::ZERO);
                }
                continue;
            }
            if c.get_scale() != Vector2::ONE {
                c.set_scale(Vector2::ONE);
            }
            let kids: Vec<Gd<Control>> = c
                .get_children()
                .iter_shared()
                .filter_map(|n| n.try_cast::<Control>().ok())
                .collect();
            let modal = kids.iter().any(|k| k.is_visible() && is_backdrop(k));
            if modal {
                // A modal screen: its windows (panels, containers) grow as far as they fit and
                // keep clear of its other pieces (titles, art), which stay.
                let mut pieces: Vec<(Gd<Control>, Rect2, f32)> = Vec::new();
                for mut k in kids {
                    if !k.is_visible() || is_backdrop(&k) {
                        continue;
                    }
                    let windowish = k.clone().try_cast::<PanelContainer>().is_ok()
                        || k.clone().try_cast::<Panel>().is_ok()
                        || k.clone().try_cast::<Container>().is_ok();
                    match visual_rect(&k, 0) {
                        Some(r) => pieces.push((k, r, if windowish { want } else { 1.0 })),
                        None => set_piece_scale(&mut k, 1.0, Vector2::ZERO),
                    }
                }
                let rects: Vec<_> = pieces.iter().map(|(_, r, _)| r4(*r)).collect();
                let wants: Vec<f32> = pieces.iter().map(|(_, _, w)| *w).collect();
                for ((mut k, _, _), (f, p)) in pieces
                    .into_iter()
                    .zip(layout::plan_each(&rects, &wants, whole))
                {
                    set_piece_scale(&mut k, f, Vector2::new(p.0, p.1));
                }
                continue;
            }
            for mut k in kids {
                if !k.is_visible() || is_backdrop(&k) {
                    continue;
                }
                if k.has_meta(YIELDS) {
                    // (Counted while out of sight too, or it would come straight back.)
                    let r = Rect2::new(k.get_position(), k.get_size());
                    free.push((k, r));
                } else if let Some(r) = visual_rect(&k, 0) {
                    let r = ink(&k, r);
                    free.push((k, r));
                } else {
                    set_piece_scale(&mut k, 1.0, Vector2::ZERO);
                }
            }
        }
    }
    let mut pieces: Vec<Piece> = free
        .iter()
        .map(|(c, r)| {
            let held = c.has_meta(HELD).then(|| c.get_meta(HELD).to::<f32>());
            let p = Piece {
                held: held.is_some(),
                ..Piece::new(r4(*r), held.map_or(want, |h| h.min(want)))
            };
            if !c.has_meta(HANGS) {
                return p;
            }
            Piece {
                firm: c.get_meta(HANGS).booleanize(),
                ..p.hung()
            }
        })
        .collect();
    let mut plan = layout::plan_pieces(&pieces, whole);
    let held_back = pieces
        .iter()
        .zip(&plan)
        .any(|(p, (f, _))| p.firm && *f < p.want - 1e-3);
    let mut i = 0;
    while i < free.len() {
        let c = &mut free[i].0;
        if !c.has_meta(YIELDS) {
            i += 1;
            continue;
        }
        let a = if held_back { 0.0 } else { 1.0 };
        if c.get_modulate().a != a {
            c.set_modulate(Color::from_rgba(1.0, 1.0, 1.0, a));
        }
        if held_back {
            free.remove(i);
            pieces.remove(i);
        } else {
            i += 1;
        }
    }
    if held_back {
        plan = layout::plan_pieces(&pieces, whole);
    }
    if let Some(tip) = &mut tip {
        plan = dock_tip(tip, &free, &pieces, plan, want, whole);
    }
    let mut full = 0;
    let mut behind = Vec::new();
    for ((c, _), (p, (f, _))) in free.iter().zip(pieces.iter().zip(&plan)) {
        // (The scale asked for by the player, not what the piece settled for.)
        if p.firm && *f < want - 1e-3 {
            behind.push(format!("{} at {:.0} %", c.get_path(), f * 100.0));
        }
    }
    if std::env::var_os("COOP_UI_PLAN_DEBUG").is_some() {
        for ((c, r), (f, p)) in free.iter().zip(&plan) {
            godot_print!("[display] piece {} {r:?} -> {f} about {p:?}", c.get_path());
        }
    }
    for ((mut c, _), (f, p)) in free.into_iter().zip(plan) {
        if (f - want).abs() < 1e-4 {
            full += 1;
        }
        set_piece_scale(&mut c, f, Vector2::new(p.0, p.1));
    }
    (full, pieces.len(), behind)
}

/// Where the text of a one-line label is drawn: a banner's box is much wider than its words.
fn ink(c: &Gd<Control>, r: Rect2) -> Rect2 {
    use godot::classes::text_server::AutowrapMode;
    use godot::global::HorizontalAlignment as H;
    let Ok(l) = c.clone().try_cast::<godot::classes::Label>() else {
        return r;
    };
    if l.get_autowrap_mode() != AutowrapMode::OFF {
        return r;
    }
    let w = super::theme::text_width(&l, &l.get_text().to_string()).min(r.size.x);
    let x = match l.get_horizontal_alignment() {
        H::CENTER => (r.size.x - w) / 2.0,
        H::RIGHT => r.size.x - w,
        _ => 0.0,
    };
    Rect2::new(r.position + Vector2::new(x, 0.0), Vector2::new(w, r.size.y))
}

/// Frames the HUD gets to lay itself out after a [`tip_squeeze`] (the old rows of the party list
/// go a frame after the new ones come).
const SETTLE: u8 = 2;

/// Docks the hint card among the `free` pieces as planned. Short of room at the asked scale,
/// the least important things on its column go first ([`tip_squeeze`]), then the card's own
/// scale. When it has no room even at 100 %, the grown pieces above it (a long party list) step
/// down until it has.
fn dock_tip(
    tip: &mut Gd<Control>,
    free: &[(Gd<Control>, Rect2)],
    pieces: &[Piece],
    mut plan: Vec<(f32, (f32, f32))>,
    want: f32,
    whole: f32,
) -> Vec<(f32, (f32, f32))> {
    let size = tip.get_combined_minimum_size();
    let mut pieces = pieces.to_vec();
    let place = loop {
        let others: Vec<Rect2> = free
            .iter()
            .zip(&plan)
            .map(|((c, r), (f, p))| {
                let r = ink(c, *r);
                let p = Vector2::new(p.0, p.1);
                Rect2::new(p + (r.position - p) * *f, r.size * *f)
            })
            .collect();
        let drawn: Vec<_> = others.iter().map(|r| r4(*r)).collect();
        let place = layout::dock_right((size.x, size.y), &drawn, want, whole);
        let mut lower = false;
        let short = place.is_none_or(|(f, _)| f < want - 1e-4);
        let settling = TIP.with(|t| {
            let t = &mut *t.borrow_mut();
            if !short {
                t.settle = 0;
                return false;
            }
            if t.settle > 0 {
                t.settle -= 1;
            } else if t.squeeze < 3 {
                t.squeeze += 1;
                if t.squeeze == 3 {
                    let y = super::combat_hud::PARTY_Y;
                    t.list_room = Some(layout::room_above((size.x, size.y), &drawn, want, y));
                }
                t.settle = SETTLE;
            } else {
                return false;
            }
            true
        });
        if place.is_none() && !settling {
            for (i, r) in drawn.iter().enumerate() {
                let above =
                    r.0 + r.2 > VIEW_W - layout::EDGE - size.x && r.1 + r.3 / 2.0 < VIEW_H / 2.0;
                if above && plan[i].0 > 1.0 + 1e-4 {
                    pieces[i].want = layout::step_down(plan[i].0, whole);
                    lower = true;
                }
            }
        }
        if !lower {
            TIP.with(|t| {
                t.borrow_mut().others = free.iter().map(|(c, _)| c.clone()).zip(others).collect();
            });
            break place;
        }
        plan = layout::plan_pieces(&pieces, whole);
    };
    // (No room at all: under the zone name, the UI tour reports it.)
    let (f, at) = place.unwrap_or((1.0, (VIEW_W - layout::EDGE - size.x, 30.0)));
    tip.set_size(size);
    tip.set_pivot_offset(Vector2::ZERO);
    tip.set_scale(Vector2::new(f, f));
    tip.set_position(Vector2::new(at.0, at.1));
    plan
}

impl Display {
    fn settings_key() -> (bool, u16, bool) {
        super::prefs::display_key()
    }

    fn build(&mut self) {
        let tree = self.base().get_tree();
        let mut root = tree.get_root();
        // The root draws everything but the world, at the window's resolution.
        // (Companions place themselves: they hang on the canvas, not on `world_root`.)
        root.set_canvas_cull_mask(!(WORLD_VIS | part::OTHERS | part::PET));
        let mut sv = SubViewport::new_alloc();
        sv.set_name("WorldView");
        sv.set_size(Vector2i::new(VIEW_W as i32, VIEW_H as i32));
        sv.set_disable_3d(true);
        sv.set_snap_2d_transforms_to_pixel(true);
        sv.set_snap_2d_vertices_to_pixel(true);
        sv.set_default_canvas_item_texture_filter(DefaultCanvasItemTextureFilter::NEAREST);
        sv.set_update_mode(UpdateMode::DISABLED);
        sv.set_as_audio_listener_2d(true);
        if let Some(w) = root.get_world_2d() {
            sv.set_world_2d(&w);
        }
        self.base_mut().add_child(&sv);

        // Border (below the world): the menu backdrop, darkened, and a frame.
        let mut bl = CanvasLayer::new_alloc();
        bl.set_name("DisplayBorder");
        bl.set_layer(LAYER_BORDER);
        let mut bg = TextureRect::new_alloc();
        if let Some(t) = super::theme::texture(super::theme::UI_MENU_BACKGROUND) {
            bg.set_texture(&t);
        }
        bg.set_expand_mode(ExpandMode::IGNORE_SIZE);
        bg.set_stretch_mode(StretchMode::TILE);
        bg.set_mouse_filter(MouseFilter::IGNORE);
        bl.add_child(&bg);
        let mut dim = ColorRect::new_alloc();
        dim.set_color(super::theme::alpha(super::theme::COL_SHADE, 0.72));
        dim.set_mouse_filter(MouseFilter::IGNORE);
        bl.add_child(&dim);
        let mut frame = NinePatchRect::new_alloc();
        if let Some(t) = super::theme::texture("res://assets/ui/panel.png") {
            frame.set_texture(&t);
        }
        for side in [Side::LEFT, Side::TOP, Side::RIGHT, Side::BOTTOM] {
            frame.set_patch_margin(side, super::theme::PANEL_MARGIN);
        }
        frame.set_draw_center(false);
        frame.set_mouse_filter(MouseFilter::IGNORE);
        bl.add_child(&frame);
        bl.set_visible(false);
        self.base_mut().add_child(&bl);

        let mut wl = CanvasLayer::new_alloc();
        wl.set_name("WorldDisplay");
        wl.set_layer(LAYER_WORLD);
        let mut tr = TextureRect::new_alloc();
        tr.set_name("World");
        tr.set_texture(&sv.get_texture().unwrap());
        tr.set_expand_mode(ExpandMode::IGNORE_SIZE);
        tr.set_stretch_mode(StretchMode::SCALE);
        tr.set_mouse_filter(MouseFilter::IGNORE);
        tr.set_size(Vector2::new(VIEW_W, VIEW_H));
        wl.add_child(&tr);
        wl.set_visible(false);
        self.base_mut().add_child(&wl);

        let mut shader = Shader::new_gd();
        shader.set_code(SHARP_BILINEAR);
        let mut mat = ShaderMaterial::new_gd();
        mat.set_shader(&shader);

        self.sv = Some(sv);
        self.world_layer = Some(wl);
        self.world_rect = Some(tr);
        self.sharp = Some(mat);
        self.border_layer = Some(bl);
        self.border_bg = Some(bg);
        self.border_dim = Some(dim);
        self.border_frame = Some(frame);
        self.dirty = true;

        // Every canvas layer that joins the tree is a UI layer to place and scale.
        let gd = self.to_gd();
        tree.signals()
            .node_added()
            .connect_other(&gd, |d: &mut Self, n: Gd<Node>| {
                match n.try_cast::<CanvasLayer>() {
                    Ok(l) => d.layers.push(l),
                    Err(n) => {
                        // High contrast and the plain typeface on controls built with fixed
                        // colours, sizes or the outlined font.
                        if (super::prefs::high_contrast() || super::theme::plain())
                            && let Ok(c) = n.try_cast::<Control>()
                        {
                            super::theme::adapt_one(c.clone());
                            if super::theme::plain() {
                                d.fresh.push(c);
                            }
                        }
                    }
                }
            });
        let mut found = Vec::new();
        collect_layers(root.upcast(), &mut found);
        self.layers = found;
    }

    fn relayout(&mut self) {
        let tree = self.base().get_tree();
        let mut root = tree.get_root();
        let size = root.get_size();
        let (integer, percent, nearest) = Self::settings_key();
        let key = (size, integer, percent, nearest);
        if !self.dirty && self.made_for == Some(key) {
            return;
        }
        self.dirty = false;
        self.made_for = Some(key);
        // Headless (tests): nothing is drawn and the window is a 64x64 stub; lay out as a
        // 1280x720 window on a 640x360 canvas, as Godot's viewport stretch mode did.
        let headless = godot::classes::DisplayServer::singleton().get_name() == "headless";
        let w = if headless {
            (2.0 * VIEW_W, 2.0 * VIEW_H)
        } else {
            (size.x as f32, size.y as f32)
        };
        let base = layout::compute(w, integer, 1.0);
        let ui = crate::logic::prefs::effective_ui_scale(percent, base.whole);
        super::theme::set_window(w.0, w.1, ui);
        let l = layout::compute(w, integer, ui);
        LAYOUT.with(|c| c.set(Some(l)));
        if headless {
            root.set_content_scale_mode(ContentScaleMode::VIEWPORT);
            root.set_content_scale_size(Vector2i::new(VIEW_W as i32, VIEW_H as i32));
            root.set_content_scale_factor(1.0);
        } else {
            root.set_content_scale_mode(ContentScaleMode::DISABLED);
            root.set_content_scale_stretch(ContentScaleStretch::FRACTIONAL);
            root.set_content_scale_factor(l.sigma);
        }
        let origin = Vector2::new(l.origin.0, l.origin.1);
        if let Some(tr) = &mut self.world_rect {
            tr.set_position(origin);
            tr.set_size(Vector2::new(VIEW_W, VIEW_H));
            let fractional = (l.sigma - l.sigma.round()).abs() > 1e-4;
            if fractional && !nearest {
                if let Some(m) = &mut self.sharp {
                    m.set_shader_parameter("scale", &l.sigma.to_variant());
                    tr.set_material(&*m);
                }
                tr.set_texture_filter(godot::classes::canvas_item::TextureFilter::LINEAR);
            } else {
                tr.set_material(Option::<&Gd<godot::classes::Material>>::None);
                tr.set_texture_filter(godot::classes::canvas_item::TextureFilter::NEAREST);
            }
        }
        if let Some(bl) = &mut self.border_layer {
            bl.set_visible(l.letterboxed && self.world_on);
        }
        let canvas = Vector2::new(l.canvas.0, l.canvas.1);
        for c in [
            self.border_bg.clone().map(|c| c.upcast::<Control>()),
            self.border_dim.clone().map(|c| c.upcast::<Control>()),
        ]
        .into_iter()
        .flatten()
        {
            let mut c = c;
            c.set_position(Vector2::ZERO);
            c.set_size(canvas);
        }
        if let Some(f) = &mut self.border_frame {
            f.set_position(origin - Vector2::new(4.0, 4.0));
            f.set_size(Vector2::new(VIEW_W + 8.0, VIEW_H + 8.0));
        }
        godot_print!(
            "[display] window {}x{} -> {}x world{} at ({:.1},{:.1}), UI {:.0}% (asked {percent}%){}",
            size.x,
            size.y,
            if (l.sigma - l.sigma.round()).abs() < 1e-4 {
                format!("{}", l.sigma)
            } else {
                format!("{:.3}", l.sigma)
            },
            if integer { "" } else { " (fit)" },
            l.origin.0,
            l.origin.1,
            l.ui_scale * 100.0,
            if l.letterboxed { ", bordered" } else { "" }
        );
    }

    /// Shows the world view while a world exists.
    fn sync_world(&mut self) {
        let alive = self
            .world
            .as_ref()
            .is_some_and(|w| w.is_instance_valid() && w.is_inside_tree());
        if !alive {
            self.world = None;
        }
        if alive != self.world_on {
            self.world_on = alive;
            if let Some(sv) = &mut self.sv {
                sv.set_update_mode(if alive {
                    UpdateMode::ALWAYS
                } else {
                    UpdateMode::DISABLED
                });
            }
            if let Some(wl) = &mut self.world_layer {
                wl.set_visible(alive);
            }
            if let Some(bl) = &mut self.border_layer {
                bl.set_visible(alive && current().letterboxed);
            }
        }
        if !alive {
            return;
        }
        // Mouse positions and follow-the-view layers use the root's canvas transform.
        let Some(sv) = self.sv.as_ref() else {
            return;
        };
        let tree = self.base().get_tree();
        let l = current();
        let t = sv.get_canvas_transform();
        let shifted =
            Transform2D::from_cols(t.a, t.b, t.origin + Vector2::new(l.origin.0, l.origin.1));
        let mut root = tree.get_root();
        if root.get_canvas_transform() != shifted {
            root.set_canvas_transform(shifted);
        }
    }

    /// Places every UI canvas layer on the 16:9 UI rectangle and scales its pieces.
    fn place_layers(&mut self) {
        let l = current();
        let origin = Vector2::new(l.ui_origin.0, l.ui_origin.1);
        let scale = Vector2::new(l.ui_layer_scale, l.ui_layer_scale);
        let want = l.ui_scale;
        let reset_pass = (self.last_scale - 1.0).abs() > 1e-4 && (want - 1.0).abs() < 1e-4;
        self.last_scale = want;
        self.layers.retain(|x| x.is_instance_valid());
        let own = [LAYER_BORDER, LAYER_WORLD];
        let grow = (want - 1.0).abs() > 1e-4 || reset_pass;
        // The hint card is docked at every scale, 100 % too.
        let tip = TIP.with(|t| t.borrow().card.clone());
        let tip = tip.filter(|c| c.is_instance_valid() && c.is_visible_in_tree());
        let mut scaled_layers = Vec::new();
        let layers = std::mem::take(&mut self.layers);
        for layer in &layers {
            let mut layer = layer.clone();
            if !layer.is_inside_tree() || own.contains(&layer.get_layer()) {
                continue;
            }
            // Layers that follow the world (prompts drawn at world positions) use the root's
            // canvas transform instead.
            if layer.is_following_viewport() {
                continue;
            }
            if layer.get_offset() != origin {
                layer.set_offset(origin);
            }
            if layer.get_scale() != scale {
                layer.set_scale(scale);
            }
            // Full-view roots: anchors would stretch them over the whole window.
            for child in layer.get_children().iter_shared() {
                if let Ok(mut c) = child.try_cast::<Control>()
                    && c.get_anchor(Side::RIGHT) > 0.99
                    && c.get_anchor(Side::BOTTOM) > 0.99
                {
                    c.set_anchors_preset(LayoutPreset::TOP_LEFT);
                    c.set_position(Vector2::ZERO);
                    c.set_size(Vector2::new(VIEW_W, VIEW_H));
                }
            }
            // The debug overlay keeps its size.
            if (grow || tip.is_some()) && layer.is_visible() && layer.get_layer() < 100 {
                scaled_layers.push(layer);
            }
        }
        self.layers = layers;
        if grow || tip.is_some() {
            // Draw order: lower layers first (the plan lets later pieces give way first on a
            // tie).
            scaled_layers.sort_by_key(|l| l.get_layer());
            let (full, all, behind) = scale_ui(&scaled_layers, want, l.whole, tip);
            self.scaled = (full, all);
            self.behind = behind;
        }
    }
}

/// Where the pieces of the HUD are drawn right now (UI scale included), for something that has to
/// find a free place (the sound captions). Layers from 100 on are not pieces.
pub fn drawn_pieces() -> Vec<crate::logic::math::Rect> {
    let Some(layers) = DISPLAY.with(|d| d.borrow().as_ref().map(|d| d.bind().layers.clone()))
    else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let mut add = |c: &Gd<Control>| {
        if !c.is_visible() || is_backdrop(c) {
            return;
        }
        if let Some(r) = visual_rect(c, 0).map(|r| ink(c, r)) {
            let local = Rect2::new(r.position - c.get_position(), r.size);
            let r = c.get_transform() * local;
            out.push(crate::logic::math::Rect::new(
                r.position.x,
                r.position.y,
                r.size.x,
                r.size.y,
            ));
        }
    };
    for l in layers {
        if !l.is_instance_valid()
            || !l.is_inside_tree()
            || !l.is_visible()
            || l.is_following_viewport()
            || !(0..100).contains(&l.get_layer())
        {
            continue;
        }
        for c in l.get_children().iter_shared() {
            let Ok(c) = c.try_cast::<Control>() else {
                continue;
            };
            if is_plain_control(&c) && c.get_size().x >= VIEW_W * 0.9 {
                for k in c.get_children().iter_shared() {
                    if let Ok(k) = k.try_cast::<Control>()
                        && c.is_visible()
                    {
                        add(&k);
                    }
                }
            } else {
                add(&c);
            }
        }
    }
    out
}

/// Pieces at the asked UI scale / pieces on screen (the UI tour logs it).
pub fn scaled_counts() -> (usize, usize) {
    DISPLAY.with(|d| d.borrow().as_ref().map_or((0, 0), |d| d.bind().scaled))
}

fn collect_layers(n: Gd<Node>, out: &mut Vec<Gd<CanvasLayer>>) {
    if let Ok(l) = n.clone().try_cast::<CanvasLayer>() {
        out.push(l);
    }
    for c in n.get_children().iter_shared() {
        // The world view has its own canvas.
        if c.clone().try_cast::<SubViewport>().is_ok() {
            continue;
        }
        collect_layers(c, out);
    }
}

#[godot_api]
impl INode for Display {
    fn ready(&mut self) {
        self.last_scale = 1.0;
        self.build();
    }

    fn process(&mut self, _dt: f64) {
        for c in self.fresh.drain(..) {
            if c.is_instance_valid() && c.is_inside_tree() {
                super::theme::adapt_one(c);
            }
        }
        self.relayout();
        self.sync_world();
        self.place_layers();
    }

    fn exit_tree(&mut self) {
        release();
    }
}

/// True when `c` is drawn by the root (not in the world).
pub fn is_ui(c: &Gd<CanvasItem>) -> bool {
    c.get_visibility_layer() & WORLD_VIS == 0
}
