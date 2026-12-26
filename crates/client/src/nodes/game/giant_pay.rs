//! What Old Fathom gives back, handed out to *our* player (docs/OLD_FATHOM.md, "Rewards"; what and how
//! much: `logic/giant.rs`). Whoever runs the fight settles it for our character and passes the pay on.

use godot::prelude::*;

use super::{Game, Session};
use crate::logic::dusk;
use crate::logic::giant::{self, Gift, Pay};
use crate::logic::lodging::catalog::catalog as furnishings;
use crate::logic::math::V2;
use crate::logic::named;
use crate::logic::named::source::Source;
use crate::logic::skills::{skills, xp::ids};

/// Between two pieces that it puts down (px).
const APART: f32 = 28.0;

impl Game {
    /// Hands out `pay` (from `GiantSave::settle` of our character), the loot bursting out at `at`. What
    /// there is to say about it, line by line, for the results.
    pub(super) fn giant_pays(&mut self, s: &mut Session, pay: &Pay, at: V2) -> Vec<String> {
        godot_print!(
            "[giant] pays coins={} xp={} loot={} gifts={:?} first_ever={} first_today={} share={:.2}",
            pay.coins,
            pay.xp,
            pay.loot_rolls,
            pay.gifts,
            pay.first_ever,
            pay.first_today,
            pay.share
        );
        let mut lines = Vec::new();
        self.character.earn(pay.coins);
        if pay.coins > 0 {
            lines.push(format!("+{} coins", pay.coins));
        }
        if let Some(line) = self.giant_xp(s, pay.xp) {
            lines.push(line);
        }
        // The gifts before the loot: what comes only once is safe before anything is on the floor.
        for (i, g) in pay.gifts.iter().enumerate() {
            let side = (i as f32 - (pay.gifts.len() - 1) as f32 / 2.0) * APART;
            self.giant_gives(s, *g, at + V2::new(side, 0.0), pay.level);
            lines.push(format!("Given back - {}", g.describe()));
        }
        let level = dusk::loot_cap(pay.level.max(1));
        for _ in 0..pay.loot_rolls {
            self.on_kill_loot(s, at, None, level, pay.first_today);
        }
        if pay.loot_rolls > 0 {
            lines.push(match pay.loot_rolls {
                1 => "Loot: one lot".to_owned(),
                n => format!("Loot: {n} lots"),
            });
        }
        // What the great ones drop in a darker world it may bring too, once a day.
        // (By the world it was won in, if it is paid in another: never more than either of them.)
        if pay.first_today && dusk::reaches(coop_sim::giant::ZONE) {
            for n in 1..=dusk::now().min(pay.dusk) {
                self.named_try(s, Source::Dusk(n), 1, at);
            }
        }
        if pay.loot_rolls > 0 && !pay.first_today {
            lines.push(if pay.more {
                "Seen off again today: the next gift is for tomorrow".to_owned()
            } else {
                "Seen off again today: more loot with tomorrow's first".to_owned()
            });
        } else if pay.first_today && pay.gifts.is_empty() {
            lines.push("You have everything it kept for you: more loot instead".to_owned());
        }
        self.sync_character(s);
        self.save_both();
        lines
    }

    /// The XP goes to the weapon in hand; with friends there a half of it to Kinship.
    fn giant_xp(&mut self, s: &mut Session, xp: u32) -> Option<String> {
        if xp == 0 {
            return None;
        }
        let friends = !s.remotes.is_empty();
        let main = self
            .weapon_skill_id()
            .unwrap_or_else(|| ids::WAYFARING.to_owned());
        let mine = if friends { xp / 2 } else { xp };
        self.skills_flat(s, &main, mine as f32);
        let name = skills()
            .skill(&main)
            .map_or_else(|| main.clone(), |d| d.name.clone());
        Some(if friends {
            self.skills_flat(s, ids::KINSHIP, (xp - mine) as f32);
            format!("XP: {name} and Kinship")
        } else {
            format!("XP: {name}")
        })
    }

    /// One gift, as the others of its kind are given.
    fn giant_gives(&mut self, s: &mut Session, gift: Gift, at: V2, level: u16) {
        if let Some(id) = gift.item() {
            // (Straight into the bag, or owed if that is full.)
            let ilvl = named::source::made_at(&self.character, dusk::loot_cap(level));
            if let Some(it) = named::made(id, ilvl, &mut s.rng) {
                self.named_found(s, it, at);
            }
            return;
        }
        if let Some(key) = gift.furnishing() {
            // (Noted as claimed, or the lodging would hand it out a second time.)
            if self.character.lodging.claimed.insert(key.to_owned()) {
                self.character.lodging.grant(furnishings(), key);
            }
            return;
        }
        // The account's: a title, a look, a companion. If its file can't be written now, they follow
        // from the character's list as soon as it can (`giant::sync`).
        let given = self.with_account(|_, a| match gift.cosmetic() {
            Some(key) => a.cosmetics.insert(key),
            None => a.titles.insert(giant::TITLE.to_owned()),
        });
        match given {
            Ok(_) => self.econ_mark_dirty(),
            Err(e) => godot_print!("[giant] {} waits: {e}", gift.id()),
        }
    }
}
