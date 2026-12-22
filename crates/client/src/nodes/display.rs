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

use crate::logic::display::{self as layout, Layout, VIEW_H, VIEW_W};

/// Visibility-layer bit of the play world (`world_root`): drawn by the world view only.
pub const WORLD_VIS: u32 = 1 << 1;
/// Canvas layers of the display itself (below every game layer).
const LAYER_BORDER: i32 = -101;
const LAYER_WORLD: i32 = -100;

thread_local! {
    static DISPLAY: RefCell<Option<Gd<Display>>> = const { RefCell::new(None) };
    static LAYOUT: Cell<Option<Layout>> = const { Cell::new(None) };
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
    /// Window size and settings the layout was made for.
    made_for: Option<(Vector2i, bool, u16, bool)>,
    dirty: bool,
    /// UI scale applied last frame (a pass at 1 resets what a larger one scaled).
    last_scale: f32,
    /// Pieces at the asked scale / pieces, last pass.
    scaled: (usize, usize),
}

fn is_plain_control(c: &Gd<Control>) -> bool {
    c.get_class().to_string() == "Control"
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
fn scale_ui(layers: &[Gd<CanvasLayer>], want: f32, whole: f32) -> (usize, usize) {
    let mut free: Vec<(Gd<Control>, Rect2)> = Vec::new();
    for layer in layers {
        for child in layer.get_children().iter_shared() {
            let Ok(mut c) = child.try_cast::<Control>() else {
                continue;
            };
            if !c.is_visible() {
                continue;
            }
            let size = c.get_size();
            let holder = is_plain_control(&c)
                && size.x >= VIEW_W * 0.9
                && size.y >= VIEW_H * 0.9
                && c.get_position().length() < 1.0;
            if !holder {
                if let Some(r) = visual_rect(&c, 0) {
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
                if let Some(r) = visual_rect(&k, 0) {
                    free.push((k, r));
                } else {
                    set_piece_scale(&mut k, 1.0, Vector2::ZERO);
                }
            }
        }
    }
    let rects: Vec<(f32, f32, f32, f32)> = free.iter().map(|(_, r)| r4(*r)).collect();
    let plan = layout::plan(&rects, want, whole);
    let mut full = 0;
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
    (full, rects.len())
}

impl Display {
    fn settings_key() -> (bool, u16, bool) {
        let v = super::prefs::get().video;
        (
            v.pixel_perfect,
            v.ui_scale,
            v.fit_filter == crate::logic::prefs::FitFilter::Nearest,
        )
    }

    fn build(&mut self) {
        let tree = self.base().get_tree();
        let mut root = tree.get_root();
        // The root draws everything but the world, at the window's resolution.
        root.set_canvas_cull_mask(u32::MAX & !WORLD_VIS);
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
        dim.set_color(Color::from_rgba(0.02, 0.015, 0.04, 0.72));
        dim.set_mouse_filter(MouseFilter::IGNORE);
        bl.add_child(&dim);
        let mut frame = NinePatchRect::new_alloc();
        if let Some(t) = super::theme::texture("res://assets/ui/panel.png") {
            frame.set_texture(&t);
        }
        for side in [Side::LEFT, Side::TOP, Side::RIGHT, Side::BOTTOM] {
            frame.set_patch_margin(side, 6);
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
                        // High contrast / larger text on controls built with fixed colours or
                        // the outlined font.
                        if (super::prefs::high_contrast() || super::prefs::large_text())
                            && let Ok(c) = n.try_cast::<Control>()
                        {
                            super::theme::adapt_one(c);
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
        let headless = godot::classes::DisplayServer::singleton()
            .get_name()
            .to_string()
            == "headless";
        let w = if headless {
            (2.0 * VIEW_W, 2.0 * VIEW_H)
        } else {
            (size.x as f32, size.y as f32)
        };
        let base = layout::compute(w, integer, 1.0);
        let ui = crate::logic::prefs::effective_ui_scale(percent, base.whole);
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
            f.set_position(origin - Vector2::new(5.0, 5.0));
            f.set_size(Vector2::new(VIEW_W + 10.0, VIEW_H + 10.0));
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
        let mut scaled_layers = Vec::new();
        for layer in self.layers.clone() {
            let mut layer = layer;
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
            if layer.is_visible() && layer.get_layer() < 100 {
                scaled_layers.push(layer);
            }
        }
        if (want - 1.0).abs() > 1e-4 || reset_pass {
            // Draw order: lower layers first (the plan lets later pieces give way first on a
            // tie).
            scaled_layers.sort_by_key(|l| l.get_layer());
            let (full, all) = scale_ui(&scaled_layers, want, l.whole);
            self.scaled = (full, all);
        }
    }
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
