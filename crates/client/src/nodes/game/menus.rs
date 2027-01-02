//! Character menu (inventory + equipment paper-doll, character sheet, wardrobe) and the
//! character select/create/delete screen. All keyboard/gamepad navigable through Godot's focus
//! system (`ui_*` actions); Esc / B backs out.
//!
//! Screens are rebuilt from scratch after every change (cheap at this size), and focus is
//! restored to a logical target. Focus is always grabbed *deferred*: `grab_focus` emits
//! `focus_entered`, whose handler needs `&mut Game`, which is already bound while we build.

use std::collections::HashMap;

use coop_protocol::{EquipSlot, PartRef, Slot};
use godot::classes::control::{LayoutPreset, SizeFlags};
use godot::classes::{
    Button, ColorRect, Control, GridContainer, HBoxContainer, Input, Label, LineEdit,
    PanelContainer, RichTextLabel, VBoxContainer,
};
use godot::prelude::*;

use super::Game;
use super::selftest::SelfTest;
use crate::logic::character::{Character, GEAR_LOOK_SLOTS, Look, item_for_look};
use crate::logic::inventory::{BAG_COLUMNS, Show, SortBy, View};
use crate::logic::items::{Item, ItemDef, ItemKind, equip_slot_name, equip_slot_tag, tooltip_with};
use crate::logic::paperdoll::SKIN_TONES;
use crate::logic::profiles::ProfileStore;
use crate::logic::stats::{MAX_CRIT, Stat};
use crate::nodes::appearance_rig::{AppearanceRig, variant_count};
use crate::nodes::hands;
use crate::nodes::long_list::{self, Jump, LongList};
use crate::nodes::speech;
use crate::nodes::theme::{self, SLOT_SIZE};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Tab {
    Inventory,
    Character,
    /// Every skill, its XP and its tree (`game/skills_menu.rs`).
    Skills,
    /// Ability bar, relics, movement unlocks (`game/kit_menu.rs`).
    Abilities,
    Wardrobe,
    /// The quest log (`game/quest_log.rs`).
    Quests,
    /// Everyone met and still to be met (`game/companions_tab.rs`).
    Companions,
}

impl Tab {
    const ALL: [Tab; 7] = [
        Tab::Inventory,
        Tab::Character,
        Tab::Quests,
        Tab::Skills,
        Tab::Abilities,
        Tab::Wardrobe,
        Tab::Companions,
    ];
    pub(super) fn title(self) -> &'static str {
        match self {
            Tab::Inventory => "Inventory",
            Tab::Character => "Character",
            Tab::Skills => "Skills",
            Tab::Abilities => "Kit",
            Tab::Wardrobe => "Wardrobe",
            Tab::Quests => "Quests",
            Tab::Companions => "Companions",
        }
    }
}

/// Logical focus targets, so focus survives rebuilds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Focus {
    Tab(Tab),
    Resume,
    Collection,
    Challenges,
    Deeds,
    Charts,
    Bag(usize),
    Equip(EquipSlot),
    Action(usize),
    /// Which kinds the bag shows, and its orders.
    Show,
    SortBy(SortBy),
    /// Skills tab: a skill in the list, a node of the open tree, the tree's buttons
    /// (0 = back to the list, 1 = respec).
    Skill(usize),
    Node(usize),
    SkillButton(u8),
    /// Title picker on the character sheet (0 = previous, 1 = next).
    Title(u8),
    /// Wardrobe row, column (0 = prev, 1 = next, 2 = dye).
    Look(usize, u8),
    /// Abilities tab: bar slot, learned ability, worn relic, relic in bag slot.
    KitSlot(usize),
    KitLearned(usize),
    KitWorn(usize),
    KitBag(usize),
    /// Quest log: a quest in the list.
    Quest(usize),
    /// Companions tab: one of the collection (its number), take out / rename, a colour, an
    /// accessory (its number), the name being edited and its buttons.
    Comp(u8),
    CompAct(u8),
    CompColour(u8),
    CompWear(u8),
    CompEdit(u8),
}

/// What an action list refers to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Sel {
    Bag(usize),
    Equip(EquipSlot),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Action {
    Equip,
    Use,
    Destroy,
    Unequip,
    Cancel,
}

impl Action {
    fn label(self, confirm: bool) -> &'static str {
        match self {
            Action::Equip => "Equip",
            Action::Use => "Use",
            Action::Destroy if confirm => "Really destroy?",
            Action::Destroy => "Destroy",
            Action::Unequip => "Unequip",
            Action::Cancel => "Cancel",
        }
    }
}

/// What can be done with a thing in the bag.
fn bag_actions(def: Option<&ItemDef>) -> Vec<Action> {
    let first = match def.map(|d| d.kind) {
        Some(ItemKind::Equip { .. } | ItemKind::Relic(_)) => Some(Action::Equip),
        Some(
            ItemKind::Potion(_) | ItemKind::Lorestone(_) | ItemKind::Unlock(_) | ItemKind::Chart,
        ) => Some(Action::Use),
        _ => None,
    };
    let rest = [Action::Destroy, Action::Cancel];
    first.into_iter().chain(rest).collect()
}

pub(super) struct Menu {
    root: Gd<Control>,
    pub tab: Tab,
    pub sel: Option<Sel>,
    confirm_destroy: bool,
    pub(super) focus: Focus,
    pub(super) widgets: HashMap<Focus, Gd<Control>>,
    pub(super) details: Option<Gd<RichTextLabel>>,
    message: String,
    /// Abilities tab: the bar slot learned abilities go to.
    pub(super) kit_slot: usize,
    /// Skills tab: the skill whose tree is open (index into the catalogue).
    pub(super) skill_open: Option<usize>,
    /// Skills tab: respec asks once more.
    pub(super) confirm_respec: bool,
    /// Companions tab.
    pub(super) comp: super::companions_tab::CompTab,
    /// The bag's slots as the page shows them, or the Kit tab's relics in the bag: only the rows near
    /// the view are built.
    pub(super) long: Option<(LongList, Long)>,
    pub(super) listed: Vec<usize>,
    /// Where in `listed` the focus was last, and whether something was there: when that is gone,
    /// the next thing takes the focus.
    at: usize,
    had: bool,
    /// How far down the list was before it was built anew.
    scrolled: i32,
}

/// What a page's long list is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Long {
    Bag,
    Relics,
}

impl Long {
    pub(super) fn columns(self) -> usize {
        match self {
            Long::Bag => BAG_COLUMNS,
            Long::Relics => 1,
        }
    }

    fn focus(self, slot: usize) -> Focus {
        match self {
            Long::Bag => Focus::Bag(slot),
            Long::Relics => Focus::KitBag(slot),
        }
    }
}

impl Menu {
    pub(super) fn message_clear(&mut self) {
        self.message.clear();
    }
}

/// RPG-layer state that lives on `Game` (outside a session).
#[derive(Default)]
pub(super) struct RpgState {
    pub store: Option<ProfileStore>,
    /// The lock on its directory, held as long as the game runs (`ProfileStore::claim`).
    pub claim: Option<std::fs::File>,
    /// The single save of versions without profiles, if it is still there.
    pub legacy_save: std::path::PathBuf,
    pub profile_id: Option<String>,
    pub menu: Option<Menu>,
    pub quit_requested: bool,
    pub selftest: Option<SelfTest>,
    pub pending_delete: Option<String>,
    pub new_name: Option<Gd<LineEdit>>,
    /// Self-test only: enemies don't hurt the player.
    pub peaceful: bool,
    /// Account save, hub stations, compendium (see `game/econ.rs`, `game/station.rs`).
    pub econ: super::econ::EconState,
    pub market: super::market::MarketUi,
    /// Where one is in the bestiary (`game/bestiary.rs`).
    pub book: super::bestiary::Book,
    /// `--menu-shot`: physics frames counted (see `game/kit_menu.rs`).
    pub kit_shot_frames: u32,
    /// `--skills-shot`: physics frames counted (see `game/skills_menu.rs`).
    pub skills_shot_frames: u32,
}

/// Wardrobe rows: `None` = skin tone.
const LOOK_ROWS: [Option<Slot>; 9] = [
    None,
    Some(Slot::Hair),
    Some(Slot::Face),
    Some(Slot::Body),
    Some(Slot::Headgear),
    Some(Slot::Top),
    Some(Slot::Bottom),
    Some(Slot::Cape),
    Some(Slot::Weapon),
];

fn slot_title(slot: Slot) -> &'static str {
    match slot {
        Slot::Cape => "Cape",
        Slot::Body => "Body",
        Slot::Bottom => "Bottom",
        Slot::Top => "Top",
        Slot::Face => "Face",
        Slot::Hair => "Hair",
        Slot::Headgear => "Headgear",
        Slot::Weapon => "Weapon",
        Slot::Brows => "Brows",
        Slot::Mouth => "Mouth",
        Slot::FaceAcc => "Face",
        Slot::Hip => "Hip",
    }
}

fn label(text: &str, variation: &str) -> Gd<Label> {
    let mut l = Label::new_alloc();
    l.set_text(text);
    if !variation.is_empty() {
        l.set_theme_type_variation(variation);
    }
    l
}

fn button(text: &str) -> Gd<Button> {
    let mut b = Button::new_alloc();
    b.set_text(text);
    crate::nodes::ui::add_sounds(&b);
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

fn spacer() -> Gd<Control> {
    let mut c = Control::new_alloc();
    c.set_h_size_flags(SizeFlags::EXPAND_FILL);
    c
}

/// The button of an order: the one in use has the arrow, down for its usual way and up for the other.
pub(super) fn sort_button(view: View, by: SortBy) -> Gd<Button> {
    let mut b = button(by.name());
    speech::name(&mut b, &format!("Sort: {}", by.name()));
    let on = view.sort == by;
    theme::set_tab(&mut b, on);
    b.add_theme_font_size_override("font_size", theme::FONT_SMALL);
    b.set_h_size_flags(SizeFlags::EXPAND_FILL);
    if on {
        if let Some(a) = theme::arrow(!view.back) {
            b.set_button_icon(&a);
            b.set_icon_alignment(godot::global::HorizontalAlignment::RIGHT);
        }
        speech::value(&mut b, by.says(view.back));
    }
    b
}

/// The button of the filter.
pub(super) fn show_button(view: View, shown: usize, all: usize) -> Gd<Button> {
    let mut b = button(&format!("Show: {}", view.show.name()));
    b.add_theme_font_size_override("font_size", theme::FONT_SMALL);
    b.set_h_size_flags(SizeFlags::EXPAND_FILL);
    // (Lit like the order that is on: the choice stays until the game is closed, and hides what was found since.)
    theme::set_tab(&mut b, view.show != Show::All);
    speech::value(&mut b, &format!("shows {shown} of {all}"));
    b
}

/// What the box says about these buttons (`None`: the filter's).
pub(super) fn list_button_help(view: View, by: Option<SortBy>) -> String {
    match by {
        None => format!(
            "Shows: {}. Each press is the next kind, with Ctrl or the ability modifier the one before.",
            view.show.name()
        ),
        Some(by) if by == view.sort => {
            let (now, then) = (by.says(view.back), by.says(!view.back));
            format!("In order: {now}. Press again for {then}.")
        }
        Some(by) => format!("Puts them in order: {}.", by.says(false)),
    }
}

/// "123 items", or how many of them the filter shows.
pub(super) fn items_shown(view: View, shown: usize, all: usize) -> String {
    let s = if all == 1 { "" } else { "s" };
    if view.show == Show::All {
        format!("{all} item{s}")
    } else {
        format!("{shown} of {all} item{s}")
    }
}

fn slot_button(item: Option<&Item>, empty: &str) -> Gd<Button> {
    let mut b = Button::new_alloc();
    crate::nodes::ui::add_sounds(&b);
    b.set_theme_type_variation("SlotButton");
    b.set_custom_minimum_size(Vector2::new(SLOT_SIZE, SLOT_SIZE));
    b.set_clip_text(true);
    let sb = theme::slot_style(item.map(|i| i.rarity));
    b.add_theme_stylebox_override("normal", &sb);
    match item {
        Some(it) => {
            if let Some(icon) = theme::item_icon(it.def) {
                b.set_button_icon(&icon);
                b.set_icon_alignment(godot::global::HorizontalAlignment::CENTER);
            } else {
                b.set_text(it.short_tag());
            }
            b.add_theme_color_override("font_color", theme::rarity_color(it.rarity));
            if it.count > 1 {
                // Bottom right, as on the quick bar.
                let text = it.count.to_string();
                let mut n = crate::nodes::hud::outlined(&text, theme::text());
                let w = theme::text_width(&n, &text);
                n.set_position(Vector2::new(SLOT_SIZE - 1.0 - w, SLOT_SIZE - 12.0));
                b.add_child(&n);
            }
        }
        None => {
            // Empty equipment slots show the slot's silhouette (the three-letter tags were
            // cut off in the 24 px slot).
            let art = match empty {
                "WPN" => Some("weapon"),
                "HAT" => Some("headgear"),
                "TOP" => Some("top"),
                "LEG" => Some("bottom"),
                "CPE" => Some("cape"),
                "TRK" => Some("accessory"),
                _ => None,
            }
            .and_then(|k| theme::texture(&format!("res://assets/ui/slot_placeholder_{k}.png")));
            match art {
                Some(t) => {
                    b.set_button_icon(&t);
                    b.set_icon_alignment(godot::global::HorizontalAlignment::CENTER);
                    b.add_theme_color_override("icon_normal_color", theme::FADED);
                }
                None => {
                    b.set_text(empty);
                    b.add_theme_color_override("font_color", theme::dim());
                }
            }
        }
    }
    b
}

fn preview(c: &Character, size: Vector2, scale: f32) -> Gd<Control> {
    let mut holder = Control::new_alloc();
    holder.set_custom_minimum_size(size);
    let mut rig = AppearanceRig::new_alloc();
    rig.set_position(Vector2::new(size.x / 2.0, size.y - 4.0));
    rig.set_scale(Vector2::new(scale, scale));
    rig.bind_mut().set_appearance(&c.effective_appearance());
    holder.add_child(&rig);
    holder
}

fn write_lines(rt: &mut Gd<RichTextLabel>, lines: &[(String, Color)]) {
    rt.clear();
    // One paragraph per line: an embedded '\n' inside add_text was measured as one line,
    // so the second line was clipped ("Back: Esc / (B)" under "Select an item").
    let mut first = true;
    for (text, col) in lines {
        for part in text.split('\n') {
            if !first {
                rt.newline();
            }
            first = false;
            rt.push_color(*col);
            rt.add_text(part);
            rt.pop();
        }
    }
}

impl Game {
    // -- open / close / hotkeys -----------------------------------------------------------------

    pub(super) fn menu_is_open(&self) -> bool {
        self.rpg.menu.is_some()
            || self.station_is_open()
            || self.pause_is_open()
            || self.dressing_is_open()
    }

    /// Solo play pauses the simulation while a menu or photo mode is open; co-op never does.
    pub(super) fn sim_paused(&self) -> bool {
        self.dev_paused()
            || (self.menu_is_open() || self.photo_is_open())
                && self.session.as_ref().is_some_and(|s| s.net.is_none())
    }

    pub(super) fn open_menu(&mut self, tab: Tab) {
        let Some(s) = &mut self.session else {
            return;
        };
        if s.duel_forbids("No rummaging") {
            return;
        }
        self.close_menu();
        let focus = self.tab_focus(tab);
        self.rpg.menu = Some(Menu {
            root: Control::new_alloc(),
            tab,
            sel: None,
            confirm_destroy: false,
            focus,
            widgets: HashMap::new(),
            details: None,
            message: String::new(),
            kit_slot: 0,
            skill_open: None,
            confirm_respec: false,
            comp: Default::default(),
            long: None,
            listed: Vec::new(),
            at: 0,
            had: false,
            scrolled: 0,
        });
        let view = crate::nodes::prefs::get().lists.bag;
        let bag = &self.character.bag;
        if let Some(why) = view
            .hides(bag.view(view).len(), bag.used())
            .filter(|_| tab == Tab::Inventory)
        {
            self.menu_message(why);
        }
        self.menu_rebuild();
        self.quest_menu_event(tab);
        crate::nodes::audio::play(crate::logic::audio::ev::INVENTORY_OPEN);
        godot_print!("[ui] menu opened: {}", tab.title());
    }

    pub(super) fn close_menu(&mut self) {
        if let Some(mut m) = self.rpg.menu.take() {
            m.root.queue_free();
            crate::nodes::audio::play(crate::logic::audio::ev::INVENTORY_CLOSE);
            godot_print!("[ui] menu closed");
        }
        self.close_station();
    }

    /// Menu hotkeys, run every physics frame before the session tick (also while paused).
    pub(super) fn menu_hotkeys(&mut self) {
        // A screen that closed on this frame's key already used it (the dressing room's Esc
        // used to open the pause menu too).
        if self.keys_used_frame == godot::classes::Engine::singleton().get_physics_frames() {
            return;
        }
        if let Some(tab) = self.session.as_mut().and_then(|s| s.quests.open_tab.take()) {
            self.open_menu(tab);
            return;
        }
        // Quest tests peek at menus (the solo simulation is paused meanwhile).
        if self.quest_test_menu_frame() {
            return;
        }
        if self.session.is_none() || self.opts.bot {
            return;
        }
        self.story_menu_tick();
        if self.photo_key() {
            return;
        }
        // The dressing room handles its own keys (`game/dressing.rs`).
        if self.dressing_is_open() {
            return;
        }
        if self.pause_hotkeys() {
            return;
        }
        // Chat line / emote wheel / inspect panel handle their own keys.
        if self
            .session
            .as_ref()
            .is_some_and(|s| s.social.blocks_hotkeys())
        {
            return;
        }
        // The dialogue box handles its own keys.
        if self
            .session
            .as_ref()
            .is_some_and(|s| s.quests.dialogue_open())
        {
            return;
        }
        // So do the co-op windows (Party, trade, ping wheel, an event's results): their Esc
        // must not also open the pause menu.
        if self
            .session
            .as_ref()
            .is_some_and(|s| s.coop.captures_input() || s.coop.wev.results_open())
        {
            return;
        }
        // And lodging windows / edit mode (Esc leaves them, not into the pause menu).
        if self
            .session
            .as_ref()
            .is_some_and(|s| s.lodging.captures_input())
        {
            return;
        }
        // The world map / shrine menu / sign handle their own keys.
        if self.session.as_ref().is_some_and(|s| s.zone.overlay_open()) {
            return;
        }
        if self.station_hotkeys() {
            return;
        }
        let i = Input::singleton();
        // A name being typed keeps its keys; Esc / B only drops it.
        if self.comp_renaming() {
            if i.is_action_just_pressed("ui_cancel") {
                self.act_comp_name(false);
            }
            return;
        }
        if let Some(m) = &self.rpg.menu {
            if i.is_action_just_pressed("ui_cancel") || i.is_action_just_pressed("menu") {
                if m.sel.is_some() {
                    self.menu_cancel_selection();
                } else if m.tab == Tab::Skills && m.skill_open.is_some() {
                    // Back from a tree to the skill list.
                    self.act_close_tree();
                } else {
                    self.close_menu();
                }
            } else if i.is_action_just_pressed("inventory") {
                self.close_menu();
            } else if i.is_action_just_pressed("ui_tab_prev")
                || i.is_action_just_pressed("ui_tab_next")
            {
                // Shoulder buttons / Page Up-Down cycle the tabs.
                let step = if i.is_action_just_pressed("ui_tab_next") {
                    1
                } else {
                    Tab::ALL.len() - 1
                };
                let at = Tab::ALL.iter().position(|t| *t == m.tab).unwrap_or(0);
                let tab = Tab::ALL[(at + step) % Tab::ALL.len()];
                crate::nodes::audio::play(crate::logic::audio::ev::UI_MOVE);
                self.menu_set_tab(tab);
            } else {
                self.menu_long_tick();
            }
        } else if hands::just_pressed("inventory") {
            self.open_menu(Tab::Inventory);
        } else if hands::just_pressed("menu") {
            self.open_pause();
        }
    }

    fn menu_cancel_selection(&mut self) {
        crate::nodes::audio::play(crate::logic::audio::ev::UI_CANCEL);
        if let Some(m) = &mut self.rpg.menu {
            m.focus = match m.sel.take() {
                Some(Sel::Bag(i)) => Focus::Bag(i),
                Some(Sel::Equip(s)) => Focus::Equip(s),
                None => m.focus,
            };
            m.confirm_destroy = false;
        }
        self.menu_rebuild();
    }

    pub(super) fn menu_message(&mut self, msg: impl Into<String>) {
        let msg = msg.into();
        godot_print!("[ui] {msg}");
        if let Some(m) = &mut self.rpg.menu {
            m.message = msg;
        }
    }

    /// Saves, pushes the new stats/look to the avatar (and other players), rebuilds the menu.
    pub(super) fn after_change(&mut self) {
        // Any finished action closes the action list.
        if let Some(m) = &mut self.rpg.menu {
            if let Some(sel) = m.sel.take()
                && matches!(m.focus, Focus::Action(_))
            {
                m.focus = match sel {
                    Sel::Bag(i) => Focus::Bag(i),
                    Sel::Equip(s) => Focus::Equip(s),
                };
            }
            m.confirm_destroy = false;
        }
        self.save_character_soon();
        if let Some(mut s) = self.session.take() {
            self.apply_character(&mut s);
            self.session = Some(s);
        }
        if self.rpg.menu.is_some() {
            self.menu_rebuild();
        }
    }

    // -- actions (also used by the self-test) ---------------------------------------------------

    /// UI tour: focuses a part of the open tab and shows its details.
    pub(super) fn menu_focus(&mut self, f: Focus) {
        if let Some(m) = &mut self.rpg.menu {
            m.focus = f;
        }
        self.menu_rebuild();
    }

    /// Where the focus goes on opening `tab`: the tab, or the first skill with a point to spend.
    fn tab_focus(&self, tab: Tab) -> Focus {
        let open = self.rpg.menu.as_ref().and_then(|m| m.skill_open);
        match self.character.skills.first_to_spend() {
            Some(i) if tab == Tab::Skills && open.is_none() => Focus::Skill(i),
            _ => Focus::Tab(tab),
        }
    }

    pub(super) fn menu_set_tab(&mut self, tab: Tab) {
        if self.rpg.menu.as_ref().is_some_and(|m| m.tab != tab) {
            crate::nodes::audio::play(crate::logic::audio::ev::UI_TAB);
        }
        let focus = self.tab_focus(tab);
        if let Some(m) = &mut self.rpg.menu {
            m.tab = tab;
            m.sel = None;
            m.confirm_destroy = false;
            m.focus = focus;
            m.comp = Default::default();
            m.scrolled = 0;
            m.long = None;
        }
        self.menu_rebuild();
        self.quest_menu_event(tab);
    }

    /// Opening a tab counts for the tutorial ("open your Skills").
    fn quest_menu_event(&mut self, tab: Tab) {
        use crate::logic::quests::QuestEvent;
        use crate::logic::quests::data::Action;
        let a = match tab {
            Tab::Skills => Action::SkillsMenu,
            Tab::Abilities => Action::KitMenu,
            Tab::Quests => Action::QuestLog,
            _ => return,
        };
        self.quest_event_now(QuestEvent::Action(a));
    }

    pub(super) fn menu_select(&mut self, sel: Sel) {
        let has = match sel {
            Sel::Bag(i) => self.character.bag.get(i).is_some(),
            Sel::Equip(s) => self.character.equipment.contains_key(&s),
        };
        if !has {
            return;
        }
        // (Never on Destroy: the press that chose the thing is easily one too many.)
        let first = self.actions_for(sel);
        let first = (first.iter().position(|a| *a != Action::Destroy)).unwrap_or(0);
        if let Some(m) = &mut self.rpg.menu {
            m.sel = Some(sel);
            m.confirm_destroy = false;
            m.focus = Focus::Action(first);
        }
        self.menu_rebuild();
    }

    fn actions_for(&self, sel: Sel) -> Vec<Action> {
        match sel {
            Sel::Equip(_) => vec![Action::Unequip, Action::Cancel],
            Sel::Bag(i) => bag_actions(self.character.bag.get(i).and_then(Item::def)),
        }
    }

    fn menu_action(&mut self, action: Action) {
        let Some(sel) = self.rpg.menu.as_ref().and_then(|m| m.sel) else {
            return;
        };
        let back = match sel {
            Sel::Bag(i) => Focus::Bag(i),
            Sel::Equip(s) => Focus::Equip(s),
        };
        match (action, sel) {
            (Action::Equip, Sel::Bag(i)) => {
                self.act_equip(i);
            }
            (Action::Use, Sel::Bag(i)) => {
                self.act_use(i);
            }
            (Action::Destroy, Sel::Bag(i)) => {
                let confirmed = self.rpg.menu.as_ref().is_some_and(|m| m.confirm_destroy);
                if !confirmed {
                    let n = self.actions_for(sel).len().saturating_sub(2);
                    if let Some(m) = &mut self.rpg.menu {
                        m.confirm_destroy = true;
                        m.focus = Focus::Action(n);
                    }
                    self.menu_rebuild();
                    return;
                }
                self.act_destroy(i);
            }
            (Action::Unequip, Sel::Equip(s)) => {
                self.act_unequip(s);
            }
            _ => {}
        }
        if let Some(m) = &mut self.rpg.menu {
            m.sel = None;
            m.confirm_destroy = false;
            m.focus = back;
        }
        self.menu_rebuild();
    }

    pub(super) fn act_equip(&mut self, i: usize) -> bool {
        // Relics go to the relic slots (Abilities tab).
        if matches!(
            self.character
                .bag
                .get(i)
                .and_then(Item::def)
                .map(|d| d.kind),
            Some(ItemKind::Relic(_))
        ) {
            return self.kit_menu_wear(i);
        }
        match self.character.equip(i) {
            Ok(slot) => {
                crate::nodes::audio::play(crate::logic::audio::ev::EQUIP);
                let name = self
                    .character
                    .equipment
                    .get(&slot)
                    .map(Item::display_name)
                    .unwrap_or_default();
                self.menu_message(match self.character.covered(slot) {
                    Some(why) => format!("Equipped {name}. {why}"),
                    None => format!("Equipped {name}"),
                });
                self.after_change();
                true
            }
            Err(e) => {
                self.menu_message(format!("Can't equip: {e}"));
                false
            }
        }
    }

    pub(super) fn act_unequip(&mut self, slot: EquipSlot) -> bool {
        match self.character.unequip(slot) {
            Ok(()) => {
                self.menu_message(format!("Unequipped {}", equip_slot_name(slot)));
                self.after_change();
                true
            }
            Err(e) => {
                self.menu_message(format!("Can't unequip: {e}"));
                false
            }
        }
    }

    pub(super) fn act_use(&mut self, i: usize) -> bool {
        if let Some(msg) = self.charts_use_item(i) {
            self.menu_message(msg);
            self.after_change();
            return true;
        }
        // Lorestones and movement unlocks teach something (no potion cooldown).
        if let Some(msg) = self.kit_use_item(i) {
            self.menu_message(msg);
            self.after_change();
            return true;
        }
        let Some(mut s) = self.session.take() else {
            return false;
        };
        let ok = self.use_bag_item(&mut s, i);
        self.session = Some(s);
        self.menu_message(if ok { "Used it" } else { "Can't use that now" });
        self.after_change();
        ok
    }

    pub(super) fn act_destroy(&mut self, i: usize) -> bool {
        let Some(item) = self.character.bag.take(i) else {
            return false;
        };
        self.menu_message(format!("Destroyed {}", item.label()));
        self.after_change();
        true
    }

    /// The bag's button for the order `by`: merges stacks, too.
    pub(super) fn act_sort(&mut self, by: SortBy) {
        let mut view = crate::nodes::prefs::get().lists.bag;
        view.press(by);
        self.bag_sort(view);
    }

    pub(super) fn bag_sort(&mut self, view: View) {
        crate::nodes::prefs::update(|s| s.lists.bag = view);
        self.character.bag.sort(view);
        self.menu_message(format!("Bag: {}", view.sort.says(view.back)));
        if let Some(m) = &mut self.rpg.menu {
            m.focus = Focus::SortBy(view.sort);
            m.scrolled = 0;
            m.long = None;
        }
        speech::rebuilt();
        self.after_change();
    }

    /// UI tour: the bag's page with this choice (not saved), newest first turned round.
    pub(super) fn menu_tour_lists(&mut self, show: Show) {
        crate::nodes::prefs::update_unsaved(|s| {
            s.lists.bag = View {
                sort: SortBy::Newest,
                back: true,
                show,
            };
        });
    }

    /// The bag's filter: the next kind.
    fn act_show(&mut self) {
        let back = long_list::backwards();
        crate::nodes::prefs::update(|s| s.lists.bag.show = s.lists.bag.show.next(back));
        crate::nodes::audio::play(crate::logic::audio::ev::UI_MOVE);
        if let Some(m) = &mut self.rpg.menu {
            m.focus = Focus::Show;
            m.sel = None;
            m.scrolled = 0;
            m.long = None;
        }
        speech::rebuilt();
        self.menu_rebuild();
    }

    /// The long list of the open page: builds what has come into view, and steps by pages.
    fn menu_long_tick(&mut self) {
        let Some(mut m) = self.rpg.menu.take() else {
            return;
        };
        let mut to = None;
        if let Some((mut l, what)) = m.long.take() {
            let slot = match m.focus {
                Focus::Bag(i) if what == Long::Bag => Some(i),
                Focus::KitBag(i) if what == Long::Relics => Some(i),
                _ => None,
            };
            let at = slot.and_then(|i| m.listed.iter().position(|x| *x == i));
            let n = what.columns();
            // (Under the mouse a slot is in `focus` without having the keyboard's.)
            let keys = m.widgets.get(&m.focus).is_some_and(|w| w.has_focus());
            if let (Some(at), Some(jump)) =
                (at.filter(|_| keys && m.sel.is_none()), Jump::pressed())
            {
                let row = jump.from(at / n, m.listed.len().div_ceil(n), l.page());
                to = Some((row * n + at % n).min(m.listed.len() - 1));
                l.show(row);
            }
            let widgets = std::cell::RefCell::new(std::mem::take(&mut m.widgets));
            let mut lost = None;
            l.turn(
                |r| self.long_row(what, &m.listed, r, &mut widgets.borrow_mut()),
                |r| {
                    for (c, i) in m.listed.iter().skip(r * n).take(n).enumerate() {
                        if let Some(w) = widgets.borrow_mut().remove(&what.focus(*i))
                            && w.has_focus()
                        {
                            lost = Some(r * n + c);
                        }
                    }
                },
            );
            m.widgets = widgets.into_inner();
            // The wheel has left the slot in focus behind: the nearest in view has it now.
            if let Some(at) = lost.filter(|_| to.is_none()) {
                to = Some((l.nearest(at / n) * n + at % n).min(m.listed.len() - 1));
            }
            if let Some(i) = to.and_then(|p| m.listed.get(p)) {
                m.focus = what.focus(*i);
                if let Some(w) = m.widgets.get_mut(&m.focus) {
                    w.call_deferred("grab_focus", &[]);
                }
            }
            m.long = Some((l, what));
        }
        self.rpg.menu = Some(m);
    }

    /// Row `r` of a long list, with its buttons in `widgets`.
    fn long_row(
        &self,
        what: Long,
        listed: &[usize],
        r: usize,
        widgets: &mut HashMap<Focus, Gd<Control>>,
    ) -> Gd<Control> {
        if what == Long::Relics {
            let b = self.kit_relic_row(listed[r]);
            widgets.insert(Focus::KitBag(listed[r]), b.clone().upcast());
            return b.upcast();
        }
        let gd = self.to_gd();
        let mut row = hbox(2);
        for &i in listed.iter().skip(r * BAG_COLUMNS).take(BAG_COLUMNS) {
            let it = self.character.bag.get(i);
            let mut b = slot_button(it, "");
            let said = match it {
                Some(it) if it.count > 1 => format!("{} x{}", it.display_name(), it.count),
                Some(it) => it.display_name(),
                None => "Empty slot".to_owned(),
            };
            speech::name(&mut b, &said);
            b.signals()
                .pressed()
                .connect_other(&gd, move |g: &mut Self| g.menu_select(Sel::Bag(i)));
            self.connect_focus(&b, Focus::Bag(i));
            row.add_child(&b);
            widgets.insert(Focus::Bag(i), b.upcast());
        }
        row.upcast()
    }

    /// Puts the long list of the page into `list`; [`Self::menu_rebuild`] does the rest once it is in
    /// the tree.
    pub(super) fn long_start(
        &self,
        m: &mut Menu,
        what: Long,
        scroll: &Gd<godot::classes::ScrollContainer>,
        list: &Gd<VBoxContainer>,
    ) {
        let n = what.columns();
        let slot = match (m.focus, m.sel) {
            (_, Some(Sel::Bag(i))) | (Focus::Bag(i) | Focus::KitBag(i), _) => Some(i),
            _ => None,
        };
        let at = slot.and_then(|i| m.listed.iter().position(|x| *x == i));
        let mut widgets = std::mem::take(&mut m.widgets);
        let height = if what == Long::Bag { SLOT_SIZE } else { 20.0 };
        let l = LongList::new(
            scroll,
            list,
            m.listed.len().div_ceil(n),
            (height, 2.0),
            (at.map(|i| i / n), m.scrolled),
            |r| self.long_row(what, &m.listed, r, &mut widgets),
        );
        m.widgets = widgets;
        m.long = Some((l, what));
    }

    /// Cycles the active title through the account's unlocked titles (and none).
    pub(super) fn act_cycle_title(&mut self, delta: i32) {
        let mut opts: Vec<Option<String>> = vec![None];
        opts.extend(
            crate::logic::compendium::TITLES
                .iter()
                .filter(|(id, _)| self.account().titles.contains(*id))
                .map(|(id, _)| Some((*id).to_owned())),
        );
        let cur = opts
            .iter()
            .position(|o| *o == self.character.econ.title)
            .unwrap_or(0) as i32;
        let next = opts[(cur + delta).rem_euclid(opts.len() as i32) as usize].clone();
        self.character.econ.title = next;
        self.menu_message(format!(
            "Title: {}",
            self.character.title_text().unwrap_or("none")
        ));
        if let Some(m) = &mut self.rpg.menu {
            m.focus = Focus::Title(u8::from(delta > 0));
        }
        self.after_change();
    }

    /// Wardrobe: step the value of row `row` by `delta`.
    pub(super) fn act_cycle_look(&mut self, row: usize, delta: i32) {
        let c = &mut self.character;
        match LOOK_ROWS.get(row).copied().flatten() {
            None => {
                let n = SKIN_TONES.len() as i32;
                let i = SKIN_TONES
                    .iter()
                    .position(|t| *t == c.appearance.skin)
                    .map_or(0, |i| i as i32);
                c.appearance.skin = SKIN_TONES[(i + delta).rem_euclid(n) as usize];
            }
            Some(slot) if GEAR_LOOK_SLOTS.contains(&slot) => {
                let mut opts: Vec<Option<Look>> = vec![None, Some(Look::Hidden)];
                opts.extend(
                    c.look_options(slot, variant_count(slot))
                        .into_iter()
                        .map(|v| Some(Look::Part(v))),
                );
                let cur = c.look_on(slot);
                let i = opts.iter().position(|o| *o == cur).unwrap_or(0) as i32;
                let next = opts[(i + delta).rem_euclid(opts.len() as i32) as usize];
                c.set_look(slot, next);
            }
            Some(slot) => {
                let min = if slot.optional() { 0 } else { 1 };
                let max =
                    i32::from(variant_count(slot).max(crate::logic::items::part_variants(slot)));
                let cur = c.appearance.get(slot).map_or(0, |p| i32::from(p.id));
                let span = max - min + 1;
                let next = (cur - min + delta).rem_euclid(span) + min;
                let tint = c.tint(slot);
                c.appearance
                    .set(slot, (next > 0).then(|| PartRef::new(next as u16, tint)));
            }
        }
        if let Some(m) = &mut self.rpg.menu {
            m.focus = Focus::Look(row, if delta < 0 { 0 } else { 1 });
        }
        self.after_change();
    }

    pub(super) fn act_dye(&mut self, row: usize) {
        let Some(slot) = LOOK_ROWS.get(row).copied().flatten() else {
            return;
        };
        // Free dyes plus every dye this account has unlocked (shop, forge, milestones).
        let dyes = crate::logic::cosmetics::usable_dye_colours(&self.account().dyes);
        let cur = self.character.tint(slot);
        let i = dyes.iter().position(|d| *d == cur).map_or(0, |i| i + 1);
        self.character.set_tint(slot, dyes[i % dyes.len()]);
        if let Some(m) = &mut self.rpg.menu {
            m.focus = Focus::Look(row, 2);
        }
        self.after_change();
    }

    pub(super) fn menu_hover(&mut self, f: Focus) {
        let Some(m) = &mut self.rpg.menu else {
            return;
        };
        if m.sel.is_some() {
            return;
        }
        m.focus = f;
        if let Focus::Bag(i) | Focus::KitBag(i) = f {
            m.at = m.listed.iter().position(|x| *x == i).unwrap_or(m.at);
            m.had = self.character.bag.get(i).is_some();
        }
        let lines = self.details_lines(f);
        if let Some(rt) = self.rpg.menu.as_mut().and_then(|m| m.details.as_mut()) {
            write_lines(rt, &lines);
        }
    }

    fn details_lines(&self, f: Focus) -> Vec<(String, Color)> {
        let c = &self.character;
        let item_lines = |item: &Item, cmp: Option<&Item>| -> Vec<(String, Color)> {
            tooltip_with(item, cmp, c.combat_level(), Some(&c.named_worn()))
                .into_iter()
                .map(|(t, tone)| (t, theme::tone_color(tone)))
                .collect()
        };
        match f {
            // Same lines as the stations: stats, the difference to what is worn, and (once
            // discovered) where it comes from.
            Focus::Bag(i) => match c.bag.get(i) {
                Some(it) => self.item_lines(it),
                None => vec![("Empty slot".to_owned(), theme::dim())],
            },
            Focus::Equip(s) => match c.equipment.get(&s) {
                Some(it) => item_lines(it, None),
                None => vec![(
                    format!("{}: nothing equipped", equip_slot_name(s)),
                    theme::dim(),
                )],
            },
            Focus::Show | Focus::SortBy(_) => {
                let by = match f {
                    Focus::SortBy(by) => Some(by),
                    _ => None,
                };
                let view = crate::nodes::prefs::get().lists.bag;
                vec![(list_button_help(view, by), theme::dim())]
            }
            Focus::KitSlot(_) | Focus::KitLearned(_) | Focus::KitWorn(_) | Focus::KitBag(_) => {
                self.kit_details(f)
            }
            Focus::Skill(_) | Focus::Node(_) | Focus::SkillButton(_) => self.skills_details(f),
            Focus::Quest(k) => self.quest_details(k),
            Focus::Tab(Tab::Quests) => self.quest_details(0),
            _ => {
                let tab = match f {
                    Focus::Tab(t) => Some(t),
                    _ => self.rpg.menu.as_ref().map(|m| m.tab),
                };
                let text = match tab {
                    Some(Tab::Skills) => {
                        "Every skill has its own points and tree: a level in it gives a point for it."
                    }
                    Some(Tab::Abilities) => {
                        "Pick a slot of the bar, then a learned ability to put on it."
                    }
                    _ => "Point at an item for its stats and how it compares to what you wear.",
                };
                vec![(text.to_owned(), theme::dim())]
            }
        }
    }

    // -- building -------------------------------------------------------------------------------

    pub(super) fn menu_rebuild(&mut self) {
        let Some(mut m) = self.rpg.menu.take() else {
            return;
        };
        if let Some((l, _)) = m.long.take() {
            m.scrolled = l.scrolled();
        }
        m.root.queue_free();
        m.widgets.clear();
        m.details = None;
        let gd = self.to_gd();

        let mut root = Control::new_alloc();
        root.set_name("CharacterMenu");
        root.set_anchors_preset(LayoutPreset::FULL_RECT);
        theme::apply(&mut root);
        let mut dim = ColorRect::new_alloc();
        dim.set_color(theme::alpha(theme::COL_SHADE, 0.45));
        dim.set_anchors_preset(LayoutPreset::FULL_RECT);
        root.add_child(&dim);

        let mut panel = PanelContainer::new_alloc();
        panel.set_position(Vector2::new(16.0, 14.0));
        panel.set_size(Vector2::new(608.0, 332.0));
        panel.set_custom_minimum_size(Vector2::new(608.0, 332.0));
        let mut col = vbox(4);

        // Header: name + tabs + resume/quit.
        let mut header = hbox(3);
        let c = &self.character;
        header.add_child(&label(
            &format!("{}  Combat {}", c.name, c.combat_level()),
            "HeaderLabel",
        ));
        header.add_child(&spacer());
        for tab in Tab::ALL {
            let mut b = button(tab.title());
            theme::set_tab(&mut b, tab == m.tab);
            // Seven tabs + the header buttons: a size smaller so the row fits the panel.
            b.add_theme_font_size_override("font_size", theme::FONT_SMALL);
            b.signals()
                .pressed()
                .connect_other(&gd, move |g: &mut Self| g.menu_set_tab(tab));
            header.add_child(&b);
            m.widgets.insert(Focus::Tab(tab), b.upcast());
        }
        header.add_child(&spacer());
        let paused = self.session.as_ref().is_some_and(|s| s.net.is_none());
        let resume = button(if paused { "Resume" } else { "Close" });
        resume
            .signals()
            .pressed()
            .connect_other(&gd, |g: &mut Self| g.close_menu());
        header.add_child(&resume);
        m.widgets.insert(Focus::Resume, resume.upcast());
        // (Quit to title lives in the pause menu; the Compendium moved to the footer: the tab
        // row had nine buttons and touched the panel edge.)
        col.add_child(&header);

        let mut body = hbox(6);
        body.set_v_size_flags(SizeFlags::EXPAND_FILL);
        match m.tab {
            Tab::Inventory => self.build_inventory(&mut m, &mut body),
            Tab::Character => self.build_sheet(&mut m, &mut body),
            Tab::Skills => self.build_skills_tab(&mut m, &mut body),
            Tab::Abilities => self.build_kit_tab(&mut m, &mut body),
            Tab::Wardrobe => self.build_wardrobe(&mut m, &mut body),
            Tab::Quests => self.build_quest_tab(&mut m, &mut body),
            Tab::Companions => self.build_companions_tab(&mut m, &mut body),
        }
        col.add_child(&body);

        let keys = if m.comp.renaming() {
            super::companions_tab::name_hint()
        } else {
            crate::nodes::prefs::menu_hint(true)
        };
        let hint = if paused {
            format!("Game paused.  {keys}")
        } else {
            format!("Co-op: the world keeps running!  {keys}")
        };
        let msg = if m.message.is_empty() {
            hint.to_owned()
        } else {
            format!("{}   |   {hint}", m.message)
        };
        let mut footer = hbox(4);
        let mut note = label(&msg, "DimLabel");
        note.set_h_size_flags(SizeFlags::EXPAND_FILL);
        note.set_autowrap_mode(godot::classes::text_server::AutowrapMode::WORD_SMART);
        footer.add_child(&note);
        // (Nobody misses a page they have never heard of.)
        if self.charts_has_page() {
            let mut charts = button("Charts");
            charts.add_theme_font_size_override("font_size", theme::FONT_SMALL);
            charts
                .signals()
                .pressed()
                .connect_other(&gd, |g: &mut Self| {
                    g.open_station_here(super::station::Screen::Charts);
                });
            footer.add_child(&charts);
            m.widgets.insert(Focus::Charts, charts.upcast());
        }
        let mut deeds = button("Deeds");
        deeds.add_theme_font_size_override("font_size", theme::FONT_SMALL);
        deeds
            .signals()
            .pressed()
            .connect_other(&gd, |g: &mut Self| {
                g.open_station_here(super::station::Screen::Deeds);
            });
        footer.add_child(&deeds);
        m.widgets.insert(Focus::Deeds, deeds.upcast());
        let mut goals = button("Challenges");
        goals.add_theme_font_size_override("font_size", theme::FONT_SMALL);
        goals
            .signals()
            .pressed()
            .connect_other(&gd, |g: &mut Self| {
                g.open_station_here(super::station::Screen::Challenges);
            });
        footer.add_child(&goals);
        m.widgets.insert(Focus::Challenges, goals.upcast());
        let mut book = button("Compendium");
        book.add_theme_font_size_override("font_size", theme::FONT_SMALL);
        book.signals().pressed().connect_other(&gd, |g: &mut Self| {
            g.open_station_here(super::station::Screen::Compendium);
        });
        footer.add_child(&book);
        m.widgets.insert(Focus::Collection, book.upcast());
        col.add_child(&footer);

        panel.add_child(&col);
        root.add_child(&panel);
        if let Some(layer) = &mut self.ui_layer {
            layer.add_child(&root);
        }
        m.root = root;
        let mut keys = String::new();
        if let Some((l, _)) = &mut m.long {
            l.placed(m.scrolled);
            if l.scrolls() {
                keys = crate::nodes::prefs::page_hint();
            }
        }
        if !keys.is_empty() {
            note.set_text(&format!("{msg}{keys}"));
        }

        // Restore focus (deferred, see module docs) and fill the details box.
        let target = if m.widgets.contains_key(&m.focus) {
            m.focus
        } else {
            Focus::Tab(m.tab)
        };
        m.focus = target;
        if let Some(w) = m.widgets.get_mut(&target) {
            // (A text field also starts taking text.)
            let how = if target == Focus::CompEdit(0) {
                "edit"
            } else {
                "grab_focus"
            };
            w.call_deferred(how, &[]);
        }
        if m.tab == Tab::Companions {
            Self::comp_link(&mut m);
        }
        let sel_focus = m.sel.map(|s| match s {
            Sel::Bag(i) => Focus::Bag(i),
            Sel::Equip(e) => Focus::Equip(e),
        });
        let lines = self.details_lines(sel_focus.unwrap_or(target));
        if let Some(rt) = &mut m.details {
            write_lines(rt, &lines);
        }
        self.rpg.menu = Some(m);
    }

    pub(super) fn connect_focus_pub(&self, b: &Gd<Button>, f: Focus) {
        self.connect_focus(b, f);
    }

    fn connect_focus(&self, b: &Gd<Button>, f: Focus) {
        let gd = self.to_gd();
        b.signals()
            .focus_entered()
            .connect_other(&gd, move |g: &mut Self| g.menu_hover(f));
        b.signals()
            .mouse_entered()
            .connect_other(&gd, move |g: &mut Self| g.menu_hover(f));
    }

    fn build_inventory(&self, m: &mut Menu, body: &mut Gd<HBoxContainer>) {
        let gd = self.to_gd();
        let c = &self.character;

        // Equipment paper-doll.
        let mut eq = vbox(3);
        eq.set_custom_minimum_size(Vector2::new(116.0, 0.0));
        eq.add_child(&label("Equipped", "HeaderLabel"));
        eq.add_child(&preview(c, Vector2::new(116.0, 92.0), 1.6));
        let mut grid = GridContainer::new_alloc();
        grid.set_columns(3);
        grid.add_theme_constant_override("h_separation", 4);
        grid.add_theme_constant_override("v_separation", 4);
        for slot in EquipSlot::ALL {
            let mut cell = vbox(0);
            let mut b = slot_button(c.equipment.get(&slot), equip_slot_tag(slot));
            let worn = c.equipment.get(&slot).map(Item::display_name);
            let worn = worn.unwrap_or_else(|| "empty".to_owned());
            speech::name(&mut b, &format!("{}: {worn}", equip_slot_name(slot)));
            b.signals()
                .pressed()
                .connect_other(&gd, move |g: &mut Self| g.menu_select(Sel::Equip(slot)));
            self.connect_focus(&b, Focus::Equip(slot));
            cell.add_child(&b);
            let mut l = label(equip_slot_name(slot), "DimLabel");
            l.set_horizontal_alignment(godot::global::HorizontalAlignment::CENTER);
            cell.add_child(&l);
            grid.add_child(&cell);
            m.widgets.insert(Focus::Equip(slot), b.upcast());
        }
        let mut center = godot::classes::CenterContainer::new_alloc();
        center.add_child(&grid);
        eq.add_child(&center);
        body.add_child(&eq);

        // Bag.
        let view = crate::nodes::prefs::get().lists.bag;
        m.listed = c.bag.view(view);
        let (shown, all) = (m.listed.len(), c.bag.used());
        // What was in focus went (dropped, sold): what is in its place now.
        if let Focus::Bag(i) = m.focus
            && m.had
            && c.bag.get(i).is_none()
        {
            m.at = m.at.min(shown.saturating_sub(1));
            m.focus = m.listed.get(m.at).map_or(Focus::Show, |i| Focus::Bag(*i));
        }
        if view.show == Show::All {
            m.listed
                .extend((0..c.bag.len()).filter(|i| c.bag.get(*i).is_none()));
        }
        let mut bag = vbox(3);
        let mut row = hbox(6);
        row.add_child(&label(
            &format!("Bag  {}", items_shown(view, shown, all)),
            "HeaderLabel",
        ));
        row.add_child(&spacer());
        let mut coins = label(&crate::logic::econ::coins(c.coins), "");
        coins.add_theme_color_override("font_color", theme::COL_COIN);
        row.add_child(&coins);
        bag.add_child(&row);
        let show = show_button(view, shown, all);
        show.signals()
            .pressed()
            .connect_other(&gd, |g: &mut Self| g.act_show());
        self.connect_focus(&show, Focus::Show);
        bag.add_child(&show);
        m.widgets.insert(Focus::Show, show.upcast());
        let mut orders = GridContainer::new_alloc();
        orders.set_columns(3);
        orders.add_theme_constant_override("h_separation", 2);
        orders.add_theme_constant_override("v_separation", 2);
        for by in SortBy::ALL {
            let b = sort_button(view, by);
            b.signals()
                .pressed()
                .connect_other(&gd, move |g: &mut Self| g.act_sort(by));
            self.connect_focus(&b, Focus::SortBy(by));
            orders.add_child(&b);
            m.widgets.insert(Focus::SortBy(by), b.upcast());
        }
        bag.add_child(&orders);
        let mut list = vbox(2);
        list.set_h_size_flags(SizeFlags::EXPAND_FILL);
        let width = BAG_COLUMNS as f32 * (SLOT_SIZE + 2.0) + 10.0;
        let scroll = long_list::scroller(width, &list);
        if m.listed.is_empty() {
            list.add_child(&label("Nothing of this kind.", "DimLabel"));
        }
        self.long_start(m, Long::Bag, &scroll, &list);
        bag.add_child(&scroll);
        body.add_child(&bag);

        // Details + actions.
        let mut side = PanelContainer::new_alloc();
        side.set_theme_type_variation("InsetPanel");
        side.set_h_size_flags(SizeFlags::EXPAND_FILL);
        let mut dcol = vbox(4);
        let rt = theme::details_text(170.0, 1);
        dcol.add_child(&rt);
        if let Some(sel) = m.sel {
            let mut actions = vbox(2);
            for (n, a) in self.actions_for(sel).into_iter().enumerate() {
                let mut b = button(a.label(m.confirm_destroy && a == Action::Destroy));
                if a == Action::Destroy && m.confirm_destroy {
                    b.add_theme_color_override("font_color", theme::bad());
                }
                b.signals()
                    .pressed()
                    .connect_other(&gd, move |g: &mut Self| {
                        if a == Action::Cancel {
                            g.menu_cancel_selection();
                        } else {
                            g.menu_action(a);
                        }
                    });
                actions.add_child(&b);
                m.widgets.insert(Focus::Action(n), b.upcast());
            }
            dcol.add_child(&actions);
        }
        side.add_child(&dcol);
        body.add_child(&side);
        m.details = Some(rt);
    }

    fn build_sheet(&self, m: &mut Menu, body: &mut Gd<HBoxContainer>) {
        let gd = self.to_gd();
        let c = &self.character;

        let mut left = vbox(4);
        left.set_custom_minimum_size(Vector2::new(220.0, 0.0));
        // Skills summary (the full list and trees are on the Skills tab).
        self.build_sheet_skills(m, &mut left);
        left.add_child(&label(
            &format!(
                "{}   {} tonics",
                crate::logic::econ::coins(c.coins),
                c.healing_potions()
            ),
            "",
        ));
        left.add_child(&label("Death drops 10% of carried coins.", "DimLabel"));
        // Title (unlocked through compendium milestones).
        let mut trow = hbox(3);
        trow.add_child(&label("Title", ""));
        for (n, (text, delta)) in [("<", -1), (">", 1)].into_iter().enumerate() {
            let b = button(text);
            b.signals()
                .pressed()
                .connect_other(&gd, move |g: &mut Self| g.act_cycle_title(delta));
            trow.add_child(&b);
            m.widgets.insert(Focus::Title(n as u8), b.upcast());
        }
        let mut t = label(c.title_text().unwrap_or("(none)"), "");
        t.add_theme_color_override("font_color", theme::COL_ACCENT);
        trow.add_child(&t);
        left.add_child(&trow);
        body.add_child(&left);

        let st = c.stats();
        let p = c.combat();
        let weapon = c
            .equipment
            .get(&EquipSlot::Weapon)
            .and_then(Item::def)
            .and_then(|d| d.weapon_class())
            .map_or("Unarmed", |w| w.name());
        let mut mid = vbox(2);
        mid.set_custom_minimum_size(Vector2::new(200.0, 0.0));
        mid.add_child(&label("Stats", "HeaderLabel"));
        let lines = [
            format!("{}  {}", Stat::MaxHp.name(), p.max_hp),
            format!(
                "{}  {}  ({} per hit)",
                Stat::Attack.name(),
                p.attack,
                p.hit_damage(false)
            ),
            format!(
                "{}  {}  (takes {}% dmg)",
                Stat::Defence.name(),
                p.defence,
                p.damage_taken(100)
            ),
            format!("{}  {:+}%", Stat::MoveSpeed.name(), st.get(Stat::MoveSpeed)),
            format!("{}  {}%  (max {MAX_CRIT}%)", Stat::Crit.name(), p.crit_pct),
            format!("{}  {:.2}s", Stat::DashCooldown.name(), p.dash_cooldown),
        ];
        for l in lines {
            mid.add_child(&label(&l, ""));
        }
        mid.add_child(&label("Weapon", "HeaderLabel"));
        let w = &p.weapon;
        let ranged = c.wielded().and_then(|k| {
            Some((
                crate::logic::ranged_build::tuned(k, &c.bonuses())?,
                k.params(),
            ))
        });
        let numbers = match ranged {
            // Range in tiles; how many shots there are and how fast they come back.
            Some((d, plain)) => format!(
                "Damage {}%  Range {:.0}\nShots {}  Refill {:.2}s",
                w.damage_pct,
                d.range * w.reach / 16.0,
                w.combo,
                // (Faster hands refill as much faster as they shoot.)
                d.refill_secs * w.cooldown / plain.cooldown
            ),
            None if c.wielded().is_some_and(|k| k.is_magic()) => c
                .wielded()
                .and_then(|k| crate::logic::magic_build::sheet(k, &c.bonuses(), w))
                .unwrap_or_default(),
            None => format!(
                "Damage {}%  Reach {:.0}%\nSwing {:.2}s  Knockback {:.0}%",
                w.damage_pct,
                w.reach * 100.0,
                w.cooldown,
                w.knockback * 100.0
            ),
        };
        mid.add_child(&label(&format!("{weapon}\n{numbers}"), ""));
        body.add_child(&mid);
        body.add_child(&preview(c, Vector2::new(140.0, 200.0), 3.0));
    }

    fn build_wardrobe(&self, m: &mut Menu, body: &mut Gd<HBoxContainer>) {
        let gd = self.to_gd();
        let c = &self.character;
        body.add_child(&preview(c, Vector2::new(150.0, 240.0), 4.0));

        let mut rows = vbox(2);
        let open = button("Open the dressing room");
        open.signals()
            .pressed()
            .connect_other(&gd, |g: &mut Self| g.open_dressing(false));
        rows.add_child(&open);
        m.widgets.insert(Focus::Look(99, 0), open.upcast());
        rows.add_child(&label(
            "Wardrobe - looks never cost stats. Gear slots show any part you own.",
            "DimLabel",
        ));
        let shown = c.effective_appearance();
        for (n, row_slot) in LOOK_ROWS.into_iter().enumerate() {
            let mut row = hbox(3);
            let mut name = label(row_slot.map_or("Skin", slot_title), "");
            name.set_custom_minimum_size(Vector2::new(58.0, 0.0));
            row.add_child(&name);
            let prev = button("<");
            prev.signals()
                .pressed()
                .connect_other(&gd, move |g: &mut Self| g.act_cycle_look(n, -1));
            row.add_child(&prev);
            m.widgets.insert(Focus::Look(n, 0), prev.upcast());

            let value = match row_slot {
                None => {
                    let i = SKIN_TONES.iter().position(|t| *t == c.appearance.skin);
                    format!("Tone {}", i.map_or(0, |i| i + 1))
                }
                Some(slot) if GEAR_LOOK_SLOTS.contains(&slot) => {
                    let part = shown.get(slot).map(|p| p.id);
                    let what = part
                        .map(|v| {
                            item_for_look(slot, v).map_or_else(|| format!("#{v}"), str::to_owned)
                        })
                        .unwrap_or_else(|| "nothing".to_owned());
                    match c.look_on(slot) {
                        None => format!("Gear: {what}"),
                        Some(Look::Hidden) => "Hidden".to_owned(),
                        Some(Look::Part(_)) => format!("Style: {what}"),
                    }
                }
                Some(slot) => match c.appearance.get(slot) {
                    Some(p) => format!("Style {}", p.id),
                    None => "None".to_owned(),
                },
            };
            let mut v = label(&value, "");
            // (A clipped label measures one pixel row short: the glyph bottoms were cut.)
            v.set_custom_minimum_size(Vector2::new(150.0, 12.0));
            v.set_clip_text(true);
            v.set_vertical_alignment(godot::global::VerticalAlignment::CENTER);
            v.set_text_overrun_behavior(
                godot::classes::text_server::OverrunBehavior::TRIM_ELLIPSIS,
            );
            row.add_child(&v);
            let next = button(">");
            next.signals()
                .pressed()
                .connect_other(&gd, move |g: &mut Self| g.act_cycle_look(n, 1));
            row.add_child(&next);
            m.widgets.insert(Focus::Look(n, 1), next.upcast());
            if let Some(slot) = row_slot.filter(|s| !s.uses_skin_tone()) {
                let dye = button("Dye");
                dye.signals()
                    .pressed()
                    .connect_other(&gd, move |g: &mut Self| g.act_dye(n));
                row.add_child(&dye);
                let mut swatch = ColorRect::new_alloc();
                swatch.set_color(crate::nodes::color(c.tint(slot)));
                swatch.set_custom_minimum_size(Vector2::new(10.0, 10.0));
                swatch.set_v_size_flags(SizeFlags::SHRINK_CENTER);
                row.add_child(&swatch);
                m.widgets.insert(Focus::Look(n, 2), dye.upcast());
            }
            rows.add_child(&row);
        }
        body.add_child(&rows);
    }

    // -- character select -------------------------------------------------------------------------

    pub(super) fn show_profiles(&mut self) {
        let gd = self.to_gd();
        let (root, mut col) = crate::nodes::ui::centered_panel();
        col.add_child(&label("Characters", "TitleLabel"));
        let profiles = self
            .rpg
            .store
            .as_ref()
            .map(ProfileStore::list)
            .unwrap_or_default();
        let current = self.rpg.profile_id.clone();
        let mut first: Option<Gd<Button>> = None;
        for p in profiles {
            let mut row = hbox(4);
            let mark = if current.as_deref() == Some(p.id.as_str()) {
                "> "
            } else {
                "  "
            };
            let text = if p.newer {
                format!("{mark}{} (newer game version)", p.name)
            } else if p.broken {
                format!("{mark}{} (unreadable save)", p.name)
            } else {
                format!("{mark}{}  Combat {}", p.name, p.level)
            };
            let mut pick = button(&text);
            pick.set_custom_minimum_size(Vector2::new(180.0, 0.0));
            pick.set_disabled(p.broken);
            let id = p.id.clone();
            pick.signals()
                .pressed()
                .connect_other(&gd, move |g: &mut Self| {
                    g.select_profile(&id);
                    g.show_menu();
                });
            row.add_child(&pick);
            let confirming = self.rpg.pending_delete.as_deref() == Some(p.id.as_str());
            let mut del = button(if confirming {
                "Confirm delete"
            } else {
                "Delete"
            });
            if confirming {
                del.add_theme_color_override("font_color", theme::bad());
            }
            let id = p.id.clone();
            del.signals()
                .pressed()
                .connect_other(&gd, move |g: &mut Self| g.delete_profile_pressed(&id));
            row.add_child(&del);
            col.add_child(&row);
            if first.is_none() && !p.broken {
                first = Some(pick);
            }
        }
        let mut new_row = hbox(4);
        let name = crate::nodes::ui::line_edit("", "new character name");
        new_row.add_child(&name);
        let create = button("Create");
        create
            .signals()
            .pressed()
            .connect_other(&gd, |g: &mut Self| {
                let name = g
                    .rpg
                    .new_name
                    .as_ref()
                    .map(|e| e.get_text().to_string())
                    .unwrap_or_default();
                g.create_profile(&name);
                g.show_menu();
            });
        new_row.add_child(&create);
        col.add_child(&new_row);
        let back = button("Back");
        back.signals().pressed().connect_other(&gd, |g: &mut Self| {
            g.rpg.pending_delete = None;
            g.show_menu();
        });
        col.add_child(&back);
        col.add_child(&label(
            "Each character keeps its own level, gear, coins and look.",
            "DimLabel",
        ));
        self.set_ui(root);
        self.rpg.new_name = Some(name);
        let mut focus: Gd<Control> = first.map_or_else(|| create.upcast(), Gd::upcast);
        focus.call_deferred("grab_focus", &[]);
    }

    fn delete_profile_pressed(&mut self, id: &str) {
        if self.rpg.pending_delete.as_deref() == Some(id) {
            self.rpg.pending_delete = None;
            self.delete_profile(id);
        } else {
            self.rpg.pending_delete = Some(id.to_owned());
        }
        self.show_profiles();
    }
}

#[cfg(test)]
mod tests {
    use super::Tab;
    use crate::logic::hints::HINTS;

    /// "{inventory}, then Skills" and "Menu > Companions" in hints and quests name tabs there are.
    #[test]
    fn texts_name_menu_tabs_that_exist() {
        let titles = Tab::ALL.map(Tab::title);
        let quests = crate::logic::quests::quests();
        let objectives = quests
            .quests
            .values()
            .flat_map(|q| &q.steps)
            .flat_map(|s| &s.objectives)
            .map(|o| o.text.as_str());
        let mut seen = 0;
        for text in HINTS.iter().map(|h| h.text).chain(objectives) {
            for lead in ["{inventory}, then ", "Menu > "] {
                let Some((_, rest)) = text.split_once(lead) else {
                    continue;
                };
                let rest = rest.trim_start_matches("the ");
                let word: String = rest.chars().take_while(|c| c.is_alphabetic()).collect();
                assert!(titles.contains(&word.as_str()), "no tab '{word}': {text}");
                seen += 1;
            }
        }
        assert!(seen >= 3, "{seen}");
    }

    /// "Drop" did what "Destroy" does, without asking.
    #[test]
    fn only_destroy_gets_rid_of_a_thing_and_it_asks() {
        for d in crate::logic::items::ITEM_DB.iter() {
            let v = super::bag_actions(Some(d));
            let gone: Vec<_> = (v.iter().map(|a| a.label(false)))
                .filter(|l| !["Equip", "Use", "Cancel"].contains(l))
                .collect();
            assert_eq!(gone, ["Destroy"], "{}", d.name);
        }
        assert_ne!(
            super::Action::Destroy.label(true),
            super::Action::Destroy.label(false)
        );
    }
}
