//! The dressing room: the full cosmetics editor. Category tabs, a thumbnail grid per slot
//! (locked pieces shown dimmed with where to get them, favourites first), a live preview that
//! plays through poses (stances, emotes, actions) and can turn, per-slot dye channels
//! (primary / secondary / trim, limited to free and unlocked dyes) and patterns, a compare view
//! of what you wear now, randomise, hide-helmet / hide-weapon, idle stance, companion, badge and
//! title style, saved outfits (shareable codes) and the wishlist.
//!
//! Opened from the character menu's Wardrobe tab, the hub mirror and the character creator
//! (a new character starts here with every free piece). Works on a draft copy of the character:
//! **Done** keeps the changes (looks are free; gear still decides stats), **Cancel** drops them.
//! Locked pieces can be tried on in the preview but are never kept.
//!
//! Keyboard / gamepad: focus moves through every control; Esc / B = Done.

use std::collections::{BTreeMap, HashMap};

use coop_protocol::{Appearance, PartRef, Rgba8, Slot};
use godot::classes::control::{LayoutPreset, SizeFlags};
use godot::classes::{
    AtlasTexture, Button, ColorRect, Control, DisplayServer, GridContainer, HBoxContainer, Input,
    Label, LineEdit, PanelContainer, ScrollContainer, Texture2D, VBoxContainer,
};
use godot::prelude::*;

use super::Game;
use crate::logic::character::{Character, DyeExt, GEAR_LOOK_SLOTS, Look};
use crate::logic::cosmetic_catalog::{
    CosItem, Extra, SourceKind, THUMBS_PATH, catalog, extra_unlocked, item_unlocked,
};
use crate::logic::cosmetics::{dye_name, usable_dye_colours};
use crate::logic::outfit::{self, OUTFIT_SLOTS, SavedOutfit};
use crate::logic::paperdoll::SKIN_TONES;
use crate::logic::stats::WeaponClass;
use crate::nodes::appearance_rig::AppearanceRig;
use crate::nodes::theme;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum DTab {
    Hair,
    Face,
    Body,
    Head,
    Top,
    Bottom,
    Back,
    Accessory,
    Weapon,
    Style,
    Outfits,
}

impl DTab {
    /// The tab beside this one; round at the ends.
    fn turned(self, next: bool) -> DTab {
        let n = Self::ALL.len();
        let at = Self::ALL.iter().position(|t| *t == self).unwrap_or(0);
        Self::ALL[(at + if next { 1 } else { n - 1 }) % n]
    }

    const ALL: [DTab; 11] = [
        DTab::Hair,
        DTab::Face,
        DTab::Body,
        DTab::Head,
        DTab::Top,
        DTab::Bottom,
        DTab::Back,
        DTab::Accessory,
        DTab::Weapon,
        DTab::Style,
        DTab::Outfits,
    ];
    fn title(self) -> &'static str {
        match self {
            DTab::Hair => "Hair",
            DTab::Face => "Face",
            DTab::Body => "Body",
            DTab::Head => "Head",
            DTab::Top => "Top",
            DTab::Bottom => "Legs",
            DTab::Back => "Back",
            DTab::Accessory => "Extras",
            DTab::Weapon => "Weapon",
            DTab::Style => "Style",
            DTab::Outfits => "Outfits",
        }
    }
    /// Slots edited on this tab (sub-tabs when more than one).
    fn slots(self) -> &'static [Slot] {
        match self {
            DTab::Hair => &[Slot::Hair],
            DTab::Face => &[Slot::Face, Slot::Brows, Slot::Mouth],
            DTab::Body => &[Slot::Body],
            DTab::Head => &[Slot::Headgear],
            DTab::Top => &[Slot::Top],
            DTab::Bottom => &[Slot::Bottom],
            DTab::Back => &[Slot::Cape],
            DTab::Accessory => &[Slot::FaceAcc, Slot::Hip],
            DTab::Weapon => &[Slot::Weapon],
            DTab::Style | DTab::Outfits => &[],
        }
    }
}

fn slot_label(s: Slot) -> &'static str {
    match s {
        Slot::Face => "Eyes",
        Slot::Brows => "Brows",
        Slot::Mouth => "Mouth",
        Slot::FaceAcc => "Face",
        Slot::Hip => "Hip",
        Slot::Body => "Features",
        _ => s.as_str(),
    }
}

/// Logical focus targets (survive rebuilds).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum DFocus {
    Tab(DTab),
    Sub(usize),
    /// Grid entry: variant (0 = none / hidden, u16::MAX = "show gear").
    Item(Slot, u16),
    Dye(u8, i8),
    Pattern(i8),
    Fav,
    Pose(i8),
    Turn,
    Compare,
    Random,
    HideHelm,
    HideWeapon,
    Done,
    Cancel,
    Skin(i8),
    Extra(u8, i8),
    CompName,
    OutfitSave(usize),
    OutfitWear(usize),
    OutfitCode(usize),
    CodeTry,
    CodeWear,
    Wish(usize),
    Buy,
}

/// Cosmetics Pell offers per day.
pub(super) const SHOP_STOCK: usize = 6;

/// Seed of today's cosmetics stock (the shared day: the party sees the same stock).
pub(super) fn shop_seed() -> u64 {
    u64::from(super::econ::now_day()).wrapping_mul(0x2545_F491_4F6C_DD1D)
}

/// Rows the preview cycles through.
const POSES: [(&str, &str); 14] = [
    ("stance", "Stance"),
    ("run", "Run"),
    ("jump", "Jump"),
    ("slash_side", "Slash"),
    ("slash_up", "Slash up"),
    ("cheer", "Cheer"),
    ("wave", "Wave"),
    ("dance", "Dance"),
    ("sit", "Sit"),
    ("lean", "Lean"),
    ("mine", "Mine"),
    ("fish", "Fish"),
    ("craft", "Craft"),
    ("dash", "Dash"),
];

pub(super) struct Dressing {
    pub root: Gd<Control>,
    pub draft: Character,
    tab: DTab,
    sub: usize,
    /// Locked pieces tried on in the preview (slot -> variant; 0 = none).
    tryon: BTreeMap<Slot, u16>,
    /// The focused / last picked grid entry (info panel).
    picked: Option<(Slot, u16)>,
    pose: usize,
    auto_pose: bool,
    pose_t: f32,
    facing: i8,
    compare: bool,
    pub creator: bool,
    /// A character in the making (`game/creator.rs`): Cancel and Esc lead back to its name.
    fresh: bool,
    pub rig: Option<Gd<AppearanceRig>>,
    cmp_rig: Option<Gd<AppearanceRig>>,
    info: Option<Gd<Label>>,
    widgets: HashMap<DFocus, Gd<Control>>,
    focus: DFocus,
    message: String,
    code_edit: Option<Gd<LineEdit>>,
    name_edit: Option<Gd<LineEdit>>,
    /// A look shown instead of the draft (outfit code / wishlist try-on).
    preview_look: Option<Appearance>,
    rng: u64,
}

pub(super) fn thumb(item: &CosItem) -> Option<Gd<AtlasTexture>> {
    let tex = theme::texture(THUMBS_PATH)
        .or_else(|| godot::tools::try_load::<Texture2D>(THUMBS_PATH).ok())?;
    let cat = catalog();
    let cell = cat.thumb_cell as f32;
    let cols = cat.thumb_columns;
    let mut a = AtlasTexture::new_gd();
    a.set_atlas(&tex);
    a.set_region(Rect2::new(
        Vector2::new(
            (item.thumb % cols) as f32 * cell,
            (item.thumb / cols) as f32 * cell,
        ),
        Vector2::new(cell, cell),
    ));
    Some(a)
}

fn label(text: &str, variation: &str) -> Gd<Label> {
    let mut l = Label::new_alloc();
    l.set_text(text);
    if !variation.is_empty() {
        l.set_theme_type_variation(variation);
    }
    l
}

const CREATOR_WEAPON_NOTE: &str = "Only a look: everyone starts with a short blade. Wick, who \
    you meet first, soon gives you a training weapon of the kind you like.";

fn small(text: &str) -> Gd<Label> {
    let mut l = label(text, "");
    l.add_theme_font_size_override("font_size", theme::FONT_SMALL);
    l
}

fn button(text: &str) -> Gd<Button> {
    let b = crate::nodes::ui::button(text);
    let mut b = b;
    b.add_theme_font_size_override("font_size", theme::FONT_SMALL);
    b
}

fn vbox(sep: i32) -> Gd<VBoxContainer> {
    let mut v = VBoxContainer::new_alloc();
    v.add_theme_constant_override("separation", sep);
    v
}

fn hbox(sep: i32) -> Gd<HBoxContainer> {
    let mut h = HBoxContainer::new_alloc();
    h.add_theme_constant_override("separation", sep);
    h
}

fn swatch(c: Rgba8) -> Gd<ColorRect> {
    let mut r = ColorRect::new_alloc();
    r.set_color(crate::nodes::color(c));
    r.set_custom_minimum_size(Vector2::new(9.0, 9.0));
    r.set_v_size_flags(SizeFlags::SHRINK_CENTER);
    r
}

fn next_rng(s: &mut u64) -> u64 {
    *s = s
        .wrapping_mul(6364136223846793005)
        .wrapping_add(1442695040888963407);
    *s >> 33
}

impl Dressing {
    /// The look the preview shows: the draft (or a previewed code) with try-ons on top.
    fn shown(&self) -> Appearance {
        let mut a = self
            .preview_look
            .clone()
            .unwrap_or_else(|| self.draft.effective_appearance());
        for (&s, &v) in &self.tryon {
            if v == 0 {
                a.set(s, None);
            } else {
                let tint = a.get(s).map_or(self.draft.tint(s), |p| p.tint);
                a.set(s, Some(PartRef::new(v, tint)));
            }
        }
        a
    }

    fn slot(&self) -> Option<Slot> {
        self.tab.slots().get(self.sub).copied()
    }
}

impl Game {
    // -- open / close ---------------------------------------------------------------------------

    pub(super) fn dressing_is_open(&self) -> bool {
        self.dress.is_some()
    }

    /// Opens the dressing room (in a session, or from the creator when `creator`).
    pub(super) fn open_dressing(&mut self, creator: bool) {
        self.close_menu();
        if let Some(mut d) = self.dress.take() {
            d.root.queue_free();
        }
        // Share account unlocks with the character before showing what it owns.
        crate::logic::lend::lend(
            self,
            |g| &mut g.character,
            |g, c| g.account().sync_character(c),
        );
        // (From the character select: another character may have renamed the companion.)
        self.companion_reconcile();
        let draft = self.character.clone();
        let fresh = creator && self.fe.new.is_some();
        self.dress = Some(Dressing {
            root: Control::new_alloc(),
            draft,
            tab: DTab::Hair,
            sub: 0,
            tryon: BTreeMap::new(),
            picked: None,
            pose: 0,
            auto_pose: true,
            pose_t: 0.0,
            facing: 1,
            compare: false,
            creator,
            fresh,
            rig: None,
            cmp_rig: None,
            info: None,
            widgets: HashMap::new(),
            // (A new character comes dressed: pressing on is enough.)
            focus: if fresh {
                DFocus::Done
            } else {
                DFocus::Tab(DTab::Hair)
            },
            message: String::new(),
            code_edit: None,
            name_edit: None,
            preview_look: None,
            rng: (crate::nodes::now_secs() * 1000.0) as u64 ^ 0x5eed,
        });
        self.dressing_rebuild();
        crate::nodes::audio::play(crate::logic::audio::ev::DRESSING_OPEN);
        godot_print!("[wardrobe] dressing room opened (creator={creator})");
    }

    /// Closes the dressing room; `keep` applies the draft (locked pieces dropped).
    pub(super) fn close_dressing(&mut self, keep: bool) {
        let Some(mut d) = self.dress.take() else {
            return;
        };
        // The Esc that closed it must not also open the pause menu this frame.
        self.keys_used_frame = godot::classes::Engine::singleton().get_physics_frames();
        d.root.queue_free();
        if d.fresh && !keep {
            crate::nodes::audio::play(crate::logic::audio::ev::DRESSING_CLOSE);
            godot_print!("[wardrobe] dressing room closed: back to the name");
            self.preview = None;
            return self.fe_new_back(d.draft);
        }
        if keep {
            let kept = self.dressing_commit(&d.draft);
            godot_print!(
                "[wardrobe] dressing room closed: look kept ({kept} parts) code={}",
                outfit::encode(&self.character.effective_appearance())
            );
        } else {
            godot_print!("[wardrobe] dressing room closed: changes dropped");
        }
        crate::nodes::audio::play(crate::logic::audio::ev::DRESSING_CLOSE);
        if d.creator {
            self.preview = None;
            self.on_creator_done();
        } else {
            self.after_change();
        }
    }

    /// Copies the cosmetic fields of `draft` onto the character, keeping only what it owns.
    /// Returns the number of parts in the resulting look.
    fn dressing_commit(&mut self, draft: &Character) -> usize {
        // The companion's name goes into the account's record of it; the rest of it comes from
        // there (it may have grown closer meanwhile).
        let mut appearance = draft.appearance.clone();
        let acct = self.account();
        crate::logic::companion::bond::keep_name(acct, &appearance.style);
        let out = appearance.style.companion;
        crate::logic::companion::bond::dress(acct, &mut appearance.style, out);
        self.econ_save();
        let c = &mut self.character;
        c.appearance = appearance;
        c.wardrobe = draft.wardrobe.clone();
        c.dyes = draft.dyes.clone();
        c.dye_ext = draft.dye_ext.clone();
        // Never keep a piece the character does not own (e.g. from a pasted code).
        for s in Slot::DRAW_ORDER {
            if GEAR_LOOK_SLOTS.contains(&s) {
                if let Some(Look::Part(v)) = c.wardrobe.get(&s).copied()
                    && !c.owns_look(s, v)
                {
                    c.wardrobe.remove(&s);
                }
            } else if let Some(p) = c.appearance.get(s)
                && !c.owns_look(s, p.id)
            {
                let fallback = (!s.optional()).then(|| PartRef::new(1, p.tint));
                c.appearance.set(s, fallback);
            }
        }
        c.appearance.sanitize();
        self.save_character();
        self.character.effective_appearance().layers().count()
    }

    // -- per-frame ------------------------------------------------------------------------------

    /// Runs every physics frame (also while paused): pose playback, Esc / B, lost roots.
    pub(super) fn dressing_tick(&mut self, dt: f32) {
        let Some(d) = &mut self.dress else {
            return;
        };
        if !d.root.is_instance_valid() {
            self.dress = None;
            return;
        }
        if d.auto_pose {
            d.pose_t += dt;
            if d.pose_t > 2.6 {
                d.pose_t = 0.0;
                d.pose = (d.pose + 1) % POSES.len();
                Self::dressing_apply_pose(d);
            }
        }
        for r in [&mut d.rig, &mut d.cmp_rig].into_iter().flatten() {
            if r.is_instance_valid() {
                r.bind_mut().advance(dt);
            }
        }
        // A LineEdit with focus keeps its keys (typing a name or pasting a code).
        let typing = d
            .code_edit
            .iter()
            .chain(d.name_edit.iter())
            .any(|e| e.is_instance_valid() && e.has_focus());
        if !typing && !self.opts.bot {
            let i = Input::singleton();
            if i.is_action_just_pressed("ui_cancel") {
                let keep = !d.fresh;
                self.close_dressing(keep);
            } else if i.is_action_just_pressed("ui_tab_prev")
                || i.is_action_just_pressed("ui_tab_next")
            {
                let tab = d.tab.turned(i.is_action_just_pressed("ui_tab_next"));
                crate::nodes::audio::play(crate::logic::audio::ev::UI_MOVE);
                self.dressing_set_tab(tab, 0);
            }
        }
    }

    fn dressing_apply_pose(d: &mut Dressing) {
        let draws = d
            .draft
            .wielded()
            .is_some_and(|c| c.is_far() && !matches!(c, WeaponClass::Sling | WeaponClass::Censer));
        let row = match POSES[d.pose].0 {
            "stance" => crate::logic::paperdoll::stance_row(d.draft.appearance.style.stance),
            // (Bows and arbalests aim where other weapons swing, wisplamps and spindles are held out.)
            "slash_side" if draws => "aim_side",
            "slash_up" if draws => "aim_up",
            r => r,
        };
        for r in [&mut d.rig, &mut d.cmp_rig].into_iter().flatten() {
            if r.is_instance_valid() {
                let mut b = r.bind_mut();
                b.force_row(Some(row));
                b.set_facing(d.facing);
            }
        }
    }

    fn dressing_refresh_preview(&mut self) {
        let Some(mut d) = self.dress.take() else {
            return;
        };
        self.dressing_refresh_with(&mut d);
        self.dress = Some(d);
    }

    fn dressing_refresh_with(&self, d: &mut Dressing) {
        let look = d.shown();
        if let Some(r) = &mut d.rig {
            r.bind_mut().set_appearance(&look);
        }
        let worn = self.character.effective_appearance();
        if let Some(r) = &mut d.cmp_rig {
            r.bind_mut().set_appearance(&worn);
        }
        Self::dressing_apply_pose(d);
        let lines = Self::dressing_info(d, self.acct());
        if let Some(i) = &mut d.info {
            i.set_text(&lines);
        }
    }

    // -- building -------------------------------------------------------------------------------

    pub(super) fn dressing_rebuild(&mut self) {
        let Some(mut d) = self.dress.take() else {
            return;
        };
        d.root.queue_free();
        d.widgets.clear();
        let gd = self.to_gd();
        let acct = self.acct().clone();

        let mut root = Control::new_alloc();
        root.set_name("DressingRoom");
        root.set_anchors_preset(LayoutPreset::FULL_RECT);
        theme::apply(&mut root);
        let mut dim = ColorRect::new_alloc();
        dim.set_color(theme::alpha(theme::COL_SHADE, 0.55));
        dim.set_anchors_preset(LayoutPreset::FULL_RECT);
        root.add_child(&dim);
        let mut panel = PanelContainer::new_alloc();
        panel.set_position(Vector2::new(8.0, 6.0));
        panel.set_size(Vector2::new(624.0, 348.0));
        panel.set_custom_minimum_size(Vector2::new(624.0, 348.0));
        let mut col = vbox(3);

        // Header: title, tabs, done / cancel.
        let mut header = hbox(2);
        header.add_child(&label("Dressing Room", "HeaderLabel"));
        // A gap between the title and the first tab (they touched).
        let mut gap = Control::new_alloc();
        gap.set_custom_minimum_size(Vector2::new(theme::SP_L as f32, 0.0));
        header.add_child(&gap);
        for tab in DTab::ALL {
            let mut b = button(tab.title());
            theme::set_tab(&mut b, tab == d.tab);
            b.add_theme_font_size_override("font_size", theme::FONT_SMALL);
            b.signals()
                .pressed()
                .connect_other(&gd, move |g: &mut Self| g.dressing_set_tab(tab, 0));
            header.add_child(&b);
            d.widgets.insert(DFocus::Tab(tab), b.upcast());
        }
        col.add_child(&header);

        let mut body = hbox(6);
        body.set_v_size_flags(SizeFlags::EXPAND_FILL);

        // Left: preview, poses, compare.
        let mut left = vbox(2);
        left.set_custom_minimum_size(Vector2::new(150.0, 0.0));
        let mut stage = Control::new_alloc();
        stage.set_custom_minimum_size(Vector2::new(150.0, 160.0));
        let mut floor = ColorRect::new_alloc();
        floor.set_color(theme::alpha(theme::COL_SHADE, 0.25));
        floor.set_position(Vector2::new(6.0, 150.0));
        floor.set_size(Vector2::new(138.0, 4.0));
        stage.add_child(&floor);
        let mut rig = AppearanceRig::new_alloc();
        let (x, scale) = if d.compare { (100.0, 2.6) } else { (75.0, 3.0) };
        rig.set_position(Vector2::new(x, 152.0));
        rig.set_scale(Vector2::new(scale, scale));
        rig.bind_mut().set_appearance(&d.shown());
        stage.add_child(&rig);
        d.rig = Some(rig.clone());
        d.cmp_rig = None;
        if d.compare {
            let mut cmp = AppearanceRig::new_alloc();
            cmp.set_position(Vector2::new(34.0, 152.0));
            cmp.set_scale(Vector2::new(1.8, 1.8));
            cmp.set_modulate(Color::from_rgba(1.0, 1.0, 1.0, 0.85));
            cmp.bind_mut()
                .set_appearance(&self.character.effective_appearance());
            stage.add_child(&cmp);
            let mut cap = small("now");
            cap.set_position(Vector2::new(22.0, 154.0));
            stage.add_child(&cap);
            d.cmp_rig = Some(cmp);
        }
        left.add_child(&stage);
        let mut prow = hbox(2);
        let mut pp = button("<");
        crate::nodes::speech::name(&mut pp, "Previous pose");
        pp.signals()
            .pressed()
            .connect_other(&gd, |g: &mut Self| g.dressing_pose(-1));
        prow.add_child(&pp);
        d.widgets.insert(DFocus::Pose(-1), pp.upcast());
        let mut pl = small(if d.auto_pose {
            "Poses: auto"
        } else {
            match (POSES[d.pose].1, d.draft.wielded()) {
                ("Slash", Some(c)) if c.is_ranged() => "Shoot",
                ("Slash up", Some(c)) if c.is_ranged() => "Shoot up",
                ("Slash", Some(c)) if c.is_magic() => "Cast",
                ("Slash up", Some(c)) if c.is_magic() => "Cast up",
                (name, _) => name,
            }
        });
        pl.set_custom_minimum_size(Vector2::new(62.0, 0.0));
        pl.set_horizontal_alignment(godot::global::HorizontalAlignment::CENTER);
        prow.add_child(&pl);
        let mut pn = button(">");
        crate::nodes::speech::name(&mut pn, "Next pose");
        pn.signals()
            .pressed()
            .connect_other(&gd, |g: &mut Self| g.dressing_pose(1));
        prow.add_child(&pn);
        d.widgets.insert(DFocus::Pose(1), pn.upcast());
        let turn = button("Turn");
        turn.signals()
            .pressed()
            .connect_other(&gd, |g: &mut Self| g.dressing_turn());
        prow.add_child(&turn);
        d.widgets.insert(DFocus::Turn, turn.upcast());
        left.add_child(&prow);
        let mut row2 = hbox(2);
        for (f, text) in [
            (
                DFocus::Compare,
                if d.compare { "Compare: on" } else { "Compare" },
            ),
            (DFocus::Random, "Randomise"),
        ] {
            let b = button(text);
            b.signals()
                .pressed()
                .connect_other(&gd, move |g: &mut Self| g.dressing_press(f));
            row2.add_child(&b);
            d.widgets.insert(f, b.upcast());
        }
        left.add_child(&row2);
        let mut row3 = hbox(2);
        let helm_hidden = d.draft.wardrobe.get(&Slot::Headgear) == Some(&Look::Hidden);
        let wpn_hidden = d.draft.wardrobe.get(&Slot::Weapon) == Some(&Look::Hidden);
        for (f, text) in [
            (
                DFocus::HideHelm,
                if helm_hidden {
                    "Show helmet"
                } else {
                    "Hide helmet"
                },
            ),
            (
                DFocus::HideWeapon,
                if wpn_hidden {
                    "Show weapon"
                } else {
                    "Hide weapon"
                },
            ),
        ] {
            let b = button(text);
            b.signals()
                .pressed()
                .connect_other(&gd, move |g: &mut Self| g.dressing_press(f));
            row3.add_child(&b);
            d.widgets.insert(f, b.upcast());
        }
        left.add_child(&row3);
        body.add_child(&left);

        // Middle + right: per tab.
        let mut mid = vbox(2);
        mid.set_h_size_flags(SizeFlags::EXPAND_FILL);
        match d.tab {
            DTab::Style => self.dressing_style_panel(&mut d, &mut mid, &acct),
            DTab::Outfits => self.dressing_outfits_panel(&mut d, &mut mid, &acct),
            _ => self.dressing_grid_panel(&mut d, &mut mid, &acct),
        }
        body.add_child(&mid);
        col.add_child(&body);

        // Footer: message + done / cancel.
        let mut foot = hbox(4);
        let tabs = crate::nodes::prefs::tab_keys();
        let mut msg = small(&if !d.message.is_empty() {
            d.message.clone()
        } else if d.fresh {
            format!(
                "Keep this look, or change what you like. {tabs}: tabs. The hub's mirror changes it later."
            )
        } else {
            format!("Looks are free and never change stats. {tabs}: tabs. Esc / B: done.")
        });
        msg.set_h_size_flags(SizeFlags::EXPAND_FILL);
        msg.set_clip_text(true);
        msg.set_custom_minimum_size(Vector2::new(0.0, theme::clipping_row_h()));
        if !d.message.is_empty() {
            msg.add_theme_color_override("font_color", theme::COL_ACCENT);
        }
        foot.add_child(&msg);
        for (f, text) in [
            (DFocus::Cancel, if d.fresh { "Back" } else { "Cancel" }),
            (DFocus::Done, "Done"),
        ] {
            let b = button(text);
            b.signals()
                .pressed()
                .connect_other(&gd, move |g: &mut Self| g.dressing_press(f));
            foot.add_child(&b);
            d.widgets.insert(f, b.upcast());
        }
        col.add_child(&foot);
        // (The footer's text sat on the panel's bottom border.)
        let mut pad = Control::new_alloc();
        pad.set_custom_minimum_size(Vector2::new(0.0, 3.0));
        col.add_child(&pad);

        panel.add_child(&col);
        root.add_child(&panel);
        for (f, w) in &d.widgets {
            let f = *f;
            w.signals()
                .focus_entered()
                .connect_other(&gd, move |g: &mut Self| g.dressing_focus(f));
        }
        if let Some(layer) = &mut self.ui_layer {
            layer.add_child(&root);
        }
        // Gamepad: Up from the grid's top row goes to the current tab (by geometry it could
        // land on a neighbouring tab and switch to it).
        if let Some(tab) = d.widgets.get(&DFocus::Tab(d.tab)).cloned()
            && tab.is_inside_tree()
        {
            let tab_path = tab.get_path();
            for (f, w) in &d.widgets {
                if !matches!(f, DFocus::Item(..)) {
                    continue;
                }
                let mut w = w.clone();
                let top_row = w
                    .get_parent()
                    .and_then(|p| p.try_cast::<godot::classes::GridContainer>().ok())
                    .is_some_and(|g| w.get_index() < g.get_columns());
                if top_row {
                    w.set_focus_neighbor(godot::builtin::Side::TOP, &tab_path);
                }
            }
        }
        d.root = root;
        let target = d
            .widgets
            .get(&d.focus)
            .or_else(|| d.widgets.get(&DFocus::Tab(d.tab)))
            .cloned();
        if let Some(mut w) = target {
            w.call_deferred("grab_focus", &[]);
        }
        Self::dressing_apply_pose(&mut d);
        if d.creator {
            self.preview = d.rig.clone();
        }
        self.dress = Some(d);
    }

    fn dressing_grid_panel(
        &self,
        d: &mut Dressing,
        mid: &mut Gd<VBoxContainer>,
        acct: &crate::logic::account::Account,
    ) {
        let gd = self.to_gd();
        let slots = d.tab.slots();
        let Some(slot) = d.slot() else { return };
        // Sub-tabs (eyes / brows / mouth...), the skin row on Body.
        let mut subs = hbox(2);
        if slots.len() > 1 {
            for (i, s) in slots.iter().enumerate() {
                let mut b = button(slot_label(*s));
                if i == d.sub {
                    b.add_theme_color_override("font_color", theme::COL_ACCENT);
                }
                let tab = d.tab;
                b.signals()
                    .pressed()
                    .connect_other(&gd, move |g: &mut Self| g.dressing_set_tab(tab, i));
                subs.add_child(&b);
                d.widgets.insert(DFocus::Sub(i), b.upcast());
            }
        }
        if d.tab == DTab::Body {
            subs.add_child(&small("Skin"));
            for dir in [-1i8, 1] {
                let b = button(if dir < 0 { "<" } else { ">" });
                b.signals()
                    .pressed()
                    .connect_other(&gd, move |g: &mut Self| g.dressing_skin(dir));
                subs.add_child(&b);
                d.widgets.insert(DFocus::Skin(dir), b.upcast());
            }
            subs.add_child(&swatch(d.draft.appearance.skin));
            let i = SKIN_TONES
                .iter()
                .position(|t| *t == d.draft.appearance.skin)
                .map_or(0, |i| i + 1);
            subs.add_child(&small(&format!("{i}/{}", SKIN_TONES.len())));
        }
        if slots.len() > 1 || d.tab == DTab::Body {
            mid.add_child(&subs);
        } else {
            // Not shown: free it (it leaked once per rebuild of a single-slot tab).
            subs.queue_free();
        }
        // A new character picks no weapon here, only what theirs looks like.
        if d.creator && slot == Slot::Weapon {
            let mut note = label(CREATOR_WEAPON_NOTE, "DimLabel");
            note.set_autowrap_mode(godot::classes::text_server::AutowrapMode::WORD_SMART);
            note.set_custom_minimum_size(Vector2::new(400.0, 0.0));
            mid.add_child(&note);
        }

        let mut split = hbox(4);
        split.set_v_size_flags(SizeFlags::EXPAND_FILL);
        // The grid.
        let mut scroll = ScrollContainer::new_alloc();
        scroll.set_custom_minimum_size(Vector2::new(262.0, 0.0));
        scroll.set_v_size_flags(SizeFlags::EXPAND_FILL);
        scroll.set_horizontal_scroll_mode(godot::classes::scroll_container::ScrollMode::DISABLED);
        let mut grid = GridContainer::new_alloc();
        grid.set_columns(7);
        grid.add_theme_constant_override("h_separation", 2);
        grid.add_theme_constant_override("v_separation", 2);
        let shown = d.shown();
        let current = shown.get(slot).map_or(0, |p| p.id);
        let gear = GEAR_LOOK_SLOTS.contains(&slot);
        let mut entries: Vec<(u16, String)> = Vec::new();
        if gear {
            entries.push((u16::MAX, "Gear".into()));
        }
        if slot.optional() {
            entries.push((0, if gear { "Hide".into() } else { "None".into() }));
        }
        let cat = catalog();
        let class = (slot == Slot::Weapon).then(|| d.draft.wielded()).flatten();
        let mut items: Vec<&CosItem> = cat
            .slot_items(slot)
            .filter(|it| {
                class.is_none_or(|c| {
                    crate::logic::cosmetic_catalog::weapon_variant_class(it.variant) == Some(c)
                })
            })
            // (A named piece one knows only as a rumour isn't given away here.)
            .filter(|it| {
                use crate::logic::named::source::{Known, known};
                it.source.kind != SourceKind::Named
                    || it.variant == current
                    || item_unlocked(acct, Some(&d.draft), it)
                    || it
                        .source
                        .item
                        .is_none_or(|id| known(id, &d.draft, &acct.compendium) != Known::Rumour)
            })
            .collect();
        // Favourites first, then unlocked, then locked; catalogue order within.
        items.sort_by_key(|it| {
            (
                !acct.favourites.contains(&it.id),
                !(item_unlocked(acct, Some(&d.draft), it) || d.draft.owns_look(slot, it.variant)),
                it.variant,
            )
        });
        for (v, text) in entries {
            let mut b = button(&text);
            b.set_theme_type_variation("GridButton");
            b.set_custom_minimum_size(Vector2::new(34.0, 34.0));
            let selected = (v == 0 && current == 0)
                || (v == u16::MAX && gear && d.draft.look_on(slot).is_none());
            if selected {
                b.add_theme_color_override("font_color", theme::COL_ACCENT);
            }
            b.signals()
                .pressed()
                .connect_other(&gd, move |g: &mut Self| g.dressing_pick(slot, v));
            grid.add_child(&b);
            d.widgets.insert(DFocus::Item(slot, v), b.upcast());
        }
        for it in items {
            let owned =
                item_unlocked(acct, Some(&d.draft), it) || d.draft.owns_look(slot, it.variant);
            let mut b = Button::new_alloc();
            crate::nodes::ui::add_sounds(&b);
            b.set_theme_type_variation("GridSlot");
            let said = format!(
                "{}{}{}",
                it.name,
                if it.variant == current { ", on" } else { "" },
                if owned { "" } else { ", locked" }
            );
            crate::nodes::speech::name(&mut b, &said);
            b.set_custom_minimum_size(Vector2::new(34.0, 34.0));
            // A lighter cell than the bag's: dark pieces on the dark slot frame were hard to
            // tell apart at 640x360.
            b.add_theme_stylebox_override("normal", &theme::piece_style("cell"));
            b.add_theme_stylebox_override("hover", &theme::piece_style("cell_hover"));
            if let Some(t) = thumb(it) {
                b.set_button_icon(&t);
                b.set_icon_alignment(godot::global::HorizontalAlignment::CENTER);
            } else {
                b.set_text(&it.variant.to_string());
            }
            if !owned {
                // Locked: a little dimmer (at 0.45 the pieces read as dark thumbnails) and a
                // padlock badge (a shape, not a red dot alone).
                b.set_self_modulate(theme::TINT_LOCKED);
                for (x, y, w, h, c) in [
                    (24.0, 23.0, 9.0, 10.0, theme::alpha(theme::COL_PIT, 0.9)),
                    (26.0, 24.0, 1.0, 3.0, theme::dim()),
                    (30.0, 24.0, 1.0, 3.0, theme::dim()),
                    (26.0, 24.0, 5.0, 1.0, theme::dim()),
                    (25.0, 27.0, 7.0, 5.0, theme::bad()),
                ] {
                    let mut r = ColorRect::new_alloc();
                    r.set_color(c);
                    r.set_position(Vector2::new(x, y));
                    r.set_size(Vector2::new(w, h));
                    r.set_mouse_filter(godot::classes::control::MouseFilter::IGNORE);
                    b.add_child(&r);
                }
            }
            if acct.favourites.contains(&it.id) {
                let mut star = ColorRect::new_alloc();
                star.set_color(theme::COL_ACCENT);
                star.set_position(Vector2::new(2.0, 2.0));
                star.set_size(Vector2::new(4.0, 4.0));
                star.set_mouse_filter(godot::classes::control::MouseFilter::IGNORE);
                b.add_child(&star);
            }
            if it.variant == current {
                let mut bar = ColorRect::new_alloc();
                bar.set_color(theme::good());
                bar.set_position(Vector2::new(4.0, 31.0));
                bar.set_size(Vector2::new(26.0, 2.0));
                bar.set_mouse_filter(godot::classes::control::MouseFilter::IGNORE);
                b.add_child(&bar);
            }
            let v = it.variant;
            b.signals()
                .pressed()
                .connect_other(&gd, move |g: &mut Self| g.dressing_pick(slot, v));
            grid.add_child(&b);
            d.widgets.insert(DFocus::Item(slot, v), b.upcast());
        }
        scroll.add_child(&grid);
        split.add_child(&scroll);

        // Info + dyes.
        let mut right = vbox(2);
        right.set_custom_minimum_size(Vector2::new(150.0, 0.0));
        let mut info = small("");
        info.set_autowrap_mode(godot::classes::text_server::AutowrapMode::WORD_SMART);
        info.set_custom_minimum_size(Vector2::new(150.0, 84.0));
        info.set_text(&Self::dressing_info(d, acct));
        right.add_child(&info);
        d.info = Some(info);
        // Pell's rotating cosmetics stock: buy the picked piece here.
        if let Some((s, v)) = d.picked
            && let Some(it) = catalog().item(s, v)
            && it.source.kind == SourceKind::Shop
            && !item_unlocked(acct, Some(&d.draft), it)
        {
            let stock = crate::logic::cosmetic_catalog::shop_stock(shop_seed(), SHOP_STOCK);
            if stock.iter().any(|x| x.id == it.id) {
                let price = it.source.price.unwrap_or(0);
                let mut b = button(&format!("Buy for {price} coins"));
                b.set_disabled(self.character.coins < price);
                b.signals()
                    .pressed()
                    .connect_other(&gd, |g: &mut Self| g.dressing_press(DFocus::Buy));
                right.add_child(&b);
                d.widgets.insert(DFocus::Buy, b.upcast());
            } else {
                let mut l = small("Not in Pell's stock today.");
                l.add_theme_color_override("font_color", theme::dim());
                right.add_child(&l);
            }
        }
        let fav = button("Favourite");
        fav.signals()
            .pressed()
            .connect_other(&gd, |g: &mut Self| g.dressing_press(DFocus::Fav));
        right.add_child(&fav);
        d.widgets.insert(DFocus::Fav, fav.upcast());
        if shown.get(slot).is_some() {
            let ext = d.draft.dye_ext(slot);
            let prim = if slot == Slot::Body {
                None
            } else {
                Some(d.draft.tint(slot))
            };
            let chans: [(u8, &str, Option<Rgba8>); 3] = [
                (0, "Main", prim),
                (
                    1,
                    if slot == Slot::Hair {
                        "Tips"
                    } else if slot == Slot::Face {
                        "Iris"
                    } else if slot == Slot::Mouth {
                        "Beard"
                    } else {
                        "Second"
                    },
                    ext.dye2,
                ),
                (2, "Trim", ext.dye3),
            ];
            for (ch, name, val) in chans {
                if ch == 0 && slot == Slot::Body {
                    continue;
                }
                let mut r = hbox(2);
                let mut l = small(name);
                l.set_custom_minimum_size(Vector2::new(28.0, 0.0));
                r.add_child(&l);
                for dir in [-1i8, 1] {
                    let b = button(if dir < 0 { "<" } else { ">" });
                    b.signals()
                        .pressed()
                        .connect_other(&gd, move |g: &mut Self| g.dressing_dye(ch, dir));
                    r.add_child(&b);
                    d.widgets.insert(DFocus::Dye(ch, dir), b.upcast());
                }
                match val {
                    Some(c) => {
                        r.add_child(&swatch(c));
                        // (A fixed 50 px name pushed the row past the panel: "Glacier",
                        // "Slate" were cut at the right edge.)
                        let mut n = small(dye_name(c).unwrap_or("custom"));
                        n.set_h_size_flags(SizeFlags::EXPAND_FILL);
                        n.set_text_overrun_behavior(
                            godot::classes::text_server::OverrunBehavior::TRIM_ELLIPSIS,
                        );
                        n.set_custom_minimum_size(Vector2::new(0.0, theme::clipping_row_h()));
                        r.add_child(&n);
                    }
                    None => r.add_child(&small("default")),
                }
                right.add_child(&r);
            }
            if matches!(
                slot,
                Slot::Top | Slot::Bottom | Slot::Cape | Slot::Headgear | Slot::Hip | Slot::FaceAcc
            ) {
                let mut r = hbox(2);
                let mut l = small("Pattern");
                l.set_custom_minimum_size(Vector2::new(34.0, 0.0));
                r.add_child(&l);
                for dir in [-1i8, 1] {
                    let b = button(if dir < 0 { "<" } else { ">" });
                    b.signals()
                        .pressed()
                        .connect_other(&gd, move |g: &mut Self| g.dressing_pattern(dir));
                    r.add_child(&b);
                    d.widgets.insert(DFocus::Pattern(dir), b.upcast());
                }
                let name = catalog()
                    .extra(Extra::Pattern, ext.pattern)
                    .map_or("none", |p| p.name.as_str());
                r.add_child(&small(name));
                right.add_child(&r);
            }
        }
        split.add_child(&right);
        mid.add_child(&split);
    }

    fn dressing_info(d: &Dressing, acct: &crate::logic::account::Account) -> String {
        let cat = catalog();
        let Some(slot) = d.slot() else {
            return String::new();
        };
        let (s, v) = d
            .picked
            .unwrap_or((slot, d.shown().get(slot).map_or(0, |p| p.id)));
        if v == 0 {
            return match d.draft.wardrobe.get(&s) {
                Some(Look::Hidden) => "Hidden, whatever you wear there.",
                _ if GEAR_LOOK_SLOTS.contains(&s) => "As your gear: nothing worn there now.",
                _ => "None",
            }
            .into();
        }
        if v == u16::MAX {
            return "Show what is equipped (gear decides the stats; this only changes the look)."
                .into();
        }
        let Some(it) = cat.item(s, v) else {
            return format!("{} #{v}", slot_label(s));
        };
        let owned = item_unlocked(acct, Some(&d.draft), it) || d.draft.owns_look(s, v);
        let mut t = it.name.clone();
        if let Some(set) = it.set.as_deref().and_then(|x| cat.set(x)) {
            t.push_str(&format!("\nSet: {}", set.name));
        }
        if owned {
            t.push_str("\nUnlocked");
        } else {
            t.push_str(&format!("\nLocked - {}", it.how()));
            t.push_str("\n(try-on only)");
        }
        if it.source.kind == SourceKind::Gear && owned {
            t.push_str(" (gear look)");
        }
        t
    }

    fn dressing_style_panel(
        &self,
        d: &mut Dressing,
        mid: &mut Gd<VBoxContainer>,
        acct: &crate::logic::account::Account,
    ) {
        let gd = self.to_gd();
        let st = d.draft.appearance.style.clone();
        let cat = catalog();
        mid.add_child(&label("Style", "HeaderLabel"));
        for (k, kind, name, cur) in [
            (0u8, Extra::Stance, "Idle stance", st.stance),
            (1, Extra::Companion, "Companion", st.companion),
            (2, Extra::Badge, "Name badge", st.badge),
            (3, Extra::Plate, "Title style", st.plate),
        ] {
            let mut r = hbox(3);
            let mut l = small(name);
            l.set_custom_minimum_size(Vector2::new(70.0, 0.0));
            r.add_child(&l);
            for dir in [-1i8, 1] {
                let b = button(if dir < 0 { "<" } else { ">" });
                b.signals()
                    .pressed()
                    .connect_other(&gd, move |g: &mut Self| g.dressing_extra(k, dir));
                r.add_child(&b);
                d.widgets.insert(DFocus::Extra(k, dir), b.upcast());
            }
            let text = match cat.extra(kind, cur) {
                Some(e) if cur != 0 || kind == Extra::Stance => e.name.clone(),
                _ => "none".into(),
            };
            r.add_child(&small(&text));
            if kind == Extra::Badge
                && let Some(icon) = crate::nodes::nameplate::badge_icon(cur)
            {
                let mut tr = godot::classes::TextureRect::new_alloc();
                tr.set_texture(&icon);
                r.add_child(&tr);
            }
            if kind == Extra::Companion
                && let Some(icon) = crate::nodes::companion::Companion::icon(cur)
            {
                let mut tr = godot::classes::TextureRect::new_alloc();
                tr.set_texture(&icon);
                r.add_child(&tr);
            }
            mid.add_child(&r);
            let locked: Vec<&str> = cat
                .extras(kind)
                .iter()
                .filter(|e| !extra_unlocked(acct, kind, e))
                .map(|e| e.name.as_str())
                .collect();
            let more = if kind == Extra::Companion {
                // (Twenty names were three lines.)
                "  Names, colours and where to find more: character menu > Companions".to_owned()
            } else if locked.is_empty() {
                String::new()
            } else {
                format!("  locked: {}", locked.join(", "))
            };
            if !more.is_empty() {
                let mut h = small(&more);
                h.add_theme_color_override("font_color", theme::dim());
                // (Clipped, the list was cut off mid-name at the right edge.)
                h.set_autowrap_mode(godot::classes::text_server::AutowrapMode::WORD_SMART);
                h.set_custom_minimum_size(Vector2::new(420.0, 0.0));
                mid.add_child(&h);
            }
        }
        let mut r = hbox(3);
        let mut l = small("Companion name");
        l.set_custom_minimum_size(Vector2::new(70.0, 0.0));
        r.add_child(&l);
        let mut e = crate::nodes::ui::line_edit(&st.companion_name, "its own name");
        e.set_max_length(coop_protocol::MAX_COMPANION_NAME as i32);
        e.set_custom_minimum_size(Vector2::new(120.0, 0.0));
        e.signals()
            .text_changed()
            .connect_other(&gd, |g: &mut Self, t: GString| {
                g.dressing_comp_name(&t.to_string())
            });
        r.add_child(&e);
        d.widgets.insert(DFocus::CompName, e.clone().upcast());
        d.name_edit = Some(e);
        mid.add_child(&r);
        let mut hint = small(
            "Stances and emotes double as poses: try them in the preview. Companions follow you \
             and other players see them; they never fight.",
        );
        hint.set_autowrap_mode(godot::classes::text_server::AutowrapMode::WORD_SMART);
        hint.set_custom_minimum_size(Vector2::new(420.0, 0.0));
        hint.add_theme_color_override("font_color", theme::dim());
        mid.add_child(&hint);
    }

    fn dressing_outfits_panel(
        &self,
        d: &mut Dressing,
        mid: &mut Gd<VBoxContainer>,
        acct: &crate::logic::account::Account,
    ) {
        let gd = self.to_gd();
        mid.add_child(&label("Saved outfits", "HeaderLabel"));
        let mut grid = GridContainer::new_alloc();
        grid.set_columns(2);
        grid.add_theme_constant_override("h_separation", 8);
        for i in 0..OUTFIT_SLOTS {
            let mut r = hbox(2);
            let saved = acct.outfits.get(i).cloned().flatten();
            let mut n = small(&saved.as_ref().map_or_else(
                || format!("{}: empty", i + 1),
                |o| format!("{}: {}", i + 1, o.name),
            ));
            // (Clipping labels need two pixels over the font size or the glyph tops are cut.)
            n.set_custom_minimum_size(Vector2::new(76.0, theme::clipping_row_h()));
            n.set_clip_text(true);
            r.add_child(&n);
            for (f, text) in [
                (DFocus::OutfitSave(i), "Save"),
                (DFocus::OutfitWear(i), "Wear"),
                (DFocus::OutfitCode(i), "Code"),
            ] {
                let mut b = button(text);
                if saved.is_none() && text != "Save" {
                    b.set_disabled(true);
                }
                b.signals()
                    .pressed()
                    .connect_other(&gd, move |g: &mut Self| g.dressing_press(f));
                r.add_child(&b);
                d.widgets.insert(f, b.upcast());
            }
            grid.add_child(&r);
        }
        mid.add_child(&grid);
        let mut r = hbox(3);
        r.add_child(&small("Outfit code"));
        let mut e = crate::nodes::ui::line_edit("", "paste a friend's LB code");
        e.set_custom_minimum_size(Vector2::new(210.0, 0.0));
        r.add_child(&e);
        d.code_edit = Some(e);
        for (f, text) in [(DFocus::CodeTry, "Try on"), (DFocus::CodeWear, "Wear")] {
            let b = button(text);
            b.signals()
                .pressed()
                .connect_other(&gd, move |g: &mut Self| g.dressing_press(f));
            r.add_child(&b);
            d.widgets.insert(f, b.upcast());
        }
        mid.add_child(&r);
        let mut code = small(&format!(
            "This look: {}",
            outfit::encode(&d.draft.effective_appearance())
        ));
        code.set_clip_text(true);
        code.set_custom_minimum_size(Vector2::new(420.0, theme::clipping_row_h()));
        mid.add_child(&code);
        mid.add_child(&label("Wishlist", "HeaderLabel"));
        if acct.wishlist.is_empty() {
            let mut h = small("Inspect another player and save their look here.");
            h.add_theme_color_override("font_color", theme::dim());
            mid.add_child(&h);
        }
        let mut wl = hbox(2);
        for (i, w) in acct.wishlist.iter().enumerate().take(6) {
            let b = button(&w.name);
            b.signals()
                .pressed()
                .connect_other(&gd, move |g: &mut Self| g.dressing_press(DFocus::Wish(i)));
            wl.add_child(&b);
            d.widgets.insert(DFocus::Wish(i), b.upcast());
        }
        mid.add_child(&wl);
    }

    // -- actions --------------------------------------------------------------------------------

    fn dressing_focus(&mut self, f: DFocus) {
        let Some(mut d) = self.dress.take() else {
            return;
        };
        self.dressing_focus_with(&mut d, f);
        self.dress = Some(d);
    }

    fn dressing_focus_with(&self, d: &mut Dressing, f: DFocus) {
        d.focus = f;
        if let DFocus::Item(s, v) = f {
            d.picked = Some((s, v));
            // Focusing a locked piece tries it on (preview only).
            let locked = v != 0
                && v != u16::MAX
                && !d.draft.owns_look(s, v)
                && catalog()
                    .item(s, v)
                    .is_none_or(|it| !item_unlocked(self.acct(), Some(&d.draft), it));
            if locked {
                d.tryon.insert(s, v);
            } else {
                d.tryon.remove(&s);
            }
            self.dressing_refresh_with(d);
        }
    }

    pub(super) fn dressing_set_tab(&mut self, tab: DTab, sub: usize) {
        if let Some(d) = &mut self.dress {
            d.tab = tab;
            d.sub = sub;
            d.tryon.clear();
            d.picked = None;
            d.preview_look = None;
            d.focus = if sub > 0
                || tab.slots().len() > 1 && sub == 0 && matches!(d.focus, DFocus::Sub(_))
            {
                DFocus::Sub(sub)
            } else {
                DFocus::Tab(tab)
            };
            // Show the slot's dyes on a pose that shows them.
            godot_print!("[wardrobe] tab {}", tab.title());
        }
        self.dressing_rebuild();
    }

    /// Picks variant `v` for `slot` (0 = none / hidden, `u16::MAX` = show gear).
    pub(super) fn dressing_pick(&mut self, slot: Slot, v: u16) {
        crate::nodes::audio::play(crate::logic::audio::ev::CLOTH_RUSTLE);
        let acct = self.acct().clone();
        let Some(d) = &mut self.dress else { return };
        d.preview_look = None;
        d.focus = DFocus::Item(slot, v);
        let c = &mut d.draft;
        let ok = if v == u16::MAX {
            c.set_look(slot, None)
        } else if GEAR_LOOK_SLOTS.contains(&slot) {
            if v == 0 {
                c.set_look(slot, Some(Look::Hidden))
            } else {
                c.set_look(slot, Some(Look::Part(v)))
            }
        } else if v == 0 {
            c.appearance.set(slot, None);
            true
        } else if c.owns_look(slot, v)
            || catalog()
                .item(slot, v)
                .is_some_and(|it| item_unlocked(&acct, Some(c), it))
        {
            let tint = c
                .appearance
                .get(slot)
                .map_or_else(|| default_tint(slot, c), |p| p.tint);
            c.appearance.set(slot, Some(PartRef::new(v, tint)));
            true
        } else {
            false
        };
        if ok {
            d.tryon.remove(&slot);
            d.message.clear();
            // A first pick of a set piece takes the set's colours.
            if v != 0 && v != u16::MAX {
                apply_default_dyes(c, slot, v);
            }
            godot_print!("[wardrobe] picked {} {v}", slot.as_str());
        } else {
            d.tryon.insert(slot, v);
            let hint = catalog().item(slot, v).map_or(String::new(), |i| i.how());
            d.message = format!("Locked - {hint}. Shown as a try-on only.");
            godot_print!("[wardrobe] tried on locked {} {v}", slot.as_str());
        }
        self.dressing_rebuild();
    }

    fn dressing_dye(&mut self, ch: u8, dir: i8) {
        crate::nodes::audio::play(crate::logic::audio::ev::DYE_TICK);
        let dyes = usable_dye_colours(&self.acct().dyes);
        let Some(d) = &mut self.dress else { return };
        let Some(slot) = d.slot() else { return };
        d.focus = DFocus::Dye(ch, dir);
        let c = &mut d.draft;
        if ch == 0 {
            let cur = c.tint(slot);
            let i = dyes.iter().position(|x| *x == cur).map_or(0, |i| i as i32);
            let next = dyes[(i + i32::from(dir)).rem_euclid(dyes.len() as i32) as usize];
            c.set_tint(slot, next);
        } else {
            // "default" is one step of the cycle (index -1).
            let mut ext = c.dye_ext(slot);
            let cur = if ch == 1 { ext.dye2 } else { ext.dye3 };
            let i = cur
                .and_then(|x| dyes.iter().position(|y| *y == x))
                .map_or(-1, |i| i as i32);
            let n = dyes.len() as i32 + 1;
            let j = (i + 1 + i32::from(dir)).rem_euclid(n) - 1;
            let val = (j >= 0).then(|| dyes[j as usize]);
            if ch == 1 {
                ext.dye2 = val;
            } else {
                ext.dye3 = val;
            }
            c.set_dye_ext(slot, ext);
        }
        godot_print!("[wardrobe] dye {} channel {ch}", slot.as_str());
        self.dressing_rebuild();
    }

    fn dressing_pattern(&mut self, dir: i8) {
        crate::nodes::audio::play(crate::logic::audio::ev::DYE_TICK);
        let acct = self.acct().clone();
        let Some(d) = &mut self.dress else { return };
        let Some(slot) = d.slot() else { return };
        d.focus = DFocus::Pattern(dir);
        let mut opts: Vec<u8> = vec![0];
        opts.extend(
            catalog()
                .patterns
                .iter()
                .filter(|p| extra_unlocked(&acct, Extra::Pattern, p))
                .map(|p| p.num),
        );
        let mut ext = d.draft.dye_ext(slot);
        let i = opts.iter().position(|p| *p == ext.pattern).unwrap_or(0) as i32;
        ext.pattern = opts[(i + i32::from(dir)).rem_euclid(opts.len() as i32) as usize];
        d.draft.set_dye_ext(slot, ext);
        godot_print!("[wardrobe] pattern {} = {}", slot.as_str(), ext.pattern);
        self.dressing_rebuild();
    }

    fn dressing_skin(&mut self, dir: i8) {
        let Some(d) = &mut self.dress else { return };
        d.focus = DFocus::Skin(dir);
        let n = SKIN_TONES.len() as i32;
        let i = SKIN_TONES
            .iter()
            .position(|t| *t == d.draft.appearance.skin)
            .map_or(0, |i| i as i32);
        d.draft.appearance.skin = SKIN_TONES[(i + i32::from(dir)).rem_euclid(n) as usize];
        self.dressing_rebuild();
    }

    fn dressing_extra(&mut self, k: u8, dir: i8) {
        let acct = self.acct().clone();
        let Some(d) = &mut self.dress else { return };
        d.focus = DFocus::Extra(k, dir);
        let kind = [Extra::Stance, Extra::Companion, Extra::Badge, Extra::Plate][usize::from(k)];
        let mut opts: Vec<u8> = Vec::new();
        if kind != Extra::Stance && !catalog().extras(kind).iter().any(|e| e.num == 0) {
            opts.push(0);
        }
        opts.extend(
            catalog()
                .extras(kind)
                .iter()
                .filter(|e| extra_unlocked(&acct, kind, e))
                .map(|e| e.num),
        );
        let st = &mut d.draft.appearance.style;
        let cur = match kind {
            Extra::Stance => &mut st.stance,
            Extra::Companion => &mut st.companion,
            Extra::Badge => &mut st.badge,
            _ => &mut st.plate,
        };
        let i = opts.iter().position(|x| x == cur).unwrap_or(0) as i32;
        *cur = opts[(i + i32::from(dir)).rem_euclid(opts.len() as i32) as usize];
        godot_print!("[wardrobe] style {:?} = {}", kind, *cur);
        if kind == Extra::Companion {
            // With the name, colour and accessory it has.
            let num = st.companion;
            crate::logic::companion::bond::dress(&acct, st, num);
        }
        if kind == Extra::Stance {
            d.pose = 0;
            d.auto_pose = false;
        }
        self.dressing_rebuild();
    }

    fn dressing_comp_name(&mut self, name: &str) {
        if let Some(d) = &mut self.dress {
            d.draft.appearance.style.companion_name = name.to_owned();
            d.draft.appearance.sanitize();
        }
        self.dressing_refresh_preview();
    }

    fn dressing_pose(&mut self, dir: i8) {
        if let Some(d) = &mut self.dress {
            d.focus = DFocus::Pose(dir);
            d.auto_pose = false;
            d.pose = (d.pose as i32 + i32::from(dir)).rem_euclid(POSES.len() as i32) as usize;
            godot_print!("[wardrobe] pose {}", POSES[d.pose].0);
        }
        self.dressing_rebuild();
    }

    fn dressing_turn(&mut self) {
        if let Some(d) = &mut self.dress {
            d.focus = DFocus::Turn;
            d.facing = -d.facing;
            Self::dressing_apply_pose(d);
        }
    }

    pub(super) fn dressing_press(&mut self, f: DFocus) {
        let acct_snapshot = self.acct().clone();
        let Some(d) = &mut self.dress else { return };
        d.focus = f;
        match f {
            DFocus::Done => {
                self.close_dressing(true);
                return;
            }
            DFocus::Cancel => {
                self.close_dressing(false);
                return;
            }
            DFocus::Compare => d.compare = !d.compare,
            DFocus::Random => {
                if d.fresh {
                    d.tryon.clear();
                    d.preview_look = None;
                    let mut draft = std::mem::take(&mut d.draft);
                    self.fe_new_reroll(&mut draft);
                    if let Some(d) = &mut self.dress {
                        d.draft = draft;
                    }
                } else {
                    randomise(d, &acct_snapshot);
                }
                godot_print!("[wardrobe] randomised");
            }
            DFocus::HideHelm | DFocus::HideWeapon => {
                let s = if f == DFocus::HideHelm {
                    Slot::Headgear
                } else {
                    Slot::Weapon
                };
                if d.draft.wardrobe.get(&s) == Some(&Look::Hidden) {
                    d.draft.set_look(s, None);
                } else {
                    d.draft.set_look(s, Some(Look::Hidden));
                }
            }
            DFocus::Buy => {
                let Some(it) = d.picked.and_then(|(s, v)| catalog().item(s, v)) else {
                    return;
                };
                let price = it.source.price.unwrap_or(0);
                let key = crate::logic::cosmetic_catalog::key_item(&it.id);
                if self.character.coins >= price {
                    let bought = self.with_account(|c, a| {
                        c.coins -= price;
                        crate::logic::cosmetic_catalog::grant_key(a, &key);
                        a.sync_character(c);
                    });
                    if let Err(e) = bought {
                        use crate::nodes::speech;
                        speech::say_as("wardrobe", &e, speech::Priority::Normal);
                        if let Some(d) = &mut self.dress {
                            d.message = e;
                        }
                        self.dressing_rebuild();
                        return;
                    }
                    let (slot, v) = (it.slot.unwrap_or(Slot::Top), it.variant);
                    if let Some(d) = &mut self.dress {
                        d.draft.coins = self.character.coins;
                        d.draft.owned_looks.insert((slot, v));
                        d.message = format!("Bought {} for {price} coins.", it.name);
                    }
                    self.econ_mark_dirty();
                    self.save_both();
                    godot_print!("[wardrobe] bought {} for {price}", it.id);
                    crate::nodes::audio::play(crate::logic::audio::ev::RARE_ITEM);
                }
            }
            DFocus::Fav => {
                let Some((s, v)) = d
                    .picked
                    .or_else(|| d.slot().and_then(|s| d.shown().get(s).map(|p| (s, p.id))))
                else {
                    return;
                };
                if let Some(it) = catalog().item(s, v) {
                    let id = it.id.clone();
                    let acct = self.account();
                    if !acct.favourites.remove(&id) {
                        acct.favourites.insert(id);
                    }
                    self.econ_mark_dirty();
                }
            }
            DFocus::OutfitSave(i) => {
                let code = outfit::encode(&d.draft.effective_appearance());
                let name = format!("Outfit {}", i + 1);
                let acct = self.account();
                acct.outfits.resize(OUTFIT_SLOTS, None);
                acct.outfits[i] = Some(SavedOutfit {
                    name,
                    code: code.clone(),
                });
                self.econ_mark_dirty();
                self.econ_save();
                godot_print!("[wardrobe] saved outfit {} {code}", i + 1);
                if let Some(d) = &mut self.dress {
                    d.message = format!("Saved in slot {}.", i + 1);
                }
            }
            DFocus::OutfitWear(i) => {
                if let Some(code) = acct_snapshot
                    .outfits
                    .get(i)
                    .cloned()
                    .flatten()
                    .map(|o| o.code)
                {
                    self.dressing_wear_code(&code);
                }
            }
            DFocus::OutfitCode(i) => {
                if let Some(code) = acct_snapshot
                    .outfits
                    .get(i)
                    .cloned()
                    .flatten()
                    .map(|o| o.code)
                {
                    DisplayServer::singleton().clipboard_set(&code);
                    if let Some(e) = &mut d.code_edit {
                        e.set_text(&code);
                    }
                    d.message = "Code copied to the clipboard.".into();
                    godot_print!("[wardrobe] outfit code {code}");
                }
            }
            DFocus::CodeTry | DFocus::CodeWear => {
                let text = d
                    .code_edit
                    .as_ref()
                    .map(|e| e.get_text().to_string())
                    .unwrap_or_default();
                let text = if text.trim().is_empty() {
                    DisplayServer::singleton().clipboard_get().to_string()
                } else {
                    text
                };
                if f == DFocus::CodeWear {
                    self.dressing_wear_code(&text);
                } else {
                    match outfit::decode(&text) {
                        Ok(look) => {
                            d.preview_look = Some(look);
                            d.message =
                                "Trying on the code's look (Wear keeps what you own).".into();
                            godot_print!("[wardrobe] code tried on");
                        }
                        Err(e) => d.message = format!("Code: {e}"),
                    }
                }
            }
            DFocus::Wish(i) => {
                if let Some(w) = acct_snapshot.wishlist.get(i)
                    && let Ok(look) = outfit::decode(&w.code)
                {
                    d.preview_look = Some(look);
                    if let Some(e) = &mut d.code_edit {
                        e.set_text(&w.code);
                    }
                    d.message = format!("Trying on {}'s look.", w.name);
                }
            }
            _ => {}
        }
        self.dressing_rebuild();
    }

    /// Wears an outfit code on the draft: every piece the character owns, with its dyes;
    /// reports how many were missing.
    pub(super) fn dressing_wear_code(&mut self, code: &str) {
        let acct = self.acct().clone();
        let Some(d) = &mut self.dress else { return };
        match outfit::decode(code) {
            Ok(look) => {
                let missing = wear_look(&mut d.draft, &look, &acct);
                d.preview_look = None;
                d.message = if missing == 0 {
                    "Outfit on.".into()
                } else {
                    format!("Outfit on; {missing} locked piece(s) left out.")
                };
                godot_print!("[wardrobe] outfit worn (missing {missing})");
            }
            Err(e) => d.message = format!("Code: {e}"),
        }
    }

    // -- creator / self-test helpers ------------------------------------------------------------

    /// Re-reads the character into the draft (after direct edits, e.g. the creator self-test).
    pub(super) fn dressing_sync_draft(&mut self) {
        let c = self.character.clone();
        if let Some(d) = &mut self.dress {
            d.draft = c;
        }
        self.dressing_refresh_preview();
    }
}

fn default_tint(slot: Slot, c: &Character) -> Rgba8 {
    match slot {
        Slot::Brows => c
            .appearance
            .get(Slot::Hair)
            .map_or(Rgba8::rgb(70, 45, 30), |p| p.tint),
        Slot::Mouth | Slot::Face | Slot::Body | Slot::Weapon => Rgba8::WHITE,
        _ => c.tint(slot),
    }
}

/// The set colours of a catalogue piece become the slot's dyes the first time it is picked.
fn apply_default_dyes(c: &mut Character, slot: Slot, v: u16) {
    let Some(it) = catalog().item(slot, v) else {
        return;
    };
    let Some([p, s, t]) = it.dyes.clone() else {
        return;
    };
    let dye = |id: &str| crate::logic::cosmetics::dye(id).map(|d| d.rgb);
    if let Some(p) = dye(&p) {
        c.set_tint(slot, p);
    }
    let mut ext = c.dye_ext(slot);
    ext.dye2 = dye(&s);
    ext.dye3 = dye(&t);
    c.set_dye_ext(slot, ext);
}

/// Puts `look` on `c` where owned (gear slots as wardrobe looks). Returns locked pieces left out.
pub(super) fn wear_look(
    c: &mut Character,
    look: &Appearance,
    acct: &crate::logic::account::Account,
) -> usize {
    let mut missing = 0;
    c.appearance.skin = look.skin;
    c.appearance.style = look.style.clone();
    // Style extras the account lacks fall back to none.
    for (kind, v) in [
        (Extra::Companion, &mut c.appearance.style.companion),
        (Extra::Badge, &mut c.appearance.style.badge),
        (Extra::Plate, &mut c.appearance.style.plate),
        (Extra::Stance, &mut c.appearance.style.stance),
    ] {
        if *v != 0
            && !catalog()
                .extra(kind, *v)
                .is_some_and(|e| extra_unlocked(acct, kind, e))
        {
            *v = 0;
            missing += 1;
        }
    }
    // (A code names the kind of companion; yours has its own name and colour.)
    let out = c.appearance.style.companion;
    crate::logic::companion::bond::dress(acct, &mut c.appearance.style, out);
    for s in Slot::DRAW_ORDER {
        let want = look.get(s);
        let gear = GEAR_LOOK_SLOTS.contains(&s);
        match want {
            None => {
                if gear {
                    c.set_look(s, Some(Look::Hidden));
                } else if s.optional() {
                    c.appearance.set(s, None);
                }
            }
            Some(p) => {
                let owned = c.owns_look(s, p.id)
                    || catalog()
                        .item(s, p.id)
                        .is_some_and(|it| item_unlocked(acct, Some(c), it));
                if !owned {
                    missing += 1;
                    continue;
                }
                if gear {
                    c.set_look(s, Some(Look::Part(p.id)));
                } else {
                    c.appearance.set(s, Some(PartRef::new(p.id, p.tint)));
                }
                if s != Slot::Body {
                    c.set_tint(s, p.tint);
                }
                c.set_dye_ext(
                    s,
                    DyeExt {
                        dye2: p.dye2,
                        dye3: p.dye3,
                        pattern: p.pattern,
                    },
                );
            }
        }
    }
    missing
}

fn randomise(d: &mut Dressing, acct: &crate::logic::account::Account) {
    let dyes = usable_dye_colours(&acct.dyes);
    let mut rng = d.rng;
    let c = &mut d.draft;
    for s in Slot::DRAW_ORDER {
        if s == Slot::Weapon {
            continue;
        }
        let opts = c.look_options(s, 0);
        if opts.is_empty() {
            continue;
        }
        // Optional extras are left off half the time.
        if s.optional()
            && matches!(s, Slot::FaceAcc | Slot::Hip | Slot::Cape | Slot::Headgear)
            && next_rng(&mut rng).is_multiple_of(2)
        {
            if GEAR_LOOK_SLOTS.contains(&s) {
                c.set_look(s, Some(Look::Hidden));
            } else {
                c.appearance.set(s, None);
            }
            continue;
        }
        let v = opts[(next_rng(&mut rng) as usize) % opts.len()];
        let tint = dyes[(next_rng(&mut rng) as usize) % dyes.len()];
        if GEAR_LOOK_SLOTS.contains(&s) {
            c.set_look(s, Some(Look::Part(v)));
        } else {
            c.appearance.set(s, Some(PartRef::new(v, tint)));
        }
        if !matches!(s, Slot::Body | Slot::Face | Slot::Mouth) {
            c.set_tint(s, tint);
        }
        let d2 = (next_rng(&mut rng).is_multiple_of(2))
            .then(|| dyes[(next_rng(&mut rng) as usize) % dyes.len()]);
        c.set_dye_ext(
            s,
            DyeExt {
                dye2: d2,
                dye3: None,
                pattern: 0,
            },
        );
    }
    c.appearance.skin = SKIN_TONES[(next_rng(&mut rng) as usize) % SKIN_TONES.len()];
    d.rng = rng;
}
