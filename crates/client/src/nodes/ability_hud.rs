//! The kit's HUD pieces: the Kindle meter, the three ability slots plus Hearthmend with
//! cooldown sweeps, and the local player's status marks.
//!
//! The API (`set_resource`, `set_ability`, `set_statuses`) is driven by `game/kit.rs`. The
//! widgets mount into the main HUD's host containers (`hud.rs`: [`RESOURCE_HOST`] under the HP
//! bar, [`ABILITY_HOST`] in the quick bar, [`STATUS_HOST`] in the status row) the first time
//! they are updated, so they share its pixel style and layout; without a HUD in the layer they
//! fall back to the bottom-right corner on their own.

use godot::classes::control::{LayoutPreset, MouseFilter};
use godot::classes::{
    CanvasLayer, CenterContainer, Control, HBoxContainer, Label, Node, ProgressBar, ReferenceRect,
    TextureRect,
};
use godot::prelude::*;

use super::hud::{ABILITY_HOST, QuickSlot, RESOURCE_HOST, STATUS_HOST};
use super::{prefs, theme};

/// What one ability slot shows.
#[derive(Debug, Clone, PartialEq)]
pub struct AbilityView {
    /// Icon atlas key.
    pub icon: String,
    /// Remaining cooldown fraction (0 = ready) and seconds.
    pub cd_frac: f32,
    pub cd_left: f32,
    /// Enough kindle to cast.
    pub affordable: bool,
    /// Input hint ("1", "2", "3", "R"); the slot shows the glyph of its input action instead.
    pub key: String,
}

const SLOTS: usize = 4;
/// Input action behind each slot (glyphs follow rebinding and the last used device).
const SLOT_ACTIONS: [&str; SLOTS] = ["ability_1", "ability_2", "ability_3", "mend"];
const BAR_W: f32 = 124.0;

struct Slot {
    q: QuickSlot,
    shown: Option<AbilityView>,
}

pub struct AbilityHud {
    layer: Gd<CanvasLayer>,
    /// Own root: the channel bar, and the fallback position when no HUD hosts us.
    root: Gd<Control>,
    meter: Gd<Control>,
    bar: Gd<ProgressBar>,
    text: Gd<Label>,
    channel: Gd<ProgressBar>,
    slots: Vec<Slot>,
    slot_row: Gd<HBoxContainer>,
    status: Gd<HBoxContainer>,
    shown_status: Vec<u8>,
    mounted: bool,
    epoch: u32,
    /// Frames around the slots: the tapped modifier waits for a button.
    armed: Vec<Gd<ReferenceRect>>,
    armed_shown: bool,
}

impl AbilityHud {
    pub fn new(layer: &mut Gd<CanvasLayer>) -> Self {
        let mut root = Control::new_alloc();
        root.set_name("AbilityHud");
        root.set_anchors_preset(LayoutPreset::FULL_RECT);
        root.set_mouse_filter(MouseFilter::IGNORE);
        theme::apply(&mut root);

        // Kindle meter: the HUD bar frame with an ember fill, value on top.
        let mut meter = Control::new_alloc();
        meter.set_name("KindleMeter");
        meter.set_custom_minimum_size(Vector2::new(BAR_W, 7.0));
        meter.set_size(Vector2::new(BAR_W, 7.0));
        meter.set_mouse_filter(MouseFilter::IGNORE);
        theme::apply(&mut meter);
        let mut bar = ProgressBar::new_alloc();
        bar.set_theme_type_variation("HudKindleBar");
        bar.set_show_percentage(false);
        bar.set_max(1.0);
        bar.set_step(0.0);
        bar.set_size(Vector2::new(BAR_W, 7.0));
        bar.set_custom_minimum_size(Vector2::new(BAR_W, 7.0));
        bar.set_mouse_filter(MouseFilter::IGNORE);
        meter.add_child(&bar);
        // Small (regular 5x7) value inside the 7 px meter so it doesn't cover the HP bar, on a
        // dark plate: the fill behind it is bright when full and black when empty.
        let mut plate = CenterContainer::new_alloc();
        plate.set_size(Vector2::new(BAR_W, 7.0));
        plate.set_mouse_filter(MouseFilter::IGNORE);
        let mut text = Label::new_alloc();
        text.set_theme_type_variation("DimLabel");
        text.add_theme_color_override("font_color", theme::COL_TEXT);
        text.add_theme_stylebox_override("normal", &theme::name_strip(theme::COL_PIT));
        text.set_mouse_filter(MouseFilter::IGNORE);
        plate.add_child(&text);
        meter.add_child(&plate);

        // Hearthmend channel progress (centre of the screen, under the player).
        let mut channel = ProgressBar::new_alloc();
        channel.set_theme_type_variation("CdBar");
        channel.set_show_percentage(false);
        channel.set_max(1.0);
        channel.set_step(0.0);
        channel.set_position(Vector2::new(270.0, 250.0));
        channel.set_size(Vector2::new(100.0, 4.0));
        channel.set_custom_minimum_size(Vector2::new(100.0, 4.0));
        channel.set_visible(false);
        root.add_child(&channel);

        let mut slot_row = HBoxContainer::new_alloc();
        slot_row.set_name("KitSlots");
        slot_row.add_theme_constant_override("separation", 3);
        slot_row.set_mouse_filter(MouseFilter::IGNORE);
        let mut slots = Vec::new();
        let mut armed = Vec::new();
        for action in SLOT_ACTIONS {
            let q = QuickSlot::new(action);
            let mut f = ReferenceRect::new_alloc();
            f.set_position(Vector2::new(-1.0, -1.0));
            f.set_size(Vector2::new(24.0, 24.0));
            f.set_border_color(theme::COL_ACCENT);
            f.set_border_width(2.0);
            f.set_editor_only(false);
            f.set_visible(false);
            f.set_mouse_filter(MouseFilter::IGNORE);
            let mut root = q.root.clone();
            root.add_child(&f);
            // (Under the button's glyph.)
            root.move_child(&f, 1);
            armed.push(f);
            slot_row.add_child(&root);
            slots.push(Slot { q, shown: None });
        }
        let mut status = HBoxContainer::new_alloc();
        status.set_name("KitStatuses");
        status.add_theme_constant_override("separation", 2);
        status.set_mouse_filter(MouseFilter::IGNORE);

        layer.add_child(&root);
        Self {
            layer: layer.clone(),
            root,
            meter,
            bar,
            text,
            channel,
            slots,
            slot_row,
            status,
            shown_status: Vec::new(),
            mounted: false,
            epoch: u32::MAX,
            armed,
            armed_shown: false,
        }
    }

    fn host(&self, name: &str) -> Option<Gd<Node>> {
        self.layer
            .find_child_ex(name)
            .recursive(true)
            .owned(false)
            .done()
    }

    /// Moves the widgets into the main HUD's hosts (or the fallback corner) once.
    fn mount(&mut self) {
        if self.mounted {
            return;
        }
        self.mounted = true;
        match (
            self.host(RESOURCE_HOST),
            self.host(ABILITY_HOST),
            self.host(STATUS_HOST),
        ) {
            (Some(mut r), Some(mut a), Some(mut st)) => {
                r.add_child(&self.meter);
                a.add_child(&self.slot_row);
                st.add_child(&self.status);
            }
            _ => {
                godot_warn!("[hud] no HUD hosts in the layer; kit HUD drawn on its own");
                self.meter
                    .set_position(Vector2::new(640.0 - 6.0 - BAR_W, 300.0));
                self.root.add_child(&self.meter);
                self.slot_row
                    .set_position(Vector2::new(640.0 - 6.0 - 4.0 * 25.0, 326.0));
                self.root.add_child(&self.slot_row);
                self.status
                    .set_position(Vector2::new(640.0 - 6.0 - BAR_W, 286.0));
                self.root.add_child(&self.status);
            }
        }
    }

    fn refresh_glyphs(&mut self) {
        let e = prefs::epoch();
        if e != self.epoch {
            self.epoch = e;
            for s in &mut self.slots {
                s.q.refresh_glyph();
            }
        }
    }

    /// Kindle meter; `channel` = Hearthmend progress while channelling.
    pub fn set_resource(&mut self, cur: f32, max: f32, channel: Option<f32>) {
        self.mount();
        self.refresh_glyphs();
        self.bar
            .set_value(f64::from((cur / max.max(1.0)).clamp(0.0, 1.0)));
        let t = format!("{:.0}/{:.0}", cur.floor(), max);
        if self.text.get_text() != t.as_str() {
            self.text.set_text(&t);
        }
        match channel {
            Some(f) => {
                self.channel.set_visible(true);
                self.channel.set_value(f64::from(f));
            }
            None => self.channel.set_visible(false),
        }
    }

    /// The next button casts (Settings -> Access -> Ability modifier: Tap to toggle).
    pub fn set_armed(&mut self, on: bool) {
        if std::mem::replace(&mut self.armed_shown, on) != on {
            for f in &mut self.armed {
                f.set_visible(on);
            }
        }
    }

    /// Slot 0..2: abilities; slot 3: Hearthmend. `None` = empty slot.
    pub fn set_ability(&mut self, slot: usize, v: Option<&AbilityView>) {
        self.mount();
        let Some(w) = self.slots.get_mut(slot) else {
            return;
        };
        if w.shown.as_ref() == v {
            return;
        }
        w.shown = v.cloned();
        match v {
            None => {
                w.q.icon
                    .set_texture(Option::<&Gd<godot::classes::Texture2D>>::None);
                w.q.set_cd(0.0);
                w.q.set_count("");
                w.q.root.set_modulate(Color::from_rgba(1.0, 1.0, 1.0, 0.45));
            }
            Some(v) => {
                if let Some(t) = theme::icon_by_key(&v.icon) {
                    w.q.icon.set_texture(&t);
                }
                w.q.set_cd(v.cd_frac);
                w.q.set_count(&if v.cd_left > 0.05 {
                    format!("{:.0}", v.cd_left.ceil())
                } else {
                    String::new()
                });
                let a = if v.affordable { 1.0 } else { 0.5 };
                w.q.root.set_modulate(Color::from_rgba(1.0, 1.0, 1.0, a));
            }
        }
    }

    /// Local player's statuses: (wire id, icon key).
    pub fn set_statuses(&mut self, list: &[(u8, String)]) {
        self.mount();
        let nums: Vec<u8> = list.iter().map(|(n, _)| *n).collect();
        if nums == self.shown_status {
            return;
        }
        self.shown_status = nums;
        for mut c in self.status.get_children().iter_shared() {
            c.queue_free();
        }
        for (_, key) in list {
            let mut frame = TextureRect::new_alloc();
            if let Some(f) = theme::texture(theme::UI_STATUS_FRAME) {
                frame.set_texture(&f);
            }
            frame.set_mouse_filter(MouseFilter::IGNORE);
            let mut t = TextureRect::new_alloc();
            if let Some(tex) = theme::icon_by_key(key) {
                t.set_texture(&tex);
            }
            t.set_position(Vector2::new(1.0, 1.0));
            t.set_size(Vector2::new(12.0, 12.0));
            t.set_expand_mode(godot::classes::texture_rect::ExpandMode::IGNORE_SIZE);
            t.set_mouse_filter(MouseFilter::IGNORE);
            frame.add_child(&t);
            self.status.add_child(&frame);
        }
    }

    pub fn set_visible(&mut self, v: bool) {
        self.root.set_visible(v);
        self.meter.set_visible(v);
        self.slot_row.set_visible(v);
        self.status.set_visible(v);
    }

    pub fn free(&mut self) {
        for mut n in [
            self.meter.clone().upcast::<Node>(),
            self.slot_row.clone().upcast(),
            self.status.clone().upcast(),
            self.root.clone().upcast(),
        ] {
            if n.is_instance_valid() {
                n.queue_free();
            }
        }
    }
}
