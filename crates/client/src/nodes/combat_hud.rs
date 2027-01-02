//! Screen-space combat HUD owned by the play session: party panel (top right; everyone in the
//! world, with HP bars for players in your zone and the zone name for the others), low-health
//! vignette, downed/revive status line with a progress bar. Styled with the pixel UI skin
//! (`nodes/theme.rs`: bitmap font, `HudPanel`, `HpBar`/`CdBar`); it sits on its own
//! `CanvasLayer` so it never overlaps the main HUD (top left).

use godot::classes::control::LayoutPreset;
use godot::classes::{
    CanvasLayer, ColorRect, Control, Label, Node2D, PanelContainer, ProgressBar, Shader,
    ShaderMaterial, VBoxContainer,
};
use godot::prelude::*;

use super::theme;

const VIGNETTE_SHADER: &str = "res://shaders/low_health_vignette.gdshader";
const PANEL_W: f32 = 132.0;
/// Top of the party list.
pub const PARTY_Y: f32 = 30.0;
const BAR_W: f32 = 120.0;

/// One party-list row.
#[derive(Clone)]
pub struct PartyEntry {
    pub key: u32,
    pub name: String,
    pub level: u16,
    pub hp: i32,
    pub max_hp: i32,
    pub downed: bool,
    pub dead: bool,
    pub is_me: bool,
    /// Zone name when the member is in another zone (no HP shown then).
    pub elsewhere: Option<String>,
    /// Kindle meter (0..1) when known (same zone).
    pub kindle: Option<f32>,
    /// Direction and distance ("->12m") for members in our zone.
    pub bearing: String,
}

/// Heights of the party list at 100 %: a member with bars, a line without, the panel's own.
const ROW_H: f32 = 17.0;
const LINE_H: f32 = 11.0;
const LIST_PAD: f32 = 2.0;
/// Members below this share of their health always keep their row.
const HURT: f32 = 0.35;

/// Makes room for the hint card under a grown list: the members in other zones share one row;
/// with `room` (the height the list may have) as many of those here who are well join them as it
/// takes, the last first. We, the downed and the badly hurt keep their rows; where that is still
/// too tall, everyone here does.
pub fn fold_party(entries: &mut Vec<PartyEntry>, room: Option<f32>) {
    let far = entries.iter().filter(|e| e.elsewhere.is_some()).count();
    let here = entries.len() - far;
    let well = |e: &PartyEntry| {
        let hurt = e.hp as f32 <= e.max_hp as f32 * HURT;
        e.elsewhere.is_none() && !(e.is_me || e.downed || e.dead || hurt)
    };
    let mut fold = 0;
    if let Some(room) = room {
        let keep = ((room - LIST_PAD - LINE_H) / ROW_H).max(0.0) as usize;
        let most = entries.iter().filter(|e| well(e)).count();
        let need = here.saturating_sub(keep);
        if need <= most {
            fold = need;
        }
    }
    if far + fold < 2 {
        return;
    }
    let Some(mut one) = entries
        .iter()
        .find(|e| e.elsewhere.is_some() || well(e))
        .cloned()
    else {
        return;
    };
    entries.retain(|e| e.elsewhere.is_none());
    for _ in 0..fold {
        if let Some(i) = entries.iter().rposition(well) {
            entries.remove(i);
        }
    }
    one.key = u32::MAX;
    // (How those elsewhere are, nobody here knows.)
    one.name = if fold > 0 && far > 0 {
        format!("+{} more", far + fold)
    } else if fold > 0 {
        format!("+{fold} more, all well")
    } else {
        format!("+{far} in other zones")
    };
    one.kindle = None;
    one.elsewhere = Some(String::new());
    entries.push(one);
}

struct Row {
    key: u32,
    label: Gd<Label>,
    /// Right-aligned: combat level and bearing, DOWN, or the other zone.
    status: Gd<Label>,
    bar: Gd<ProgressBar>,
    kindle: Gd<ProgressBar>,
}

/// Width of the lines in the middle.
const WHY_W: f32 = 280.0;

pub struct CombatHud {
    layer: Gd<CanvasLayer>,
    vignette: Gd<ColorRect>,
    vignette_mat: Gd<ShaderMaterial>,
    panel: Gd<PanelContainer>,
    party_box: Gd<VBoxContainer>,
    rows: Vec<Row>,
    /// Holds `status` and `progress`.
    center: Gd<VBoxContainer>,
    status: Gd<Label>,
    /// What felled us, under `status`.
    why: Gd<Label>,
    progress: Gd<ProgressBar>,
}

fn label(text: &str, variation: &str) -> Gd<Label> {
    let mut l = Label::new_alloc();
    l.set_text(text);
    l.set_theme_type_variation(variation);
    l.add_theme_color_override("font_outline_color", theme::COL_PIT);
    l.add_theme_constant_override("outline_size", 2);
    theme::text_shadow(&mut l);
    l
}

fn bar(variation: &str, w: f32, h: f32) -> Gd<ProgressBar> {
    let mut b = ProgressBar::new_alloc();
    b.set_theme_type_variation(variation);
    b.set_show_percentage(false);
    b.set_custom_minimum_size(Vector2::new(w, h));
    b.set_max(1.0);
    b.set_step(0.0);
    b
}

impl CombatHud {
    pub fn new(parent: &mut Gd<Node2D>) -> Self {
        let mut layer = CanvasLayer::new_alloc();
        layer.set_layer(5);
        layer.set_name("CombatHud");

        let mut mat = ShaderMaterial::new_gd();
        match godot::tools::try_load::<Shader>(VIGNETTE_SHADER) {
            Ok(shader) => mat.set_shader(&shader),
            Err(e) => godot_warn!("{VIGNETTE_SHADER}: {e}"),
        }
        let mut vignette = ColorRect::new_alloc();
        vignette.set_anchors_preset(LayoutPreset::FULL_RECT);
        vignette.set_mouse_filter(godot::classes::control::MouseFilter::IGNORE);
        vignette.set_material(&mat);
        // Hidden until it shows something: a full-view shader is not free at screen resolution.
        vignette.set_visible(false);
        layer.add_child(&vignette);

        let mut root = Control::new_alloc();
        root.set_anchors_preset(LayoutPreset::FULL_RECT);
        root.set_mouse_filter(godot::classes::control::MouseFilter::IGNORE);
        theme::apply(&mut root);

        // Absolute positions in the 640x360 base viewport; the main HUD panel is top-left, the
        // connection / zone lines (hud.rs) sit above the party panel.
        let mut panel = PanelContainer::new_alloc();
        panel.set_theme_type_variation("HudPanel");
        panel.set_position(Vector2::new(640.0 - PANEL_W - 4.0, PARTY_Y));
        panel.set_custom_minimum_size(Vector2::new(PANEL_W, 0.0));
        panel.set_visible(false);
        let mut party_box = VBoxContainer::new_alloc();
        party_box.add_theme_constant_override("separation", 2);
        panel.add_child(&party_box);
        root.add_child(&panel);

        let mut center = VBoxContainer::new_alloc();
        center.set_position(Vector2::new(320.0 - WHY_W / 2.0, 34.0));
        center.set_custom_minimum_size(Vector2::new(WHY_W, 0.0));
        center.add_theme_constant_override("separation", 2);
        let mut status = label("", "Label");
        status.set_horizontal_alignment(godot::global::HorizontalAlignment::CENTER);
        status.set_custom_minimum_size(Vector2::new(180.0, 0.0));
        let mut progress = bar("CdBar", 180.0, 4.0);
        progress.set_visible(false);
        progress.set_h_size_flags(godot::classes::control::SizeFlags::SHRINK_CENTER);
        let mut why = label("", "BodyLabel");
        why.set_horizontal_alignment(godot::global::HorizontalAlignment::CENTER);
        why.set_autowrap_mode(godot::classes::text_server::AutowrapMode::WORD_SMART);
        why.set_custom_minimum_size(Vector2::new(WHY_W, 0.0));
        why.set_visible(false);
        center.add_child(&status);
        center.add_child(&progress);
        center.add_child(&why);
        super::display::hang(&mut center.clone().upcast(), false);
        root.add_child(&center);
        layer.add_child(&root);

        parent.add_child(&layer);
        Self {
            layer,
            vignette,
            vignette_mat: mat,
            panel,
            party_box,
            rows: Vec::new(),
            center,
            status,
            why,
            progress,
        }
    }

    /// 0 = no vignette, 1 = full.
    pub fn set_vignette(&mut self, intensity: f32) {
        let on = intensity > 0.001;
        if self.vignette.is_visible() != on {
            self.vignette.set_visible(on);
        }
        if on {
            self.vignette_mat
                .set_shader_parameter("intensity", &intensity.clamp(0.0, 1.0).to_variant());
        }
    }

    /// Centre status line and optional progress (0..1).
    pub fn set_status(&mut self, text: &str, progress: Option<f32>) {
        if self.status.get_text() != text {
            self.status.set_visible(!text.is_empty());
            self.place_center();
            self.status.set_text(text);
        }
        match progress {
            Some(p) => {
                self.progress.set_visible(true);
                self.progress.set_value(f64::from(p.clamp(0.0, 1.0)));
            }
            None => self.progress.set_visible(false),
        }
    }

    /// At the top in the middle; above 100 % UI scale it is wide enough to run into the player frame: under
    /// that and its row of coins (the quest tracker makes room).
    fn place_center(&mut self) {
        let y = if super::display::ui_scale() > 1.0 {
            66.0
        } else {
            34.0
        };
        self.center
            .set_position(Vector2::new(320.0 - WHY_W / 2.0, y));
    }

    /// What felled us: a line under the status.
    pub fn set_why(&mut self, why: &str) {
        if self.why.get_text() != why {
            self.place_center();
            self.why.set_text(why);
            self.why.set_visible(!why.is_empty());
        }
    }

    /// The bottom edge of the centre status line, when it says something.
    pub fn status_bottom(&self) -> Option<f32> {
        (!self.status.get_text().is_empty() || self.why.is_visible())
            .then(|| self.center.get_position().y + self.center.get_combined_minimum_size().y)
    }

    /// The party list steps aside while a dialogue box lies over its corner.
    pub fn set_party_covered(&mut self, covered: bool) {
        self.panel.set_visible(!covered && self.rows.len() > 1);
    }

    /// Updates the party panel (rows are rebuilt only when membership changes). Hidden solo.
    pub fn set_party(&mut self, entries: &[PartyEntry]) {
        let same = self.rows.len() == entries.len()
            && self.rows.iter().zip(entries).all(|(r, e)| r.key == e.key);
        if !same {
            for child in self.party_box.get_children().iter_shared() {
                let mut child = child;
                child.queue_free();
            }
            self.rows.clear();
            // (Shown by `set_party_covered`, every tick.)
            if entries.len() <= 1 {
                return;
            }
            for e in entries {
                let mut row = VBoxContainer::new_alloc();
                row.add_theme_constant_override("separation", 1);
                // Name left, status right: a long name never pushes the status off the
                // panel (it used to run past the screen edge).
                let mut line = godot::classes::HBoxContainer::new_alloc();
                line.add_theme_constant_override("separation", theme::SP_M);
                line.set_custom_minimum_size(Vector2::new(BAR_W, 9.0));
                let mut label = label("", "DimLabel");
                label.set_vertical_alignment(godot::global::VerticalAlignment::TOP);
                label.set_h_size_flags(godot::classes::control::SizeFlags::EXPAND_FILL);
                let mut status = self::label("", "DimLabel");
                status.set_vertical_alignment(godot::global::VerticalAlignment::TOP);
                status.set_horizontal_alignment(godot::global::HorizontalAlignment::RIGHT);
                line.add_child(&label);
                line.add_child(&status);
                let b = bar("HpBar", BAR_W, 3.0);
                let k = bar("KindleBar", BAR_W, 1.0);
                row.add_child(&line);
                row.add_child(&b);
                row.add_child(&k);
                self.party_box.add_child(&row);
                self.rows.push(Row {
                    key: e.key,
                    label,
                    status,
                    bar: b,
                    kindle: k,
                });
            }
        }
        // As tall as its rows: a container does not shrink by itself.
        self.panel.set_size(Vector2::new(PANEL_W, 0.0));
        for (r, e) in self.rows.iter_mut().zip(entries) {
            // The status gets what it needs (at most 11 characters), the name the rest of the
            // row. "C12" is the Combat level; the state is a word, never colour alone.
            let status = if let Some(z) = &e.elsewhere {
                short(z, 11)
            } else if e.dead {
                format!("dead {}", e.bearing)
            } else if e.downed {
                format!("DOWN {}", e.bearing)
            } else {
                crate::logic::party::row_status(e.level, &e.bearing)
            };
            let status = short(status.trim_end(), 11);
            let room = BAR_W - theme::text_width(&r.status, &status) - theme::SP_M as f32;
            let name = fit(&r.label, &e.name, room);
            if r.label.get_text() != name.as_str() {
                r.label.set_text(&name);
            }
            if r.status.get_text() != status.as_str() {
                r.status.set_text(&status);
            }
            r.label.add_theme_color_override(
                "font_color",
                if e.downed || e.dead {
                    theme::bad()
                } else if e.elsewhere.is_some() {
                    theme::dim()
                } else if e.is_me {
                    theme::COL_ACCENT
                } else {
                    theme::text()
                },
            );
            r.status.add_theme_color_override(
                "font_color",
                if e.downed || e.dead {
                    theme::bad()
                } else {
                    theme::dim()
                },
            );
            r.bar.set_visible(e.elsewhere.is_none());
            let frac = if e.max_hp > 0 {
                e.hp as f32 / e.max_hp as f32
            } else {
                0.0
            };
            r.bar.set_value(f64::from(frac.clamp(0.0, 1.0)));
            r.kindle.set_visible(e.kindle.is_some());
            r.kindle
                .set_value(f64::from(e.kindle.unwrap_or(0.0).clamp(0.0, 1.0)));
        }
    }

    pub fn free(&mut self) {
        self.layer.queue_free();
    }
}

/// `text` cut to `max` characters (a `~` marks the cut).
fn short(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        text.to_owned()
    } else {
        let head: String = text.chars().take(max.saturating_sub(1)).collect();
        format!("{head}~")
    }
}

/// `text` cut to `width` pixels in the font of `l`.
fn fit(l: &Gd<Label>, text: &str, width: f32) -> String {
    let mut n = text.chars().count();
    let mut out = text.to_owned();
    while n > 5 && theme::text_width(l, &out) > width {
        n -= 1;
        out = short(text, n);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn member(key: u32, hp: i32, far: bool) -> PartyEntry {
        PartyEntry {
            key,
            name: format!("P{key}"),
            level: 1,
            hp,
            max_hp: 100,
            downed: false,
            dead: false,
            is_me: key == 0,
            elsewhere: far.then(|| "Lanternrest".to_owned()),
            kindle: None,
            bearing: String::new(),
        }
    }

    fn keys(e: &[PartyEntry]) -> Vec<u32> {
        e.iter().map(|e| e.key).collect()
    }

    #[test]
    fn a_folded_list_keeps_everyone_in_trouble() {
        // Those elsewhere first; with little room, those who are well too.
        let party = || {
            let mut p: Vec<_> = (0..8).map(|i| member(i, 80, i > 5)).collect();
            p[3].downed = true;
            p[4].hp = 20;
            p
        };
        let mut p = party();
        fold_party(&mut p, None);
        assert_eq!(keys(&p), [0, 1, 2, 3, 4, 5, u32::MAX]);
        assert_eq!(p[6].name, "+2 in other zones");
        let mut p = party();
        fold_party(&mut p, Some(4.0 * ROW_H + LINE_H + LIST_PAD));
        assert_eq!(keys(&p), [0, 1, 3, 4, u32::MAX]);
        assert_eq!(p[4].name, "+4 more");
        // No use hiding anyone here if it still does not fit.
        let mut p = party();
        fold_party(&mut p, Some(2.0 * ROW_H + LINE_H + LIST_PAD));
        assert_eq!(p.len(), 7);
        // One row is not worth folding.
        let mut p: Vec<_> = (0..3).map(|i| member(i, 80, i == 2)).collect();
        fold_party(&mut p, None);
        assert_eq!(keys(&p), [0, 1, 2]);
    }
}
