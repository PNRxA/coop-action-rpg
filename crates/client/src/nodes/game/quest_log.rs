//! Character menu -> **Quests**: the quest log. Left, the list (main story first, then side
//! quests, then what people around town have offered, then finished ones); right, the
//! selected quest: giver, summary, the current step's objectives with progress, rewards, and
//! a button to track it in the HUD.

use godot::classes::control::SizeFlags;
use godot::classes::{Button, HBoxContainer, Label, RichTextLabel, ScrollContainer, VBoxContainer};
use godot::prelude::*;

use super::Game;
use super::menus::{Focus, Menu};
use crate::logic::items::item_def;
use crate::logic::party::far_above;
use crate::logic::quests::data::QuestKind;
use crate::logic::quests::places::leads_to;
use crate::logic::quests::quests;
use crate::logic::quests::text::{fill_keys, reward_lines, step_lines};
use crate::logic::skills::skills;
use crate::logic::way;
use crate::nodes::theme;

/// A row of the quest list.
#[derive(Debug, Clone, PartialEq)]
enum Row {
    Header(&'static str),
    Quest(String),
}

impl Game {
    /// The list rows: active main, active side, offered (with the NPC to ask), done.
    fn quest_rows(&self) -> Vec<Row> {
        let cat = quests();
        let q = &self.character.quests;
        let mut main: Vec<_> = q.active.keys().filter_map(|id| cat.quest(id)).collect();
        main.sort_by_key(|d| (d.kind, d.order, d.name.clone()));
        let mut rows = Vec::new();
        if !main.is_empty() {
            rows.push(Row::Header("Active"));
            rows.extend(main.iter().map(|d| Row::Quest(d.id.clone())));
        }
        let mut offered: Vec<_> = cat
            .quests
            .values()
            .filter(|d| {
                d.kind == QuestKind::Side
                    && !q.is_active(&d.id)
                    && !q.is_done(&d.id)
                    && d.available.as_ref().is_some_and(|c| {
                        q.check(cat, c, &super::quests::CharWorld(&self.character))
                    })
            })
            .collect();
        offered.sort_by_key(|d| d.name.clone());
        if !offered.is_empty() {
            rows.push(Row::Header("Offered around town"));
            rows.extend(offered.iter().map(|d| Row::Quest(d.id.clone())));
        }
        let mut done: Vec<_> = q.done.iter().filter_map(|id| cat.quest(id)).collect();
        done.sort_by_key(|d| (d.kind, d.order, d.name.clone()));
        if !done.is_empty() {
            rows.push(Row::Header("Finished"));
            rows.extend(done.iter().map(|d| Row::Quest(d.id.clone())));
        }
        rows
    }

    pub(super) fn build_quest_tab(&self, m: &mut Menu, body: &mut Gd<HBoxContainer>) {
        let gd = self.to_gd();
        let cat = quests();
        let q = &self.character.quests;
        let rows = self.quest_rows();
        let mut scroll = ScrollContainer::new_alloc();
        scroll.set_custom_minimum_size(Vector2::new(236.0, 268.0));
        scroll.set_horizontal_scroll_mode(godot::classes::scroll_container::ScrollMode::DISABLED);
        let mut list = VBoxContainer::new_alloc();
        list.add_theme_constant_override("separation", 1);
        list.set_h_size_flags(SizeFlags::EXPAND_FILL);
        let mut k = 0usize;
        for r in &rows {
            match r {
                Row::Header(h) => {
                    let mut l = Label::new_alloc();
                    l.set_text(*h);
                    l.set_theme_type_variation("HeaderLabel");
                    list.add_child(&l);
                }
                Row::Quest(id) => {
                    let Some(d) = cat.quest(id) else { continue };
                    let tracked = q.tracked.as_deref() == Some(id.as_str());
                    let tag = match (d.kind, q.is_done(id)) {
                        (_, true) => "  ",
                        (QuestKind::Main, _) => "* ",
                        (QuestKind::Side, _) => "- ",
                    };
                    let mut b = Button::new_alloc();
                    theme::set_row(&mut b, tracked);
                    b.set_text(&format!(
                        "{tag}{}{}",
                        d.name,
                        if tracked { "  (tracked)" } else { "" }
                    ));
                    b.set_text_alignment(godot::global::HorizontalAlignment::LEFT);
                    b.add_theme_font_size_override("font_size", theme::FONT_SMALL);
                    let color = if q.is_done(id) {
                        theme::dim()
                    } else if !q.is_active(id) {
                        theme::text().darkened(0.15)
                    } else if d.kind == QuestKind::Main {
                        theme::COL_ACCENT
                    } else {
                        theme::text()
                    };
                    b.add_theme_color_override("font_color", color);
                    let f = Focus::Quest(k);
                    b.signals()
                        .pressed()
                        .connect_other(&gd, move |g: &mut Self| g.act_track_quest(k));
                    self.connect_focus_pub(&b, f);
                    list.add_child(&b);
                    m.widgets.insert(f, b.upcast());
                    k += 1;
                }
            }
        }
        if k == 0 {
            let mut l = Label::new_alloc();
            l.set_text("No quests yet. Talk to people!");
            l.set_theme_type_variation("DimLabel");
            list.add_child(&l);
        }
        scroll.add_child(&list);
        body.add_child(&scroll);

        let mut right = VBoxContainer::new_alloc();
        right.set_h_size_flags(SizeFlags::EXPAND_FILL);
        let mut rt = RichTextLabel::new_alloc();
        rt.set_fit_content(false);
        rt.set_custom_minimum_size(Vector2::new(340.0, 268.0));
        rt.set_v_size_flags(SizeFlags::EXPAND_FILL);
        right.add_child(&rt);
        body.add_child(&right);
        m.details = Some(rt);
    }

    /// Details for the quest at list index `k`.
    pub(super) fn quest_details(&self, k: usize) -> Vec<(String, Color)> {
        let cat = quests();
        let q = &self.character.quests;
        let ids: Vec<String> = self
            .quest_rows()
            .into_iter()
            .filter_map(|r| match r {
                Row::Quest(id) => Some(id),
                Row::Header(_) => None,
            })
            .collect();
        let Some(d) = ids.get(k).and_then(|id| cat.quest(id)) else {
            return vec![("Pick a quest on the left.".into(), theme::dim())];
        };
        let giver = cat
            .npc(&d.giver)
            .map_or(d.giver.clone(), |n| n.name.clone());
        let kind = match d.kind {
            QuestKind::Main if d.act > 0 => format!("Main story, act {}", d.act),
            QuestKind::Main => "Main story".to_owned(),
            QuestKind::Side => "Side quest".to_owned(),
        };
        let mut v = vec![
            (d.name.clone(), theme::COL_ACCENT),
            (format!("{kind}  -  from {giver}"), theme::dim()),
        ];
        // (Near the top: read aloud says the first lines.)
        v.extend(self.quest_way_lines(&d.id));
        v.extend([
            (d.summary.clone(), theme::text()),
            (String::new(), theme::text()),
        ]);
        if let Some(p) = q.active.get(&d.id) {
            let step = &d.steps[p.step];
            v.push((
                format!("Step {}/{}: {}", p.step + 1, d.steps.len(), step.text),
                theme::COL_ACCENT,
            ));
            for (text, done, opt) in step_lines(d, p, &|i| self.in_bag_and_stash(i)) {
                let text = fill_keys(&text, &crate::nodes::prefs::key_label);
                let c = if done {
                    theme::good()
                } else if opt {
                    theme::dim()
                } else {
                    theme::text()
                };
                v.push((format!(" {} {text}", if done { "+" } else { "-" }), c));
            }
            if p.failed {
                v.push((
                    format!(" Out of time: ask {giver} to try again."),
                    theme::bad(),
                ));
            }
        } else if q.is_done(&d.id) {
            v.push(("Finished.".into(), theme::good()));
        } else {
            v.push((format!("Ask {giver} about it."), theme::dim()));
        }
        let rewards = reward_lines(
            &d.rewards,
            &|i| item_def(i).map_or(format!("#{i}"), |x| x.name.to_owned()),
            &|s| skills().skill(s).map_or(s.to_owned(), |x| x.name.clone()),
            &|kind, id| match kind {
                "title" => crate::logic::compendium::title_name(id)
                    .unwrap_or(id)
                    .to_owned(),
                "dye" => crate::logic::cosmetics::DYE_CATALOG
                    .iter()
                    .find(|x| x.id == id)
                    .map_or(id, |x| x.name)
                    .to_owned(),
                "zone" => (self.session.as_ref())
                    .and_then(|s| s.zone.world.zone(id))
                    .map_or(id, |z| &z.name)
                    .to_owned(),
                _ => id.to_owned(),
            },
        );
        if !rewards.is_empty() {
            v.push((String::new(), theme::text()));
            v.push(("Rewards".into(), theme::COL_ACCENT));
            v.push((format!(" {}", rewards.join(", ")), theme::COL_COIN));
        }
        if q.is_active(&d.id) {
            v.push((String::new(), theme::text()));
            v.push(("Enter / (A): track in the HUD".into(), theme::dim()));
        }
        v
    }

    /// Where a quest leads, and how strong the foes are there (nothing if nobody lives there).
    fn quest_way_lines(&self, id: &str) -> Vec<(String, Color)> {
        const SOME: usize = 3;
        let q = &self.character.quests;
        let Some(s) = self.session.as_ref().filter(|_| !q.is_done(id)) else {
            return Vec::new();
        };
        let (w, been) = (
            super::quests::CharWorld(&self.character),
            &s.zone.progress.discovered,
        );
        let world = &s.zone.world;
        let mine = self.character.combat_level();
        let zones = leads_to(quests(), q, &w, world, been, id);
        let zones = zones.iter().filter_map(|z| world.zone(z));
        let fought: Vec<_> = zones.filter(|z| way::foes(z).is_some()).collect();
        let mut v: Vec<(String, Color)> = (fought.iter().take(SOME))
            .map(|z| {
                let far = way::foes(z).is_some_and(|f| far_above(f, mine));
                let c = if far { theme::bad() } else { theme::dim() };
                (format!("Leads to {}", way::in_words(z, mine)), c)
            })
            .collect();
        if fought.len() > SOME {
            v.push((format!("and to {} more", fought.len() - SOME), theme::dim()));
        }
        if let Some((line, _)) = v.first() {
            godot_print!("[quest] log: {id}: {line}");
        }
        v
    }

    /// Tracks the quest at list index `k` in the HUD (if active).
    pub(super) fn act_track_quest(&mut self, k: usize) {
        let ids: Vec<String> = self
            .quest_rows()
            .into_iter()
            .filter_map(|r| match r {
                Row::Quest(id) => Some(id),
                Row::Header(_) => None,
            })
            .collect();
        let Some(id) = ids.get(k) else { return };
        if self.character.quests.is_active(id) {
            self.character.quests.tracked = Some(id.clone());
            crate::nodes::audio::play(crate::logic::audio::ev::UI_CONFIRM);
            godot_print!("[quest] tracking {id}");
            self.menu_message(format!(
                "Tracking {}",
                quests().quest(id).map_or(id.as_str(), |d| d.name.as_str())
            ));
        }
        if let Some(m) = &mut self.rpg.menu {
            m.focus = Focus::Quest(k);
        }
        self.after_change();
    }
}
