//! Character menu tab "Kit": the 3-slot ability bar, learned abilities, relic slots (worn
//! relics and relics in the bag), Hearthmend and movement unlocks. Kept apart from `menus.rs`,
//! which only routes the tab, its focus targets and their details here.

use godot::classes::control::SizeFlags;
use godot::classes::{
    Button, HBoxContainer, Label, PanelContainer, ScrollContainer, VBoxContainer,
};
use godot::prelude::*;

use super::Game;
use super::menus::{Focus, Menu};
use crate::logic::items::{Item, ItemKind, tooltip};
use crate::logic::kit::ability::SLOTS;
use crate::logic::kit::data::{AbilityDef, AbilityKind, kit};
use crate::nodes::theme;

fn label(text: &str, variation: &str) -> Gd<Label> {
    let mut l = Label::new_alloc();
    l.set_text(text);
    if !variation.is_empty() {
        l.set_theme_type_variation(variation);
    }
    l
}

/// A dim label that wraps inside its column.
fn note(text: &str) -> Gd<Label> {
    let mut l = label(text, "DimLabel");
    l.set_autowrap_mode(godot::classes::text_server::AutowrapMode::WORD_SMART);
    l.set_custom_minimum_size(Vector2::new(130.0, 0.0));
    l
}

fn vbox(sep: i32) -> Gd<VBoxContainer> {
    let mut v = VBoxContainer::new_alloc();
    v.add_theme_constant_override("separation", sep);
    v
}

/// A list button with an icon and a name.
fn entry(icon: Option<Gd<godot::classes::Texture2D>>, text: &str, w: f32) -> Gd<Button> {
    let mut b = Button::new_alloc();
    theme::set_row(&mut b, false);
    crate::nodes::ui::add_sounds(&b);
    b.set_text(text);
    b.set_custom_minimum_size(Vector2::new(w, 18.0));
    b.set_text_alignment(godot::global::HorizontalAlignment::LEFT);
    b.set_clip_text(true);
    if let Some(t) = icon {
        b.set_button_icon(&t);
    }
    b
}

/// Ability description lines (also the Lorestone tooltip's long form).
pub(super) fn ability_lines(d: &AbilityDef, g: &Game) -> Vec<(String, Color)> {
    let p = g.character.combat();
    let relics = g.character.bonuses();
    let stats = g.character.stats();
    let c = crate::logic::kit::ability::Caster {
        attack: p.attack,
        max_hp: p.max_hp,
        defence: p.defence,
        dash_pct: stats.get(crate::logic::stats::Stat::DashCooldown),
    };
    let mut out = vec![(d.name.clone(), theme::COL_ACCENT)];
    out.push((
        format!(
            "{:.0} kindle   {:.1}s cooldown   telegraph {:.2}s",
            crate::logic::kit::ability::cost(d, &relics),
            crate::logic::kit::ability::cooldown(d, &c, &relics),
            d.windup
        ),
        theme::COL_DIM,
    ));
    if d.power > 0 {
        let per = crate::logic::kit::ability::ability_damage(d.power, p.attack, false);
        let ticks = if matches!(d.kind, AbilityKind::Spin | AbilityKind::Cloud) {
            format!(
                " x{}",
                d.ticks.max((d.secs / d.interval.max(0.05)).round() as u8)
            )
        } else {
            String::new()
        };
        out.push((
            format!("{per} damage{ticks} ({}% Attack)", d.power),
            theme::good(),
        ));
    }
    if d.heal_pct > 0 {
        let h = crate::logic::kit::ability::heal_amount(d, &c, p.max_hp);
        out.push((
            format!(
                "Heals {}% Max HP (you: +{h}), scales with your Max HP",
                d.heal_pct
            ),
            theme::good(),
        ));
    }
    if let Some(st) = &d.status
        && let Some(sd) = kit().status_by_id(&st.0)
    {
        let extra = if d.kind == AbilityKind::Guard {
            format!(
                " ({}% of the next hit absorbed)",
                crate::logic::kit::ability::shield_power(
                    if st.2 > 0 { st.2 } else { sd.magnitude },
                    &c
                )
            )
        } else {
            String::new()
        };
        out.push((
            format!("{} for {:.1}s{extra}", sd.name, relics.status_secs(st.1)),
            Color::from_rgba8(sd.color[0], sd.color[1], sd.color[2], 255),
        ));
    }
    if d.kind.is_support() {
        out.push((
            format!("Reaches allies within {:.0} px", d.radius),
            theme::COL_DIM,
        ));
    }
    out.push((d.blurb.clone(), theme::COL_TEXT));
    out
}

impl Game {
    pub(super) fn build_kit_tab(&self, m: &mut Menu, body: &mut Gd<HBoxContainer>) {
        let gd = self.to_gd();
        let c = &self.character;
        let k = &c.kit;

        // Bar + learned abilities.
        let mut left = vbox(2);
        left.set_custom_minimum_size(Vector2::new(232.0, 0.0));
        let keys = ["ability_1", "ability_2", "ability_3"].map(crate::nodes::prefs::key_label);
        left.add_child(&label(
            &format!("Ability bar  {}", keys.join(" ")),
            "HeaderLabel",
        ));
        for slot in 0..SLOTS {
            let d = k.slot_def(slot);
            let text = format!(
                "{}{} {}",
                if m.kit_slot == slot { ">" } else { " " },
                slot + 1,
                d.map_or("(empty)", |d| d.name.as_str())
            );
            let icon = d.and_then(|d| theme::icon_by_key(&format!("ability_{}", d.id)));
            let mut b = entry(icon, &text, 228.0);
            if m.kit_slot == slot {
                b.add_theme_color_override("font_color", theme::COL_ACCENT);
            }
            b.signals()
                .pressed()
                .connect_other(&gd, move |g: &mut Self| g.kit_menu_pick_slot(slot));
            self.connect_kit_focus(&b, Focus::KitSlot(slot));
            left.add_child(&b);
            m.widgets.insert(Focus::KitSlot(slot), b.upcast());
        }
        left.add_child(&label(
            &format!(
                "Learned ({}) - press to put on slot {}",
                k.known().len(),
                m.kit_slot + 1
            ),
            "DimLabel",
        ));
        let learned: Vec<&AbilityDef> = kit().abilities.iter().filter(|a| k.knows(&a.id)).collect();
        let mut grid = godot::classes::GridContainer::new_alloc();
        grid.set_columns(2);
        grid.add_theme_constant_override("h_separation", 2);
        grid.add_theme_constant_override("v_separation", 2);
        for (n, a) in learned.iter().enumerate() {
            let icon = theme::icon_by_key(&format!("ability_{}", a.id));
            let b = entry(icon, &a.name, 113.0);
            let id = a.id.clone();
            b.signals()
                .pressed()
                .connect_other(&gd, move |g: &mut Self| g.kit_menu_assign(&id, n));
            self.connect_kit_focus(&b, Focus::KitLearned(n));
            grid.add_child(&b);
            m.widgets.insert(Focus::KitLearned(n), b.upcast());
        }
        left.add_child(&grid);
        if learned.is_empty() {
            left.add_child(&label(
                "Abilities come from skill trees (Emberlore),\nLorestones (drops, Pell's Wares), the forge.",
                "DimLabel",
            ));
        }
        body.add_child(&left);

        // Relics.
        let mut mid = vbox(2);
        mid.set_custom_minimum_size(Vector2::new(140.0, 0.0));
        mid.set_h_size_flags(SizeFlags::SHRINK_BEGIN);
        let slots = c.relic_slots();
        mid.add_child(&label(
            &format!("Relics  {}/{}", k.relics.len(), slots),
            "HeaderLabel",
        ));
        // (Test hooks can wear more than the slots allow: show them all.)
        for i in 0..slots.max(k.relics.len()) {
            let it = k.relics.get(i);
            let icon = it.and_then(|it| theme::item_icon(it.def));
            let text = it.map_or_else(|| "(empty relic slot)".to_owned(), Item::label_with_letter);
            let mut b = entry(icon, &text, 136.0);
            if let Some(it) = it {
                b.add_theme_color_override("font_color", theme::rarity_color(it.rarity));
                b.signals()
                    .pressed()
                    .connect_other(&gd, move |g: &mut Self| g.kit_menu_remove_relic(i));
            }
            self.connect_kit_focus(&b, Focus::KitWorn(i));
            mid.add_child(&b);
            m.widgets.insert(Focus::KitWorn(i), b.upcast());
        }
        let thresholds = crate::logic::skills::skills().relic_slot_thresholds();
        let next = thresholds
            .iter()
            .find(|(t, n)| *t > c.total_level() && usize::from(*n) > slots);
        if let Some((t, _)) = next {
            mid.add_child(&note(&format!("Next relic slot at Total {t}")));
        }
        mid.add_child(&note("In your bag - press to wear"));
        // A full bag holds more relics than the window has room for.
        let mut scroll = ScrollContainer::new_alloc();
        scroll.set_custom_minimum_size(Vector2::new(146.0, 0.0));
        scroll.set_v_size_flags(SizeFlags::EXPAND_FILL);
        scroll.set_horizontal_scroll_mode(godot::classes::scroll_container::ScrollMode::DISABLED);
        scroll.set_follow_focus(true);
        let mut list = vbox(2);
        let mut any = false;
        for (i, it) in c.bag.iter() {
            if !matches!(it.def().map(|d| d.kind), Some(ItemKind::Relic(_))) {
                continue;
            }
            any = true;
            let mut b = entry(theme::item_icon(it.def), &it.label_with_letter(), 136.0);
            b.add_theme_color_override("font_color", theme::rarity_color(it.rarity));
            b.signals()
                .pressed()
                .connect_other(&gd, move |g: &mut Self| g.kit_menu_wear(i));
            self.connect_kit_focus(&b, Focus::KitBag(i));
            list.add_child(&b);
            m.widgets.insert(Focus::KitBag(i), b.upcast());
        }
        scroll.add_child(&list);
        mid.add_child(&scroll);
        if !any {
            list.add_child(&note(
                "None. Elites, bosses and chests drop relics; some are sold or forged.",
            ));
        }
        body.add_child(&mid);

        // Details + kit summary.
        let mut side = PanelContainer::new_alloc();
        side.set_theme_type_variation("InsetPanel");
        side.set_h_size_flags(SizeFlags::EXPAND_FILL);
        let mut dcol = vbox(4);
        let rt = theme::details_text(150.0, 1);
        dcol.add_child(&rt);
        side.add_child(&dcol);
        body.add_child(&side);
        m.details = Some(rt);
    }

    fn connect_kit_focus(&self, b: &Gd<Button>, f: Focus) {
        let gd = self.to_gd();
        b.signals()
            .focus_entered()
            .connect_other(&gd, move |g: &mut Self| g.menu_hover(f));
        b.signals()
            .mouse_entered()
            .connect_other(&gd, move |g: &mut Self| g.menu_hover(f));
    }

    /// Details box text for the Abilities tab's focus targets.
    pub(super) fn kit_details(&self, f: Focus) -> Vec<(String, Color)> {
        let c = &self.character;
        let mut out = match f {
            Focus::KitSlot(i) => match c.kit.slot_def(i) {
                Some(d) => ability_lines(d, self),
                None => vec![(
                    format!("Slot {} is empty: pick a learned ability", i + 1),
                    theme::COL_DIM,
                )],
            },
            Focus::KitLearned(n) => kit()
                .abilities
                .iter()
                .filter(|a| c.kit.knows(&a.id))
                .nth(n)
                .map(|d| ability_lines(d, self))
                .unwrap_or_default(),
            Focus::KitWorn(i) => match c.kit.relics.get(i) {
                Some(it) => item_lines(it, c.combat_level()),
                None => vec![("An empty relic slot".to_owned(), theme::COL_DIM)],
            },
            Focus::KitBag(i) => c
                .bag
                .get(i)
                .map(|it| item_lines(it, c.combat_level()))
                .unwrap_or_default(),
            _ => Vec::new(),
        };
        // Always: the kit summary.
        let mend = &kit().mend;
        out.push((String::new(), theme::COL_DIM));
        out.push((
            format!(
                "{} {}: {:.0} kindle, {:.1}s channel, heals {}%",
                mend.name,
                crate::nodes::prefs::key_label("mend"),
                mend.cost,
                mend.channel,
                mend.heal_pct
            ),
            theme::COL_DIM,
        ));
        let wall = if c.has_wall_jump() {
            "Wall jump: yes".to_owned()
        } else {
            "Wall jump: Vaulting tree or Mossgrip Claws".to_owned()
        };
        let dbl = if c.has_double_jump() {
            "Double jump: yes".to_owned()
        } else {
            "Double jump: Vaulting tree or Updraft Plume".to_owned()
        };
        out.push((wall, theme::COL_DIM));
        out.push((dbl, theme::COL_DIM));
        out
    }

    /// `--menu-shot=DIR`: opens the Skills tab ~4 s into the session, saves
    /// `DIR/abilities_tab.png`, closes it. Counts physics frames (the sim pauses in solo).
    pub(super) fn kit_menu_shot_tick(&mut self) {
        let Some(dir) = self.opts.menu_shot.clone() else {
            return;
        };
        if self.session.is_none() {
            return;
        }
        self.rpg.kit_shot_frames += 1;
        match self.rpg.kit_shot_frames {
            240 => {
                self.open_menu(super::menus::Tab::Abilities);
                self.menu_hover(Focus::KitSlot(0));
            }
            300 => self.combat_screenshot(&dir, "abilities_tab"),
            320 => self.close_menu(),
            _ => {}
        }
    }

    // -- actions (also used by the self-test) ----------------------------------------------------

    pub(super) fn kit_menu_pick_slot(&mut self, slot: usize) {
        if let Some(m) = &mut self.rpg.menu {
            m.kit_slot = slot.min(SLOTS - 1);
            m.focus = Focus::KitSlot(slot);
        }
        self.menu_rebuild();
    }

    /// Puts learned ability `id` on the selected bar slot.
    pub(super) fn kit_menu_assign(&mut self, id: &str, n: usize) -> bool {
        let slot = self.rpg.menu.as_ref().map_or(0, |m| m.kit_slot);
        let ok = self.character.kit.set_slot(slot, Some(id));
        if ok {
            let name = kit().ability(id).map_or(id, |a| a.name.as_str()).to_owned();
            self.menu_message(format!("{name} on slot {}", slot + 1));
            crate::nodes::audio::play(crate::logic::audio::ev::EQUIP);
        }
        if let Some(m) = &mut self.rpg.menu {
            m.focus = Focus::KitLearned(n);
            m.kit_slot = (slot + 1) % SLOTS;
        }
        self.after_change();
        ok
    }

    /// Wears the relic in bag slot `i`.
    pub(super) fn kit_menu_wear(&mut self, i: usize) -> bool {
        match self.character.wear_relic(i) {
            Ok(()) => {
                crate::nodes::audio::play("relic_equip");
                let name = self
                    .character
                    .kit
                    .relics
                    .last()
                    .map(Item::display_name)
                    .unwrap_or_default();
                self.menu_message(format!("Wearing {name}"));
                if let Some(m) = &mut self.rpg.menu {
                    m.focus = Focus::KitWorn(self.character.kit.relics.len().saturating_sub(1));
                }
                self.after_change();
                true
            }
            Err(e) => {
                crate::nodes::audio::play(crate::logic::audio::ev::UI_CANCEL);
                self.menu_message(format!("Can't wear it: {e}"));
                self.menu_rebuild();
                false
            }
        }
    }

    pub(super) fn kit_menu_remove_relic(&mut self, i: usize) -> bool {
        match self.character.remove_relic(i) {
            Ok(()) => {
                self.menu_message("Relic back in the bag");
                self.after_change();
                true
            }
            Err(e) => {
                self.menu_message(format!("Can't take it off: {e}"));
                self.menu_rebuild();
                false
            }
        }
    }

    /// Uses a Lorestone / movement unlock from the bag (menu "Use").
    pub(super) fn kit_use_item(&mut self, slot: usize) -> Option<String> {
        use crate::logic::character::KitUse;
        use crate::logic::items::MoveUnlock;
        let what = |m: MoveUnlock| match m {
            MoveUnlock::WallJump => "wall jump",
            MoveUnlock::DoubleJump => "double jump",
        };
        let msg = match self.character.use_kit_item(slot)? {
            KitUse::Learned(n) => {
                crate::nodes::audio::play(crate::logic::audio::ev::LEVEL_UP);
                format!("Learned {n}! (Skills tab)")
            }
            KitUse::AlreadyKnown(n) => format!("You already know {n}"),
            KitUse::Unlocked(m) => {
                crate::nodes::audio::play(crate::logic::audio::ev::LEVEL_UP);
                format!("Unlocked {}!", what(m))
            }
            KitUse::AlreadyUnlocked(m) => format!("You can already {}", what(m)),
        };
        godot_print!("[ability] {msg}");
        Some(msg)
    }
}

fn item_lines(it: &Item, level: u16) -> Vec<(String, Color)> {
    tooltip(it, None, level)
        .into_iter()
        .map(|(t, tone)| (t, theme::tone_color(tone)))
        .collect()
}
