//! Character menu tab "Skills": every skill with its level and XP bar; selecting one opens its
//! tree (nodes on a grid, links, ranks, costs, requirements, exclusive choices) where pressing a
//! node learns a rank and "Respec" refunds the tree. Also the skills summary on the Character
//! tab and the `--skills-shot` screenshot tour. Kept apart from `menus.rs`, which only routes
//! the tab, its focus targets and their details here.

use godot::classes::control::{MouseFilter, SizeFlags};
use godot::classes::{
    Button, ColorRect, Control, GridContainer, HBoxContainer, Label, Line2D, PanelContainer,
    ProgressBar, TextureRect, VBoxContainer,
};
use godot::prelude::*;

use coop_protocol::Rarity;

use super::Game;
use super::menus::{Focus, Menu, Tab};
use crate::logic::skills::data::{NodeDef, SkillDef, TREE_COLS, TREE_ROWS};
use crate::logic::skills::effects::{describe_node, node_icon};
use crate::logic::skills::{BuyError, skills};
use crate::nodes::theme;

/// Tree canvas size and grid cell (the 5 x 7 node grid).
const TREE_W: f32 = 380.0;
const TREE_H: f32 = 252.0;
const CELL_W: f32 = TREE_W / TREE_COLS as f32;
const CELL_H: f32 = TREE_H / TREE_ROWS as f32;
const NODE: f32 = 22.0;

fn label(text: &str, variation: &str) -> Gd<Label> {
    let mut l = Label::new_alloc();
    l.set_text(text);
    if !variation.is_empty() {
        l.set_theme_type_variation(variation);
    }
    l.set_mouse_filter(MouseFilter::IGNORE);
    l
}

fn small(text: &str, color: Color) -> Gd<Label> {
    let mut l = label(text, "DimLabel");
    l.add_theme_font_size_override("font_size", theme::FONT_SMALL);
    l.add_theme_color_override("font_color", color);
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

fn button(text: &str) -> Gd<Button> {
    let mut b = Button::new_alloc();
    b.set_text(text);
    crate::nodes::ui::add_sounds(&b);
    b
}

pub(super) fn xp_bar(frac: f64, w: f32, h: f32) -> Gd<ProgressBar> {
    let mut b = ProgressBar::new_alloc();
    // Plain flat styles: the HUD's textured bar needs more height than these thin bars have.
    let mut bg = godot::classes::StyleBoxFlat::new_gd();
    bg.set_bg_color(theme::alpha(theme::COL_PIT, 0.9));
    let mut fill = godot::classes::StyleBoxFlat::new_gd();
    fill.set_bg_color(theme::COL_XP);
    b.add_theme_stylebox_override("background", &bg);
    b.add_theme_stylebox_override("fill", &fill);
    b.set_show_percentage(false);
    b.set_custom_minimum_size(Vector2::new(w, h));
    b.set_size(Vector2::new(w, h));
    b.set_max(1.0);
    b.set_step(0.0);
    b.set_value(frac);
    b.set_mouse_filter(MouseFilter::IGNORE);
    b
}

fn icon(key: &str, pos: Vector2) -> Gd<TextureRect> {
    let mut r = TextureRect::new_alloc();
    if let Some(t) = theme::icon_by_key(key) {
        r.set_texture(&t);
    }
    r.set_position(pos);
    r.set_mouse_filter(MouseFilter::IGNORE);
    r
}

/// How a node looks: bought (rank / max), can be bought now, or why not.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NodeState {
    Maxed,
    Bought,
    Available,
    /// Rules allow it but there are no points.
    NoPoints,
    Locked,
    Excluded,
}

fn node_state(g: &Game, def: &SkillDef, n: &NodeDef) -> NodeState {
    let s = &g.character.skills;
    let r = s.rank(&def.id, &n.id);
    if r >= n.ranks {
        return NodeState::Maxed;
    }
    match s.can_buy(&def.id, &n.id) {
        Ok(()) if r > 0 => NodeState::Bought,
        Ok(()) => NodeState::Available,
        Err(BuyError::NoPoints(_)) if r > 0 => NodeState::Bought,
        Err(BuyError::NoPoints(_)) => NodeState::NoPoints,
        Err(BuyError::Excluded(_)) => NodeState::Excluded,
        Err(_) if r > 0 => NodeState::Bought,
        Err(_) => NodeState::Locked,
    }
}

fn cell_center(n: &NodeDef) -> Vector2 {
    Vector2::new(
        (f32::from(n.pos.0) + 0.5) * CELL_W,
        f32::from(n.pos.1) * CELL_H + NODE / 2.0 + 2.0,
    )
}

impl Game {
    // -- Character tab summary -------------------------------------------------------------------

    pub(super) fn build_sheet_skills(&self, m: &mut Menu, col: &mut Gd<VBoxContainer>) {
        let c = &self.character;
        col.add_child(&label("Skills", "HeaderLabel"));
        let mut l = label(
            &format!(
                "Combat level {}   Total level {}",
                c.combat_level(),
                c.total_level()
            ),
            "",
        );
        l.add_theme_color_override("font_color", theme::COL_ACCENT);
        col.add_child(&l);
        let unspent = c.skills.unspent_total();
        let mut u = label(&format!("Unspent tree points: {unspent}"), "");
        if unspent > 0 {
            u.add_theme_color_override("font_color", theme::COL_ACCENT);
        }
        col.add_child(&u);
        let cat = skills();
        for (num, lvl) in c.skills.top(5) {
            if let Some(d) = cat.skill_by_num(num) {
                let mut row = hbox(3);
                row.add_child(&icon(&d.icon_key(), Vector2::ZERO));
                row.add_child(&label(&format!("{} {lvl}", d.name), "DimLabel"));
                col.add_child(&row);
            }
        }
        let open = button("Open Skills");
        let gd = self.to_gd();
        open.signals()
            .pressed()
            .connect_other(&gd, |g: &mut Self| g.menu_set_tab(Tab::Skills));
        col.add_child(&open);
        m.widgets.insert(Focus::SkillButton(9), open.upcast());
        col.add_child(&label(
            "Everything you do trains a skill. Each level\ngives a point for that skill's own tree.",
            "DimLabel",
        ));
    }

    // -- Skills tab --------------------------------------------------------------------------------

    pub(super) fn build_skills_tab(&self, m: &mut Menu, body: &mut Gd<HBoxContainer>) {
        match m.skill_open {
            Some(i) if i < skills().skills.len() => self.build_tree(m, body, i),
            _ => self.build_skill_list(m, body),
        }
        // Details column.
        let mut side = PanelContainer::new_alloc();
        side.set_theme_type_variation("InsetPanel");
        side.set_h_size_flags(SizeFlags::EXPAND_FILL);
        let mut dcol = vbox(4);
        // Fills the side panel and scrolls: long node texts used to run past its bottom.
        let rt = theme::details_text(150.0, 1);
        dcol.add_child(&rt);
        side.add_child(&dcol);
        body.add_child(&side);
        m.details = Some(rt);
    }

    fn build_skill_list(&self, m: &mut Menu, body: &mut Gd<HBoxContainer>) {
        let gd = self.to_gd();
        let c = &self.character;
        let mut left = vbox(3);
        left.add_child(&label(
            &format!(
                "Combat {}   Total {}   {}",
                c.combat_level(),
                c.total_level(),
                c.skills.to_spend_line()
            ),
            "HeaderLabel",
        ));
        let mut grid = GridContainer::new_alloc();
        grid.set_columns(3);
        grid.add_theme_constant_override("h_separation", 3);
        grid.add_theme_constant_override("v_separation", 3);
        for (i, def) in skills().skills.iter().enumerate() {
            let lvl = c.skills.level(&def.id);
            let (cur, need) = c.skills.progress(&def.id);
            let frac = if need == 0 {
                1.0
            } else {
                f64::from(cur) / f64::from(need)
            };
            let mut b = Button::new_alloc();
            crate::nodes::ui::add_sounds(&b);
            // (Nine rows and the line under them just fit.)
            b.set_custom_minimum_size(Vector2::new(136.0, 26.0));
            b.add_child(&icon(&def.icon_key(), Vector2::new(4.0, 5.0)));
            let mut name = label(&def.name, "");
            name.set_position(Vector2::new(23.0, 5.0));
            name.set_size(Vector2::new(80.0, 12.0));
            name.set_clip_text(true);
            b.add_child(&name);
            let mut lv = label(&lvl.to_string(), "");
            lv.add_theme_color_override("font_color", theme::COL_ACCENT);
            lv.set_horizontal_alignment(godot::global::HorizontalAlignment::RIGHT);
            lv.set_position(Vector2::new(100.0, 5.0));
            lv.set_size(Vector2::new(32.0, 12.0));
            b.add_child(&lv);
            let mut bar = xp_bar(frac, 108.0, 3.0);
            bar.set_position(Vector2::new(23.0, 19.0));
            b.add_child(&bar);
            let unspent = c.skills.unspent(&def.id);
            if unspent > 0 {
                let mut u = small(&format!("+{unspent}"), theme::good());
                // Left of the level, on the same line.
                u.set_position(Vector2::new(80.0, 5.0));
                u.set_size(Vector2::new(34.0, 8.0));
                u.set_horizontal_alignment(godot::global::HorizontalAlignment::RIGHT);
                b.add_child(&u);
            }
            b.set_tooltip_text(&format!("{} {lvl}", def.name));
            let id = def.id.clone();
            b.signals()
                .pressed()
                .connect_other(&gd, move |g: &mut Self| {
                    g.act_open_tree(&id);
                });
            self.connect_skills_focus(&b, Focus::Skill(i));
            grid.add_child(&b);
            m.widgets.insert(Focus::Skill(i), b.upcast());
        }
        left.add_child(&grid);
        left.add_child(&label(
            "Select a skill to open its tree. Weapon trees work with that weapon.",
            "DimLabel",
        ));
        body.add_child(&left);
    }

    fn build_tree(&self, m: &mut Menu, body: &mut Gd<HBoxContainer>, i: usize) {
        let gd = self.to_gd();
        let c = &self.character;
        let def = &skills().skills[i];
        let mut left = vbox(2);
        // Header: icon, name + level, XP, points, back / respec.
        let mut head = hbox(4);
        head.add_child(&icon(&def.icon_key(), Vector2::ZERO));
        let lvl = c.skills.level(&def.id);
        let mut t = label(&format!("{} {lvl}", def.name), "HeaderLabel");
        t.add_theme_color_override("font_color", theme::COL_ACCENT);
        head.add_child(&t);
        let (cur, need) = c.skills.progress(&def.id);
        let mut bar_box = godot::classes::CenterContainer::new_alloc();
        bar_box.add_child(&xp_bar(
            if need == 0 {
                1.0
            } else {
                f64::from(cur) / f64::from(need)
            },
            60.0,
            4.0,
        ));
        head.add_child(&bar_box);
        let mut xpl = small(
            &if need == 0 {
                "max".to_owned()
            } else {
                format!("{}%", cur * 100 / need.max(1))
            },
            theme::COL_DIM,
        );
        xpl.set_tooltip_text(&format!("{cur}/{need} XP"));
        head.add_child(&xpl);
        let unspent = c.skills.unspent(&def.id);
        let mut pts = label(&format!("Points {unspent}"), "");
        pts.add_theme_color_override(
            "font_color",
            if unspent > 0 {
                theme::good()
            } else {
                theme::COL_DIM
            },
        );
        head.add_child(&pts);
        let mut spacer = Control::new_alloc();
        spacer.set_h_size_flags(SizeFlags::EXPAND_FILL);
        head.add_child(&spacer);
        let back = button("Back");
        back.signals()
            .pressed()
            .connect_other(&gd, |g: &mut Self| g.act_close_tree());
        self.connect_skills_focus(&back, Focus::SkillButton(0));
        head.add_child(&back);
        m.widgets.insert(Focus::SkillButton(0), back.upcast());
        let mut respec = button(if m.confirm_respec {
            "Really respec?"
        } else {
            "Respec"
        });
        if m.confirm_respec {
            respec.add_theme_color_override("font_color", theme::bad());
        }
        respec.set_disabled(c.skills.points_spent(&def.id) == 0);
        respec
            .signals()
            .pressed()
            .connect_other(&gd, |g: &mut Self| {
                g.act_respec_open();
            });
        self.connect_skills_focus(&respec, Focus::SkillButton(1));
        head.add_child(&respec);
        m.widgets.insert(Focus::SkillButton(1), respec.upcast());
        head.set_custom_minimum_size(Vector2::new(TREE_W, 0.0));
        left.add_child(&head);

        // The tree canvas.
        let mut canvas = Control::new_alloc();
        canvas.set_custom_minimum_size(Vector2::new(TREE_W, TREE_H));
        canvas.set_clip_contents(true);
        let mut back_rect = ColorRect::new_alloc();
        back_rect.set_color(theme::alpha(theme::COL_PIT, 0.55));
        back_rect.set_size(Vector2::new(TREE_W, TREE_H));
        back_rect.set_mouse_filter(MouseFilter::IGNORE);
        canvas.add_child(&back_rect);
        // Row level marks on the left edge.
        let mut seen_rows = std::collections::BTreeMap::new();
        for n in &def.tree {
            let e = seen_rows.entry(n.pos.1).or_insert(n.req);
            *e = (*e).min(n.req);
        }
        for (row, req) in seen_rows {
            let mut l = small(
                &format!("{req}"),
                if lvl >= req {
                    theme::COL_DIM
                } else {
                    theme::COL_IRON
                },
            );
            l.set_position(Vector2::new(2.0, f32::from(row) * CELL_H + 1.0));
            canvas.add_child(&l);
        }
        // Links first (under the nodes).
        for n in &def.tree {
            for p in &n.parents {
                let Some(pd) = def.node(p) else { continue };
                let (a, b) = (cell_center(pd), cell_center(n));
                let pr = c.skills.rank(&def.id, &pd.id) > 0;
                let nr = c.skills.rank(&def.id, &n.id) > 0;
                let col = if pr && nr {
                    theme::COL_ACCENT
                } else if pr {
                    theme::COL_IRON
                } else {
                    theme::COL_IRON_DARK
                };
                let mut line = Line2D::new_alloc();
                line.add_point(a + Vector2::new(0.0, NODE / 2.0));
                line.add_point(b - Vector2::new(0.0, NODE / 2.0));
                line.set_width(if pr && nr { 2.0 } else { 1.0 });
                line.set_default_color(col);
                canvas.add_child(&line);
            }
        }
        // "or" between members of an exclusive group (same row).
        let mut groups: std::collections::BTreeMap<&str, Vec<&NodeDef>> = Default::default();
        for n in &def.tree {
            if let Some(g) = &n.group {
                groups.entry(g.as_str()).or_default().push(n);
            }
        }
        for members in groups.values() {
            for w in members.windows(2) {
                let (a, b) = (cell_center(w[0]), cell_center(w[1]));
                let mid = (a + b) / 2.0;
                let mut l = small("or", theme::bad());
                l.set_horizontal_alignment(godot::global::HorizontalAlignment::CENTER);
                l.set_position(mid - Vector2::new(10.0, 5.0));
                l.set_size(Vector2::new(20.0, 10.0));
                canvas.add_child(&l);
            }
        }
        // Nodes.
        for (k, n) in def.tree.iter().enumerate() {
            let st = node_state(self, def, n);
            let rank = c.skills.rank(&def.id, &n.id);
            let ctr = cell_center(n);
            let mut b = Button::new_alloc();
            crate::nodes::ui::add_sounds(&b);
            b.set_theme_type_variation("SlotButton");
            b.set_position(ctr - Vector2::new(NODE / 2.0, NODE / 2.0));
            b.set_custom_minimum_size(Vector2::new(NODE, NODE));
            b.set_size(Vector2::new(NODE, NODE));
            let frame = match st {
                NodeState::Maxed => Some(Rarity::Legendary),
                NodeState::Bought => Some(Rarity::Rare),
                NodeState::Available => Some(Rarity::Uncommon),
                NodeState::NoPoints => Some(Rarity::Common),
                NodeState::Locked | NodeState::Excluded => None,
            };
            let sb = theme::slot_style(frame);
            b.add_theme_stylebox_override("normal", &sb);
            b.add_theme_stylebox_override("hover", &sb);
            if let Some(t) = theme::icon_by_key(&node_icon(n)) {
                b.set_button_icon(&t);
                b.set_icon_alignment(godot::global::HorizontalAlignment::CENTER);
            }
            b.set_modulate(match st {
                NodeState::Locked => theme::TINT_LOCKED,
                NodeState::Excluded => Color::from_rgba(0.7, 0.4, 0.4, 0.8),
                NodeState::NoPoints => Color::from_rgba(0.85, 0.85, 0.85, 1.0),
                _ => Color::WHITE,
            });
            b.set_tooltip_text(&n.name);
            let state = match st {
                NodeState::Maxed => "complete",
                NodeState::Bought => "learned, more ranks to learn",
                NodeState::Available => "can be learned",
                NodeState::NoPoints => "no points",
                NodeState::Locked => "locked",
                NodeState::Excluded => "closed by another choice",
            };
            let said = format!("{}, {rank}/{}, {state}", n.name, n.ranks);
            crate::nodes::speech::name(&mut b, &said);
            let skill = def.id.clone();
            let node = n.id.clone();
            b.signals()
                .pressed()
                .connect_other(&gd, move |g: &mut Self| {
                    g.act_buy_node(&skill, &node, k);
                });
            self.connect_skills_focus(&b, Focus::Node(k));
            canvas.add_child(&b);
            m.widgets.insert(Focus::Node(k), b.upcast());
            // Name and rank under the node (the rank used to sit beside the node, where the
            // row above's names ran into it).
            let text = if n.ranks > 1 || rank > 0 {
                format!("{} {rank}/{}", n.name, n.ranks)
            } else {
                n.name.clone()
            };
            let mut nl = small(
                &text,
                match st {
                    NodeState::Maxed | NodeState::Bought => theme::COL_ACCENT,
                    NodeState::Available => theme::COL_TEXT,
                    _ => theme::COL_DIM,
                },
            );
            // Centred under the node, whole; nodes in a row are at least two columns apart, so
            // names may spill into the gap. (Clear of the row level marks on the left edge.)
            let tw = theme::small_text_width(&text) + 2.0;
            let w = (CELL_W * 1.8).max(tw).round();
            let x = (ctr.x - w / 2.0).clamp(18.0, TREE_W - w);
            let y = ctr.y + NODE / 2.0 + 3.0;
            nl.set_horizontal_alignment(godot::global::HorizontalAlignment::CENTER);
            nl.set_clip_text(true);
            nl.set_position(Vector2::new(x, y));
            nl.set_size(Vector2::new(w, 9.0));
            // The branch lines, gold once bought, pass under the name instead of striking it out.
            let mut strip = ColorRect::new_alloc();
            strip.set_color(theme::alpha(theme::COL_PIT, 0.9));
            strip.set_position(Vector2::new((x + (w - tw) / 2.0).round(), y + 1.0));
            strip.set_size(Vector2::new(tw.round(), 9.0));
            strip.set_mouse_filter(MouseFilter::IGNORE);
            canvas.add_child(&strip);
            canvas.add_child(&nl);
        }
        left.add_child(&canvas);
        body.add_child(&left);
    }

    fn connect_skills_focus(&self, b: &Gd<Button>, f: Focus) {
        let gd = self.to_gd();
        b.signals()
            .focus_entered()
            .connect_other(&gd, move |g: &mut Self| g.menu_hover(f));
        b.signals()
            .mouse_entered()
            .connect_other(&gd, move |g: &mut Self| g.menu_hover(f));
    }

    /// Details column for the Skills tab.
    pub(super) fn skills_details(&self, f: Focus) -> Vec<(String, Color)> {
        let c = &self.character;
        let cat = skills();
        let open = self.rpg.menu.as_ref().and_then(|m| m.skill_open);
        let dim = |s: String| (s, theme::COL_DIM);
        let txt = |s: String| (s, theme::COL_TEXT);
        let mut out = Vec::new();
        match f {
            Focus::Skill(i) => {
                let Some(d) = cat.skills.get(i) else {
                    return out;
                };
                let lvl = c.skills.level(&d.id);
                out.push((format!("{} {lvl}", d.name), theme::COL_ACCENT));
                out.push(txt(d.blurb.clone()));
                out.push(dim(format!("Trained by: {}", d.sources)));
                let (cur, need) = c.skills.progress(&d.id);
                if need > 0 {
                    out.push(txt(format!("XP {cur}/{need} to level {}", lvl + 1)));
                } else {
                    out.push(("Mastered (max level)".to_owned(), theme::good()));
                }
                out.push(txt(format!(
                    "Tree: {} spent, {} unspent",
                    c.skills.points_spent(&d.id),
                    c.skills.unspent(&d.id)
                )));
                if let Some(cl) = d.class {
                    let wielding = c.wielded() == Some(cl);
                    out.push((
                        if wielding {
                            "Tree active: you wield this weapon".to_owned()
                        } else {
                            format!("Tree applies while wielding a {}", cl.name().to_lowercase())
                        },
                        if wielding {
                            theme::good()
                        } else {
                            theme::COL_DIM
                        },
                    ));
                }
                out.push(dim("Enter / (A): open the tree".into()));
            }
            Focus::Node(k) => {
                let Some(d) = open.and_then(|i| cat.skills.get(i)) else {
                    return out;
                };
                let Some(n) = d.tree.get(k) else {
                    return out;
                };
                let rank = c.skills.rank(&d.id, &n.id);
                out.push((n.name.clone(), theme::COL_ACCENT));
                out.push(dim(format!(
                    "Rank {rank}/{}   Cost {} point{} per rank",
                    n.ranks,
                    n.cost,
                    if n.cost == 1 { "" } else { "s" }
                )));
                if !n.blurb.is_empty() {
                    out.push(txt(n.blurb.clone()));
                }
                if rank > 0 {
                    out.push(dim("Now:".into()));
                    for l in describe_node(n, rank, d.class) {
                        out.push((format!("  {l}"), theme::good()));
                    }
                }
                if rank < n.ranks {
                    out.push(dim(if rank == 0 {
                        "Learn:".into()
                    } else {
                        "Next rank:".into()
                    }));
                    for l in describe_node(n, rank + 1, d.class) {
                        out.push((format!("  {l}"), theme::COL_TEXT));
                    }
                }
                out.push(dim(format!("Needs {} level {}", d.name, n.req)));
                if let Some(g) = &n.group {
                    let others: Vec<&str> = d
                        .tree
                        .iter()
                        .filter(|o| o.id != n.id && o.group.as_ref() == Some(g))
                        .map(|o| o.name.as_str())
                        .collect();
                    out.push((
                        format!("Choice: not with {}", others.join(", ")),
                        theme::bad(),
                    ));
                }
                match c.skills.can_buy(&d.id, &n.id) {
                    Ok(()) => out.push(("Enter / (A): learn".into(), theme::good())),
                    Err(BuyError::MaxRank) => out.push(("Fully learned".into(), theme::good())),
                    Err(e) => {
                        out.push((format!("Can't yet: {}", e.in_tree(&d.name)), theme::bad()))
                    }
                }
                if d.class.is_some_and(|cl| c.wielded() != Some(cl)) {
                    out.push(dim("(applies while wielding this weapon)".into()));
                }
            }
            Focus::SkillButton(1) => {
                out.push(("Respec".into(), theme::COL_ACCENT));
                out.push(txt(
                    "Refunds every point of this tree for free; abilities it granted leave the bar."
                        .into(),
                ));
            }
            Focus::SkillButton(0) => out.push(dim("Back to the skill list (Esc / (B))".into())),
            _ => {}
        }
        out
    }

    // -- actions (also used by the self-test) ----------------------------------------------------

    /// Opens skill `id`'s tree on the Skills tab.
    pub(super) fn act_open_tree(&mut self, id: &str) -> bool {
        let Some(i) = skills().skills.iter().position(|s| s.id == id) else {
            return false;
        };
        if let Some(m) = &mut self.rpg.menu {
            m.tab = Tab::Skills;
            m.skill_open = Some(i);
            m.confirm_respec = false;
            // Focus the first node that can be bought, else the root.
            let def = &skills().skills[i];
            let k = def
                .tree
                .iter()
                .position(|n| self.character.skills.can_buy(id, &n.id).is_ok())
                .unwrap_or(0);
            m.focus = Focus::Node(k);
        } else {
            return false;
        }
        godot_print!("[ui] skill tree opened: {id}");
        self.menu_rebuild();
        true
    }

    pub(super) fn act_close_tree(&mut self) {
        crate::nodes::audio::play(crate::logic::audio::ev::UI_CANCEL);
        if let Some(m) = &mut self.rpg.menu {
            let i = m.skill_open.take().unwrap_or(0);
            m.confirm_respec = false;
            m.focus = Focus::Skill(i);
        }
        self.menu_rebuild();
    }

    /// Buys a rank of `node` in `skill`'s tree.
    pub(super) fn act_buy_node(&mut self, skill: &str, node: &str, k: usize) -> bool {
        let def = skills().skill(skill);
        let name = def
            .and_then(|d| d.node(node))
            .map_or(node.to_owned(), |n| n.name.clone());
        let ok = match self.character.buy_node(skill, node) {
            Ok(r) => {
                crate::nodes::audio::play("skill_node_learned");
                godot_print!("[skills] bought {skill}/{node} rank {r}");
                self.quest_event_now(crate::logic::quests::QuestEvent::BuyNode {
                    skill: skill.to_owned(),
                });
                self.menu_message(format!("Learned {name} (rank {r})"));
                true
            }
            Err(e) => {
                crate::nodes::audio::play(crate::logic::audio::ev::UI_CANCEL);
                let why = e.in_tree(def.map_or(skill, |d| &d.name));
                self.menu_message(format!("Can't learn {name}: {why}"));
                false
            }
        };
        if let Some(m) = &mut self.rpg.menu {
            m.focus = Focus::Node(k);
            m.confirm_respec = false;
        }
        self.after_change();
        ok
    }

    /// Self-test helper: buys the first node of the open tree that can be bought.
    pub(super) fn act_buy_first_node(&mut self) -> bool {
        let Some(i) = self.rpg.menu.as_ref().and_then(|m| m.skill_open) else {
            return false;
        };
        let def = &skills().skills[i];
        let Some((k, n)) = def
            .tree
            .iter()
            .enumerate()
            .find(|(_, n)| self.character.skills.can_buy(&def.id, &n.id).is_ok())
        else {
            return false;
        };
        let (skill, node) = (def.id.clone(), n.id.clone());
        self.act_buy_node(&skill, &node, k)
    }

    /// Respec of the open tree (asks once).
    pub(super) fn act_respec_open(&mut self) {
        let Some((i, confirm)) = self
            .rpg
            .menu
            .as_ref()
            .and_then(|m| m.skill_open.map(|i| (i, m.confirm_respec)))
        else {
            return;
        };
        if !confirm {
            if let Some(m) = &mut self.rpg.menu {
                m.confirm_respec = true;
                m.focus = Focus::SkillButton(1);
            }
            self.menu_rebuild();
            return;
        }
        let id = skills().skills[i].id.clone();
        let n = self.character.respec(&id);
        godot_print!("[skills] respec {id}: {n} points back");
        self.menu_message(format!("Respec: {n} points back"));
        if let Some(m) = &mut self.rpg.menu {
            m.confirm_respec = false;
            m.focus = Focus::SkillButton(1);
        }
        self.after_change();
    }

    // -- screenshots -------------------------------------------------------------------------------

    /// `--skills-shot=DIR`: skills list, two trees, a level-up toast in play and the HUD
    /// (windowed). Counts physics frames (the sim pauses in solo while the menu is open).
    pub(super) fn skills_shot_tick(&mut self) {
        let Some(dir) = self.opts.skills_shot.clone() else {
            return;
        };
        if self.session.is_none() {
            return;
        }
        self.rpg.skills_shot_frames += 1;
        let f = self.rpg.skills_shot_frames;
        match f {
            200 => {
                // A level-up in play: the toast, the burst, the HUD highlight.
                if let Some(mut s) = self.session.take() {
                    let id = crate::logic::skills::xp::ids::STRIDE;
                    let need = skills().xp_for_level(self.character.skill_level(id) + 1)
                        - self.character.skills.xp(id);
                    self.skills_grant(&mut s, id, need + 5);
                    self.skills_grant(&mut s, crate::logic::skills::xp::ids::GLEANING, 12);
                    self.session = Some(s);
                }
            }
            215 => self.combat_screenshot(&dir, "skills_levelup_toast"),
            240 => self.combat_screenshot(&dir, "skills_hud"),
            260 => {
                self.open_menu(Tab::Skills);
                self.menu_hover(Focus::Skill(2));
            }
            290 => self.combat_screenshot(&dir, "skills_list"),
            300 => {
                let weapon = self
                    .weapon_skill_id()
                    .unwrap_or_else(|| "thornblade".into());
                self.act_open_tree(&weapon);
            }
            330 => self.combat_screenshot(&dir, "skills_tree_weapon"),
            340 => {
                self.act_open_tree("vaulting");
                self.menu_hover(Focus::Node(3));
            }
            370 => self.combat_screenshot(&dir, "skills_tree_vaulting"),
            380 => {
                self.act_open_tree("emberlore");
                self.menu_hover(Focus::Node(6));
            }
            410 => self.combat_screenshot(&dir, "skills_tree_emberlore"),
            420 => {
                self.menu_set_tab(Tab::Character);
            }
            450 => self.combat_screenshot(&dir, "skills_character_tab"),
            460 => self.close_menu(),
            _ => {}
        }
    }
}
