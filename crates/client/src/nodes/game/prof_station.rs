//! Professions station screens (the hub kitchen, the still, camp-fires) inside the shared
//! station layout of `game/station.rs`: recipe lists by skill level with have / need, batch
//! crafting, the optional focus hit for a fine batch, experiments, feasts. Rules live in
//! `logic/prof/craft.rs` and `logic/crafting.rs`.

use godot::classes::{
    CanvasLayer, ColorRect, Control, Input, Label, PanelContainer, VBoxContainer,
};
use godot::prelude::*;

use super::Game;
use super::station::{Act, Entry, Icon, Key, Screen};
use crate::logic::account::Account;
use crate::logic::character::Character;
use crate::logic::crafting::{self, Crafted, Discover, Recipe, recipes};
use crate::logic::prof::craft as pcraft;
use crate::logic::prof::data::{ConsumableKind, prof};
use crate::logic::prof::minigame::{Focus, Hit, View};
use crate::nodes::{glyphs, theme};

/// "Requires Hearthcraft 5" (and the legacy skill for moved recipes).
pub(crate) fn requirement_text(r: &Recipe) -> String {
    let sk = crate::logic::skills::skills();
    let name = |id: &str| sk.skill(id).map_or(id.to_owned(), |s| s.name.clone());
    match &r.legacy {
        Some(l) => format!(
            "Requires {} {} (or {} {})",
            name(&r.skill),
            r.level,
            name(l),
            r.level
        ),
        None => format!("Requires {} {}", name(&r.skill), r.level),
    }
}

/// The focus hit overlay (a sweeping marker; strike in the bright mark).
pub(crate) struct FocusRun {
    pub recipe: usize,
    pub n: u32,
    game: Focus,
    root: Gd<Control>,
    zone: Gd<ColorRect>,
    perfect: Gd<ColorRect>,
    marker: Gd<ColorRect>,
    t: f32,
}

const FW: f32 = 160.0;
const FH: f32 = 10.0;

impl FocusRun {
    fn new(layer: &mut Gd<CanvasLayer>, recipe: usize, n: u32, game: Focus, name: &str) -> Self {
        let mut panel = PanelContainer::new_alloc();
        panel.set_name("ProfFocus");
        let mut col = VBoxContainer::new_alloc();
        col.add_theme_constant_override("separation", 4);
        let mut title = Label::new_alloc();
        title.set_text(&format!("Focus: {name}"));
        title.set_horizontal_alignment(godot::global::HorizontalAlignment::CENTER);
        col.add_child(&title);
        let mut bar = Control::new_alloc();
        bar.set_custom_minimum_size(Vector2::new(FW, FH + 6.0));
        let mk = |parent: &mut Gd<Control>, pos: Vector2, size: Vector2, c: Color| {
            let mut r = ColorRect::new_alloc();
            r.set_position(pos);
            r.set_size(size);
            r.set_color(c);
            parent.add_child(&r);
            r
        };
        mk(
            &mut bar,
            Vector2::new(0.0, 3.0),
            Vector2::new(FW, FH),
            theme::COL_WELL,
        );
        let zone = mk(
            &mut bar,
            Vector2::new(0.0, 3.0),
            Vector2::new(1.0, FH),
            theme::COL_PROGRESS,
        );
        let perfect = mk(
            &mut bar,
            Vector2::new(0.0, 3.0),
            Vector2::new(1.0, FH),
            theme::COL_HOT,
        );
        let marker = mk(
            &mut bar,
            Vector2::new(0.0, 0.0),
            Vector2::new(2.0, FH + 6.0),
            theme::text(),
        );
        col.add_child(&bar);
        col.add_child(&glyphs::prompt_row(
            "attack",
            "strike in the bright mark for a fine batch",
            theme::text(),
        ));
        col.add_child(&glyphs::ui_prompt(false, "skip"));
        panel.add_child(&col);
        let mut root = Control::new_alloc();
        root.set_anchors_preset(godot::classes::control::LayoutPreset::FULL_RECT);
        root.set_mouse_filter(godot::classes::control::MouseFilter::IGNORE);
        panel.set_position(Vector2::new(320.0 - FW / 2.0 - 12.0, 150.0));
        root.add_child(&panel);
        theme::apply(&mut root);
        layer.add_child(&root);
        let mut f = Self {
            recipe,
            n,
            game,
            root,
            zone,
            perfect,
            marker,
            t: 0.0,
        };
        f.show();
        f
    }

    fn show(&mut self) {
        if let View::Bar {
            marker,
            zone_c,
            zone_w,
            perfect_w,
            ..
        } = self.game.view()
        {
            self.zone
                .set_position(Vector2::new((zone_c - zone_w) * FW, 3.0));
            self.zone.set_size(Vector2::new(zone_w * 2.0 * FW, FH));
            self.perfect
                .set_position(Vector2::new((zone_c - perfect_w) * FW, 3.0));
            self.perfect
                .set_size(Vector2::new(perfect_w * 2.0 * FW, FH));
            self.marker
                .set_position(Vector2::new(marker * FW - 1.0, 0.0));
        }
    }

    pub fn free(&mut self) {
        self.root.queue_free();
    }
}

impl Game {
    fn prof_screen(&self) -> Option<Screen> {
        self.rpg
            .econ
            .station
            .as_ref()
            .map(|st| st.screen)
            .filter(|s| s.is_prof())
    }

    /// Rows of a professions screen tab.
    pub(super) fn prof_station_entries(&self, screen: Screen, tab: usize) -> Vec<Entry> {
        let c = &self.character;
        let acct = self.acct();
        let mut out = Vec::new();
        let station = screen.station_id();
        // Kitchen / still tab 1: experiments.
        if tab == 1 && screen != Screen::Camp {
            out.push(Entry::header("Try something new"));
            out.push(
                Entry::new(Key::Experiment, "Experiment with what you carry", "")
                    .color(theme::COL_ACCENT),
            );
            out.push(Entry::header("Found by experimenting"));
            for (i, r) in crafting::recipes_at(station) {
                if r.discover == Discover::Experiment && crafting::is_known(acct, r) {
                    out.push(self.prof_recipe_row(i, r));
                }
            }
            return out;
        }
        let feasts = screen == Screen::Camp && tab == 1;
        let mut cat = "";
        for (i, r) in crafting::recipes_at(station) {
            if r.out.feast.is_some() != feasts {
                continue;
            }
            if r.cat != cat {
                cat = &r.cat;
                out.push(Entry::header(cat.to_owned()));
            }
            if !crafting::is_known(acct, r) {
                let how = match r.discover {
                    Discover::Note => "learn it from a recipe note",
                    _ => "found by experimenting",
                };
                out.push(
                    Entry::new(
                        Key::Recipe(i),
                        format!("??? ({how})"),
                        format!("Lv{}", r.level),
                    )
                    .color(theme::dim()),
                );
                continue;
            }
            out.push(self.prof_recipe_row(i, r));
        }
        let _ = c;
        out
    }

    fn prof_recipe_row(&self, i: usize, r: &Recipe) -> Entry {
        let c = &self.character;
        let acct = self.acct();
        let n = pcraft::max_batch(c, acct, r);
        let icon = match (&r.out.dye, r.out.item.or(r.out.gear).or(r.out.feast)) {
            (Some(d), _) => {
                crate::logic::cosmetics::dye(d).map_or(Icon::None, |d| Icon::Swatch(d.rgb))
            }
            (None, Some(def)) => Icon::Item(def),
            _ => Icon::None,
        };
        let right = if !crafting::skill_ok(c, r) {
            format!("Lv{}", r.level)
        } else if n > 0 {
            format!("x{n}")
        } else if r
            .out
            .cosmetic
            .as_ref()
            .is_some_and(|k| acct.cosmetics.contains(k))
        {
            "owned".to_owned()
        } else {
            "need".to_owned()
        };
        Entry::new(Key::Recipe(i), r.name(), right)
            .icon(icon)
            .color(if n > 0 { theme::text() } else { theme::dim() })
    }

    pub(super) fn prof_station_actions(&self, key: &Key) -> Vec<(String, Act)> {
        match key {
            Key::Experiment => vec![("Experiment".into(), Act::Experiment)],
            Key::Recipe(i) => {
                let Some(r) = recipes().get(*i) else {
                    return Vec::new();
                };
                let n = pcraft::max_batch(&self.character, self.acct(), r);
                if n == 0 {
                    return Vec::new();
                }
                let mut v = vec![("Make 1".to_owned(), Act::Make(1))];
                if n >= 5 {
                    v.push(("Make 5".to_owned(), Act::Make(5)));
                }
                if n > 1 {
                    v.push((format!("Make all ({n})"), Act::Make(u32::MAX)));
                }
                v.push((
                    if n > 1 {
                        format!("Focus: fine batch of {n}")
                    } else {
                        "Focus: fine batch".to_owned()
                    },
                    Act::MakeFocus,
                ));
                v
            }
            _ => Vec::new(),
        }
    }

    /// Runs a professions action; Ok((ui event, message)) or Err(message).
    pub(super) fn prof_station_apply(
        &mut self,
        act: Act,
        key: &Key,
    ) -> Result<(&'static str, String), String> {
        let screen = self.prof_screen().ok_or("Can't: not at a station")?;
        match (act, key) {
            (Act::Experiment, _) => {
                let at = screen.station_id();
                let r = self.with_account(|c, a| pcraft::experiment(c, a, at))?;
                match r {
                    Ok(r) => {
                        godot_print!("[prof] experiment discovered {}", r.id);
                        self.skills_flat_now(&r.skill.clone(), 60.0);
                        Ok(("milestone", format!("Discovered: {}!", r.name())))
                    }
                    Err(e) => {
                        let hint = pcraft::experiment_hint(
                            &self.character,
                            self.acct(),
                            screen.station_id(),
                        );
                        Err(match hint {
                            Some(h) => format!("{e}. {h}"),
                            None => format!("Can't: {e}"),
                        })
                    }
                }
            }
            (Act::Make(n), Key::Recipe(i)) => self.prof_craft_now(*i, n, None),
            (Act::MakeFocus, Key::Recipe(i)) => {
                let r = recipes().get(*i).ok_or("Can't: no recipe")?;
                let n = pcraft::max_batch(&self.character, self.acct(), r).max(1);
                let b = pcraft::bonus_for(&self.character, r);
                let seed = self.econ_rng().next_u32();
                let game = Focus::new(&prof().tuning.focus, b.window_pct, seed);
                let mut layer = self.station_layer_pub();
                self.station_set_visible(false);
                let run = FocusRun::new(&mut layer, *i, n, game, &r.name());
                if let Some(s) = &mut self.session {
                    if let Some(mut old) = s.prof.focus.take() {
                        old.free();
                    }
                    s.prof.focus = Some(run);
                }
                godot_print!("[prof] focus hit for {} x{n}", r.id);
                Ok(("ui_focus", "Focus...".to_owned()))
            }
            _ => Err("Can't do that here".to_owned()),
        }
    }

    /// [`Self::with_account`] for crafting `r`: what is not for the account can also be made while
    /// that can't be saved.
    pub(super) fn craft_with<R>(
        &mut self,
        r: &crate::logic::crafting::Recipe,
        f: impl FnOnce(&mut Character, &mut Account) -> R,
    ) -> Result<R, String> {
        self.account();
        if !self.rpg.econ.readonly || r.out.dye.is_some() || r.out.cosmetic.is_some() {
            return self.with_account(f);
        }
        let mut c = std::mem::take(&mut self.character);
        let out = f(&mut c, self.account());
        self.character = c;
        Ok(out)
    }

    /// Crafts recipe `i` up to `n` times with an optional focus hit; grants XP, runs the hooks.
    pub(super) fn prof_craft_now(
        &mut self,
        i: usize,
        n: u32,
        focus: Option<Hit>,
    ) -> Result<(&'static str, String), String> {
        let r = recipes().get(i).ok_or("Can't: no recipe")?;
        if r.out.feast.is_some() && !self.session.as_ref().is_some_and(Self::prof_at_campfire) {
            return Err("Feasts are cooked at a camp-fire".to_owned());
        }
        let mut rng = self.econ_rng().clone();
        let res = self.craft_with(r, |c, a| pcraft::craft_batch(c, a, r, n, focus, &mut rng))?;
        *self.econ_rng() = rng;
        let batch = res.map_err(|e| format!("Can't: {e}"))?;
        let count = batch.made.len() as u32;
        // XP per craft (recipe level), a little more for fine ones.
        let x = crate::logic::skills::skills().xp.clone();
        let base = r.xp.map_or(
            x.prof_craft_base + x.prof_craft_per_level * f32::from(r.level),
            |v| v as f32,
        );
        let lvl = self.character.skill_level(&r.skill);
        let each = crate::logic::skills::xp::scaled(crate::logic::skills::skills(), base, lvl);
        let total = each * count as f32 + each * 0.2 * batch.fine as f32;
        self.skills_grant_now(&r.skill.clone(), total.round() as u32);
        godot_print!(
            "[prof] crafted {} x{count} fine={} saved={} extra={} xp={}+{:.0} focus={focus:?}",
            r.id,
            batch.fine,
            batch.saved,
            batch.extra,
            r.skill,
            total
        );
        let item = r.out.item.or(r.out.gear);
        self.on_crafted(&r.id.clone(), &r.skill.clone(), item, count);
        // Feasts are eaten on the spot by everyone nearby.
        if let Some(Crafted::Feast(id)) = batch.made.first() {
            let id = *id;
            let fine = batch.fine > 0;
            if let Some(mut s) = self.session.take() {
                self.prof_feast(&mut s, id, fine);
                self.session = Some(s);
            }
        }
        let what = match batch.made.first() {
            Some(Crafted::Item(it)) => {
                let n = batch.units();
                format!(
                    "{}{} x{n}",
                    if batch.fine > 0 { "Fine " } else { "" },
                    item_name(it.def)
                )
            }
            Some(Crafted::Dye(_) | Crafted::Cosmetic(_)) => format!("{} unlocked", r.name()),
            Some(Crafted::Furnishing(_)) => format!("{} made: it waits in your lodging", r.name()),
            Some(Crafted::Feast(_)) => format!("{} served", r.name()),
            None => r.name(),
        };
        let mut msg = format!("Made {what}");
        if batch.saved > 0 {
            msg.push_str(&format!(" (saved {} ingredient(s))", batch.saved));
        }
        let sound = match r.stations.first().map(String::as_str) {
            Some("kitchen" | "campfire") => "prof_craft_cook",
            Some("still") => "prof_craft_brew",
            _ => "forge_craft_prof",
        };
        Ok((sound, msg))
    }

    pub(super) fn prof_station_hint(&self, screen: Screen) -> Vec<(String, Color)> {
        let p = prof();
        let def = p.station(screen.station_id());
        let skill = def.map_or("", |d| d.skill.as_str());
        let sk = crate::logic::skills::skills();
        let name = sk.skill(skill).map_or(skill.to_owned(), |s| s.name.clone());
        let mut out = vec![
            (
                def.map_or(String::new(), |d| d.blurb.clone()),
                theme::text(),
            ),
            (
                format!("Your {name}: {}", self.character.skill_level(skill)),
                theme::COL_ACCENT,
            ),
            (
                "Make a batch, or focus for a fine batch (+20%).".to_owned(),
                theme::dim(),
            ),
        ];
        if screen == Screen::Camp {
            out.push((
                "Feasts feed everyone near the fire.".to_owned(),
                theme::good(),
            ));
        }
        out.push((String::new(), theme::dim()));
        out.push((crate::nodes::prefs::menu_hint(false), theme::dim()));
        out
    }

    pub(super) fn prof_experiment_lines(&self) -> Vec<(String, Color)> {
        let station = self.prof_screen().map_or("kitchen", |s| s.station_id());
        let mut out = vec![
            ("Experiment".to_owned(), theme::COL_ACCENT),
            (
                "Uses one of each ingredient of something new".to_owned(),
                theme::text(),
            ),
            (
                "you could make here, if you carry them all.".to_owned(),
                theme::text(),
            ),
        ];
        match pcraft::experiment_hint(&self.character, self.acct(), station) {
            Some(h) => out.push((h, theme::dim())),
            None => out.push((
                "Nothing left to discover at your level.".to_owned(),
                theme::dim(),
            )),
        }
        out
    }

    /// Extra detail lines for a professions recipe (or hides an undiscovered one).
    pub(super) fn prof_recipe_extra(&self, r: &Recipe) -> Vec<(String, Color)> {
        let c = &self.character;
        let acct = self.acct();
        let mut out = Vec::new();
        if !crafting::is_known(acct, r) {
            out.push(("Not discovered yet".to_owned(), theme::bad()));
            return out;
        }
        let n = pcraft::max_batch(c, acct, r);
        out.push((
            format!("You can make {n} now"),
            if n > 0 { theme::good() } else { theme::dim() },
        ));
        let b = pcraft::bonus_for(c, r);
        if b.yield_pct > 0 || b.input_save_pct > 0 || b.quality_pct > 0 {
            out.push((
                format!(
                    "Tree: {}% extra, {}% saved, {}% fine",
                    b.yield_pct, b.input_save_pct, b.quality_pct
                ),
                theme::dim(),
            ));
        }
        if let Some(f) = r.out.feast
            && let Some(cd) = prof().consumable(f)
            && cd.kind == ConsumableKind::Feast
        {
            for l in cd.effects.describe() {
                out.push((format!("Party: {l}"), theme::good()));
            }
            out.push((
                "Everyone near the fire eats it at once".to_owned(),
                theme::dim(),
            ));
        }
        out
    }

    /// Per frame (also while the game is paused under a station): the focus hit.
    pub(super) fn prof_frame(&mut self, dt: f32) {
        self.prof_test_frame(dt);
        let station_open = self.station_is_open();
        let Some(s) = &mut self.session else {
            return;
        };
        let Some(mut f) = s.prof.focus.take() else {
            return;
        };
        if !station_open {
            f.free();
            return;
        }
        // (The screen is rebuilt after every action: keep it hidden under the focus bar.)
        self.station_set_visible(false);
        let i = Input::singleton();
        if i.is_action_just_pressed("ui_cancel") {
            f.free();
            self.station_set_visible(true);
            return;
        }
        f.t += dt;
        let bot = self.opts.prof_bot || self.prof_test_running();
        let press = if bot {
            // (Screenshots: let the bar sweep a moment first.)
            f.game.bot() && (f.t > 0.8 || self.opts.prof_shots.is_none())
        } else {
            i.is_action_just_pressed("attack") || i.is_action_just_pressed("jump")
        };
        // Too slow: it counts as a miss.
        let timing = crate::nodes::prefs::timing();
        let slow = crate::logic::assist::check_dt(dt, timing);
        let hit = f
            .game
            .tick(slow, press)
            .or((f.t > 6.0 * timing).then_some(Hit::Miss));
        f.show();
        let Some(hit) = hit else {
            if let Some(s) = &mut self.session {
                s.prof.focus = Some(f);
            }
            return;
        };
        let (recipe, n) = (f.recipe, f.n);
        f.free();
        self.station_set_visible(true);
        godot_print!("[prof] focus hit: {hit:?}");
        let sound = match hit {
            Hit::Perfect => crate::logic::audio::ev::RARE_ITEM,
            Hit::Good => crate::logic::audio::ev::ITEM,
            Hit::Miss => crate::logic::audio::ev::UI_CANCEL,
        };
        crate::nodes::audio::play(sound);
        let msg = match self.prof_craft_now(recipe, n, Some(hit)) {
            Ok((_, m)) => {
                let tag = match hit {
                    Hit::Perfect => "Perfect! ",
                    Hit::Good => "",
                    Hit::Miss => "Off the mark. ",
                };
                format!("{tag}{m}")
            }
            Err(m) => m,
        };
        self.station_message(msg);
    }
}

fn item_name(d: u16) -> &'static str {
    crate::logic::items::item_def(d).map_or("?", |d| d.name)
}
