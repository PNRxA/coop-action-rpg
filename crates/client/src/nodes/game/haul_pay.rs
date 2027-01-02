//! What the Dead Mile pays, handed out to *our* player (docs/LAMP_CART.md, "What it pays"; what and how much: `logic/haul.rs`).

use godot::prelude::*;

use super::{Game, Session};
use crate::logic::haul::{self, Gift, Pay};
use crate::logic::lodging::catalog::catalog as furnishings;
use crate::logic::math::V2;

impl Game {
    /// Hands out `pay`, the loot bursting out at `at`. What there is to say about it, line by line.
    pub(super) fn haul_pays(&mut self, s: &mut Session, pay: &Pay, at: V2) -> Vec<String> {
        godot_print!(
            "[haul] pays coins={} xp={} loot={} seals={} gift={:?} first_today={}",
            pay.coins,
            pay.xp,
            pay.loot_rolls,
            pay.seals,
            pay.gift,
            pay.first_today
        );
        let mut lines = Vec::new();
        self.character.earn(pay.coins);
        let mut first = format!("+{} coins", pay.coins);
        if pay.seals > 0 {
            self.character.trials.seals += pay.seals;
            first.push_str(&format!(", +{} trial seals", pay.seals));
        }
        lines.push(first);
        if let Some(line) = self.giant_xp(s, pay.xp) {
            lines.push(line);
        }
        if let Some(g) = pay.gift {
            self.haul_gives(g);
            lines.push(format!("From Hob - {}", g.describe()));
            if g == Gift::Lamp {
                lines.push("Title: Lamp-Carter".to_owned());
            }
        }
        for _ in 0..pay.loot_rolls {
            self.on_kill_loot(s, at, None, pay.level, pay.first_today);
        }
        if pay.seals > 0 {
            // (What Hob says from now on.)
            self.quests_effect(
                s,
                &crate::logic::quests::data::Effect::Flag("mile_lit".to_owned()),
            );
        }
        self.sync_character(s);
        self.save_both_soon();
        lines
    }

    fn haul_gives(&mut self, gift: Gift) {
        if let Some(key) = gift.furnishing()
            && self.character.lodging.claimed.insert(key.to_owned())
        {
            // (Noted as claimed, or the lodging would hand it out a second time.)
            self.character.lodging.grant(furnishings(), key);
        }
        let given = self.with_account(|_, a| match gift {
            Gift::Lamp => a.titles.insert(haul::TITLE.to_owned()),
            Gift::Dye => a.dyes.insert(haul::DYE.to_owned()),
            Gift::Bell => false,
        });
        match given {
            Ok(_) => self.econ_mark_dirty(),
            Err(e) => godot_print!("[haul] {} waits: {e}", gift.id()),
        }
    }
}
