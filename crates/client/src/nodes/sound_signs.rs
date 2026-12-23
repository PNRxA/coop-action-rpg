//! Signs for sounds on screen (Settings -> Access -> Sounds as signs): the ones
//! `logic/sound_signs.rs` plans, from the sheet `ui/sound_signs.png`. One-off sounds are noted as
//! they are played (`nodes::audio`); wind-ups, shots and downed friends come from the world each
//! tick (`game/signs.rs`).

use std::cell::RefCell;

use godot::classes::control::MouseFilter;
use godot::classes::{AtlasTexture, CanvasLayer, Texture2D, TextureRect};
use godot::prelude::*;

use crate::logic::math::{Rect, V2};
use crate::logic::sound_signs::{Kind, MAX, SIZE, Sign, plan};

const SHEET: &str = "res://assets/ui/sound_signs.png";

/// A sound that has its sign for a while: kind, where in the world, seconds left.
type Heard = (Kind, V2, f32);

thread_local! {
    static HEARD: RefCell<Vec<Heard>> = const { RefCell::new(Vec::new()) };
}

/// A sound with a sign of its own was made at `pos`.
pub fn heard(event: &str, pos: V2) {
    if !super::prefs::sound_cues() {
        return;
    }
    let Some((kind, secs)) = Kind::of_sound(event) else {
        return;
    };
    HEARD.with(|h| {
        let mut h = h.borrow_mut();
        // The same source again: longer, not twice.
        h.retain(|(k, p, _)| *k != kind || (*p - pos).length() > 24.0);
        h.push((kind, pos, secs));
    });
}

/// Where the sounds of the last seconds came from (world coordinates).
pub fn recent(mut f: impl FnMut(Kind, V2)) {
    HEARD.with(|h| {
        for (k, p, _) in h.borrow().iter() {
            f(*k, *p);
        }
    });
}

/// Forgets them (session end, another zone: `Game::enter_zone`).
pub fn clear() {
    HEARD.with(|h| h.borrow_mut().clear());
}

/// The signs of a session, on a canvas layer above the HUD.
pub struct SoundSigns {
    layer: Gd<CanvasLayer>,
    pool: Vec<(Gd<TextureRect>, Gd<AtlasTexture>)>,
    clock: f32,
    /// What was logged last: a line per change, not per frame.
    logged: Vec<(Kind, u8)>,
}

impl SoundSigns {
    pub fn new(parent: &mut Gd<Node>) -> Self {
        let mut layer = CanvasLayer::new_alloc();
        layer.set_name("SoundSigns");
        // Above 100 the UI scale's plan leaves it alone: a sign must not push HUD pieces about.
        layer.set_layer(100);
        layer.set_visible(false);
        let sheet = super::theme::texture(SHEET);
        let pool = (0..MAX)
            .map(|_| {
                let mut at = AtlasTexture::new_gd();
                match &sheet {
                    Some(t) => at.set_atlas(t),
                    None => at.set_atlas(Gd::<Texture2D>::null_arg()),
                }
                let mut r = TextureRect::new_alloc();
                // (Else it is at least as large as the whole sheet.)
                r.set_expand_mode(godot::classes::texture_rect::ExpandMode::IGNORE_SIZE);
                r.set_texture(&at);
                r.set_mouse_filter(MouseFilter::IGNORE);
                r.set_size(Vector2::new(SIZE, SIZE));
                r.set_pivot_offset(Vector2::new(SIZE / 2.0, SIZE / 2.0));
                r.set_visible(false);
                layer.add_child(&r);
                (r, at)
            })
            .collect();
        parent.add_child(&layer);
        Self {
            layer,
            pool,
            clock: 0.0,
            logged: Vec::new(),
        }
    }

    /// Ages the sounds and draws the signs for `cues` (view coordinates), clear of `taken`.
    pub fn tick(&mut self, dt: f32, hidden: bool, cues: &[(Kind, V2)], taken: &[Rect]) {
        HEARD.with(|h| {
            let mut h = h.borrow_mut();
            for s in h.iter_mut() {
                s.2 -= dt;
            }
            h.retain(|s| s.2 > 0.0);
        });
        self.clock += dt;
        let signs: Vec<Sign> = if hidden {
            Vec::new()
        } else {
            plan(cues, taken)
        };
        self.layer.set_visible(!signs.is_empty());
        if self.logged.len() != signs.len()
            || self
                .logged
                .iter()
                .zip(&signs)
                .any(|(l, s)| *l != (s.kind, s.dir))
        {
            self.logged = signs.iter().map(|s| (s.kind, s.dir)).collect();
            for s in &signs {
                const WAY: [&str; 8] = [
                    "right",
                    "below right",
                    "below",
                    "below left",
                    "left",
                    "above left",
                    "above",
                    "above right",
                ];
                godot_print!("[sign] {} {}", s.kind.name(), WAY[usize::from(s.dir)]);
            }
        }
        // A slow swell draws the eye (about one a second); steady with Calm picture.
        let swell = if super::prefs::calm() {
            1.0
        } else {
            0.85 + 0.15 * (self.clock * 6.0).sin()
        };
        let scale = super::display::ui_scale();
        for (i, (r, at)) in self.pool.iter_mut().enumerate() {
            let Some(s) = signs.get(i) else {
                r.set_visible(false);
                continue;
            };
            let col = Kind::ALL.iter().position(|k| *k == s.kind).unwrap_or(0);
            at.set_region(Rect2::new(
                Vector2::new(col as f32 * SIZE, f32::from(s.dir) * SIZE),
                Vector2::new(SIZE, SIZE),
            ));
            // (Grown, it still ends at the view's edge.)
            let half = SIZE / 2.0 * scale + 2.0;
            let x = s.at.x.clamp(half, 640.0 - half);
            r.set_position(Vector2::new(x - SIZE / 2.0, s.at.y - SIZE / 2.0));
            r.set_scale(Vector2::new(scale, scale));
            r.set_modulate(Color::from_rgba(1.0, 1.0, 1.0, swell));
            r.set_visible(true);
        }
    }

    pub fn free(&mut self) {
        clear();
        self.layer.queue_free();
    }
}
