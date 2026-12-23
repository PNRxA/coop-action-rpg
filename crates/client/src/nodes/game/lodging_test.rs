//! Lodging test hooks (smoke stages `lodge-*`, docs/LODGINGS.md#tests):
//!
//! - `--lodge-home`: go into your own lodging once the session starts;
//!   `--lodge-home-wait=N`: only once N players share our zone (so they have met us).
//! - `--lodge-decorate=sparse|themed|full`: buy (or, for earned pieces, grant) a plan's pieces
//!   and place them through the room rules, set styles; `--lodge-quit` saves and quits after.
//! - `--lodge-check`: log the room (pieces, hash) on entering it, then quit.
//! - `--lodge-door=open|party|closed`: the door setting.
//! - `--lodge-wait=N`: the owner waits for N players in the room before its edits.
//! - `--lodge-edits=N`: the owner makes N edits, 1.5 s apart (place, flip, move, store).
//! - `--lodge-leave-after=SECS`: the owner walks out SECS after its edits, a visitor SECS after
//!   signing and admiring.
//! - `--lodge-hostile`: the owner sends hostile layouts (thousands of pieces, junk ids, text).
//! - `--lodge-visit[=Name]`: knock on Name's door (or anyone's) once they are online.
//! - `--lodge-visit-away=Name`: open the hub door's list and choose Name's lodging there once it
//!   says that they are away.
//! - `--lodge-sign=TEXT`, `--lodge-admire`: in the room, sign the guest book / admire.
//! - `--lodge-sign-after=SECS`: the first of these this long after seeing the room (else 1).
//! - `--lodge-shots=DIR`: screenshots (`door`, `room_<plan>`, `edit_<plan>`, the trophies).
//! - `--lodge-veteran`: (screenshots) the character has felled the three bosses, sounded
//!   fathom 12, mastered three skills and cleared the trials with friends, as an old save
//!   might show.

use coop_protocol::{ClientMsg, GameEvent, LodgingItem, LodgingLayout, LodgingMsg, PlayerId};
use godot::classes::{DisplayServer, Os};
use godot::prelude::*;

use super::lodging::LodgeAct;
use super::{Game, Session};
use crate::logic::lodging::catalog::{Source, catalog};
use crate::logic::math::V2;

fn arg_value(prefix: &str) -> Option<String> {
    Os::singleton()
        .get_cmdline_user_args()
        .as_slice()
        .iter()
        .map(|a| a.to_string())
        .find_map(|a| a.strip_prefix(prefix).map(str::to_owned))
}

fn has_arg(flag: &str) -> bool {
    Os::singleton()
        .get_cmdline_user_args()
        .as_slice()
        .iter()
        .any(|a| {
            let a = a.to_string();
            a == flag || a.starts_with(&format!("{flag}="))
        })
}

#[derive(Default)]
pub(super) struct LodgeBot {
    pub on: bool,
    home: bool,
    home_wait: usize,
    decorate: Option<String>,
    quit: bool,
    check: bool,
    door: Option<u8>,
    wait: usize,
    edits: u32,
    leave_after: Option<f32>,
    hostile: bool,
    visit: Option<String>,
    visit_away: Option<String>,
    sign: Option<String>,
    sign_after: f32,
    admire: bool,
    shots: Option<String>,
    veteran: bool,
    /// `--lodge-give=key:n,...`: pieces put in storage at the start (input-script stages).
    give: Vec<(String, u8)>,
    // progress
    t: f32,
    step_t: f32,
    went_home: bool,
    decorated: bool,
    edits_done: u32,
    edits_end_t: Option<f32>,
    left: bool,
    hostile_sent: u32,
    knocked: bool,
    signed: bool,
    admired: bool,
    shot_n: u32,
    door_set: bool,
}

impl LodgeBot {
    pub fn from_args() -> Self {
        let door = arg_value("--lodge-door=").map(|d| match d.as_str() {
            "party" => crate::logic::lodging::DOOR_PARTY,
            "closed" => crate::logic::lodging::DOOR_CLOSED,
            _ => crate::logic::lodging::DOOR_OPEN,
        });
        let visit = if has_arg("--lodge-visit") {
            Some(arg_value("--lodge-visit=").unwrap_or_default())
        } else {
            None
        };
        let b = Self {
            home: has_arg("--lodge-home"),
            home_wait: arg_value("--lodge-home-wait=")
                .and_then(|v| v.parse().ok())
                .unwrap_or(1),
            decorate: arg_value("--lodge-decorate="),
            quit: has_arg("--lodge-quit"),
            check: has_arg("--lodge-check"),
            door,
            wait: arg_value("--lodge-wait=")
                .and_then(|v| v.parse().ok())
                .unwrap_or(1),
            edits: arg_value("--lodge-edits=")
                .and_then(|v| v.parse().ok())
                .unwrap_or(0),
            leave_after: arg_value("--lodge-leave-after=").and_then(|v| v.parse().ok()),
            hostile: has_arg("--lodge-hostile"),
            visit,
            visit_away: arg_value("--lodge-visit-away="),
            sign: arg_value("--lodge-sign="),
            sign_after: arg_value("--lodge-sign-after=")
                .and_then(|v| v.parse().ok())
                .unwrap_or(1.0),
            admire: has_arg("--lodge-admire"),
            shots: arg_value("--lodge-shots="),
            veteran: has_arg("--lodge-veteran"),
            give: arg_value("--lodge-give=")
                .map(|v| {
                    v.split(',')
                        .filter_map(|e| {
                            let (k, n) = e.split_once(':').unwrap_or((e, "1"));
                            Some((k.to_owned(), n.parse().ok()?))
                        })
                        .collect()
                })
                .unwrap_or_default(),
            ..Default::default()
        };
        Self {
            on: b.home
                || b.decorate.is_some()
                || b.check
                || b.visit.is_some()
                || b.visit_away.is_some()
                || b.door.is_some()
                || b.edits > 0
                || b.hostile
                || b.shots.is_some()
                || !b.give.is_empty(),
            ..b
        }
    }
}

/// A decoration plan: (key, x, y, flipped). Pieces not bought at the cart are granted (test).
pub(super) fn plan(name: &str) -> Vec<(&'static str, u8, u8, bool)> {
    match name {
        "sparse" => vec![
            ("pine_bed", 22, 0, false),
            ("round_table", 34, 0, false),
            ("candle_pair", 35, 2, false),
            ("potted_fern", 42, 0, false),
            ("old_map", 30, 12, false),
            ("hanging_lantern", 40, 28, false),
        ],
        "themed" => vec![
            // A smith's den: forge pieces, a weapon rack, iron light.
            ("hearth_oven", 20, 0, false),
            ("woven_rug", 26, 0, false),
            ("display_anvil", 26, 0, false),
            ("copper_kettle", 27, 3, false),
            ("pot_stove", 32, 0, false),
            ("armour_stand", 37, 0, true),
            ("iron_candelabra", 42, 0, false),
            ("weapon_rack", 24, 12, false),
            ("spice_rack", 34, 14, false),
            ("ring_chandelier", 28, 28, false),
            ("ember_brazier", 46, 0, false),
            ("pine_bench", 50, 0, false),
            ("mannequin", 57, 0, false),
            ("relic_shelf", 44, 12, false),
            ("music_box", 73, 0, false),
            ("companion_bed", 62, 0, false),
            ("seal_banner", 52, 14, false),
            ("dressing_mirror", 66, 0, false),
            ("keepers_chest", 70, 0, false),
        ],
        _ => vec![
            ("quilted_bed", 20, 0, false),
            ("tall_bookcase", 27, 0, false),
            ("long_table", 32, 0, false),
            ("tea_set", 33, 2, false),
            ("berry_pie", 36, 2, false),
            ("candle_pair", 38, 2, false),
            ("green_armchair", 41, 0, true),
            ("plum_armchair", 44, 0, false),
            ("round_table", 47, 0, false),
            ("blue_vase", 48, 2, false),
            ("potted_bellcaps", 51, 0, false),
            ("pine_cupboard", 53, 0, false),
            ("flower_pot", 54, 5, false),
            ("little_tree", 57, 0, false),
            ("colossus_core", 60, 0, false),
            ("dressing_mirror", 63, 0, false),
            ("mannequin", 66, 0, false),
            ("music_box", 70, 0, false),
            ("companion_bed", 72, 0, false),
            ("blue_runner", 20, 0, false),
            ("woven_rug", 32, 0, false),
            ("patchwork_rug", 41, 0, false),
            ("moth_tapestry", 19, 10, false),
            ("landscape_painting", 23, 14, false),
            ("red_curtains", 28, 12, false),
            ("wall_clock", 34, 12, false),
            ("old_map", 37, 14, false),
            ("weapon_rack", 42, 12, false),
            ("relic_shelf", 48, 14, false),
            ("kiln_mask", 54, 14, false),
            ("sough_fan", 58, 14, false),
            ("seal_banner", 63, 12, false),
            ("feather_banner", 67, 12, false),
            ("brass_chandelier", 24, 28, false),
            ("lantern_string", 34, 30, false),
            ("hanging_lantern", 45, 28, false),
            ("deep_lantern", 50, 28, false),
            ("wind_chime", 56, 29, false),
            ("plate_shelf", 71, 14, false),
            ("portrait_frame", 30, 22, false),
            // In front of the trophy board, and higher up the walls: the room's last pieces.
            ("pine_bed", 0, 0, false),
            ("writing_desk", 6, 0, false),
            ("ember_brazier", 11, 0, false),
            ("oak_chest", 13, 0, false),
            ("dye_vats", 16, 0, false),
            ("lantern_tapestry", 40, 20, false),
            ("potion_shelf", 46, 22, false),
            ("spice_rack", 52, 22, false),
        ],
    }
}

impl Game {
    pub(super) fn lodging_test_tick(&mut self, s: &mut Session, dt: f32) {
        if !s.lodging.bot.on {
            return;
        }
        for (key, n) in std::mem::take(&mut s.lodging.bot.give) {
            let mut got = 0;
            for _ in 0..n {
                got += u8::from(self.character.lodging.grant(catalog(), &key));
            }
            godot_print!("[lodge] test hook: {got} x {key} into storage");
        }
        if s.lodging.bot.veteran {
            s.lodging.bot.veteran = false;
            let c = &mut self.character;
            for b in ["colossus", "kilnwraith", "soughmother"] {
                c.bosses_defeated.insert(b.to_owned());
            }
            c.sounding.best = c.sounding.best.max(12);
            let curve = crate::logic::skills::skills();
            for id in ["thornblade", "stride", "kinship", "hearthcraft"] {
                c.add_skill_xp(id, curve.xp_for_level(50));
            }
            for k in crate::logic::trials::TrialKind::ALL {
                c.trials.bests.insert(
                    k.key().to_owned(),
                    crate::logic::trials::Best {
                        score: 860,
                        rank: Some(crate::logic::trials::Rank::Gold),
                        secs: 240.0,
                        falls: 0,
                        party: 4,
                        clears: 3,
                    },
                );
            }
            c.prof.crafted.insert("hearthcraft".into(), 60);
            c.prof.gathered.insert(1011, 140);
            godot_print!("[lodge] veteran character (test hook)");
        }
        s.lodging.bot.t += dt;
        s.lodging.bot.step_t += dt;
        if s.zone.fade_active() || s.lodging.bot.t < 1.0 {
            return;
        }
        // The door setting first (before anyone knocks).
        if let Some(d) = s.lodging.bot.door
            && !s.lodging.bot.door_set
        {
            s.lodging.bot.door_set = true;
            self.character.lodging.door = d;
            self.lodging_changed(s);
            godot_print!(
                "[lodge] door set to {}",
                crate::logic::lodging::DOORS[usize::from(d)]
            );
        }
        let in_own = s.lodging.in_own();
        let visiting = s.lodging.here.is_some_and(|h| !h.mine);
        // The hub door picture.
        if s.lodging.bot.shots.is_some() && s.lodging.bot.shot_n == 0 && s.zone.zone_id == "hub" {
            let door = s.zone.world.zone("hub").and_then(|z| {
                z.objects
                    .iter()
                    .find(|o| {
                        o.kind
                            == crate::logic::zone::ObjKind::Lodge(
                                crate::logic::zone::LodgeObj::Door,
                            )
                    })
                    .map(|o| o.feet())
            });
            if let Some(p) = door {
                s.player.bind_mut().teleport(p + V2::new(-30.0, 0.0));
                s.lodging.bot.shot_n = 1;
                s.lodging.bot.step_t = 0.0;
            }
            return;
        }
        if s.lodging.bot.shot_n == 1 {
            if s.lodging.bot.step_t > 1.2 {
                self.lodging_shot("door");
                s.lodging.bot.shot_n = 2;
            }
            return;
        }
        // Owner: go home.
        if (s.lodging.bot.home || s.lodging.bot.decorate.is_some() || s.lodging.bot.check)
            && !s.lodging.bot.went_home
            && !in_own
            && s.remotes.len() + 1 >= s.lodging.bot.home_wait
        {
            s.lodging.bot.went_home = true;
            self.lodging_menu_pick(s, LodgeAct::EnterMine);
            return;
        }
        if in_own {
            self.lodging_owner_bot(s);
        }
        // Visitor of somebody who is away: through the hub door's list, asked again until they
        // are on it.
        if let Some(name) = s.lodging.bot.visit_away.clone()
            && !s.lodging.bot.knocked
            && s.lodging.here.is_none()
        {
            if self.lodging_window_choose(s, &format!("Visit {name}'s lodging (away)")) {
                s.lodging.bot.knocked = true;
            } else if s.lodging.bot.step_t > 1.0 {
                s.lodging.bot.step_t = 0.0;
                self.lodging_door_menu(s);
            }
        }
        // Visitor.
        let visit = s.lodging.bot.visit.clone();
        if visit.is_some() || s.lodging.bot.visit_away.is_some() {
            if let Some(target) = visit
                && !s.lodging.bot.knocked
                && s.lodging.here.is_none()
            {
                let found = s
                    .zone
                    .party
                    .iter()
                    .find(|(id, m)| {
                        Some(**id) != s.my_id && (target.is_empty() || m.name == target)
                    })
                    .map(|(id, m)| (*id, m.name.clone()));
                if let Some((id, name)) = found
                    && s.lodging.bot.step_t > 1.0
                {
                    s.lodging.bot.knocked = true;
                    self.lodging_menu_pick(s, LodgeAct::Visit(id, name));
                }
            }
            // With `--lodge-shots`: a picture once two others are in the room with us.
            if visiting
                && s.lodging.bot.shots.is_some()
                && s.lodging.shown.is_some()
                && s.remotes.len() >= 2
                && s.lodging.bot.shot_n < 3
            {
                if s.lodging.bot.shot_n < 2 {
                    s.lodging.bot.shot_n = 2;
                    s.lodging.bot.step_t = 0.0;
                    s.player.bind_mut().teleport(V2::new(360.0, 304.0));
                } else if s.lodging.bot.step_t > 2.5 {
                    s.lodging.bot.shot_n = 3;
                    self.lodging_shot("visit");
                }
            }
            let after = if s.lodging.bot.signed {
                1.0
            } else {
                s.lodging.bot.sign_after
            };
            if visiting && s.lodging.shown.is_some() && s.lodging.bot.step_t > after {
                if let Some(text) = s.lodging.bot.sign.clone()
                    && !s.lodging.bot.signed
                {
                    s.lodging.bot.signed = true;
                    // Through the window, as a player would (typed text).
                    self.lodging_send_note(s, &text);
                    s.lodging.bot.step_t = 0.0;
                } else if s.lodging.bot.admire && !s.lodging.bot.admired {
                    s.lodging.bot.admired = true;
                    self.lodging_menu_pick(s, LodgeAct::Admire);
                    s.lodging.bot.step_t = 0.0;
                } else if let Some(after) = s.lodging.bot.leave_after
                    && !s.lodging.bot.left
                    && s.lodging.bot.step_t > after
                {
                    s.lodging.bot.left = true;
                    self.lodging_leave(s);
                }
            }
        }
    }

    fn lodging_owner_bot(&mut self, s: &mut Session) {
        if s.lodging.bot.check {
            s.lodging.bot.check = false;
            let sh = s.lodging.shown.clone().unwrap_or_default();
            godot_print!(
                "[lodge] room check: items={} wall={} floor={} mood={} music={} door={} book={} hash={:08x}",
                sh.room.items.len(),
                sh.room.wall,
                sh.room.floor,
                sh.room.mood,
                sh.room.music,
                sh.door,
                self.character.lodging.book.len(),
                s.lodging.hash
            );
            self.lodging_shot("room_check");
            self.base().get_tree().quit();
            return;
        }
        if let Some(name) = s.lodging.bot.decorate.clone()
            && !s.lodging.bot.decorated
        {
            s.lodging.bot.decorated = true;
            self.lodging_bot_decorate(s, &name);
            return;
        }
        // With `--lodge-shots`: the room, edit mode over it, the trophies, then quit.
        if s.lodging.bot.quit
            && s.lodging.bot.decorated
            && s.lodging.bot.shots.is_some()
            && s.lodging.bot.shot_n < 6
            && s.lodging.bot.step_t > 1.5
        {
            let plan = s.lodging.bot.decorate.clone().unwrap_or_default();
            s.lodging.bot.step_t = 0.0;
            match s.lodging.bot.shot_n {
                0..=2 => {
                    self.lodging_shot(&format!("room_{plan}"));
                    self.lodging_open_edit(s);
                    s.lodging.bot.shot_n = 3;
                }
                3 => {
                    self.lodging_shot(&format!("edit_{plan}"));
                    self.lodging_close_edit(s, false);
                    s.player.bind_mut().teleport(V2::new(112.0, 304.0));
                    s.lodging.bot.shot_n = 4;
                }
                4 => {
                    self.lodging_shot(&format!("trophy_wall_{plan}"));
                    self.lodging_trophies_window(s);
                    s.lodging.bot.shot_n = 5;
                }
                _ => {
                    self.lodging_shot(&format!("trophies_{plan}"));
                    s.lodging.close_window();
                    s.lodging.bot.shot_n = 6;
                }
            }
            return;
        }
        if s.lodging.bot.quit && s.lodging.bot.decorated && s.lodging.bot.step_t > 1.5 {
            s.lodging.bot.quit = false;
            self.save_character_now();
            godot_print!("[lodge] bot done");
            self.base().get_tree().quit();
            return;
        }
        let present = s.remotes.len() + 1;
        if present < s.lodging.bot.wait {
            s.lodging.bot.step_t = 0.0;
            return;
        }
        if s.lodging.bot.hostile && s.lodging.bot.hostile_sent < 3 && s.lodging.bot.step_t > 1.5 {
            s.lodging.bot.step_t = 0.0;
            s.lodging.bot.hostile_sent += 1;
            self.lodging_send_hostile(s, s.lodging.bot.hostile_sent);
            return;
        }
        if s.lodging.bot.edits_done < s.lodging.bot.edits && s.lodging.bot.step_t > 1.5 {
            s.lodging.bot.step_t = 0.0;
            let n = s.lodging.bot.edits_done;
            s.lodging.bot.edits_done += 1;
            self.lodging_bot_edit(s, n);
            if s.lodging.bot.edits_done == s.lodging.bot.edits {
                s.lodging.bot.edits_end_t = Some(s.lodging.bot.t);
                godot_print!(
                    "[lodge] edits done: rev={} visitors={} hash={:08x}",
                    self.character.lodging.rev,
                    s.remotes.len(),
                    s.lodging.hash
                );
            }
            return;
        }
        // `--lodge-hostile`, last: one layout over the relay's message limit (the relay drops
        // the sender; everyone else carries on).
        if s.lodging.bot.hostile
            && s.lodging.bot.hostile_sent == 3
            && s.lodging.bot.edits_done == s.lodging.bot.edits
            && s.lodging.bot.step_t > 1.5
        {
            s.lodging.bot.hostile_sent = 4;
            self.lodging_send_hostile(s, 4);
            return;
        }
        if let (Some(after), Some(end)) = (s.lodging.bot.leave_after, s.lodging.bot.edits_end_t)
            && !s.lodging.bot.left
            && s.lodging.bot.t - end > after
        {
            s.lodging.bot.left = true;
            godot_print!("[lodge] owner walks out (visitors={})", s.remotes.len());
            self.lodging_leave(s);
        }
    }

    fn lodging_bot_decorate(&mut self, s: &mut Session, name: &str) {
        let cat = catalog();
        let pieces = plan(name);
        if s.lodging.bot.shots.is_some() {
            // The room's middle in view for the pictures.
            s.player.bind_mut().teleport(V2::new(400.0, 304.0));
        }
        self.character.coins = self.character.coins.max(60_000);
        self.character.trials.seals = self.character.trials.seals.max(400);
        // Clear the room into storage first (the starter set goes back too).
        self.character.lodging.room.items.clear();
        let mut bought = 0;
        for (key, ..) in &pieces {
            let Some(d) = cat.get(key) else { continue };
            let need = pieces.iter().filter(|p| p.0 == *key).count();
            while self.character.lodging.owned_count(cat, key) < need {
                let ok = match d.source {
                    Source::Vendor => {
                        let mut c = self.character.coins;
                        let r = self.character.lodging.buy(cat, key, &mut c).is_ok();
                        self.character.coins = c;
                        r
                    }
                    Source::Seals => {
                        let mut c = self.character.trials.seals;
                        let r = self
                            .character
                            .lodging
                            .buy_with_seals(cat, key, &mut c)
                            .is_ok();
                        self.character.trials.seals = c;
                        r
                    }
                    _ => self.character.lodging.grant(cat, key),
                };
                if !ok {
                    break;
                }
                bought += 1;
            }
        }
        let mut placed = 0;
        let mut refused = Vec::new();
        for (key, x, y, flip) in &pieces {
            match self.lodging_edit_place(s, key, *x, *y, u8::from(*flip)) {
                Ok(_) => placed += 1,
                Err(e) => refused.push(format!("{key}@{x},{y}: {e}")),
            }
        }
        let l = &mut self.character.lodging;
        let (w, f, m, mu) = match name {
            "sparse" => (0, 0, 0, 0),
            "themed" => (3, 2, 0, 4),
            _ => (5, 4, 3, 2),
        };
        l.room.wall = w;
        l.room.floor = f;
        l.room.mood = m;
        l.room.music = mu;
        // Show what can be shown: a weapon on racks, a relic on shelves, an outfit.
        let acct = self.account().clone();
        let weapons = crate::logic::lodging::displayable(
            &self.character,
            &acct,
            crate::logic::lodging::catalog::Func::WeaponRack,
        );
        let code = crate::logic::outfit::encode(&self.character.effective_appearance());
        for p in &mut self.character.lodging.room.items {
            match p.key.as_str() {
                "weapon_rack" => p.shown = weapons.iter().copied().take(4).collect(),
                "mannequin" => p.text = code.clone(),
                _ => {}
            }
        }
        self.lodging_changed(s);
        let l = &self.character.lodging;
        godot_print!(
            "[lodge] decorated {name}: bought={bought} placed={placed} refused={} points={} items={} rev={} hash={:08x}",
            refused.len(),
            l.room.budget_used(cat),
            l.room.items.len(),
            l.rev,
            s.lodging.hash
        );
        for r in refused {
            godot_print!("[lodge]   refused {r}");
        }
        s.lodging.bot.step_t = 0.0;
    }

    /// One live edit (the visitors' copies must follow).
    fn lodging_bot_edit(&mut self, s: &mut Session, n: u32) {
        let cat = catalog();
        let keys = ["plain_stool", "potted_fern", "candle_pair", "blue_vase"];
        match n % 4 {
            0 | 2 => {
                let key = keys[(n as usize / 2) % keys.len()];
                self.character.coins = self.character.coins.max(5000);
                let mut c = self.character.coins;
                let _ = self.character.lodging.buy(cat, key, &mut c);
                self.character.coins = c;
                let x = 20 + (n as u8 % 20) * 2;
                if self.lodging_edit_place(s, key, x, 0, 0).is_err() {
                    let _ = self.lodging_edit_place(s, key, 60 + n as u8, 0, 0);
                }
            }
            1 => {
                if !self.character.lodging.room.items.is_empty() {
                    self.character.lodging.room.flip(0);
                    self.lodging_changed(s);
                }
            }
            _ => {
                let last = self.character.lodging.room.items.len().saturating_sub(1);
                if self.character.lodging.room.remove(cat, last).is_ok() {
                    self.lodging_changed(s);
                }
            }
        }
        godot_print!(
            "[lodge] edit {}: rev={} items={} hash={:08x}",
            n + 1,
            self.character.lodging.rev,
            self.character.lodging.room.items.len(),
            s.lodging.hash
        );
    }

    /// `--lodge-hostile`: layouts no honest client sends (they must be clamped, never crash).
    fn lodging_send_hostile(&mut self, s: &mut Session, k: u32) {
        // As big as the relay passes on (k 1-2: the receivers must clamp it), too big for a layout (k 3:
        // it goes no further), or far over the message limit (k 4: the relay drops the sender).
        let (n, shown, text) = match k {
            1 | 2 => (1100, 8, 2),
            3 => (3000, 8, 2),
            _ => (6000, 40, 30),
        };
        let mut items: Vec<LodgingItem> = (0..n)
            .map(|i: u32| LodgingItem {
                id: (i * 7919 % 70_000) as u16,
                x: (i * 31 % 256) as u8,
                y: (i * 17 % 256) as u8,
                flags: 0xff,
                shown: vec![u16::MAX; shown],
                text: "\u{202e}\u{0}junk".repeat(text),
            })
            .collect();
        items.insert(
            0,
            LodgingItem {
                id: catalog().get("oak_table").map_or(1, |d| d.id),
                x: 30,
                y: 0,
                ..Default::default()
            },
        );
        let l = LodgingLayout {
            rev: self.character.lodging.rev + 1000 * k,
            door: 250,
            wall: 250,
            floor: 250,
            mood: 250,
            music: 250,
            companion: 250,
            items,
            trophies: (0..2000u32).map(|t| t as u16).collect(),
        };
        let bytes = coop_protocol::encode(&ClientMsg::Event(GameEvent::Lodging {
            to: None,
            msg: LodgingMsg::Layout(l.clone()),
        }))
        .map_or(0, |b| b.len());
        godot_print!(
            "[lodge] hostile layout {k} sent ({bytes} bytes, relay limit {})",
            if k < 4 { "under" } else { "over" }
        );
        s.send(ClientMsg::Event(GameEvent::Lodging {
            to: None,
            msg: LodgingMsg::Layout(l),
        }));
        if k == 4 {
            return;
        }
        // And an oversized guest-book note to each visitor (cleaned, cut, bounded).
        for id in s.remotes.keys().copied().collect::<Vec<PlayerId>>() {
            s.send(ClientMsg::Event(GameEvent::Lodging {
                to: Some(id),
                msg: LodgingMsg::Note {
                    text: "x".repeat(5000),
                },
            }));
        }
    }

    pub(super) fn lodging_shot(&mut self, name: &str) {
        let Some(dir) = self
            .session
            .as_ref()
            .and_then(|s| s.lodging.bot.shots.clone())
            .or_else(|| arg_value("--lodge-shots="))
        else {
            return;
        };
        if DisplayServer::singleton().get_name() == "headless" {
            return;
        }
        std::fs::create_dir_all(&dir).ok();
        let Some(img) = self
            .base()
            .get_viewport()
            .and_then(|v| v.get_texture())
            .and_then(|t| t.get_image())
        else {
            return;
        };
        let path = std::path::Path::new(&dir).join(format!("{name}.png"));
        img.save_png(path.to_string_lossy().as_ref());
        godot_print!("[lodge] shot {}", path.display());
    }
}
