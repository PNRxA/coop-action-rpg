//! The compendium's page of named gear (docs/NAMED_GEAR.md): which pieces there are, what is known of
//! each (a rumour, what it does and where it comes from, or found), the odds and how far the count is,
//! and the sets, so that friends can plan a hunt.

use godot::classes::Texture2D;
use godot::prelude::*;

use super::Game;
use super::station::{Entry, Icon, Key};
use crate::logic::items::{equip_slot_name, item_def};
use crate::logic::named::source::{self, Known, Source};
use crate::logic::named::{self, Piece, SetId};
use crate::nodes::theme;

impl Game {
    fn known(&self, p: &Piece) -> Known {
        source::known(p.def.id, &self.character, &self.acct().compendium)
    }

    pub(super) fn named_gear_entries(&self, out: &mut Vec<Entry>) {
        let c = &self.character;
        out.push(Entry::header(format!(
            "Named gear found {}/{}",
            source::found(c, &self.acct().compendium),
            named::pieces().len()
        )));
        let worn = c.named_worn();
        for s in SetId::ALL.into_iter().map(Some).chain([None]) {
            out.push(Entry::header(match s.map(|s| (s, worn.count(s))) {
                None => "Only in darker worlds".to_owned(),
                Some((s, 0)) => s.name().to_owned(),
                Some((s, n)) => format!("{} - {n} worn", s.name()),
            }));
            for p in named::pieces().iter().filter(|p| p.set == s) {
                let slot = p.def.equip_slot().map_or("", equip_slot_name);
                let what = p.def.weapon_class().map_or(slot, |c| c.name());
                let key = Key::NamedGear(p.def.id);
                out.push(match self.known(p) {
                    Known::Found => Entry::new(key, p.def.name, what).icon(Icon::Item(p.def.id)),
                    Known::Heard => Entry::new(key, p.def.name, "heard of").color(theme::dim()),
                    Known::Rumour => Entry::new(key, "???", "a rumour").color(theme::dim()),
                });
            }
        }
    }

    /// Its look, once it is more than a rumour.
    pub(super) fn named_gear_picture(&self, id: u16) -> Option<Gd<Texture2D>> {
        let p = named::of(id).filter(|p| self.known(p) > Known::Rumour)?;
        let (slot, look) = p.def.visual?;
        let item = crate::logic::cosmetic_catalog::catalog().item(slot, look)?;
        Some(super::dressing::thumb(item)?.upcast())
    }

    pub(super) fn named_gear_lines(&self, id: u16) -> Vec<(String, Color)> {
        let Some(p) = named::of(id) else {
            return Vec::new();
        };
        let known = self.known(p);
        let mut out = vec![(
            if known > Known::Rumour {
                p.def.name.to_owned()
            } else {
                "???".to_owned()
            },
            theme::rarity_color(coop_protocol::Rarity::Legendary),
        )];
        let Some(src) = Source::of(id) else {
            return out;
        };
        if known == Known::Rumour {
            out.push((Source::hint(id).to_owned(), theme::text()));
            out.push((
                "Go there, or meet somebody who wears it, and you will know more.".to_owned(),
                theme::dim(),
            ));
            return out;
        }
        if let Some(d) = item_def(id) {
            let slot = d.equip_slot().map_or("", equip_slot_name);
            let what = d.weapon_class().map_or(slot, |c| c.name());
            out.push((what.to_owned(), theme::dim()));
            out.push((p.power.describe(), theme::good()));
            out.push((d.blurb.to_owned(), theme::dim()));
        }
        // (Always there when a station is open; without a world nothing has a name.)
        if let Some(world) = self.session.as_ref().map(|s| &s.zone.world) {
            let tries = self.character.named.tries_at(src);
            out.push((format!("Where: {}", src.how(world)), theme::COL_ACCENT));
            out.push((source::odds_line(src, tries), theme::text()));
            if tries > 0 {
                out.push((format!("Tried since the last one: {tries}"), theme::dim()));
            }
        }
        let others = src.pieces().filter(|o| *o != id).count();
        if others > 0 && !self.character.named.had.contains(&id) {
            out.push((
                "What you don't have yet comes first.".to_owned(),
                theme::dim(),
            ));
        }
        if let Some(s) = p.set {
            let n = self.character.named_worn().count(s);
            out.push((
                format!("Set: {}. {}", s.name(), s.about()),
                theme::COL_ACCENT,
            ));
            for (need, words) in [2u8, 4].into_iter().zip(s.describe()) {
                out.push((
                    format!("({need}) {words}"),
                    if n >= need {
                        theme::good()
                    } else {
                        theme::dim()
                    },
                ));
            }
        }
        out
    }
}
