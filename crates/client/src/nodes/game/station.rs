//! Hub station screens: the merchant (buy / sell / buy back / cosmetics), the forge (craft /
//! upgrade / reroll / salvage), the stash (deposit / withdraw), the bounty board and the
//! compendium. One list-and-details layout serves them all, styled by `theme.rs` and fully
//! keyboard/gamepad navigable (Godot focus + `ui_*` actions; Esc / B backs out).
//!
//! Like the character menu, a screen is rebuilt after every change and focus is restored to a
//! logical target, grabbed *deferred* (handlers need `&mut Game`, which is bound while building).
//! Rules live in `logic/{shop,crafting,account,bounties,compendium}.rs`; this file only lists,
//! describes and dispatches.

use std::collections::HashMap;

use coop_protocol::{EquipSlot, Rarity, Rgba8, Slot};
use godot::classes::control::{LayoutPreset, MouseFilter, SizeFlags};
use godot::classes::image::Format;
use godot::classes::text_server::OverrunBehavior;
use godot::classes::texture_rect::{ExpandMode, StretchMode};
use godot::classes::{
    Button, CanvasLayer, ColorRect, Control, HBoxContainer, Image, ImageTexture, Input, Label,
    PanelContainer, RichTextLabel, ScrollContainer, Texture2D, TextureRect, VBoxContainer,
};
use godot::prelude::*;

use super::challenges::{self, Also};
use super::econ::{now_day, ui_event};
use super::menus::{items_shown, list_button_help, show_button, sort_button};
use super::{Game, Session};
use crate::logic::balance::{Cost, balance};
use crate::logic::bounties::{self, Goal};
use crate::logic::challenges::{Deed, shop as shelf};
use crate::logic::character::item_for_look;
use crate::logic::companion::{Row, bond, view};
use crate::logic::compendium::{self, MILESTONES, TITLES};
use crate::logic::cosmetic_catalog::{Extra, catalog, extra_unlocked};
use crate::logic::cosmetics::{self, DYE_CATALOG, DyeSource};
use crate::logic::crafting::{self, Crafted, Target, recipes};
use crate::logic::deeds;
use crate::logic::inventory::{Inventory, Show, SortBy, View};
use crate::logic::items::{DefId, ITEM_DB, Item, ItemKind, def_for_part, item_def, tooltip_with};
use crate::logic::shop;
use crate::logic::zone;
use crate::nodes::bestiary_stage::BestiaryStage;
use crate::nodes::companion::Companion;
use crate::nodes::long_list::{self, Jump, LongList};
use crate::nodes::theme;

const PANEL_W: f32 = 608.0;
const PANEL_H: f32 = 332.0;
const LIST_W: f32 = 300.0;
const ROW_H: f32 = 20.0;
/// Height of the bestiary's stage beside the list.
const STAGE_H: f32 = 112.0;
/// Room for the picture over the details: a paper doll's thumbnail at twice its size.
const PICTURE_H: f32 = 64.0;
/// Height of a treasure chart's.
const CHART_H: f32 = 112.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Screen {
    Shop,
    Forge,
    Stash,
    Board,
    Compendium,
    /// Daily and weekly challenges and the glint shelf (`game/challenges.rs`).
    Challenges,
    /// The deeds (`game/deeds.rs`).
    Deeds,
    /// Treasure charts (`game/charts_page.rs`).
    Charts,
    /// Professions (`game/prof_station.rs`): the hub kitchen, the still, a camp-fire.
    Kitchen,
    Still,
    Camp,
    /// What players of this world sell each other, and the chest they share
    /// (`game/market.rs`).
    Market,
    Chest,
    /// Wick's free training weapon (`logic/gift.rs`), opened from his dialogue.
    Rack,
    /// How dark the world is (`game/dusk.rs`).
    Dusk,
}

impl From<zone::Station> for Screen {
    fn from(s: zone::Station) -> Self {
        match s {
            zone::Station::Forge => Screen::Forge,
            zone::Station::Stash => Screen::Stash,
            zone::Station::Board => Screen::Board,
            // Not a station screen: the mirror opens the dressing room (`game/travel.rs`).
            zone::Station::Mirror => Screen::Compendium,
            zone::Station::Market => Screen::Market,
            zone::Station::Chest => Screen::Chest,
        }
    }
}

impl Screen {
    fn title(self) -> &'static str {
        match self {
            Screen::Shop => "Pell's Wares",
            Screen::Forge => "Forge",
            Screen::Stash => "Stash",
            Screen::Board => "Bounty Board",
            Screen::Compendium => "Compendium",
            Screen::Challenges => "Challenges",
            Screen::Deeds => "Deeds",
            Screen::Charts => "Halfpace's Charts",
            Screen::Kitchen => "Hearth Kitchen",
            Screen::Still => "Copper Still",
            Screen::Camp => "Camp-fire",
            Screen::Market => "Market",
            Screen::Chest => "Friends' Chest",
            Screen::Rack => "Wick's Training Rack",
            Screen::Dusk => "Darker Worlds",
        }
    }

    pub(super) fn tabs(self) -> &'static [&'static str] {
        match self {
            Screen::Shop => &["Buy", "Sell", "Buy back", "Cosmetics"],
            Screen::Forge => &["Craft", "Upgrade", "Reroll", "Salvage"],
            Screen::Stash => &["Deposit", "Withdraw"],
            Screen::Board => &["Bounties", "Challenges", "Glint shelf"],
            Screen::Challenges => &["Challenges", "Glint shelf"],
            Screen::Deeds => &["All", "Nearly there", "Done"],
            Screen::Charts => &["Charts", "What was buried"],
            Screen::Compendium => &[
                "Milestones",
                "Items",
                "Looks",
                "Zones",
                "Recipes",
                "Titles",
                "Companions",
                "Bestiary",
                "Named",
            ],
            Screen::Kitchen => &["Cook", "Experiment"],
            Screen::Still => &["Brew", "Experiment"],
            Screen::Camp => &["Cook", "Feasts"],
            Screen::Market => &["Browse", "Sell", "My stall", "Sold"],
            Screen::Chest => &["Take", "Put in", "Gift", "Log"],
            Screen::Rack => &["Training weapons"],
            Screen::Dusk => &["This world"],
        }
    }

    /// The professions station id (`professions.json` / recipe `stations`) of a screen.
    pub(crate) fn station_id(self) -> &'static str {
        match self {
            Screen::Kitchen => "kitchen",
            Screen::Still => "still",
            Screen::Camp => "campfire",
            _ => "forge",
        }
    }

    pub(crate) fn is_market(self) -> bool {
        matches!(self, Screen::Market | Screen::Chest)
    }

    pub(crate) fn is_prof(self) -> bool {
        matches!(self, Screen::Kitchen | Screen::Still | Screen::Camp)
    }
}

/// What a list row stands for.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Key {
    /// A non-interactive section title.
    Header,
    Staple(DefId),
    Gear(usize),
    Bag(usize),
    Equipped(EquipSlot),
    Buyback(usize),
    Dye(&'static str),
    Look(Slot, u16),
    Recipe(usize),
    StashSlot(usize),
    CoinsIn,
    CoinsOut,
    /// Stash: the materials it already holds some of.
    Known,
    Offer(usize),
    /// A hunt is due, but there is nowhere yet to send this character.
    NoHunt,
    Active(usize),
    Milestone(usize),
    ItemDef(DefId),
    /// A page of the bestiary, by its number.
    Foe(usize),
    Zone(String),
    Title(&'static str),
    /// A companion's number.
    Companion(u8),
    /// A named piece (item id).
    NamedGear(DefId),
    /// Professions: try something new with what you carry.
    Experiment,
    /// A challenge: weekly or not, its day or week, its slot.
    Challenge(bool, u32, u8),
    /// What else the day has to offer.
    Also(Also),
    /// A piece of the glint shelf.
    Glint(String),
    /// The market (`game/market.rs`): somebody's listing, one of ours (by id), the coins
    /// waiting, a sale. The friends' chest: something in it, a line of its log.
    Good(u64),
    Listing(u64),
    Till,
    Sale(usize),
    Held(u64),
    Line(usize),
    /// A training weapon on Wick's rack.
    Gift(DefId),
    /// A step of dusk.
    Dusk(u8),
    /// A deed, by its number.
    Deed(u16),
    /// A treasure chart, ours or a friend's, by its number.
    Chart(u32),
    /// The scraps of charts we have.
    Scraps,
    /// Something that comes from caches, by its place in the list.
    Buried(u8),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Act {
    Buy(u16),
    Sell,
    BuyBack,
    Unlock,
    Craft,
    Upgrade,
    Reroll(usize),
    Salvage,
    Deposit,
    Withdraw,
    /// Part of a stack.
    DepositSome(u16),
    WithdrawSome(u16),
    DepositKnown,
    DepositCoins(u32),
    WithdrawCoins(u32),
    Accept,
    TurnIn,
    Abandon,
    UseTitle,
    Cancel,
    /// Professions: craft up to this many (`u32::MAX` = as many as you can).
    Make(u32),
    /// Professions: the focus hit for a fine batch, then craft as many as you can.
    MakeFocus,
    Experiment,
    /// The market.
    MarketBuy,
    MarketList,
    MarketTake,
    MarketReprice,
    MarketCollect,
    ChestTake,
    ChestPut,
    ChestGift,
    /// More or fewer of a stack; a higher or lower price.
    MarketCount(i32),
    MarketPrice(i32),
    MarketPriceTo(PriceTo),
    /// The free training weapon.
    Take,
    /// The world gets this dark.
    Dusk(u8),
    /// Keep a deed in sight, or no longer.
    Track,
    /// Unfold a chart, fold it up, or piece one together.
    Unfold,
    /// An open page of the bestiary: another of its moves, another chapter, another page.
    BookScene(i8),
    BookRead(u8),
    BookPage(i8),
}

/// A price in one press.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PriceTo {
    Half,
    Fair,
    Double,
}

impl Act {
    /// Buttons that stand side by side on one line, and what the line is called.
    fn line(self) -> Option<&'static str> {
        match self {
            Act::MarketCount(_) => Some("Amount"),
            Act::MarketPrice(_) => Some("Price"),
            Act::MarketPriceTo(_) => Some("Price to"),
            Act::BookScene(_) => Some("Moves"),
            Act::BookRead(_) => Some("Read"),
            Act::BookPage(_) => Some("Pages"),
            _ => None,
        }
    }
}

#[derive(Clone)]
pub(super) enum Icon {
    None,
    Item(DefId),
    Swatch(Rgba8),
    /// A companion in a colour; not met yet: its shape.
    Companion(u8, Option<u8>),
    Picture(Gd<Texture2D>),
}

#[derive(Clone)]
pub(super) struct Entry {
    key: Key,
    label: String,
    right: String,
    icon: Icon,
    color: Color,
    /// Its price is more than the player has (the price in red).
    poor: bool,
    /// Shown over the details in place of the icon.
    preview: Option<Gd<Texture2D>>,
}

impl Entry {
    pub(super) fn header(text: impl Into<String>) -> Self {
        Self {
            key: Key::Header,
            label: text.into(),
            right: String::new(),
            icon: Icon::None,
            color: theme::COL_ACCENT,
            poor: false,
            preview: None,
        }
    }

    pub(super) fn new(key: Key, label: impl Into<String>, right: impl Into<String>) -> Self {
        Self {
            key,
            label: label.into(),
            right: right.into(),
            icon: Icon::None,
            color: theme::text(),
            poor: false,
            preview: None,
        }
    }

    pub(super) fn icon(mut self, icon: Icon) -> Self {
        self.icon = icon;
        self
    }

    pub(super) fn preview(mut self, picture: Option<Gd<Texture2D>>) -> Self {
        self.preview = picture;
        self
    }

    pub(super) fn poor(mut self, poor: bool) -> Self {
        self.poor = poor;
        self
    }

    pub(super) fn color(mut self, c: Color) -> Self {
        self.color = c;
        self
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum SFocus {
    Tab(usize),
    /// A button of the line above the list (the market's filters).
    Bar(usize),
    /// Which kinds a list of items shows (0), and its orders (from 1).
    List(usize),
    Entry(usize),
    Action(usize),
    Close,
}

/// An open station screen.
pub(crate) struct Station {
    pub screen: Screen,
    pub tab: usize,
    sel: Option<usize>,
    confirm: bool,
    focus: SFocus,
    widgets: HashMap<SFocus, Gd<Control>>,
    details: Option<Gd<RichTextLabel>>,
    /// What the row in focus looks like, over the details (the glint shelf, deeds).
    picture: Option<Gd<TextureRect>>,
    /// The bestiary: whoever is in focus, alive.
    stage: Option<Gd<BestiaryStage>>,
    /// Frames since the page was built (its sizes are right after the first few).
    frames: u8,
    root: Option<Gd<Control>>,
    message: String,
    world: String,
    day: u32,
    /// The hunts the bounty board can post for this character (kind -> visited zones).
    hunts: bounties::Hunts,
    /// (zone id, display name) of every zone, for the compendium.
    zones: Vec<(String, String)>,
    entries: Vec<Entry>,
    /// The section titles on screen, by row.
    headers: Vec<(usize, Gd<Label>)>,
    /// The words at the right end of the rows on screen, by row.
    rights: HashMap<usize, Gd<Label>>,
    /// What the player has to spend, in the window's header.
    purse: Option<Gd<Label>>,
    /// The rows from `long.1` on, if there are many: only those near the view are built.
    long: Option<(LongList, usize)>,
    scroll: Option<Gd<ScrollContainer>>,
    /// Stash: what the last action was on. Its row has the focus if some of the stack is left, else the
    /// one that moved up.
    follow: Option<Key>,
    /// How far down the list was before it was built anew.
    scrolled: i32,
}

/// From this many rows on only those near the view are built.
const MANY: usize = 60;
/// Rows of a page step in a shorter list.
const PAGE: usize = 10;

impl Station {
    /// The picture of the chosen row, else of the one in focus.
    fn show_picture(&mut self) {
        let at = self.sel.or(match self.focus {
            SFocus::Entry(i) => Some(i),
            _ => None,
        });
        let tex = at.and_then(|i| self.entries.get(i)).and_then(|e| {
            e.preview.as_ref().or(match &e.icon {
                Icon::Picture(t) => Some(t),
                _ => None,
            })
        });
        let Some(p) = &mut self.picture else { return };
        if let Some(t) = tex {
            p.set_texture(t);
            // (Whole pixels: twice or three times its size, once if it is tall.)
            let h = t.get_height().max(1) as f32;
            let size = if h > 2.0 * PICTURE_H {
                // (A chart's picture: as wide as the details are.)
                CHART_H
            } else {
                h * (PICTURE_H / h).floor().clamp(1.0, 3.0)
            };
            p.set_custom_minimum_size(Vector2::new(0.0, size));
            p.set_visible(true);
        } else {
            p.set_visible(false);
        }
    }
}

/// The words at the right end of a row, just set: red for what the player can't pay, and with a sign
/// for whom red says nothing.
fn right_color(l: &mut Gd<Label>, poor: bool) {
    if poor {
        if crate::nodes::prefs::colorblind() || crate::nodes::prefs::high_contrast() {
            let text = format!("! {}", l.get_text());
            l.set_text(&text);
        }
        l.add_theme_color_override("font_color", theme::bad());
    } else {
        l.remove_theme_color_override("font_color");
    }
}

/// The words at the right end of a row for the voice: `7/16` is "7 of 16", not a fraction.
fn right_said(e: &Entry) -> String {
    let words = e.right.replace('/', " of ");
    if e.poor && !words.is_empty() {
        format!("{words}, more than you have")
    } else {
        words
    }
}

/// A message in the footer, read aloud.
fn say_message(msg: &str) {
    use crate::nodes::speech;
    speech::say_as("station", msg, speech::Priority::Normal);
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

pub(super) fn swatch(c: Rgba8) -> Option<Gd<Texture2D>> {
    let mut img = Image::create_empty(12, 12, false, Format::RGBA8)?;
    img.fill(theme::COL_PIT);
    img.fill_rect(
        Rect2i::new(Vector2i::new(1, 1), Vector2i::new(10, 10)),
        crate::nodes::color(c),
    );
    ImageTexture::create_from_image(&img).map(Gd::upcast)
}

/// A picture, if there is one, over the lines.
fn write_page(
    rt: &mut Gd<RichTextLabel>,
    picture: Option<Gd<Texture2D>>,
    lines: &[(String, Color)],
) {
    let Some(tex) = picture else {
        write_lines(rt, lines);
        return;
    };
    rt.clear();
    rt.add_image(&tex);
    rt.newline();
    append_lines(rt, lines);
}

pub(super) fn write_lines(rt: &mut Gd<RichTextLabel>, lines: &[(String, Color)]) {
    rt.clear();
    append_lines(rt, lines);
}

fn append_lines(rt: &mut Gd<RichTextLabel>, lines: &[(String, Color)]) {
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

/// Where the board's prey lives, as far as this character has been: at most three places, those
/// with the most of them first.
fn prey_line(st: &Station, kind: &str) -> String {
    match st.hunts.get(kind) {
        Some(at) => {
            let name = |id: &str| {
                let z = st.zones.iter().find(|(z, _)| z == id);
                z.map_or_else(|| id.to_owned(), |(_, n)| n.clone())
            };
            let at: Vec<String> = at.iter().take(3).map(|z| name(z)).collect();
            format!("Found in: {}.", at.join(", "))
        }
        None => "Few or none of them live where you have been so far.".to_owned(),
    }
}

fn item_name(d: DefId) -> &'static str {
    item_def(d).map_or("?", |d| d.name)
}

/// The price in the details box; one the player can't pay says so.
pub(super) fn price_line(price: u32, coins: u32, each: &str) -> (String, Color) {
    if coins >= price {
        return (
            format!("Price {}{each}", crate::logic::econ::coins(price)),
            theme::text(),
        );
    }
    let text = format!(
        "Price {}{each} (you have {coins})",
        crate::logic::econ::coins(price)
    );
    (text, theme::bad())
}

fn dim_line(text: String) -> (String, Color) {
    (text, theme::COL_DIM)
}

/// A stack's actions at the stash: all of it, half, one.
fn part_actions(verb: &str, n: u16, all: Act, some: fn(u16) -> Act) -> Vec<(String, Act)> {
    if n < 2 {
        return vec![(verb.to_owned(), all)];
    }
    let mut v = vec![(format!("{verb} all {n}"), all)];
    if n > 3 {
        v.push((format!("{verb} half ({})", n / 2), some(n / 2)));
    }
    v.push((format!("{verb} 1"), some(1)));
    v
}

/// None without coins: "Stored 0 coins" is no news.
fn coin_actions(verb: &str, have: u32, act: fn(u32) -> Act) -> Vec<(String, Act)> {
    let mut v: Vec<_> = [100, 1000]
        .into_iter()
        .filter(|n| have > *n)
        .map(|n| (format!("{verb} {n}"), act(n)))
        .collect();
    if have > 0 {
        v.push((format!("{verb} all {have}"), act(u32::MAX)));
    }
    v
}

/// "Iron Ore x3" for a message about part of a stack.
fn part_name(stack: Option<Item>, n: u16) -> String {
    stack.map_or_else(String::new, |mut it| {
        it.count = it.count.min(n);
        it.label()
    })
}

/// How a training weapon plays, under its name.
fn training_line(d: DefId, out: &mut Vec<(String, Color)>) {
    if let Some(class) = item_def(d)
        .filter(|d| d.is_starter())
        .and_then(|d| d.weapon_class())
    {
        let line = crate::logic::gift::plays(class).to_owned();
        out.insert(1.min(out.len()), (line, theme::COL_ACCENT));
    }
}

fn is_gear(it: &Item) -> bool {
    it.def().is_some_and(|d| d.equip_slot().is_some())
}

fn salvage_needs_confirm(it: &Item) -> bool {
    it.rarity >= Rarity::Rare || it.upgrades > 0
}

impl Game {
    // -- open / close / keys ------------------------------------------------------------------

    /// Station screens draw on their own canvas layer, above the HUD and zone banners.
    fn station_layer(&mut self) -> Gd<CanvasLayer> {
        if let Some(l) = &self.rpg.econ.layer {
            return l.clone();
        }
        let mut l = CanvasLayer::new_alloc();
        l.set_name("StationLayer");
        l.set_layer(20);
        self.base_mut().add_child(&l);
        self.rpg.econ.layer = Some(l.clone());
        l
    }

    pub(super) fn station_is_open(&self) -> bool {
        self.rpg.econ.station.is_some()
    }

    /// The station canvas layer (professions overlays draw on it too).
    pub(super) fn station_layer_pub(&mut self) -> Gd<CanvasLayer> {
        self.station_layer()
    }

    /// Hides the open screen (while the professions focus hit runs over it).
    pub(super) fn station_set_visible(&mut self, visible: bool) {
        if let Some(r) = self
            .rpg
            .econ
            .station
            .as_mut()
            .and_then(|st| st.root.as_mut())
            && r.is_visible() != visible
        {
            r.set_visible(visible);
        }
    }

    pub(super) fn station_screen(&self) -> Option<Screen> {
        self.rpg.econ.station.as_ref().map(|st| st.screen)
    }

    /// The footer's message (shown with the next rebuild).
    pub(super) fn station_say(&mut self, msg: String) {
        if let Some(st) = &mut self.rpg.econ.station {
            say_message(&msg);
            st.message = msg;
        }
    }

    /// Rebuilds the open screen after its contents changed by themselves: the row in focus and
    /// the chosen one are found again wherever they are now, so that nothing slides under the
    /// player's finger.
    pub(super) fn station_refresh(&mut self) {
        // Where the focus really is: on a button of the box, a tab, Close (these don't report
        // it), so that a press meant for Cancel never lands on Buy.
        if let Some(st) = &mut self.rpg.econ.station
            && let Some((f, _)) = st.widgets.iter().find(|(_, w)| w.has_focus())
        {
            st.focus = *f;
        }
        let Some(st) = &self.rpg.econ.station else {
            return;
        };
        let key_at = |i: usize| st.entries.get(i).map(|e| e.key.clone());
        let chosen = st.sel.and_then(key_at);
        let focused = match st.focus {
            SFocus::Entry(i) => key_at(i),
            _ => None,
        };
        let entries = self.station_entries(st);
        let find = |k: &Option<Key>| {
            let k = k.as_ref().filter(|k| **k != Key::Header)?;
            entries.iter().position(|e| e.key == *k)
        };
        let (sel, mut at) = (find(&chosen), find(&focused));
        // The list was empty until now (it comes from the server): start on its first row.
        let any = |v: &[Entry]| v.iter().position(|e| e.key != Key::Header);
        if matches!(st.focus, SFocus::Tab(_)) && any(&st.entries).is_none() {
            at = any(&entries);
        }
        if let Some(st) = &mut self.rpg.econ.station {
            if chosen.is_some() && sel.is_none() {
                st.confirm = false;
                st.focus = SFocus::Entry(st.sel.unwrap_or(0));
                if st.message.is_empty() {
                    st.message = "That is gone".to_owned();
                    say_message(&st.message);
                }
            } else if let Some(i) = at {
                st.focus = SFocus::Entry(i);
            }
            st.sel = sel;
        }
        crate::nodes::speech::rebuilt();
        self.station_rebuild();
    }

    /// A button of the line above the list.
    fn station_bar_press(&mut self, n: usize) {
        let Some(screen) = self.station_screen() else {
            return;
        };
        if self.bestiary_is_open() {
            self.bestiary_bar_press(n);
        } else {
            self.market_bar_press(screen, n);
        }
        if let Some(st) = &mut self.rpg.econ.station {
            st.sel = None;
            st.confirm = false;
            st.focus = SFocus::Bar(n);
            (st.long, st.scroll) = (None, None);
            st.scrolled = 0;
        }
        self.station_rebuild();
    }

    pub(super) fn station_long(&mut self) -> Option<&mut LongList> {
        let st = self.rpg.econ.station.as_mut()?;
        st.long.as_mut().map(|(l, _)| l)
    }

    /// Whether the tab lists items in an order of the player's choice, and how many of how many.
    fn station_lists(&self, screen: Screen, tab: usize) -> Option<(usize, usize)> {
        let show = Self::list_view(screen).show;
        let of = |i: &Inventory| (i.iter().filter(|(_, it)| show.shows(it)).count(), i.used());
        match (screen, tab) {
            (Screen::Stash, 0) => Some(of(&self.character.bag)),
            (Screen::Stash, _) => Some(of(&self.acct().stash)),
            (Screen::Chest, _) => self.market_lists(tab, show),
            _ => None,
        }
    }

    /// How the stash page or the shared chest lists items.
    pub(super) fn list_view(screen: Screen) -> View {
        let l = crate::nodes::prefs::get().lists;
        if screen == Screen::Chest {
            l.chest
        } else {
            l.stash
        }
    }

    /// Everything in the bag, in the order of the bag's page.
    pub(super) fn bag_order() -> View {
        View {
            show: Show::All,
            ..crate::nodes::prefs::get().lists.bag
        }
    }

    /// A button of the line for lists of items: the next kind, or an order (which merges stacks in
    /// the bag or the stash, whichever the list is of).
    fn station_list_press(&mut self, n: usize) {
        let Some(st) = &self.rpg.econ.station else {
            return;
        };
        let (screen, tab) = (st.screen, st.tab);
        let mut view = Self::list_view(screen);
        let by = n.checked_sub(1).and_then(|i| SortBy::ALL.get(i));
        match by {
            Some(by) => view.press(*by),
            None => view.show = view.show.next(long_list::backwards()),
        }
        crate::nodes::prefs::update(|s| {
            let l = &mut s.lists;
            *(if screen == Screen::Chest {
                &mut l.chest
            } else {
                &mut l.stash
            }) = view;
        });
        ui_event("ui_move");
        if by.is_some() && screen == Screen::Stash {
            if tab == 0 {
                self.character.bag.sort(view);
                self.save_character_soon();
            } else if self.with_account(|_, a| a.stash.sort(view)).is_ok() {
                self.econ_mark_dirty();
            }
        }
        if let Some(st) = &mut self.rpg.econ.station {
            st.sel = None;
            st.confirm = false;
            st.focus = SFocus::List(n);
            (st.long, st.scroll) = (None, None);
            st.scrolled = 0;
        }
        crate::nodes::speech::rebuilt();
        self.station_rebuild();
    }

    /// Which row is where in the long list, and pages through any list.
    fn station_long_tick(&mut self) {
        let Some(mut st) = self.rpg.econ.station.take() else {
            return;
        };
        let at = match st.focus {
            // (Under the mouse a row is in `focus` without having the keyboard's.)
            f @ SFocus::Entry(i) => {
                let keys = st.widgets.get(&f).is_some_and(|w| w.has_focus());
                keys.then_some(i)
            }
            _ => None,
        };
        let n = st.entries.len();
        let mut to = None;
        if let (Some(at), Some(jump)) = (at.filter(|_| st.sel.is_none()), Jump::pressed()) {
            let page = st.long.as_ref().map_or(PAGE, |(l, _)| l.page());
            let row = |i: &usize| st.entries[*i].key != Key::Header;
            let i = jump.from(at, n, page);
            to = (i..n).find(row).or_else(|| (0..i).rev().find(row));
        }
        if let Some((mut l, first)) = st.long.take() {
            if let Some(row) = to.and_then(|i| i.checked_sub(first)) {
                l.show(row);
            }
            let widgets = std::cell::RefCell::new((
                std::mem::take(&mut st.widgets),
                std::mem::take(&mut st.rights),
            ));
            // (Whichever row had it: the mouse may have pointed at another since.)
            let mut lost = None;
            l.turn(
                |r| {
                    let (widgets, rights) = &mut *widgets.borrow_mut();
                    self.station_row(&st.entries, first + r, st.sel, widgets, rights)
                },
                |r| {
                    let (widgets, rights) = &mut *widgets.borrow_mut();
                    rights.remove(&(first + r));
                    let w = widgets.remove(&SFocus::Entry(first + r));
                    if w.is_some_and(|w| w.has_focus()) {
                        lost = Some(r);
                    }
                },
            );
            (st.widgets, st.rights) = widgets.into_inner();
            // The wheel has left the row in focus behind: the nearest in view has it now.
            if let Some(row) = lost.filter(|_| to.is_none()) {
                to = Some(first + l.nearest(row));
            }
            st.long = Some((l, first));
        }
        if let Some(i) = to {
            st.focus = SFocus::Entry(i);
            if let Some(w) = st.widgets.get_mut(&st.focus) {
                w.call_deferred("grab_focus", &[]);
            }
        }
        self.rpg.econ.station = Some(st);
    }

    /// Shows a message on the open screen and rebuilds it.
    pub(super) fn station_message(&mut self, msg: String) {
        godot_print!("[ui] station: {msg}");
        self.econ_mark_dirty();
        self.save_both_soon();
        if let Some(mut s) = self.session.take() {
            self.apply_character(&mut s);
            self.session = Some(s);
        }
        self.econ_sync();
        if let Some(st) = &mut self.rpg.econ.station {
            say_message(&msg);
            st.message = msg;
            st.sel = None;
            st.confirm = false;
        }
        self.station_rebuild();
    }

    /// Opens a station screen (called from zone prop events; the session is borrowed out).
    pub(super) fn open_station(&mut self, s: &Session, screen: Screen) {
        let zones = s
            .zone
            .world
            .zones
            .values()
            .map(|z| (z.id.clone(), z.name.clone()))
            .collect();
        let world = Self::econ_world(s);
        self.challenges_page_opens(s);
        if screen == Screen::Challenges {
            self.challenges_page_seen();
        }
        if screen.is_market() {
            self.market_opened(s, screen);
        }
        let hunts = bounties::hunts(&s.zone.world, &s.zone.progress.discovered);
        self.open_station_with(screen, world, zones, hunts);
        if screen.is_market()
            && let Some(text) = Self::goods_first_time(s)
        {
            self.station_say(text);
            self.station_rebuild();
        }
        if matches!(screen, Screen::Board | Screen::Challenges) {
            self.log_board(s.zone.progress.discovered.len());
        }
    }

    /// The board as this character sees it (smoke stage `bounty-board`).
    fn log_board(&self, zones: usize) {
        let Some(st) = &self.rpg.econ.station else {
            return;
        };
        let text: Vec<String> = bounties::board(&self.character, &st.world, st.day, &st.hunts)
            .iter()
            .map(|n| {
                n.offer()
                    .map_or("no hunt yet".to_owned(), |o| o.goal.describe())
            })
            .collect();
        godot_print!(
            "[bounty] board day={} zones={zones} hunts=[{}]: {}",
            st.day,
            st.hunts.keys().cloned().collect::<Vec<_>>().join(" "),
            text.join(" | ")
        );
        // The same on the challenges' page.
        let rows = self.challenges_entries(challenges::Page::List, &self.station_board(st));
        let also = rows
            .iter()
            .filter(|e| matches!(e.key, Key::Also(Also::Bounty(_))));
        let text: Vec<&str> = also.map(|e| e.label.as_str()).collect();
        godot_print!("[challenge] also today: {}", text.join(" | "));
    }

    /// Today for the station screens (`--shop-day=N` for tests).
    pub(super) fn station_day(&self) -> u32 {
        self.opts.shop_day.unwrap_or_else(now_day)
    }

    /// Opens a station screen while the session is stored in `self` (menu buttons, tests).
    pub(super) fn open_station_here(&mut self, screen: Screen) {
        if screen == Screen::Charts {
            self.charts_draw_all();
        }
        let Some(s) = self.session.take() else {
            return;
        };
        self.open_station(&s, screen);
        self.session = Some(s);
        if screen == Screen::Charts {
            // (Its rows are about what the session holds.)
            self.station_rebuild();
        }
    }

    fn open_station_with(
        &mut self,
        screen: Screen,
        world: String,
        zones: Vec<(String, String)>,
        hunts: bounties::Hunts,
    ) {
        self.close_menu();
        self.account();
        self.econ_sync();
        self.rpg.econ.station = Some(Station {
            screen,
            tab: 0,
            sel: None,
            confirm: false,
            focus: SFocus::Entry(0),
            widgets: HashMap::new(),
            details: None,
            picture: None,
            stage: None,
            frames: 0,
            root: None,
            message: String::new(),
            world,
            day: self.station_day(),
            hunts,
            zones,
            entries: Vec::new(),
            headers: Vec::new(),
            rights: HashMap::new(),
            purse: None,
            long: None,
            scroll: None,
            follow: None,
            scrolled: 0,
        });
        ui_event("station_open");
        godot_print!("[ui] station opened: {}", screen.title());
        self.station_rebuild();
    }

    pub(super) fn close_station(&mut self) {
        if let Some(mut st) = self.rpg.econ.station.take() {
            if let Some(mut r) = st.root.take() {
                r.queue_free();
            }
            if st.screen.is_market() {
                self.market_closed(st.screen);
            }
            ui_event("station_close");
            godot_print!("[ui] station closed: {}", st.screen.title());
            self.save_both_soon();
        }
    }

    /// Station keys (run before the character-menu hotkeys). Returns true if a station is open.
    pub(super) fn station_hotkeys(&mut self) -> bool {
        let Some(st) = &self.rpg.econ.station else {
            return false;
        };
        let has_sel = st.sel.is_some();
        // The test pilot has no business in one, and isn't ticked while it pauses the game.
        // (`pilot_story.rs` takes a weapon off the rack with a player's keys.)
        if self.pilot.as_ref().is_some_and(|p| p.opts.plays())
            && !(st.screen == Screen::Rack && self.story_wants_rack())
        {
            godot_print!("[pilot] leaves a station");
            self.close_station();
            return true;
        }
        let i = Input::singleton();
        if i.is_action_just_pressed("ui_cancel") || i.is_action_just_pressed("menu") {
            if has_sel {
                self.station_cancel();
            } else {
                self.close_station();
            }
        } else if i.is_action_just_pressed("inventory") {
            self.close_station();
        } else if has_sel
            && self.bestiary_is_open()
            && (i.is_action_just_pressed("ui_tab_prev") || i.is_action_just_pressed("ui_tab_next"))
        {
            // (On a foe's page they leaf to the next foe.)
            let by = if i.is_action_just_pressed("ui_tab_next") {
                1
            } else {
                -1
            };
            self.station_book(Act::BookPage(by));
        } else if i.is_action_just_pressed("ui_tab_prev") || i.is_action_just_pressed("ui_tab_next")
        {
            // Shoulder buttons / Page Up-Down cycle the tabs, also from a picked item (as in the bag).
            let n = st.screen.tabs().len();
            let tab = if i.is_action_just_pressed("ui_tab_next") {
                (st.tab + 1) % n
            } else {
                (st.tab + n - 1) % n
            };
            if n > 1 {
                crate::nodes::audio::play(crate::logic::audio::ev::UI_MOVE);
                self.station_set_tab(tab);
            }
        } else if has_sel && self.bestiary_is_open() {
            self.station_book_more();
        } else {
            self.station_long_tick();
        }
        true
    }

    pub(super) fn station_set_tab(&mut self, tab: usize) {
        if let Some(st) = &mut self.rpg.econ.station {
            st.tab = tab.min(st.screen.tabs().len() - 1);
            st.sel = None;
            st.confirm = false;
            st.focus = SFocus::Tab(st.tab);
            (st.long, st.scroll) = (None, None);
            st.scrolled = 0;
            self.market_tab_opened();
        }
        self.station_rebuild();
    }

    /// UI tour: tab `tab` with the first row that says `name` in focus.
    pub(super) fn station_tour_focus(&mut self, tab: usize, name: &str) {
        self.station_set_tab(tab);
        if let Some(st) = &mut self.rpg.econ.station {
            match st
                .entries
                .iter()
                .position(|e| e.label.contains(name) || e.right.contains(name))
            {
                Some(i) => st.focus = SFocus::Entry(i),
                None => godot_error!("[ui-tour] no row `{name}` on tab {tab}"),
            }
        }
        self.station_rebuild();
    }

    /// Chooses the row with `key` on the page that is open.
    pub(super) fn station_open_key(&mut self, key: &Key) {
        let st = self.rpg.econ.station.as_ref();
        if let Some(i) = st.and_then(|st| st.entries.iter().position(|e| e.key == *key)) {
            self.station_select(i);
        }
    }

    /// UI tour: chooses the row in focus (its buttons show).
    pub(super) fn station_tour_choose(&mut self) {
        if let Some(SFocus::Entry(i)) = self.rpg.econ.station.as_ref().map(|st| st.focus) {
            self.station_select(i);
        }
    }

    /// UI tour: puts the keyboard's focus on Close.
    pub(super) fn station_tour_on_close(&mut self) {
        let st = self.rpg.econ.station.as_mut();
        if let Some(w) = st.and_then(|st| st.widgets.get_mut(&SFocus::Close)) {
            w.grab_focus();
        }
    }

    /// UI tour: an error unless Close has the focus (`now`: at once, not only after the rebuild
    /// under way), some row says `right` at its end, and the purse is `purse`.
    pub(super) fn station_tour_check_close(&mut self, now: bool, right: &str, purse: &str) {
        let Some(st) = &self.rpg.econ.station else {
            return;
        };
        let close = st.widgets.get(&SFocus::Close);
        let kept = if now {
            close.is_some_and(|w| w.has_focus())
        } else {
            st.focus == SFocus::Close
        };
        let row = st.rights.values().any(|l| l.get_text() == right);
        let paid = st.purse.as_ref().is_some_and(|l| l.get_text() == purse);
        if !(kept && row && paid) {
            godot_error!(
                "[ui-tour] an open page moved: focus kept {kept}, `{right}` {row}, `{purse}` {paid}"
            );
        }
    }

    /// An open page of the bestiary: `act`, if it is one of its buttons, and whether it did anything.
    fn station_book(&mut self, act: Act) -> Option<bool> {
        if !matches!(act, Act::BookScene(_) | Act::BookRead(_) | Act::BookPage(_)) {
            return None;
        }
        let st = self.rpg.econ.station.as_ref()?;
        let at = st.sel?;
        let Key::Foe(i) = st.entries.get(at)?.key else {
            return Some(false);
        };
        // (The chapter that is open already: further down in it, where it is longer than the box.)
        if self.bestiary_reading(act) && self.station_read_on() {
            return Some(true);
        }
        let done = self.bestiary_act(i, act);
        if let (Act::BookPage(by), Some(st)) = (act, &mut self.rpg.econ.station) {
            // The next one in the order of the list, round its ends.
            let rows: Vec<usize> = (0..st.entries.len())
                .filter(|i| matches!(st.entries[*i].key, Key::Foe(_)))
                .collect();
            let now = rows.iter().position(|r| *r == at).unwrap_or(0) as i32;
            let to = (now + i32::from(by)).rem_euclid(rows.len().max(1) as i32);
            st.sel = rows.get(to as usize).copied().or(st.sel);
        }
        crate::nodes::speech::rebuilt();
        self.station_rebuild();
        Some(done)
    }

    /// An open chapter that is longer than its box says so on its button: pressed again, it goes on.
    fn station_book_more(&mut self) {
        let chapter = (0..4).find(|n| self.bestiary_reading(Act::BookRead(*n)));
        let Some(st) = &mut self.rpg.econ.station else {
            return;
        };
        st.frames = st.frames.saturating_add(1);
        if st.frames != 4 {
            return;
        }
        // (Two buttons of moves come before the chapters'.)
        let at = SFocus::Action(2 + usize::from(chapter.unwrap_or(0)));
        let bar = st.details.as_mut().and_then(|d| d.get_v_scroll_bar());
        let long = bar.is_some_and(|b| b.get_max() > b.get_page() + 1.0);
        let b = st.widgets.get(&at).cloned();
        if let Some(mut b) = b.and_then(|b| b.try_cast::<Button>().ok())
            && long
        {
            let text = format!("{} >", b.get_text());
            b.set_text(&text);
            crate::nodes::speech::value(&mut b, "open, goes on");
        }
    }

    /// The details a page further down, from the end back to the top (false: they fit).
    fn station_read_on(&mut self) -> bool {
        let st = self.rpg.econ.station.as_mut();
        let rt = st.and_then(|st| st.details.as_mut());
        let Some(mut bar) = rt.and_then(|rt| rt.get_v_scroll_bar()) else {
            return false;
        };
        let (page, max, at) = (bar.get_page(), bar.get_max(), bar.get_value());
        if max <= page + 1.0 {
            return false;
        }
        let end = at + page >= max - 1.0;
        bar.set_value(if end { 0.0 } else { at + page * 0.8 });
        ui_event("ui_move");
        true
    }

    /// Whether the compendium is open at the bestiary.
    pub(super) fn bestiary_is_open(&self) -> bool {
        let st = self.rpg.econ.station.as_ref();
        st.is_some_and(|st| Self::is_bestiary(st.screen, st.tab))
    }

    /// The picture over the details of a row: a named piece's.
    fn named_picture(&self, key: &Key) -> Option<Gd<Texture2D>> {
        match key {
            Key::NamedGear(id) => self.named_gear_picture(*id),
            _ => None,
        }
    }

    fn station_cancel(&mut self) {
        if let Some(st) = &mut self.rpg.econ.station {
            if let Some(i) = st.sel.take() {
                st.focus = SFocus::Entry(i);
            }
            st.confirm = false;
        }
        self.station_rebuild();
    }

    pub(super) fn station_select(&mut self, i: usize) {
        let key = self
            .rpg
            .econ
            .station
            .as_ref()
            .and_then(|st| st.entries.get(i))
            .map(|e| e.key.clone());
        let Some(key) = key else {
            return;
        };
        if self.station_actions(&key).is_empty() {
            return;
        }
        if self.station_screen().is_some_and(Screen::is_market) {
            self.market_select(&key);
        }
        // (One thing to do with a deed: no button in between.)
        if matches!(key, Key::Deed(_) | Key::Chart(_) | Key::Scraps) {
            let act = match key {
                Key::Deed(_) => Act::Track,
                _ => Act::Unfold,
            };
            if let Some(st) = &mut self.rpg.econ.station {
                st.sel = Some(i);
            }
            self.station_act(act);
            return;
        }
        if matches!(key, Key::Foe(_)) {
            self.bestiary_open();
        }
        if let Some(st) = &mut self.rpg.econ.station {
            st.sel = Some(i);
            st.confirm = false;
            // (A page opens with "next move" in hand.)
            st.focus = SFocus::Action(usize::from(matches!(key, Key::Foe(_))));
        }
        self.station_rebuild();
    }

    fn station_hover(&mut self, f: SFocus) {
        let Some(st) = &mut self.rpg.econ.station else {
            return;
        };
        if st.sel.is_some() {
            return;
        }
        if st.focus != f {
            ui_event("ui_move");
        }
        st.focus = f;
        let key = match f {
            SFocus::Entry(i) => st.entries.get(i).map(|e| e.key.clone()),
            _ => None,
        };
        let picture = key.as_ref().and_then(|k| self.named_picture(k));
        let stage = self
            .rpg
            .econ
            .station
            .as_ref()
            .and_then(|st| st.stage.clone());
        if let Some(mut stage) = stage {
            let foe = key.as_ref().and_then(|k| match k {
                Key::Foe(i) => Some(*i),
                _ => None,
            });
            self.bestiary_show(&mut stage, foe);
        }
        let lines = key.map_or_else(|| self.station_hint(), |k| self.station_details(&k));
        if let Some(rt) = self
            .rpg
            .econ
            .station
            .as_mut()
            .and_then(|st| st.details.as_mut())
        {
            write_page(rt, picture, &lines);
        }
        if let Some(st) = &mut self.rpg.econ.station {
            st.show_picture();
        }
    }

    /// Selects the row with `key` on the current tab and runs `act` on it, as if the player had
    /// pressed the buttons (used by the self-test). Returns whether the action succeeded.
    pub(super) fn station_run(&mut self, key: Key, act: Act) -> bool {
        let idx = self
            .rpg
            .econ
            .station
            .as_ref()
            .and_then(|st| st.entries.iter().position(|e| e.key == key));
        let Some(idx) = idx else {
            godot_print!("[ui] station_run: no row {key:?}");
            return false;
        };
        if let Some(st) = &mut self.rpg.econ.station {
            st.sel = Some(idx);
        }
        self.station_rebuild();
        self.station_act(act)
    }

    /// The story pilot's look at Wick's rack: the weapon in focus, and whether it is chosen (its
    /// "Take" has the focus). `None`: the rack isn't open.
    pub(super) fn station_rack_view(&self) -> Option<(Option<DefId>, bool)> {
        let st = self.rpg.econ.station.as_ref()?;
        if st.screen != Screen::Rack {
            return None;
        }
        let at = match (st.sel, st.focus) {
            (Some(i), _) | (None, SFocus::Entry(i)) => st.entries.get(i),
            _ => None,
        };
        let def = at.and_then(|e| match e.key {
            Key::Gift(d) => Some(d),
            _ => None,
        });
        Some((def, st.sel.is_some()))
    }

    /// Row keys of the current tab (self-test helper).
    pub(super) fn station_keys(&self) -> Vec<Key> {
        self.rpg
            .econ
            .station
            .as_ref()
            .map(|st| st.entries.iter().map(|e| e.key.clone()).collect())
            .unwrap_or_default()
    }

    // -- actions ------------------------------------------------------------------------------

    fn station_actions(&self, key: &Key) -> Vec<(String, Act)> {
        let Some(st) = &self.rpg.econ.station else {
            return Vec::new();
        };
        if let Key::Foe(i) = key {
            return self.bestiary_actions(*i);
        }
        let c = &self.character;
        let mut v: Vec<(String, Act)> = match (st.screen, st.tab, key) {
            (Screen::Shop, _, Key::Staple(_)) => {
                vec![("Buy 1".into(), Act::Buy(1)), ("Buy 5".into(), Act::Buy(5))]
            }
            (Screen::Shop, _, Key::Gear(_)) => vec![("Buy".into(), Act::Buy(1))],
            (Screen::Shop, _, Key::Bag(_)) => vec![("Sell".into(), Act::Sell)],
            (Screen::Shop, _, Key::Buyback(_)) => vec![("Buy back".into(), Act::BuyBack)],
            (Screen::Shop, _, Key::Dye(_) | Key::Look(..)) => {
                vec![("Unlock".into(), Act::Unlock)]
            }
            (Screen::Forge, _, Key::Recipe(_)) => vec![("Craft".into(), Act::Craft)],
            (Screen::Forge, 1, Key::Bag(_) | Key::Equipped(_)) => {
                vec![("Upgrade +1".into(), Act::Upgrade)]
            }
            (Screen::Forge, 2, k @ (Key::Bag(_) | Key::Equipped(_))) => {
                let t = match k {
                    Key::Bag(i) => Target::Bag(*i),
                    Key::Equipped(s) => Target::Equipped(*s),
                    _ => unreachable!(),
                };
                crafting::target_item(c, t)
                    .map(|it| {
                        it.affixes
                            .iter()
                            .enumerate()
                            .map(|(n, a)| {
                                (
                                    format!("Reroll {}", a.stat.format_mod(a.value)),
                                    Act::Reroll(n),
                                )
                            })
                            .collect()
                    })
                    .unwrap_or_default()
            }
            (Screen::Forge, 3, Key::Bag(i)) => {
                let confirm = st.confirm && c.bag.get(*i).is_some_and(salvage_needs_confirm);
                vec![(
                    if confirm {
                        "Really salvage?".into()
                    } else {
                        "Salvage".into()
                    },
                    Act::Salvage,
                )]
            }
            (Screen::Stash, _, Key::Bag(i)) => {
                let n = c.bag.get(*i).map_or(1, |it| it.count);
                part_actions("Deposit", n, Act::Deposit, Act::DepositSome)
            }
            (Screen::Stash, _, Key::StashSlot(i)) => {
                let n = self.acct().stash.get(*i).map_or(1, |it| it.count);
                part_actions("Withdraw", n, Act::Withdraw, Act::WithdrawSome)
            }
            (Screen::Stash, _, Key::Known) => vec![("Put them away".into(), Act::DepositKnown)],
            (Screen::Stash, _, Key::CoinsIn) => coin_actions("Deposit", c.coins, Act::DepositCoins),
            (Screen::Stash, _, Key::CoinsOut) => {
                coin_actions("Withdraw", self.acct().stash_coins, Act::WithdrawCoins)
            }
            (Screen::Board, _, Key::Offer(_)) => vec![("Accept".into(), Act::Accept)],
            (Screen::Board, _, Key::Active(_)) => vec![
                ("Turn in".into(), Act::TurnIn),
                ("Abandon".into(), Act::Abandon),
            ],
            (Screen::Compendium, _, Key::Title(id)) if self.acct().titles.contains(*id) => {
                vec![("Use this title".into(), Act::UseTitle)]
            }
            (_, _, Key::Glint(k)) => self.challenges_actions(k),
            (sc, _, k @ (Key::Recipe(_) | Key::Experiment)) if sc.is_prof() => {
                self.prof_station_actions(k)
            }
            (sc, tab, k) if sc.is_market() => self.market_actions(sc, tab, k, st.confirm),
            (Screen::Rack, _, Key::Gift(d)) => {
                vec![(format!("Take the {}", item_name(*d)), Act::Take)]
            }
            (Screen::Dusk, _, Key::Dusk(n)) => self.dusk_actions(*n),
            (Screen::Deeds, _, Key::Deed(n)) => self.deeds_actions(*n),
            (Screen::Charts, _, k) => self.charts_actions(k),
            _ => Vec::new(),
        };
        if !v.is_empty() {
            v.push(("Cancel".into(), Act::Cancel));
        }
        v
    }

    /// Test hook: the first row and the first of its buttons that will do. Returns whether
    /// it was there and worked.
    pub(super) fn station_press(
        &mut self,
        tab: usize,
        mut row: impl FnMut(&str) -> bool,
        mut button: impl FnMut(&str) -> bool,
    ) -> bool {
        self.station_set_tab(tab);
        let st = self.rpg.econ.station.as_ref();
        let found = st.and_then(|st| {
            let mut rows = st.entries.iter().enumerate();
            rows.find(|(_, e)| e.key != Key::Header && row(&e.label))
                .map(|(i, e)| (i, e.key.clone()))
        });
        let Some((i, key)) = found else {
            return false;
        };
        self.station_select(i);
        let act = self
            .station_actions(&key)
            .into_iter()
            .find(|(text, _)| button(text));
        act.is_some_and(|(_, act)| self.station_act(act))
    }

    /// Runs `act` on the selected row. Returns whether it succeeded.
    pub(super) fn station_act(&mut self, act: Act) -> bool {
        if self.rpg.econ.station.is_none() {
            return false;
        }
        if act == Act::Cancel {
            self.station_cancel();
            return true;
        }
        if let Act::Dusk(n) = act {
            return self.dusk_choose(n);
        }
        if let Some(ok) = self.station_book(act) {
            return ok;
        }
        if self.market_adjust(act) {
            crate::nodes::speech::rebuilt();
            self.station_rebuild();
            return true;
        }
        let Some(st) = &self.rpg.econ.station else {
            return false;
        };
        let Some(key) = st
            .sel
            .and_then(|i| st.entries.get(i))
            .map(|e| e.key.clone())
        else {
            return false;
        };
        let (world, day, screen, sel) = (st.world.clone(), st.day, st.screen, st.sel);
        // Two-step salvage for valuable items, and paying far too much at the market.
        let twice = match (act, &key) {
            (Act::Salvage, Key::Bag(i)) => self
                .character
                .bag
                .get(*i)
                .is_some_and(salvage_needs_confirm),
            (Act::MarketBuy, k) => self.market_is_dear(k),
            _ => false,
        };
        if twice && !st.confirm {
            if let Some(st) = &mut self.rpg.econ.station {
                st.confirm = true;
                st.focus = SFocus::Action(0);
            }
            self.station_rebuild();
            return false;
        }
        let coins_before = self.character.coins;
        let ilvl = match &key {
            Key::Bag(i) => self.character.bag.get(*i).map_or(1, |it| it.ilvl),
            Key::Equipped(s) => self.character.equipment.get(s).map_or(1, |it| it.ilvl),
            _ => 1,
        };
        let result = self.station_apply(act, &key, &world, day);
        if let Ok((event, _)) = &result {
            self.skills_station(event, coins_before, ilvl);
            let ev = match *event {
                "shop_buy" | "shop_buyback" => Some(crate::logic::quests::QuestEvent::Buy),
                "shop_sell" => Some(crate::logic::quests::QuestEvent::Sell),
                "forge_craft" => Some(crate::logic::quests::QuestEvent::Craft),
                "forge_upgrade" => Some(crate::logic::quests::QuestEvent::Upgrade),
                "forge_salvage" => Some(crate::logic::quests::QuestEvent::Salvage),
                _ => None,
            };
            if let Some(ev) = ev {
                self.quest_event_now(ev);
            }
            // (What the professions' stations make counts in `on_crafted`.)
            let deed = match (*event, &key) {
                ("forge_craft", Key::Recipe(i)) => recipes().get(*i).map(|r| Deed::Craft {
                    skill: r.skill.clone(),
                    count: 1,
                }),
                ("bounty_complete", _) => Some(Deed::Bounty),
                ("shop_buyback", _) => {
                    deeds::notes::add("remorse", 1);
                    None
                }
                ("shop_buy", _) if self.character.coins == 0 => {
                    deeds::notes::add("last_coin", 1);
                    None
                }
                _ => None,
            };
            if let Some(d) = deed {
                self.challenges_deed_here(&d);
            }
        }
        let ok = result.is_ok();
        let msg = match result {
            Ok((event, msg)) => {
                ui_event(event);
                msg
            }
            Err(msg) => {
                ui_event("ui_error");
                msg
            }
        };
        godot_print!("[ui] {}: {msg}", screen.title());
        // One each: nothing more to do here. (Closing saves the item and the claim together.)
        if ok && act == Act::Take {
            if let Some(mut s) = self.session.take() {
                self.apply_character(&mut s);
                self.quests_refresh(&mut s);
                s.toast(msg);
                self.session = Some(s);
            }
            self.econ_sync();
            self.econ_mark_dirty();
            self.close_station();
            return true;
        }
        self.econ_mark_dirty();
        self.save_both_soon();
        if let Some(mut s) = self.session.take() {
            self.apply_character(&mut s);
            self.session = Some(s);
        }
        self.econ_sync();
        let sel = sel.unwrap_or(0);
        if let Some(st) = &mut self.rpg.econ.station {
            say_message(&msg);
            st.message = msg;
            st.sel = None;
            st.confirm = false;
            st.focus = SFocus::Entry(sel);
            st.follow = (screen == Screen::Stash).then_some(key);
        }
        self.station_rebuild();
        ok
    }

    /// Performs an action; Ok((ui event, message)) or Err(message).
    fn station_apply(
        &mut self,
        act: Act,
        key: &Key,
        world: &str,
        day: u32,
    ) -> Result<(&'static str, String), String> {
        let tab = self.rpg.econ.station.as_ref().map_or(0, |s| s.tab);
        let screen = self.rpg.econ.station.as_ref().map(|s| s.screen);
        let target = |k: &Key| match k {
            Key::Bag(i) => Some(Target::Bag(*i)),
            Key::Equipped(s) => Some(Target::Equipped(*s)),
            _ => None,
        };
        let e = |x: &dyn std::fmt::Display| format!("Can't: {x}");
        match (act, key) {
            (Act::Buy(n), Key::Staple(d)) => shop::buy_staple(&mut self.character, *d, n)
                .map(|it| {
                    let msg = format!("Bought {}", it.label());
                    self.rpg.econ.bought = Some(it);
                    ("shop_buy", msg)
                })
                .map_err(|x| e(&x)),
            (Act::Buy(_), Key::Gear(i)) => shop::buy_gear(&mut self.character, world, day, *i)
                .map(|it| {
                    let msg = format!("Bought {}", it.display_name());
                    self.rpg.econ.bought = Some(it);
                    ("shop_buy", msg)
                })
                .map_err(|x| e(&x)),
            (Act::Sell, Key::Bag(i)) => {
                let name = self
                    .character
                    .bag
                    .get(*i)
                    .map(Item::label)
                    .unwrap_or_default();
                let rate = crate::logic::skills::skills().xp.coins_earned_per_xp;
                let xp = self.character.bag.get(*i).map_or(0, |it| {
                    let earned = shop::sell_price_for(&self.character, it);
                    shop::sale_xp(&self.character, it, earned, rate)
                });
                self.rpg.econ.sale_xp = xp;
                shop::sell_ex(&mut self.character, *i, xp)
                    .map(|p| {
                        (
                            "shop_sell",
                            format!("Sold {name} for {}", crate::logic::econ::coins(p)),
                        )
                    })
                    .map_err(|x| e(&x))
            }
            (Act::BuyBack, Key::Buyback(i)) => shop::buy_back(&mut self.character, *i)
                .map(|it| ("shop_buyback", format!("Bought back {}", it.label())))
                .map_err(|x| e(&x)),
            (Act::Buy(_), Key::Glint(k)) => self.challenges_buy(k),
            (Act::Unlock, Key::Dye(id)) => {
                let r = self.with_account(|c, a| shop::buy_dye(c, a, id))?;
                r.map(|p| {
                    let n = cosmetics::dye(id).map_or("?", |d| d.name);
                    ("shop_unlock", format!("Unlocked {n} dye for {p} coins"))
                })
                .map_err(|x| e(&x))
            }
            (Act::Unlock, Key::Look(slot, v)) => {
                let r = self.with_account(|c, a| shop::buy_look(c, a, *slot, *v))?;
                r.map(|p| {
                    let n = item_for_look(*slot, *v).unwrap_or("?");
                    (
                        "shop_unlock",
                        format!("Unlocked the {n} look for {p} coins"),
                    )
                })
                .map_err(|x| e(&x))
            }
            (Act::Make(_) | Act::MakeFocus | Act::Experiment, k) => self.prof_station_apply(act, k),
            (
                Act::MarketBuy
                | Act::MarketList
                | Act::MarketTake
                | Act::MarketReprice
                | Act::MarketCollect
                | Act::ChestTake
                | Act::ChestPut
                | Act::ChestGift,
                k,
            ) => self.market_apply(act, k),
            (Act::Craft, Key::Recipe(i)) => {
                let r = recipes().get(*i).ok_or("Can't: no recipe")?;
                let mut rng = self.econ_rng().clone();
                let out = self.craft_with(r, |c, a| crafting::craft(c, a, r, &mut rng))?;
                *self.econ_rng() = rng;
                out.map(|o| {
                    let what = match o {
                        Crafted::Item(it) => it.label(),
                        Crafted::Dye(d) => {
                            format!("{} dye", cosmetics::dye(&d).map_or("?", |d| d.name))
                        }
                        Crafted::Feast(_) | Crafted::Cosmetic(_) | Crafted::Furnishing(_) => {
                            r.name()
                        }
                    };
                    ("forge_craft", format!("Crafted {what}"))
                })
                .map_err(|x| e(&x))
            }
            (Act::Upgrade, k) => {
                let t = target(k).ok_or("Can't: nothing selected")?;
                crafting::upgrade(&mut self.character, t)
                    .map(|n| {
                        let name = crafting::target_item(&self.character, t)
                            .map(Item::display_name)
                            .unwrap_or_default();
                        ("forge_upgrade", format!("Upgraded to +{n}: {name}"))
                    })
                    .map_err(|x| e(&x))
            }
            (Act::Reroll(n), k) => {
                let t = target(k).ok_or("Can't: nothing selected")?;
                let mut rng = self.econ_rng().clone();
                let r = crafting::reroll(&mut self.character, t, n, &mut rng);
                *self.econ_rng() = rng;
                r.map(|()| {
                    let a = crafting::target_item(&self.character, t)
                        .and_then(|it| it.affixes.get(n).copied());
                    let what = a.map_or_else(String::new, |a| a.stat.format_mod(a.value));
                    ("forge_reroll", format!("Rerolled into {what}"))
                })
                .map_err(|x| e(&x))
            }
            (Act::Salvage, Key::Bag(i)) => {
                let name = self
                    .character
                    .bag
                    .get(*i)
                    .map(Item::label)
                    .unwrap_or_default();
                let r = crate::logic::lend::lend(
                    self,
                    |g| &mut g.character,
                    |g, c| crafting::salvage(c, g.account(), *i),
                );
                r.map(|got| {
                    let list: Vec<String> = got.iter().map(Item::label).collect();
                    (
                        "forge_salvage",
                        format!("Salvaged {name}: {}", list.join(", ")),
                    )
                })
                .map_err(|x| e(&x))
            }
            (Act::Deposit, Key::Bag(i)) => {
                let name = self
                    .character
                    .bag
                    .get(*i)
                    .map(Item::label)
                    .unwrap_or_default();
                let r = self.with_account(|c, a| a.deposit(c, *i))?;
                r.map(|()| ("stash_deposit", format!("Stored {name}")))
                    .map_err(|x| e(&x))
            }
            (Act::Withdraw, Key::StashSlot(i)) => {
                let name = self
                    .acct()
                    .stash
                    .get(*i)
                    .map(Item::label)
                    .unwrap_or_default();
                let r = self.with_account(|c, a| a.withdraw(c, *i))?;
                r.map(|()| ("stash_withdraw", format!("Took {name}")))
                    .map_err(|x| e(&x))
            }
            (Act::DepositSome(n), Key::Bag(i)) => {
                let part = self.character.bag.get(*i).cloned();
                let r = self.with_account(|c, a| a.deposit_some(c, *i, n))?;
                r.map(|()| ("stash_deposit", format!("Stored {}", part_name(part, n))))
                    .map_err(|x| e(&x))
            }
            (Act::WithdrawSome(n), Key::StashSlot(i)) => {
                let part = self.acct().stash.get(*i).cloned();
                let r = self.with_account(|c, a| a.withdraw_some(c, *i, n))?;
                r.map(|()| ("stash_withdraw", format!("Took {}", part_name(part, n))))
                    .map_err(|x| e(&x))
            }
            (Act::DepositKnown, Key::Known) => {
                let moved = self.with_account(|c, a| a.deposit_known(c))?;
                Ok(("stash_deposit", format!("Stored {moved} materials")))
            }
            (Act::DepositCoins(n), Key::CoinsIn) => {
                let moved = self.with_account(|c, a| a.deposit_coins(c, n))?;
                Ok((
                    "stash_deposit",
                    format!("Stored {}", crate::logic::econ::coins(moved)),
                ))
            }
            (Act::WithdrawCoins(n), Key::CoinsOut) => {
                let moved = self.with_account(|c, a| a.withdraw_coins(c, n))?;
                Ok((
                    "stash_withdraw",
                    format!("Took {}", crate::logic::econ::coins(moved)),
                ))
            }
            (Act::Accept, Key::Offer(i)) => {
                let o = self
                    .rpg
                    .econ
                    .station
                    .as_ref()
                    .map(|st| bounties::board(&self.character, world, day, &st.hunts))
                    .and_then(|b| b.get(*i)?.offer().cloned())
                    .ok_or("Can't: no such notice")?;
                bounties::accept(&mut self.character, &o)
                    .map(|()| ("bounty_accept", format!("Accepted: {}", o.goal.describe())))
                    .map_err(|x| e(&x))
            }
            (Act::TurnIn, Key::Active(i)) => match bounties::complete(&mut self.character, *i) {
                Ok(p) => {
                    self.account().compendium.bounties += 1;
                    let skill = crate::logic::skills::skills()
                        .skill(&p.skill)
                        .map_or(p.skill.as_str(), |d| d.name.as_str());
                    let mut msg = format!(
                        "Bounty done! +{} coins, +{} {skill} XP, {}",
                        p.coins,
                        p.xp,
                        p.material.label()
                    );
                    if let Some(up) = &p.level_up {
                        msg.push_str(&format!("  {skill} {}!", up.to));
                        godot_print!("[skills] level up {} {} -> {}", up.skill, up.from, up.to);
                    }
                    Ok(("bounty_complete", msg))
                }
                Err(x) => Err(e(&x)),
            },
            (Act::Abandon, Key::Active(i)) => bounties::abandon(&mut self.character, *i)
                .map(|()| ("bounty_abandon", "Bounty abandoned".to_owned()))
                .map_err(|x| e(&x)),
            (Act::Track, Key::Deed(n)) => self.deeds_track(*n),
            (Act::Unfold, k) => self.charts_unfold(k),
            (Act::UseTitle, Key::Title(id)) => {
                if self.acct().titles.contains(*id) {
                    self.character.econ.title = Some((*id).to_owned());
                    Ok((
                        "title_set",
                        format!("Title: {}", compendium::title_name(id).unwrap_or(id)),
                    ))
                } else {
                    Err("Can't: title not unlocked yet".to_owned())
                }
            }
            (Act::Take, Key::Gift(d)) => crate::logic::gift::take(&mut self.character, *d)
                .map(|t| {
                    godot_print!("[gift] took {} ({d}) in_hand={}", t.name, t.in_hand);
                    // (Else one looks at an empty hand.)
                    let unseen = crate::logic::gift::unseen(&self.character).is_some();
                    let how = " It doesn't show: Hide weapon is on (menu > Wardrobe)";
                    ("gift_take", t.text() + if unseen { how } else { "" })
                })
                .map_err(|x| e(&x)),
            _ => Err(format!("Can't do that here ({screen:?} tab {tab})")),
        }
    }

    // -- rows -----------------------------------------------------------------------------------

    fn station_entries(&self, st: &Station) -> Vec<Entry> {
        let c = &self.character;
        let acct = self.acct();
        let b = balance();
        let item_row = |key: Key, it: &Item, right: String| {
            Entry::new(key, it.label_with_letter(), right)
                .icon(Icon::Item(it.def))
                .color(theme::rarity_color(it.rarity))
        };
        if let Some(p) = challenges::page(st.screen, st.tab) {
            return self.challenges_entries(p, &self.station_board(st));
        }
        let mut out = Vec::new();
        match (st.screen, st.tab) {
            (Screen::Shop, 0) => {
                let staples = shop::staples_for(c);
                for shelf in shop::Shelf::ALL {
                    out.push(Entry::header(shelf.title()));
                    for (it, price) in &staples {
                        if shop::Shelf::of(it.def) == shelf {
                            let row = item_row(Key::Staple(it.def), it, format!("{price}c"));
                            out.push(row.poor(c.coins < *price));
                        }
                    }
                }
                out.push(Entry::header("Today's gear - one each"));
                for (i, it) in shop::gear_stock_for(c, &st.world, st.day)
                    .iter()
                    .enumerate()
                {
                    let sold = shop::is_sold_out(c, st.day, i);
                    let right = if sold {
                        "sold".to_owned()
                    } else {
                        format!("{}c", shop::price_for(c, it))
                    };
                    let mut row = item_row(Key::Gear(i), it, right)
                        .poor(!sold && c.coins < shop::price_for(c, it));
                    if sold {
                        row = row.color(theme::dim());
                    }
                    out.push(row);
                }
            }
            (Screen::Shop, 1) | (Screen::Stash, 0) | (Screen::Forge, 3) => {
                if st.screen == Screen::Stash {
                    out.push(
                        Entry::new(
                            Key::CoinsIn,
                            format!("Coins: carrying {}", c.coins),
                            format!("vault {}", acct.stash_coins),
                        )
                        .color(theme::COL_COIN),
                    );
                    let known = acct.known_materials(c);
                    if !known.is_empty() {
                        let n: u32 = known.iter().map(|(_, n)| u32::from(*n)).sum();
                        out.push(Entry::new(
                            Key::Known,
                            "Materials you already store",
                            format!("{n} to put away"),
                        ));
                    }
                }
                let view = match st.screen {
                    Screen::Stash => Self::list_view(Screen::Stash),
                    _ => Self::bag_order(),
                };
                let rows = c.bag.view(view);
                out.push(Entry::header(format!(
                    "Bag: {}",
                    items_shown(view, rows.len(), c.bag.used())
                )));
                for (i, it) in rows.iter().filter_map(|i| Some((*i, c.bag.get(*i)?))) {
                    if st.screen == Screen::Forge && !is_gear(it) {
                        continue;
                    }
                    let right = match st.screen {
                        Screen::Shop => format!("{}c", shop::sell_price_for(c, it)),
                        Screen::Forge => "salvage".to_owned(),
                        _ => String::new(),
                    };
                    out.push(item_row(Key::Bag(i), it, right));
                }
            }
            (Screen::Shop, 2) => {
                out.push(Entry::header("Sold items (last few)"));
                for (i, s) in c.econ.buyback.iter().enumerate() {
                    let row = item_row(Key::Buyback(i), &s.item, format!("{}c", s.price));
                    out.push(row.poor(c.coins < s.price));
                }
            }
            (Screen::Shop, _) => {
                out.push(Entry::header("Dyes - unlock for all your characters"));
                for d in DYE_CATALOG {
                    if let DyeSource::Shop(p) = d.source {
                        let owned = acct.dyes.contains(d.id);
                        out.push(
                            Entry::new(
                                Key::Dye(d.id),
                                d.name,
                                if owned {
                                    "owned".into()
                                } else {
                                    format!("{p}c")
                                },
                            )
                            .icon(Icon::Swatch(d.rgb))
                            .poor(!owned && c.coins < p)
                            .color(if owned {
                                theme::dim()
                            } else {
                                theme::text()
                            }),
                        );
                    }
                }
                out.push(Entry::header("Looks - appearance only, wear over any gear"));
                for (slot, v) in cosmetics::all_looks() {
                    let owned = c.owns_look(slot, v);
                    let name = item_for_look(slot, v).unwrap_or("?");
                    let mut row = Entry::new(
                        Key::Look(slot, v),
                        format!("{name} look"),
                        if owned {
                            "owned".into()
                        } else {
                            format!("{}c", cosmetics::look_price(slot, v))
                        },
                    )
                    .poor(!owned && c.coins < cosmetics::look_price(slot, v));
                    if let Some(d) = def_for_part(slot, v) {
                        row = row.icon(Icon::Item(d.id));
                    }
                    if owned {
                        row = row.color(theme::dim());
                    }
                    out.push(row);
                }
            }
            (sc @ (Screen::Kitchen | Screen::Still | Screen::Camp), tab) => {
                out = self.prof_station_entries(sc, tab)
            }
            (Screen::Forge, 0) => {
                let mut cat = "";
                for (i, r) in crafting::recipes_at("forge") {
                    if r.cat != cat {
                        cat = &r.cat;
                        out.push(Entry::header(cat.to_owned()));
                    }
                    let ok = crafting::can_craft(c, acct, r).is_ok();
                    let icon = match (&r.out.dye, r.out.item.or(r.out.gear)) {
                        (Some(d), _) => {
                            cosmetics::dye(d).map_or(Icon::None, |d| Icon::Swatch(d.rgb))
                        }
                        (None, Some(def)) => Icon::Item(def),
                        _ => Icon::None,
                    };
                    let right = if !crafting::skill_ok(c, r) {
                        format!("Lv{}", r.level)
                    } else {
                        format!("{}c", crafting::craft_cost(c, r).coins)
                    };
                    out.push(
                        Entry::new(Key::Recipe(i), r.name(), right)
                            .icon(icon)
                            .color(if ok { theme::text() } else { theme::dim() }),
                    );
                }
            }
            (Screen::Forge, tab) => {
                let want = |it: &Item| is_gear(it) && (tab != 2 || !it.affixes.is_empty());
                let right = |it: &Item| {
                    if tab == 1 {
                        if it.upgrades >= b.upgrade.max {
                            "MAX".to_owned()
                        } else {
                            format!("+{}/{}", it.upgrades, b.upgrade.max)
                        }
                    } else {
                        format!("{} affix", it.affixes.len())
                    }
                };
                let worn: Vec<Entry> = c
                    .equipment
                    .iter()
                    .filter(|(_, it)| want(it))
                    .map(|(slot, it)| item_row(Key::Equipped(*slot), it, right(it)))
                    .collect();
                let bag: Vec<Entry> = c
                    .bag
                    .view(Self::bag_order())
                    .into_iter()
                    .filter_map(|i| Some((i, c.bag.get(i)?)))
                    .filter(|(_, it)| want(it))
                    .map(|(i, it)| item_row(Key::Bag(i), it, right(it)))
                    .collect();
                for (title, rows) in [("Equipped", worn), ("Bag", bag)] {
                    if !rows.is_empty() {
                        out.push(Entry::header(title));
                        out.extend(rows);
                    }
                }
                if out.is_empty() {
                    out.push(Entry::header(if tab == 2 {
                        "No gear with affixes (uncommon or better)"
                    } else {
                        "No gear to upgrade"
                    }));
                }
            }
            (Screen::Stash, _) => {
                out.push(
                    Entry::new(
                        Key::CoinsOut,
                        format!("Coins: vault {}", acct.stash_coins),
                        format!("carrying {}", c.coins),
                    )
                    .color(theme::COL_COIN),
                );
                let view = Self::list_view(Screen::Stash);
                let rows = acct.stash.view(view);
                out.push(Entry::header(format!(
                    "{}, shared by all your characters",
                    items_shown(view, rows.len(), acct.stash.used())
                )));
                for (i, it) in rows.iter().filter_map(|i| Some((*i, acct.stash.get(*i)?))) {
                    out.push(item_row(Key::StashSlot(i), it, String::new()));
                }
            }
            (sc @ (Screen::Market | Screen::Chest), tab) => out = self.market_entries(sc, tab),
            (Screen::Board, _) => {
                out.push(Entry::header(
                    "Today's notices (hunts: where you have been)",
                ));
                let notices = bounties::board(c, &st.world, st.day, &st.hunts);
                for (i, n) in notices.iter().enumerate() {
                    let Some(o) = n.offer() else {
                        out.push(
                            Entry::new(Key::NoHunt, "A hunt, once you have been out", "")
                                .color(theme::COL_DIM),
                        );
                        continue;
                    };
                    let taken = bounties::is_taken(c, o);
                    out.push(
                        Entry::new(
                            Key::Offer(i),
                            o.goal.describe(),
                            if taken { "taken" } else { "" },
                        )
                        .color(if taken {
                            theme::dim()
                        } else {
                            theme::text()
                        }),
                    );
                }
                out.push(Entry::header(format!(
                    "Your bounties {}/{}",
                    c.econ.bounties.len(),
                    b.bounties.max_active
                )));
                for (i, a) in c.econ.bounties.iter().enumerate() {
                    let done = a.done(c);
                    out.push(
                        Entry::new(
                            Key::Active(i),
                            a.goal.describe(),
                            if done {
                                "DONE".to_owned()
                            } else {
                                format!("{}/{}", a.current(c), a.goal.target())
                            },
                        )
                        .color(if done {
                            theme::good()
                        } else {
                            theme::text()
                        }),
                    );
                }
            }
            (Screen::Deeds, tab) => return self.deeds_entries(tab),
            (Screen::Charts, tab) => return self.charts_entries(tab),
            (Screen::Compendium, 0) => {
                for (i, m) in MILESTONES.iter().enumerate() {
                    let have = acct.compendium.value(m.metric);
                    let done = acct.milestones.contains(m.id);
                    out.push(
                        Entry::new(
                            Key::Milestone(i),
                            format!("{} {}", m.metric.name(), m.target()),
                            if done {
                                "done".to_owned()
                            } else {
                                format!("{}/{}", have.min(m.target()), m.target())
                            },
                        )
                        .color(if done {
                            theme::good()
                        } else {
                            theme::text()
                        }),
                    );
                }
            }
            (Screen::Compendium, 1) => {
                out.push(Entry::header(format!(
                    "Items found {}/{}",
                    acct.compendium.items.len(),
                    ITEM_DB.len()
                )));
                for d in ITEM_DB {
                    let seen = acct.compendium.items.contains(&d.id);
                    out.push(if seen {
                        Entry::new(Key::ItemDef(d.id), d.name, kind_tag(d.kind))
                            .icon(Icon::Item(d.id))
                    } else {
                        Entry::new(Key::ItemDef(d.id), "???", kind_tag(d.kind)).color(theme::dim())
                    });
                }
            }
            (Screen::Compendium, 2) => {
                let looks = cosmetics::all_looks();
                out.push(Entry::header(format!(
                    "Gear looks {}/{}",
                    acct.compendium.looks.len(),
                    looks.len()
                )));
                for (slot, v) in looks {
                    let seen = acct.compendium.looks.contains(&(slot, v));
                    let name = item_for_look(slot, v).unwrap_or("?");
                    let mut row = Entry::new(
                        Key::Look(slot, v),
                        if seen { name } else { "???" },
                        slot.as_str(),
                    );
                    if seen && let Some(d) = def_for_part(slot, v) {
                        row = row.icon(Icon::Item(d.id));
                    } else if !seen {
                        row = row.color(theme::dim());
                    }
                    out.push(row);
                }
                let usable = cosmetics::usable_dye_colours(&acct.dyes).len();
                out.push(Entry::header(format!(
                    "Dyes {usable}/{}",
                    compendium::dye_total()
                )));
                for d in DYE_CATALOG {
                    let owned = d.source == DyeSource::Free || acct.dyes.contains(d.id);
                    out.push(if owned {
                        Entry::new(Key::Dye(d.id), d.name, dye_source(d.source))
                            .icon(Icon::Swatch(d.rgb))
                    } else {
                        Entry::new(Key::Dye(d.id), "???", dye_source(d.source)).color(theme::dim())
                    });
                }
            }
            (Screen::Compendium, 3) => {
                out.push(Entry::header(format!(
                    "Zones found {}/{}",
                    acct.compendium.zones.len(),
                    st.zones.len()
                )));
                for (id, name) in &st.zones {
                    let seen = acct.compendium.zones.contains(id);
                    out.push(
                        Entry::new(
                            Key::Zone(id.clone()),
                            if seen { name.as_str() } else { "???" },
                            format!("Lv{}", crate::logic::dusk::foe_level(id)),
                        )
                        .color(if seen {
                            theme::text()
                        } else {
                            theme::dim()
                        }),
                    );
                }
            }
            (Screen::Compendium, 4) => {
                // Recipes found by notes or experiments (known-from-the-start ones aren't
                // discoveries), grouped by the skill that makes them.
                let found: Vec<_> = recipes()
                    .iter()
                    .enumerate()
                    .filter(|(_, r)| r.discover != crafting::Discover::Known)
                    .collect();
                let n = found
                    .iter()
                    .filter(|(_, r)| acct.compendium.recipes.contains(&r.id))
                    .count();
                out.push(Entry::header(format!(
                    "Recipes discovered {n}/{}",
                    found.len()
                )));
                let mut skill = "";
                for (i, r) in found {
                    if r.skill != skill {
                        skill = &r.skill;
                        let name = crate::logic::skills::skills()
                            .skill(skill)
                            .map_or(skill.to_owned(), |d| d.name.clone());
                        out.push(Entry::header(name));
                    }
                    let seen = acct.compendium.recipes.contains(&r.id);
                    let how = match r.discover {
                        crafting::Discover::Note => "note",
                        _ => "experiment",
                    };
                    out.push(if seen {
                        Entry::new(Key::Recipe(i), r.name(), format!("Lv{}", r.level))
                    } else {
                        Entry::new(Key::Recipe(i), "???", how).color(theme::dim())
                    });
                }
            }
            (Screen::Compendium, 6) => {
                for (i, (act, list)) in view::by_act().into_iter().enumerate() {
                    if i == 0 {
                        out.push(Entry::header(format!(
                            "Companions met {}/{}",
                            bond::met(acct),
                            catalog().companions.len()
                        )));
                    }
                    let home = list.first().map_or(String::new(), |e| view::home(act, e));
                    out.push(Entry::header(home));
                    for e in list {
                        let key = Key::Companion(e.num);
                        out.push(if extra_unlocked(acct, Extra::Companion, e) {
                            let b = bond::record(acct, e.num);
                            Entry::new(
                                key,
                                view::title(&b.name, &e.name),
                                format!("bond {}", b.level()),
                            )
                            .icon(Icon::Companion(e.num, Some(b.colour)))
                        } else {
                            Entry::new(key, view::UNKNOWN, "not met")
                                .icon(Icon::Companion(e.num, None))
                                .color(theme::dim())
                        });
                    }
                }
            }
            (Screen::Challenges, _) => {}
            (Screen::Compendium, super::bestiary::TAB) => self.bestiary_entries(&mut out),
            (Screen::Compendium, 8) => self.named_gear_entries(&mut out),
            (Screen::Rack, _) => {
                let mut over = None;
                for d in crate::logic::gift::rack() {
                    let Some(class) = d.weapon_class() else {
                        continue;
                    };
                    let (_, kind) = crate::logic::gift::section(class);
                    if over != Some(kind) {
                        over = Some(kind);
                        out.push(Entry::header(match kind {
                            "Magic" => "Magic - casts, and costs no kindle",
                            "Ranged" => "Ranged - shoots, arrows and all included",
                            _ => "Melee - swings",
                        }));
                    }
                    let row =
                        Entry::new(Key::Gift(d.id), d.name, crate::logic::gift::trains(class));
                    out.push(row.icon(Icon::Item(d.id)));
                }
            }
            (Screen::Dusk, _) => self.dusk_entries(&mut out),
            (Screen::Compendium, _) => {
                out.push(Entry::header("Titles - shown on your character sheet"));
                for (id, text) in TITLES {
                    let have = acct.titles.contains(*id);
                    let active = c.econ.title.as_deref() == Some(*id);
                    out.push(
                        Entry::new(
                            Key::Title(id),
                            if have { *text } else { "???" },
                            if active { "active" } else { "" },
                        )
                        .color(if active {
                            theme::COL_ACCENT
                        } else if have {
                            theme::text()
                        } else {
                            theme::dim()
                        }),
                    );
                }
            }
        }
        out
    }

    // -- details --------------------------------------------------------------------------------

    fn station_hint(&self) -> Vec<(String, Color)> {
        let Some(st) = &self.rpg.econ.station else {
            return Vec::new();
        };
        let keys = [
            dim_line(String::new()),
            dim_line(crate::nodes::prefs::menu_hint(false)),
        ];
        if Self::is_bestiary(st.screen, st.tab) {
            let mut out = self.bestiary_hint();
            out.extend(keys);
            return out;
        }
        if let SFocus::List(n) = st.focus {
            let by = n.checked_sub(1).and_then(|i| SortBy::ALL.get(i));
            let help = list_button_help(Self::list_view(st.screen), by.copied());
            return [dim_line(help)].into_iter().chain(keys).collect();
        }
        if let Some(p) = challenges::page(st.screen, st.tab) {
            let mut out = self.challenges_hint(p);
            out.extend(keys);
            return out;
        }
        let text = match st.screen {
            Screen::Shop => {
                "Pell's wares change every day.\nFriends in your world see the same stock."
            }
            Screen::Forge => {
                "Craft from materials, upgrade gear (+1 item level each),\nreroll an affix, or salvage gear into materials."
            }
            Screen::Stash => "Everything here is shared by all of your characters.",
            Screen::Board => "New notices every day. Defeats by your party count.",
            sc @ (Screen::Market | Screen::Chest) => return self.market_hint(sc, st.tab),
            Screen::Compendium => {
                "Everything you've found, across all your characters.\nMilestones grant dyes, titles and coins."
            }
            Screen::Challenges => "",
            Screen::Deeds => {
                let mut out = self.deeds_hint();
                out.extend(keys);
                return out;
            }
            Screen::Charts => {
                let mut out = self.charts_hint(st.tab);
                out.extend(keys);
                return out;
            }
            Screen::Dusk => {
                "Whoever made a world decides how dark it is.\nEveryone in it is told when that changes."
            }
            Screen::Rack => {
                let more = crate::logic::gift::unseen(&self.character);
                let mut out = vec![dim_line(
                    "One is yours, for nothing.\nPell sells every kind if you want another later."
                        .into(),
                )];
                out.extend(more.map(|t| (t.to_owned(), theme::COL_ACCENT)));
                out.extend(keys);
                return out;
            }
            Screen::Kitchen | Screen::Still | Screen::Camp => {
                return self.prof_station_hint(st.screen);
            }
        };
        let mut out = vec![dim_line(text.to_owned())];
        out.extend(keys);
        out
    }

    pub(super) fn item_lines(&self, it: &Item) -> Vec<(String, Color)> {
        let c = &self.character;
        let worn = it
            .def()
            .and_then(|d| d.equip_slot())
            .and_then(|s| c.equipment.get(&s))
            .filter(|w| *w != it);
        let mut out: Vec<(String, Color)> =
            tooltip_with(it, worn, c.combat_level(), Some(&c.named_worn()))
                .into_iter()
                .map(|(t, tone)| (t, theme::tone_color(tone)))
                .collect();
        // Once discovered: where it comes from (nodes, enemies, stations, the merchant).
        if self.acct().compendium.items.contains(&it.def) {
            let src = crate::logic::prof::find::sources(it.def);
            if !src.is_empty() {
                out.push(("Where to find:".to_owned(), theme::dim()));
                out.extend(src.into_iter().map(|l| (format!("  {l}"), theme::dim())));
            }
        }
        out
    }

    pub(super) fn cost_lines(&self, cost: &Cost) -> Vec<(String, Color)> {
        let c = &self.character;
        let mut out = Vec::new();
        if cost.coins > 0 {
            out.push((
                format!("Coins {} (you have {})", cost.coins, c.coins),
                if c.coins >= cost.coins {
                    theme::good()
                } else {
                    theme::bad()
                },
            ));
        }
        for (d, n) in &cost.items {
            let (have, stash) = self.in_bag_and_stash(*d);
            let more = if have < u32::from(*n) && stash > 0 {
                format!(" ({stash} in your stash)")
            } else {
                String::new()
            };
            out.push((
                format!("{} {}/{}{more}", item_name(*d), have, n),
                if have >= u32::from(*n) {
                    theme::good()
                } else {
                    theme::bad()
                },
            ));
        }
        out
    }

    fn station_details(&self, key: &Key) -> Vec<(String, Color)> {
        let Some(st) = &self.rpg.econ.station else {
            return Vec::new();
        };
        let c = &self.character;
        let acct = self.acct();
        let dim = |s: String| (s, theme::dim());
        let norm = |s: String| (s, theme::text());
        let mut out = Vec::new();
        if st.screen.is_market() {
            return self.market_details(st.screen, st.tab, key);
        }
        match key {
            Key::Header => return self.station_hint(),
            Key::Staple(d) => {
                let it = Item::new(*d, 1);
                out = self.item_lines(&it);
                training_line(*d, &mut out);
                out.push(price_line(shop::price_for(c, &it), c.coins, " each"));
                out.push(dim(format!("You have {}", c.bag.count_of(*d))));
            }
            Key::Gear(i) => {
                if let Some(it) = shop::gear_stock_for(c, &st.world, st.day).get(*i) {
                    out = self.item_lines(it);
                    out.push(price_line(shop::price_for(c, it), c.coins, ""));
                    if shop::is_sold_out(c, st.day, *i) {
                        out.push(("Sold out until tomorrow".into(), theme::bad()));
                    }
                }
            }
            Key::Bag(i) | Key::StashSlot(i) => {
                let it = match key {
                    Key::Bag(_) => c.bag.get(*i),
                    _ => acct.stash.get(*i),
                };
                if let Some(it) = it {
                    out = self.item_lines(it);
                    match (st.screen, st.tab) {
                        (Screen::Shop, _) => out.push(norm(format!(
                            "Sells for {}",
                            crate::logic::econ::coins(shop::sell_price_for(c, it))
                        ))),
                        (Screen::Forge, 1) => out.extend(self.upgrade_lines(it)),
                        (Screen::Forge, 2) => out.extend(self.reroll_lines(it)),
                        (Screen::Forge, 3) => {
                            out.push(norm("Salvage yields:".into()));
                            for (d, n) in crafting::salvage_yield_for(c, it).unwrap_or_default() {
                                out.push(norm(format!("  {} x{n}", item_name(d))));
                            }
                        }
                        _ => {}
                    }
                }
            }
            Key::Equipped(s) => {
                if let Some(it) = c.equipment.get(s) {
                    out = self.item_lines(it);
                    if st.tab == 1 {
                        out.extend(self.upgrade_lines(it));
                    } else {
                        out.extend(self.reroll_lines(it));
                    }
                }
            }
            Key::Buyback(i) => {
                if let Some(s) = c.econ.buyback.get(*i) {
                    out = self.item_lines(&s.item);
                    out.push(norm(format!(
                        "Buy back for {}",
                        crate::logic::econ::coins(s.price)
                    )));
                }
            }
            Key::Dye(id) => {
                if let Some(d) = cosmetics::dye(id) {
                    let owned = d.source == DyeSource::Free || acct.dyes.contains(d.id);
                    out.push((
                        format!(
                            "{} dye",
                            if owned || st.screen == Screen::Shop {
                                d.name
                            } else {
                                "???"
                            }
                        ),
                        crate::nodes::color(d.rgb),
                    ));
                    out.push(dim("Colours hair, clothes and gear in the wardrobe.".into()));
                    out.push(dim(format!("How to get it: {}", dye_source(d.source))));
                    if let DyeSource::Shop(p) = d.source
                        && !owned
                    {
                        out.push(norm(format!("Price {p} coins (you have {})", c.coins)));
                    }
                    out.push(if owned {
                        ("Unlocked".into(), theme::good())
                    } else {
                        ("Locked".into(), theme::bad())
                    });
                }
            }
            Key::Look(slot, v) => {
                let name = item_for_look(*slot, *v).unwrap_or("?");
                let owned = c.owns_look(*slot, *v);
                let seen = acct.compendium.looks.contains(&(*slot, *v));
                if st.screen == Screen::Compendium && !seen {
                    out.push(dim("Not yet found".into()));
                } else {
                    out.push(norm(format!("{name} look ({})", slot.as_str())));
                    out.push(dim(
                        "Appearance only: show it in the wardrobe over any gear.".into(),
                    ));
                    if !owned {
                        out.push(norm(format!(
                            "Price {} coins (you have {})",
                            cosmetics::look_price(*slot, *v),
                            c.coins
                        )));
                    } else {
                        out.push(("Unlocked".into(), theme::good()));
                    }
                }
            }
            Key::Recipe(i) if st.screen == Screen::Compendium => {
                if let Some(r) = recipes().get(*i) {
                    if acct.compendium.recipes.contains(&r.id) {
                        out.push((r.name(), theme::COL_ACCENT));
                        out.push(dim(crate::nodes::game::prof_station::requirement_text(r)));
                        out.push(("Discovered".into(), theme::good()));
                    } else {
                        out.push(dim("Not yet discovered".into()));
                        out.push(dim(crate::nodes::game::prof_station::requirement_text(r)));
                        out.push(dim(match r.discover {
                            crafting::Discover::Note => {
                                "Taught by a recipe note (enemy drops, the merchant).".into()
                            }
                            _ => "Found by experimenting at its station with one of each \
                                  ingredient in your bag."
                                .into(),
                        }));
                    }
                }
            }
            Key::Recipe(i)
                if st.screen.is_prof()
                    && recipes()
                        .get(*i)
                        .is_some_and(|r| !crafting::is_known(acct, r)) =>
            {
                if let Some(r) = recipes().get(*i) {
                    out.push(("Undiscovered recipe".into(), theme::COL_ACCENT));
                    out.push((
                        crate::nodes::game::prof_station::requirement_text(r),
                        theme::dim(),
                    ));
                    out.extend(self.prof_recipe_extra(r));
                }
            }
            Key::Recipe(i) => {
                if let Some(r) = recipes().get(*i) {
                    out.push((r.name(), theme::COL_ACCENT));
                    if let Some(g) = r.out.gear {
                        let mut it = Item::new(g, 1);
                        let own = c.combat_level();
                        it.ilvl = item_def(g).map_or(own, |d| d.made_at(own));
                        it.rarity = r.out.rarity.unwrap_or(Rarity::Common);
                        let lines = self.item_lines(&it);
                        out.extend(lines.into_iter().skip(1));
                        out.push(dim(if it.ilvl > own {
                            format!("Made at item level {}, random affixes.", it.ilvl)
                        } else {
                            "Made at your level, random affixes.".into()
                        }));
                    } else if let Some(d) = r.out.item {
                        out.extend(self.item_lines(&Item::new(d, 1)).into_iter().skip(1));
                    } else if let Some(what) = r.out.unlocks() {
                        out.push(dim(what.into()));
                    }
                    out.push((
                        crate::nodes::game::prof_station::requirement_text(r),
                        if crafting::skill_ok(c, r) {
                            theme::dim()
                        } else {
                            theme::bad()
                        },
                    ));
                    out.push(norm("Needs:".into()));
                    out.extend(self.cost_lines(&crafting::craft_cost(c, r)));
                    if let Err(crafting::ForgeError::AlreadyOwned) = crafting::can_craft(c, acct, r)
                    {
                        out.push(("Already unlocked".into(), theme::good()));
                    }
                    if st.screen.is_prof() {
                        out.extend(self.prof_recipe_extra(r));
                    }
                }
            }
            Key::Gift(d) => {
                out = self.item_lines(&Item::new(*d, 1));
                training_line(*d, &mut out);
                if let Some(class) = item_def(*d).and_then(|d| d.weapon_class()) {
                    let kind = crate::logic::gift::section(class).1.to_lowercase();
                    let skill = crate::logic::gift::trains(class);
                    out.insert(2, norm(format!("Trains {skill}, a {kind} skill")));
                }
                // (Before anything else: the box may be too small for the last line.)
                if let Some(t) = crate::logic::gift::unseen(&self.character) {
                    out.insert(1.min(out.len()), (t.to_owned(), theme::COL_ACCENT));
                }
            }
            Key::Experiment => out = self.prof_experiment_lines(),
            Key::Challenge(..) | Key::Also(_) | Key::Glint(_) => {
                out = self.challenges_details(key, &self.station_board(st));
            }
            Key::Known => {
                out.push(norm("Goes on the stacks in the stash:".into()));
                for (i, n) in acct.known_materials(c) {
                    if let Some(it) = c.bag.get(i) {
                        out.push(norm(format!("  {} x{n}", it.display_name())));
                    }
                }
            }
            Key::CoinsIn | Key::CoinsOut => {
                out.push(norm(format!(
                    "Carrying {}",
                    crate::logic::econ::coins(c.coins)
                )));
                out.push(norm(format!(
                    "In the vault {}",
                    crate::logic::econ::coins(acct.stash_coins)
                )));
                out.push(dim("Vault coins are safe from death drops and".into()));
                out.push(dim("shared by all your characters.".into()));
            }
            Key::Offer(i) => {
                let notices = bounties::board(c, &st.world, st.day, &st.hunts);
                if let Some(o) = notices.get(*i).and_then(bounties::Notice::offer) {
                    out.push((o.goal.describe(), theme::COL_ACCENT));
                    out.extend(self.bounty_reward_lines(o.material));
                    if bounties::is_taken(c, o) {
                        out.push(dim("Already taken today.".into()));
                    }
                    if matches!(o.goal, Goal::Collect { .. }) {
                        out.push(dim("The items are taken when you turn it in.".into()));
                    }
                    if let Goal::Defeat { kind, .. } = &o.goal {
                        out.push(dim(prey_line(st, kind)));
                        out.push(dim("Resting brings fallen foes back.".into()));
                    }
                }
            }
            Key::NoHunt => {
                out.push(("No hunt for you yet".into(), theme::COL_ACCENT));
                out.push(norm(
                    "Hunts are posted for the foes of places you have been.".into(),
                ));
                out.push(dim(
                    "Take a road out of town, see what lives there, and look again.".into(),
                ));
            }
            Key::Active(i) => {
                if let Some(a) = c.econ.bounties.get(*i) {
                    out.push((a.goal.describe(), theme::COL_ACCENT));
                    out.push(norm(format!(
                        "Progress {}/{}",
                        a.current(c),
                        a.goal.target()
                    )));
                    if let Goal::Defeat { kind, .. } = &a.goal {
                        out.push(dim(prey_line(st, kind)));
                        out.push(dim("Resting brings fallen foes back.".into()));
                    }
                    out.extend(self.bounty_reward_lines(a.material));
                }
            }
            Key::Milestone(i) => {
                if let Some(m) = MILESTONES.get(*i) {
                    let have = acct.compendium.value(m.metric);
                    out.push((
                        format!("{} {}", m.metric.name(), m.target()),
                        theme::COL_ACCENT,
                    ));
                    out.push(norm(format!(
                        "Progress {}/{}",
                        have.min(m.target()),
                        m.target()
                    )));
                    out.push(norm(format!("Reward: {}", m.reward.describe())));
                    out.push(if acct.milestones.contains(m.id) {
                        ("Claimed".into(), theme::good())
                    } else {
                        dim("Claimed automatically when reached.".into())
                    });
                }
            }
            Key::ItemDef(d) => {
                if acct.compendium.items.contains(d) {
                    out = self.item_lines(&Item::new(*d, 1));
                } else {
                    out.push(dim("Not yet found".into()));
                }
            }
            Key::Foe(i) => out = self.bestiary_lines(*i, st.sel.is_some()),
            Key::Zone(id) => {
                let seen = acct.compendium.zones.contains(id);
                let name = st
                    .zones
                    .iter()
                    .find(|(z, _)| z == id)
                    .map(|(_, n)| n.as_str());
                if seen {
                    out.push((name.unwrap_or(id).to_owned(), theme::COL_ACCENT));
                    out.push(norm(format!(
                        "Zone level {}",
                        crate::logic::dusk::foe_level(id)
                    )));
                } else {
                    out.push(dim("Not yet found".into()));
                }
            }
            Key::Companion(n) => {
                if let Some(e) = catalog().extra(Extra::Companion, *n) {
                    if extra_unlocked(acct, Extra::Companion, e) {
                        let b = bond::record(acct, *n);
                        out.push((view::title(&b.name, &e.name), theme::COL_ACCENT));
                        out.push(dim(view::home(e.act, e)));
                        out.push(norm(e.blurb.clone()));
                        out.push(dim(format!("Where to look: {}.", e.hint)));
                        if let Some(p) = e.perk {
                            out.push(norm(format!("{}: {}", p.name(), p.text())));
                        }
                        out.push(dim(format!("Bond {} of {}", b.level(), bond::MAX_LEVEL)));
                    } else {
                        out.push(dim("Not met yet".into()));
                        out.push(dim(view::home(e.act, e)));
                        out.push(norm(format!("Where to look: {}.", e.hint)));
                    }
                }
            }
            Key::NamedGear(id) => out = self.named_gear_lines(*id),
            Key::Dusk(n) => out = self.dusk_lines(*n),
            Key::Deed(n) => out = self.deeds_details(*n),
            k @ (Key::Chart(_) | Key::Scraps | Key::Buried(_)) => out = self.charts_details(k),
            Key::Title(id) => {
                let have = acct.titles.contains(*id);
                let how = MILESTONES
                    .iter()
                    .find(|m| m.reward == compendium::Reward::Title(id))
                    .map(|m| format!("{} {}", m.metric.name(), m.target()))
                    .or_else(|| crate::logic::minis::title_from(id))
                    .or_else(|| crate::logic::giant::title_from(id))
                    .or_else(|| crate::logic::haul::title_from(id));
                if have {
                    out.push((
                        compendium::title_name(id).unwrap_or(id).to_owned(),
                        theme::COL_ACCENT,
                    ));
                    out.push(dim("Shown on your character sheet.".into()));
                } else {
                    out.push(dim("Locked".into()));
                }
                if let Some(h) = how {
                    out.push(dim(format!("Earned by: {h}")));
                }
                if let Some((d, i)) = deeds::source_of(deeds::Gift::Title(id)) {
                    out.push(dim(format!("Earned by: {}", deeds::source_text(d, i))));
                }
                if shelf::TITLES.iter().any(|(t, _)| t == id) {
                    out.push(dim("On the glint shelf (Challenges).".into()));
                }
            }
            // (The market's, above.)
            Key::Good(_)
            | Key::Listing(_)
            | Key::Till
            | Key::Sale(_)
            | Key::Held(_)
            | Key::Line(_) => {}
        }
        out
    }

    fn upgrade_lines(&self, it: &Item) -> Vec<(String, Color)> {
        match crafting::upgrade_cost_for(&self.character, it) {
            Some(cost) => {
                let mut v = vec![(
                    format!(
                        "Upgrade to +{}: item level {} -> {}",
                        it.upgrades + 1,
                        it.ilvl,
                        it.ilvl + 1
                    ),
                    theme::COL_ACCENT,
                )];
                v.extend(self.cost_lines(&cost));
                v
            }
            None => vec![("Fully upgraded".into(), theme::good())],
        }
    }

    fn reroll_lines(&self, it: &Item) -> Vec<(String, Color)> {
        match crafting::reroll_cost_for(&self.character, it) {
            Some(cost) => {
                let mut v = vec![(
                    "Reroll one affix into a new stat:".to_owned(),
                    theme::COL_ACCENT,
                )];
                v.extend(self.cost_lines(&cost));
                v
            }
            None => vec![("No affixes to reroll".into(), theme::dim())],
        }
    }

    /// Skill XP for a finished station action (`event` = its UI event).
    fn skills_station(&mut self, event: &str, coins_before: u32, ilvl: u16) {
        use crate::logic::skills::{skills, xp::ids};
        let x = skills().xp.clone();
        let spent = coins_before.saturating_sub(self.character.coins) as f32;
        let earned = self.character.coins.saturating_sub(coins_before) as f32;
        let _ = earned;
        match event {
            "shop_buy" | "shop_unlock" => {
                let xp = shop::buy_xp(spent as u32, x.coins_spent_per_xp);
                // Remembered with the purchase: selling it back owes this XP back.
                if let Some(it) = self.rpg.econ.bought.take() {
                    shop::record_purchase(&mut self.character, it, xp);
                }
                self.haggle_xp(xp);
            }
            // Buying back undoes a sale: no XP (the sale's XP is owed back, `haggle_debt`).
            "shop_buyback" => {}
            "shop_sell" => {
                let xp = std::mem::take(&mut self.rpg.econ.sale_xp);
                self.haggle_xp(xp);
            }
            "forge_craft" => self.skills_flat_now(ids::ANVILWORK, x.craft),
            "forge_upgrade" => self.skills_flat_now(
                ids::ANVILWORK,
                x.upgrade_base + x.upgrade_per_ilvl * f32::from(ilvl),
            ),
            "forge_reroll" => self.skills_flat_now(ids::ANVILWORK, x.reroll),
            "forge_salvage" => self.skills_flat_now(ids::ANVILWORK, x.salvage),
            _ => {}
        }
    }

    /// Haggling XP from trading, after paying back what bought-back sales owe.
    fn haggle_xp(&mut self, xp: u32) {
        let debt = &mut self.character.econ.haggle_debt;
        let paid = xp.min(*debt);
        *debt -= paid;
        if xp > paid {
            self.skills_grant_now(crate::logic::skills::xp::ids::HAGGLING, xp - paid);
        }
    }

    pub(super) fn bounty_reward_lines(&self, mat: (DefId, u16)) -> Vec<(String, Color)> {
        let (coins, xp) = balance().bounty_reward(self.character.combat_level());
        vec![
            ("Reward:".to_owned(), theme::text()),
            (
                format!("  {}", crate::logic::econ::coins(coins)),
                theme::COL_COIN,
            ),
            (format!("  {xp} skill XP"), theme::COL_XP),
            (format!("  {} x{}", item_name(mat.0), mat.1), theme::text()),
        ]
    }

    // -- the challenge pages ----------------------------------------------------------------------

    /// The notices this character finds on the Bounty Board today, a hunt with where its prey
    /// lives.
    fn station_board(&self, st: &Station) -> Vec<(bounties::Notice, Option<String>)> {
        let all = bounties::board(&self.character, &st.world, self.station_day(), &st.hunts);
        let prey = |n: &bounties::Notice| match &n.offer()?.goal {
            Goal::Defeat { kind, .. } => Some(prey_line(st, kind)),
            _ => None,
        };
        all.into_iter().map(|n| (n.clone(), prey(&n))).collect()
    }

    /// What the open challenge page shows now, if one is open.
    pub(super) fn station_page_rows(&self) -> Option<Vec<Entry>> {
        let st = self.rpg.econ.station.as_ref()?;
        let page = challenges::page(st.screen, st.tab)?;
        Some(self.challenges_entries(page, &self.station_board(st)))
    }

    /// Shows rows (and a `purse`) that may have changed since they were built. While they are the
    /// same rows, what they say is written in place: whatever has the focus, is held down or
    /// scrolled to stays so. Other rows rebuild the screen, with the same thing in focus. True if
    /// anything changed but section titles and the purse.
    pub(super) fn station_update(&mut self, rows: Vec<Entry>, purse: &str) -> bool {
        let day = self.station_day();
        let Some(st) = &mut self.rpg.econ.station else {
            return false;
        };
        let write = |l: &mut Gd<Label>, text: &str| {
            if l.get_text() != text {
                l.set_text(text);
            }
        };
        if let Some(l) = &mut st.purse {
            write(l, purse);
        }
        // (Rows with and without words at the right end are built differently.)
        let shape = |e: &Entry| (e.key.clone(), e.right.is_empty());
        if rows.iter().map(shape).eq(st.entries.iter().map(shape)) {
            for (i, l) in &mut st.headers {
                if let Some(e) = rows.get(*i) {
                    write(l, &e.label);
                }
            }
            let mut changed = false;
            for (i, (e, old)) in rows.iter().zip(&st.entries).enumerate() {
                let what = |e: &Entry| (e.label.clone(), e.right.clone(), e.poor, e.color);
                if e.key == Key::Header || what(e) == what(old) {
                    continue;
                }
                changed = true;
                let b = st.widgets.get(&SFocus::Entry(i)).cloned();
                if let Some(mut b) = b.and_then(|b| b.try_cast::<Button>().ok()) {
                    b.set_text(&e.label);
                    crate::nodes::speech::value(&mut b, &right_said(e));
                    if st.sel != Some(i) {
                        b.add_theme_color_override("font_color", e.color);
                    }
                }
                if let Some(r) = st.rights.get_mut(&i) {
                    r.set_text(&e.right);
                    right_color(r, e.poor);
                }
            }
            st.entries = rows;
            return changed;
        }
        // The player may be on a tab, Close or a button, which nothing else keeps note of. (A row
        // under the mouse is in `focus` without having the keyboard's.)
        let on = st.widgets.iter().find(|(f, w)| {
            !matches!(f, SFocus::Entry(_)) && w.is_instance_valid() && w.has_focus()
        });
        if let Some((f, _)) = on {
            st.focus = *f;
        }
        let find = |i: usize| {
            let key = &st.entries.get(i)?.key;
            rows.iter().position(|e| e.key == *key)
        };
        let sel = st.sel.and_then(find);
        if let SFocus::Entry(i) = st.focus {
            st.focus = SFocus::Entry(find(i).unwrap_or(0));
        }
        if st.sel.is_some() && sel.is_none() {
            st.focus = SFocus::Entry(0);
            st.confirm = false;
        }
        st.sel = sel;
        // (The board's own tab too, when the day has turned.)
        st.day = day;
        self.station_rebuild();
        true
    }

    /// The details of the row that is chosen or in focus.
    pub(super) fn station_live_details(&self) -> Vec<(String, Color)> {
        let Some(st) = &self.rpg.econ.station else {
            return Vec::new();
        };
        let at = st.sel.or(match st.focus {
            SFocus::Entry(i) => Some(i),
            _ => None,
        });
        match at.and_then(|i| st.entries.get(i)) {
            Some(e) => self.station_details(&e.key),
            None => self.station_hint(),
        }
    }

    pub(super) fn station_write_details(&mut self, lines: &[(String, Color)]) {
        let st = self.rpg.econ.station.as_mut();
        if let Some(rt) = st.and_then(|st| st.details.as_mut()) {
            write_lines(rt, lines);
        }
    }

    // -- building -------------------------------------------------------------------------------

    /// The button of row `i`, noted in `widgets` and `rights`.
    fn station_row(
        &self,
        entries: &[Entry],
        i: usize,
        sel: Option<usize>,
        widgets: &mut HashMap<SFocus, Gd<Control>>,
        rights: &mut HashMap<usize, Gd<Label>>,
    ) -> Gd<Control> {
        let gd = self.to_gd();
        let e = &entries[i];
        let mut b = Button::new_alloc();
        b.set_text(&e.label);
        b.set_custom_minimum_size(Vector2::new(LIST_W - 14.0, ROW_H));
        b.set_text_alignment(godot::global::HorizontalAlignment::LEFT);
        b.set_text_overrun_behavior(OverrunBehavior::TRIM_ELLIPSIS);
        b.set_clip_text(true);
        theme::set_row(&mut b, sel == Some(i));
        if sel != Some(i) {
            b.add_theme_color_override("font_color", e.color);
        }
        let icon = match &e.icon {
            Icon::Item(d) => theme::item_icon(*d),
            Icon::Swatch(c) => swatch(*c),
            Icon::Picture(t) => Some(t.clone()),
            Icon::Companion(n, c) => {
                if let Some(c) = c {
                    Companion::frame_icon(*n, *c, Row::Idle, 0).map(|t| t.upcast())
                } else {
                    for k in ["normal", "hover", "pressed", "focus", "hover_pressed"] {
                        b.add_theme_color_override(
                            &format!("icon_{k}_color"),
                            theme::COL_IRON_DARK,
                        );
                    }
                    Companion::shape_icon(*n).map(|t| t.upcast())
                }
            }
            Icon::None => None,
        };
        if let Some(icon) = icon {
            b.set_button_icon(&icon);
            if matches!(e.icon, Icon::Picture(_)) {
                // (Rows stay one height; the details show it large.)
                b.add_theme_constant_override("icon_max_width", 16);
            }
        }
        crate::nodes::speech::value(&mut b, &right_said(e));
        if !e.right.is_empty() {
            let mut r = label(&e.right, "DimLabel");
            right_color(&mut r, e.poor);
            r.set_horizontal_alignment(godot::global::HorizontalAlignment::RIGHT);
            r.set_vertical_alignment(godot::global::VerticalAlignment::CENTER);
            r.set_anchors_preset(LayoutPreset::FULL_RECT);
            r.set_offset(godot::builtin::Side::RIGHT, -6.0);
            r.set_mouse_filter(MouseFilter::IGNORE);
            b.add_child(&r);
            rights.insert(i, r);
        }
        b.signals()
            .pressed()
            .connect_other(&gd, move |g: &mut Self| g.station_select(i));
        let f = SFocus::Entry(i);
        b.signals()
            .focus_entered()
            .connect_other(&gd, move |g: &mut Self| g.station_hover(f));
        b.signals()
            .mouse_entered()
            .connect_other(&gd, move |g: &mut Self| g.station_hover(f));
        widgets.insert(f, b.clone().upcast());
        b.upcast()
    }

    pub(super) fn station_rebuild(&mut self) {
        let Some(mut st) = self.rpg.econ.station.take() else {
            return;
        };
        let scroll = st.scroll.take();
        if let Some((l, _)) = st.long.take() {
            st.scrolled = l.scrolled();
        } else if let Some(s) = scroll {
            st.scrolled = s.get_v_scroll();
        }
        if let Some(mut r) = st.root.take() {
            r.queue_free();
        }
        st.widgets.clear();
        st.headers.clear();
        st.rights.clear();
        st.purse = None;
        st.details = None;
        st.picture = None;
        st.stage = None;
        st.frames = 0;
        // (The row of known materials, above them all, comes and goes.)
        let known = |v: &[Entry]| usize::from(v.iter().take(3).any(|e| e.key == Key::Known));
        let before = known(&st.entries);
        st.entries = self.station_entries(&st);
        if let (Some(key), SFocus::Entry(i)) = (st.follow.take(), st.focus) {
            let left = st.entries.iter().position(|e| e.key == key);
            let up = (i + known(&st.entries)).saturating_sub(before);
            st.focus = SFocus::Entry(left.unwrap_or(up));
        }
        // The selection may have moved (item sold, list changed).
        if st
            .sel
            .is_some_and(|i| st.entries.get(i).is_none_or(|e| e.key == Key::Header))
        {
            st.sel = None;
        }
        // Temporarily put it back so the action list can read the screen/tab.
        let sel_key = st
            .sel
            .and_then(|i| st.entries.get(i))
            .map(|e| e.key.clone());
        let screen = st.screen;
        let tab = st.tab;
        self.rpg.econ.station = Some(st);
        let actions = sel_key
            .as_ref()
            .map(|k| self.station_actions(k))
            .unwrap_or_default();
        let details = match &sel_key {
            Some(k) => self.station_details(k),
            None => Vec::new(),
        };
        let Some(mut st) = self.rpg.econ.station.take() else {
            return;
        };
        let gd = self.to_gd();

        let mut root = Control::new_alloc();
        root.set_name("StationScreen");
        root.set_anchors_preset(LayoutPreset::FULL_RECT);
        theme::apply(&mut root);
        let mut dim = ColorRect::new_alloc();
        dim.set_color(theme::alpha(theme::COL_SHADE, 0.45));
        dim.set_anchors_preset(LayoutPreset::FULL_RECT);
        root.add_child(&dim);

        let mut panel = PanelContainer::new_alloc();
        panel.set_position(Vector2::new(16.0, 14.0));
        panel.set_size(Vector2::new(PANEL_W, PANEL_H));
        panel.set_custom_minimum_size(Vector2::new(PANEL_W, PANEL_H));
        let mut col = vbox(4);

        // Header: title, tabs, coins, close.
        let mut header = hbox(3);
        let mut head = label(screen.title(), "HeaderLabel");
        crate::nodes::speech::title(&mut head);
        header.add_child(&head);
        header.add_child(&spacer());
        let tabs = screen.tabs();
        if tabs.len() > 1 {
            for (n, t) in tabs.iter().enumerate() {
                let mut b = if screen.is_market() {
                    button(&self.market_tab_label(screen, n, t))
                } else {
                    button(t)
                };
                theme::set_tab(&mut b, n == tab);
                b.signals()
                    .pressed()
                    .connect_other(&gd, move |g: &mut Self| g.station_set_tab(n));
                header.add_child(&b);
                st.widgets.insert(SFocus::Tab(n), b.upcast());
            }
        }
        header.add_child(&spacer());
        let purse = match challenges::page(screen, tab) {
            _ if screen == Screen::Deeds => self.deeds_purse(),
            _ if screen == Screen::Charts => self.charts_purse(),
            Some(_) => self.challenges_purse(),
            None => crate::logic::econ::coins(self.character.coins),
        };
        if challenges::page(screen, tab).is_some()
            && let Some(t) = theme::icon_by_key("glint")
        {
            let mut icon = TextureRect::new_alloc();
            icon.set_texture(&t);
            icon.set_stretch_mode(StretchMode::KEEP_CENTERED);
            header.add_child(&icon);
        }
        // (Nothing on the rack costs anything.)
        if screen != Screen::Rack {
            let mut coins = label(&purse, "");
            coins.add_theme_color_override("font_color", theme::COL_COIN);
            header.add_child(&coins);
            st.purse = Some(coins);
        }
        let close = button("Close");
        close
            .signals()
            .pressed()
            .connect_other(&gd, |g: &mut Self| g.close_station());
        header.add_child(&close);
        st.widgets.insert(SFocus::Close, close.upcast());
        col.add_child(&header);

        let in_book = Self::is_bestiary(screen, tab);
        // (An open page of the bestiary has the window to itself.)
        let page = sel_key.as_ref().and_then(|k| match k {
            Key::Foe(i) => Some(*i),
            _ => None,
        });
        if screen.is_market() || in_book && page.is_none() {
            let names = if in_book {
                self.bestiary_bar()
            } else {
                self.market_bar(screen, tab)
            };
            if !names.is_empty() {
                let mut bar = hbox(3);
                for (n, t) in names.iter().enumerate() {
                    let mut b = button(t);
                    b.set_h_size_flags(SizeFlags::EXPAND_FILL);
                    b.set_custom_minimum_size(Vector2::new(108.0, 0.0));
                    b.signals()
                        .pressed()
                        .connect_other(&gd, move |g: &mut Self| g.station_bar_press(n));
                    let value = if in_book {
                        Some(self.bestiary_bar_value())
                    } else {
                        self.market_bar_value(screen)
                    };
                    if let Some(v) = value {
                        crate::nodes::speech::value(&mut b, &v);
                    }
                    let f = SFocus::Bar(n);
                    b.signals()
                        .focus_entered()
                        .connect_other(&gd, move |g: &mut Self| g.station_hover(f));
                    bar.add_child(&b);
                    st.widgets.insert(f, b.upcast());
                }
                col.add_child(&bar);
            }
        }

        if let Some((shown, all)) = self.station_lists(screen, tab) {
            let view = Self::list_view(screen);
            let mut bar = hbox(3);
            for n in 0..=SortBy::ALL.len() {
                let mut b = match n.checked_sub(1) {
                    Some(i) => sort_button(view, SortBy::ALL[i]),
                    None => show_button(view, shown, all),
                };
                if n == 0 {
                    b.set_stretch_ratio(1.6);
                }
                b.signals()
                    .pressed()
                    .connect_other(&gd, move |g: &mut Self| g.station_list_press(n));
                let f = SFocus::List(n);
                b.signals()
                    .focus_entered()
                    .connect_other(&gd, move |g: &mut Self| g.station_hover(f));
                b.signals()
                    .mouse_entered()
                    .connect_other(&gd, move |g: &mut Self| g.station_hover(f));
                bar.add_child(&b);
                st.widgets.insert(f, b.upcast());
            }
            col.add_child(&bar);
        }

        // Body: list | details + actions.
        let mut body = hbox(6);
        body.set_v_size_flags(SizeFlags::EXPAND_FILL);
        let mut list = vbox(1);
        list.set_h_size_flags(SizeFlags::EXPAND_FILL);
        if st.entries.is_empty() {
            list.add_child(&label("Nothing here yet.", "DimLabel"));
        }
        // Beyond the last title the rows are all alike: if they are many, only some are built.
        let titles = st.entries.iter().rposition(|e| e.key == Key::Header);
        let first = titles.map_or(0, |i| i + 1);
        // (An open page of the bestiary has no list beside it.)
        let long = page.is_none() && st.entries.len() - first > MANY;
        let (mut widgets, mut rights) = (std::mem::take(&mut st.widgets), HashMap::new());
        for (i, e) in st.entries.iter().enumerate() {
            if page.is_some() || long && i >= first {
                break;
            }
            if e.key == Key::Header {
                let mut l = label(&e.label, "DimLabel");
                l.add_theme_color_override("font_color", e.color);
                // (Bottom-aligned in 13 px, the next row's button frame covered the bottom of
                // the letters: section names read cut off.)
                l.set_custom_minimum_size(Vector2::new(0.0, 15.0));
                l.set_vertical_alignment(godot::global::VerticalAlignment::CENTER);
                list.add_child(&l);
                st.headers.push((i, l));
                continue;
            }
            let b = self.station_row(&st.entries, i, st.sel, &mut widgets, &mut rights);
            list.add_child(&b);
        }
        let scroll = long_list::scroller(LIST_W, &list);
        if long {
            let at = match st.focus {
                _ if st.sel.is_some() => st.sel,
                SFocus::Entry(i) => Some(i),
                _ => None,
            };
            let l = LongList::new(
                &scroll,
                &list,
                st.entries.len() - first,
                (ROW_H, 1.0),
                (at.and_then(|i| i.checked_sub(first)), st.scrolled),
                |r| self.station_row(&st.entries, first + r, st.sel, &mut widgets, &mut rights),
            );
            st.long = Some((l, first));
        }
        (st.widgets, st.rights) = (widgets, rights);
        // An open page of the bestiary: its stage where the list was, and the moves under it.
        let mut moves: Option<Gd<VBoxContainer>> = None;
        if page.is_some() {
            let mut left = vbox(4);
            left.set_custom_minimum_size(Vector2::new(LIST_W, 0.0));
            let stage = self.bestiary_stage(page, true, STAGE_H);
            // (A click on it is a click on the button under it.)
            let mut over = Button::new_alloc();
            over.set_flat(true);
            over.set_focus_mode(godot::classes::control::FocusMode::NONE);
            over.set_anchors_preset(LayoutPreset::FULL_RECT);
            over.signals().pressed().connect_other(&gd, |g: &mut Self| {
                g.station_act(Act::BookScene(1));
            });
            // (Nobody comes to it but the mouse.)
            crate::nodes::speech::name(&mut over, "The stage: next move");
            stage.clone().add_child(&over);
            left.add_child(&stage);
            body.add_child(&left);
            st.stage = Some(stage);
            moves = Some(left);
            let unused = scroll;
            unused.free();
        } else {
            body.add_child(&scroll);
            st.scroll = Some(scroll);
        }

        let mut side = PanelContainer::new_alloc();
        side.set_theme_type_variation("InsetPanel");
        side.set_h_size_flags(SizeFlags::EXPAND_FILL);
        let mut dcol = vbox(4);
        if in_book && page.is_none() {
            let stage = self.bestiary_stage(None, false, STAGE_H);
            dcol.add_child(&stage);
            st.stage = Some(stage);
        }
        let mut picture = TextureRect::new_alloc();
        picture.set_expand_mode(ExpandMode::IGNORE_SIZE);
        picture.set_stretch_mode(StretchMode::KEEP_ASPECT_CENTERED);
        picture.set_visible(false);
        dcol.add_child(&picture);
        st.picture = Some(picture);
        let mut rt = theme::details_text(250.0, 2);
        if in_book && !(page.is_some() && self.bestiary_lists()) {
            // (Paragraphs, not a list.)
            rt.add_theme_constant_override("paragraph_separation", 4);
        }
        dcol.add_child(&rt);
        if st.sel.is_some() {
            let mut acts = vbox(2);
            let mut line: Option<(&'static str, Gd<HBoxContainer>)> = None;
            for (n, (text, act)) in actions.iter().enumerate() {
                let mut b = button(text);
                if text.starts_with("Really") {
                    b.add_theme_color_override("font_color", theme::bad());
                }
                let act = *act;
                let value = self.market_value(screen, act);
                if let Some(v) = value.or_else(|| self.bestiary_value(act)) {
                    crate::nodes::speech::value(&mut b, &v);
                }
                b.signals()
                    .pressed()
                    .connect_other(&gd, move |g: &mut Self| {
                        // (The - and + of a line keep the focus while they are pressed.)
                        if act.line().is_some()
                            && let Some(st) = &mut g.rpg.econ.station
                        {
                            st.focus = SFocus::Action(n);
                        }
                        g.station_act(act);
                    });
                match act.line() {
                    Some(name) => {
                        let row = match &mut line {
                            Some((have, row)) if *have == name => row,
                            _ => {
                                let mut row = hbox(2);
                                if let (Act::BookScene(_), Some(left)) = (act, &mut moves) {
                                    left.add_child(&row);
                                } else {
                                    let mut l = label(name, "DimLabel");
                                    l.set_custom_minimum_size(Vector2::new(44.0, 0.0));
                                    row.add_child(&l);
                                    acts.add_child(&row);
                                }
                                &mut line.insert((name, row)).1
                            }
                        };
                        // (The one that goes back is narrow: the other says what is on.)
                        if act == Act::BookScene(-1) {
                            crate::nodes::speech::name(&mut b, "Last move");
                            b.set_custom_minimum_size(Vector2::new(28.0, 0.0));
                        } else {
                            b.set_h_size_flags(SizeFlags::EXPAND_FILL);
                            b.set_clip_text(act == Act::BookScene(1));
                        }
                        if self.bestiary_reading(act) {
                            theme::set_tab(&mut b, true);
                        }
                        row.add_child(&b);
                    }
                    None => acts.add_child(&b),
                }
                st.widgets.insert(SFocus::Action(n), b.upcast());
            }
            dcol.add_child(&acts);
        }
        side.add_child(&dcol);
        body.add_child(&side);
        col.add_child(&body);

        let tabs = screen.tabs().len() > 1;
        let hint = match screen {
            Screen::Shop => format!("New stock daily.  {}", crate::nodes::prefs::menu_hint(tabs)),
            Screen::Board => format!(
                "New notices daily.  {}",
                crate::nodes::prefs::menu_hint(tabs)
            ),
            Screen::Rack => format!(
                "One is yours, free. No hurry, it waits for you.  {}",
                crate::nodes::prefs::menu_hint(tabs)
            ),
            _ if page.is_some() => crate::nodes::prefs::menu_hint(tabs).replace(" tabs", " pages"),
            _ => crate::nodes::prefs::menu_hint(tabs),
        };
        let msg = if st.message.is_empty() {
            hint
        } else {
            format!("{}   |   {hint}", st.message)
        };
        let mut footer = label(&msg, "DimLabel");
        footer.set_text_overrun_behavior(OverrunBehavior::TRIM_ELLIPSIS);
        footer.set_custom_minimum_size(Vector2::new(PANEL_W - 16.0, 12.0));
        col.add_child(&footer);

        panel.add_child(&col);
        root.add_child(&panel);
        self.station_layer().add_child(&root);
        st.root = Some(root);
        if let Some((l, _)) = &mut st.long {
            l.placed(st.scrolled);
            if l.scrolls() {
                footer.set_text(&format!("{msg}{}", crate::nodes::prefs::page_hint()));
            }
        } else if let Some(s) = &mut st.scroll {
            s.call_deferred("set_v_scroll", &[st.scrolled.to_variant()]);
        }

        // Restore focus (deferred) and fill the details box.
        let first_entry = st
            .entries
            .iter()
            .position(|e| e.key != Key::Header)
            .map(SFocus::Entry);
        // Stash: after the last row went into it, the row above (not back up to the coins).
        let above = match st.focus {
            SFocus::Entry(i) if screen == Screen::Stash => (0..st.entries.len().min(i + 1))
                .rev()
                .find(|n| st.entries[*n].key != Key::Header)
                .map(SFocus::Entry),
            _ => None,
        };
        let target = [
            Some(st.focus),
            above,
            first_entry,
            Some(SFocus::Tab(tab)),
            Some(SFocus::Close),
        ]
        .into_iter()
        .flatten()
        .find(|f| st.widgets.contains_key(f))
        .unwrap_or(SFocus::Close);
        st.focus = target;
        if let Some(w) = st.widgets.get_mut(&target) {
            w.call_deferred("grab_focus", &[]);
        }
        // (The list follows the focus before it has its height, and came to rest further down each time.)
        if let Some(s) = &mut st.scroll
            && st.scrolled > 0
        {
            s.call_deferred("set_v_scroll", &[st.scrolled.to_variant()]);
        }
        let lines = if st.sel.is_some() {
            details
        } else {
            match target {
                SFocus::Entry(i) => {
                    let key = st.entries.get(i).map(|e| e.key.clone());
                    self.rpg.econ.station = Some(st);
                    let l = key.map_or_else(|| self.station_hint(), |k| self.station_details(&k));
                    let Some(s) = self.rpg.econ.station.take() else {
                        return;
                    };
                    st = s;
                    l
                }
                _ => {
                    self.rpg.econ.station = Some(st);
                    let l = self.station_hint();
                    let Some(s) = self.rpg.econ.station.take() else {
                        return;
                    };
                    st = s;
                    l
                }
            }
        };
        let shown = match target {
            SFocus::Entry(i) if st.sel.is_none() => Some(i),
            _ => st.sel,
        };
        let picture = shown
            .and_then(|i| st.entries.get(i))
            .and_then(|e| self.named_picture(&e.key));
        write_page(&mut rt, picture, &lines);
        if let (Some(stage), None) = (&mut st.stage, page) {
            let foe = shown
                .and_then(|i| st.entries.get(i))
                .and_then(|e| match e.key {
                    Key::Foe(i) => Some(i),
                    _ => None,
                });
            self.bestiary_show(stage, foe);
        }
        st.details = Some(rt);
        st.show_picture();
        self.rpg.econ.station = Some(st);
    }
}

fn kind_tag(k: ItemKind) -> &'static str {
    match k {
        ItemKind::Equip { .. } => "gear",
        ItemKind::Potion(_) => "brew",
        ItemKind::Material => "material",
        ItemKind::Relic(_) => "relic",
        ItemKind::Lorestone(_) => "lorestone",
        ItemKind::Unlock(_) => "unlock",
        ItemKind::Chart => "chart",
    }
}

fn dye_source(s: DyeSource) -> &'static str {
    match s {
        DyeSource::Free => "free",
        DyeSource::Shop(_) => "merchant",
        DyeSource::Craft => "forge",
        DyeSource::Reward => "milestone",
        DyeSource::Quest => "quest",
        DyeSource::Challenge(_) => "challenges",
        DyeSource::Deed => "deeds",
    }
}
