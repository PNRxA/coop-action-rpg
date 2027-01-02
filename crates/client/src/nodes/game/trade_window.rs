//! What a trade looks like (the steps and the journal are in `coop_trade.rs`): the card of an
//! invitation and the window. Three columns: your bag with the coins on top (a row picked is
//! given, a second time taken back), both offers in the middle, the details of the row in
//! focus with the actions on the right. The controls stay for as long as the window is up and
//! are written to when something changes, so the focus, the scroll position and a held mouse
//! button survive the other side's changes.

use std::collections::HashMap;

use godot::builtin::Side;
use godot::classes::control::{FocusMode, LayoutPreset, MouseFilter, SizeFlags};
use godot::classes::text_server::OverrunBehavior;
use godot::classes::{
    Button, ColorRect, Control, HBoxContainer, Input, Label, Panel, PanelContainer, RichTextLabel,
    ScrollContainer, TextureRect, VBoxContainer,
};
use godot::prelude::*;

use super::coop::hint_line;
use super::{Game, Session};
use crate::logic::items::Item;
use crate::logic::shop;
use crate::logic::trade::{self, Phase, Trade};
use crate::nodes::audio;
use crate::nodes::long_list::{self, Jump, LongList};
use crate::nodes::{speech, theme};

const PANEL: Rect2 = Rect2::new(Vector2::new(16.0, 14.0), Vector2::new(608.0, 332.0));
const BAG_W: f32 = 204.0;
const OFFER_W: f32 = 186.0;
const ROW_H: f32 = 18.0;
/// An offered stack of ours in the row of icons.
const SLOT: f32 = 22.0;

/// What has the focus.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Focus {
    Coins,
    /// A bag slot of ours.
    Bag(usize),
    /// A stack they offer.
    Theirs(usize),
    Ready,
    Cancel,
}

/// The window's controls.
pub(super) struct Win {
    pub root: Gd<Control>,
    widgets: HashMap<Focus, Gd<Button>>,
    bag: Gd<VBoxContainer>,
    scroll: Gd<ScrollContainer>,
    /// What the bag's rows show now.
    bag_shown: Option<Vec<(usize, Item)>>,
    /// Only the rows near the view are built.
    long: Option<LongList>,
    purse: Gd<Label>,
    minus: Gd<Button>,
    plus: Gd<Button>,
    give: Gd<Label>,
    slots: Vec<(Gd<Panel>, Gd<TextureRect>)>,
    give_coins: Gd<Label>,
    get: Gd<Label>,
    theirs: Gd<VBoxContainer>,
    theirs_shown: Option<Vec<Item>>,
    get_coins: Gd<Label>,
    details: Gd<RichTextLabel>,
    footer: Gd<Label>,
}

impl Win {
    /// The mouse button held on the coins' - / +.
    pub fn coin_button(&self) -> i32 {
        i32::from(self.plus.is_pressed()) - i32::from(self.minus.is_pressed())
    }

    pub fn has_focus(&self, f: Focus) -> bool {
        self.widgets.get(&f).is_some_and(|b| b.has_focus())
    }

    /// Deferred: the handler of `focus_entered` needs the game, which is busy with its tick.
    pub fn grab(&self, f: Focus) {
        if let Some(b) = self.widgets.get(&f) {
            b.clone().call_deferred("grab_focus", &[]);
        }
    }

    /// Moves the focus like an arrow key does (W/A/S/D are no menu keys of the engine's).
    pub fn step(&self, f: Focus, side: Side) {
        if let Some(mut next) = self
            .widgets
            .get(&f)
            .and_then(|b| b.find_valid_focus_neighbor(side))
        {
            next.call_deferred("grab_focus", &[]);
        }
    }

    /// Presses the row in focus (deferred, see [`Self::grab`]).
    pub fn press(&self, f: Focus) {
        if let Some(b) = self.widgets.get(&f) {
            b.clone()
                .call_deferred("emit_signal", &["pressed".to_variant()]);
        }
    }
}

fn label(text: &str, color: Color) -> Gd<Label> {
    let mut l = Label::new_alloc();
    l.set_text(text);
    l.add_theme_color_override("font_color", color);
    l.set_text_overrun_behavior(OverrunBehavior::TRIM_ELLIPSIS);
    l.set_custom_minimum_size(Vector2::new(0.0, 13.0));
    l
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

fn row(text: &str, w: f32) -> Gd<Button> {
    let mut b = Button::new_alloc();
    b.set_text(text);
    b.set_custom_minimum_size(Vector2::new(w, ROW_H));
    b.set_text_alignment(godot::global::HorizontalAlignment::LEFT);
    b.set_text_overrun_behavior(OverrunBehavior::TRIM_ELLIPSIS);
    b.set_clip_text(true);
    theme::set_row(&mut b, false);
    b
}

fn item_row(it: &Item, w: f32) -> Gd<Button> {
    let mut b = row(&it.label(), w);
    b.add_theme_color_override("font_color", theme::rarity_color(it.rarity));
    if let Some(icon) = theme::item_icon(it.def) {
        b.set_button_icon(&icon);
    }
    b
}

/// Whether a row of the bag is in our offer.
fn bag_row_state(b: &mut Gd<Button>, it: &Item, given: bool) {
    theme::set_row(b, given);
    b.add_theme_color_override("font_color", theme::rarity_color(it.rarity));
    let given = if given { ", offered" } else { "" };
    speech::name(b, &format!("{}{given}", it.label()));
}

/// Removes every child now (freed later): the new rows must not be laid out beside the old.
fn clear(v: &mut Gd<VBoxContainer>) {
    for mut c in v.get_children().iter_shared() {
        v.remove_child(&c);
        c.queue_free();
    }
}

fn full_view() -> Gd<Control> {
    let mut root = Control::new_alloc();
    root.set_anchors_preset(LayoutPreset::FULL_RECT);
    theme::apply(&mut root);
    root
}

/// The next stack below / above in what is offered, for a list that got shorter.
fn nearest(i: usize, len: usize) -> Focus {
    if len == 0 {
        Focus::Ready
    } else {
        Focus::Theirs(i.min(len - 1))
    }
}

impl Game {
    fn trade_wire(&self, b: &Gd<Button>, f: Focus) {
        let gd = self.to_gd();
        b.signals()
            .pressed()
            .connect_other(&gd, move |g: &mut Self| g.trade_pressed(f));
        b.signals()
            .focus_entered()
            .connect_other(&gd, move |g: &mut Self| g.trade_focused(f));
        b.signals()
            .mouse_entered()
            .connect_other(&gd, move |g: &mut Self| g.trade_hovered(f));
    }

    /// The card of an invitation. It never holds the player up (`game/answer.rs`), and can be clicked
    /// at any time.
    pub(super) fn trade_card(&mut self, s: &mut Session) {
        let ui = &mut s.coop.trade;
        let mut root = full_view();
        root.set_mouse_filter(MouseFilter::IGNORE);
        let mut panel = PanelContainer::new_alloc();
        let mut col = vbox(3);
        col.add_child(&label(
            &format!("{} wants to trade", ui.peer_name),
            theme::COL_ACCENT,
        ));
        let hint = ui.keys.hint("open the trade", "no");
        col.add_child(&label(&hint, theme::dim()));
        // (Its buttons take no focus: the voice reads the card. Each line once, however often the
        // player stops and goes.)
        if !ui.card_said.contains(&hint) {
            let first = ui.card_said.is_empty();
            let who = format!("{} wants to trade. ", ui.peer_name);
            speech::say_as(
                "trade",
                &format!("{}{hint}", if first { who.as_str() } else { "" }),
                speech::Priority::Normal,
            );
            ui.card_said.push_str(&hint);
        }
        let btns = ui
            .keys
            .buttons(&self.to_gd(), ["Trade", "No"], Self::trade_card_pressed);
        col.add_child(&btns);
        panel.add_child(&col);
        // (Under the player frame and the toasts, clear of both at 150 % too.)
        panel.set_position(Vector2::new(230.0, 118.0));
        panel.set_custom_minimum_size(Vector2::new(180.0, 0.0));
        root.add_child(&panel);
        s.coop.trade.layer.add_child(&root);
        s.coop.trade.card = Some(root);
    }

    /// Builds the empty window; [`Self::trade_write`] fills it.
    fn trade_build(&mut self, s: &mut Session) {
        let name = s.coop.trade.peer_name.clone();
        let mut root = full_view();
        let mut dim = ColorRect::new_alloc();
        dim.set_color(theme::alpha(theme::COL_SHADE, 0.45));
        dim.set_anchors_preset(LayoutPreset::FULL_RECT);
        root.add_child(&dim);
        let mut panel = PanelContainer::new_alloc();
        panel.set_position(PANEL.position);
        panel.set_size(PANEL.size);
        panel.set_custom_minimum_size(PANEL.size);
        let mut col = vbox(4);
        let mut header = hbox(6);
        let mut title = label(&format!("Trade with {name}"), theme::COL_ACCENT);
        title.set_theme_type_variation("HeaderLabel");
        speech::title(&mut title);
        title.set_h_size_flags(SizeFlags::EXPAND_FILL);
        header.add_child(&title);
        let mut purse = label("", theme::COL_COIN);
        purse.set_text_overrun_behavior(OverrunBehavior::NO_TRIMMING);
        header.add_child(&purse);
        col.add_child(&header);
        let mut body = hbox(6);
        body.set_v_size_flags(SizeFlags::EXPAND_FILL);
        let mut widgets = HashMap::new();

        // Left: the coins and the bag.
        let mut left = vbox(2);
        left.add_child(&label("Your bag: pick what to give", theme::dim()));
        let mut coins_line = hbox(2);
        let mut coins = row("", BAG_W - 68.0);
        coins.add_theme_color_override("font_color", theme::COL_COIN);
        // Left / Right change the coins instead of leaving the row.
        for side in [Side::LEFT, Side::RIGHT] {
            coins.set_focus_neighbor(side, ".");
        }
        self.trade_wire(&coins, Focus::Coins);
        coins_line.add_child(&coins);
        widgets.insert(Focus::Coins, coins);
        let step = |name: &str| {
            let mut b = Button::new_alloc();
            speech::name(&mut b, name);
            b.set_focus_mode(FocusMode::NONE);
            b.set_custom_minimum_size(Vector2::new(32.0, ROW_H));
            b
        };
        let (minus, plus) = (step("Fewer coins"), step("More coins"));
        coins_line.add_child(&minus);
        coins_line.add_child(&plus);
        left.add_child(&coins_line);
        let mut bag = vbox(1);
        bag.set_h_size_flags(SizeFlags::EXPAND_FILL);
        let scroll = long_list::scroller(BAG_W, &bag);
        left.add_child(&scroll);
        body.add_child(&left);

        // Middle: what you give (icons: their rows are in the bag), what they give.
        let mut mid = vbox(2);
        mid.set_custom_minimum_size(Vector2::new(OFFER_W, 0.0));
        let give = label("", theme::text());
        mid.add_child(&give);
        let mut line = hbox(1);
        let mut slots = Vec::new();
        for _ in 0..trade::MAX_ITEMS {
            let mut p = Panel::new_alloc();
            p.set_custom_minimum_size(Vector2::new(SLOT, SLOT));
            p.set_mouse_filter(MouseFilter::IGNORE);
            let mut t = TextureRect::new_alloc();
            t.set_position(Vector2::new(3.0, 3.0));
            t.set_size(Vector2::new(16.0, 16.0));
            t.set_mouse_filter(MouseFilter::IGNORE);
            p.add_child(&t);
            line.add_child(&p);
            slots.push((p, t));
        }
        mid.add_child(&line);
        let give_coins = label("", theme::COL_COIN);
        mid.add_child(&give_coins);
        let get = label("", theme::text());
        mid.add_child(&get);
        let mut theirs = vbox(1);
        theirs.set_h_size_flags(SizeFlags::EXPAND_FILL);
        mid.add_child(&theirs);
        let get_coins = label("", theme::COL_COIN);
        mid.add_child(&get_coins);
        body.add_child(&mid);

        // Right: details, Ready, Cancel.
        let mut right = vbox(3);
        right.set_h_size_flags(SizeFlags::EXPAND_FILL);
        let mut inset = PanelContainer::new_alloc();
        inset.set_theme_type_variation("InsetPanel");
        inset.set_v_size_flags(SizeFlags::EXPAND_FILL);
        let details = theme::details_text(150.0, 2);
        inset.add_child(&details);
        right.add_child(&inset);
        for (f, text) in [(Focus::Ready, ""), (Focus::Cancel, "Cancel the trade")] {
            let mut b = Button::new_alloc();
            b.set_text(text);
            self.trade_wire(&b, f);
            right.add_child(&b);
            widgets.insert(f, b);
        }
        body.add_child(&right);
        col.add_child(&body);
        let mut footer = label("", theme::dim());
        footer.set_theme_type_variation("DimLabel");
        footer.set_custom_minimum_size(Vector2::new(PANEL.size.x - 16.0, 12.0));
        col.add_child(&footer);
        panel.add_child(&col);
        root.add_child(&panel);
        s.coop.trade.layer.add_child(&root);
        s.coop.trade.mouse = Some(root.get_global_mouse_position());
        s.coop.trade.win = Some(Win {
            root,
            widgets,
            bag,
            scroll,
            bag_shown: None,
            long: None,
            purse,
            minus,
            plus,
            give,
            slots,
            give_coins,
            get,
            theirs,
            theirs_shown: None,
            get_coins,
            details,
            footer,
        });
    }

    /// Shows the trade as it is now: builds the card or the window if it isn't up yet.
    pub(super) fn trade_draw(&mut self, s: &mut Session) {
        if let Some(mut r) = s.coop.trade.card.take() {
            r.queue_free();
        }
        let Some(t) = s.coop.trade.trade.clone() else {
            return;
        };
        match t.phase {
            Phase::Invited if !s.coop.trade.hidden => self.trade_card(s),
            Phase::Open | Phase::Settling => {
                // The window owns the screen: a ping wheel still up closes.
                s.coop.close_ping_wheel();
                if s.coop.trade.win.is_none() {
                    self.trade_build(s);
                }
                self.trade_write(s, &t);
            }
            _ => {}
        }
    }

    fn trade_bag_row(
        &self,
        (i, it): &(usize, Item),
        given: &[usize],
        widgets: &mut HashMap<Focus, Gd<Button>>,
    ) -> Gd<Control> {
        let mut b = item_row(it, BAG_W - 12.0);
        self.trade_wire(&b, Focus::Bag(*i));
        bag_row_state(&mut b, it, given.contains(i));
        widgets.insert(Focus::Bag(*i), b.clone());
        b.upcast()
    }

    /// Every tick: the bag's rows that have come into view, and page steps through them.
    pub(super) fn trade_long_tick(&mut self, s: &mut Session) {
        let ui = &mut s.coop.trade;
        let Some(mut w) = ui.win.take() else { return };
        if let (Some(mut l), Some(bag)) = (w.long.take(), w.bag_shown.take()) {
            let settling = ui
                .trade
                .as_ref()
                .is_some_and(|t| t.phase == Phase::Settling);
            let given: &[usize] = if settling { &[] } else { &ui.slots };
            let at = bag.iter().position(|(i, _)| ui.focus == Focus::Bag(*i));
            let mut to = None;
            if let (Some(at), Some(jump)) = (at.filter(|_| w.has_focus(ui.focus)), Jump::pressed())
            {
                let row = jump.from(at, bag.len(), l.page());
                l.show(row);
                to = Some(row);
            }
            let widgets = std::cell::RefCell::new(std::mem::take(&mut w.widgets));
            let mut lost = false;
            l.turn(
                |r| self.trade_bag_row(&bag[r], given, &mut widgets.borrow_mut()),
                |r| {
                    let b = widgets.borrow_mut().remove(&Focus::Bag(bag[r].0));
                    lost |= b.is_some_and(|b| b.has_focus());
                },
            );
            w.widgets = widgets.into_inner();
            if let Some(at) = at.filter(|_| lost && to.is_none()) {
                to = Some(l.nearest(at));
            }
            if let Some((i, _)) = to.and_then(|r| bag.get(r)) {
                ui.focus = Focus::Bag(*i);
                w.grab(ui.focus);
            }
            (w.long, w.bag_shown) = (Some(l), Some(bag));
        }
        ui.win = Some(w);
    }

    fn trade_write(&mut self, s: &mut Session, t: &Trade) {
        let ui = &mut s.coop.trade;
        let Some(mut w) = ui.win.take() else { return };
        let first = w.bag_shown.is_none();
        let settling = t.phase == Phase::Settling;
        w.purse
            .set_text(&crate::logic::econ::coins(self.character.coins));
        let bag: Vec<(usize, Item)> = self
            .character
            .bag
            .view(Self::bag_order())
            .into_iter()
            .filter_map(|i| Some((i, self.character.bag.get(i)?.clone())))
            .collect();
        // (Settling, what we give has left the bag, and its slots may hold something new.)
        let given: &[usize] = if settling { &[] } else { &ui.slots };
        if w.bag_shown.as_ref() != Some(&bag) {
            let back_to = w.long.take().map_or(0, |l| l.scrolled());
            clear(&mut w.bag);
            w.widgets.retain(|f, _| !matches!(f, Focus::Bag(_)));
            if bag.is_empty() {
                w.bag.add_child(&label("Your bag is empty", theme::dim()));
            }
            let at = bag.iter().position(|(i, _)| ui.focus == Focus::Bag(*i));
            let widgets = &mut w.widgets;
            let mut long = LongList::new(
                &w.scroll,
                &w.bag,
                bag.len(),
                (ROW_H, 1.0),
                (at, back_to),
                |r| self.trade_bag_row(&bag[r], given, widgets),
            );
            long.placed(back_to);
            w.long = Some(long);
            w.bag_shown = Some(bag.clone());
        }
        for (i, it) in &bag {
            if let Some(b) = w.widgets.get_mut(&Focus::Bag(*i)) {
                bag_row_state(b, it, given.contains(i));
            }
        }
        if w.theirs_shown.as_ref() != Some(&t.theirs) {
            clear(&mut w.theirs);
            w.widgets.retain(|f, _| !matches!(f, Focus::Theirs(_)));
            for (i, it) in t.theirs.iter().enumerate() {
                let b = item_row(it, OFFER_W);
                self.trade_wire(&b, Focus::Theirs(i));
                w.theirs.add_child(&b);
                w.widgets.insert(Focus::Theirs(i), b);
            }
            w.theirs_shown = Some(t.theirs.clone());
        }
        // The row in focus may be gone (a new offer, a bag that changed).
        if first {
            ui.focus = bag.first().map_or(Focus::Coins, |(i, _)| Focus::Bag(*i));
        } else if !w.widgets.contains_key(&ui.focus) {
            ui.focus = match ui.focus {
                Focus::Theirs(i) => nearest(i, t.theirs.len()),
                _ if settling => Focus::Ready,
                _ => Focus::Coins,
            };
        }
        if !w.has_focus(ui.focus) {
            w.grab(ui.focus);
        }

        if let Some(b) = w.widgets.get_mut(&Focus::Coins) {
            b.set_text(&format!("Give {} coins", ui.coins));
        }
        let by = match ui.coin_step {
            n if n >= 1000 => format!("{}k", n / 1000),
            n => n.to_string(),
        };
        w.minus.set_text(&format!("-{by}"));
        w.plus.set_text(&format!("+{by}"));
        w.give.set_text(&format!(
            "You give {}/{}{}",
            t.mine.len(),
            trade::MAX_ITEMS,
            if t.my_ready.is_some() { ": READY" } else { "" }
        ));
        for (i, (p, icon)) in w.slots.iter_mut().enumerate() {
            let it = t.mine.get(i).map(|(_, it)| it);
            p.add_theme_stylebox_override("panel", &theme::slot_style(it.map(|it| it.rarity)));
            match it.and_then(|it| theme::item_icon(it.def)) {
                Some(tex) => icon.set_texture(&tex),
                None => icon.set_texture(Gd::<godot::classes::Texture2D>::null_arg()),
            }
        }
        w.give_coins.set_text(&format!("+ {} coins", ui.coins));
        let (state, color) = if t.their_ready == Some((t.their_rev, t.my_rev)) {
            (": READY", theme::good())
        } else if t.they_changed {
            (": changed!", theme::bad())
        } else {
            ("", theme::text())
        };
        w.get.set_text(&format!("They give{state}"));
        w.get.add_theme_color_override("font_color", color);
        w.give.add_theme_color_override(
            "font_color",
            if t.my_ready.is_some() {
                theme::good()
            } else {
                theme::text()
            },
        );
        w.get_coins.set_text(&format!("+ {} coins", t.their_coins));
        if let Some(b) = w.widgets.get_mut(&Focus::Ready) {
            b.set_text(if settling {
                "Settling with the server..."
            } else if t.my_ready.is_some() {
                "Waiting for them..."
            } else {
                "Ready (locks your offer)"
            });
        }
        let hint = match (&ui.msg, ui.focus) {
            (Some(m), _) => m.clone(),
            (None, Focus::Coins) => {
                let by = format!("by {}, hold for more", ui.coin_step);
                hint_line(&[
                    ("leftright", &by),
                    ("confirm", "other steps"),
                    ("back", "cancel"),
                ])
            }
            (None, f) => {
                let mut keys = vec![("updown", "choose"), ("leftright", "other side")];
                match f {
                    Focus::Bag(_) => keys.push(("confirm", "give / take back")),
                    Focus::Ready | Focus::Cancel => keys.push(("confirm", "press")),
                    Focus::Coins | Focus::Theirs(_) => {}
                }
                keys.push(("back", "cancel the trade"));
                hint_line(&keys)
            }
        };
        w.footer.set_text(&hint);
        let lines = self.trade_details(t, ui.focus, ui.coins, ui.coin_step);
        super::station::write_lines(&mut w.details, &lines);
        ui.win = Some(w);
    }

    /// The details box: an item's lines (stats, the difference to what is worn), or what
    /// changes hands.
    fn trade_details(&self, t: &Trade, f: Focus, coins: u32, step: u32) -> Vec<(String, Color)> {
        let c = &self.character;
        let item = match f {
            Focus::Bag(i) => c.bag.get(i),
            Focus::Theirs(i) => t.theirs.get(i),
            _ => None,
        };
        if let Some(it) = item {
            let mut out = self.item_lines(it);
            let worth = format!(
                "Sells for {}",
                crate::logic::econ::coins(shop::sell_price_for(c, it))
            );
            out.insert(1.min(out.len()), (worth, theme::COL_COIN));
            return out;
        }
        if f == Focus::Coins {
            return vec![
                (
                    format!("You carry {}", crate::logic::econ::coins(c.coins)),
                    theme::text(),
                ),
                (format!("You give {coins}"), theme::COL_COIN),
                (
                    format!(
                        "In steps of {step}. {}",
                        hint_line(&[("confirm", "changes the step.")])
                    ),
                    theme::dim(),
                ),
            ];
        }
        if f == Focus::Cancel {
            let text = "Nothing changes hands. Both windows close.";
            return vec![(text.to_owned(), theme::dim())];
        }
        let mut out = Vec::new();
        let mine: Vec<&Item> = t.mine.iter().map(|(_, it)| it).collect();
        let theirs: Vec<&Item> = t.theirs.iter().collect();
        for (title, items, coins) in [
            ("You give:", mine, coins),
            ("You get:", theirs, t.their_coins),
        ] {
            out.push((title.to_owned(), theme::COL_ACCENT));
            for it in &items {
                out.push((format!("  {}", it.label()), theme::rarity_color(it.rarity)));
            }
            if coins > 0 {
                out.push((
                    format!("  {}", crate::logic::econ::coins(coins)),
                    theme::COL_COIN,
                ));
            } else if items.is_empty() {
                out.push(("  nothing".to_owned(), theme::dim()));
            }
        }
        out
    }

    /// A row got the focus.
    fn trade_focused(&mut self, f: Focus) {
        let Some(mut s) = self.session.take() else {
            return;
        };
        if s.coop.trade.focus != f && s.coop.trade.win.is_some() {
            s.coop.trade.focus = f;
            s.coop.trade.msg = None;
            s.coop.trade.dirty = true;
            audio::play(crate::logic::audio::ev::UI_MOVE);
        }
        self.session = Some(s);
    }

    /// The mouse went over a row: the focus follows it. Not when the list scrolled under a mouse
    /// at rest (it took the focus from the keys).
    fn trade_hovered(&mut self, f: Focus) {
        let at = self
            .session
            .as_ref()
            .and_then(|s| s.coop.trade.win.as_ref())
            .map(|w| w.root.get_global_mouse_position());
        if let Some(s) = &mut self.session
            && s.coop.trade.mouse != at
        {
            s.coop.trade.mouse = at;
            self.trade_focused(f);
        }
    }

    /// A row was pressed (Enter / A on it, a click).
    fn trade_pressed(&mut self, f: Focus) {
        let Some(mut s) = self.session.take() else {
            return;
        };
        s.coop.trade.focus = f;
        self.trade_do(&mut s, f);
        self.session = Some(s);
    }

    fn trade_card_pressed(&mut self, yes: bool) {
        let Some(mut s) = self.session.take() else {
            return;
        };
        if s.coop.trade.phase() == Some(Phase::Invited) {
            self.trade_answer(&mut s, yes);
        }
        self.session = Some(s);
    }

    /// Left / Right (or the mouse on - / +) held: -1, 0, 1, and whether by the big step.
    pub(super) fn trade_coin_keys(s: &Session) -> (i32, bool) {
        let Some(w) = &s.coop.trade.win else {
            return (0, false);
        };
        let i = Input::singleton();
        let on = |a: &str| i.is_action_pressed(a);
        let big = on("ability_mod") || i.is_key_pressed(godot::global::Key::CTRL);
        let mut dir = w.coin_button();
        if dir == 0 && w.has_focus(Focus::Coins) {
            dir = i32::from(on("move_right") || on("ui_right"))
                - i32::from(on("move_left") || on("ui_left"));
        }
        (dir, big)
    }

    /// UI tour: the window at its fullest, with a made-up bag and offers (`step` 0: a bag row
    /// in focus, 1: something of theirs, 2: Ready, 4: settling, 5: the coins), or an invitation (3).
    pub(super) fn trade_tour(&mut self, s: &mut Session, step: u8) {
        let ui = &mut s.coop.trade;
        ui.close();
        ui.peer_name = "Tamsin-the-Bold-II".to_owned();
        if step == 3 {
            ui.trade = Some(Trade::invited(9));
            ui.keys.posed = Some(0.6);
            ui.dirty = true;
            return;
        }
        let mut t = Trade::invited(9);
        t.open();
        ui.slots = (0..trade::MAX_ITEMS).collect();
        ui.coins = 98_765;
        let _ = t.set_offer(&self.character, &ui.slots, 0);
        let theirs: Vec<Item> = self
            .character
            .bag
            .iter()
            .skip(trade::MAX_ITEMS)
            .map(|(_, it)| it.clone())
            .collect();
        let theirs = theirs
            .iter()
            .filter_map(crate::logic::custody::pack)
            .collect();
        t.on_offer(3, theirs, 98_765);
        t.on_ready(3, t.my_rev);
        ui.coin_step = if step == 5 { 10_000 } else { 10 };
        if step == 4 {
            let _ = t.ready(&self.character);
            t.phase = Phase::Settling;
        }
        ui.trade = Some(t);
        self.trade_draw(s);
        let ui = &mut s.coop.trade;
        ui.focus = match step {
            0 => Focus::Bag(0),
            1 => Focus::Theirs(1),
            5 => Focus::Coins,
            _ => Focus::Ready,
        };
        ui.dirty = true;
    }
}
